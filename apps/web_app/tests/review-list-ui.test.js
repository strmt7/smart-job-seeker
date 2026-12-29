const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const test = require('node:test');
const {reviewListClient} = require('../web/review-list.js');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8').replace(/\r\n/g, '\n');
const row = id => ({id, title: 'Role', employer: 'Example', location: '', status: 'ready'});
const snapshot = (revision, ...ids) => ({revision, jobs: ids.map(row)});
const labels = new Map([['ready', ''], ['missing', 'Unavailable'], ['changed', 'Check this listing']]);

test('a lost edit response reads once and never repeats a write', async () => {
  let writes = 0, reads = 0;
  const client = reviewListClient(async path => {
    assert.equal(path, '/api/jobs/review-list');
    reads++;
    return snapshot('9007199254740993', 'B', 'A');
  }, async (path, body) => {
    assert.equal(path, '/api/jobs/review-list/save');
    assert.equal(body.revision, '9007199254740992');
    writes++;
    throw new Error('Disconnected');
  }, labels);
  assert.deepEqual((await client.save('9007199254740992', ['B', 'A'])).ids, ['B', 'A']);
  await assert.rejects(client.save('9007199254740992', ['A', 'B']), /differs/);
  assert.deepEqual([writes, reads], [2, 2]);
});

test('invalid reads and legacy IDs never become an empty-list edit', async () => {
  for (const invalid of [null, snapshot(1), snapshot('01'), snapshot('1', 'A', 'A'),
    snapshot('1', ''), snapshot('1', ...Array.from({length: 21}, (_, i) => String(i))),
    {revision: '1', jobs: [{...row('A'), status: 'unknown'}]},
    {revision: '2', jobs: [{...row('A'), inspection_bound: 'true'}]}]) {
    const client = reviewListClient(async () => invalid, assert.fail, labels);
    await assert.rejects(client.load(), /could not be verified/);
  }
  const client = reviewListClient(assert.fail, assert.fail, labels);
  for (const value of ['[1]', '["A","A"]', 'not json', '[""]']) {
    assert.deepEqual(client.legacy({getItem: () => value}), []);
  }
  assert.deepEqual(client.legacy({getItem: () => '["A","B"]'}), ['A', 'B']);
  assert.deepEqual(client.legacy(), []);
});

function workspace(read, write) {
  const actions = new Map(), messages = [];
  const panel = {contains: () => false, replaceChildren: () => actions.clear(), append(...nodes) {
    for (const node of nodes) if (node.dataset.queueAction) actions.set(node.dataset.queueAction, node);
  }};
  const element = () => ({dataset: {}, append() {}, addEventListener(_, fn) { this.activate = fn; }});
  const ctx = vm.createContext({
    savedReviews: reviewListClient(read, write, labels), reviewQueueLabels: labels,
    reviewQueue: [], reviewQueueRead: null, reviewQueueBusy: false, reviewQueueSaved: false,
    reviewSessionChecked: true, activeReviewSession: null, manualBrowser: {checked: false},
    notify: text => messages.push(text), pendingFormInspection: () => null, pendingFormNavigation: () => null,
    document: {querySelector: id => id === '#review-queue' ? panel : {}, querySelectorAll: () => [], createElement: element},
    element, updateReviewSelection() {}, startFormReview: assert.fail,
  });
  for (const name of ['saveReviewQueue', 'syncSavedReviewList', 'renderReviewQueue', 'settleFormReviewPointers']) {
    const fn = source.match(new RegExp('^(?:async )?function ' + name + '\\([^]*?^}', 'm'));
    assert.ok(fn, name);
    vm.runInContext(fn[0], ctx);
  }
  return {ctx, messages, actions};
}

test('stale tab edits refresh without overwriting the winner or enabling stale inspection', async () => {
  let current = snapshot('1', 'A', 'B');
  const {ctx, actions, messages} = workspace(async () => current, async (_path, body) => {
    assert.equal(body.revision, '1');
    throw Object.assign(new Error('Refresh the list'), {httpStatus: 400});
  });
  await ctx.syncSavedReviewList();
  const old = actions.get('inspect');
  current = snapshot('2', 'B');
  current.jobs[0].status = 'changed';
  assert.equal(await ctx.saveReviewQueue([]), false);
  assert.deepEqual(ctx.reviewQueue, ['B']);
  assert.deepEqual(messages, ['Refresh the list']);
  assert.equal(actions.get('inspect').disabled, true);
  await old.activate();
  await actions.get('inspect').activate();
});

test('late read cannot invalidate a newer snapshot, and deferral keeps both jobs', async () => {
  const slow = Promise.withResolvers();
  let calls = 0;
  const {ctx, actions} = workspace(() => calls++ ? snapshot('2', 'A', 'B') : slow.promise, async (_path, body) => {
    assert.equal(body.revision, '2');
    assert.deepEqual(body.ids, ['B', 'A']);
    return snapshot('3', 'B', 'A');
  });
  const earlier = ctx.syncSavedReviewList();
  await ctx.syncSavedReviewList();
  slow.resolve(snapshot('1'));
  assert.equal(await earlier, false);
  actions.get('defer').activate();
  await new Promise(setImmediate);
  assert.deepEqual(ctx.reviewQueue, ['B', 'A']);
  assert.equal(ctx.reviewQueueRead.revision, '3');
});

test('resume in a new tab waits for the server to acknowledge the rendered inspection', async () => {
  const pending = Promise.withResolvers(), writes = [];
  const active = snapshot('4', 'A', 'B');
  active.jobs[0].inspection_bound = true;
  const {ctx, actions} = workspace(async () => active, (path, body) => {
    writes.push({path, ...body});
    return pending.promise;
  });
  await ctx.syncSavedReviewList();
  const bound = {inspection_task_id: 'task'};
  ctx.settleFormReviewPointers('A', bound, false);
  ctx.settleFormReviewPointers('B', bound, true);
  assert.equal(writes.length, 0);
  ctx.settleFormReviewPointers('A', bound, true);
  assert.deepEqual(writes, [{path: '/api/jobs/review-list/advance', task: 'task', id: 'A'}]);
  assert.equal(actions.size, 0);
  assert.deepEqual(ctx.reviewQueue, ['A', 'B']);
  pending.resolve(snapshot('5', 'B'));
  await new Promise(setImmediate);
  assert.deepEqual(ctx.reviewQueue, ['B']);
  let started;
  ctx.startFormReview = async (path, body) => { started = {path, ...body}; return 'next'; };
  ctx.followFormInspection = async () => {};
  await actions.get('inspect').activate();
  assert.deepEqual(started, {path: '/api/form/inspect-start', id: 'B', visible: false, queued_review: true, queue_revision: '5'});
});
