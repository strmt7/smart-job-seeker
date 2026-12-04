const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const {test} = require('node:test');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const textCheck = source.split('\n').find(line => line.startsWith('function templateTextCheck('));
const coverage = source.match(/^function pdfExtractionCoverageNotice\(coverage\) \{[\s\S]*?^\}/m)?.[0];
const startupStart = source.indexOf('let templateEditRecovering=false;');
const startupEnd = source.indexOf('\nvoid recoverPendingTemplateEdit()', startupStart);
assert.ok(textCheck && coverage && startupStart >= 0 && startupEnd > startupStart);
const startupCode = source.slice(startupStart, startupEnd);
const archiveCode = source.slice(source.indexOf('const templateArchiveKey'), source.indexOf('function templateTextCheck'));
const editKey = 'waypoint-template-edit';
const archiveKey = 'waypoint-template-archive';

function tabStorage(storage) {
  return {
    getItem: key => storage.get(key) ?? null,
    setItem: (key, value) => storage.set(key, value),
    removeItem: key => storage.delete(key),
  };
}

async function activeEditFixture(active, saved) {
  const storage = new Map(saved ? [[editKey, saved]] : []);
  const calls = [];
  const notices = [];
  const recover = vm.runInNewContext(`${coverage}\n${textCheck}\n${startupCode}; recoverPendingTemplateEdit`, {
    templateArchiveKey: archiveKey,
    sessionStorage: tabStorage(storage),
    api: async path => {
      calls.push(path);
      return {task_id: active};
    },
    followTemplateEdit: async task => {
      calls.push(task);
      storage.delete(editKey);
      return {pdf_name: 'fixture.pdf'};
    },
    refreshDocumentLibrary: async () => {},
    notify: text => notices.push(text),
  });
  return {result: await recover(), calls, notices, storage};
}

test('Reload follows the active template edit and falls back to the saved tab task', async () => {
  const current = await activeEditFixture('new-task', 'old-task');
  assert.equal(current.result, true);
  assert.deepEqual(current.calls, ['/api/documents/edit-template-pending', 'new-task']);
  assert.equal(current.storage.size, 0);
  assert.equal(current.notices.length, 1);
  const saved = await activeEditFixture(null, 'saved-task');
  assert.equal(saved.calls[1], 'saved-task');
  assert.equal((await activeEditFixture(null, null)).result, false);
});

function archiveFixture(storage, replies) {
  const control = {hidden: true, disabled: false};
  const status = {textContent: ''};
  const calls = [];
  const context = {
    sessionStorage: tabStorage(storage),
    document: {querySelector: selector => selector === '#resume-template-archive' ? control : status},
    setTimeout: resolve => resolve(),
    api: async (path, body) => {
      calls.push([path, body.task_id]);
      const reply = replies.shift();
      if (reply instanceof Error) throw reply;
      return reply;
    },
  };
  const actions = vm.runInNewContext(`${archiveCode}\n${startupCode}
    ({followTemplateEdit, retryTemplateArchive, updateTemplateArchiveControl, recoverPendingTemplateEdit})`, context);
  return {control, status, calls, ...actions};
}

test('A published edit keeps only the job record retry across reload', async () => {
  const task = 'reviewed-edit';
  const storage = new Map([[editKey, task]]);
  const waiting = {status: 'complete', record_saved: false, record_retryable: true, pdf_id: 'saved-pdf'};
  const first = archiveFixture(storage, [{status: 'running'}, waiting]);
  assert.equal((await first.followTemplateEdit(task)).pdf_id, 'saved-pdf');
  assert.equal(storage.has(editKey), false);
  assert.equal(storage.get(archiveKey), task);
  assert.equal(first.control.hidden, false);

  const reloaded = archiveFixture(storage, [waiting, {status: 'complete', record_saved: true}, {archive_task_id: null}]);
  reloaded.updateTemplateArchiveControl();
  assert.equal(reloaded.control.hidden, false);
  await reloaded.retryTemplateArchive();
  assert.match(reloaded.status.textContent, /try again/);
  assert.equal(reloaded.control.hidden, false);
  await reloaded.retryTemplateArchive();
  assert.equal(reloaded.control.hidden, true);
  assert.equal(reloaded.control.disabled, false);
  assert.equal(storage.has(archiveKey), false);
  assert.equal(reloaded.status.textContent, 'Job record saved for the edited template.');
  assert.deepEqual(reloaded.calls, [
    ['/api/documents/edit-template-status', task],
    ['/api/documents/edit-template-status', task],
    ['/api/documents/edit-template-pending', undefined],
  ]);
});

