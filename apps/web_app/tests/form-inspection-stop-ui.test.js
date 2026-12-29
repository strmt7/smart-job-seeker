const assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm'),test=require('node:test');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8').replace(/\r\n/g,'\n'),start=source.indexOf('function pendingFormInspection('),end=source.indexOf('\n}\n',source.indexOf('async function followFormInspection('))+2;
assert.ok(start>=0&&end>start);
const flush=()=>new Promise(setImmediate);
function fixture(cancel, readContext){
 const timers=[],calls=[],messages=[],storage=new Map(),buttons=[],rendered=[];
 const element=(tag,text)=>{const node={textContent:text,listeners:{},addEventListener(event,fn){this.listeners[event]=fn;}};if(tag==='button')buttons.push(node);return node;};
 const panel={children:[],replaceChildren(...children){this.children=children;}};
 let statuses=[],polledTask;
 const context={performance,stateRefreshApplied:0,formInspectionFollowing:false,document:{querySelector:()=>panel},element,sessionStorage:{getItem:k=>storage.get(k)??null,setItem:(k,v)=>storage.set(k,v),removeItem:k=>storage.delete(k)},pendingFormNavigation:()=>null,reviewQueue:[],reviewQueueRead: null, saveReviewQueue(ids, inspection) { assert.equal(ids[0], inspection.job); ids.shift(); },renderReviewQueue(){},notify:m=>messages.push(m),refresh:async()=>{calls.push(['ranking']);throw Error('Oversized jobs response');},showFormPreview(...args){rendered.push(args);},setTimeout:fn=>timers.push(fn),api:async(path,body)=>{
  calls.push([path,body]);
  if(path==='/api/form/inspect-cancel')return cancel();
  if(path==='/api/form/inspect-status'){
   polledTask=body.task_id;
   assert.ok(statuses.length);
   const status=statuses.shift();
   if(status instanceof Error)throw status;
   return status.status==='complete'
     ? {session_id:'session',origin:'https://example.invalid',fields:[],suggestions:[],manual_review:[],...status}
     : status;
  }
  if(path==='/api/form/review-context')return readContext ? readContext() : {
   session_id:'session',job:{id:'job'},profile:{},documents:[],
   inspection_task_id:polledTask,
  };
  throw Error(path);
 }};
 context.recoverReviewSession = async () => {};
 const reader=source.indexOf('async function readWorkspace(');
 vm.runInNewContext(source.slice(reader,source.indexOf('\nfunction ',reader)),context);
 const count=source.indexOf('function unreadableDocumentCount(');
 vm.runInNewContext(source.slice(count,source.indexOf('\n}',count)+2),context);
 vm.runInNewContext(source.slice(start,end),context);
 return {context,panel,buttons,calls,messages,storage,timers,rendered,setStatuses:s=>statuses=s,get previews(){return rendered.length;},follow:(id='task')=>context.followFormInspection(id,'job')};
}

const queueBusyAtStartup = source.match(/^let reviewQueueBusy = [^\n]+$/m)[0];
const startupInspection = 'waypoint-form-inspection';
test('incomplete inspection replies keep the queued task available for collection', async () => {
 for (const incomplete of [{}, {status:'complete', fields:null}]) {
  const f = fixture(() => {});
  const pointer = {task:'task', job:'job', queued:true};
  f.context.reviewQueue = ['job','next'];
  f.storage.set(startupInspection, JSON.stringify(pointer));
  f.setStatuses([incomplete]);
  const initial = f.follow();
  const rejected = assert.rejects(initial, /inspection status reply was incomplete/);
  f.timers.shift()();
  await rejected;
  assert.deepEqual(JSON.parse(f.storage.get(startupInspection)), pointer);
  assert.deepEqual(f.context.reviewQueue, ['job','next']);
  assert.equal(f.previews, 0);

  f.setStatuses([{status:'complete', origin:'https://example.invalid', fields:[], suggestions:[], manual_review:[]}]);
  const retry = f.follow();
  f.timers.shift()();
  await retry;
  assert.equal(f.previews, 1);
  assert.deepEqual(f.context.reviewQueue, ['next']);
  assert.equal(f.storage.has(startupInspection), false);
  assert.deepEqual(f.calls.filter(([route]) => route === '/api/form/inspect-status')
    .map(([,body]) => body.task_id), ['task','task']);
 }
});

