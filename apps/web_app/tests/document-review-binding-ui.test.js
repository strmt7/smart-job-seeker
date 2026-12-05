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
let nonce=0;const storage=new Map();
const ctx = vm.createContext({
  documentJobCheckGeneration: 0,
  documentReviewGeneration: 0,
  documentExtractionIssued: 0,
  documentExtractionView: null,
  notify: message => errors.push(message),
  document: { querySelector: selector => nodes[selector] },
  TextEncoder,performance:{now:()=>0},setTimeout:fn=>fn(),newDraftRequestId:()=>'b-'+String(++nonce).padStart(32,'0'),
  sessionStorage:{getItem:k=>storage.get(k),setItem:(k,v)=>storage.set(k,v),removeItem:k=>storage.delete(k)},
  beginDocumentReview() { return ++ctx.documentReviewGeneration; },
  setWorkspaceView(view) { views.push(view); },
  element: (_tag, text) => text,
  api: (route, body) => route === '/api/documents/extract-status'
    ? Promise.resolve({task_id:body.task_id,document_id:body.document_id==='third'?'outside':body.document_id,mode:body.mode,name:body.document_id==='second'?'Second.txt':'First.txt',source_sha256:'a'.repeat(64),status:'complete',text:`text for ${body.document_id}`,coverage:null})
    : new Promise(resolve => requests.push({ id:body.id,task:'document-extract-'+body.request_id,resolve})),
  showDocument: document => shown.push(document),
});
vm.runInContext(source.slice(source.indexOf('function bindDocumentReview('), source.indexOf('function showDocument(')), ctx);
vm.runInContext(source.slice(source.indexOf('const documentReadKey='),source.indexOf('let pdfPreviewBusy=')),ctx);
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
  requests[1].resolve({task_id:requests[1].task,document_id:'second',mode:'normal',name:'Second.txt',source_sha256:'a'.repeat(64)});
  await second;
  requests[0].resolve({task_id:requests[0].task,document_id:'first',mode:'normal',name:'First.txt',source_sha256:'a'.repeat(64)});
  await first;
  assert.deepEqual(shown.map(document => [document.id, document.text, document.job_id]), [['second', 'text for second', 'fixture-role']]);
  assert.equal(firstButton.disabled, false);
  assert.equal(secondButton.disabled, false);

  const mismatch = ctx.reviewDocumentText({ id: 'third', name: 'Third.txt' }, {});
  requests[2].resolve({task_id:'outside',document_id:'outside',mode:'normal',name:'Outside.txt',source_sha256:'a'.repeat(64)});
  await mismatch;
  assert.equal(shown.length, 1);
  assert.match(errors.at(-1), /did not match the original document/);
  assert.deepEqual(nodes['#packet'].children, ['First document']);
  console.log('Document reviews retain the current document, ignore late results and preserve the application editor.');
})().catch(error => { console.error(error); process.exitCode = 1; });
