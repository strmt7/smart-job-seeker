const assert=require('node:assert/strict');
const fs=require('node:fs');
const vm=require('node:vm');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
const line=source.split('\n').find(x=>x.startsWith('function appendSavedExportRecheck('));
assert.ok(line);
assert.ok(source.includes('appendSavedExportRecheck(entry,job,record);'));
const noticeLine=source.split('\n').find(x=>x.startsWith('function emptyAttemptNotice('));
assert.ok(noticeLine);
const notice=vm.runInNewContext(`(${noticeLine})`);
assert.match(notice({truncated:false,unreadable:0}),/No saved preparation attempts/);
assert.match(notice({truncated:true,unreadable:0}),/Some records may be missing/);
assert.match(notice({truncated:false,unreadable:1}),/Some records may be missing/);
async function checkHistoryNavigation() {
  const start = source.indexOf('function attemptHistory(');
  const end = source.indexOf('\nfunction appendAttemptHistoryRecord(', start);
  assert.ok(start >= 0 && end > start);
  const document = {activeElement: null};
  function element(tag, textContent = '') {
    return {tag, textContent, children: [], events: {}, isConnected: true,
      setAttribute(key, value) { this[key] = value; },
      append(...nodes) { this.children.push(...nodes); },
      replaceChildren(...nodes) { this.children = nodes; },
      addEventListener(event, fn) { this.events[event] = fn; },
      focus() { document.activeElement = this; },
    };
  }
  const requests = [], timers = [];
  const render = vm.runInNewContext(`(${source.slice(start, end)})`, {element, document,
    api(path, body) {
      assert.ok(['/api/attempts/list', '/api/attempts/rebuild-order'].includes(path));
      const promise = Promise.withResolvers();
      requests.push({...promise, path, body: {...body}});
      return promise.promise;
    },
    setTimeout: resolve => timers.push(resolve),
    emptyAttemptNotice: notice,
    appendAttemptHistoryRecord(list, job, record, handoff, page, index) { list.append({job, record, handoff, page, index}); },
  });
  const panel = render({id: 'role'});
  const [, status, controls, list, progress] = panel.children;
  const [previous, next, refresh, rebuild] = controls.children;
  const revision = 'a'.repeat(64);
  const handoff = {attempt_id: 'saved', state: 'reserved'};
  const first = {page: 0, attempts: [{attempt_id: 'saved'}], email_handoffs: [handoff],
    history_revision: revision, has_more: true};
  panel.open = true;
  let pending = panel.events.toggle();
  assert.deepEqual(requests.at(-1).body, {id: 'role', page: 0});
  requests.at(-1).resolve(first);
  await pending;
  assert.equal(list.children[0].handoff, handoff);
  assert.deepEqual([list.children[0].page, list.children[0].index], [0, 0]);
  assert.equal(previous.disabled, true);
  assert.equal(next.disabled, false);
  next.focus();
  pending = next.events.click();
  assert.deepEqual(requests.at(-1).body, {id: 'role', page: 1, history_revision: revision});
  requests.at(-1).resolve({...first, page: 1, attempts: [{attempt_id: 'older'}], has_more: false});
  await pending;
  assert.match(status.textContent, /Page 2/);
  assert.deepEqual([list.children[0].page, list.children[0].index], [1, 0]);
  assert.match(list.children[1].textContent, /Email handoff saved/);
  assert.equal(document.activeElement, previous);
  pending = previous.events.click();
  assert.deepEqual(requests.at(-1).body, {id: 'role', page: 0, history_revision: revision});
  requests.at(-1).reject(new Error('The saved history order changed. Refresh application history.'));
  await pending;
  assert.match(status.textContent, /Refresh application history/);
  assert.equal(document.activeElement, refresh);
  assert.equal(list.children.length, 0);
  const degraded = {...first, unreadable: 1, scan_truncated: false};
  pending = refresh.events.click();
  requests.at(-1).resolve(degraded);
  await pending;
  pending = next.events.click();
  assert.deepEqual(requests.at(-1).body, {id: 'role', page: 1, history_revision: revision});
  requests.at(-1).resolve({...degraded, page: 1, has_more: false});
  await pending;
  assert.ok(list.children.some(node => node.textContent?.includes('1 record(s) could not be read')));
  assert.ok(!list.children.some(node => node.textContent?.includes('page order may change')));
  const slow = refresh.events.click();
  const stale = requests.at(-1);
  const fresh = refresh.events.click();
  assert.deepEqual(requests.at(-1).body, {id: 'role', page: 0});
  requests.at(-1).resolve({...first, history_revision: null, scan_truncated: true, unreadable: 1});
  await fresh;
  stale.resolve(first);
  await slow;
  assert.ok(list.children.some(node => node.textContent?.includes('partly read')));
  assert.ok(list.children.some(node => node.textContent?.includes('could not be read')));
  pending = next.events.click();
  assert.deepEqual(requests.at(-1).body, {id: 'role', page: 1});
  panel.open = false;
  panel.events.toggle();
  requests.at(-1).resolve({...first, page: 1});
  await pending;
  assert.equal(list['aria-busy'], 'false');
  assert.ok(list.children.some(node => node.textContent?.includes('partly read')));

  panel.open = true;
  pending = panel.events.toggle();
  requests.at(-1).resolve({...first, scan_truncated: true});
  await pending;
  assert.equal(rebuild.hidden, false);
  const operation = rebuild.events.click();
  assert.equal(requests.at(-1).path, '/api/attempts/rebuild-order');
  assert.deepEqual(requests.at(-1).body, {id: 'role', restart: true});
  requests.at(-1).resolve({status: 'rebuilding', membership: 'c'.repeat(64), scanned: 50, total: 130});
  await new Promise(setImmediate);
  assert.match(progress.textContent, /50 of 130/);
  pending = next.events.click();
  assert.equal(requests.at(-1).path, '/api/attempts/list');
  assert.deepEqual(requests.at(-1).body, {id: 'role', page: 1, history_revision: revision});
  requests.at(-1).resolve({...first, page: 1, has_more: false});
  await pending;
  timers.shift()();
  await new Promise(setImmediate);
  assert.deepEqual(requests.at(-1).body, {id: 'role', restart: false});
  const rebuilt = 'b'.repeat(64);
  requests.at(-1).resolve({status: 'complete', history_revision: rebuilt});
  await operation;
  assert.match(status.textContent, /Page 2/);
  assert.equal(rebuild.textContent, 'Open rebuilt history');
  rebuild.focus();
  pending = rebuild.events.click();
  assert.deepEqual(requests.at(-1).body, {id: 'role', page: 0, history_revision: rebuilt});
  requests.at(-1).resolve({...first, history_revision: rebuilt});
  await pending;
  assert.match(status.textContent, /Page 1/);
  assert.equal(rebuild.hidden, true);
  assert.equal(document.activeElement, refresh);
}
(async()=>{
  await checkHistoryNavigation();
  const calls=[];
  const context={element:(tag,text)=>({tag,text,addEventListener:(_,fn)=>{context.click=fn;}}),recheckExportText:async(result,output)=>{calls.push([result,output]);}};
  const run=vm.runInNewContext(`(${line})`,context);
  const entry={children:[],append(...nodes){this.children.push(...nodes)}};
  run(entry,{id:'job'},{});
  assert.equal(entry.children.length,0);
  run(entry,{id:'job'},{export_document_id:'doc',attempt_id:'attempt'});
  assert.equal(entry.children.length,2);
  await context.click();
  assert.equal(calls[0][0].job_id,'job');
  assert.equal(calls[0][0].id,'doc');
  assert.equal(calls[0][0].attempt_id,'attempt');
  assert.equal(calls[0][1],entry.children[1]);
  assert.equal(entry.children[0].disabled,false);
  console.log('Saved export recheck history UI checks passed.');
})().catch(error=>{console.error(error);process.exitCode=1});
