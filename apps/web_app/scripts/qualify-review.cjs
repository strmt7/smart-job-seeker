// Owned Windows-only test. No browser listener or public network access.
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const {spawn} = require('node:child_process');
const {once} = require('node:events');
const {createHash} = require('node:crypto');
const {createInterface} = require('node:readline');
const [folder, executable, playwright, python, worker] = process.argv.slice(2);
assert.equal(process.env.WAYPOINT_REVIEW_CONTAINED, '1', 'Run tools/qualify_review_ui.py');
const {chromium} = require(playwright);
const file = name => path.join(folder, name);
const recording = fs.existsSync(file('replay.private.json'))
  ? JSON.parse(fs.readFileSync(file('replay.private.json'))) : null;
const result = {cases: [], errors: [], routes: new Set(), assets: {}};
const save = () => fs.writeFileSync(file('results.private.json'),
  JSON.stringify({...result, routes: [...result.routes]}, null, 2));
const children = [];
const readRoutes = new Set([
  'GET /', 'GET /api/state', 'GET /api/tool-status', 'GET /api/native-model-preferences',
  'GET /api/model-status', 'GET /api/runtime-start/active', 'GET /api/model-install/active',
  ...['letter/export-pending', 'search-plan/pending', 'discover/pending', 'gmail/status',
    'storage/status', 'documents/convert-pdf-pending', 'web-search/selection', 'web-search/pending',
    'web-search/batch-pending', 'application-check/pending', 'listing-inspect/pending',
    'documents/edit-template-pending', 'draft/pending', 'form/recapture-pending',
    'tools-setup/pending', 'pdf-setup/pending', 'pdf-probe/pending'].map(name => 'POST /api/' + name),
]);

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
    WAYPOINT_WORKSPACE_DIR: file('workspace')};
  for (const key of ['APPDATA', 'LOCALAPPDATA', 'TEMP', 'TMP', 'USERPROFILE']) {
    env[key] = file(key);
    fs.mkdirSync(env[key]);
  }
  const server = start(executable, ['--headless'], env);
  return new Promise((resolve, reject) => {
    let output = '';
    server.stdout.on('data', chunk => {
      output += chunk;
      if (output.length > 65536) return reject(Error('Workspace startup output limit'));
      const match = output.match(/(http:\/\/127\.0\.0\.1:\d+)\/#([a-f0-9]{64})/);
      if (match) {
        server.stdout.removeAllListeners('data');
        server.stdout.resume();
        resolve({origin: match[1], token: match[2]});
      }
    });
    server.done.then(() => reject(Error('Workspace stopped during startup')));
  });
}

// Playwright's transport overload accepts CDP messages without a port or WebSocket.
async function isolatedBrowser() {
  const child = start(python, ['-I', '-B', worker]);
  const send = message => child.stdin.write(JSON.stringify(message) + '\n');
  const transport = {
    send({id, method, params, sessionId}) {
      result.lastCommand = {id, method, attached: Boolean(sessionId)};
      send({id, method, params: params ?? {}, ...(sessionId ? {sessionId} : {})});
    },
    close() {if (child.stdin.writable) child.stdin.end('{"op":"close"}\n');},
  };
  const lines = createInterface({input: child.stdout});
  const ready = new Promise((resolve, reject) => {
    lines.on('line', line => {
      const event = JSON.parse(line);
      if (event.type === 'ready') resolve(event);
      else if (event.type === 'closed') result.closed = event;
      else if (event.type) {
        result.errors.push(event.code || event.type);
        reject(Error('Unexpected isolation event'));
      } else transport.onmessage?.(event);
    });
    child.done.then(() => {
      transport.onclose?.();
      reject(Error('Isolated engine exited before readiness'));
    });
  });
  send(JSON.parse(fs.readFileSync(file('browser.private.json'))));
  result.ready = await ready;
  assert.equal(result.ready.appcontainer, true);
  assert.equal(result.ready.capabilities, 0);
  assert.equal(result.ready.network_isolation.loopback_exempt, false);
  return chromium.connectOverCDP(transport, {timeout: 15000});
}

async function check(browser, server, width, height) {
  const current = {width, height, polls: 0, stops: 0, settled: false};
  result.cases.push(current);
  const context = await browser.newContext({viewport: {width, height}, serviceWorkers: 'block'});
  const page = await context.newPage();
  page.setDefaultTimeout(7500);
  page.on('pageerror', error => result.errors.push(error.name));
  page.on('console', message => {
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
      if (routeKey === 'POST /api/form/session-status') {
        return await route.fulfill({json: current.settled ? replies.after
          : current.stops ? replies.stopping : replies.before});
      }
      if (['POST /api/form/navigation-cancel','POST /api/form/open-link-status'].includes(routeKey)) {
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
      assert.ok(readRoutes.has(routeKey) || /^GET \/[a-z-]+\.(js|css)$/.test(routeKey), routeKey);
      const slot = next++ % connections.length;
      const fetch = connections[slot].then(() => route.fetch({
        headers: {'X-Workspace-Token': server.token, Origin: origin}, maxRedirects: 0, timeout: 5000}));
      connections[slot] = fetch.then(() => undefined, () => undefined);
      const response = await fetch;
      try {
        assert.equal(response.status(), 200, routeKey);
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
    await page.goto(server.origin + '/');
    assert.equal(await page.title(), 'Smart Jobseeker');
    assert.equal(new URL(page.url()).origin, server.origin);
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
  } finally {
    clearTimeout(releaseBy);
    delayed.resolve();
    await context.close();
  }
}

(async () => {
  let browser;
  try {
    const server = await startWorkspace();
    browser = await isolatedBrowser();
    for (const size of [[1440, 900], [390, 844]]) await check(browser, server, ...size);
  } finally {
    try {await browser?.close();}
    finally {
      for (const child of children) if (child.stdin.writable) child.stdin.end();
      const exits = await Promise.all(children.map(child => child.done));
      save();
      result.exits = exits.map(([code]) => code);
      save();
    }
  }
  assert.deepEqual(result.exits, [0, 0]);
  assert.deepEqual(result.errors, []);
  assert.equal(result.closed.cleanup_complete, true);
})().catch(error => {
  save();
  console.error(error.stack?.replace(/[0-9a-f]{64}/g, '[private]'));
  process.exitCode = 1;
});
