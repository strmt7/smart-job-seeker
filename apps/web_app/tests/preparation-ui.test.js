const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/preparation.js', 'utf8');
const key = 'b-' + '1'.repeat(32);
const task = 'b-' + '2'.repeat(32);
const doc = {id:'role', title:'Systems Engineer', employer:'Fictional', kind:'cv', outcome:'waiting'};
const reply = (phase, revision, documents = [doc]) => ({batch:{phase, request_id:key, revision, documents}});

function workspace(handler) {
  const reviews = [], exports = [];
  const nodes = {}, timers = new Set(), listeners = {}, calls = [], notices = [];
  function element(tag, textContent) {
    return {
      tag, textContent, children:[], focus() {}, scrollIntoView() {},
      get isConnected() {return this.parent?.children.includes(this) && (this.parent === nodes['#preparation-items'] || this.parent.isConnected);},
      setAttribute(key, value) {this[key] = value;},
      get childElementCount() {return this.children.length;},
      append(...nodes) {for (const node of nodes) node.parent = this; this.children.push(...nodes);},
      replaceChildren(...nodes) {this.children = []; this.append(...nodes);},
      replaceWith(node) {node.parent = this.parent; this.parent.children[this.parent.children.indexOf(this)] = node;},
      addEventListener(event, fn) {this[event] = fn;},
    };
  }
  const panel = vm.runInNewContext(source + '\ncreatePreparationPanel', {
    document:{querySelector:id => nodes[id] ??= element('div')},
    window:{addEventListener:(name, fn) => {listeners[name] = fn;}},
    setTimeout:fn => {timers.add(fn); return fn;},
    clearTimeout:fn => timers.delete(fn),
  })({
    api:async (path, body) => {
      calls.push({path, body:JSON.parse(JSON.stringify(body))});
      return handler(path, body);
    },
    showStoredDrafts:(job, entry) => reviews.push([job.id, entry.id, entry.batch_id, entry.kind]),
    showExportedPdf:(panel, result, id) => exports.push([result.job_id, result.id, id]),
    notify:message => notices.push(message), element, newDraftRequestId:() => key,
    setWorkspaceView:view => assert.equal(view, 'applications'), updateReviewSelection() {},
  });
  return {panel, nodes, reviews, exports, calls, timers, listeners, notices,
    item:() => nodes['#preparation-items'].children[0],
    button:name => nodes['#preparation-actions'].children.find(b => b.textContent === name)};
}

test('one click admits a batch once, and closing or restoring a page never starts another child', async () => {
  const slow = Promise.withResolvers();
  const f = workspace(path => path.endsWith('/start') ? slow.promise : reply('finished', '3', [{...doc, outcome:'saved', draft_id:task}]));
  const first = f.panel.begin(['role'], 'cv');
  await f.panel.begin(['role'], 'cv');
  slow.resolve(reply('running', '1'));
  await first;
  assert.equal(f.timers.size, 1);
  f.listeners.pagehide();
  assert.equal(f.timers.size, 0);
  f.listeners.pageshow({persisted:true});
  await new Promise(setImmediate);
  assert.deepEqual(f.calls, [
    {path:'/api/preparation/start', body:{ids:['role'], kind:'cv', request_id:key}},
    {path:'/api/preparation/status', body:{}},
  ]);
  assert.equal(f.timers.size, 0);
  assert.equal(f.panel.active(), false);
  f.nodes['#preparation-items'].children[0].children[1].click();
  assert.deepEqual(f.reviews, [['role', task, key, 'cv']]);
  assert.match(f.nodes['#preparation-summary'].textContent, /1 of 1 saved/);
});

const pdf = {id:'3'.repeat(32), task:'reviewed-' + '4'.repeat(32), text_matches:true};
const saved = {...doc, outcome:'saved', draft_id:task};
const details = {request_id:key, draft_id:task, job_id:doc.id, kind:doc.kind, id:pdf.id, task_id:pdf.task,
  current:true, record_saved:true, name:'cv.pdf', text_check:{status:'matches'}};

