const assert = require('node:assert/strict');
const fs = require('node:fs');
const test = require('node:test');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const singleFitHelpers = source.slice(source.indexOf('const singleFitStorageKey'),
  source.indexOf('function fitTaskReferenceUnavailable('));
const block = signature => {
  const start = source.indexOf(`\n${signature}`) + 1;
  assert.ok(start > 0, signature);
  return source.slice(start, source.indexOf('\n}', start) + 2);
};
const rankedPages = block('async function* rankedAutomaticFitPages(');
const cursor = (after, view = 'first') => ({publication: 'fictional-publication', view, after});
const job = id => ({id, title: `Fictional role ${id}`});
const page = (jobs, next, total, view) => ({status: 'current', first: cursor(0, view), jobs, next, total});

test('ranked assessment paging restarts a changed cursor and follows the refreshed view', async () => {
  const {rankedAutomaticFitPages} = vm.runInNewContext(`${rankedPages}\n({rankedAutomaticFitPages})`);
  const replies = [page([job('old')], cursor(1), 2), {status: 'changed'},
    page([job('new')], cursor(2, 'second'), 2, 'second'),
    page([job('later')], null, null, 'second')];
  const requests = [], observed = [];
  for await (const result of rankedAutomaticFitPages(async (path, body) => {
    assert.equal(path, '/api/jobs/ranked-page');
    assert.equal(body.automatic_fit_only, true);
    requests.push(body.cursor);
    return replies.shift();
  }, () => true)) observed.push([result.rows[0].job.id, result.checked, result.total]);
  assert.deepEqual(requests, [null, cursor(1), null, cursor(2, 'second')]);
  assert.deepEqual(observed, [['old', 1, 2], ['new', 1, 2], ['later', 2, 2]]);
});

test('ranked assessment paging refuses an incomplete or non-advancing response', async () => {
  const {rankedAutomaticFitPages} = vm.runInNewContext(`${rankedPages}\n({rankedAutomaticFitPages})`);
  const looping = [page([job('one')], cursor(1), 3), page([job('two')], cursor(1), null)];
  const generator = rankedAutomaticFitPages(async () => looping.shift(), () => true);
  assert.equal((await generator.next()).done, false);
  await assert.rejects(generator.next(), /incomplete/);
  const mismatched = [page([job('one')], cursor(1), 2), page([job('two')], null, null, 'other')];
  const differentView = rankedAutomaticFitPages(async () => mismatched.shift(), () => true);
  assert.equal((await differentView.next()).done, false);
  await assert.rejects(differentView.next(), /incomplete/);
  await assert.rejects(rankedAutomaticFitPages(async () => ({status: 'changed'}), () => true).next(), /changed again/);
});

