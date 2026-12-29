// Owned Windows-only test. No browser listener or public network access.
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const {spawn} = require('node:child_process');
const {once} = require('node:events');
const {createHash} = require('node:crypto');
const {isolatedBrowser} = require('./isolated-playwright.cjs');
const [folder, executable, playwright, python, worker, mode, panel] = process.argv.slice(2);
const reviewList = mode === '--review-list';
const restart = mode === '--restart';
const contactScope = mode === '--contact-scope';
const careerRedraw = mode === '--career-redraw';
const savedHandoff = mode === '--saved-handoff';
const formPanel = mode === '--form-panel';
const comparisonOrder = mode === '--comparison-order';
const standalone = contactScope || careerRedraw || savedHandoff || formPanel || comparisonOrder;
const live = mode === '--live-contacts' ? require('./qualify-live-contacts.cjs').contactsBridge() : null;
if (live) {
  assert.equal(process.env.WAYPOINT_HISTORY_DRAFT_CONTAINED, '1');
  for (const key of Object.keys(process.env)) {
    if (key !== 'WAYPOINT_UI_HANDOFF' && /^(WAYPOINT_|SJS_STRATA_|LLAMA_ARG_|GGML_)/i.test(key)) delete process.env[key];
  }
} else assert.equal(process.env.WAYPOINT_REVIEW_CONTAINED, '1', 'Run tools/qualify_review_ui.py');
const {chromium} = require(playwright);
const file = name => path.join(folder, name);
const recording = fs.existsSync(file('replay.private.json'))
  ? JSON.parse(fs.readFileSync(file('replay.private.json'))) : null;
const result = {cases: [], errors: [], routes: new Set(), assets: {}};
const save = () => fs.writeFileSync(file('results.private.json'),
  JSON.stringify({...result, routes: [...result.routes]}, null, 2));
const children = [];
const {readRoutes} = require('./isolated-playwright.cjs');

// Both children inherit the controller's aggregate Windows Job.
function start(program, args, env = process.env) {
  const child = spawn(program, args, {windowsHide: true, cwd: folder, env, stdio: 'pipe'});
  child.stderr.resume();
  child.done = once(child, 'close');
  children.push(child);
  return child;
}

async function startWorkspace() {
  const env = {...process.env, WAYPOINT_NO_BROWSER: '1', WAYPOINT_NO_TRAY: '1',
    WAYPOINT_WORKSPACE_DIR: restart ? process.env.WAYPOINT_RESTART_FIXTURE : file('workspace')};
  delete env.WAYPOINT_UI_HANDOFF;
  for (const key of ['APPDATA', 'LOCALAPPDATA', 'TEMP', 'TMP', 'USERPROFILE']) {
    env[key] = file(key);
    fs.mkdirSync(env[key], {recursive: true});
  }
  const server = start(executable, ['--headless'], env);
  return new Promise((resolve, reject) => {
    let output = '';
    server.stdout.on('data', chunk => {
      output += chunk;
      if (output.length > 65536) return reject(Error('Workspace startup output limit'));
      // The earlier opening URL still serves a temporary progress page.
      const match = output.match(/Smart Jobseeker: (http:\/\/127\.0\.0\.1:\d+)\/#([a-f0-9]{64})/);
      if (match) {
        server.stdout.removeAllListeners('data');
        server.stdout.resume();
        resolve({origin: match[1], token: match[2], child: server});
      }
    });
    server.done.then(() => reject(Error('Workspace stopped during startup')));
  });
}

// A local projection of a recovered review, with no form backend or model.
// Exercise the same field editors with both short and wrapping questions.
async function checkEditors(page, current, screenshot) {
  await page.evaluate(() => {
    setWorkspaceView('applications');
    const panel = document.createElement('fieldset');
    panel.className = 'form-session-content';
    document.querySelector('#form-preview').replaceChildren(panel);
    const profile = {country:'Finland', city:'Helsinki', phone:'+358 00 000 0000'};
    const fields = [
      {selector:'#country', label:'Current residence — Country', field_type:'text'},
      {selector:'#city', label:'City or municipality where you currently live', field_type:'text'},
    ];
    const suggestions = fields.map(f => ({field_selector:f.selector, value:{text:profile[f.selector.slice(1)]}}));
    appendFormFieldEditors(panel, {}, {fields, suggestions, requires_selection:true,
      session_id:'offline', repeated_label_selectors:[]}, {profile});
    panel.scrollIntoView({block:'start', behavior:'instant'});
  });
  const panel = page.locator('#form-preview');
  const boxes = panel.locator('.field-selection input[type="checkbox"]');
  assert.equal(await boxes.count(),2);
  assert.equal(await panel.locator('input:checked').count(),0);
  const selects = panel.locator('.profile-value-picker select');
  assert.equal(await selects.count(),2);
  current.editorsFit = await panel.evaluate(panel => {
    const canvas = document.createElement('canvas');
    const ctx = canvas.getContext('2d');
    const labels = [...panel.querySelectorAll('.field-selection > label')];
    const aligned = labels.length === 2 && labels.every(label => {
      const first = label.querySelector('input').getBoundingClientRect();
      const range = document.createRange();
      range.selectNodeContents(label.lastChild);
      const text = range.getClientRects()[0];
      return text.left > first.right && text.top < first.bottom && text.bottom > first.top;
    });
    return aligned && document.documentElement.scrollWidth <= innerWidth &&
      [...panel.querySelectorAll('select')].every(select => {
        const style = getComputedStyle(select);
        ctx.font = style.font;
        const available = select.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight) - 24;
        return Array.from(select.options).every(o => ctx.measureText(o.label).width <= available);
      });
  });
  await screenshot('editors');
  assert.ok(current.editorsFit,'A profile value or question is clipped or misaligned');
  await selects.nth(1).selectOption('city');
  await panel.getByRole('button',{name:'Use value',exact:true}).nth(1).click();
  assert.ok(await boxes.nth(1).isChecked());
  assert.equal(await boxes.first().isChecked(),false);
  current.selectionScoped = true;
}

