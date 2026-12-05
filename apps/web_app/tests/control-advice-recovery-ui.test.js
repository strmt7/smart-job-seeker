const assert = require('node:assert/strict');
const fs = require('node:fs');
const test = require('node:test');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('const controlAdviceKey =');
const end = source.indexOf('const linkRankKey =', start);
assert.ok(start >= 0 && end > start);

const key = 'waypoint-control-rank';
const session = 'fictional-review';
const receipt = {task: 'rank-task', session};
const requestId = 'b-0123456789abcdef0123456789abcdef';
const startReceipt = {task: `form-control-rank-${requestId}`, session};
const active = {active: true, task_id: receipt.task, session_id: session};
const idle = {active: false};
const complete = {status: 'complete', session_id: session, indices: [0],
  controls: {incomplete: false, controls: [{label: 'Fictional next panel', disabled: false}]}};

function fixture(replies) {
  const saved = new Map();
  const calls = [];
  const context = vm.createContext({
    sessionStorage: {
      getItem: name => saved.get(name) ?? null,
      setItem: (name, value) => saved.set(name, value),
      removeItem: name => saved.delete(name)
    },
    setTimeout: resolve => resolve(),
    newDraftRequestId: () => requestId,
    async api(route, body) {
      calls.push([route.replace('/api/form/', ''), {...body}]);
      assert.ok(replies.length, route);
      const next = replies.shift();
      if (next instanceof Error) throw next;
      return typeof next === 'function' ? next(saved) : next;
    }
  });
  const {collect, focus} = vm.runInContext(
    `${source.slice(start, end)}\n({collect: collectControlAdvice, focus: collectFocusedControlReview})`, context);
  return {
    saved, calls,
    collect: (review = session, visible = () => true, ended = () => {}) => collect(review, visible, ended),
    focus: (binding = focusedBinding, visible = () => true, ended = () => {}) => focus(binding, visible, ended)
  };
}

const pendingCall = ['control-rank-pending', {}];
const visionCall = ['control-vision-pending', {}];
const startCall = ['control-rank-start', {session_id: session, request_id: requestId}];
const startedStatus = ['control-rank-status', {task_id: startReceipt.task, session_id: session}];
const statusCall = ['control-rank-status', {task_id: receipt.task, session_id: receipt.session}];

test('persists the exact admission before sending and recovers without another owner lookup', async () => {
  for (const ack of [{task_id: startReceipt.task}, {}, {task_id: 'different-task'}, Error('Interrupted transport')]) {
    const f = fixture([idle, idle, saved => {
      assert.deepEqual(JSON.parse(saved.get(key)), startReceipt);
      if (ack instanceof Error) throw ack;
      return ack;
    }, saved => {
      assert.deepEqual(JSON.parse(saved.get(key)), startReceipt);
      return complete;
    }]);
    const result = await f.collect();
    assert.equal(result.advice, complete);
    assert.deepEqual({...result.receipt}, startReceipt);
    assert.deepEqual(f.calls, [pendingCall, visionCall, startCall, startedStatus]);
    assert.equal(f.saved.has(key), false);
  }
});

test('a known admission refusal clears only its receipt without polling', async () => {
  const error = Object.assign(Error('Form session expired'), {httpStatus: 400});
  const f = fixture([idle, idle, error]);
  await assert.rejects(f.collect(), /expired/);
  assert.deepEqual(f.calls, [pendingCall, visionCall, startCall]);
  assert.equal(f.saved.has(key), false);
});

test('an unaccepted start reports the original error after checking its exact ID', async () => {
  const notFound = Object.assign(Error('Control advice not found'), {httpStatus: 400});
  const f = fixture([idle, idle, Error('Interrupted transport'), notFound]);
  await assert.rejects(f.collect(), /Interrupted transport/);
  assert.deepEqual(f.calls, [pendingCall, visionCall, startCall, startedStatus]);
  assert.equal(f.saved.has(key), false);
});

