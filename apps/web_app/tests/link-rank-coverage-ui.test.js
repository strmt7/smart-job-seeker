const assert = require('node:assert/strict');
const fs = require('node:fs');
const test = require('node:test');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8').replace(/\r\n/g, '\n');
const start = source.indexOf("const linkRankKey =");
const end = source.indexOf('void recoverLinkRank();\n\nlet recoveringFormVision', start);
assert.ok(start >= 0 && end > start);

const key = 'waypoint-link-rank';
const requestId = 'b-0123456789abcdef0123456789abcdef';
const receipt = {task: `form-link-rank-${requestId}`, session: 'fictional-review'};
const complete = {
  status: 'complete', session_id: receipt.session,
  links: [{url: 'https://example.invalid/portal', label: 'Fictional portal'}]
};

function fixture(replies) {
  const saved = new Map();
  const calls = [];
  const sessionStorage = {
    getItem: name => saved.get(name) ?? null,
    setItem: (name, value) => saved.set(name, value),
    removeItem: name => saved.delete(name)
  };
  const context = vm.createContext({
    sessionStorage,
    setTimeout: resolve => resolve(),
    newDraftRequestId: () => requestId,
    async api(route, body) {
      calls.push([route, {...body}]);
      assert.ok(replies.length, route);
      const next = replies.shift();
      if (next instanceof Error) throw next;
      return typeof next === 'function' ? next(saved) : next;
    }
  });
  const {collect, format} = vm.runInContext(
    `${source.slice(start, end)}\n({collect: collectLinkRank, format: linkRankCoverage})`, context);
  return {saved, calls, collect, format};
}

const startCall = ['/api/form/link-rank-start', {session_id: receipt.session, request_id: requestId}];
const statusCall = ['/api/form/link-rank-status', {task_id: receipt.task, session_id: receipt.session}];

test('a long-running ranking returns control and keeps its pending receipt', async () => {
  const running = {status: 'running', session_id: receipt.session};
  const f = fixture([...Array(126).fill(running), complete]);
  f.saved.set(key, JSON.stringify(receipt));
  await assert.rejects(f.collect(), /still running.*Retry/);
  assert.equal(f.calls.length, 126);
  assert.deepEqual(JSON.parse(f.saved.get(key)), receipt);
  assert.equal(await f.collect(), complete);
  assert.deepEqual(f.calls, Array(127).fill(statusCall));
  assert.equal(f.saved.has(key), false);
});

test('coverage reports partial ranking and unavailable coverage', () => {
  const {format} = fixture([]);
  const text = format({total: 30, examined: 10, failed_batches: 1, nominated: 14, finalists: 12,
    global_ranking: 'unavailable', query_redacted: true, details_limited: true});
  for (const expected of ['10 of 30', '1 failed batch', '2 nominated links',
    'final comparison unavailable', 'URL queries', 'shortened']) assert.ok(text.includes(expected), expected);
  assert.match(format({total: 3, examined: 4, failed_batches: 0, nominated: 0, finalists: 0}), /coverage unavailable/);
  assert.match(format(null), /coverage unavailable/);
});

test('polls its saved admission after a lost, empty or unrelated reply', async () => {
  for (const reply of [Error('Transport interrupted'), {}, {task_id: 'unrelated'}]) {
    const f = fixture([saved => {
      assert.deepEqual(JSON.parse(saved.get(key)), receipt);
      if (reply instanceof Error) throw reply;
      return reply;
    }, complete]);
    assert.equal(await f.collect(receipt.session), complete);
    assert.deepEqual(f.calls, [startCall, statusCall]);
    assert.equal(f.saved.has(key), false);
  }
});

test('keeps the receipt after an unrelated or malformed status and retries the same task', async () => {
  for (const reply of [{}, {...complete, session_id: 'elsewhere'}, {...complete, links: null},
    {...complete, links: [null]}, {...complete, links: [{url: ' ', label: ''}]}]) {
    const f = fixture([reply, complete]);
    f.saved.set(key, JSON.stringify(receipt));
    await assert.rejects(f.collect(), /did not match|incomplete/);
    assert.deepEqual(JSON.parse(f.saved.get(key)), receipt);
    assert.equal(await f.collect(), complete);
    assert.deepEqual(f.calls, [statusCall, statusCall]);
    assert.equal(f.saved.has(key), false);
  }
});

test('rejects a known admission failure without polling and collects a bound terminal failure', async () => {
  const denied = Object.assign(Error('Form session expired'), {httpStatus: 400});
  const f = fixture([denied]);
  await assert.rejects(f.collect(receipt.session), /Form session expired/);
  assert.deepEqual(f.calls, [startCall]);
  assert.equal(f.saved.has(key), false);

  const failed = {status: 'failed', session_id: receipt.session, error: 'Review ended'};
  const g = fixture([{status: 'running', session_id: receipt.session, session_unavailable: true}, failed]);
  g.saved.set(key, JSON.stringify(receipt));
  let ended = 0;
  await assert.rejects(g.collect(null, () => true, () => { ended++; }), /Review ended/);
  assert.deepEqual(g.calls, [statusCall, statusCall]);
  assert.equal(ended, 1);
  assert.equal(g.saved.has(key), false);
});

test('a vanished live destination or another receipt is left for its owner', async () => {
  let visible = true;
  const f = fixture([() => { visible = false; return complete; }, complete]);
  f.saved.set(key, JSON.stringify(receipt));
  assert.equal(await f.collect(receipt.session, () => visible), null);
  assert.deepEqual(JSON.parse(f.saved.get(key)), receipt);
  assert.equal(await f.collect(), complete);
  assert.deepEqual(f.calls, [statusCall, statusCall]);

  const replacement = {task: 'new-task', session: 'other-review'};
  const g = fixture([saved => { saved.set(key, JSON.stringify(replacement)); return complete; }]);
  g.saved.set(key, JSON.stringify(receipt));
  await assert.rejects(g.collect('different-review'), /earlier link ranking/);
  assert.equal(await g.collect(), complete);
  assert.deepEqual(JSON.parse(g.saved.get(key)), replacement);
});
