const assert = require('node:assert/strict');
const fs = require('node:fs');
const test = require('node:test');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('function setupStorageFolder(form, info)');
const end = source.indexOf('\nsetupStorageFolder(document', start);
assert.ok(start >= 0 && end > start);

const before = {active: 'active folder', configured: 'old folder', process_override: false};
const flush = () => new Promise(setImmediate);

function fixture(handler) {
  const events = {}, calls = [], notifications = [];
  const path = {value: '', disabled: false, addEventListener(type, callback) { events[type] = callback; }};
  const button = {disabled: false};
  const form = {elements: {path}, querySelector: () => button,
    addEventListener(type, callback) { events[type] = callback; }};
  const info = {textContent: 'Checking storage location…'};
  const storage = vm.runInNewContext(`(${source.slice(start, end)})`, {
    api: async (route, body) => { calls.push([route, body.path]); return handler(route, body); },
    notify: message => notifications.push(message),
  });
  storage(form, info);
  return {path, button, info, calls, notifications,
    edit(value) { path.value = value; events.input(); },
    save: () => events.submit({preventDefault() {}})};
}

test('the process override displays the workspace and prevents saving', async () => {
  const ui = fixture(() => ({active: 'isolated', configured: 'isolated', process_override: true}));
  await flush();
  assert.match(ui.info.textContent, /Active temporary workspace: isolated/);
  assert.equal(ui.path.value, 'isolated');
  assert.equal(ui.path.disabled, true);
  assert.equal(ui.button.disabled, true);
  await ui.save();
  assert.deepEqual(ui.calls, [['/api/storage/status', undefined]]);
});

test('a delayed startup status preserves the folder typed during the read', async () => {
  let resolveRead;
  const ui = fixture(() => new Promise(resolve => { resolveRead = resolve; }));
  ui.edit('requested folder');
  resolveRead(before);
  await flush();
  assert.equal(ui.path.value, 'requested folder');
  assert.match(ui.info.textContent, /Active: active folder · Configured: old folder/);
  assert.equal(ui.path.disabled, false);
  assert.equal(ui.button.disabled, false);
});

test('the save reply confirms the actual configured folder without another status request', async () => {
  let reads = 0;
  const ui = fixture(route => {
    if (route === '/api/storage/configure') return {configured: 'normalized folder', restart_required: true};
    if (++reads === 1) return before;
    throw new Error('Lost storage status reply');
  });
  await flush();
  assert.equal(ui.path.value, 'old folder');
  ui.edit(' requested folder ');
  await ui.save();
  assert.deepEqual(ui.calls, [['/api/storage/status', undefined], ['/api/storage/configure', 'requested folder']]);
  assert.equal(ui.path.value, 'normalized folder');
  assert.match(ui.info.textContent, /Active: active folder · Configured: normalized folder/);
  assert.match(ui.notifications[0], /Folder saved/);
  assert.equal(ui.button.disabled, false);
});

test('an earlier status and a repeated submit preserve the confirmed folder and the newer edit', async () => {
  let resolveRead, resolveSave;
  const ui = fixture(route => new Promise(resolve => {
    if (route === '/api/storage/status') resolveRead = resolve;
    else resolveSave = resolve;
  }));
  ui.edit('first requested folder');
  const saving = ui.save();
  assert.equal(ui.button.disabled, true);
  ui.edit('second requested folder');
  await ui.save();
  resolveSave({configured: 'saved first folder', restart_required: true});
  await saving;
  resolveRead(before);
  await flush();
  assert.deepEqual(ui.calls, [['/api/storage/status', undefined], ['/api/storage/configure', 'first requested folder']]);
  assert.equal(ui.path.value, 'second requested folder');
  assert.match(ui.info.textContent, /Active: active folder · Configured: saved first folder/);
  assert.equal(ui.notifications.length, 1);
  assert.equal(ui.button.disabled, false);
});

test('a late startup error leaves the confirmed folder visible', async () => {
  let rejectRead;
  const ui = fixture(route => route === '/api/storage/status'
    ? new Promise((_, reject) => { rejectRead = reject; })
    : {configured: 'confirmed folder', restart_required: true});
  ui.edit('requested folder');
  await ui.save();
  rejectRead(new Error('Lost startup status'));
  await flush();
  assert.match(ui.info.textContent, /Configured: confirmed folder/);
  assert.equal(ui.path.value, 'confirmed folder');
  assert.equal(ui.notifications.length, 1);
});

test('an incomplete save reply leaves the requested folder available to retry', async () => {
  let attempts = 0;
  const ui = fixture(route => {
    if (route === '/api/storage/status') return before;
    return ++attempts === 1 ? {configured: 'requested folder'} : {configured: 'confirmed folder', restart_required: true};
  });
  await flush();
  ui.edit('requested folder');
  await ui.save();
  assert.match(ui.notifications[0], /save response was incomplete/);
  assert.match(ui.info.textContent, /Configured: old folder/);
  assert.equal(ui.path.value, 'requested folder');
  assert.equal(ui.button.disabled, false);
  await ui.save();
  assert.equal(ui.path.value, 'confirmed folder');
  assert.match(ui.info.textContent, /Configured: confirmed folder/);
  assert.match(ui.notifications[1], /Folder saved/);
});
