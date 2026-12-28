const assert = require('node:assert/strict');
const fs = require('node:fs');
const test = require('node:test');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const line = signature => source.split('\n').find(value => value.startsWith(signature));
const block = signature => {
  const start = source.indexOf(`\n${signature}`) + 1;
  assert.ok(start > 0, signature);
  return source.slice(start, source.indexOf('\n}', start) + 2);
};
const availability = [line('function jobNeedsAvailabilityReview('), line('function activeWorkspaceJob(')];
const row = (id, archived, archive_revision = 0) => ({
  job: { id, title: `Fixture ${id}`, employer: 'Fictional Company', location: '', state: 'discovered' },
  ...(archived === undefined ? {} : { archived, archive_revision }),
});

test('active, archived, availability and all filters preserve saved jobs and active bulk selection', () => {
  const visibility = { value: 'active' };
  const query = { value: '' };
  const context = {
    state: { reviews: [], jobs: [row('legacy'), row('active', false), row('archive', true, 1),
      { ...row('closed'), jobicy_status: { status: 'closed', checked_at: 300 } },
      { ...row('unknown'), jobicy_status: { status: 'unknown', checked_at: 300 } }] },
    document: { querySelector: key => ({
      '#filter': query, '#job-visibility-filter': visibility, '#review-only': { checked: false },
    })[key] },
  };
  vm.runInNewContext([...availability, block('function filteredJobRows('), block('function reconcileJobSelection(')].join('\n'), context);
  const visible = () => context.filteredJobRows().map(item => item.job.id).join(',');
  assert.equal(visible(), 'legacy,active');
  visibility.value = 'archived';
  assert.equal(visible(), 'archive');
  visibility.value = 'availability';
  assert.equal(visible(), 'closed,unknown');
  visibility.value = 'all';
  assert.equal(visible(), 'legacy,active,archive,closed,unknown');
  query.value = 'archive';
  assert.equal(visible(), 'archive');
  const selected = new Set(['legacy', 'archive', 'closed', 'unknown', 'missing']);
  context.reconcileJobSelection(selected, context.state.jobs);
  assert.deepEqual([...selected], ['legacy']);
});

test('shortlist contains active shortlisted jobs and drafts, including with a search', () => {
  const values = { '#filter': { value: '' }, '#job-visibility-filter': { value: 'shortlist' },
    '#review-only': { checked: false }, '#observation-filter': { checked: false } };
  const jobs = [row('saved'), row('one'), row('two'), row('archived', true), row('closed')];
  for (const item of jobs.slice(1)) item.job.state = 'shortlisted';
  jobs[2].job.state = 'prepared';
  jobs[4].jobicy_status = { status: 'closed', checked_at: 300 };
  const context = {
    state: { jobs, reviews: [{ job_id: 'two' }] },
    document: { querySelector: name => values[name] },
  };
  vm.runInNewContext([...availability, block('function canSelectJobForReview('),
    block('function filteredJobRows(')].join('\n'), context);
  const visible = () => context.filteredJobRows().map(item => item.job.id).join(',');
  assert.equal(visible(), 'one,two');
  values['#filter'].value = ' ONE ';
  assert.equal(visible(), 'one');
  values['#review-only'].checked = true;
  assert.equal(visible(), '');
  values['#filter'].value = '';
  assert.equal(visible(), 'two');
});

function visibilityFixture({ refresh, api } = {}) {
  const actions = [];
  const notices = [];
  const requests = [];
  const context = {
    state: { jobs: [row('one', false)] },
    stateRefreshIssued: 1,
    stateRefreshApplied: 1,
    rankedRefreshPending: new Set(),
    selectedJobs: new Set(['one']),
    reviewSelectedJobs: new Set(['one']),
    jobVisibilityRequests: new Set(),
    element(_tag, text) {
      const attributes = new Map();
      const button = {
        text, attributes, dataset: {},
        setAttribute: (key, value) => attributes.set(key, value),
        removeAttribute: key => attributes.delete(key),
        addEventListener(_key, listener) { this.click = listener; },
      };
      actions.push(button);
      return button;
    },
    document: { querySelectorAll: () => actions },
    api: (path, body) => {
      requests.push({ path, ...body });
      return api(body);
    },
    refresh: () => refresh(context),
    reviewQueue: [],
    notify: text => notices.push(text),
    resetReviewedOrder() {},
    renderJobs() {},
    renderReviewQueue() {},
    scheduleAutomaticFit() {},
  };
  vm.runInNewContext([block('function jobVisibilityButton('), block('function applySavedJobVisibility(')].join('\n'), context);
  const button = options => context.jobVisibilityButton(context.state.jobs[0], options);
  return { context, button, requests, notices };
}

