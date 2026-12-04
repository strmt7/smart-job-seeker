const assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm'),test=require('node:test');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
const fitReference=source.split('\n').find(line=>line.startsWith('function fitTaskReferenceUnavailable('));
const fitHelpers=source.slice(source.indexOf('const singleFitStorageKey'),source.indexOf('function fitTaskReferenceUnavailable('));
const start=source.indexOf('\n let loaded',source.indexOf('function matchDetails(')),end=source.indexOf('\n box.append(assess,stop,output);return box;',start);
assert.ok(start>=0 && end>start);
const flush=()=>new Promise(setImmediate);
function fixture(cancel,handlers={}){
 const timers=[],calls=[],messages=[],storage=new Map(),buttons=[],scores=[];
 const element=(tag,text,cls)=>{const node={tag,textContent:text,className:cls,listeners:{},addEventListener(e,fn){this.listeners[e]=fn;}};if(tag==='button')buttons.push(node);return node;};
 const assess=element('button','Assess'),box=element('details');
 const output={children:[],replaceChildren(...children){this.children=children;},append(child){this.children.push(child);}};
 box.open=true;
 let statuses=[],saved=0,rescans=0,starts=0;
 const context={
  assess,output,element,activeTask:null,autoFitRunning:false,attentionSnapshot:false,
  row:{job:{id:'fictional-job'}},state:{jobs:[]},box,
  sessionStorage:{getItem:k=>storage.get(k)??null,setItem:(k,v)=>storage.set(k,v),removeItem:k=>storage.delete(k)},
  setTimeout:fn=>timers.push(fn),notify:m=>messages.push(m),scheduleAutomaticFit:()=>rescans++,
  showAssessment:assessment=>{saved++;scores.push(assessment?.score);output.replaceChildren(element('p','Saved result'));},
  api:async(path,body)=>{
   calls.push([path,body]);
   if(handlers[path])return handlers[path](body);
   if(path==='/api/fit/pending')return {active:false};
   if(path==='/api/fit/start')return {task_id:'owned-task-'+(++starts)};
   if(path==='/api/fit/cancel')return cancel();
   if(path==='/api/fit/status'){
    assert.ok(statuses.length,'Unexpected poll');
    const status=statuses.shift();
    if(status instanceof Error)throw status;
    return status;
   }
   throw Error('Unexpected API '+path);
  },
 };
 vm.runInNewContext([fitHelpers,fitReference,source.slice(start,end)].join('\n'),context);
 return {assess,output,calls,messages,storage,timers,box,scores,stop:buttons[1],
  setStatuses:s=>statuses=s,get saved(){return saved;},get rescans(){return rescans;}};

}
test('manual Stop uses task identity, shows stopping, clears resume state and never displays a stopped score',async()=>{
 const f=fixture(async()=>({status:'stopping'}));
 const operation=f.assess.listeners.click();await flush();
 assert.equal(f.stop.hidden,false);assert.equal(f.assess.disabled,true);assert.match(f.output.children[0].textContent,/Checking/);
 await f.stop.listeners.click();assert.equal(f.stop.disabled,true);assert.match(f.output.children[0].textContent,/Stopping/);
 assert.equal(f.calls.find(([p])=>p==='/api/fit/cancel')[1].task_id,'owned-task-1');
 assert.equal(f.calls.find(([p])=>p==='/api/fit/cancel')[1].job_id,'fictional-job');
 f.setStatuses([{status:'running',phase:'stopping'},{status:'stopped'}]);
 f.timers.shift()();await flush();assert.match(f.output.children[0].textContent,/Stopping/);
 f.timers.shift()();await operation;
 assert.ok(f.calls.filter(([p])=>p==='/api/fit/status').every(([,body])=>body.job_id==='fictional-job'));
 assert.match(f.output.children[0].textContent,/Assessment stopped/);assert.equal(f.saved,0);assert.equal(f.storage.size,0);assert.equal(f.stop.hidden,true);assert.equal(f.assess.disabled,false);assert.equal(f.rescans,1);
});
test('late cancel reply cannot overwrite a collected assessment',async()=>{
 let reply;const f=fixture(()=>new Promise(resolve=>reply=resolve));
 const operation=f.assess.listeners.click();await flush();
 const stopping=f.stop.listeners.click();f.setStatuses([{status:'complete',saved:true,assessment:{score:75}}]);
 f.timers.shift()();await operation;assert.equal(f.saved,1);
 reply({status:'finished'});await stopping;
 assert.equal(f.output.children[0].textContent,'Saved result');assert.equal(f.stop.hidden,true);
});
test('assessment shows the active check and keeps Stop available',async()=>{
 const f=fixture(async()=>({status:'stopping'}));
 const operation=f.assess.listeners.click();await flush();
 f.setStatuses([{status:'running',phase:'checking_grouped_requirements'},{status:'running',phase:'auditing_rubric'},{status:'complete',saved:true,assessment:{score:75}}]);
 f.timers.shift()();await flush();
 assert.equal(f.output.children[0].textContent,'Checking requirements with several parts…');
 assert.equal(f.stop.hidden,false);assert.equal(f.stop.disabled,false);
 f.timers.shift()();await flush();
 assert.equal(f.output.children[0].textContent,'Checking the assessment for gaps…');
 f.timers.shift()();await operation;assert.equal(f.saved,1);
});
test('failed Stop can be retried while the active assessment remains collectable',async()=>{
 const f=fixture(async()=>{throw Error('Temporary stop failure');});
 const operation=f.assess.listeners.click();await flush();await f.stop.listeners.click();
 assert.equal(f.stop.disabled,false);assert.deepEqual(f.messages,['Temporary stop failure']);
 f.setStatuses([{status:'complete',saved:true,assessment:{score:75}}]);f.timers.shift()();await operation;assert.equal(f.saved,1);
});

