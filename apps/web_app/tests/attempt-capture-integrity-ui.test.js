const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const section = source.match(/^function appendAttemptCaptureEvidence\([^]*?^}/m)?.[0];
assert.ok(section);
function messages(status) {
  const result = [];
  const entry = {append: item => result.push(item.text)};
  const element = (_tag, text, className) => ({text, className});
  const render = vm.runInNewContext(`(${section})`, {
    element, listingSnapshotNotice: () => '', materialArchiveNotice: () => '', window: {},
  });
  render(entry, {id:'fictional'}, {page_capture_integrity:status,page_capture_available:true});
  return result.join(' ');
}
assert.match(messages('match'), /listed in the unsigned manifest/);
assert.match(messages('partial_match'), /viewer and extracted files were not checked/);
assert.match(messages('mismatch'), /differs from its saved fingerprints/);
assert.match(messages('budget_exhausted'), /reached its read limit/);
assert.match(messages('legacy'), /predates fingerprint recording/);
assert.match(messages('unavailable'), /fingerprints could not be checked/);
console.log('Listing capture integrity UI checks passed.');