test('a replaced destination keeps the preallocated admission for status-only retry', async () => {
  let visible = true;
  const f = fixture([idle, idle, saved => {
    assert.deepEqual(JSON.parse(saved.get(key)), startReceipt);
    visible = false;
    return {};
  }, complete]);
  assert.equal(await f.collect(session, () => visible), null);
  assert.deepEqual(JSON.parse(f.saved.get(key)), startReceipt);
  assert.equal((await f.collect()).advice, complete);
  assert.deepEqual(f.calls, [pendingCall, visionCall, startCall, startedStatus]);
  assert.equal(f.saved.has(key), false);
});

test('incomplete or foreign status keeps the original task and never nominates a different control', async () => {
  for (const bad of [null, {...complete, session_id: 'other-review'}, {...complete, controls: null},
    {...complete, indices: [1]}, {...complete, indices: [0.2]},
    {...complete, controls: {incomplete: false, controls: [{label: 'Disabled', disabled: true}]}}]) {
    const f = fixture([bad, complete]);
    f.saved.set(key, JSON.stringify(receipt));
    await assert.rejects(f.collect(), /did not match|incomplete/);
    assert.deepEqual(JSON.parse(f.saved.get(key)), receipt);
    assert.equal((await f.collect()).advice, complete);
    assert.deepEqual(f.calls, [statusCall, statusCall]);
    assert.equal(f.saved.has(key), false);
  }
});

test('a mismatched saved ranking is retired and the next retry collects the current owner', async () => {
  const mismatch = Object.assign(Error('The control advice task does not match this review'), {httpStatus: 400});
  const f = fixture([mismatch, active, complete]);
  const foreign = {task: 'foreign-ranking', session};
  f.saved.set(key, JSON.stringify(foreign));
  await assert.rejects(f.collect(), /does not match/);
  assert.equal(f.saved.has(key), false);
  assert.equal((await f.collect()).advice, complete);
  assert.deepEqual(f.calls, [['control-rank-status', {task_id: foreign.task, session_id: session}], pendingCall, statusCall]);
  assert.equal(f.saved.has(key), false);
});

test('an unconfirmed pending lookup never admits a new ranking', async () => {
  const f = fixture([{active: true}]);
  await assert.rejects(f.collect(), /could not confirm/);
  assert.deepEqual(f.calls, [pendingCall]);

  const g = fixture([idle, null]);
  await assert.rejects(g.collect(), /could not confirm/);
  assert.deepEqual(g.calls, [pendingCall, visionCall]);
});

test('a focused review continues to use the exact ranking it came from', async () => {
  const f = fixture([idle, {active: true, task_id: 'focused-task', rank_task_id: receipt.task, session_id: session, control_index: 0, choice: false}, complete]);
  const result = await f.collect();
  assert.equal(result.receipt.task, receipt.task);
  assert.equal(result.receipt.session, session);
  assert.deepEqual(f.calls, [pendingCall, visionCall, statusCall]);
});

test('another review can retire a completed receipt without displaying its controls', async () => {
  const f = fixture([{status: 'running', session_id: session}, complete]);
  f.saved.set(key, JSON.stringify(receipt));
  await assert.rejects(f.collect('different-review'), /Another review/);
  assert.deepEqual(JSON.parse(f.saved.get(key)), receipt);
  await assert.rejects(f.collect('different-review'), /belongs to another review/);
  assert.deepEqual(f.calls, [statusCall, statusCall]);
  assert.equal(f.saved.has(key), false);
});

