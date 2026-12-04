const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('function documentRow(');
const end = source.indexOf('async function readRankedWorkspace(', start);
assert.ok(start >= 0 && end > start);

function element(tag, text) {
  return {
    tag, text, children: [],
    append(...children) { this.children.push(...children); },
    setAttribute() {},
    addEventListener(_type, listener) { this.click = listener; },
  };
}

for (const [file, expected, actions] of [
  ['cv.PDF', 'layout', ['Review text', 'Download', 'Check CV against job', 'Check for job', 'Review PDF visually', 'Preview PDF']],
  ['cv.docx', 'normal', ['Review text', 'Download', 'Check CV against job', 'Convert to PDF']],
  ['notes.md', 'normal', ['Review text', 'Download', 'Convert to PDF']],
  ['certificate.jpeg', null, ['Download', 'Convert to PDF']],
  ['archive.zip', null, ['Download']],
]) {
  let options;
  const doc = {id: 'fixture', name: file, size: 1234};
  const context = {
    element,
    documentPreparationStatus: () => 'Review fixture',
    document: { querySelector: () => ({ value: 'layout' }) },
    reviewDocumentText(target, button, configuration) {
      assert.equal(target, doc);
      assert.equal(button, buttons[0]);
      options = configuration;
    },
  };
  const row = vm.runInNewContext(`(${source.slice(start, end)})`, context)(doc, {cv_template_id: doc.id});
  const buttons = row.children.filter(child => child.tag === 'button');
  assert.deepEqual(buttons.map(button => button.text), actions);
  assert.ok(buttons.every(button => button.type === 'button'));
  assert.equal(row.children[0].children[1].children.at(-1).text, 'Selected CV template');
  if (expected) {
    buttons[0].click();
    assert.equal(options.mode, expected);
  }
}
console.log('PDF text review mode applies only to PDF extraction.');
