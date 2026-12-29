const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const navigationPointer = source.match(/^function pendingFormNavigation\([^]*?^}/m)?.[0];
const recoverNavigation = source.match(/^function recoverNavigationPointer\([^]*?^}/m)?.[0];
const settle = source.match(/^function settleFormReviewPointers\([^]*?^}/m)?.[0];
const closeReview = source.match(/^async function closeFormReviewSession\([^]*?^}/m)?.[0];
const start = source.indexOf('let reviewRecoveryRequest =');
const end = source.indexOf('\nvoid restorePendingReviewWork();', start);
assert.ok(navigationPointer && recoverNavigation && settle && closeReview && start >= 0 && end > start);

const values = new Map();
const sessionStorage = {
  getItem: key => values.get(key) || null,
  setItem: (key, value) => values.set(key, value),
  removeItem: key => values.delete(key),
};
const context = {sessionStorage};
const recover = vm.runInNewContext(`${navigationPointer}\n${recoverNavigation}\nrecoverNavigationPointer`, context);
assert.equal(recover({active: false, navigation: {task: 'fictional-task', job: 'fictional-job'}}), true);
assert.deepEqual(JSON.parse(values.get('waypoint-form-navigation')), {task: 'fictional-task', job: 'fictional-job'});
recover({active: false, navigation: {task: 'new-task', job: 'new-job'}});
assert.deepEqual(JSON.parse(values.get('waypoint-form-navigation')), {task: 'new-task', job: 'new-job'});
assert.equal(recover({active: true, navigation: {task: 'ignored', job: 'ignored'}}), false);
assert.equal(JSON.parse(values.get('waypoint-form-navigation')).task, 'new-task');

const panel = {
  children: [],
  replaceChildren(...children) { this.children = children; },
  append(...children) { this.children.push(...children); },
};
const previewNotices = [];
const preview = {dataset: {}, before: node => previewNotices.push(node)};
const resumed = [];
const inspectionKey = 'waypoint-form-inspection';
function element(tag, text) {
  return {tag, text, setAttribute() {}, addEventListener(_event, fn) { this.fn = fn; }, click() { this.fn(); }};
}
values.clear();
Object.assign(context, {
  document: {querySelector: selector => selector === '#form-preview .form-session-content' ? preview : panel},
  element,
  api: async () => ({active: false, navigation: {task: 'lost-response', job: 'job'}}),
  reviewSessionChecked: false,
  activeReviewSession: null,
  pendingFormInspection: () => JSON.parse(values.get(inspectionKey) || 'null'),
  recoverInspectionPointer() {},
  setWorkspaceView() {},
  renderReviewQueue() {},
  formNavigationFollowing: false,
  formInspectionFollowing: false,
  reviewQueueBusy: false,
  restorePendingFormInspection: async () => { throw Error('Inspection status must wait for active review recovery'); },
  followFormNavigation: async (task, job) => { resumed.push([task, job]); },
  followFormInspection: async () => {},
  notify: message => { throw Error(message); },
  reviewQueue: ['job', 'next'],
  reviewQueueRead: null, saveReviewQueue(ids, inspection) { assert.equal(ids[0], inspection.job); ids.shift(); },
  syncSavedReviewList: async () => {},
});
const sync = source.match(/^function syncReviewSelection\([^]*?^}/m)[0];
const {run, startup} = vm.runInNewContext(`${sync}\n${settle}\n${closeReview}\n${source.slice(start, end)}\n({run: recoverReviewSession, startup: restorePendingReviewWork})`, context);