test('reply for an earlier Stop cannot change a newly started assessment',async()=>{
 let reply;const f=fixture(()=>new Promise(resolve=>reply=resolve));
 const first=f.assess.listeners.click();await flush();const oldStop=f.stop.listeners.click();
 f.setStatuses([{status:'complete',saved:true,assessment:{score:75}}]);f.timers.shift()();await first;
 const second=f.assess.listeners.click();await flush();assert.match(f.output.children[0].textContent,/Checking/);
 reply({status:'finished'});await oldStop;
 assert.match(f.output.children[0].textContent,/Checking/);assert.equal(f.stop.disabled,false);assert.equal(f.stop.hidden,false);
 f.setStatuses([{status:'complete',saved:true,assessment:{score:80}}]);f.timers.shift()();await second;assert.equal(f.saved,2);
});


test('workspace contention keeps the pending result available for the same assessment', async () => {
 const f = fixture(async () => ({status:'finished'}));
 const first = f.assess.listeners.click();
 await flush();
 const busy = Object.assign(new Error('The workspace database is busy. Try again shortly.'), {code:'workspace_busy'});
 f.setStatuses([busy]);
 f.timers.shift()();
 await first;
 assert.match(f.output.children[0].textContent, /retry the pending result/i);
 assert.equal(f.saved, 0);
 assert.deepEqual(JSON.parse(f.storage.get('waypoint-single-fit')), {job:'fictional-job',task:'owned-task-1'});

 const retry = f.assess.listeners.click();
 await flush();
 f.setStatuses([{status:'complete',saved:true,assessment:{score:75}}]);
 f.timers.shift()();
 await retry;
 assert.equal(f.calls.filter(([path]) => path === '/api/fit/start').length, 1);
 assert.deepEqual(f.calls.filter(([path]) => path === '/api/fit/status').map(([,body]) => body.task_id),
  ['owned-task-1','owned-task-1']);
 assert.equal(f.saved, 1);
 assert.equal(f.storage.size, 0);
});


