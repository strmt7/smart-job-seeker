const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('function decodeWorkspaceSnapshot(');
const end = source.indexOf('async function refresh()', start);
assert.ok(start >= 0 && end > start);
const decode = vm.runInNewContext(source.slice(start, end) + '\ndecodeWorkspaceSnapshot');
const terms = ['R&D', 'résumé "review"', 'R&D'];
const make = () => ({
  jobs: [{matched: 0, unknown_constraints: 1}, {matched: 0, unknown_constraints: 1, excluded_reasons: 2}],
  evidence_lists: [[...terms], [], ['Remote work is required']], profile: {name: 'Fixture'},
});
const decoded = decode(make());
assert.deepEqual(decoded.jobs[0].matched, terms);
assert.equal(decoded.jobs[0].matched, decoded.jobs[1].matched);
assert.equal(Object.isFrozen(decoded.jobs[0].matched), true);
assert.equal('excluded_reasons' in decoded.jobs[0], false);
assert.deepEqual(decoded.jobs[1].excluded_reasons, ['Remote work is required']);
assert.equal('evidence_lists' in decoded, false);
assert.equal(decode(decoded), decoded);
assert.throws(() => decoded.jobs[1].matched.pop(), TypeError);
for (const value of [-1, 3, 0.5, '0', null]) {
  const state = make();
  state.jobs[1].matched = value;
  assert.throws(() => decode(state), /evidence response is incomplete/);
}
const invalid = make();
invalid.evidence_lists[0] = [true];
assert.throws(() => decode(invalid), /evidence response is incomplete/);
assert.deepEqual(decode({jobs: [], evidence_lists: []}), {jobs: []});
console.log('Shared job evidence preserves every label, list order and omitted field.');

const readStart = source.indexOf('async function readRankedWorkspace(');
assert.ok(readStart >= 0 && readStart < start);
async function retryCase(errorCode, failures) {
  let clock = 0, attempts = 0;
  const delays = [];
  const read = vm.runInNewContext(source.slice(readStart, start) + '\nreadRankedWorkspace', {
    performance: {now: () => clock},
    setTimeout: (resolve, ms) => { clock += ms; delays.push(ms); resolve(); },
    api: async path => {
      assert.equal(path, '/api/state?encoding=gzip&evidence=shared');
      if (++attempts <= failures) throw Object.assign(new Error('Read failed'), {code: errorCode});
      return 'ready';
    },
  });
  const result = await read().catch(error => error.code);
  return {result, delays, attempts};
}
(async () => {
  assert.deepEqual(await retryCase('workspace_busy', 2), {result: 'ready', delays: [100, 200], attempts: 3});
  assert.deepEqual(await retryCase('malformed_input', 1), {result: 'malformed_input', delays: [], attempts: 1});
  const busy = await retryCase('workspace_busy', Infinity);
  assert.equal(busy.result, 'workspace_busy');
  assert.ok(busy.delays.reduce((sum, delay) => sum + delay, 0) <= 2000);
  const entry = {title:'Engineer',url:'https://example.org/careers/1'};
  const refusal = {code:'workspace_busy',httpStatus:503};
  for (const [failure, expected, pause] of [
    [refusal, 2, 100],
    [refusal, 1, 2100],
    [{code:'workspace_busy'}, 1, 100],
    [{code:'workspace_busy',httpStatus:409}, 1, 100],
    [{code:'unavailable',httpStatus:503}, 1, 100],
    [new TypeError('Response interrupted'), 1, 100],
  ]) {
    let attempts = 0, clock = 0;
    const form = {...entry};
    const save = vm.runInNewContext(source.slice(readStart, start) + '\nsaveManualJob', {
      performance: {now: () => clock},
      setTimeout(resolve, ms) {
        assert.equal(ms,100);
        clock += pause;
        form.title = 'Later edit';
        resolve();
      },
      async api(path, body) {
        assert.equal(path, '/api/jobs/add');
        assert.deepEqual({...body}, entry);
        if (++attempts === 1) throw failure;
        return {id:'saved'};
      },
    });
    if (expected === 1) await assert.rejects(save(form), error => error === failure);
    else assert.equal((await save(form)).id, 'saved');
    assert.equal(attempts,expected);
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