(async () => {
  await run();
  await new Promise(resolve => setImmediate(resolve));
  assert.deepEqual(resumed, [['lost-response', 'job']]);

  const pending = {task: 'exact-inspection', job: 'job', queued: true};
  const navigation = {task: 'exact-navigation', job: 'job'};
  values.set(inspectionKey, JSON.stringify(pending));
  values.set('waypoint-form-navigation', JSON.stringify(navigation));
  const active = {active: true, session_id: 'current-session', job_id: 'job'};
  context.activeReviewSession = active.session_id;
  context.api = async () => ({...active, inspection_task_id: 'different-inspection', navigation_task_id: 'different-navigation'});
  await run();
  assert.deepEqual(context.reviewQueue, ['job', 'next']);
  assert.deepEqual(JSON.parse(values.get(inspectionKey)), pending);
  assert.deepEqual(JSON.parse(values.get('waypoint-form-navigation')), navigation);

  context.api = async () => ({...active, inspection_task_id: pending.task, navigation_task_id: navigation.task});
  context.reviewQueueBusy = true;
  await startup();
  assert.equal(context.reviewQueueBusy, false);
  assert.deepEqual(resumed, [['lost-response', 'job']]);
  assert.deepEqual(context.reviewQueue, ['job', 'next']);
  assert.deepEqual(JSON.parse(values.get(inspectionKey)), pending);
  assert.deepEqual(JSON.parse(values.get('waypoint-form-navigation')), navigation);
  assert.ok(panel.children.some(node => node.text === 'Resume current review'));
  preview.dataset.sessionId = active.session_id;
  await run();
  await run();
  assert.deepEqual(context.reviewQueue, ['next']);
  assert.equal(values.has(inspectionKey), false);
  assert.equal(values.has('waypoint-form-navigation'), false);

  delete preview.dataset.sessionId;
  context.reviewQueue = ['job', 'next'];
  values.set(inspectionKey, JSON.stringify(pending));
  values.set('waypoint-form-navigation', JSON.stringify(navigation));
  await run();
  const status = context.api;
  const failedClose = [];
  context.notify = message => failedClose.push(message);
  context.api = async route => route === '/api/form/close' ? {} : status();
  await panel.children.find(node => node.text === 'Close current review').fn();
  assert.equal(context.activeReviewSession, active.session_id);
  assert.deepEqual(context.reviewQueue, ['job', 'next']);
  assert.deepEqual(JSON.parse(values.get(inspectionKey)), pending);
  assert.deepEqual(JSON.parse(values.get('waypoint-form-navigation')), navigation);
  assert.ok(failedClose.some(message => message.includes('close reply was incomplete')));

  context.api = async route => route === '/api/form/close' ? {ok: true} : status();
  await panel.children.find(node => node.text === 'Close current review').fn();
  assert.deepEqual(context.reviewQueue, ['job', 'next']);
  assert.equal(values.has(inspectionKey), false);
  assert.equal(values.has('waypoint-form-navigation'), false);

  values.set(inspectionKey, JSON.stringify(pending));
  values.set('waypoint-form-navigation', JSON.stringify(navigation));
  context.api = status;
  await run();
  let closeAttempts = 0;
  let closeStatusReads = 0;
  context.api = async route => {
    if (route === '/api/form/close') { closeAttempts++; return {}; }
    if (++closeStatusReads === 1) throw Error('Interrupted status');
    return {active: false, inspection: null, navigation: null, recapture: {active: false}};
  };
  await panel.children.find(node => node.text === 'Close current review').fn();
  assert.equal(context.reviewSessionChecked, false);
  assert.equal(context.activeReviewSession, active.session_id);
  assert.deepEqual(JSON.parse(values.get(inspectionKey)), pending);
  await panel.children.find(node => node.text === 'Retry session check').fn();
  assert.equal(closeAttempts, 1);
  assert.equal(closeStatusReads, 2);
  assert.equal(context.activeReviewSession, null);
  assert.deepEqual(context.reviewQueue, ['job', 'next']);
  assert.equal(values.has(inspectionKey), false);
  assert.equal(values.has('waypoint-form-navigation'), false);
  assert.deepEqual(panel.children, []);

  const responses = [];
  context.api = () => new Promise(resolve => responses.push(resolve));
  const first = run();
  const second = run();
  responses[1]({...active, session_id: 'new-review', inspection_task_id: 'newer'});
  await second;
  responses[0](active);
  await first;
  assert.equal(context.activeReviewSession, 'new-review');

  const inFlight = run();
  context.activeReviewSession = 'review-opened-by-inspection';
  responses[2]({active: false});
  await inFlight;
  assert.equal(context.activeReviewSession, 'review-opened-by-inspection');

  for (const reply of [{}, {active: 'false'}, {active: true, session_id: active.session_id},
    {active: false, recapture: {active: true}}, {active: false, navigation: {task: 'owner-task', job: ''}},
    {active: false, inspection: {task: 'owner-task', job: active.job_id}}]) {
    context.api = async () => reply;
    await run();
    assert.equal(context.reviewSessionChecked, false);
    assert.equal(context.activeReviewSession, 'review-opened-by-inspection');
    assert.ok(panel.children.some(node => node.text === 'Retry session check'));
    assert.ok(panel.children.some(node => node.text.includes('session reply was incomplete')));
  }

  preview.dataset.sessionId = context.activeReviewSession;
  context.api = async () => ({active: false, recapture: {active: false}});
  await run();
  assert.equal(context.reviewSessionChecked, true);
  assert.equal(context.activeReviewSession, null);
  assert.equal(preview.disabled, true);
  assert.equal(previewNotices.length, 1);
  assert.ok(previewNotices[0].text.includes('no longer open'));

  values.set('waypoint-form-navigation', JSON.stringify(navigation));
  let sessionChecks = 0;
  context.api = async () => { sessionChecks++; return {active: false}; };
  context.followFormNavigation = async () => { throw Error('Navigation task not found'); };
  context.notify = message => assert.equal(message, 'Navigation task not found');
  await startup();
  assert.equal(sessionChecks, 2);
  assert.equal(values.has('waypoint-form-navigation'), false);
  assert.deepEqual(panel.children, []);
  console.log('Form review recovery keeps exact inspection and navigation state.');
})().catch(error => { console.error(error); process.exitCode = 1; });