test('a PDF saved in a second tab appears without a new draft revision and stays open as other drafts progress', async () => {
  let state = reply('running', '2', [saved, {...doc, id:'other'}]);
  const f = workspace(path => path.endsWith('/pdf') ? details : state);
  await f.panel.refresh();
  assert.equal(f.item().children.length, 2);
  state = reply('running','2', [{...saved, pdf}, {...doc, id:'other'}]);
  await f.panel.refresh();
  const row = f.item(), toggle = row.children[2];
  assert.equal(toggle.textContent, 'PDF details');
  await toggle.click();
  assert.equal(toggle['aria-expanded'], 'true');
  assert.deepEqual(f.calls.at(-1), {path:'/api/preparation/pdf', body:{
    request_id:key, draft_id:task, id:doc.id, kind:'cv', task_id:pdf.task, document_id:pdf.id,
  }});
  assert.deepEqual(f.exports, [[doc.id, pdf.id, pdf.task]]);
  state = reply('running', '3', [{...saved, pdf}, {...doc, id:'other', outcome:'drafting'}]);
  await f.panel.refresh();
  assert.equal(f.item(), row);
  await toggle.click();
  assert.equal(toggle['aria-expanded'], 'false');
  assert.equal(f.calls.length, 4);
});

test('a different, historical or malformed PDF cannot open current review tools', async () => {
  for (const mismatch of [{job_id:'other'}, {request_id:task}, {draft_id:key}, {kind:'cover_letter'},
    {task_id:'other'}, {id:'other'}, {current:false}, {current:null}, {text_check:{status:'differs'}}]) {
    const f = workspace(path => path.endsWith('/pdf')
      ? {...details, ...mismatch} : reply('finished', '2', [{...saved, pdf}]));
    await f.panel.refresh();
    await f.item().children[2].click();
    assert.deepEqual(f.exports, []);
    assert.match(f.item().children[3].children[0].textContent, /earlier version|changed/);
  }
  for (const bad of [{...doc, pdf}, {...saved, pdf:{...pdf, task:'other'}},
    {...saved, pdf:{...pdf, id:'abc'}}, {...saved, pdf:{...pdf, text_matches:'false'}}]) {
    const f = workspace(() => reply('finished', '2', [bad]));
    await f.panel.refresh();
    assert.ok(f.button('Refresh progress'));
  }
});

test('late PDF responses cannot reopen a closed, replaced or abandoned row', async () => {
  for (const action of ['close', 'replace', 'leave']) {
    const slow = Promise.withResolvers();
    let state = reply('finished', '2', [{...saved, pdf}]);
    const f = workspace(path => path.endsWith('/pdf') ? slow.promise : state);
    await f.panel.refresh();
    const pending = f.item().children[2].click();
    if (action === 'close') await f.item().children[2].click();
    if (action === 'leave') f.listeners.pagehide();
    if (action === 'replace') {
      state = reply('finished', '2', [{...saved, pdf:{...pdf, id:'5'.repeat(32)}}]);
      await f.panel.refresh();
    }
    slow.resolve(details);
    await pending;
    assert.deepEqual(f.exports, []);
  }
});

test('a late poll cannot undo a pause and a lost resume reply triggers only a read', async () => {
  const slow = Promise.withResolvers();
  let number = 0;
  const f = workspace((path, body) => {
    if (path.endsWith('/status')) return [reply('running','1'),slow.promise,reply('running','3')][number++];
    if (body.action === 'pause') return reply('paused','2');
    throw new Error('Reply lost');
  });
  await f.panel.refresh();
  const pending = f.panel.refresh();
  await f.button('Pause').click();
  slow.resolve(reply('running','1'));
  await pending;
  assert.equal(f.timers.size, 0);
  await f.button('Resume drafting').click();
  assert.deepEqual(f.calls.filter(c => c.path.endsWith('/control')).map(c => c.body), [
    {action:'pause', request_id:key, revision:'1'}, {action:'resume', request_id:key, revision:'2'},
  ]);
  assert.equal(f.calls.at(-1).path, '/api/preparation/status');
  assert.equal(f.timers.size, 1);
  assert.deepEqual(f.notices, ['Reply lost']);
});

test('a malformed reply cannot produce success or authorize more work', async () => {
  const f = workspace(() => reply('finished','1',[{...doc, outcome:'unknown'}]));
  await f.panel.refresh();
  assert.ok(f.button('Refresh progress'));
  assert.equal(f.timers.size, 0);
  assert.equal(f.nodes['#preparation-items'].childElementCount, 0);
  assert.equal(f.calls.length, 1);
});
