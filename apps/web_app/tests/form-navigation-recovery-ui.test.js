const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const navigationPointer = source.split('\n').find(line => line.startsWith('function pendingFormNavigation()'));
const recoverNavigation = source.split('\n').find(line => line.startsWith('function recoverNavigationPointer('));
const start = source.indexOf('let reviewRecoveryRequest =');
const end = source.indexOf('\nrecoverReviewSession();', start);
assert.ok(navigationPointer && recoverNavigation && start >= 0 && end > start);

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

const panel = {childElementCount: 1, replaceChildren() {}, append() {}};
const resumed = [];
const inspectionKey = 'waypoint-form-inspection';
function element(tag, text) {
  return {tag, text, addEventListener(_event, fn) { this.fn = fn; }, click() { this.fn(); }};
}
values.clear();
Object.assign(context, {
  document: {querySelector: () => panel},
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
  followFormNavigation: async (task, job) => { resumed.push([task, job]); },
  followFormInspection: async () => {},
  notify: message => { throw Error(message); },
  reviewQueue: ['job', 'next'],
  saveReviewQueue() {},
});
const run = vm.runInNewContext(`${source.slice(start, end)}\nrecoverReviewSession`, context);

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
  await run();
  await run();
  assert.deepEqual(context.reviewQueue, ['next']);
  assert.equal(values.has(inspectionKey), false);
  assert.equal(values.has('waypoint-form-navigation'), false);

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
  console.log('Form review recovery keeps exact inspection and navigation state.');
})().catch(error => { console.error(error); process.exitCode = 1; });
