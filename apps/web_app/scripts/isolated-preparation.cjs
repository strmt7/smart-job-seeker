'use strict';
// The UI has no network capabilities. Forward only the fictional workspace's
// read routes and a single preparation. Only the stop scenario may cancel.
const assert = require('node:assert/strict');
const {spawn} = require('node:child_process');
const {once} = require('node:events');
const fs = require('node:fs');
const path = require('node:path');
const {isolatedBrowser, readRoutes} = require('./isolated-playwright.cjs');

const reads = new Set([...readRoutes, ...[
  'form/session-status', 'form/visual-review-status', 'fit/batch', 'listing-description',
  'review/reasons', 'job-source/pending', 'job-source/status', 'documents/visual-review-candidates',
  'attempts/list', 'attempts/answers', 'attempts/source-page-details', 'attempts/screenshot',
].map(route => 'POST /api/' + route)]);

function controller(root, fixture, chromium, python, frozen = null) {
  const file = name => path.join(root, name);
  const result = {errors:[], starts:0, stops:0, reopenedReads:0};
  let child, task;
  const start = (program, args) => {
    child = spawn(program, [...args, '--workspace-ui'], {windowsHide:true, cwd:root, stdio:'pipe'});
    child.stderr.resume();
    child.done = once(child, 'close');
    return child;
  };
  async function launch() {
    const worker = path.resolve(__dirname, '../../../crates/waypoint_browser/src/rehearsal_worker.py');
    return isolatedBrowser({start, python, worker, result, file, chromium});
  }
  async function bind(page, url, reopened) {
    const server = new URL(url);
    const slots = Array.from({length:6}, () => Promise.resolve());
    let index = 0;
    await page.route('**/*', async route => {
      const req = route.request();
      const {origin, pathname} = new URL(req.url());
      const key = req.method() + ' ' + pathname;
      try {
        assert.equal(origin, server.origin);
        if (pathname.startsWith('/api/')) assert(req.headers()['x-workspace-token'] === server.hash.slice(1));
        const prepare = key === 'POST /api/job-source/preview-start';
        if (prepare) {
          assert(!reopened && result.starts === 0);
          const data = req.postDataJSON();
          assert(data.id === fixture.job_id && data.attempt_id === fixture.copy_id);
          assert(data.rehearse === true && !data.public_research);
          assert.equal(data.use_saved_contacts ?? false, frozen ? frozen.withContacts : true);
          assert.equal(data.use_saved_history ?? false, frozen ? frozen.withHistory : false);
          assert.deepEqual(data.selected_documents ?? [], frozen ? frozen.documentSelections : [
            {document_id:fixture.pdf_id, role:'cv', purpose:'', visual_attempt:fixture.check_id}]);
          result.starts++;
        } else if (key === 'POST /api/job-source/cancel') {
          assert(!frozen && !reopened && result.stops === 0 && task && req.postDataJSON().task_id === task);
          result.stops++;
        } else {
          assert(reads.has(key) || /^GET \/[a-z-]+\.(js|css)$/.test(key), key);
          if (reopened) result.reopenedReads++;
        }
        const slot = index++ % slots.length;
        const fetch = slots[slot].then(() => route.fetch({headers:{Origin:origin,
          'X-Workspace-Token':server.hash.slice(1)}, maxRedirects:0, timeout:15000}));
        slots[slot] = fetch.then(() => undefined, () => undefined);
        const response = await fetch;
        try {
          if (prepare) {
            task = (await response.json()).task_id;
            assert.match(task, /^[a-f0-9]{32}$/);
          }
          if (pathname === '/' || /\.(js|css)$/.test(pathname)) {
            const asset = pathname === '/' ? 'index.html' : pathname.slice(1);
            assert((await response.body()).equals(fs.readFileSync(path.join(__dirname, '../web', asset))), asset);
          }
          await route.fulfill({response});
        } finally { await response.dispose(); }
      } catch (error) {
        const diagnostic = error.message.split('\n')[0].slice(0,120).replace(/[0-9a-f]{64}/gi, '[private]');
        result.errors.push({key, reopened, diagnostic});
        await route.abort().catch(() => {});
      }
    });
  }
  async function close() {
    if (child) {
      if (child.stdin.writable) child.stdin.end();
      const [code] = await child.done;
      fs.writeFileSync(file('isolation.private.json'), JSON.stringify(result));
      assert.equal(code, 0);
      assert.equal(result.closed.cleanup_complete, true);
      assert.deepEqual(result.errors, []);
    }
  }
  return {launch, bind, close, result};
}
module.exports = {controller};
