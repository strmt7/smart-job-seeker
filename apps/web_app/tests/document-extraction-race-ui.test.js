const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('async function reviewDocumentText(');
const end = source.indexOf('function openDocumentEvidencePanel(', start);
assert.ok(start >= 0 && end > start);
const shown = [], notices = [];
const panel = { children: [], replaceChildren(...children) { this.children = children; }, scrollIntoView() {} };
let resolveStatus;
const status = new Promise(resolve => { resolveStatus = resolve; });
let nonce=0;const storage=new Map();
const ctx = vm.createContext({
  documentReviewGeneration: 0, documentExtractionIssued: 0, documentExtractionView: null,
  document: { querySelector: () => panel }, element: (_tag, text) => text,
  setWorkspaceView() {}, bindDocumentReview() {}, beginDocumentReview: () => ++ctx.documentReviewGeneration,
  TextEncoder,performance:{now:()=>0},setTimeout:fn=>fn(),newDraftRequestId:()=>'b-'+String(++nonce).padStart(32,'0'),notify:message=>notices.push(message),
  sessionStorage:{getItem:k=>storage.get(k),setItem:(k,v)=>storage.set(k,v),removeItem:k=>storage.delete(k)},
  showDocument: document => shown.push(document),
  async api(path,body) {
    if(path.endsWith('status'))return status;
    if(body.id==='second')throw Object.assign(Error('Extraction awaiting collection'),{httpStatus:400});
    return {task_id:'document-extract-'+body.request_id,document_id:'first',mode:'normal',name:'first.txt',source_sha256:'a'.repeat(64)};
  },
});
vm.runInContext(source.slice(source.indexOf('const documentReadKey='),source.indexOf('let pdfPreviewBusy=')),ctx);
vm.runInContext(source.slice(start, end), ctx);
(async () => {
  const first = ctx.reviewDocumentText({ id: 'first', name: 'first.txt' }, {});
  await new Promise(resolve => setImmediate(resolve));
  const stillOpen = panel.children;
  await ctx.reviewDocumentText({ id: 'second', name: 'second.txt' }, {});
  assert.match(notices[0], /awaiting collection/);
  assert.equal(panel.children, stillOpen);
  resolveStatus({task_id:'document-extract-b-'+'0'.repeat(31)+'1',document_id:'first',mode:'normal',name:'first.txt',source_sha256:'a'.repeat(64),status:'complete',text:'Fictional CV',coverage:null});
  await first;
  assert.equal(shown.length, 1);
  assert.equal(shown[0].id, 'first');
  console.log('A failed second extraction preserves the accepted document review.');
})().catch(error => { console.error(error); process.exitCode = 1; });
