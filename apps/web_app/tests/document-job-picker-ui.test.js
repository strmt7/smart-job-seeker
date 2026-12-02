const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('function documentJobPicker(');
const end = source.indexOf('\nfunction showDocumentVisual(', start);
assert.ok(start >= 0 && end > start);
const document = {activeElement: null, createElement: element};
function element(tag, textContent = '') {
  return {tag, textContent, children: [], events: {}, value: '',
    append(...nodes) { this.children.push(...nodes); },
    replaceChildren(...nodes) { this.children = nodes; },
    addEventListener(event, callback) { this.events[event] = callback; },
    setAttribute(key, value) { this[key] = value; },
    focus() { document.activeElement = this; },
  };
}
const rows = Array.from({length: 130}, (_, i) => ({
  job: {id: `role-${i}`, title: 'Engineer', employer: 'Atelier', location: 'Montréal', requisition_id: `REQ-${i}`},
  archived: i === 129,
}));
const state = {jobs: rows};
const picker = vm.runInNewContext(`(${source.slice(start, end)})`, {element, document, state,
  Option: function(textContent, value) { this.textContent = textContent; this.value = value; },
});
const {field, select} = picker('Job for review', 'role-129');
const [label, , paging, status] = field.children;
const [previous, next] = paging.children;
const [search] = label.children;
assert.equal(select.value, 'role-129');
assert.match(select.children[1].textContent, /REQ-129.*Archived/);
assert.equal(select.children.length, 52);
const seen = new Set();
function visit() {
  for (const option of select.children) if (option.value) seen.add(option.value);
  assert.ok(select.children.length <= 52);
  assert.equal(select.value, 'role-129');
}
visit(); next.focus(); next.events.click(); visit(); next.events.click(); visit();
assert.equal(seen.size, 130);
assert.equal(next.disabled, true);
assert.equal(document.activeElement, previous);
search.value = 'req-128 Montre\u0301al'; search.events.input();
assert.deepEqual(select.children.map(option => option.value), ['', 'role-129', 'role-128']);
assert.equal(previous.disabled, true);
select.value = 'role-128'; select.events.change();
search.value = 'no-such-listing'; search.events.input();
assert.match(status.textContent, /No matching jobs.*selection retained/);
assert.equal(select.value, 'role-128');
select.value = ''; select.events.change();
search.value = ''; search.events.input();
assert.equal(select.value, '');
assert.equal(select.children.length, 51);
next.events.click();
select.value = 'role-60'; select.events.change();
state.jobs = rows.slice(0, 2);
next.focus(); next.events.click();
assert.equal(select.value, '');
assert.deepEqual(select.children.map(option => option.value), ['', 'role-0', 'role-1']);
assert.equal(document.activeElement, select);
const small = picker('Small list', 'absent');
assert.deepEqual(small.field.children, [small.select]);
assert.equal(small.select.children.length, 3);
assert.equal(small.select.value, '');
console.log('Document job selection pages, pending identity, normalized search and archived roles passed.');