test('a late saved read cannot overwrite a newly collected assessment', async () => {
 let finishRead;
 const f = fixture(null, {'/api/fit/read': () => new Promise(resolve => {finishRead=resolve;})});
 const read = f.box.listeners.toggle();
 const operation = f.assess.listeners.click();
 await flush();
 f.setStatuses([{status:'complete',saved:true,assessment:{score:82}}]);
 f.timers.shift()();
 await operation;
 finishRead({status:'current',assessment:{score:27}});
 await read;
 assert.deepEqual(f.scores, [82]);
});

test('an incomplete start receipt recovers the admitted assessment without a second start', async () => {
 let reads=0;
 const f = fixture(null, {
  '/api/fit/start': () => ({}),
  '/api/fit/pending': () => ++reads === 1 ? {active:false}
   : {active:true,job_id:'fictional-job',task_id:'admitted-fit'},
 });
 const operation=f.assess.listeners.click();
 await flush();
 assert.equal(reads,2);
 f.setStatuses([{status:'complete',saved:true,assessment:{score:82}}]);
 f.timers.shift()();
 await operation;
 assert.equal(f.calls.filter(([path])=>path==='/api/fit/start').length,1);
 assert.equal(f.calls.find(([path])=>path==='/api/fit/status')[1].task_id,'admitted-fit');
 assert.deepEqual(f.scores,[82]);
});

test('a recovered assessment for another job is never collected or discarded from this card', async () => {
 let reads=0;
 const f=fixture(null,{
  '/api/fit/start':()=>{throw new Error('Lost start reply');},
  '/api/fit/pending':()=>++reads===1?{active:false}
   :{active:true,job_id:'other-job',task_id:'other-task'},
 });
 await f.assess.listeners.click();
 assert.match(f.output.children[0].textContent,/Resume the pending assessment for the other job/);
 assert.deepEqual(JSON.parse(f.storage.get('waypoint-single-fit')),{job:'other-job',task:'other-task'});
 assert.equal(f.output.children.some(node=>node.tag==='button'),false);
 assert.equal(f.calls.some(([path])=>path==='/api/fit/status' || path==='/api/fit/discard'),false);
});

test('an incomplete terminal reply keeps the exact task for retry', async () => {
 const f=fixture(null);
 const first=f.assess.listeners.click();
 await flush();
 f.setStatuses([{status:'complete'}]);
 f.timers.shift()();
 await first;
 assert.deepEqual(f.scores,[]);
 assert.match(f.output.children[0].textContent,/retry the pending result/i);
 assert.equal(JSON.parse(f.storage.get('waypoint-single-fit')).task,'owned-task-1');
 const unconfirmed=f.assess.listeners.click();
 await flush();
 f.setStatuses([{status:'complete',assessment:{score:82}}]);
 f.timers.shift()();
 await unconfirmed;
 assert.deepEqual(f.scores,[]);
 assert.equal(JSON.parse(f.storage.get('waypoint-single-fit')).task,'owned-task-1');
 const retry=f.assess.listeners.click();
 await flush();
 f.setStatuses([{status:'complete',saved:true,assessment:{score:82}}]);
 f.timers.shift()();
 await retry;
 assert.equal(f.calls.filter(([path])=>path==='/api/fit/start').length,1);
 assert.deepEqual(f.scores,[82]);
});

test('a saved pointer without a task ID is cleared before owner recovery', async () => {
 const f=fixture(null, {
  '/api/fit/pending': () => ({active:true,job_id:'fictional-job',task_id:'admitted-fit'}),
 });
 f.storage.set('waypoint-single-fit',JSON.stringify({job:'fictional-job'}));
 const operation=f.assess.listeners.click();
 await flush();
 assert.equal(f.calls[0][0],'/api/fit/pending');
 f.setStatuses([{status:'complete',saved:true,assessment:{score:82}}]);
 f.timers.shift()();
 await operation;
 assert.equal(f.calls.find(([path])=>path==='/api/fit/status')[1].task_id,'admitted-fit');
 assert.deepEqual(f.scores,[82]);
});
test('manual Stop allows retry on an incomplete acknowledgement', async () => {
 let cancellations = 0;
 const f = fixture(async () => ++cancellations === 1 ? {} : {status:'stopping'});
 const assessment = f.assess.listeners.click();
 await flush();
 await f.stop.listeners.click();
 assert.equal(f.stop.disabled, false);
 assert.match(f.messages.at(-1), /stop reply is incomplete/i);
 await f.stop.listeners.click();
 assert.equal(f.stop.disabled, true);
 assert.deepEqual(f.calls.filter(([path]) => path === '/api/fit/cancel').map(([,body]) => body.task_id),
  ['owned-task-1', 'owned-task-1']);
 f.setStatuses([{status:'stopped'}]);
 f.timers.shift()();
 await assessment;
 assert.match(f.output.children[0].textContent, /Assessment stopped/);
});

