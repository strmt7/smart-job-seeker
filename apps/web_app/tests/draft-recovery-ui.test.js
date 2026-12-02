const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('let draftFollowing=false;');
const end = source.indexOf('\nfunction showLetter(', start);
assert.ok(start >= 0 && end > start);

async function fixture(active, saved, outcome, duringPoll) {
  const storage = new Map(saved ? [['waypoint-draft', JSON.stringify(saved)]] : []);
  const calls = [], shown = [], history = [];
  const context = {
    sessionStorage: {
      getItem: key => storage.get(key) || null,
      setItem: (key, value) => storage.set(key, value),
      removeItem: key => storage.delete(key),
    },
    api: async (path, body) => {
      calls.push({ path, body });
      if (path === '/api/draft/pending') return active;
      assert.equal(path, '/api/draft/status');
      duringPoll?.(storage);
      if (outcome instanceof Error) throw outcome;
      return outcome;
    },
    setTimeout: fn => fn(),
    showLetter: (job, draft, digest, task) => shown.push([job.title, draft, digest, task]),
    setWorkspaceView: view => assert.equal(view, 'applications'),
    document: { querySelector: () => ({ replaceChildren: (...nodes) => history.push(...nodes), append: node => history.push(node) }) },
    element: (_tag, text) => text,
  };
  const recover = vm.runInNewContext(`${source.slice(start, end)}; recoverPendingDraft`, context);
  return { recover, calls, shown, history, storage };
}

(async () => {
  const saved = { task: 'old', job: 'saved-job' };
  const active = { task_id: 'active-task', job_id: 'active-job' };
  const none = { task_id: null };
  const current = job => ({ status: 'complete', current: true, saved: true, job_id: job,
    job: { id: job, title: 'Current title', employer: 'Fixture' }, draft: 'reviewed text', digest: 'fictional' });
  let f = await fixture(active, saved, current(active.job_id));
  assert.equal(await f.recover(), true);
  assert.deepEqual(f.shown, [['Current title', 'reviewed text', 'fictional', active.task_id]]);
  assert.equal(f.calls[1].body.task_id, active.task_id);
  assert.equal(f.calls[1].body.job_id, active.job_id);
  assert.equal(f.storage.size, 0);

  f = await fixture(none, saved, { ...current(saved.job), current: false, draft: { paragraphs: [{text: 'Earlier draft text'}] } });
  assert.equal(await f.recover(), true);
  assert.deepEqual(f.shown, []);
  assert.ok(f.history.includes('Earlier draft text'));
  assert.equal(f.calls[1].body.task_id, saved.task);
  assert.equal(f.calls[1].body.job_id, saved.job);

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
  f = await fixture(none, null, null);
  assert.equal(await f.recover(), false);
  assert.equal(f.calls.length, 1);
  console.log('Draft recovery preserves the selected job, revision, historical view and pending retries.');
})().catch(error => { console.error(error); process.exitCode = 1; });
