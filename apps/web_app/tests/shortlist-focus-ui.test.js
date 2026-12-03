const assert = require('node:assert/strict');
const fs = require('node:fs');
const test = require('node:test');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const functions = ['shortlistJobButton', 'setShortlistPending', 'restoreJobControl', 'renderJobs'].map(name => {
  const start = source.indexOf(`\nfunction ${name}(`) + 1;
  assert.ok(start > 0, name);
  return source.slice(start, source.indexOf('\n}', start) + 2);
}).join('\n');

test('one shortlist request keeps every copy of the pending action focusable and clears failures', async () => {
  const buttons = [];
  const notifications = [];
  const requests = [];
  const document = { querySelectorAll: () => buttons };
  const context = {
    document,
    shortlisting: false,
    shortlistRequests: new Set(),
    element() {
      const attributes = new Map();
      const button = {
        dataset: {},
        attributes,
        setAttribute: (key, value) => attributes.set(key, value),
        removeAttribute: key => attributes.delete(key),
        addEventListener(_name, listener) { this.click = listener; },
      };
      buttons.push(button);
      return button;
    },
    api: (path, body) => new Promise((resolve, reject) => requests.push({ path, id: body.id, resolve, reject })),
    refresh: async () => {},
    notify: text => notifications.push(text),
  };
  vm.runInNewContext(functions, context);

  const first = context.shortlistJobButton({ id: 'one' });
  const other = context.shortlistJobButton({ id: 'two' });
  const pending = first.click();
  const secondView = context.shortlistJobButton({ id: 'one' });
  await first.click();
  await secondView.click();
  assert.equal(first.disabled, false);
  assert.equal(first.attributes.get('aria-disabled'), 'true');
  assert.equal(secondView.attributes.get('aria-disabled'), 'true');
  assert.equal(other.attributes.has('aria-disabled'), false);
  assert.deepEqual(requests.map(({ path, id }) => [path, id]), [['/api/shortlist', 'one']]);
  requests[0].reject(new Error('Fictional save failure'));
  await pending;
  assert.equal(first.attributes.has('aria-disabled'), false);
  assert.equal(secondView.attributes.has('aria-disabled'), false);
  const retry = secondView.click();
  assert.equal(requests.length, 2);
  requests[1].resolve();
  await retry;
  assert.deepEqual(notifications, ['Fictional save failure', 'Job shortlisted']);
});

test('redraw preserves a marked control only within its still-selected visible job panel', () => {
  const rows = ['one', 'two'].map(id => ({ job: { id } }));
  const defaultFocus = { dataset: {} };
  const document = { activeElement: defaultFocus };
  const panel = {
    dataset: { jobId: 'one' },
    hidden: false,
    closest: () => panel.hidden ? panel : null,
    querySelectorAll: () => panel.controls,
    querySelector: () => panel.controls.find(item => item.dataset.jobFocus === 'review-flag'),
  };
  function control(role, belongsToPanel = true) {
    const node = {
      dataset: { jobFocus: role },
      closest: () => belongsToPanel ? panel : null,
      focus: () => { document.activeElement = node; },
    };
    return node;
  }
  function redraw(row) {
    if (document.activeElement.closest?.() === panel) document.activeElement = defaultFocus;
    panel.dataset.jobId = row.job.id;
    panel.controls = ['preparation', 'original', 'heading', 'review-flag'].map(role => control(role));
  }
  let listRedraws = 0;
  const list = { querySelectorAll: () => [], replaceChildren() { listRedraws++; } };
  document.querySelector = selector => selector === '#jobs' ? list : {};
  document.createDocumentFragment = () => ({ append() {} });
  const context = {
    document,
    state: { jobs: rows, reviews: [] },
    stateRefreshApplied: 1,
    rankedRecovery: false,
    renderedJobPage: null,
    activeJobId: 'one',
    jobPage: 0,
    jobsPerPage: 100,
    reviewedOrder: null,
    fitObserver: null,
    fitRenderGeneration: 0,
    fitBadges: new Map(),
    filteredJobRows: () => rows,
    setActiveJob: id => { context.activeJobId = id; },
    observationElapsedSeconds: () => 0,
    renderSavedJobCard: () => ({}),
    renderSelectedJob: redraw,
    renderApplicationJob() {},
    showDuplicateCoverage() {},
    updateSelection() {},
    updateReviewSelection() {},
    loadFitBadges() {},
  };
  vm.runInNewContext(functions, context);

  for (const role of ['preparation', 'original', 'heading']) {
    document.activeElement = control(role);
    context.renderJobs();
    assert.equal(document.activeElement, panel.controls.find(item => item.dataset.jobFocus === role));
  }
  document.activeElement = control('review-reasons');
  context.renderJobs();
  assert.equal(document.activeElement.dataset.jobFocus, 'review-flag');
  document.activeElement = control('preparation');
  context.activeJobId = 'two';
  context.renderJobs();
  assert.equal(document.activeElement, defaultFocus);
  document.activeElement = control('preparation');
  panel.hidden = true;
  context.renderJobs();
  assert.equal(document.activeElement, defaultFocus);
  panel.hidden = false;
  const nav = control('heading', false);
  document.activeElement = nav;
  context.renderJobs();
  assert.equal(document.activeElement, nav);

  const before = listRedraws;
  context.renderJobs({ reuseVisiblePage: true });
  assert.equal(listRedraws, before);
  context.observationElapsedSeconds = () => 1;
  context.renderJobs({ reuseVisiblePage: true });
  assert.equal(listRedraws, before + 1);
  context.stateRefreshApplied++;
  context.renderJobs({ reuseVisiblePage: true });
  assert.equal(listRedraws, before + 2);
  context.filteredJobRows = () => rows.slice(0, 1);
  context.renderJobs({ reuseVisiblePage: true });
  assert.equal(listRedraws, before + 3);
});