test('recovering a lost inspection start only advances the matching queued job', async () => {
 for (const [queued, queue, remaining] of [
  [true, ['job', 'next-job'], ['next-job']],
  [false, ['job', 'next-job'], ['job', 'next-job']],
  [true, ['next-job', 'job'], ['next-job', 'job']],
 ]) {
  const f = fixture(() => {});
  f.context.reviewQueue = queue;
  f.context.recoverInspectionPointer({active:false, inspection:{task:'recovered-task',job:'job',queued}});
  assert.deepEqual(JSON.parse(f.storage.get(startupInspection)), {task:'recovered-task',job:'job',queued});
  f.context.recoverInspectionPointer({active:false, inspection:{task:'other-task',job:'next-job',queued:true}});
  const operation = vm.runInNewContext(`${queueBusyAtStartup}\nrestorePendingFormInspection()`, f.context);
  f.setStatuses([{status:'complete'}]);
  f.timers.shift()();
  await operation;
  assert.deepEqual([...f.context.reviewQueue], remaining);
  assert.equal(f.rendered[0][0].id, 'job');
  assert.equal(f.calls[0][1].task_id, 'recovered-task');
  assert.equal(f.storage.has(startupInspection), false);
 }
});
test('malformed startup inspection pointers leave the saved queue usable', async () => {
 for (const bad of ['null', '', '{broken', '{}', '{"task":" ","job":"job"}', '{"task":"task","job":""}', '{"task":"task","job":"job","queued":"false"}']) {
  const f = fixture(() => {});
  f.storage.set(startupInspection, bad);
  const result = await vm.runInNewContext(`${queueBusyAtStartup}\n(async () => {
    const wasBusy = reviewQueueBusy;
    await restorePendingFormInspection();
    return [wasBusy, reviewQueueBusy].join(',');
  })()`, f.context);
  assert.equal(result, 'false,false', bad);
  assert.equal(f.storage.has(startupInspection), false, bad);
  assert.deepEqual(f.calls, []);
 }
});

test('a saved queued inspection stays busy until its exact review opens', async () => {
 const f = fixture(() => {});
 f.context.reviewQueue = ['job','another-job'];
 f.storage.set(startupInspection, JSON.stringify({task:'task',job:'job',queued:true}));
 const operation = vm.runInNewContext(`${queueBusyAtStartup}\nrestorePendingFormInspection()`, f.context);
 assert.equal(vm.runInNewContext('reviewQueueBusy', f.context), true);
 f.setStatuses([{status:'complete'}]);
 f.timers.shift()();
 await operation;
 assert.equal(vm.runInNewContext('reviewQueueBusy', f.context), false);
 assert.equal(f.rendered[0][0].id, 'job');
 assert.deepEqual(f.context.reviewQueue, ['another-job']);
 assert.equal(f.storage.has(startupInspection), false);
 assert.equal(f.calls[0][1].task_id, 'task');
});

test('a missing startup task cannot discard a newer saved inspection', async () => {
 const f = fixture(() => {});
 f.storage.set(startupInspection, JSON.stringify({task:'task',job:'job'}));
 const operation = vm.runInNewContext(`${queueBusyAtStartup}\nrestorePendingFormInspection()`, f.context);
 const replacement = JSON.stringify({task:'new-task',job:'new-job'});
 f.storage.set(startupInspection, replacement);
 f.setStatuses([Error('Form inspection not found')]);
 f.timers.shift()();
 await operation;
 assert.equal(f.storage.get(startupInspection), replacement);
 assert.equal(vm.runInNewContext('reviewQueueBusy', f.context), false);
});

