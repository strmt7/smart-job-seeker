const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const updateStart = source.indexOf('function updateCandidateSelection()');
const updateEnd = source.indexOf('\nfunction ', updateStart + 1);
const syncStart = source.indexOf('function syncCandidateCheckboxes()');
const syncEnd = source.indexOf('\nasync function restoreCandidateSelection()', syncStart);
assert.ok(updateStart >= 0 && updateEnd > updateStart && syncStart >= 0 && syncEnd > syncStart);

let document;
function node(tag, text = '') {
  return {
    tag, text, children: [], listeners: {}, disabled: false,
    append(...items) { this.children.push(...items); },
    replaceChildren() { this.children = []; },
    setAttribute(name, value) { this[name] = value; },
    getAttribute(name) { return this[name] ?? null; },
    addEventListener(name, cb) { this.listeners[name] = cb; },
    contains(item) { return this === item || this.children.some(child => child.contains(item)); },
    querySelectorAll() { return this.children.flatMap(row => row.children.filter(child => child.tag === 'button')); },
    focus() { document.activeElement = this; },
  };
}
const list = node('ul');
const count = node('span');
const startButton = node('button');
const summary = node('summary');
const first = {url: 'https://example.org/job', title: 'Fictional engineer'};
const second = {url: 'https://example.org/another', title: 'Another role'};
const checkboxes = [first, first, second].map(item => ({checked: true, getAttribute: () => item.url}));
const selected = new Map([[first.url, first], [second.url, second]]);
let saves = 0;
document = {
  querySelector: id => ({
    '#selected-candidates-list': list, '#candidate-selected-count': count,
    '#candidate-batch-start': startButton, '#selected-candidates-review > summary': summary,
  })[id],
  querySelectorAll: () => checkboxes,
};
const context = {
  selectedCandidates: selected, candidateSelectionReady: true, candidateSelectionCanSave: true,
  candidateSelectionSaving: false, candidateSelectionSaved: 0, candidateSelectionRevision: 0,
  candidateBatchRunning: false, candidateBatch: null, element: node, document,
  saveCandidateSelection: () => saves++,
};
vm.runInNewContext(source.slice(updateStart, updateEnd) + '\n' + source.slice(syncStart, syncEnd), context);

context.updateCandidateSelection();
assert.equal(list.children.length, 2);
const row = list.children[0];
assert.equal(row.children[0].children[0].text, first.title);
assert.equal(row.children[0].children[1].text, first.url);
assert.equal(row.children[1].disabled, false);
context.candidateBatch = {};
context.updateCandidateSelection();
assert.equal(list.children[0].children[1].disabled, true);
context.candidateBatch = null;
context.updateCandidateSelection();
list.children[0].children[1].focus();
document.activeElement.listeners.click();
assert.equal(selected.size, 1);
assert.equal(saves, 1);
assert.deepEqual(checkboxes.map(box => box.checked), [false, false, true]);
assert.equal(document.activeElement, list.children[0].children[1]);
context.updateCandidateSelection();
assert.equal(document.activeElement, list.children[0].children[1]);
document.activeElement.listeners.click();
assert.equal(selected.size, 0);
assert.equal(saves, 2);
assert.deepEqual(checkboxes.map(box => box.checked), [false, false, false]);
assert.equal(count.textContent, '0 listings selected');
assert.equal(list.children[0].text, 'No listings selected.');
assert.equal(document.activeElement, summary);
assert.match(fs.readFileSync('apps/web_app/web/index.html', 'utf8'), /id="selected-candidates-list"/);
