const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('function formAllowsFill(');
const end = source.indexOf('\n', start);
assert.ok(start >= 0 && end > start);
const allows = vm.runInNewContext(`(${source.slice(start, end)})`);
assert.equal(allows({manual_review: ['captcha present']}), false);
assert.equal(allows({manual_review: ['ambiguous form controls need manual review']}), false);
assert.equal(allows({manual_review: ['The application changed during inspection; this view is informational only. Inspect again before filling.']}), false);
assert.equal(allows({manual_review: []}), false);
assert.equal(allows({review_mode:'active',manual_review: []}), true);
for (const mode of ['manual','inspect_again','unknown',null]) {
  assert.equal(allows({review_mode:mode,manual_review:['Changed wording']}), false);
}
assert.equal(allows({}), false);
assert.ok(source.includes('if(formAllowsFill(result) && (result.suggestions.length || manualAnswers.length))'));
console.log('CAPTCHA advisory fill-control checks passed.');
