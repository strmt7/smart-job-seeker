const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('function prefillOutcomeSummary(');
const end = source.indexOf('\n}', start);
assert.ok(start > 0 && end > start);
const summary = vm.runInNewContext(`(${source.slice(start, end + 2)})`);
assert.equal(summary({filled: 3, entered: 1, already_matching: 2}), 'At entry, 1 field was filled and 2 fields already matched.');
assert.equal(summary({filled: 2, entered: 2, already_matching: 0}), 'At entry, 2 fields were filled.');
assert.equal(summary({filled: 1, entered: 0, already_matching: 1}), 'At entry, 1 field already matched.');
assert.equal(summary({filled: 0, entered: 0, already_matching: 0}), 'No fields were checked at entry.');
for(const receipt of [{filled: 2, entered: 1, already_matching: 2}, {filled: 2}, null])
 assert.equal(summary(receipt), 'Check the current form. The entry counts could not be confirmed.');
assert.ok(source.includes('prefillOutcomeSummary(outcome)'));
console.log('Prefill outcome UI checks passed.');
