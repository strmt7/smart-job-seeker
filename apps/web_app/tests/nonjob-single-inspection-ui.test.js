const assert = require('node:assert/strict');
const fs = require('node:fs');
const test = require('node:test');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const pendingKey = 'waypoint-listing-inspection';
function codeBetween(start, end) {
  const first = source.indexOf(start);
  const last = source.indexOf(end, first);
  assert.ok(first >= 0 && last > first);
  return source.slice(first, last);
}
const implementation = [
  codeBetween('function listingDeadlinePast(', 'function showListingDateEvidence('),
  codeBetween('function listingReviewOnlyMessage(', '\nasync function inspectWebCandidate('),
  codeBetween('async function refreshBatchWorkspace(', '\n/**'),
  codeBetween('const listingInspectionKey=', 'async function runCandidateBatch('),
  codeBetween('function clearListingInspectionReference(', '\nasync function offerListingRecovery('),
].join('\n');

function exercise(receipt, {rankedRecovery = false, refreshError, newerTask} = {}) {
  let refreshes = 0;
  const notices = [], requests = [];
  const session = new Map([[pendingKey, 'owned']]);
  const context = {
    rankedRecovery,performance:{now:()=>0},
    setTimeout: resolve => resolve(),
    sessionStorage: {getItem: key => session.get(key), removeItem: key => session.delete(key)},
    async refresh() {
      refreshes++;
      if (refreshError) throw new Error(refreshError);
    },
    notify: notice => notices.push(notice),
    async api(path, payload) {
      requests.push([path, payload.task_id]);
      if (newerTask) session.set(pendingKey, newerTask);
      return {...receipt};
    },
  };
  const follow = vm.runInNewContext(implementation + '\nfollowListingInspection', context);
  return {follow, notices, requests, session, refreshes: () => refreshes};
}

test('review-only listing inspections explain each reason without reading the full dashboard', async () => {
  const scenarios = [
    [undefined, false, /may not be a vacancy.*nothing was saved/],
    ['uncertain', false, /could not confirm this is a vacancy.*nothing was saved/],
    ['not_vacancy', true, /used excerpts; omitted text/],
    ['redirect', false, /redirected to another page; nothing was saved/],
  ];
  for (const [review_reason, classification_sampled, message] of scenarios) {
    const trial = exercise({status: 'complete', saved: null, review_only: true, review_reason, job: {classification_sampled}});
    assert.equal((await trial.follow('owned')).review_only, true);
    assert.match(trial.notices[0], message);
    assert.equal(trial.refreshes(), 0);
    assert.equal(trial.session.has(pendingKey), false);
    assert.deepEqual(trial.requests, [['/api/listing-inspect/status', 'owned']]);
  }
});

test('the ranked view keeps a saved inspection receipt without a full-dashboard read', async () => {
  const trial = exercise({status: 'complete', saved: {id: 'saved-role', existing: false}}, {rankedRecovery: true});
  const result = await trial.follow('owned');
  assert.equal(result.saved.id, 'saved-role');
  assert.equal(result.inspection_task_id, 'owned');
  assert.match(trial.notices[0], /Structured listing added/);
  assert.equal(trial.refreshes(), 0);
  assert.equal(trial.session.has(pendingKey), false);
});

test('a dashboard refresh failure preserves the saved result and a newer task pointer', async () => {
  const trial = exercise({status: 'complete', saved: {id: 'saved-role', existing: false}}, {
    refreshError: 'Workspace read unavailable.', newerTask: 'newer',
  });
  assert.equal((await trial.follow('owned')).saved.id, 'saved-role');
  assert.match(trial.notices[0], /Structured listing added.*Could not refresh saved jobs/);
  assert.equal(trial.refreshes(), 1);
  assert.equal(trial.session.get(pendingKey), 'newer');
});

test('an incomplete saved listing receipt keeps the exact task collectable', async () => {
  const trial = exercise({status: 'complete'});
  await assert.rejects(trial.follow('owned'), /Saved listing result is incomplete/);
  assert.equal(trial.refreshes(), 0);
  assert.equal(trial.session.get(pendingKey), 'owned');
});

test('an unrecognized inspection status keeps the task available for collection', async () => {
  for (const receipt of [{}, {status: 'unrecognized', error: 'Temporary reply'}]) {
    const trial = exercise(receipt);
    await assert.rejects(trial.follow('owned'), /Listing inspection status is incomplete/);
    assert.equal(trial.session.get(pendingKey), 'owned');
    assert.equal(trial.refreshes(), 0);
  }
});
