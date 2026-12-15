const assert = require('node:assert/strict');
const fs = require('node:fs');
const test = require('node:test');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const pointerStart = source.indexOf('let formNavigationFollowing=false;');
const pointerEnd = source.indexOf('\nfunction formRescanDifference', pointerStart);
const statusStart = source.indexOf('async function followFormNavigation(');
const statusEnd = source.indexOf('\nfunction attachmentNameNotice', statusStart);
const statusCheck = source.match(/^function checkedFormReviewStatus\([^]*?^}/m)?.[0];
assert.ok(statusCheck && pointerStart >= 0 && pointerEnd > pointerStart && statusStart >= 0 && statusEnd > statusStart);
const storageKey = 'waypoint-form-navigation';
const task = 'current-navigation';
const job = 'saved-role';
const completed = {status: 'complete', session_id: 'next-session', origin: 'https://example.invalid',
  fields: [], suggestions: [], manual_review: []};

function fixture(replies, beforePoll = null) {
  const calls = [], rendered = [];
  let progress;
  const panel = {append(node) { progress = node; }};
  const values = new Map([[storageKey, JSON.stringify({task, job})]]);
  const context = vm.createContext({
    document: {querySelector(selector) {assert.equal(selector, '#form-inspection-progress'); return panel;}},
    element: (tag, text) => ({
      tag, textContent: text, append(...nodes) {this.children = nodes;},
      scrollIntoView(options) {assert.equal(options.block, 'start');},
      addEventListener(event, handler) {this[event] = handler;},
      remove() {if (progress === this) progress = null;},
    }),
    api: async (route, body) => { calls.push({route, body}); return replies.shift(); },
    sessionStorage: {getItem: key => values.get(key), setItem: (key, value) => values.set(key, value),
      removeItem: key => values.delete(key)},
    setTimeout: callback => queueMicrotask(async () => {
      if (beforePoll) await beforePoll(progress.children);
      callback();
    }),
    renderCompletedFormReview: async (_job, result, options) => { rendered.push({result, options}); },
  });
  vm.runInContext(`${statusCheck}\n${source.slice(pointerStart, pointerEnd)}\n${source.slice(statusStart, statusEnd)}`, context);
  return {calls, values, rendered, progress: () => progress, follow: context.followFormNavigation, start: context.startFormReview,
    pending: context.pendingFormNavigation, recover: context.recoverNavigationPointer};
}

test('stopping a review keeps polling until the worker settles and ignores stale clicks', async () => {
  let clicks = 0, stale;
  const page = fixture([{status:'stopping'}, {status:'running'}, {status:'failed',error:'Review stopped'}],
    async ([message, stop]) => {
      if (clicks++ === 0) {
        assert.match(message.textContent, /closes this browser session/);
        stale = stop.click;
        await Promise.all([stop.click(), stop.click()]);
      }
      assert.equal(stop.disabled, true);
    });
  await assert.rejects(page.follow(task, job), /Review stopped/);
  await stale();
  assert.deepEqual(page.calls.map(c=>c.route), ['/api/form/navigation-cancel',
    '/api/form/open-link-status','/api/form/open-link-status']);
  assert.ok(page.calls.every(c=>c.body.task_id===task));
  assert.equal(page.progress(), null);
  assert.equal(page.rendered.length, 0);
  assert.equal(page.values.has(storageKey), false);
});

test('session recovery refreshes the same task without starting a second poller', async () => {
  const page = fixture([{status:'failed',error:'Review stopped'}], async ([message, stop]) => {
    assert.equal(stop.disabled, true);
    assert.match(message.textContent, /Stopping page review/);
    await stop.click();
  });
  assert.equal(page.recover({active:false, navigation:{task, job, stopping:true}}), false);
  assert.equal(page.pending().stopping, true);
  await assert.rejects(page.follow(task, job), /Review stopped/);
  assert.deepEqual(page.calls.map(c=>c.route), ['/api/form/open-link-status']);
  assert.equal(page.pending(), null);
});

test('a later poll confirms a stop even after an incomplete acknowledgement', async () => {
  let polls = 0;
  const page = fixture([{}, {status:'running',stopping:true}, {status:'running',stopping:false},
    {status:'failed',error:'Review stopped'}], async ([message, stop]) => {
    if (polls++ === 0) {
      await stop.click();
      assert.equal(stop.disabled, false);
      return;
    }
    assert.equal(stop.disabled, true);
    assert.match(message.textContent, /Stopping page review/);
    await stop.click();
  });
  await assert.rejects(page.follow(task, job), /Review stopped/);
  assert.equal(page.calls.filter(c=>c.route.endsWith('-cancel')).length, 1);
  assert.equal(polls, 3);
});

test('a lost stop reply keeps the original task available and never restarts it', async () => {
  const page = fixture([null, null], async ([message, stop]) => {
    await stop.click();
    assert.equal(stop.disabled, false);
    assert.match(message.textContent, /not confirmed/);
  });
  await assert.rejects(page.follow(task, job), /incomplete/);
  assert.deepEqual(JSON.parse(page.values.get(storageKey)), {task,job});
  assert.equal(page.progress(), null);
  assert.equal(page.calls.length, 2);
});