test('archive and restore confirm one revisioned transition and retain the accepted result on a read failure', async () => {
  let finish;
  const example = visibilityFixture({
    api: body => new Promise(resolve => {
      finish = () => resolve({ archived: body.archived, archive_revision: body.archive_revision + 1 });
    }),
    refresh: async () => { throw new Error('Fictional refresh failure'); },
  });
  const { context, button, requests, notices } = example;
  context.stateRefreshIssued = 2;
  context.rankedRefreshPending.add(2);
  const start = button();
  const archived = start.click();
  const reloaded = button();
  await reloaded.click();
  assert.equal(start.attributes.get('aria-disabled'), 'true');
  assert.equal(reloaded.attributes.get('aria-disabled'), 'true');
  assert.equal(requests.length, 1);
  assert.deepEqual(requests[0], { path: '/api/jobs/visibility', id: 'one', archived: true, archive_revision: 0 });
  finish();
  await archived;
  const saved = context.state.jobs[0];
  assert.equal(saved.archived, true);
  assert.equal(saved.archive_revision, 1);
  assert.equal(saved.job.state, 'discovered');
  assert.equal(context.stateRefreshApplied, 2);
  assert.equal(context.selectedJobs.size + context.reviewSelectedJobs.size, 0);
  assert.match(notices[0], /Job archived.*could not refresh/);
  context.rankedRefreshPending.clear();
  context.stateRefreshIssued = 3;
  const restore = button();
  assert.equal(restore.text, 'Restore job');
  const restored = restore.click();
  finish();
  await restored;
  assert.equal(context.state.jobs[0].archived, false);
  assert.equal(context.state.jobs[0].archive_revision, 2);
  assert.equal(context.state.jobs[0].job.state, 'discovered');
  assert.equal(notices[1], 'Job restored');
});

test('a saved job opened independently applies its exact acknowledgement and reloads only its own context on conflict', async () => {
  let stale = false, reloads = 0;
  const changes = [];
  const {button, requests, notices} = visibilityFixture({
    api: async body => {
      if (stale) throw Object.assign(new Error('Fictional conflict'), {httpStatus: 409});
      return {archived: body.archived, archive_revision: body.archive_revision + 1};
    },
    refresh: async () => assert.fail('A scoped action refreshed the full ranking'),
  });
  const action = button({apply: change => changes.push(change), reload: async () => { reloads += 1; }});
  await action.click();
  assert.deepEqual(changes, [{archived: true, archive_revision: 1}]);
  assert.equal(notices[0], 'Job archived');
  stale = true;
  await action.click();
  assert.equal(requests.length, 2);
  assert.equal(reloads, 1);
  assert.match(notices[1], /changed in another window/);
});

test('a stale action reloads the other window’s revision once and waits for another user action', async () => {
  const error = Object.assign(new Error('Fictional conflict'), { httpStatus: 409 });
  const { context, button, requests, notices } = visibilityFixture({
    api: async () => { throw error; },
    refresh: async ctx => { ctx.state.jobs = [row('one', true, 1)]; },
  });
  const stale = button();
  await stale.click();
  assert.equal(requests.length, 1);
  assert.equal(context.state.jobs[0].archive_revision, 1);
  assert.equal(button().text, 'Restore job');
  assert.equal(stale.attributes.has('aria-disabled'), false);
  assert.match(notices[0], /changed in another window/);
});

