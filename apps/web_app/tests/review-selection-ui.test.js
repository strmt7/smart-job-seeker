const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const selection = source.match(/^function setActiveJob\([^]*?^}/m)[0];
const sync = source.match(/^function syncReviewSelection\([^]*?^}/m)[0];
const panel = {dataset: {reviewJobId:'original'}, disabled:false};
const notice = {};
let mounted = false;
const context = {
  activeJobId: null,
  activeJobKey: 'saved-job',
  document: {querySelector(selector) {
    if (!mounted) return null;
    if (selector === '#form-preview .form-session-content') return panel;
    if (selector === '#form-preview .form-review-switch') return notice;
    throw Error('Unexpected selector');
  }},
};
vm.runInNewContext(selection + '\n' + sync, context);
assert.equal(context.setActiveJob('other'), true);
// A delayed inspection for the previous job arrives after selection changed.
mounted = true;
context.syncReviewSelection();
function check(hidden, canReturn) {
  assert.equal(panel.hidden,hidden);
  assert.equal(panel.inert,hidden);
  assert.equal(notice.hidden,!canReturn);
}
check(true,true);
assert.equal(context.setActiveJob('original'),true);
check(false,false);
assert.equal(context.setActiveJob('original'),false);
context.setActiveJob(null);
check(true,true);
panel.disabled = true;
context.syncReviewSelection();
check(true,false);
context.setActiveJob('original');
check(false,false);
assert.equal(panel.disabled,true);
