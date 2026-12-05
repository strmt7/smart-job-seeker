const assert = require('node:assert/strict');
const fs = require('node:fs');
const test = require('node:test');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('function pendingApplicationCheck()');
const end = source.indexOf('function element(', start);
assert.ok(start >= 0 && end > start);

async function fixture(active, saved, candidateBatch = null, {retireBatch = false, responseJob} = {}) {
  const key = 'waypoint-application-check';
  const storage = new Map(saved ? [[key, JSON.stringify(saved)]] : []);
  const calls = [];
  const results = new Map();
  const context = {
    candidateBatch,
    applicationCheckFollowing: false,
    applicationChecks: results,
    sessionStorage: {
      getItem: key => storage.get(key) ?? null,
      setItem: (key, value) => storage.set(key, value),
      removeItem: key => storage.delete(key),
    },
    async api(path, body) {
      calls.push([path, body]);
      if (path.endsWith('/pending')) {
        if (retireBatch) context.candidateBatch = null;
        return active;
      }
      assert.equal(path, '/api/application-check/status');
      return {
        status: 'complete', result: 'Manual review needed', checked_url: 'https://example.org/job', current: true,
        listing_identity: {id: responseJob || body.job_id, canonical_url: 'https://example.org/job'},
        listing_revision: 'a'.repeat(64),
      };
    },
    refresh: async () => {},
    performance:{now:()=>0},setTimeout: resolve => resolve(),
  };
  const recover = vm.runInNewContext(`${source.slice(start, end)}; recoverPendingApplicationCheck`, context);
  return {recover, calls, results, storage, key};
}

test('standalone recovery collects a live check or replays its saved task', async () => {
  const live = await fixture({task_id: 'new', job_id: 'job-new'}, {task: 'old', job: 'job-old'});
  assert.equal(await live.recover(), true);
  assert.equal(live.calls[0][1].task_id, 'old');
  assert.equal(live.results.get('job-old').text, 'Manual review needed');
  assert.equal(live.results.get('job-old').url, 'https://example.org/job');
  assert.equal(live.results.get('job-old').current, true);
  assert.equal(live.storage.size, 0);

  const retained = await fixture({task_id: null}, {task: 'saved', job: 'job-saved'});
  assert.equal(await retained.recover(), true);
  assert.equal(retained.calls[0][1].task_id, 'saved');
  assert.equal(await (await fixture({task_id: null}, null)).recover(), false);
});

test('standalone recovery leaves the batch check and the previous standalone pointer with their owners', async () => {
  const saved = {task: 'standalone', job: 'job-standalone'};
  const active = {task_id: 'batch-task', job_id: 'job-batch'};
  for (const task of ['batch-task', null]) {
    const trial = await fixture(active, saved, {phase: 'check', task, job: 'job-batch'});
    assert.equal(await trial.recover(), true);
    assert.equal(trial.calls.length, 1);
    assert.equal(trial.calls[0][1].task_id,'standalone');
    assert.equal(trial.results.size,1);
    assert.equal(trial.storage.size,0);
    const noSaved=await fixture(active,null,{phase:'check',task,job:'job-batch'});
    assert.equal(await noSaved.recover(), false);
    assert.equal(noSaved.calls.length,1);
  }
});

test('a late pending reply cannot resurrect a check already collected by the batch', async () => {
  const trial = await fixture({task_id: 'batch-task', job_id: 'job-batch'}, null,
    {phase: 'check', task: 'batch-task', job: 'job-batch'}, {retireBatch: true});
  assert.equal(await trial.recover(), false);
  assert.equal(trial.calls.length, 1);
  assert.equal(trial.storage.size, 0);
});

test('a check for a different listing keeps the expected task collectable', async () => {
  const trial = await fixture({task_id: 'retained', job_id: 'expected'}, null, null, {responseJob: 'different'});
  await assert.rejects(trial.recover(), /different saved job/);
  assert.deepEqual(JSON.parse(trial.storage.get(trial.key)), {task: 'retained', job: 'expected'});
  assert.equal(trial.results.size, 0);
});
