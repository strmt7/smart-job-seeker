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
  const reviews = [];
  const nodes = {}, timers = new Set(), listeners = {}, calls = [], notices = [];
  function element(tag, textContent) {
    return {
      tag, textContent, children:[], focus() {}, scrollIntoView() {},
      get childElementCount() {return this.children.length;},
      append(...nodes) {this.children.push(...nodes);},
      replaceChildren(...nodes) {this.children = nodes;},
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
    notify:message => notices.push(message), element, newDraftRequestId:() => key,
    setWorkspaceView:view => assert.equal(view, 'applications'), updateReviewSelection() {},
  });
  return {panel, nodes, reviews, calls, timers, listeners, notices,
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