// Browser-only receipt fixture. Keep it separate from the real stored batch.
// Serve only these two bound reads and never resolve a preview or start a model.
function syntheticPdf(job) {
  const requestId = 'b-' + 'e'.repeat(32);
  const draft = 'b-' + 'c'.repeat(32);
  const pdf = {id:'a'.repeat(32), task:'reviewed-' + 'b'.repeat(32), text_matches:true};
  const row = {id:job.id, title:job.title, employer:job.employer, kind:'cv', draft_id:draft, outcome:'saved', pdf};
  const batch = {request_id:requestId, revision:'3', phase:'finished', documents:[row]};
  let reads = 0;
  return {
    earlier() { row.outcome = 'historical'; },
    reads() { return reads; },
    reply(req, path) {
      if (path === '/api/preparation/status') {
        assert.deepEqual(req.postDataJSON(), {});
        return {batch};
      }
      assert.equal(path, '/api/preparation/pdf');
      assert.deepEqual(req.postDataJSON(), {request_id:requestId, draft_id:draft, id:job.id, kind:row.kind,
        task_id:pdf.task, document_id:pdf.id});
      reads++;
      return {id:pdf.id, task_id:pdf.task, job_id:job.id, kind:row.kind, request_id:requestId,
        draft_id:draft, current:row.outcome === 'saved', name:'CV-Μηχανικός-InternationalTransportAndEngineeringPartnership.pdf',
        record_saved:true, draft_provenance_saved:true, text_check:{status:'matches'}};
    },
  };
}

async function checkPdfActions(page, drafts, fixture, width) {
  const refresh = () => page.evaluate(() => preparationPanel.refresh());
  await refresh();
  const toggle = drafts.getByRole('button', {name:'PDF details', exact:true});
  await toggle.click();
  const details = drafts.locator('.export-status');
  for (const name of ['Preview saved PDF','Check page layout','Recheck PDF text','Check CV against job']) {
    await details.getByRole('button', {name, exact:true}).waitFor();
  }
  assert.equal(await toggle.getAttribute('aria-expanded'), 'true');
  assert.equal(await details.getAttribute('id'), await toggle.getAttribute('aria-controls'));
  assert.ok(await drafts.evaluate(node => [node, ...node.querySelectorAll('li,.export-status,button,p')].every(
    item => item.scrollWidth <= item.clientWidth + 1)));
  await drafts.screenshot({path:file(width + '-pdf.png')});
  await refresh();
  assert.equal(await toggle.getAttribute('aria-expanded'), 'true');
  fixture.earlier();
  await refresh();
  assert.equal(await toggle.getAttribute('aria-expanded'), 'false');
  await toggle.click();
  await details.getByText('This PDF is an earlier version.', {exact:false}).waitFor();
  assert.equal(await details.getByRole('button').count(), 0);
  assert.equal(fixture.reads(), 2);
}

