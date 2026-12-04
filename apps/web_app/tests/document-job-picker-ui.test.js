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
    removeAttribute(key) { delete this[key]; },
    focus() { document.activeElement = this; },
  };
}
const roles = Array.from({length: 130}, (_, i) => ({
  id: 'role-' + i, title: 'Engineer', employer: 'Atelier', location: 'Montréal',
  requisition_id: 'REQ-' + i, archived: i === 129,
}));
let revision = '1';
const requests = [];
let timer, failOnce = false;
let delayed = null;
const picker = vm.runInNewContext(`(${source.slice(start, end)})`, {
  element, document,
  Option: function(textContent, value) { this.textContent = textContent; this.value = value; },
  setTimeout(callback) { timer = callback; },
  clearTimeout() { timer = null; },
  readWorkspace: async (route, body) => {
    assert.equal(route, '/api/documents/roles');
    requests.push(body);
    if (failOnce) { failOnce = false; throw new Error('Try again'); }
    if (delayed && body.query === 'delayed') return delayed;
    const {query, cursor, selected, archive = 'all'} = body;
    if (cursor && (cursor.revision !== revision || cursor.archive !== archive)) return {status:'changed'};
    const words = query.normalize('NFC').toLowerCase().split(/\s+/).filter(Boolean);
    const matching = roles.filter(role => (archive === 'all' || role.archived === (archive === 'archived')) && words.every(word =>
      [role.requisition_id, role.location, role.id].join(' ').toLowerCase().includes(word)));
    const from = cursor?.offset || 0;
    return {
      status:'current', selected:roles.find(role => role.id === selected) || null,
      roles:matching.slice(from,from + 50),
      next: matching.length > from + 50 ? {offset:from + 50,revision,archive} : null,
    };
  },
});
async function check() {
  const savedPicker = picker('Job for review', 'role-129');
  const {field, select} = savedPicker;
  const [label, , paging, status] = field.children;
  const [previous, next, retry] = paging.children;
  const [search] = label.children;
  assert.equal(select.disabled,true);
  assert.equal(savedPicker.selectionReady,false);
  await new Promise(setImmediate);
  assert.equal(savedPicker.selectionReady,true);
  assert.equal(select.value,'role-129');
  assert.match(select.children[1].textContent,/REQ-129.*Archived/);
  const seen = new Set();
  function visit() {
    for (const option of select.children) if (option.value) seen.add(option.value);
    assert.ok(select.children.length <= 52);
    assert.equal(select.value,'role-129');
  }
  visit(); next.focus(); await next.events.click(); visit(); await next.events.click(); visit();
  assert.equal(seen.size,130);
  assert.equal(next.disabled,true);
  assert.equal(document.activeElement,previous);
  revision = '2';
  await previous.events.click();
  assert.match(status.textContent,/Saved jobs changed/);
  assert.equal(select.value,'role-129');
  async function filter(value) {
    search.value = value;
    search.events.input();
    await timer();
  }
  await filter('req-128 Montre\u0301al');
  assert.deepEqual(select.children.map(option => option.value),['','role-129','role-128']);
  assert.equal(previous.disabled,true);
  select.value='role-128'; select.events.change();
  await filter('no-such-listing');
  assert.match(status.textContent,/No matching jobs.*selection retained/);
  assert.equal(select.value,'role-128');

  let finish;
  delayed = new Promise(resolve => {finish = resolve;});
  const old = filter('delayed');
  await filter('REQ-65 Montréal');
  finish({status:'current',roles:[],selected:null,next:null});
  await old;
  assert.equal(select.value,'role-128');
  assert.deepEqual(select.children.map(option=>option.value),['','role-128','role-65']);
  failOnce = true;
  await filter('');
  assert.match(status.textContent,/Could not load saved jobs/);
  assert.equal(retry.hidden,false);
  retry.focus();
  await retry.events.click();
  assert.equal(document.activeElement,next);
  assert.equal(retry.hidden,true);
  assert.equal(select.value,'role-128');
  assert.equal(requests[0].selected,'role-129');
  assert.equal(requests.at(-1).query,'');

  failOnce = true;
  const linkedPicker = picker('Job for template suggestion', 'role-129');
  await new Promise(setImmediate);
  assert.equal(linkedPicker.selectionReady,false);
  assert.equal(linkedPicker.select.value,'');
  await linkedPicker.field.children[2].children[2].events.click();
  assert.equal(linkedPicker.selectionReady,true);
  assert.equal(linkedPicker.select.value,'role-129');
  assert.equal(picker('Optional job').selectionReady,true);

  const archivedPicker = picker('Saved job to open', 'role-128', {filterArchive:true});
  const [archive] = archivedPicker.field.children[1].children;
  archive.value = 'archived';
  archive.focus();
  await archive.events.change();
  assert.equal(document.activeElement, archive);
  assert.equal(archivedPicker.select.value, 'role-128');
  assert.deepEqual(archivedPicker.select.children.map(option => option.value), ['', 'role-128', 'role-129']);
  assert.match(archivedPicker.select.children[1].textContent, /Outside archive filter/);
  assert.equal(requests.at(-1).archive, 'archived');
  assert.equal(requests.at(-1).cursor, null);

  const changes = [];
  const removedPicker = picker('Job for document checks', 'role-129', {
    onSelectionChange: jobId => changes.push(jobId),
  });
  await new Promise(setImmediate);
  assert.equal(changes.at(-1), 'role-129');
  roles.pop();
  await removedPicker.reload();
  assert.equal(removedPicker.select.value, '');
  assert.equal(changes.at(-1), '');
}
check().then(() => console.log('Saved role pages preserve selection, search, archive state and focus.'))
  .catch(error => { console.error(error); process.exitCode = 1; });
