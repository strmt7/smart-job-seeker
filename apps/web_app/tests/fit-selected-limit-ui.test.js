const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const html = fs.readFileSync('apps/web_app/web/index.html', 'utf8');
const line = prefix => {
  const found = source.split('\n').find(item => item.startsWith(prefix));
  assert.ok(found, `Missing ${prefix}`);
  return found;
};
const block = prefix => {
  const start = source.indexOf(`\n${prefix}`);
  const end = source.indexOf('\n}', start);
  assert.ok(start !== -1 && end !== -1, `Missing ${prefix}`);
  return source.slice(start + 1, end + 2);
};
const limit = line('const FIT_BATCH_LIMIT');
const update = block('function updateSelection()');
const allowed = block('function canRunFitBatch()');
const assess = block('function assessSelectedJobs()');
const click = line("document.querySelector('#assess-selected').addEventListener");
const restore = `${block('function restoreFitBatch(')}\nrestoreFitBatch();`;
assert.match(html, /checks up to 100 jobs, one at a time/);

function context(size, saved = null) {
  const nodes = new Map();
  const listeners = {};
  const storage = new Map(saved ? [['waypoint-fit-batch', JSON.stringify(saved)]] : []);
  const ctx = {
    selectedJobs: new Set(Array.from({length:size}, (_, i) => `job-${i}`)),
    reviewSelectedJobs: new Set(['other-page']),
    shortlisting: false, fitBatchRunning: false, autoFitRunning: false, selectionReconciled: true, rankedRecovery: false,
    saveJobSelection: () => true,
    fitBatch: null, runs: 0, lastOptions: null,
    document: {querySelectorAll: () => Array(size), querySelector(selector) {
      if (!nodes.has(selector)) nodes.set(selector, {addEventListener: (_type, fn) => { listeners[selector] = fn; }});
      return nodes.get(selector);
    }},
    sessionStorage: {getItem: key => storage.get(key), removeItem: key => storage.delete(key)},
    saveFitBatch() {}, runFitBatch(options) { ctx.runs++; ctx.lastOptions = options; },
  };
  vm.runInNewContext([limit, line('const JOB_SELECTION_LIMIT'), block('function updateSelectionTotal()'), update, allowed, assess, click].join('\n'), ctx);
  return {ctx, nodes, listeners, storage};
}
const full = context(100);
full.ctx.updateSelection();
assert.equal(full.nodes.get('#selection-total').textContent, '101');
assert.match(full.nodes.get('#outside-selection').textContent, /1 selected job is outside/);
assert.equal(full.nodes.get('#assess-selected').disabled, false);
full.listeners['#assess-selected']();
assert.equal(full.ctx.fitBatch.ids.length, 100);
assert.equal(full.ctx.runs, 1);
const over = context(101);
over.ctx.updateSelection();
assert.equal(over.nodes.get('#assess-selected').disabled, true);
over.listeners['#assess-selected']();
assert.equal(over.ctx.runs, 0);
const ranked = context(2);
ranked.ctx.rankedRecovery = true;
ranked.ctx.selectionReconciled = false;
ranked.ctx.updateSelection();
assert.equal(ranked.nodes.get('#assess-selected').disabled, false);
assert.equal(ranked.ctx.runs, 0, 'selection alone never starts a model');
ranked.listeners['#assess-selected']();
assert.deepEqual([...ranked.ctx.fitBatch.ids], ['job-0', 'job-1']);
assert.equal(ranked.ctx.lastOptions.resumeRanked, true);
ranked.ctx.fitBatchRunning = true;
ranked.listeners['#assess-selected']();
assert.equal(ranked.ctx.runs, 1, 'a click while running does not dispatch the same batch again');
over.ctx.rankedRecovery = true;
over.ctx.selectionReconciled = false;
over.ctx.updateSelection();
assert.equal(over.nodes.get('#assess-selected').disabled, true);
over.listeners['#assess-selected']();
assert.equal(over.ctx.runs, 0);
const saved = {ids:Array.from({length:100}, (_, i) => `job-${i}`), index:42, failed:0};
const resumed = context(0, saved);
vm.runInNewContext(restore, resumed.ctx);
assert.equal(resumed.ctx.fitBatch.index, 42);
assert.equal(resumed.ctx.runs, 0);
assert.match(block('async function openSavedWorkspace('), /await refresh\(\);\s*if \(fitBatch\) void runFitBatch\(\);/);
const oversized = context(0, {...saved, ids:[...saved.ids, 'job-100']});
vm.runInNewContext(restore, oversized.ctx);
assert.equal(oversized.ctx.fitBatch, null);
assert.equal(oversized.ctx.runs, 0);
assert.equal(oversized.storage.has('waypoint-fit-batch'), false);
const unscoped = context(0, {...saved, index:saved.ids.length, task:'previous-task'});
vm.runInNewContext(restore, unscoped.ctx);
assert.equal(unscoped.ctx.fitBatch, null);
assert.equal(unscoped.storage.has('waypoint-fit-batch'), false);