test('Retry leaves the active edit alone and explains when its saved files remain', async () => {
  const storage = new Map([[editKey, 'new-edit'], [archiveKey, 'old-edit']]);
  const fixture = archiveFixture(storage, [new Error('Network failed'), new Error('Template edit not found'),
    {archive_task_id: null}]);
  await fixture.retryTemplateArchive();
  assert.equal(fixture.control.hidden, false);
  await fixture.retryTemplateArchive();
  assert.equal(fixture.control.hidden, true);
  assert.equal(storage.get(editKey), 'new-edit');
  assert.match(fixture.status.textContent, /edited files are still saved/);
});

test('Retry presents the next pending job record without reloading the document library', async () => {
  const storage = new Map([[archiveKey, 'latest-edit']]);
  const saved = {status: 'complete', record_saved: true};
  const fixture = archiveFixture(storage, [
    saved, {archive_task_id: 'earlier-edit'}, saved, {archive_task_id: null},
  ]);
  await fixture.retryTemplateArchive();
  assert.equal(storage.get(archiveKey), 'earlier-edit');
  assert.equal(fixture.control.hidden, false);
  assert.match(fixture.status.textContent, /Another template job record/);
  await fixture.retryTemplateArchive();
  assert.equal(storage.has(archiveKey), false);
  assert.equal(fixture.control.hidden, true);
  assert.deepEqual(fixture.calls, [
    ['/api/documents/edit-template-status', 'latest-edit'],
    ['/api/documents/edit-template-pending', undefined],
    ['/api/documents/edit-template-status', 'earlier-edit'],
    ['/api/documents/edit-template-pending', undefined],
  ]);
});

test('A fresh app page restores the workspace archive pointer, including after a stale tab record', async () => {
  const storage = new Map([[archiveKey, 'stale-tab-record']]);
  const fixture = archiveFixture(storage, [{task_id: null, archive_task_id: 'saved-edit'},
    {task_id: null, archive_task_id: null}]);
  assert.equal(await fixture.recoverPendingTemplateEdit(), false);
  assert.equal(storage.has(editKey), false);
  assert.equal(storage.get(archiveKey), 'saved-edit');
  assert.equal(fixture.control.hidden, false);
  assert.equal(await fixture.recoverPendingTemplateEdit(), false);
  assert.equal(storage.has(archiveKey), false);
  assert.equal(fixture.control.hidden, true);
});

test('A late pending lookup preserves a newer publication in the tab', async () => {
  const storage = new Map([[archiveKey, 'first-edit']]);
  let release;
  const pending = new Promise(resolve => { release = resolve; });
  const fixture = archiveFixture(storage, [{status: 'complete', record_saved: true}, pending]);
  const retry = fixture.retryTemplateArchive();
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(fixture.calls.length, 2);
  storage.set(archiveKey, 'new-edit');
  fixture.updateTemplateArchiveControl();
  release({archive_task_id: 'older-pending'});
  await retry;
  assert.equal(storage.get(archiveKey), 'new-edit');
  assert.equal(fixture.control.hidden, false);
  assert.match(fixture.status.textContent, /still needs to be saved/);
});

test('A failed queue lookup keeps the confirmed result and the retry available', async () => {
  const storage = new Map([[archiveKey, 'finished-edit']]);
  const saved = {status: 'complete', record_saved: true};
  const fixture = archiveFixture(storage, [saved, new Error('Network failed'), saved, {archive_task_id: null}]);
  await fixture.retryTemplateArchive();
  assert.match(fixture.status.textContent, /Job record saved.*Pending records could not be checked/);
  assert.equal(storage.get(archiveKey), 'finished-edit');
  assert.equal(fixture.control.disabled, false);
  await fixture.retryTemplateArchive();
  assert.equal(fixture.status.textContent, 'Job record saved for the edited template.');
  assert.equal(fixture.control.hidden, true);
});
