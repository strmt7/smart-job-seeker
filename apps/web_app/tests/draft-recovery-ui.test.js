const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const {webcrypto} = require('node:crypto');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('let draftFollowing=false;');
const end = source.indexOf('\nfunction showLetter(', start);
const requestId = source.match(/^function newDraftRequestId\(\) \{[\s\S]*?^\}/m)?.[0];
assert.ok(start >= 0 && end > start && requestId);

async function fixture(active, saved, outcome, duringPoll, onStart, unsaved) {
  const storage = new Map(saved ? [['waypoint-draft', JSON.stringify(saved)]] : []);
  if (unsaved) storage.set('waypoint-unsaved-draft', JSON.stringify(unsaved));
  const calls = [], shown = [], history = [], notifications = [], saveNotices = [];
  const context = {
    sessionStorage: {
      getItem: key => storage.get(key) || null,
      setItem: (key, value) => storage.set(key, value),
      removeItem: key => storage.delete(key),
    },
    api: async (path, body) => {
      calls.push({ path, body });
      if (path === '/api/draft/pending') return typeof active === 'function' ? active(storage) : active;
      if (path === '/api/draft/start') return onStart(body);
      assert.equal(path, '/api/draft/status');
      duringPoll?.(storage);
      if (outcome instanceof Error) throw outcome;
      return outcome;
    },
    setTimeout: fn => fn(),
    crypto: webcrypto,
    draftPriorities: new Map([['saved-job', new Set(['reviewed-qualification'])]]),
    notify: message => notifications.push(message),
    recordSaveNotice: (_panel, task, job) => saveNotices.push({task, job}),
    showLetter: (job, draft, digest, task) => shown.push([job.title, draft, digest, task]),
    setWorkspaceView: view => assert.equal(view, 'applications'),
    document: { querySelector: () => ({ replaceChildren: (...nodes) => history.push(...nodes), append: node => history.push(node) }) },
    element: (_tag, text) => text,
  };
  const {recover, begin, redraft} = vm.runInNewContext(`${requestId}\n${source.slice(start, end)};
    showDraftSaveRetry = recordSaveNotice;
    ({recover: recoverPendingDraft, begin: startSelectedDraft, redraft: startTemplateRedraft})`, context);
  return { recover, begin, redraft, calls, shown, history, storage, notifications, saveNotices };
}

async function checkSaveRetry() {
  const start = source.indexOf('function showDraftSaveRetry(');
  const end = source.indexOf('\n}', start) + 2;
  assert.ok(start >= 0 && end > start);
  const document = {body: {}};
  const element = (tag, textContent = '') => ({
    tag, textContent, isConnected: true, hidden: false, children: [],
    setAttribute() {}, append(...children) { this.children.push(...children); },
    addEventListener(_, listener) { this.click = listener; },
    focus() { document.activeElement = this; },
  });
  const calls = [], cleared = [];
  const display = vm.runInNewContext(`${source.slice(start, end)}; showDraftSaveRetry`, {
    document, element, unsavedDraftKey: 'waypoint-unsaved-draft',
    clearPendingDraft: (...args) => cleared.push(args),
    api: async (path, body) => {
      calls.push({path, body: JSON.parse(JSON.stringify(body))});
      return {status: 'complete', job_id: calls.length === 1 ? 'other-job' : 'job', kind: 'cv', saved: true};
    },
  });
  const panel = {prepend(notice) { this.notice = notice; }};
  display(panel, 'task', 'job', 'cv');
  const [status, retry] = panel.notice.children;
  retry.focus();
  await retry.click();
  assert.match(status.textContent, /did not match/);
  assert.equal(retry.hidden, false);
  assert.deepEqual(cleared, []);
  await retry.click();
  assert.equal(status.textContent, 'Generated draft saved.');
  assert.equal(document.activeElement, status);
  assert.equal(retry.hidden, true);
  assert.deepEqual(cleared, [['task', 'job', 'waypoint-unsaved-draft']]);
  assert.deepEqual(calls, Array(2).fill({path: '/api/draft/status', body: {task_id: 'task', job_id: 'job', kind: 'cv'}}));
}

