const assert = require('node:assert/strict');
const fs = require('node:fs');
const test = require('node:test');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/runtime-setup.js', 'utf8');
const context = {};
vm.runInNewContext(source, context);

function fixture({lostStart = false, failed = false, repair = false, python = '',
  statusUnavailable = false, toolsUnavailable = false, holdPending = false, initialTask = null} = {}) {
  const storage = new Map();
  const calls = [];
  const info = {textContent: ''};
  const button = {disabled: false};
  const verified = 'C:/fictional/python.exe';
  const key = 'waypoint-pdf-setup';
  let submit;
  let active = initialTask;
  let resumePending;
  const form = {
    elements: {python: {value: python}, repair: {checked: repair}},
    addEventListener(_name, fn) { submit = fn; },
    querySelector: () => button,
  };
  const control = context.SmartJobseekerToolSetup.connectPdf({
    form, info,
    storage: {
      getItem: name => storage.get(name) || null,
      setItem: (name, value) => storage.set(name, value),
      removeItem: name => storage.delete(name),
    },
    wait: async () => {},
    async api(path, body) {
      calls.push(path);
      switch (path) {
        case '/api/pdf-setup/pending':
          assert.equal(JSON.stringify(body), '{}', 'Recovery uses the native POST route');
          if (holdPending) await new Promise(resolve => { resumePending = resolve; });
          return {task_id: active};
        case '/api/pdf-setup/start':
          assert.equal(body.python, python.trim());
          assert.equal(body.repair, repair && !python.trim());
          active = 'fixture';
          if (lostStart) throw new Error('Lost start response');
          return {task_id: active};
        case '/api/pdf-setup/status':
          assert.equal(body.task_id, initialTask || 'fixture');
          if (statusUnavailable) {
            statusUnavailable = false;
            throw new Error('Lost status response');
          }
          active = null;
          return failed ? {status: 'failed', error: 'No suitable Python was found'} : {status: 'complete', path: verified};
        case '/api/tool-status':
          if (toolsUnavailable) throw new Error('Tool status temporarily unavailable');
          return {pdf_python: verified};
        default:
          throw new Error(path);
      }
    },
  });
  return {
    storage, calls, info, button, key,
    open: control.recover,
    submit: () => submit({preventDefault() {}, currentTarget: form}),
    continuePending: () => resumePending(),
    starts: () => calls.filter(path => path === '/api/pdf-setup/start').length,
  };
}

test('setup and lost starts retain the exact task and respect the requested interpreter', async () => {
  for (const options of [{}, {lostStart: true}, {failed: true}, {repair: true},
    {repair: true, python: ' C:/fixture/python.exe '}]) {
    const ui = fixture(options);
    await ui.submit();
    assert.match(ui.info.textContent, options.failed ? /No suitable Python/ : /PDF tools ready/);
    assert.equal(ui.button.disabled, false);
    assert.equal(ui.storage.size, 0);
    assert.equal(ui.starts(), 1);
    assert.equal(ui.calls.filter(path => path === '/api/pdf-setup/pending').length, options.lostStart ? 2 : 1);
  }
});

test('a confirmed interpreter stays visible when the separate tool diagnostic is unavailable', async () => {
  const ui = fixture({toolsUnavailable: true});
  await ui.submit();
  assert.equal(ui.info.textContent, 'PDF tools ready: C:/fictional/python.exe');
  assert.equal(ui.storage.size, 0);
  assert.equal(ui.starts(), 1);
});

test('a lost status keeps the existing task and a retry collects the same receipt', async () => {
  const ui = fixture({statusUnavailable: true});
  await ui.submit();
  assert.equal(ui.info.textContent, 'Lost status response');
  assert.equal(ui.storage.get(ui.key), 'fixture');
  await ui.submit();
  assert.equal(ui.info.textContent, 'PDF tools ready: C:/fictional/python.exe');
  assert.equal(ui.starts(), 1);
  assert.equal(ui.storage.size, 0);
});

test('startup recovery owns the setup control until the previous task is collected', async () => {
  const ui = fixture({initialTask: 'previous', holdPending: true});
  const ready = ui.open();
  assert.equal(ui.button.disabled, true);
  await ui.submit();
  assert.equal(ui.starts(), 0);
  assert.equal(ui.button.disabled, true);
  ui.continuePending();
  await ready;
  assert.equal(ui.info.textContent, 'PDF tools ready: C:/fictional/python.exe');
  assert.equal(ui.starts(), 0);
  assert.equal(ui.button.disabled, false);
});

test('read-only PDF checks recover a lost start and status without downloading tools', async () => {
  const info = {textContent: ''};
  const button = {disabled: false};
  const form = {querySelector: () => button, addEventListener() {}};
  const values = new Map();
  const routes = [];
  let task = null;
  let blockedStatus = true;
  const probe = context.SmartJobseekerToolSetup.connectPdfProbe({
    form, info,
    storage: {
      getItem: key => values.get(key),
      setItem: (key, value) => values.set(key, value),
      removeItem: key => values.delete(key),
    },
    async api(route, input) {
      routes.push(route);
      if (route === '/api/pdf-probe/pending') return {task_id: task};
      if (route === '/api/pdf-probe/start') {
        task = 'older-check';
        throw new Error('Lost start response');
      }
      assert.equal(route, '/api/pdf-probe/status');
      assert.equal(input.task_id, 'older-check');
      if (blockedStatus) {
        blockedStatus = false;
        throw new Error('Lost status response');
      }
      return {status: 'complete', versions: {python: '3.13', pypdf: '7.0', pypdfium2: '5.15', pillow: '13.0'}};
    },
  });
  await probe.start();
  assert.equal(info.textContent, 'Lost status response');
  assert.equal(values.get('waypoint-pdf-probe'), 'older-check');
  await probe.start();
  assert.equal(info.textContent, 'Available locally: Python 3.13, pypdf 7.0, PDFium 5.15, Pillow 13.0.');
  assert.equal(values.size, 0);
  assert.deepEqual(routes, ['/api/pdf-probe/pending', '/api/pdf-probe/start', '/api/pdf-probe/pending',
    '/api/pdf-probe/status', '/api/pdf-probe/status']);
});