async function check(browser, server, width, height) {
  const current = {width, height, polls: 0, stops: 0, settled: false};
  result.cases.push(current);
  const context = await browser.newContext({viewport: {width, height}, serviceWorkers: 'block'});
  const page = await context.newPage();
  page.setDefaultTimeout(7500);
  page.on('pageerror', error => result.errors.push(error.name));
  page.on('console', message => {
    if (restart && current.lost && message.location().url === server.origin + '/api/form/visual-review-status'
        && message.text().includes('status of 400')) return;
    if (['listing_changed','questions_added','form_changed'].includes(current.conflict) && !current.conflictLogged &&
        message.location().url === server.origin + '/api/form/fill' &&
        /^Failed to load resource: the server responded with a status of 409\b/.test(message.text())) {
      current.conflictLogged = true;
      return;
    }
    if (['error','warning'].includes(message.type())) result.errors.push(message.text().slice(0, 180));
  });
  const session = navigation => ({active: false, inspection: null, navigation, recapture: {active: false}});
  const sample = {task: 'fictional-rescan-' + width, job: 'fictional-opening'};
  const replies = recording ?? {
    before: session({...sample, stopping:false}), running: {status:'running', stopping:false},
    repeated: {status:'stopping'}, stopping: session({...sample, stopping:true}),
    result: {status:'failed', error:'Form inspection was stopped'}, after: session(null),
  };
  const pointer = replies.before.navigation;
  const delayed = Promise.withResolvers();
  const releaseBy = setTimeout(delayed.resolve, 6000);
  let finishing = false;
  let pdfFixture;
  // Interception happens before Chromium applies its per-origin socket pool.
  const connections = Array.from({length: 6}, () => Promise.resolve());
  let next = 0;
  await page.route('**/*', async route => {
    const req = route.request();
    const {origin, pathname} = new URL(req.url());
    const routeKey = req.method() + ' ' + pathname;
    result.routes.add(routeKey);
    try {
      assert.equal(origin, server.origin);
      if (reviewList && pdfFixture && ['POST /api/preparation/status','POST /api/preparation/pdf'].includes(routeKey)) {
        assert.equal(req.headers()['x-workspace-token'], server.token);
        return await route.fulfill({json:pdfFixture.reply(req, pathname)});
      }
      if (live) live.observe(req, pathname, current);
      else if (!restart && !reviewList && routeKey === 'POST /api/form/session-status') {
        return await route.fulfill({json: current.settled ? replies.after
          : current.stops ? replies.stopping : replies.before});
      }
      if (!live && !restart && !reviewList && ['POST /api/form/navigation-cancel','POST /api/form/open-link-status'].includes(routeKey)) {
        assert.deepEqual(req.postDataJSON(), {task_id: pointer.task});
        if (pathname.endsWith('-cancel')) {
          current.stops++;
          return await route.fulfill({json: current.stops === 1 ? {} : replies.repeated});
        }
        current.polls++;
        if (current.polls === 1) await delayed.promise;
        if (finishing) current.settled = true;
        return await route.fulfill({json: current.settled ? replies.result : replies.running});
      }
      // Only read the disposable application's own static assets and workspace views.
      const recoveryRead = restart && [
        'POST /api/form/session-status', 'POST /api/form/visual-review-status',
        'POST /api/fit/batch', 'POST /api/listing-description', 'POST /api/review/reasons',
        'POST /api/job-source/pending', 'POST /api/job-source/status',
      ].includes(routeKey);
      const listRoute = reviewList && [
        'POST /api/jobs/add', 'POST /api/jobs/review-list/save', 'POST /api/preparation/start', 'POST /api/form/session-status',
        'POST /api/fit/batch', 'POST /api/listing-description', 'POST /api/review/reasons',
        'POST /api/job-source/pending', 'POST /api/job-source/status',
      ].includes(routeKey);
      assert.ok(listRoute || recoveryRead || readRoutes.has(routeKey) || (live && live.routes.has(routeKey)) || /^GET \/[a-z-]+\.(js|css)$/.test(routeKey), routeKey);
      if ((live || restart || reviewList) && pathname.startsWith('/api/')) {
        assert.ok(req.headers()['x-workspace-token'] === server.token, 'Missing browser workspace binding');
      }
      const slot = next++ % connections.length;
      const fetch = connections[slot].then(() => route.fetch({
        headers: {'X-Workspace-Token': server.token, Origin: origin}, maxRedirects: 0,
        timeout: live && pathname.startsWith('/api/form/') ? 90000 : 5000}));
      connections[slot] = fetch.then(() => undefined, () => undefined);
      const response = await fetch;
      try {
        if (restart && routeKey === 'POST /api/form/visual-review-status') {
          current.polls++;
          assert.equal(response.status(),400);
          assert.equal((await response.json()).error, 'Visual review not found');
          current.lost = true;
        } else if (live && (server.stale || server.replaceCareer ? current.filled === 1 : current.filled <= server.transitions) && routeKey === 'POST /api/form/fill') {
          assert.equal(response.status(), 409);
          const failure = await response.json();
          assert.equal(failure.code, server.stale ? 'listing_changed' : server.replaceCareer ? 'form_changed' : 'questions_added');
          current.conflict = failure.code;
          current.conflictLogged = false;
        } else {
          assert.equal(response.status(), 200, routeKey);
        }
        if (pathname === '/' || pathname.endsWith('.js') || pathname.endsWith('.css')) {
          const asset = pathname === '/' ? 'index.html' : pathname.slice(1);
          const hash = bytes => createHash('sha256').update(bytes).digest('hex');
          const digest = hash(await response.body());
          assert.equal(digest, hash(fs.readFileSync(path.join(__dirname, '../web', asset))), asset);
          result.assets[asset] = digest;
        }
        await route.fulfill({response});
      } finally {await response.dispose();}
    } catch (error) {
      result.errors.push(routeKey + ' ' + error.name + ' ' +
        (error.actual ?? error.message.split('\n')[0]).toString().slice(0, 100).replace(/[0-9a-f]{64}/g, '[private]'));
      await route.abort().catch(() => {});
    }
  });
  const stop = page.getByRole('button', {name: 'Stop page review', exact: true});
  const panel = page.locator('#form-inspection-progress');
  const screenshot = name => page.screenshot({path: file(width + '-' + name + '.png')});
  try {
    await page.goto(server.origin + (live || restart || reviewList ? '/#' + server.token : '/'));
    assert.equal(await page.title(), 'Smart Jobseeker');
    assert.equal(new URL(page.url()).origin, server.origin);
    if (reviewList) {
      const list = page.locator('#review-queue');
      const action = name => list.locator('[data-queue-action="' + name + '"]');
      const expectHead = async title => {
        await list.locator('li:first-child').filter({hasText:title}).waitFor();
        assert.equal(await list.locator('li').count(), 2);
        assert.equal(await action('inspect').isDisabled(), true);
      };
      if (width === 1440) {
        // Only fictional manual records. Never contact an employer or start inspection.
        await page.waitForFunction(() => reviewQueueSaved);
        await page.evaluate(async () => {
          const ids = [];
          for (const [i, title] of ['Analyst', 'Μηχανικός'].entries()) {
            const job = await api('/api/jobs/add', {title, employer: 'Fictional employer',
              url: 'https://example.org/review-only-' + i, location: 'Athens'});
            ids.push(job.id);
          }
          sessionStorage.setItem('waypoint-review-queue', JSON.stringify(ids));
          await refresh();
          await syncSavedReviewList();
        });
        await page.evaluate(() => setWorkspaceView('applications'));
        await list.getByRole('button', {name:'Keep this list'}).click();
        await expectHead('Analyst');
        await action('defer').click();
      } else {
        assert.equal(await page.evaluate(() => sessionStorage.getItem('waypoint-review-queue')), null);
        await page.evaluate(() => setWorkspaceView('applications'));
      }
      await expectHead('Μηχανικός');
      const selected = await page.evaluate(() => api('/api/jobs/review-list', {}));
      assert.equal(selected.revision, '2');
      assert.equal(selected.jobs[0].title, 'Μηχανικός');
      await list.locator('.review-job-link').first().click();
      await page.locator('#job-details-heading').filter({hasText: 'Μηχανικός'}).waitFor();
      assert.equal(await page.locator('#selected-job').getAttribute('data-job-id'), selected.jobs[0].id);
      current.detailsMatched = true;
      await page.evaluate(() => setWorkspaceView('applications'));
      await expectHead('Μηχανικός');
      await list.scrollIntoViewIfNeeded();
      assert.ok(await list.evaluate(node => node.scrollWidth <= node.clientWidth + 1));
      await screenshot('list');
      // Both roles are unshortlisted, so this must create a durable
      // receipt with no worker or inference. A fresh tab only reads it.
      if (width === 1440) {
        await page.evaluate(ids => {
          for (const id of ids) reviewSelectedJobs.add(id);
          updateReviewSelection();
          document.querySelector('#batch-draft-kind').value = 'both';
          document.querySelector('#batch-draft').click();
        }, selected.jobs.map(job => job.id));
      }
      const drafts = page.locator('#preparation');
      await drafts.getByText('Drafting finished · 0 of 4 saved for review').waitFor();
      assert.equal(await drafts.locator('li').count(), 4);
      assert.equal(await drafts.getByText('Check that the job is available and shortlisted.').count(), 4);
      assert.equal(await drafts.locator('li strong').first().textContent(), 'Μηχανικός · Fictional employer · CV');
      assert.ok(await drafts.evaluate(node => node.scrollWidth <= node.clientWidth + 1));
      await drafts.screenshot({path:file(width + '-drafts.png')});
      current.batchReceipt = true;
      pdfFixture = syntheticPdf(selected.jobs[0]);
      try {
        await checkPdfActions(page, drafts, pdfFixture, width);
        current.syntheticPdfDetails = true;
      } finally {
        pdfFixture = undefined;
      }
      await page.evaluate(() => preparationPanel.refresh());
      await drafts.getByText('Drafting finished · 0 of 4 saved for review').waitFor();
      if (width === 390) {
        await action('clear').click();
        await page.waitForFunction(() => reviewQueueSaved && reviewQueue.length === 0);
        const saved = await page.evaluate(() => api('/api/jobs/review-list', {}));
        assert.deepEqual(saved, {revision:'3', jobs:[]});
      }
      current.settled = true;
      return;
    }
    if (restart) {
      const queue = async name => {
        await page.locator('.job-title').filter({hasText:'Designer'}).waitFor();
        const details = page.locator('.job-more').first();
        if (!await details.evaluate(el=>el.open)) await details.locator('summary').first().click();
        const notice = details.getByText(/^Needs review · /).first();
        await notice.waitFor();
        const text = await notice.innerText();
        const reasons = ['Visual result saved before interruption', 'The visual check failed.',
          'Visual review interrupted without a verified result', 'A visual check is still pending.'];
        const manager = page.locator('.review-reason-manager').first();
        await manager.locator('summary').click();
        const list = manager.locator('.review-reason-row');
        await list.nth(3).waitFor();
        assert.equal(await list.count(), 4);
        for (const rendered of [text, await manager.innerText()]) {
          for (const reason of reasons) assert.ok(rendered.includes(reason), reason);
          assert.doesNotMatch(rendered, /[a-f0-9]{32}/i);
        }
        await page.waitForLoadState('networkidle');
        await screenshot(name);
        return text;
      };
      try {
        const before = await queue('recovered');
        const receipt = {task:'1'.padStart(32,'0'),session:'former-session',segment:0,half:null,target_selector:null};
        await page.evaluate(r=>sessionStorage.setItem('waypoint-form-vision',JSON.stringify(r)), receipt);
        server.child.stdin.end();
        assert.equal((await server.child.done)[0],0);
        const nextServer = await startWorkspace();
        assert.ok(nextServer.token !== server.token, 'Launch token was reused');
        current.portChanged = server.origin !== nextServer.origin;
        server = nextServer;
        await page.goto(server.origin + '/#' + server.token);
        assert.equal(await queue('reopened'),before);
        // Exercise same-origin tab storage even when the OS issued a new port.
        if (current.portChanged) {
          assert.equal(await page.evaluate(()=>sessionStorage.getItem('waypoint-form-vision')),null);
          await page.evaluate(r=>sessionStorage.setItem('waypoint-form-vision',JSON.stringify(r)), receipt);
          await page.reload();
        }
        await page.getByText(/This visual check is no longer active/).waitFor();
        const buttons = page.locator('#application-job > button');
        await buttons.nth(1).waitFor();
        const [first, second] = await buttons.evaluateAll(items => items.map(item => item.getBoundingClientRect().toJSON()));
        assert.ok(second.top >= first.bottom + 4 || second.left >= first.right + 4);
        await screenshot('retired');
        assert.equal(await page.evaluate(()=>sessionStorage.getItem('waypoint-form-vision')),null);
        assert.equal(current.polls,1);
        assert.equal(await page.getByText('Retry recovering visual review').count(),0);
        current.settled = current.reopened = true;
      } catch(error) {
        await screenshot('failed').catch(()=>{});
        throw error;
      }
      return;
    }
    if (live) {
      try {await live.exercise(page, current, file);}
      catch (error) {
        await page.screenshot({path:file('failed.png')}).catch(()=>{});
        throw error;
      }
      return;
    }
    await stop.waitFor();
    await screenshot('initial');
    assert.equal(await stop.count(), 1);
    current.initial = await stop.boundingBox();
    current.exposed = await stop.evaluate(el => {
      const rect = el.getBoundingClientRect();
      return [rect.top + 4, rect.bottom - 4].every(y =>
        el.contains(document.elementFromPoint(rect.x + rect.width / 2, y)));
    });
    assert.ok(current.exposed, 'The stop control is covered');
    assert.ok(current.initial.y >= 0 && current.initial.y + current.initial.height <= height);
    assert.ok(current.initial.x >= 0 && current.initial.x + current.initial.width <= width);
    if (!current.polls) await page.waitForRequest(r => r.url().endsWith('/open-link-status'));
    await stop.click();
    await panel.getByText(/not confirmed/).waitFor();
    assert.ok(await stop.isEnabled());
    const retried = page.waitForResponse(r => r.url().endsWith('/navigation-cancel'));
    await stop.click();
    await retried;
    await panel.getByText(replies.repeated.status === 'finished'
      ? 'Checking the result…' : 'Stopping page review…').waitFor();
    const stale = page.waitForResponse(r => r.url().endsWith('/open-link-status'));
    delayed.resolve();
    await stale;
    assert.ok(await stop.isDisabled());
    await page.reload();
    await stop.waitFor();
    await screenshot('restored');
    current.restoredDisabled = await stop.isDisabled();
    assert.ok(current.restoredDisabled, 'Stop was lost across reload');
    assert.equal(await page.getByRole('button', {name:'Resume pending navigation'}).count(), 0);
    finishing = true;
    await page.getByText(replies.result.error, {exact: true}).waitFor();
    await stop.waitFor({state: 'detached'});
    assert.equal(await page.evaluate(() => sessionStorage.getItem('waypoint-form-navigation')), null);
    await screenshot('settled');
    await page.reload();
    await page.waitForLoadState('networkidle');
    assert.equal(await stop.count(), 0);
    assert.equal(current.stops, 2);
    assert.equal(current.settled, true);
    await checkEditors(page,current,screenshot);
  } finally {
    clearTimeout(releaseBy);
    delayed.resolve();
    await context.close();
  }
}