test('manual Discard keeps the exact task until the owner confirms discard', async () => {
 let discards = 0;
 const f = fixture(null, {'/api/fit/discard': () => ++discards === 1 ? {} : {discarded:true}});
 const assessment = f.assess.listeners.click();
 await flush();
 f.setStatuses([Error('Lost status reply')]);
 f.timers.shift()();
 await assessment;
 const discard = f.output.children.find(node => node.tag === 'button');
 await discard.listeners.click();
 assert.equal(discard.disabled, false);
 assert.deepEqual(JSON.parse(f.storage.get('waypoint-single-fit')), {job:'fictional-job',task:'owned-task-1'});
 assert.match(f.messages.at(-1), /discard reply is incomplete/i);
 await discard.listeners.click();
 assert.equal(f.storage.size, 0);
 assert.deepEqual(f.calls.filter(([path]) => path === '/api/fit/discard').map(([,body]) => [body.job_id, body.task_id]),
  [['fictional-job', 'owned-task-1'], ['fictional-job', 'owned-task-1']]);
 assert.match(f.output.children[0].textContent, /Pending assessment discarded/);
});

test('an incomplete Stop reply cannot reopen Stop after polling confirms cancellation', async () => {
 let finishStop;
 const f = fixture(() => new Promise(resolve => {finishStop=resolve;}));
 const assessment = f.assess.listeners.click();
 await flush();
 const cancellation = f.stop.listeners.click();
 f.setStatuses([{status:'running',phase:'stopping'},{status:'stopped'}]);
 f.timers.shift()();
 await flush();
 finishStop({});
 await cancellation;
 assert.equal(f.stop.disabled, true);
 assert.deepEqual(f.messages, []);
 f.timers.shift()();
 await assessment;
 assert.match(f.output.children[0].textContent, /Assessment stopped/);
});

test('manual Assess waits for a pending Discard before it can start a new task', async () => {
 let finishDiscard;
 const f = fixture(null, {'/api/fit/discard': () => new Promise(resolve => {finishDiscard=resolve;})});
 const assessment = f.assess.listeners.click();
 await flush();
 f.setStatuses([Error('Lost status reply')]);
 f.timers.shift()();
 await assessment;
 const discard = f.output.children.find(node => node.tag === 'button');
 const request = discard.listeners.click();
 assert.equal(f.assess.disabled, true);
 await f.assess.listeners.click();
 assert.equal(f.calls.filter(([path]) => path === '/api/fit/status').length, 1);
 assert.equal(f.calls.filter(([path]) => path === '/api/fit/start').length, 1);
 finishDiscard({discarded:true});
 await request;
 assert.equal(f.assess.disabled, false);
 assert.match(f.output.children[0].textContent, /Pending assessment discarded/);
 const nextAssessment = f.assess.listeners.click();
 await flush();
 f.setStatuses([{status:'complete',saved:true,assessment:{score:82}}]);
 f.timers.shift()();
 await nextAssessment;
 assert.equal(f.calls.filter(([path]) => path === '/api/fit/start').length, 2);
 assert.deepEqual(f.calls.filter(([path]) => path === '/api/fit/status').map(([,body]) => body.task_id),
  ['owned-task-1', 'owned-task-2']);
 assert.deepEqual(f.scores, [82]);
});
