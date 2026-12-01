const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf("extract.addEventListener('click'");
const end = source.indexOf('item.append(identity);', start);
assert.ok(start >= 0 && end > start);

for (const [file, expected] of [['cv.PDF', 'layout'], ['cv.docx', 'normal']]) {
  let click, options;
  const extract = { addEventListener(_type, listener) { click = listener; } };
  const doc = { id: 'fixture', name: file };
  const context = {
    doc, extract,
    document: { querySelector: () => ({ value: 'layout' }) },
    reviewDocumentText(target, button, configuration) {
      assert.equal(target, doc);
      assert.equal(button, extract);
      options = configuration;
    },
  };
  vm.runInNewContext(source.slice(start, end), context);
  click();
  assert.equal(options.mode, expected);
}
console.log('PDF text review mode applies only to PDF extraction.');