(async () => {
  const saved = { task: 'old', job: 'saved-job' };
  const active = { task_id: 'active-task', job_id: 'active-job' };
  const none = { task_id: null };
  const current = job => ({ status: 'complete', current: true, saved: true, job_id: job,
    job: { id: job, title: 'Current title', employer: 'Fixture' }, draft: 'reviewed text', digest: 'fictional' });
  let f = await fixture(active, saved, current(saved.job));
  assert.equal(await f.recover(), true);
  assert.deepEqual(f.shown, [['Current title', 'reviewed text', 'fictional', saved.task]]);
  assert.equal(f.calls[0].body.task_id, saved.task);
  assert.equal(f.calls[0].body.job_id, saved.job);
  assert.equal(f.calls.length, 1);
  assert.equal(f.storage.size, 0);

  f = await fixture(active, null, current(active.job_id));
  assert.equal(await f.recover(), true);
  assert.deepEqual(f.shown, [['Current title', 'reviewed text', 'fictional', active.task_id]]);
  assert.equal(f.calls[1].body.task_id, active.task_id);
  assert.equal(f.calls[1].body.job_id, active.job_id);
  assert.equal(f.storage.size, 0);

  f = await fixture(none, saved, { ...current(saved.job), current: false, draft: { paragraphs: [{text: 'Earlier draft text'}] } });
  assert.equal(await f.recover(), true);
  assert.deepEqual(f.shown, []);
  assert.ok(f.history.includes('Earlier draft text'));
  assert.equal(f.calls[0].body.task_id, saved.task);
  assert.equal(f.calls[0].body.job_id, saved.job);

  f = await fixture(none, saved, current('another-job'));
  await assert.rejects(f.recover(), /different job/);
  assert.deepEqual(f.shown, []);
  f = await fixture(none, saved, { ...current(saved.job), job: { id: 'another-job' } });
  await assert.rejects(f.recover(), /unavailable/);
  f = await fixture(none, saved, new Error('workspace busy'));
  await assert.rejects(f.recover(), /workspace busy/);
  assert.equal(f.storage.get('waypoint-draft'), JSON.stringify(saved));
  const later = { task: 'next', job: saved.job };
  f = await fixture(none, saved, new Error('Draft task not found'), storage => storage.set('waypoint-draft', JSON.stringify(later)));
  await assert.rejects(f.recover(), /Draft task not found/);
  assert.equal(f.storage.get('waypoint-draft'), JSON.stringify(later));
  f = await fixture(none, saved, new Error('Draft task not found'));
  await assert.rejects(f.recover(), /Draft task not found/);
  assert.equal(f.storage.size, 0);

  const cannotSave = {...current(saved.job), saved: false};
  f = await fixture(none, saved, cannotSave);
  assert.equal(await f.recover(), true);
  assert.deepEqual(f.saveNotices, [saved]);
  assert.equal(f.storage.get('waypoint-unsaved-draft'), JSON.stringify(saved));
  assert.equal(f.storage.has('waypoint-draft'), false);

  f = await fixture(active, null, current(saved.job), null, null, saved);
  assert.equal(await f.recover(), true);
  assert.deepEqual(f.calls.map(call => call.path), ['/api/draft/status']);
  assert.equal(f.calls[0].body.task_id, saved.task);
  assert.equal(f.calls[0].body.job_id, saved.job);
  assert.equal(f.storage.size, 0);

  f = await fixture(active, later, current(later.job), null, null, saved);
  assert.equal(await f.recover(), true);
  assert.equal(f.calls[0].body.task_id, later.task);
  assert.equal(f.storage.get('waypoint-unsaved-draft'), JSON.stringify(saved));

  f = await fixture(active, null, new Error('Draft task not found'), null, null, saved);
  await assert.rejects(f.recover(), /Draft task not found/);
  assert.equal(f.calls.length, 1);
  assert.equal(f.storage.size, 0);

  f = await fixture(none, null, null);
  assert.equal(await f.recover(), false);
  assert.equal(f.calls.length, 1);

  f = await fixture(storage => {
    storage.set('waypoint-draft', JSON.stringify(saved));
    return active;
  }, null, current(active.job_id));
  assert.equal(await f.recover(), false);
  assert.deepEqual(f.calls.map(call => call.path), ['/api/draft/pending']);
  assert.equal(f.storage.get('waypoint-draft'), JSON.stringify(saved));

  f = await fixture(active, null, current(saved.job), null, () => { throw new Error('Reply lost'); });
  const priorities = ['reviewed-second', 'reviewed-first'];
  await f.begin(saved.job, 'cv', priorities);
  assert.deepEqual(f.calls.map(call => call.path), ['/api/draft/start', '/api/draft/status']);
  assert.match(f.calls[0].body.request_id, /^b-[a-f0-9]{32}$/);
  assert.equal(f.calls[0].body.kind, 'cv');
  assert.deepEqual(f.calls[0].body.priority_ids, priorities);
  assert.equal(f.calls[1].body.task_id, f.calls[0].body.request_id);
  assert.equal(f.calls[1].body.job_id, saved.job);
  assert.equal(f.shown.length, 1);
  assert.equal(f.storage.size, 0);

  const busy = Object.assign(new Error('Another draft is running'), {httpStatus: 400});
  f = await fixture(active, null, current(active.job_id), null, () => { throw busy; });
  await assert.rejects(f.begin(saved.job, 'cv', []), /Another draft is running/);
  assert.deepEqual(f.calls.map(call => call.path), ['/api/draft/start']);
  assert.equal(f.shown.length, 0);
  assert.equal(f.storage.size, 0);

  const templateOptions = [
    {template_style_focus: 'An exact passage'},
    {reviewed_template_text: 'Checked page', template_reviewed: true},
    {template_scan_page: 3},
    {reviewed_template_text: 'Checked page', template_reviewed: true, retain_reviewed_pages: true, template_scan_page: 3},
  ];
  for (const options of templateOptions) {
    const button = {disabled: false};
    f = await fixture(active, null, current(saved.job), null, () => {
      assert.equal(button.disabled, true);
      throw new Error('Reply lost');
    });
    await f.redraft(button, saved.job, 'cv', 'source-draft', options);
    assert.deepEqual(f.calls.map(call => call.path), ['/api/draft/start', '/api/draft/status']);
    const {request_id: task, ...payload} = JSON.parse(JSON.stringify(f.calls[0].body));
    assert.match(task, /^b-[a-f0-9]{32}$/);
    assert.deepEqual(payload, {...options, template_draft_id: 'source-draft', id: saved.job,
      kind: 'cv', priority_ids: ['reviewed-qualification']});
    assert.equal(f.calls[1].body.task_id, task);
    assert.equal(f.calls[1].body.job_id, saved.job);
    assert.equal(f.shown.length, 1);
    assert.equal(button.disabled, false);
    assert.deepEqual(f.notifications, []);
  }

  f = await fixture(active, null, current(active.job_id), null, () => { throw busy; });
  const refusedButton = {disabled: false};
  await f.redraft(refusedButton, saved.job, 'cv', 'source-draft', templateOptions[0]);
  assert.deepEqual(f.calls.map(call => call.path), ['/api/draft/start']);
  assert.deepEqual(f.notifications, ['Another draft is running']);
  assert.equal(refusedButton.disabled, false);
  await checkSaveRetry();
  console.log('Draft recovery preserves the selected job, revision, historical view and pending retries.');
})().catch(error => { console.error(error); process.exitCode = 1; });
