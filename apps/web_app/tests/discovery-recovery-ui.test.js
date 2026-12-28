const assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
const start=source.indexOf('let discoveryFollowing=false;'),end=source.indexOf("document.querySelector('#discovery').addEventListener",start);
assert.ok(start>=0 && end>start);
const nodes=new Map(),storage=new Map(),messages=[];
const requestId='b-0123456789abcdef0123456789abcdef', exactId=`discovery-${requestId}`;
function node(id){if(!nodes.has(id))nodes.set(id,{textContent:'',hidden:false,children:[],attributes:new Map(),setAttribute(key,value){this.attributes.set(key,value);},removeAttribute(key){this.attributes.delete(key);},replaceChildren(...items){this.children=items;},append(item){this.children.push(item);}});return nodes.get(id);}
const history=[{source:'greenhouse',board:'fixture',summary:'1 saved',coverage:{sources:[{state:'ok',results:1}]}},
 {source:'lever',board:'missing',summary:'1 degraded',coverage:{sources:[{state:'network_error',results:0}]}}];
const completedText='Finished with 2 of 2 board reports. 1 board returned postings. 1 board could not be verified.';
let polls=0,pendingLookups=0,pendingActive=true,interrupted=false;
const context={document:{querySelector:node},sessionStorage:{getItem:k=>storage.get(k)||null,setItem:(k,v)=>storage.set(k,v),removeItem:k=>storage.delete(k)},element:(_tag,text)=>({text}),notify:msg=>messages.push(msg),refreshBatchWorkspace:async()=>{},setTimeout:fn=>fn(),newDraftRequestId:()=>requestId,api:async(path,body)=>{
 if(path.endsWith('/start')){assert.equal(body.request_id,requestId);assert.equal(storage.get('waypoint-discovery'),exactId);throw Error('Lost start response');}
 if(path.endsWith('/pending')){pendingLookups++;return pendingActive?{active:true,task_id:exactId}:{active:false,last:{task_id:exactId}};}
 if(path.endsWith('/status')){polls++;if(polls===1)throw Error('Lost status response');if(interrupted)return {status:'failed',processed:1,total:2,history:history.slice(0,1),error:'Some jobs may already be saved.'};return polls===2?{status:'running',processed:1,total:2,history:history.slice(0,1)}:{status:'complete',processed:2,total:2,cancelled:false,history};}
 throw Error('Unexpected request');
}};
(async()=>{
 vm.runInNewContext(source.slice(start,end),context);
 await vm.runInNewContext('startDiscovery',context)([]);
 assert.equal(storage.get('waypoint-discovery'),exactId);assert.equal(node('#discovery-resume').hidden,false);assert.equal(pendingLookups,0);
 await vm.runInNewContext('recoverDiscovery',context)();
 assert.equal(polls,3);assert.deepEqual(node('#discovery-results').children.map(x=>x.text),['Greenhouse · fixture — 1 saved','Lever · missing — 1 degraded']);
 assert.equal(node('#discovery-progress').textContent,completedText);
 assert.equal(storage.has('waypoint-discovery'),false);assert.ok(messages.includes('Lost start response'));assert.ok(messages.includes('Lost status response'));
 pendingActive=false;
 await vm.runInNewContext('recoverDiscovery',context)();assert.equal(polls,3);

 for(const wasInterrupted of [false,true]){
  interrupted=wasInterrupted;nodes.clear();
  const reopened={...context};
  vm.runInNewContext(source.slice(start,end),reopened);
  await vm.runInNewContext('recoverDiscovery',reopened)();
  assert.equal(node('#discovery-results').children.length,wasInterrupted?1:2);
  assert.equal(node('#discovery-progress').textContent,wasInterrupted
   ? 'Stopped after recording 1 of 2 board reports. Some jobs may already be saved.'
   : completedText);
 }
 assert.equal(polls,5);assert.equal(storage.has('waypoint-discovery'),false);
 const render=vm.runInNewContext('renderDiscoveryHistory',context);
 const jobicy={source:'jobicy',board:'designer',summary:'Two jobs',has_more:true};
 render([{...jobicy,coverage:{sources:[{state:'ok'}]}},{...jobicy,skipped:'rate_limited',summary:'Skipped'}]);
 assert.deepEqual(node('#discovery-results').children.map(x=>x.text),[
  'Jobicy · designer — Two jobs. Checked up to 50 listings. More may be available.',
  'Jobicy · designer — Skipped']);
 const summary=vm.runInNewContext('boardCompletionText',context);
 const observed=(state,results,fields={})=>({...fields,coverage:{sources:[{state,results}]}});
 const mixed=[observed('empty',0,{parsed:0,rejected_urls:0}),observed('filtered',0),observed('filtered',2),
              observed('empty',0),{skipped:'rate_limited'}];
 assert.equal(summary({status:'complete',total:5,processed:5,history:mixed,skipped:1}),
  'Finished with 5 of 5 board reports. 1 board returned no listed jobs. 2 boards returned postings the app could not import. 1 board could not be verified. 1 skipped after a provider rate limit.');
 assert.equal(summary({cancelled:true,total:2,processed:1,history:[observed('parser_drift',0)]}),
  'Stopped with 1 of 2 board reports. 1 board could not be verified.');

 nodes.clear();
 interrupted=false;
 pendingActive=true;
 polls=1;
 let snapshots=0;
 const brokenSnapshot=async()=>{if(++snapshots===1)throw Error('Dashboard read interrupted');};
 const recovering={...context,refresh:brokenSnapshot,refreshBatchWorkspace:brokenSnapshot};
 vm.runInNewContext(source.slice(start,end),recovering);
 await vm.runInNewContext('recoverDiscovery',recovering)();
 assert.equal(polls,3);
 assert.equal(snapshots,2);
 assert.equal(node('#discovery-progress').textContent,completedText);
 assert.equal(storage.has('waypoint-discovery'),false);
 assert.equal(node('#discovery-resume').hidden,true);

 nodes.clear();
 let failedRefreshes=0;
 let normalReplies=0;
 storage.set('waypoint-discovery','fixture');
 const brokenDashboard={...context,refreshBatchWorkspace:async()=>{failedRefreshes++;throw Error('Dashboard unavailable');},api:async()=>({
  status:++normalReplies===1?'running':'complete',processed:2,total:2,history,
 })};
 vm.runInNewContext(source.slice(start,end),brokenDashboard);
 await vm.runInNewContext('recoverDiscovery',brokenDashboard)();
 assert.equal(normalReplies,2);
 assert.equal(failedRefreshes,2);
 assert.equal(node('#discovery-progress').textContent,completedText+' Saved jobs could not refresh. Dashboard unavailable');
 assert.equal(storage.has('waypoint-discovery'),false);

 nodes.clear();
 let statusRequests=0;
 let refreshesWithoutReports=0;
 storage.set('waypoint-discovery','fixture');
 const incomplete={...context,refreshBatchWorkspace:async()=>{refreshesWithoutReports++;},api:async(path,body)=>{
  assert.ok(path.endsWith('/status'));
  assert.equal(body.task_id,'fixture');
  return ++statusRequests===1 ? null : {status:'complete',processed:0,total:1,cancelled:true,history:[]};
 }};
 vm.runInNewContext(source.slice(start,end),incomplete);
 await vm.runInNewContext('recoverDiscovery',incomplete)();
 assert.equal(storage.get('waypoint-discovery'),'fixture');
 assert.equal(node('#discovery-resume').hidden,false);
 await vm.runInNewContext('recoverDiscovery',incomplete)();
 assert.equal(node('#discovery-progress').textContent,'Stopped with 0 of 1 board report.');
 assert.equal(refreshesWithoutReports,0);
 assert.equal(storage.has('waypoint-discovery'),false);

 nodes.clear();
 let finishFirstSnapshot;
 const firstSnapshot=new Promise(resolve=>{finishFirstSnapshot=resolve;});
 let snapshotReads=0;
 let runReads=0;
 storage.set('waypoint-discovery','fixture');
 const slowDashboard={...context,refreshBatchWorkspace:async()=>{
  if(++snapshotReads===1)await firstSnapshot;
 },api:async(path,body)=>{
  assert.ok(path.endsWith('/status'));
  assert.equal(body.task_id,'fixture');
  return ++runReads===1?{status:'running',processed:1,total:2,history:history.slice(0,1)}
   :{status:'complete',processed:2,total:2,history};
 }};
 vm.runInNewContext(source.slice(start,end),slowDashboard);
 const collection=vm.runInNewContext('recoverDiscovery',slowDashboard)();
 await new Promise(resolve=>setImmediate(resolve));
 assert.equal(runReads,2,'a slow dashboard read must not hold the next report');
 assert.equal(snapshotReads,1,'dashboard reads must stay serialized');
 await collection;
 assert.equal(node('#discovery-progress').textContent,completedText);
 assert.equal(storage.has('waypoint-discovery'),false);
 finishFirstSnapshot();
 await new Promise(resolve=>setImmediate(resolve));
 assert.equal(snapshotReads,2,'one follow-up read refreshes the final report');

 nodes.clear();
 let failOldRead;
 const oldRead=new Promise((_,reject)=>{failOldRead=reject;});
 const laterRun={...context,refreshBatchWorkspace:()=>oldRead,api:async(path,body)=>{
  assert.ok(path.endsWith('/status'));
  if(body.task_id==='fixture')return {status:'complete',processed:2,total:2,history};
  assert.equal(body.task_id,'later-fixture');
  return {status:'complete',processed:0,total:1,cancelled:true,history:[]};
 }};
 vm.runInNewContext(source.slice(start,end),laterRun);
 const recoverLatest=vm.runInNewContext('recoverDiscovery',laterRun);
 storage.set('waypoint-discovery','fixture');
 await recoverLatest();
 storage.set('waypoint-discovery','later-fixture');
 await recoverLatest();
 failOldRead(Error('Earlier dashboard read failed'));
 await new Promise(resolve=>setImmediate(resolve));
 assert.equal(node('#discovery-progress').textContent,'Stopped with 0 of 1 board report.');

 nodes.clear();
 let finishAdmission;
 const admission=new Promise(resolve=>{finishAdmission=resolve;});
 const admissionCalls=[];
 const admitting={...context,api:async(path,body)=>{
  admissionCalls.push([path.split('/').at(-1),body.task_id]);
  if(path.endsWith('/start')){assert.equal(body.request_id,requestId);assert.equal(storage.get('waypoint-discovery'),exactId);return admission;}
  assert.ok(path.endsWith('/status'));
  assert.equal(body.task_id,exactId);
  return {status:'complete',processed:0,total:1,cancelled:true,history:[]};
 }};
 vm.runInNewContext(source.slice(start,end),admitting);
 const startOnce=vm.runInNewContext('startDiscovery',admitting);
 const firstStart=startOnce([{source:'greenhouse',board:'fixture'}]);
 const secondStart=startOnce([{source:'lever',board:'duplicate-click'}]);
 assert.deepEqual(admissionCalls,[['start',undefined]],'a second click must not send another admission');
 finishAdmission({});
 await Promise.all([firstStart,secondStart]);
 assert.deepEqual(admissionCalls,[['start',undefined],['status',exactId]]);
 assert.equal(node('#discovery-progress').textContent,'Stopped with 0 of 1 board report.');
 assert.equal(storage.has('waypoint-discovery'),false);

 const pendingCalls=[];
 let finishLookup;
 const lookup=new Promise(resolve=>{finishLookup=resolve;});
 const lookingUp={...context,api:async(path,body)=>{
  pendingCalls.push(path.split('/').at(-1));
  if(path.endsWith('/pending'))return lookup;
  assert.ok(path.endsWith('/status'));
  assert.equal(body.task_id,'recovered-fixture');
  return {status:'complete',processed:0,total:1,cancelled:true,history:[]};
 }};
 vm.runInNewContext(source.slice(start,end),lookingUp);
 const recoverOnce=vm.runInNewContext('recoverDiscovery',lookingUp);
 const firstLookup=recoverOnce();
 const secondLookup=recoverOnce();
 const competingStart=vm.runInNewContext('startDiscovery',lookingUp)([]);
 assert.deepEqual(pendingCalls,['pending'],'one pending lookup should own recovery');
 finishLookup({active:true,task_id:'recovered-fixture'});
 await Promise.all([firstLookup,secondLookup,competingStart]);
 assert.deepEqual(pendingCalls,['pending','status']);

 const rolloverCalls=[];
 let startReply={};
 const rolledOver={...context,api:async(path,body)=>{
  rolloverCalls.push([path.split('/').at(-1),body.task_id]);
  if(path.endsWith('/start')){
   assert.equal(body.request_id,requestId);
   assert.equal(storage.get('waypoint-discovery'),exactId);
   if(startReply instanceof Error)throw startReply;
   return startReply;
  }
  if(path.endsWith('/pending'))throw Error('An exact admission must not look up another run');
  return {status:'complete',processed:0,total:1,cancelled:true,history:[]};
 }};
 vm.runInNewContext(source.slice(start,end),rolledOver);
 const recoverAfterRollover=vm.runInNewContext('recoverDiscovery',rolledOver);
 storage.set('waypoint-discovery','earlier-fixture');
 await recoverAfterRollover();
 assert.deepEqual(rolloverCalls,[['status','earlier-fixture']]);
 rolloverCalls.length=0;
 storage.set('waypoint-discovery','earlier-fixture');
 await vm.runInNewContext('startDiscovery',rolledOver)([]);
 assert.deepEqual(rolloverCalls,[['status','earlier-fixture']]);
 for(const reply of [{},{task_id:'unrelated-run'},new Error('Lost start response'),{task_id:exactId}]){
  startReply=reply;rolloverCalls.length=0;
  await vm.runInNewContext('startDiscovery',rolledOver)([]);
  assert.deepEqual(rolloverCalls,[['start',undefined],['status',exactId]]);
  assert.equal(storage.has('waypoint-discovery'),false);
 }
 startReply=Object.assign(new Error('Invalid board request'),{httpStatus:400});
 rolloverCalls.length=0;
 await vm.runInNewContext('startDiscovery',rolledOver)([]);
 assert.deepEqual(rolloverCalls,[['start',undefined]]);
 assert.equal(storage.has('waypoint-discovery'),false);

 nodes.clear();
 const stopCalls=[], stopNotices=[], statusReplies=new Map(), stopReplies=[];
 const stopped={status:'complete',processed:0,total:1,cancelled:true,history:[]};
 const stopping={...context,notify:text=>stopNotices.push(text),api:async(path,body)=>{
  if(path.endsWith('/status'))return new Promise(resolve=>statusReplies.set(body.task_id,resolve));
  assert.ok(path.endsWith('/cancel'));
  stopCalls.push(body.task_id);
  return new Promise(resolve=>stopReplies.push(resolve));
 }};
 vm.runInNewContext(source.slice(start,end),stopping);
 const collectStop=vm.runInNewContext('followDiscovery',stopping);
 const stopButton=node('#discovery-cancel');
 const firstCollection=collectStop('first-stop');
 const staleReply=stopButton.onclick();
 await stopButton.onclick();
 assert.deepEqual(stopCalls,['first-stop']);
 assert.equal(stopButton.attributes.get('aria-disabled'),'true');
 statusReplies.get('first-stop')(stopped);
 await firstCollection;

 const secondCollection=collectStop('second-stop');
 stopReplies[0]({ok:true});
 await staleReply;
 assert.deepEqual(stopNotices,[]);
 assert.equal(stopButton.attributes.has('aria-disabled'),false);
 const failedStop=stopButton.onclick();
 stopReplies[1]({});
 await failedStop;
 assert.deepEqual(stopNotices,['Board search stop receipt is incomplete']);
 assert.equal(stopButton.attributes.has('aria-disabled'),false);
 const retryStop=stopButton.onclick();
 stopReplies[2]({ok:true});
 await retryStop;
 assert.deepEqual(stopCalls,['first-stop','second-stop','second-stop']);
 assert.equal(stopNotices.at(-1),'Stopping after the current fetch');
 assert.equal(stopButton.attributes.get('aria-disabled'),'true');
 statusReplies.get('second-stop')(stopped);
 await secondCollection;
 assert.equal(stopButton.onclick,null);
 assert.equal(stopButton.attributes.has('aria-disabled'),false);
 console.log('Board discovery recovery UI checks passed.');
})().catch(error=>{console.error(error);process.exitCode=1;});
