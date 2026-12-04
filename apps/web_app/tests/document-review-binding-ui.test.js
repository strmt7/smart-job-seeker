const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const reviewSelectors = ['#document-preview', '#pdf-preview', '#document-job-check', '#document-review-task'];
const nodes = Object.fromEntries([...reviewSelectors, '#packet', '#documents-section'].map(selector => [selector, {
  dataset: { documentId: 'first' },
  children: ['First document'],
  replaceChildren(...content) { this.children = content; },
  scrollIntoView() {},
}]));
const requests = [];
const shown = [];
const views = [];
const errors = [];
const ctx = vm.createContext({
  documentJobCheckGeneration: 0,
  documentReviewGeneration: 0,
  documentExtractionIssued: 0,
  documentExtractionView: null,
  notify: message => errors.push(message),
  document: { querySelector: selector => nodes[selector] },
  followDocumentRead: status => status(),
  beginDocumentReview() { return ++ctx.documentReviewGeneration; },
  setWorkspaceView(view) { views.push(view); },
  element: (_tag, text) => text,
  api: (route, { id, task_id }) => route === '/api/documents/extract-status'
    ? Promise.resolve({ status: 'complete', text: task_id })
    : new Promise(resolve => requests.push({ id, resolve })),
  showDocument: document => shown.push(document),
});
vm.runInContext(source.slice(source.indexOf('function bindDocumentReview('), source.indexOf('function showDocument(')), ctx);
vm.runInContext(source.slice(source.indexOf('async function reviewDocumentText('), source.indexOf('async function previewPdf(')), ctx);

ctx.bindDocumentReview('first');
assert.deepEqual(nodes['#pdf-preview'].children, ['First document']);
assert.equal(ctx.documentJobCheckGeneration, 0);
ctx.bindDocumentReview('second');
for (const selector of reviewSelectors) {
  assert.deepEqual(nodes[selector].children, []);
  assert.equal(nodes[selector].dataset.documentId, 'second');
}
assert.equal(ctx.documentJobCheckGeneration, 1);
nodes['#document-preview'].children = ['Second document'];
ctx.bindDocumentReview('second');
assert.deepEqual(nodes['#document-preview'].children, ['Second document']);
assert.equal(ctx.documentJobCheckGeneration, 1);
assert.ok(source.includes('bindDocumentReview(documentResult.id)'));
assert.equal(ctx.openDocumentEvidencePanel({ id: 'second' }), nodes['#document-review-task']);
assert.equal(views.at(-1), 'documents');
assert.deepEqual(nodes['#packet'].children, ['First document']);

(async () => {
  const firstButton = {}, secondButton = {};
  const first = ctx.reviewDocumentText({ id: 'first', name: 'First.txt' }, firstButton);
  const second = ctx.reviewDocumentText({ id: 'second', name: 'Second.txt' }, secondButton, { jobId: 'fixture-role' });
  assert.deepEqual(requests.map(request => request.id), ['first', 'second']);
  requests[1].resolve({ id: 'second', task_id: 'text for second', name: 'Second.txt' });
  await second;
  requests[0].resolve({ id: 'first', task_id: 'text for first', name: 'First.txt' });
  await first;
  assert.deepEqual(shown.map(document => [document.id, document.text, document.job_id]), [['second', 'text for second', 'fixture-role']]);
  assert.equal(firstButton.disabled, false);
  assert.equal(secondButton.disabled, false);

  const mismatch = ctx.reviewDocumentText({ id: 'third', name: 'Third.txt' }, {});
  requests[2].resolve({ id: 'outside', task_id: 'wrong text', name: 'Outside.txt' });
  await mismatch;
  assert.equal(shown.length, 1);
  assert.match(errors.at(-1), /different document/);
  assert.deepEqual(nodes['#packet'].children, ['First document']);
  console.log('Document reviews retain the current document, ignore late results and preserve the application editor.');
})().catch(error => { console.error(error); process.exitCode = 1; });
