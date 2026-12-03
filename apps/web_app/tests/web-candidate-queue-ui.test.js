const assert = require('node:assert/strict');
const fs = require('node:fs');
const test = require('node:test');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('async function runCandidateBatch()');
const end = source.indexOf("\ndocument.querySelector('#candidate-batch-start')", start);
const refreshStart = source.indexOf('async function refreshBatchWorkspace()');
const refreshEnd = source.indexOf('\n}', refreshStart) + 2;
const deadlineStart = source.indexOf('function listingDeadlinePast(');
const deadlineEnd = source.indexOf('function showListingDateEvidence(', deadlineStart);
assert.ok(start >= 0 && end > start && refreshStart >= 0 && refreshEnd > refreshStart);
assert.ok(deadlineStart >= 0 && deadlineEnd > deadlineStart);

function exercise({count, fallBackDuringFirstRefresh = false}) {
  const nodes = new Map();
  const node = (_tag, textContent = '') => ({
    textContent, children: [],
    replaceChildren() { this.children = []; },
    append(item) { this.children.push(item); },
  });
  const starts = [], checks = [], checkpoints = [];
  let active = 0, maxActive = 0, finished = 0, fullReads = 0;
  const context = {
    rankedRecovery: false,
    candidateBatch: {
      items: Array.from({length: count}, (_, index) => ({url: 'https://example.test/' + index, title: 'Role ' + index})),
      index: 0, phase: 'listing', task: null, job: null, events: [],
      stop: false, verify: fallBackDuringFirstRefresh,
    },
    candidateBatchRunning: false, applicationChecks: new Map(),
    applicationCheckState: result => result,
    renderCandidateBatch() {},
    saveCandidateBatch() {
      const batch = context.candidateBatch;
      checkpoints.push(batch ? [batch.index, batch.phase, batch.task, batch.job] : null);
    },
    updateCandidateSelection() {},
    async refresh() {
      fullReads++;
      if (fallBackDuringFirstRefresh) {
        context.rankedRecovery = true;
        throw new Error('Full workspace snapshot exceeds its size limit.');
      }
    },
    setTimeout: resolve => resolve(),
    element: node,
    document: {querySelector(selector) { if (!nodes.has(selector)) nodes.set(selector, node()); return nodes.get(selector); }},
    async api(path, body) {
      if (path === '/api/listing-inspect/start') {
        starts.push(body.url);
        active++;
        maxActive = Math.max(maxActive, active);
        return {task_id: 'listing-' + starts.length};
      }
      if (path === '/api/application-check/start') {
        checks.push(body.id);
        active++;
        maxActive = Math.max(maxActive, active);
        return {task_id: 'check-' + checks.length};
      }
      active--;
      if (path === '/api/application-check/status') {
        assert.equal(body.task_id, 'check-' + checks.length);
        return {status: 'complete', result: 'Fictional application review'};
      }
      assert.equal(path, '/api/listing-inspect/status');
      assert.equal(body.task_id, 'listing-' + starts.length);
      finished++;
      if (fallBackDuringFirstRefresh && finished === 2) {
        return {status: 'complete', review_only: true, review_reason: 'uncertain'};
      }
      return {
        status: 'complete',
        saved: {id: 'job-' + finished, existing: finished === 2 || finished === 3, observation_refreshed: finished === 2},
        job: finished === 1 ? {extraction: 'structured', valid_through_evidence: '2020-01-01'} : {},
        capture: {saved: true, complete: true, structured_source: 'captured'},
      };
    },
  };
  const titleNotice = source.split('\n').find(line => line.startsWith('function searchTitleNotice('));
  const execute = vm.runInNewContext([
    source.slice(deadlineStart, deadlineEnd), titleNotice, source.slice(refreshStart, refreshEnd),
    source.slice(start, end), 'runCandidateBatch',
  ].join('\n'), context);
  return execute().then(() => ({
    starts, checks, checkpoints, finished, fullReads, active, maxActive,
    status: nodes.get('#candidate-batch-status').textContent,
    messages: nodes.get('#candidate-batch-log').children.map(item => item.textContent),
  }));
}

test('candidate inspection processes 100 listings one at a time in the full dashboard', async () => {
  const result = await exercise({count: 100});
  assert.equal(result.starts.length, 100);
  assert.equal(result.finished, 100);
  assert.equal(result.fullReads, 100);
  assert.equal(result.maxActive, 1);
  assert.equal(result.active, 0);
  assert.match(result.status, /Finished: 100 of 100/);
  assert.match(result.messages[0], /deadline that may have passed/);
  assert.match(result.messages[1], /observation refreshed/);
  assert.match(result.messages[2], /observation not refreshed/);
});

test('candidate inspection continues from its saved phase when the full dashboard reaches its limit', async () => {
  const result = await exercise({count: 3, fallBackDuringFirstRefresh: true});
  assert.deepEqual(result.starts, ['https://example.test/0', 'https://example.test/1', 'https://example.test/2']);
  assert.deepEqual(result.checks, ['job-1', 'job-3']);
  assert.deepEqual(result.checkpoints[1], [0, 'check', null, 'job-1']);
  assert.equal(result.checkpoints.at(-1), null);
  assert.equal(result.fullReads, 1);
  assert.equal(result.maxActive, 1);
  assert.match(result.status, /Finished: 3 of 3/);
  assert.match(result.messages[2], /could not confirm this is a vacancy/);
});