test('view replacement and missing tasks preserve any receipt held by another collector', async () => {
  let visible = true;
  const f = fixture([() => { visible = false; return complete; }, complete]);
  f.saved.set(key, JSON.stringify(receipt));
  assert.equal(await f.collect(session, () => visible), null);
  assert.deepEqual(JSON.parse(f.saved.get(key)), receipt);
  assert.equal((await f.collect()).advice, complete);
  assert.deepEqual(f.calls, [statusCall, statusCall]);

  const g = fixture([saved => {
    saved.set(key, JSON.stringify({task: 'another-task', session}));
    throw Object.assign(Error('Control advice not found'), {httpStatus: 400});
  }]);
  g.saved.set(key, JSON.stringify(receipt));
  await assert.rejects(g.collect(), /not found/);
  assert.equal(JSON.parse(g.saved.get(key)).task, 'another-task');
});

test('a bound terminal failure is collected after reporting a stopped session', async () => {
  const f = fixture([{status: 'running', session_id: session, session_unavailable: true},
    {status: 'failed', session_id: session, error: 'Review ended'}]);
  f.saved.set(key, JSON.stringify(receipt));
  let ended = 0;
  await assert.rejects(f.collect(session, () => true, () => { ended++; }), /Review ended/);
  assert.equal(ended, 1);
  assert.equal(f.saved.has(key), false);
  assert.deepEqual(f.calls, [statusCall, statusCall]);
});

const focusedKey = 'waypoint-control-vision';
const focusedBinding = {session, rank: receipt.task, index: 0};
const focusedReceipt = {task: 'visual-task', ...focusedBinding};
const focusedOwner = {active: true, task_id: focusedReceipt.task, session_id: session,
  rank_task_id: focusedBinding.rank, control_index: 0, choice: false};
const focusedComplete = {status: 'complete', session_id: session, rank_task_id: focusedBinding.rank,
  control_index: 0, choice: false, comparison: 'label_observed', buttons: ['Next'], screenshot: 'fixture-png'};
const focusedStartReceipt = {task: `form-control-vision-${requestId}`, ...focusedBinding};
const focusedStart = ['control-vision-start', {task_id: focusedBinding.rank, index: 0, request_id: requestId}];
const focusedStartedStatus = ['control-vision-status', {task_id: focusedStartReceipt.task,
  session_id: session, rank_task_id: focusedBinding.rank, control_index: focusedBinding.index}];
const focusedStatus = ['control-vision-status', {task_id: focusedReceipt.task,
  session_id: session, rank_task_id: focusedBinding.rank, control_index: focusedBinding.index}];

test('a focused check recovers uncertain admission with the same rank and control', async () => {
  for (const ack of [null, {task_id:'foreign-task'}, Error('Interrupted transport'), {task_id:focusedStartReceipt.task}]) {
    const f = fixture([idle, saved => {
      assert.deepEqual(JSON.parse(saved.get(focusedKey)), focusedStartReceipt);
      if (ack instanceof Error) throw ack;
      return ack;
    }, focusedComplete]);
    assert.equal(await f.focus(), focusedComplete);
    assert.deepEqual(f.calls, [visionCall, focusedStart, focusedStartedStatus]);
    assert.equal(f.saved.has(focusedKey), false);
  }
});

test('focused status rejects mismatched or malformed results and keeps the same receipt', async () => {
  for (const reply of [null, {...focusedComplete, session_id: 'other-review'},
    {...focusedComplete, rank_task_id: 'another-rank'}, {...focusedComplete, control_index: 1},
    {...focusedComplete, choice: true}, {...focusedComplete, buttons: null},
    {...focusedComplete, comparison: 'unknown'}, {...focusedComplete, screenshot: ''}]) {
    const f = fixture([reply, focusedComplete]);
    f.saved.set(focusedKey, JSON.stringify(focusedReceipt));
    await assert.rejects(f.focus(), /did not match|incomplete/);
    assert.deepEqual(JSON.parse(f.saved.get(focusedKey)), focusedReceipt);
    assert.equal(await f.focus(), focusedComplete);
    assert.deepEqual(f.calls, [focusedStatus, focusedStatus]);
    assert.equal(f.saved.has(focusedKey), false);
  }
});