test('automatic assessments collect pending results and skip roles outside the current criteria', async () => {
  const finished = [];
  const checked = [];
  const started = [];
  const nodes = new Map();
  const memory = new Map([['waypoint-auto-fit', JSON.stringify({ job: 'previous', task: 'existing' })]]);
  const reason = 'remote: hybrid or on-site work stated';
  const archivedWhileChecking = row('archived-while-checking', false);
  const excludedWhileChecking = row('excluded-while-checking', false);
  const jobs = [row('previous', true, 1), archivedWhileChecking, excludedWhileChecking,
    { ...row('excluded'), excluded_reasons: [reason] }, row('active'),
    { ...row('unconfirmed'), unknown_constraints: ['remote: remote status not established'] }];
  let pendingReads = 0;
  const context = {
    autoFitRunning: false,
    autoFitPaused: false,
    autoFitRescan: false,
    autoFitRankedEnabled: false,
    autoFitBasis: '',
    autoFitAttempted: new Set(),
    fitBatch: null,
    rankedRecovery: false,
    state: { jobs, profile: { auto_assess_ai: 'on', instructions: 'Fictional criteria' }, facts: [] },
    document: { querySelector(key) { if (!nodes.has(key)) nodes.set(key, {}); return nodes.get(key); } },
    sessionStorage: {
      getItem: key => memory.get(key),
      setItem: (key, value) => memory.set(key, value),
      removeItem: key => memory.delete(key),
    },
    setTimeout: resolve => resolve(),
    updateSelection() {},
    showAutomaticFit: id => finished.push(id),
    async api(path, body) {
      if (path === '/api/fit/batch') {
        checked.push(...body.ids);
        return { results: body.ids.map(id => ({ id, status: 'missing' })) };
      }
      if (path === '/api/fit/pending') {
        pendingReads += 1;
        if (pendingReads === 1) {
          context.state.jobs = context.state.jobs.map(row => row === archivedWhileChecking ? {...row, archived: true} : row);
        }
        if (pendingReads === 2) excludedWhileChecking.excluded_reasons = [reason];
        return { active: false };
      }
      if (path === '/api/fit/start') {
        assert.equal(body.automatic, true);
        started.push(body.id);
        return { task_id: 'started' };
      }
      assert.equal(path, '/api/fit/status');
      assert.equal(body.job_id, body.task_id === 'existing' ? 'previous' : started.at(-1));
      return { status: 'complete', saved: true };
    },
  };
  const taskReference = source.split('\n').find(line => line.startsWith('function fitTaskReferenceUnavailable('));
  const singleFitHelpers = source.slice(source.indexOf('const singleFitStorageKey'),
    source.indexOf('function fitTaskReferenceUnavailable('));
  vm.runInNewContext([...availability, taskReference, singleFitHelpers, block('function automaticFitHasEvidence('),
    block('function automaticFitEligible('), block('async function runAutomaticFit(')].join('\n'), context);
  await context.runAutomaticFit();
  assert.deepEqual(checked, ['archived-while-checking', 'excluded-while-checking', 'active', 'unconfirmed']);
  assert.deepEqual(started, ['active', 'unconfirmed']);
  assert.deepEqual(finished, ['previous', 'active', 'unconfirmed']);

  context.rankedRecovery = true;
  memory.set('waypoint-auto-fit', JSON.stringify({ job: 'previous', task: 'existing' }));
  checked.length = started.length = finished.length = 0;
  await context.runAutomaticFit();
  assert.deepEqual(checked, []);
  assert.deepEqual(started, []);
  assert.deepEqual(finished, ['previous']);
  assert.equal(memory.has('waypoint-auto-fit'), false);

  context.rankedRecovery = false;
  const api = context.api;
  context.api = async (path, body) => {
    if (path === '/api/fit/pending') context.rankedRecovery = true;
    return api(path, body);
  };
  await context.runAutomaticFit();
  assert.deepEqual(started, []);

  context.rankedRecovery = false;
  context.api = async (path, body) => {
    if (path !== '/api/fit/start') return api(path, body);
    assert.equal(body.automatic, true);
    started.push(body.id);
    return {status: 'skipped', reason: body.id === 'active' ? 'inactive_job' : 'disabled'};
  };
  finished.length = 0;
  await context.runAutomaticFit();
  assert.deepEqual(started, ['active', 'unconfirmed']);
  assert.deepEqual(finished, []);
  assert.equal(memory.size, 0);
  assert.equal(nodes.get('#auto-fit-status').textContent, 'Automatic estimates are off in saved settings.');
});
