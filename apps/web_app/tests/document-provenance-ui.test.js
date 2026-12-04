const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const render = source.match(/^function showExportedPdf\(panel, result\) \{[\s\S]*?^\}/m)?.[0];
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

assert.match(renderResult({draft_provenance_saved: true}), /advisory evidence checks were also saved/);
assert.match(renderResult({draft_provenance_saved: false}), /generated draft evidence was unavailable/);
for (const [status, expected] of [
  ['matches', /Selectable PDF text matched/],
  ['differs', /Selectable PDF text differs/],
  ['unavailable', /Selectable PDF text could not be checked/],
]) {
  assert.match(renderResult({text_check: {status}}), expected);
}
assert.match(renderResult({text_check: {status: 'unavailable', reason_code: 'missing_pdf_tools'}}),
  /Set up PDF tools in Settings.*Recheck PDF text/);
console.log('Document provenance UI checks passed.');
