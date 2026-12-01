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
const ctx = vm.createContext({
  documentReviewGeneration: 0, documentExtractionIssued: 0, documentExtractionView: null,
  document: { querySelector: () => panel }, element: (_tag, text) => text,
  setWorkspaceView() {}, bindDocumentReview() {}, beginDocumentReview: () => ++ctx.documentReviewGeneration,
  followDocumentExtraction: () => status, notify: message => notices.push(message),
  showDocument: document => shown.push(document),
  async api(_path, { id }) {
    if (id === 'second') throw Error('Extraction awaiting collection');
    return { task_id: 'one', id: 'first', name: 'first.txt' };
  },
});
vm.runInContext(source.slice(start, end), ctx);
(async () => {
  const first = ctx.reviewDocumentText({ id: 'first', name: 'first.txt' }, {});
  await new Promise(resolve => setImmediate(resolve));
  const stillOpen = panel.children;
  await ctx.reviewDocumentText({ id: 'second', name: 'second.txt' }, {});
  assert.match(notices[0], /awaiting collection/);
  assert.equal(panel.children, stillOpen);
  resolveStatus({ status: 'complete', text: 'Fictional CV' });
  await first;
  assert.equal(shown.length, 1);
  assert.equal(shown[0].id, 'first');
  console.log('A failed second extraction preserves the accepted document review.');
})().catch(error => { console.error(error); process.exitCode = 1; });