(async () => {
  let browser;
  try {
    const server = standalone ? null : live ? await live.server : await startWorkspace();
    browser = await isolatedBrowser({start, python, worker, result, file, chromium});
    if (contactScope) await require('./qualify-contact-scope.cjs').checkContacts(browser, file, result);
    else if (comparisonOrder) await require('./qualify-comparison-order.cjs').checkOrder(browser, file, result);
    else if (formPanel) result.cases = await require('../../../tools/qualify_form_development_panel.cjs')
      .checkPanel(browser, panel, folder);
    else if (savedHandoff) await require('./qualify-saved-handoff.cjs').checkHandoff(browser, file, result);
    else if (careerRedraw) await require('./qualify-career-redraw.cjs').checkCareer(browser, file, result);
    else if (restart) await check(browser, server, 1440, 900);
    else if (live && server.narrow) await check(browser, server, 390, 844);
    else if (live) await check(browser, server, 1440, 900);
    else for (const size of [[1440, 900], [390, 844]]) await check(browser, server, ...size);
  } finally {
    try {await browser?.close();}
    finally {
      for (const child of children) if (child.stdin.writable) child.stdin.end();
      const exits = await Promise.all(children.map(child => child.done));
      save();
      result.exits = exits.map(([code]) => code);
      live?.close();
      save();
    }
  }
  assert.deepEqual(result.exits, restart ? [0,0,0] : standalone || live ? [0] : [0, 0]);
  assert.deepEqual(result.errors, []);
  assert.equal(result.closed.cleanup_complete, true);
})().catch(error => {
  if (live) result.errors.push(error.name + ': ' + error.message.split('\n')[0].slice(0,160).replace(/[0-9a-f]{64}/g, '[private]'));
  save();
  console.error(error.stack?.replace(/[0-9a-f]{64}/g, '[private]'));
  process.exitCode = 1;
});
