const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const numberHelper = source.split('\n').find(line => line.startsWith('function isNumberField('));
const start = source.indexOf('function replacementReviewKind(');
const end = source.indexOf('function savedCoverLetterControl(', start);
assert.ok(start >= 0 && end > start);

function node(tag, text = '') {
  return {
    tag, textContent: text, style: {}, children: [], value: '', checked: false, disabled: false, isConnected: true,
    append(...items) { this.children.push(...items); },
    addEventListener(name, fn) { this[name] = fn; },
    setAttribute() {},
  };
}

(async () => {
  const panel = node('panel'), approvals = new Map(), pending = [];
  const desired = new Map([['#choice', 'Beta'], ['#text', 'New answer'], ['#multi', '["Beta"]'], ['#check', 'false']]);
  const result = {
    session_id: 'session',
    fields: [
      {selector: '#choice', label: 'Work arrangement', field_type: {select: {options: ['Alpha', 'Beta']}}},
      {selector: '#text', label: 'Notes', field_type: 'text_area'},
      {selector: '#multi', label: 'Skills', field_type: {multi_select: {options: ['Alpha', 'Beta']}}},
      {selector: '#check', label: 'Travel', field_type: 'checkbox'},
      {selector: '#private', label: 'Private answer', field_type: 'text', sensitive: true},
    ],
  };
  const ctx = {
    result, panel, approvals, desiredSelection: selector => desired.get(selector) || '',
    document: {createElement: node, createTextNode: text => node('text', text)}, element: node,
    Option: function(text, value) { this.textContent = text; this.value = value; }, notify() {},
    api: (url, body) => new Promise(resolve => { pending.push({url, body, resolve}); }),
  };
  vm.runInNewContext(`${numberHelper}\n${source.slice(start, end)}\nappendReplacementReview(panel, result, desiredSelection, approvals);`, ctx);
  const [details] = panel.children;
  const pick = details.children.find(item => item.tag === 'select');
  const inspect = details.children.find(item => item.textContent === 'Inspect current answer');
  const clear = details.children.find(item => item.textContent === 'Clear replacement approvals');
  const message = details.children.find(item => item.textContent.startsWith('Choose a field'));
  const ack = details.children.find(item => item.tag === 'label').children[0];
  const status = details.children.find(item => item.textContent === 'No replacements approved.');
  const values = details.children.find(item => item.tag === 'pre');
  const selection = {selection: {label: 'Alpha', value: 'a'}, digest: 'a'.repeat(64)};
  const text = {text: {value: 'Old answer\nSecond line'}, digest: 'b'.repeat(64)};
  assert.equal(pick.children.some(item => item.value === '#private'), false);

  pick.value = '#choice';
  const first = inspect.click();
  const choiceRequest = pending.shift();
  assert.equal(choiceRequest.url, '/api/form/selection-snapshot');
  assert.equal(choiceRequest.body.session_id, 'session');
  assert.equal(choiceRequest.body.selector, '#choice');
  choiceRequest.resolve(selection);
  await first;
  assert.match(message.textContent, /Work arrangement: review/);
  assert.match(values.textContent, /Current value:\nAlpha/);
  assert.equal(ack.disabled, false);
  ack.checked = true;
  ack.change();
  assert.equal(approvals.get('#choice').expected, 'Beta');
  assert.match(status.textContent, /Work arrangement/);

  desired.set('#choice', 'Alpha');
  panel.input();
  assert.equal(ack.disabled, true);
  assert.match(message.textContent, /answer changed/);
  assert.equal(approvals.has('#choice'), false);

  const old = inspect.click();
  const oldReply = pending.shift();
  pick.value = '#text';
  pick.change();
  const newer = inspect.click();
  pending.shift().resolve(text);
  await newer;
  oldReply.resolve(selection);
  await old;
  assert.match(values.textContent, /Old answer\nSecond line/);
  ack.checked = true;
  ack.change();
  assert.equal(approvals.get('#text').expected, 'New answer');

  const cleared = inspect.click();
  clear.click();
  pending.shift().resolve(text);
  await cleared;
  assert.equal(ack.disabled, true);
  assert.equal(approvals.size, 0);
  assert.equal(values.textContent, '');
  assert.equal(message.textContent, 'Replacement approvals cleared.');

  pick.value = '#multi';
  const multi = inspect.click();
  pending.shift().resolve({choice: {kind: 'multi', selections: [{label: 'Alpha', value: 'a'}]}, digest: 'c'.repeat(64)});
  await multi;
  assert.match(values.textContent, /Alpha.*\n\nReviewed replacement:\nBeta/);
  ack.checked = true;
  ack.change();
  assert.equal(approvals.get('#multi').expected, '["Beta"]');

  pick.value = '#check';
  const check = inspect.click();
  pending.shift().resolve({choice: {kind: 'checkbox', checked: true, selections: []}, digest: 'd'.repeat(64)});
  await check;
  assert.match(values.textContent, /Checked\n\nReviewed replacement:\nUnchecked/);
  desired.set('#check', 'true');
  ack.checked = true;
  ack.change();
  assert.equal(approvals.has('#check'), false);
  assert.equal(ack.disabled, true);
  assert.match(message.textContent, /answer changed/);
  console.log('Selection replacement review UI checks passed.');
})().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
