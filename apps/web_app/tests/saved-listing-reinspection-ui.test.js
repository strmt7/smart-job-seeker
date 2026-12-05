const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const test = require('node:test');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('function savedListingReinspection(');
const end = source.indexOf('function showReinspectionPreview(', start);
assert.ok(start >= 0 && end > start);

function setup() {
  const job = { id: 'job-1', title: 'Engineer', canonical_url: 'https://example.test/job' };
  const row = { job };
  const workspace = { dataset: { view: 'job' } };
  const panel = {};
  const requests = [], opened = [], previews = [], notices = [];
  let finish;
  const context = {
    api: async (route, body) => { requests.push([route, body]); return { task_id: 'task-1' }; },
    element: () => ({ disabled: false, addEventListener(_name, listener) { this.click = listener; } }),
    sessionStorage: { setItem() {} }, activeJobId: job.id,
    notify: message => notices.push(message),
    document: { querySelector: selector => selector === '#workspace-pane' ? workspace : panel },
    state: { jobs: [row] }, listingComparisons: new WeakMap(),
    runStandaloneListingInspection: (url,choices) => {requests.push(['listing-inspection',{url,...choices}]);return new Promise(resolve=>{finish=resolve;});},
    openJobDetails: id => opened.push(id),
    showReinspectionPreview: (target, result) => previews.push([target, result]),
  };
  vm.runInNewContext(source.slice(start, end), context);
  const button = context.savedListingReinspection(job);
  const click = async () => {
    const pending = button.click();
    await new Promise(resolve => setImmediate(resolve));
    return { pending, finish };
  };
  return { job, row, workspace, panel, context, button, requests, opened, previews, notices, click };
}

test('inspection opens only the matching saved job', async () => {
  const { job, row, panel, context, button, requests, opened, previews, click } = setup();
  const operation = await click();
  const result = { saved: { id: job.id } };
  operation.finish(result);
  await operation.pending;
  assert.equal(requests[0][0], 'listing-inspection');
  assert.equal(requests[0][1].purpose,'reinspection');
  assert.equal(requests[0][1].savedJob,job.id);
  assert.equal(requests[0][1].url, job.canonical_url);
  assert.deepEqual(opened, [job.id]);
  assert.deepEqual(previews, [[panel, result]]);
  assert.equal(context.listingComparisons.get(row), result);

  const mismatch = await click();
  mismatch.finish({ saved: { id: 'different-job' } });
  await mismatch.pending;
  assert.equal(previews.length, 1);
  assert.equal(opened.length, 1);
  assert.equal(button.disabled, false);
});

test('inspection finishing in the background preserves the chosen role and view', async () => {
  const { job, row, workspace, context, opened, previews, notices, click } = setup();
  const operation = await click();
  context.activeJobId = 'job-2';
  workspace.dataset.view = 'documents';
  const result = { saved: { id: job.id } };
  operation.finish(result);
  await operation.pending;
  assert.equal(context.activeJobId, 'job-2');
  assert.equal(workspace.dataset.view, 'documents');
  assert.deepEqual(opened, []);
  assert.deepEqual(previews, []);
  assert.equal(context.listingComparisons.get(row), result);
  assert.match(notices.at(-1), /Inspection finished for Engineer/);
});