test('form choice ownership cannot become a focused control or its rank', async () => {
  const choice = {...focusedOwner, rank_task_id: 'custom-choice', choice: true};
  const f = fixture([choice]);
  await assert.rejects(f.focus(), /Another form choice check/);
  assert.deepEqual(f.calls, [visionCall]);
  assert.equal(f.saved.has(focusedKey), false);

  const g = fixture([idle, choice]);
  await assert.rejects(g.collect(), /Another form choice check/);
  assert.deepEqual(g.calls, [pendingCall, visionCall]);
  assert.equal(g.saved.has(key), false);
});

test('leaving during collection keeps the exact focused receipt for the same control', async () => {
  let visible = true;
  const f = fixture([idle, {task_id: focusedStartReceipt.task},
    () => { visible = false; return focusedComplete; }, focusedComplete]);
  assert.equal(await f.focus(focusedBinding, () => visible), null);
  assert.deepEqual(JSON.parse(f.saved.get(focusedKey)), focusedStartReceipt);
  await assert.rejects(f.focus({...focusedBinding, index: 2}), /Another control/);
  assert.equal(await f.focus(), focusedComplete);
  assert.deepEqual(f.calls, [visionCall, focusedStart, focusedStartedStatus, focusedStartedStatus]);
});

test('a bound terminal failure retires only its focused receipt', async () => {
  const failed = {status: 'failed', session_id: session, error: 'The review session ended'};
  const f = fixture([{status: 'running', session_id: session, session_unavailable: true}, failed]);
  f.saved.set(focusedKey, JSON.stringify(focusedReceipt));
  let ended = 0;
  await assert.rejects(f.focus(focusedBinding, () => true, () => { ended++; }), /session ended/);
  assert.equal(ended, 1);
  assert.equal(f.saved.has(focusedKey), false);
});

test('a long-running rank releases the panel and recovers the same receipt', async () => {
  const running = {status: 'running', session_id: session};
  const f = fixture([...Array(126).fill(running), complete]);
  f.saved.set(key, JSON.stringify(receipt));
  await assert.rejects(f.collect(), /still running.*Retry/);
  assert.equal(f.calls.length, 126);
  assert.deepEqual(JSON.parse(f.saved.get(key)), receipt);
  assert.equal((await f.collect()).advice, complete);
  assert.deepEqual(f.calls, Array(127).fill(statusCall));
  assert.equal(f.saved.has(key), false);
});

test('a long-running focused check resumes without starting another crop', async () => {
  const running = {status: 'running', session_id: session};
  const f = fixture([...Array(126).fill(running), focusedComplete]);
  f.saved.set(focusedKey, JSON.stringify(focusedReceipt));
  await assert.rejects(f.focus(), /still running.*Retry/);
  assert.equal(f.calls.length, 126);
  assert.deepEqual(JSON.parse(f.saved.get(focusedKey)), focusedReceipt);
  assert.equal(await f.focus(), focusedComplete);
  assert.deepEqual(f.calls, Array(127).fill(focusedStatus));
  assert.equal(f.saved.has(focusedKey), false);
});

test('a mismatched focused task retires only that receipt and recovers its correct owner', async () => {
  const wrong = {...focusedReceipt, task: 'different-visual-task'};
  const mismatch = Object.assign(Error('The control check belongs to a different control or review'), {httpStatus: 400});
  const f = fixture([mismatch, focusedOwner, focusedComplete]);
  f.saved.set(focusedKey, JSON.stringify(wrong));
  await assert.rejects(f.focus(), /belongs to a different control/);
  assert.equal(f.saved.has(focusedKey), false);
  assert.equal(await f.focus(), focusedComplete);
  assert.deepEqual(f.calls, [[focusedStatus[0], {...focusedStatus[1], task_id: wrong.task}], visionCall, focusedStatus]);
  assert.equal(f.saved.has(focusedKey), false);
});
