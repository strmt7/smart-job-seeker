const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const render = source.match(/^function showExportedPdf\([^\n]*\) \{[\s\S]*?^\}/m)?.[0];
assert.ok(render);
const element = (tag, textContent = '', className) => ({tag, textContent, className, addEventListener() {}});
const show = vm.runInNewContext(`(${render})`, {element});

function renderResult(details) {
  const panel = {
    items: [],
    replaceChildren(...items) { this.items = items; },
    append(...items) { this.items.push(...items); },
  };
  show(panel, {id: 'd', name: 'd.pdf', job_id: 'j', kind: 'cv', record_saved: true, ...details});
  return panel.items.map(item => item.textContent).join(' ');
}

assert.match(renderResult({draft_provenance_saved: true}), /includes the original draft and its checks. Those checks don’t cover later edits/);
assert.match(renderResult({draft_provenance_saved: false}), /original draft checks were unavailable and aren’t in the job record/);
for (const [status, expected] of [
  ['matches', /PDF text matches your draft, ignoring spacing. Check the layout before attaching/],
  ['differs', /PDF text differs from your draft. Correct it before attaching/],
  ['unavailable', /couldn’t compare the PDF text with your draft. Check each page before attaching/],
]) {
  assert.match(renderResult({text_check: {status}}), expected);
}
assert.match(renderResult({text_check: {status: 'unavailable', reason_code: 'missing_pdf_tools'}}),
  /Set up PDF tools in Settings.*Recheck PDF text/);
console.log('Document provenance UI checks passed.');
