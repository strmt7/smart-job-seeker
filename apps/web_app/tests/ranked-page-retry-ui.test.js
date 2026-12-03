const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('function rankedRecoveryPages(');
const end = source.indexOf('\nfunction renderSavedJobCard(', start);
assert.ok(start >= 0 && end > start);

function element(tag, textContent = '') {
  const attributes = new Map();
  return {
    tag, textContent, children: [], events: {}, isConnected: true,
    append(...children) { this.children.push(...children); },
    prepend(...children) { this.children.unshift(...children); },
    replaceChildren(...children) { this.children = children; },
    addEventListener(event, run) { this.events[event] = run; },
    setAttribute(name, value) { attributes.set(name, value); },
    getAttribute(name) { return attributes.get(name); },
  };
}
const replies = [];
const selectedJobs = new Set(['off-page']);
const storedSelections = [];
const create = vm.runInNewContext(`${source.slice(start, end)}\nrankedRecoveryPages`, {
  element,
  document: {createElement: tag => element(tag), activeElement: null},
  Option: function (label, value) { Object.assign(this, {label, value}); },
  selectedJobs,
  sessionStorage: {},
  saveJobSelection: (_storage, ids) => { storedSelections.push([...ids]); return true; },
  shortlisting: false,
  readWorkspace: (_path, payload) => new Promise((resolve, reject) => replies.push({payload, resolve, reject})),
});
const {panel, refresh: refreshAfterSave} = create(() => {}, () => {}, null, async () => {});
panel.open = true;
const filters = panel.children.find(child => child.tag === 'form');
const status = panel.children.find(child => child.getAttribute('role') === 'status');
const rows = panel.children.find(child => child.tag === 'ol');
const navigation = panel.children.find(child => child.children.some(control => control.textContent === 'Next ranked page'));
const selection = panel.children.find(child => child.children.some(control => control.textContent === 'Clear job selection'));
const [selectVisible, clearSelection] = selection.children;
const [previous, next, refresh] = navigation.children;
const input = filters.children[0].children[0];
const visibility = filters.children[1].children[0];
input.value = 'fictional';
visibility.value = 'active';
const confirmed = {id: 'current', title: 'Confirmed role', employer: 'Fictional employer', can_shortlist: true};
const second = {id: 'next', title: 'Next role', employer: 'Fictional employer'};
const firstCursor = {ordinal: 0};
const nextCursor = {ordinal: 50};
const unavailable = () => Object.assign(new Error('Workspace reader unavailable.'), {httpStatus: 503});
const settle = () => new Promise(resolve => setImmediate(resolve));
const titles = () => rows.children.map(row => row.children[0].textContent);

(async () => {
  filters.events.submit({preventDefault() {}});
  replies.at(-1).resolve({status: 'current', total: 51, jobs: [confirmed], first: firstCursor, next: nextCursor});
  await settle();
  assert.deepEqual(titles(), ['Confirmed role']);
  selectVisible.events.click();
  assert.deepEqual(storedSelections.at(-1), ['off-page', 'current']);
  const reading = replies.length;
  clearSelection.events.click();
  assert.deepEqual(storedSelections.at(-1), []);
  assert.equal(clearSelection.getAttribute('aria-disabled'), 'true');
  assert.equal(rows.children[0].children.at(-1).children[0].checked, false);
  assert.equal(replies.length, reading, 'clearing selection does not read ranked jobs');

  next.events.click();
  replies.at(-1).reject(unavailable());
  await settle();
  assert.deepEqual(titles(), ['Confirmed role']);
  assert.match(status.textContent, /Showing confirmed page 1/);
  assert.equal(next.getAttribute('aria-disabled'), 'false');

  next.events.click();
  assert.equal(replies.at(-1).payload.cursor, nextCursor);
  replies.at(-1).resolve({status: 'current', jobs: [second], next: null});
  await settle();
  assert.deepEqual(titles(), ['Next role']);

  previous.events.click();
  assert.equal(replies.at(-1).payload.cursor, firstCursor);
  replies.at(-1).resolve({status: 'changed'});
  await settle();
  assert.equal(replies.at(-1).payload.cursor, null);
  replies.at(-1).reject(unavailable());
  await settle();
  assert.equal(titles().length, 0);
  assert.doesNotMatch(status.textContent, /Showing confirmed page/);

  refresh.events.click();
  replies.at(-1).resolve({status: 'current', total: 1, jobs: [second], first: firstCursor, next: null});
  await settle();
  assert.deepEqual(titles(), ['Next role']);
  assert.match(status.textContent, /1 job$/);

  refresh.events.click();
  refreshAfterSave();
  replies.at(-1).reject(unavailable());
  await settle();
  assert.equal(titles().length, 0);
  assert.doesNotMatch(status.textContent, /Showing confirmed page/);
})().catch(error => { console.error(error); process.exitCode = 1; });