test('an incomplete navigation poll preserves the exact task for a second status read', async () => {
  const page = fixture([{}, completed]);
  await assert.rejects(page.follow(task, job), /navigation status reply was incomplete/);
  assert.deepEqual(JSON.parse(page.values.get(storageKey)), {task, job});
  await page.follow(task, job);
  assert.equal(page.rendered[0].result, completed);
  assert.equal(page.rendered[0].options.task, task);
  assert.deepEqual(page.calls.map(call => call.body.task_id), [task, task]);
});

test('an incomplete completed navigation leaves the review and its pointer available', async () => {
  const page = fixture([{status: 'complete', session_id: 'next-session'}]);
  await assert.rejects(page.follow(task, job), /navigation status reply was incomplete/);
  assert.equal(page.rendered.length, 0);
  assert.deepEqual(JSON.parse(page.values.get(storageKey)), {task, job});
});

test('a recorded navigation failure clears only its matching task pointer', async () => {
  const failure = {status: 'failed', error: 'The prior page closed'};
  const page = fixture([failure, failure]);
  await assert.rejects(page.follow('earlier-navigation', job), /prior page closed/);
  assert.deepEqual(JSON.parse(page.values.get(storageKey)), {task, job});
  await assert.rejects(page.follow(task, job), /prior page closed/);
  assert.equal(page.values.has(storageKey), false);
});

test('a malformed start preserves the current pointer and never sends a status request', async () => {
  const page = fixture([{task_id: ' '}, {task_id: 'next-navigation'}]);
  await assert.rejects(() => page.start('/api/form/rescan-start', {session_id: 'session'}, job), /navigation start reply was incomplete/);
  assert.deepEqual(JSON.parse(page.values.get(storageKey)), {task, job});
  assert.equal(page.calls.length, 1);
  const next = await page.start('/api/form/rescan-start', {session_id: 'session'}, job);
  assert.equal(next, 'next-navigation');
  assert.deepEqual(JSON.parse(page.values.get(storageKey)), {task: next, job});
});

test('empty navigation identity is ignored by tab and owner recovery', () => {
  const page = fixture([]);
  page.values.set(storageKey, JSON.stringify({task: '', job}));
  assert.equal(page.pending(), null);
  assert.equal(page.recover({active: false, navigation: {task, job: ' '}}), false);
  assert.equal(page.pending(), null);
});

test('inspection admission preserves a queued pointer until the owner returns a usable ID', async () => {
  const page = fixture([{}, {task_id: 'confirmed-inspection'}]);
  const inspectionKey = 'waypoint-form-inspection';
  const pointer = {task: 'earlier-inspection', job, queued: true};
  page.values.set(inspectionKey, JSON.stringify(pointer));
  const body = {id: job, visible: false, queued_review: true};
  await assert.rejects(() => page.start('/api/form/inspect-start', body, job), /inspection start reply was incomplete/);
  assert.deepEqual(JSON.parse(page.values.get(inspectionKey)), pointer);
  assert.deepEqual(page.calls, [{route: '/api/form/inspect-start', body}]);
  const accepted = await page.start('/api/form/inspect-start', body, job);
  assert.equal(accepted, 'confirmed-inspection');
  assert.deepEqual(JSON.parse(page.values.get(inspectionKey)), {task: accepted, job, queued: true});
});

test('the next queued inspection waits for pending navigation', async () => {
  const render = source.match(/^function renderReviewQueue\([^]*?^}/m)?.[0];
  assert.ok(render);
  const controls = new Map();
  const panel = {contains: () => false, replaceChildren: () => controls.clear(), append: node => {
    if (node.tag === 'button') controls.set(node.text, node);
  }};
  const node = (tag, text) => ({tag, text, dataset: {}, append() {}, addEventListener(_event, fn) { this.activate = fn; }});
  let navigation = {task, job};
  const context = vm.createContext({
    document: {querySelector: selector => selector === '#review-queue' ? panel : {}, querySelectorAll: () => [], createElement: node},
    element: node, updateReviewSelection() {},
    reviewQueue: [job], reviewQueueRead: {key: JSON.stringify([job]), jobs: [{id: job, status: 'ready'}]},
    reviewQueueLabels: new Map(), reviewQueueSaved: true, reviewQueueBusy: false,
    reviewSessionChecked: true, activeReviewSession: null,
    pendingFormInspection: () => null, pendingFormNavigation: () => navigation,
    startFormReview: () => assert.fail('A second review must not start while navigation is pending'),
  });
  vm.runInContext(`${render}\nrenderReviewQueue()`, context);
  const button = () => controls.get('Inspect next queued job');
  assert.equal(button().disabled, true);
  await button().activate();
  navigation = null;
  context.renderReviewQueue();
  assert.equal(button().disabled, false);
});