test('a failed startup inspection checks the current owner before unlocking the queue', async () => {
 const f = fixture(() => {});
 const pointer = {task:'task',job:'job',queued:true};
 f.context.reviewQueue = ['job','next'];
 f.storage.set(startupInspection, JSON.stringify(pointer));
 let finishLookup;
 let reads = 0;
 f.context.recoverReviewSession = () => {
  reads++;
  assert.equal(vm.runInNewContext('reviewQueueBusy', f.context), true);
  assert.equal(f.storage.has(startupInspection), false);
  return new Promise(resolve => { finishLookup = resolve; });
 };
 const operation = vm.runInNewContext(`${queueBusyAtStartup}\nrestorePendingFormInspection()`, f.context);
 f.setStatuses([Error('Form inspection not found')]);
 f.timers.shift()();
 await flush();
 assert.equal(reads, 1);
 assert.equal(vm.runInNewContext('reviewQueueBusy', f.context), true);
 finishLookup();
 await operation;
 assert.equal(vm.runInNewContext('reviewQueueBusy', f.context), false);
 assert.deepEqual(f.context.reviewQueue, ['job','next']);
 assert.equal(f.previews, 0);
});
test('inspection Stop targets its task, preserves unknown progress and never opens a cancelled preview',async()=>{
 const f=fixture(async()=>({status:'stopping'}));f.storage.set('waypoint-form-inspection',JSON.stringify({task:'task',job:'job'}));
 const operation=f.follow();operation.catch(()=>{});await flush();
 assert.match(f.panel.children[0].textContent,/Checking/);const stop=f.buttons[0];await stop.listeners.click();
 assert.equal(f.calls.find(([p])=>p==='/api/form/inspect-cancel')[1].task_id,'task');assert.equal(stop.disabled,true);
 f.setStatuses([{status:'running',phase:'stopping'},{status:'failed',error:'Form inspection was stopped'}]);
 f.timers.shift()();await flush();assert.match(f.panel.children[0].textContent,/Stopping/);
 f.timers.shift()();await assert.rejects(operation,/was stopped/);
 assert.equal(f.context.formInspectionFollowing,false);assert.equal(f.previews,0);assert.equal(f.panel.children.length,0);assert.equal(f.storage.size,0);
});
test('a late Stop reply cannot replace another inspection progress',async()=>{
 let reply;const f=fixture(()=>new Promise(resolve=>reply=resolve));
 const first=f.follow();await flush();const oldStop=f.buttons[0].listeners.click();
 f.setStatuses([{status:'complete'}]);f.timers.shift()();await first;
 const second=f.follow('new-task');await flush();
 reply({status:'finished'});await oldStop;assert.match(f.panel.children[0].textContent,/Checking/);
 f.setStatuses([{status:'running',phase:'opening'},{status:'complete'}]);f.timers.shift()();await flush();assert.match(f.panel.children[0].textContent,/Opening/);
 f.timers.shift()();await second;assert.equal(f.previews,2);
});
test('failed inspection Stop remains retryable',async()=>{
 const f=fixture(async()=>{throw Error('Temporary control error');});const work=f.follow();await flush();
 const stop=f.buttons[0];await stop.listeners.click();assert.equal(stop.disabled,false);assert.deepEqual(f.messages,['Temporary control error']);
 f.setStatuses([{status:'complete'}]);f.timers.shift()();await work;assert.equal(f.previews,1);
});
test('completed inspection opens the exact job without reading ranking',async()=>{
 const workspace={session_id:'session',job:{id:'job',title:'Fictional engineer'},profile:{first_name:'Avery'},documents:[{id:'pdf',name:'CV.pdf'}],inspection_task_id:'task'};
 const f=fixture(()=>{},()=>workspace);
 const operation=f.follow();await flush();
 f.storage.set('waypoint-form-inspection',JSON.stringify({task:'task',job:'job'}));
 f.setStatuses([{status:'complete',suggestions:[{selector:'#name'}]}]);f.timers.shift()();await operation;
 assert.equal(f.rendered[0][0],workspace.job);
 assert.equal(f.rendered[0][3],workspace);
 assert.equal(f.storage.size,0);
 assert.equal(f.calls.some(([path])=>path==='ranking'),false);
});
test('a context from another task cannot render or advance the selected inspection', async () => {
 const pending = JSON.stringify({task:'task',job:'job',queued:true});
 const f = fixture(() => {}, () => ({session_id:'session',job:{id:'job'},profile:{},documents:[],inspection_task_id:'different-task'}));
 f.context.reviewQueue = ['job', 'next'];
 f.storage.set(startupInspection, pending);
 const operation = f.follow();
 f.setStatuses([{status:'complete'}]);f.timers.shift()();await assert.rejects(operation,/changed while opening/);
 assert.equal(f.previews,0);
 assert.equal(f.storage.get(startupInspection),pending);
 assert.deepEqual(f.context.reviewQueue,['job','next']);
});
test('a late context cannot replace the review mounted by a newer task', async () => {
 const replies=[];
 const f=fixture(() => {}, () => new Promise(resolve=>replies.push(resolve)));
 const opening=f.context.renderCompletedFormReview('job',{session_id:'session'},{task:'first'});
 const navigating=f.context.renderCompletedFormReview('job',{session_id:'session'},{task:'newer',navigation:true});
 const context={session_id:'session',job:{id:'job'},profile:{},documents:[],inspection_task_id:'first'};
 replies[1]({...context,navigation_task_id:'newer',unreadable_documents:1});
 await navigating;
 replies[0]({...context,unreadable_documents:-1});
 await assert.rejects(opening,/changed while opening/);
 assert.equal(f.previews,1);
 assert.equal(f.rendered[0][3].navigation_task_id,'newer');
 assert.equal(f.rendered[0][3].unreadable_documents,1);
});
test('an invalid document status cannot mount a current form', async () => {
 const f=fixture(()=>{},()=>({session_id:'session',job:{id:'job'},profile:{},documents:[],
  inspection_task_id:'task',unreadable_documents:-1}));
 await assert.rejects(f.context.renderCompletedFormReview('job',{session_id:'session'},{task:'task'}),
  /Invalid document library count/);
 assert.equal(f.previews,0);
});
test('a different session keeps the inspection pointer and a revised form is review only',async()=>{
 const pointer=JSON.stringify({task:'task',job:'job'});
 const f=fixture(()=>{},()=>({session_id:'newer',job:{id:'job'},profile:{},documents:[]}));
 f.storage.set('waypoint-form-inspection',pointer);
 const operation=f.follow();operation.catch(()=>{});await flush();
 f.setStatuses([{status:'complete'}]);f.timers.shift()();await assert.rejects(operation,/did not match/);
 assert.equal(f.previews,0);
 assert.equal(f.storage.get('waypoint-form-inspection'),pointer);
 const reason='The application changed during inspection';
 const current=fixture(()=>{},()=>({session_id:'session',job:{id:'job'},profile:{},documents:[],inspection_task_id:'task',review_only_reason:reason}));
 const opened=current.follow();await flush();
 current.setStatuses([{status:'complete',suggestions:[{selector:'#name'}],manual_review:[]}]);current.timers.shift()();await opened;
 assert.equal(current.rendered[0][1].suggestions.length,0);
 assert.equal(current.rendered[0][1].manual_review[0],reason);
});
test('only two matching live modes expose proposed edits and page links', async () => {
 for (const [mode, contextMode, expected] of [
  ['active','active','active'], ['manual','manual','manual'],
  ['active','inspect_again','inspect_again'], ['inspect_again','active','inspect_again'],
  ['active','manual','inspect_again'], [undefined,undefined,'inspect_again'],
  ['future','future','inspect_again']
 ]) {
  const f=fixture(()=>{},()=>({session_id:'session',job:{id:'job'},profile:{},documents:[],
    inspection_task_id:'task',review_mode:contextMode}));
  await f.context.renderCompletedFormReview('job',{session_id:'session',review_mode:mode,
    suggestions:[{}],links:['other'],inference:{},manual_review:[]},{task:'task'});
  const view=f.rendered[0][1];
  assert.equal(view.review_mode,expected);
  assert.equal(view.suggestions.length, expected==='inspect_again'?0:1);
  assert.equal(view.links.length, expected==='inspect_again'?0:1);
  assert.equal(Boolean(view.inference),expected!=='inspect_again');
 }
});
test('a busy workspace can finish reopening the same review',async()=>{
 let attempt=0;
 const f=fixture(()=>{},()=>{
  if (++attempt===1) throw Object.assign(Error('Database is busy'),{code:'workspace_busy'});
  return {session_id:'session',job:{id:'job'},profile:{},documents:[],inspection_task_id:'task'};
 });
 const operation=f.follow();await flush();
 f.setStatuses([{status:'complete'}]);f.timers.shift()();await flush();
 assert.equal(f.previews,0);
 f.timers.shift()();await operation;
 assert.equal(f.previews,1);
 assert.equal(attempt,2);
});
