const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('function rankedRecoveryPages(');
const end = source.indexOf('\nfunction renderSavedJobCard(', start);
assert.ok(start >= 0 && end > start);

async function checkSelectedRefresh() {
  const refreshStart = source.indexOf('  async function refreshSelectedJob(');
  const refreshEnd = source.indexOf('\n  }', refreshStart) + 4;
  assert.ok(refreshStart >= 0 && refreshEnd > refreshStart);
  const replies = [];
  const row = (archived, archive_revision) => ({row: {job: {id: 'saved-job'}, archived, archive_revision}});
  const view = {
    activeJobId: 'saved-job',
    panel: {dataset: {jobId: 'saved-job'}},
    selectionRequest: 1,
    selectedRevision: 1,
    recheckRequest: 0,
    selectedDetails: row(false, 0),
    selectedStatus: {textContent: ''},
    recheckError: undefined,
    isCurrentRecovery: () => true,
    readSelected: () => new Promise((resolve, reject) => replies.push({resolve, reject})),
    updateSelectedDetails(details) {
      view.selectedDetails = details;
      view.selectedRevision++;
    },
  };
  const refresh = vm.runInNewContext(`(${source.slice(refreshStart, refreshEnd)})`, view);
  const beforeArchive = refresh('saved-job');
  view.updateSelectedDetails(row(true, 1));
  replies.shift().resolve(row(false, 0));
  await beforeArchive;
  assert.deepEqual(view.selectedDetails, row(true, 1));

  const earlier = refresh('saved-job', true);
  const newer = refresh('saved-job');
  const current = replies.pop();
  current.resolve(row(false, 2));
  await newer;
  replies.shift().reject(new Error('An earlier request failed'));
  await earlier;
  assert.deepEqual(view.selectedDetails, row(false, 2));
  assert.equal(view.selectedStatus.textContent, '');
}

function element(tag, textContent = '') {
  const attributes = new Map();
  return {
    tag, textContent, children: [], events: {}, isConnected: true,
    append(...children) { this.children.push(...children); },
    prepend(...children) { this.children.unshift(...children); },
    replaceChildren(...children) { this.children = children; },
    addEventListener(event, run) { this.events[event] = run; },
    setAttribute(name, value) { attributes.set(name, value); },
    getAttribute(name) { return attributes.get(name); },
  };
}
const replies = [];
const fitChecks = [];
const selectedJobs = new Set(['off-page']);
const storedSelections = [];
const context = {
  element,
  document: {createElement: tag => element(tag), activeElement: null},
  Option: function (label, value) { Object.assign(this, {label, value}); },
  selectedJobs,
  sessionStorage: {},
  saveJobSelection: (_storage, ids) => { storedSelections.push([...ids]); return true; },
  shortlisting: false,
  FIT_SORT_LIMIT: 2000,
  reviewedOrderGeneration: 0,
  collectFitSort: async ids => ({scores: new Map([[ids.at(-1), 90]]), message: 'Sorted one review.', revision: 'revision'}),
  orderByReviewedFit: (rows, scores) => [...rows].sort((a, b) => (scores.get(b.id) ?? 0) - (scores.get(a.id) ?? 0)),
  checkFitSortRevision: revision => new Promise((resolve, reject) => fitChecks.push({revision, resolve, reject})),
  readWorkspace: (_path, payload) => new Promise((resolve, reject) => replies.push({payload, resolve, reject})),
};
const selectionLimit = source.split('\n').find(line => line.startsWith('const JOB_SELECTION_LIMIT ='));
assert.ok(selectionLimit);
const create = vm.runInNewContext(`${selectionLimit}\n${source.slice(start, end)}\nrankedRecoveryPages`, context);
const {panel, refresh: refreshAfterSave} = create(() => {}, () => {}, null, async () => {});
panel.open = true;
const filters = panel.children.find(child => child.tag === 'form');
const status = panel.children.find(child => child.getAttribute('role') === 'status');
const rows = panel.children.find(child => child.tag === 'ol');
const navigation = panel.children.find(child => child.children.some(control => control.textContent === 'Next ranked page'));
const selection = panel.children.find(child => child.children.some(control => control.textContent === 'Clear job selection'));
const [selectVisible, clearSelection] = selection.children;
const [previous, next, refresh] = navigation.children;
const input = filters.children[0].children[0];
const visibility = filters.children[1].children[0];
input.value = 'fictional';
visibility.value = 'active';
const confirmed = {id: 'current', title: 'Confirmed role', employer: 'Fictional employer', can_shortlist: true};
const second = {id: 'next', title: 'Next role', employer: 'Fictional employer'};
const firstCursor = {ordinal: 0};
const nextCursor = {ordinal: 50};
const unavailable = () => Object.assign(new Error('Workspace reader unavailable.'), {httpStatus: 503});
const settle = () => new Promise(resolve => setImmediate(resolve));
const titles = () => rows.children.map(row => row.children[0].textContent);

