const assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
const line=prefix=>{const value=source.split('\n').find(item=>item.startsWith(prefix));assert.ok(value);return value;};
const block=name=>{const value=source.match(new RegExp(`^function ${name}\\([^]*?^}`, 'm'))?.[0];assert.ok(value);return value;};
const values=new Map();
const storage={getItem:key=>values.get(key),setItem:(key,value)=>values.set(key,value),removeItem:key=>values.delete(key)};
const context={};
const limit = line('const JOB_SELECTION_LIMIT');
const reconcile=source.match(/^function reconcileJobSelection\([^]*?^}/m)?.[0];
assert.ok(reconcile);
vm.runInNewContext([limit,block('loadJobSelection'),block('saveJobSelection'),line('function jobNeedsAvailabilityReview('),line('function activeWorkspaceJob('),reconcile].join('\n'),context);
const selection=context.loadJobSelection(storage);
selection.add('job-a');selection.add('job-b');selection.add('job-c');
assert.equal(context.saveJobSelection(storage,selection),true);
const restored=context.loadJobSelection(storage);
assert.deepEqual([...restored],['job-a','job-b','job-c']);
context.reconcileJobSelection(restored,[{job:{id:'job-a',state:'discovered'}},{job:{id:'job-b',state:'shortlisted'}}]);
assert.deepEqual([...restored],['job-a']);
context.saveJobSelection(storage,restored);
assert.deepEqual([...context.loadJobSelection(storage)],['job-a']);
values.set('waypoint-selected-jobs','{"bad":true}');
assert.equal(context.loadJobSelection(storage).size,0);
values.set('waypoint-selected-jobs','["a",null]');
assert.equal(context.loadJobSelection(storage).size,0);
assert.equal(context.saveJobSelection({setItem(){throw Error('quota');}},selection),false);
const capacity = vm.runInNewContext(`${limit}\nJOB_SELECTION_LIMIT`);
const full = new Set(Array.from({length:capacity}, (_, index) => `saved-${index}`));
assert.equal(context.saveJobSelection(storage, full), true);
assert.equal(context.saveJobSelection(storage, new Set([...full, 'overflow'])), false);
assert.deepEqual([...context.loadJobSelection(storage)], [...full]);
const stale = new Set(['found', 'archived', 'unavailable', 'missing']);
context.reconcileJobSelection(stale, [
  {job:{id:'found',state:'prepared'}}, {job:{id:'found',state:'discovered'}},
  {job:{id:'archived',state:'discovered'},archived:true},
  {job:{id:'unavailable',state:'discovered'},jobicy_status:{status:'closed'}},
]);
assert.deepEqual([...stale], ['found']);
const unread = { get job() { throw Error('Selection was already reconciled'); } };
context.reconcileJobSelection(new Set(), [unread]);
context.reconcileJobSelection(stale, [{job:{id:'found',state:'discovered'}}, unread]);
values.delete('waypoint-selected-jobs');
assert.match(source,/document\.querySelector\('#shortlist-selected'\)\.addEventListener\('click', async \(\) => \{\r?\n\s*if \(!selectionReconciled/);
const nodes=new Map();
const ui={selectedJobs:new Set(['job-a']),selectionReconciled:false,rankedRecovery:false,shortlisting:false,fitBatchRunning:false,autoFitRunning:false,fitBatch:null,FIT_BATCH_LIMIT:100,sessionStorage:storage,saveJobSelection:context.saveJobSelection,document:{querySelectorAll:()=>[],querySelector(key){if(!nodes.has(key))nodes.set(key,{});return nodes.get(key);}}};
ui.reviewSelectedJobs = new Set();
vm.runInNewContext([limit,block('updateSelectionTotal'),block('updateSelection'),block('canRunFitBatch')].join('\n'),ui);
ui.updateSelection();
assert.equal(nodes.get('#shortlist-selected').disabled,true);
assert.equal(nodes.get('#assess-selected').disabled,true);
assert.deepEqual([...context.loadJobSelection(storage)], []);
ui.selectionReconciled=true;ui.updateSelection();
assert.equal(nodes.get('#shortlist-selected').disabled,false);
assert.equal(nodes.get('#assess-selected').disabled,false);
ui.sessionStorage={setItem(){throw Error('quota');}};ui.updateSelection();
assert.match(nodes.get('#selected-count').textContent,/may not survive reload/);
ui.sessionStorage=storage;ui.selectedJobs=full;ui.updateSelection();
assert.equal(nodes.get('#select-visible').disabled,true);
assert.equal(nodes.get('#clear-selection').disabled,false);
assert.match(nodes.get('#selected-count').textContent,/selection limit reached/);
values.delete('waypoint-selected-jobs');
const selectVisible = source.match(/^function selectVisibleJobs\([^]*?^}/m)?.[0];
assert.ok(selectVisible);
const visible = [{dataset:{jobId:'job-a'},checked:true},{dataset:{jobId:'job-b'},checked:false}];
let changes = 0;
const bulk = {selectedJobs:new Set(['job-a','job-off-page']), updateSelection:()=>changes++,
  document:{querySelectorAll(selector){assert.equal(selector,'#jobs .job-select input:enabled');return visible;}}};
vm.runInNewContext(`${limit}\n${selectVisible}`,bulk);
bulk.selectVisibleJobs();
assert.deepEqual([...bulk.selectedJobs],['job-a','job-off-page','job-b']);
assert.ok(visible.every(box=>box.checked));
assert.equal(changes,1);
visible.length=0;bulk.selectVisibleJobs();assert.equal(changes,1);
bulk.selectedJobs = new Set([...full].slice(1));
visible.push({dataset:{jobId:'last-open-slot'},checked:false}, {dataset:{jobId:'overflow'},checked:false});
bulk.selectVisibleJobs();
assert.equal(bulk.selectedJobs.size, capacity);
assert.equal(visible[0].checked, true);
assert.equal(visible[1].checked, false);
assert.equal(bulk.selectedJobs.has('saved-1'), true);

const shortlistStart = source.indexOf('const shortlistSkippedLabels');
const shortlistEnd = source.indexOf("document.querySelector('#shortlist-selected').addEventListener", shortlistStart);
assert.ok(shortlistStart >= 0 && shortlistEnd > shortlistStart);

(async () => {
  const ids = Array.from({length:52}, (_, index) => `job-${index}`);
  const writes = [], reads = [], notices = [];
  const shortlist = {
    selectedJobs:new Set(ids), sessionStorage:storage, saveJobSelection:context.saveJobSelection,
    selectionReconciled:false, rankedRecovery:true, shortlisting:false,
    renderJobs(){}, notify(message){notices.push(message);}, refresh:async()=>{},
    api:async (path, body) => {
      assert.equal(path, '/api/jobs/shortlist-selection');
      writes.push([...body.ids]);
      if (writes.length === 1) return {jobs:body.ids.map(id=>({id,status:'shortlisted'}))};
      throw Error('Lost shortlist response');
    },
    readWorkspace:async (path, body) => {
      assert.equal(path, '/api/jobs/shortlist-context');
      reads.push([...body.ids]);
      return {jobs:body.ids.map((id,index)=>({id,status:index === 0 ? 'already_shortlisted' : 'archived',title:id,employer:'Fixture'}))};
    },
  };
  vm.runInNewContext(source.slice(shortlistStart, shortlistEnd), shortlist);
  await shortlist.shortlistSavedJobs(ids);
  assert.deepEqual(writes, [ids.slice(0,50),ids.slice(50)]);
  assert.deepEqual(reads, [ids.slice(50)]);
  assert.deepEqual([...context.loadJobSelection(storage)], [ids[51]]);
  assert.match(notices[0], /50 jobs.*1 confirmed shortlisted.*1 still selected/);
  shortlist.selectedJobs.add(ids[50]);
  shortlist.readWorkspace = async (_path, body) => ({jobs:body.ids.slice().reverse().map(id=>({id,status:'already_shortlisted',title:id,employer:'Fixture'}))});
  await shortlist.shortlistSavedJobs(ids.slice(50));
  assert.deepEqual([...shortlist.selectedJobs], [ids[51],ids[50]]);
  assert.match(notices[1], /2 still selected.*Could not check the saved jobs/);
  assert.equal(shortlist.shortlisting, false);
  console.log('Job selection restoration and reconciliation checks passed.');
})().catch(error=>{console.error(error);process.exitCode=1;});