(async () => {
  let active = 0, started = 0, maxActive = 0, fullRefreshes = 0;
  const updated = [], notices = [], scoped = [];
  let inactive = new Set(), unavailableAtAdmission;
  const test = context(0).ctx;
  Object.assign(test, {
    fitBatch: {ids:saved.ids, index:0, failed:0, task:null, stop:false},
    fitBatchRunning:false, state:{jobs:[]}, renderFitBatch() {},
    refresh:async()=>{ fullRefreshes++; }, updateSelection(){}, scheduleAutomaticFit(){},
    showAutomaticFit(id) { updated.push(id); }, reviewedOrderChanged() {},
    notify(message) { notices.push(message); },
    readShortlistContext: async ([id]) => {
      scoped.push(id);
      return [{id, status:inactive.has(id) ? 'archived' : 'ready'}];
    },
    setTimeout:fn=>fn(),
    api:async (path, body) => {
      if (path === '/api/fit/pending') return {active:false};
      if (path === '/api/fit/start') {
        assert.equal(body.batch,true);
        if (body.id === unavailableAtAdmission) return {status:'skipped',reason:'inactive_job'};
        active++; started++; maxActive=Math.max(maxActive,active); return {task_id:body.id};
      }
      if (path === '/api/fit/status') {
        if (body.task_id === 'stale-pointer') {
          assert.equal(body.job_id, 'remaining');
          throw Error('This assessment belongs to another saved job');
        }
        assert.equal(body.job_id, body.task_id === 'pending' ? 'previous' : body.task_id);
        active--; return {status:'complete',saved:true};
      }
      throw Error(`Unexpected endpoint ${path}`);
    },
  });
  vm.runInNewContext([line('function fitTaskReferenceUnavailable('),
    block('async function refreshBatchWorkspace('), block('async function inactiveFitBatchJob('),
    block('async function runFitBatch('), block('async function stopFitBatch(')].join('\n'), test);
  await test.runFitBatch();
  assert.equal(started, 100);
  assert.equal(fullRefreshes, 1);
  assert.deepEqual(scoped, saved.ids);
  assert.deepEqual(updated, saved.ids);
  assert.equal(maxActive, 1);
  assert.equal(test.fitBatch, null);
  inactive = new Set(['job-0']);
  test.fitBatch = { ids: ['job-0', 'job-1'], index: 0, failed: 0, task: null, stop: false };
  await test.runFitBatch();
  assert.equal(started, 101);
  assert.match(test.document.querySelector('#fit-batch-status').textContent, /1 archived or unavailable job skipped/);
  inactive.clear();
  test.state.jobs = [{ job: { id: 'job-0', state: 'discovered' }, excluded_reasons: ['remote: hybrid or on-site work stated'] }];
  test.fitBatch = { ids: ['job-0'], index: 0, failed: 0, task: null, stop: false };
  await test.runFitBatch();
  assert.equal(started, 102, 'a user-selected assessment can include a constraint mismatch');

  unavailableAtAdmission = 'job-0';
  test.fitBatch = {ids:['job-0','job-1'],index:0,failed:0,task:null,stop:false};
  test.refresh = async () => { throw Error('Workspace unavailable after final save'); };
  await test.runFitBatch();
  assert.equal(started,103);
  assert.equal(test.fitBatch,null);
  assert.match(notices[0], /Assessments collected.*Workspace unavailable/);
  assert.match(test.document.querySelector('#fit-batch-status').textContent, /finished: 2 of 2.*1 archived or unavailable/);
  unavailableAtAdmission = undefined;

  test.rankedRecovery = true;
  test.selectionReconciled = false;
  active = 1;
  test.fitBatch = {ids:['previous','archived','remaining'],index:0,failed:0,task:'pending',stop:false};
  test.refresh = async () => { throw Error('Ranked workspace response limit'); };
  test.showAutomaticFit = () => {};
  scoped.length = 0;
  inactive.add('archived');
  await test.runFitBatch();
  assert.equal(test.fitBatch.index, 1);
  assert.equal(test.fitBatch.task, null);
  assert.equal(started, 103);
  assert.deepEqual(scoped, []);
  assert.match(test.document.querySelector('#fit-batch-status').textContent, /Resume assessments/);
  await test.runFitBatch({resumeRanked:true});
  assert.deepEqual(scoped, ['archived', 'remaining']);
  assert.equal(started, 104);
  assert.equal(test.fitBatch, null);
  assert.match(test.document.querySelector('#fit-batch-status').textContent, /1 archived or unavailable job skipped/);
  test.fitBatch = {ids:['remaining'],index:0,failed:0,task:'stale-pointer',stop:false};
  await test.runFitBatch();
  assert.equal(test.fitBatch.index, 0);
  assert.equal(test.fitBatch.task, null);
  assert.equal(started, 104);
  assert.match(test.document.querySelector('#fit-batch-status').textContent, /belongs to another saved job/);
  test.readShortlistContext = async ([id]) => [{id,status:'missing'}];
  assert.equal(await test.inactiveFitBatchJob('missing-job'), true);
  let discard;
  test.fitBatch = {ids:['remaining'],index:0,failed:0,task:'pending-stop',stop:false};
  test.api = (path, body) => {
    assert.equal(path, '/api/fit/discard');
    assert.equal(body.task_id, 'pending-stop');
    assert.equal(body.job_id, 'remaining');
    return new Promise(resolve => { discard = resolve; });
  };
  const stopping = test.stopFitBatch();
  assert.equal(test.fitBatchRunning, true);
  await test.runFitBatch({resumeRanked:true});
  assert.equal(test.fitBatch.task, 'pending-stop');
  discard({discarded:true});
  await stopping;
  assert.equal(test.fitBatch, null);
  console.log('Selected fit batch limit, recovery and sequential execution checks passed.');
})().catch(error=>{console.error(error);process.exitCode=1;});