(async () => {
  filters.events.submit({preventDefault() {}});
  replies.at(-1).resolve({status: 'current', total: 51, jobs: [confirmed], first: firstCursor, next: nextCursor});
  await settle();
  assert.deepEqual(titles(), ['Confirmed role']);
  selectVisible.events.click();
  assert.deepEqual(storedSelections.at(-1), ['off-page', 'current']);
  const reading = replies.length;
  clearSelection.events.click();
  assert.deepEqual(storedSelections.at(-1), []);
  assert.equal(clearSelection.getAttribute('aria-disabled'), 'true');
  assert.equal(rows.children[0].children.at(-1).children[0].checked, false);
  assert.equal(replies.length, reading, 'clearing selection does not read ranked jobs');

  next.events.click();
  replies.at(-1).reject(unavailable());
  await settle();
  assert.deepEqual(titles(), ['Confirmed role']);
  assert.match(status.textContent, /Showing confirmed page 1/);
  assert.equal(next.getAttribute('aria-disabled'), 'false');

  next.events.click();
  assert.equal(replies.at(-1).payload.cursor, nextCursor);
  replies.at(-1).resolve({status: 'current', jobs: [second], next: null});
  await settle();
  assert.deepEqual(titles(), ['Next role']);

  previous.events.click();
  assert.equal(replies.at(-1).payload.cursor, firstCursor);
  replies.at(-1).resolve({status: 'changed'});
  await settle();
  assert.equal(replies.at(-1).payload.cursor, null);
  replies.at(-1).reject(unavailable());
  await settle();
  assert.equal(titles().length, 0);
  assert.doesNotMatch(status.textContent, /Showing confirmed page/);

  refresh.events.click();
  replies.at(-1).resolve({status: 'current', total: 1, jobs: [second], first: firstCursor, next: null});
  await settle();
  assert.deepEqual(titles(), ['Next role']);
  assert.match(status.textContent, /1 job$/);

  refresh.events.click();
  refreshAfterSave();
  replies.at(-1).reject(unavailable());
  await settle();
  assert.equal(titles().length, 0);
  assert.doesNotMatch(status.textContent, /Showing confirmed page/);

  const firstJobs = Array.from({length: 50}, (_, index) => ({...confirmed, id: `role-${index}`}));
  const firstPage = {status: 'current', total: 51, jobs: firstJobs, first: firstCursor, next: nextCursor};
  const lastPage = {status: 'current', jobs: [second], next: null};
  const sort = panel.children.flatMap(child => child.children).find(control => control.textContent === 'Sort ranked jobs by reviewed fit');
  const reset = panel.children.flatMap(child => child.children).find(control => control.textContent === 'Restore ranked order');
  const fitStatus = panel.children.filter(child => child.tag === 'p')[1];
  refresh.events.click();
  replies.at(-1).resolve(firstPage);
  await settle();

  async function beginSort() {
    const existingChecks = fitChecks.length;
    sort.events.click();
    assert.equal(replies.at(-1).payload.cursor, firstCursor);
    replies.at(-1).resolve(firstPage);
    await settle();
    assert.equal(replies.at(-1).payload.cursor, nextCursor);
    replies.at(-1).resolve(lastPage);
    await settle();
    assert.equal(replies.at(-1).payload.cursor, nextCursor);
    assert.equal(fitChecks.length, existingChecks, 'the final rank read precedes fit verification');
    replies.at(-1).resolve(lastPage);
    await settle();
    assert.equal(fitChecks.length, existingChecks + 1);
    assert.equal(fitChecks.at(-1).revision, 'revision');
  }

  await beginSort();
  fitChecks.at(-1).reject(Object.assign(new Error('Assessment inputs changed.'), {code: 'fit_sort_changed'}));
  await settle();
  assert.equal(replies.at(-1).payload.cursor, firstCursor);
  replies.at(-1).resolve(firstPage);
  await settle();
  assert.equal(titles()[0], confirmed.title);
  assert.equal(reset.hidden, true);
  assert.match(fitStatus.textContent, /Fit information changed/);

  await beginSort();
  fitChecks.at(-1).resolve();
  await settle();
  assert.equal(titles()[0], second.title);
  assert.equal(reset.hidden, false);

  next.events.click();
  assert.equal(replies.at(-1).payload.cursor, nextCursor);
  replies.at(-1).resolve(lastPage);
  await settle();
  context.reviewedOrderGeneration++;
  fitChecks.at(-1).resolve();
  await settle();
  assert.equal(replies.at(-1).payload.cursor, firstCursor);
  replies.at(-1).resolve(firstPage);
  await settle();
  assert.equal(titles()[0], confirmed.title);
  assert.equal(reset.hidden, true);
  assert.match(fitStatus.textContent, /Fit information changed/);

  await checkSelectedRefresh();
})().catch(error => { console.error(error); process.exitCode = 1; });