function controller({start = true, entries, missing = [], inactive, stopBeforeStart = false, resume = null, omitResult = false}) {
  const memory = new Map(resume ? Object.entries(resume) : []);
  const nodes = new Map();
  const requested = [], started = [], collected = [], checked = [], history = [];
  const needsAssessment = new Set(missing);
  const context = {
    rankedRecovery: true, autoFitRankedEnabled: start, autoFitRunning: false, autoFitPaused: false, autoFitRescan: false,
    autoFitBasis: '', autoFitAttempted: new Set(), fitBatch: null, activeJobId: 'selected-saved-role',
    state: {jobs: [], profile: {instructions: 'Fictional criteria'}, facts: []},
    document: {querySelector(id) { if (!nodes.has(id)) nodes.set(id, {}); return nodes.get(id); }},
    sessionStorage: {
      getItem: key => memory.get(key), setItem: (key, value) => memory.set(key, value), removeItem: key => memory.delete(key),
    },
    setTimeout: resolve => resolve(),
    updateSelection() {},
    fitTaskReferenceUnavailable: () => false,
    showAutomaticFit: id => collected.push(id),
    async readWorkspace(path, request) {
      history.push('page');
      assert.equal(path, '/api/jobs/ranked-page');
      assert.equal(request.automatic_fit_only, true);
      const start = request.cursor?.after || 0;
      const end = Math.min(entries.length, start + 50);
      return page(entries.slice(start, end).map(job), end < entries.length ? cursor(end) : null,
        start === 0 ? entries.length : null);
    },
    async api(path, body) {
      history.push(path);
      if (path === '/api/fit/batch') {
        assert.ok(body.ids.length <= 20);
        checked.push(...body.ids);
        const results = [...body.ids].map(id => ({id, status: needsAssessment.has(id) ? 'missing' : 'current'}));
        if (omitResult) results.pop();
        return {results};
      }
      if (path === '/api/fit/pending') {
        if (stopBeforeStart) context.autoFitRankedEnabled = false;
        return resume ? {active: true, job_id: 'owned', task_id: 'pending'} : {active: false};
      }
      if (path === '/api/fit/start') {
        assert.equal(body.automatic, true);
        requested.push(body.id);
        if (body.id === inactive) return {status: 'skipped', reason: 'inactive_job'};
        started.push(body.id);
        return {task_id: `started-${body.id}`};
      }
      assert.equal(path, '/api/fit/status');
      assert.equal(body.task_id, body.job_id === 'owned' ? 'pending' : `started-${body.job_id}`);
      return {status: 'complete', saved: true};
    },
  };
  vm.runInNewContext([rankedPages, singleFitHelpers, block('function automaticFitHasEvidence('),
    block('async function runAutomaticFit(')].join('\n'), context);
  return {context, checked, requested, started, collected, memory, nodes, history};
}

test('ranked opt-in checks the same ordered candidates at 50,000, 90,000 and 120,000 jobs', async () => {
  for (const size of [50000, 90000, 120000]) {
    const entries = Array.from({length: size}, (_, index) => index)
      .filter(index => index % 2 && index % 5).map(index => `fixture-${index}`);
    const missing = [2, 20, 49, 50, 59, entries.length - 1].map(index => entries[index]);
    const inactive = missing[2];
    const trial = controller({entries, missing, inactive});
    await trial.context.runAutomaticFit();
    assert.deepEqual(trial.checked, entries);
    assert.deepEqual(trial.requested, missing);
    assert.deepEqual(trial.started, missing.filter(id => id !== inactive));
    assert.deepEqual(trial.collected, trial.started);
    assert.equal(trial.context.activeJobId, 'selected-saved-role');
    assert.equal(trial.memory.size, 0);
    assert.match(trial.nodes.get('#auto-fit-status').textContent, new RegExp(`Checked ${entries.length} of ${entries.length}`));
  }
});

test('ranked fallback recovers a saved start intent while new starts remain off', async () => {
  const trial = controller({start: false, entries: ['next'], resume: {'waypoint-auto-fit-intent': 'owned'}});
  await trial.context.runAutomaticFit();
  assert.deepEqual(trial.history, ['/api/fit/pending', '/api/fit/status']);
  assert.deepEqual(trial.collected, ['owned']);
  assert.equal(trial.memory.size, 0);
});

test('stopping during the pending check avoids a new assessment and another ranked page', async () => {
  const entries = Array.from({length: 55}, (_, index) => `role-${index}`);
  const trial = controller({entries, missing: [entries[0]], stopBeforeStart: true});
  await trial.context.runAutomaticFit();
  assert.deepEqual(trial.history, ['page', '/api/fit/batch', '/api/fit/pending']);
  assert.deepEqual(trial.requested, []);
  assert.equal(trial.memory.size, 0);
});

test('an incomplete batch pauses ranked estimates before admitting a new task', async () => {
  const trial = controller({entries: ['one', 'two'], missing: ['one'], omitResult: true});
  await trial.context.runAutomaticFit();
  assert.deepEqual(trial.history, ['page', '/api/fit/batch']);
  assert.match(trial.nodes.get('#auto-fit-status').textContent, /did not match the requested jobs/);
  assert.equal(trial.nodes.get('#auto-fit-retry').hidden, false);
});
