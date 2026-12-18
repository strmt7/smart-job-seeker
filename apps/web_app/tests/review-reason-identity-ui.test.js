'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const test = require('node:test');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('function reviewReasonLabel(');
const end = source.indexOf('function sourceApplicationLink(', start);
assert.ok(start > 0 && end > start);

test('similar pending checks display distinct labels and resolve the exact original reason', async () => {
  const reasons = [7, 9].map(revision => ({
    reason: 'Visual form review pending: form-visual-review-b-' + String(revision).repeat(32),
    revision,
  }));
  reasons.push({reason:'Contact the recruiter', revision:12});
  const requests = [];
  function element(tag, text) {
    return {tag, text, children:[], dataset:{}, isConnected:true,
      addEventListener(name, fn) { this[name] = fn; },
      append(...nodes) { this.children.push(...nodes); },
      replaceChildren(...nodes) { this.children = nodes; },
      setAttribute(name, value) { this[name] = value; }};
  }
  const context = {element, document:{}, notify(){}, async refresh(){},
    async readWorkspace(){ return {reasons}; },
    async api(path, body){ requests.push([path, {...body}]); return {removed:true}; }};
  const manager = vm.runInNewContext(source.slice(start, end) + 'reviewReasonManager', context);
  const panel = manager({id:'job'});
  panel.open = true;
  await panel.toggle();
  const rows = panel.children[1].children;
  assert.equal(rows.length, 3);
  assert.notEqual(rows[0].children[0].text, rows[1].children[0].text);
  assert.equal(rows[2].children[0].text, reasons[2].reason);
  for (const row of rows) {
    const [label, button] = row.children;
    assert.doesNotMatch(label.text, /[a-f0-9]{32}/i);
    assert.ok(button['aria-label'].includes(label.text));
  }
  await rows[1].children[1].click();
  assert.deepEqual(requests, [['/api/review/resolve', {id:'job', ...reasons[1]}]]);
});
