const assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
// Exercise the real menu and its scan disclosure after rebuilding the card.
{
  const element = () => ({ dataset:{}, children:[], append(...nodes) { this.children.push(...nodes); }, addEventListener() {} });
  const menu = source.match(/^function jobOptions\([^]*?^}/m)?.[0];
  const context = {
    element, pendingApplicationCheck:() => null, applicationChecks:new Map(), unclaimedApplicationCheck:null,
    duplicateBatch:{job:'running'}, sourceApplicationLink:() => null, document:{documentElement:{dataset:{}}},
  };
  const make = vm.runInNewContext(`(${menu})`, context);
  for (const id of ['running','other']) {
    const details = element();
    const {more,duplicateTools} = make({job:{id}},details);
    const group = details.children[0];
    assert.equal(more.open, id === 'running');
    assert.equal(group.open, id === 'running');
    assert.equal(group.dataset.section, 'duplicatetools');
    assert.equal(group.children[1], duplicateTools);
  }
}
const start=source.indexOf(' async function runDuplicateSearch(paged,allJobs=false,fromBatch=false){'),end=source.indexOf("\n findDuplicates.addEventListener",start);
assert.ok(start>=0 && end>start);
const helpers=source.slice(source.indexOf('const duplicateSearchKey='),source.indexOf('const { show: setWorkspaceView'));
const requestId=n=>'b-'+n.toString(16).padStart(32,'0');
async function run(initial,result,paged=true,allJobs=false){
 const data=new Map(initial),requests=[],messages=[];let nonce=0;
 const context={job:{id:'fictional'},findDuplicates:{},scanMore:{},scanAll:{},stopScan:{},duplicateBatch:null,card:{isConnected:true},newDraftRequestId:()=>requestId(++nonce),performance:{now:()=>0},setTimeout:fn=>fn(),refresh:async()=>{},notify:value=>messages.push(value),
  sessionStorage:{getItem:k=>data.get(k)||null,setItem:(k,v)=>data.set(k,v),removeItem:k=>data.delete(k)},
  api:async(path,body)=>{requests.push({path,body});if(path.endsWith('search-pending'))return {active:false};if(path.endsWith('search-start'))return {task_id:`duplicate-search-${body.request_id}`};return {job_id:'fictional',all_jobs:false,saved:true,...result};}};
 await vm.runInNewContext(`${helpers}
${source.slice(start,end)};runDuplicateSearch`,context)(paged,allJobs);
 return {data,requests,messages};
}
async function batchRun(results,stopAfterFirst=false,stopBeforeStart=false){
 const data=new Map(),messages=[],requests=[];let nonce=0;
 const context={job:{id:'fictional'},findDuplicates:{},scanMore:{},scanAll:{},stopScan:{},duplicateBatch:null,card:{isConnected:true},newDraftRequestId:()=>requestId(++nonce),performance:{now:()=>0},setTimeout:fn=>fn(),refresh:async()=>{},notify:value=>messages.push(value),
  sessionStorage:{getItem:k=>data.get(k)||null,setItem:(k,v)=>data.set(k,v),removeItem:k=>data.delete(k)},
  api:async(path,body)=>{requests.push({path,body});if(path.endsWith('search-pending')){if(stopBeforeStart)context.duplicateBatch.stop=true;return {active:false};}if(path.endsWith('search-start'))return {task_id:`duplicate-search-${body.request_id}`};const next=results.shift();if(stopAfterFirst)context.duplicateBatch.stop=true;return {job_id:'fictional',saved:true,...next};}};
 await vm.runInNewContext(`${helpers}
${source.slice(start,end)};runDuplicateBatch`,context)();
 return {data,messages,requests,context};
}
(async()=>{
 const stopCalls=[],stopMessages=[];
 const stopContext={duplicateBatch:{job:'fictional',stop:false},notify:value=>stopMessages.push(value),sessionStorage:{getItem:()=>JSON.stringify({job:'fictional',task:'running-task'})},api:async(path,body)=>stopCalls.push({path,body})};
 await vm.runInNewContext(`${helpers};stopDuplicateBatch`,stopContext)('fictional');
 assert.equal(stopContext.duplicateBatch.stop,true);
 assert.equal(stopCalls[0].path,'/api/duplicates/search-cancel');
 assert.equal(stopCalls[0].body.task_id,'running-task');assert.equal(stopCalls[0].body.job_id,'fictional');
 assert.match(stopMessages[0],/stop after the current model batch/);
 const result={status:'complete',page_after:'',next_cursor:'job-12',examined:12,unexamined:0,total_candidates:12,added:0,truncated:true};
 let x=await run([],result);assert.equal(x.requests[1].body.after,'');assert.deepEqual(JSON.parse(x.data.get('waypoint-duplicate-cursor')),{job:'fictional',after:'job-12'});
 x=await run([...x.data],{...result,page_after:'job-12',next_cursor:'job-24',failed_batches:1,unexamined:1,examined:11});assert.equal(x.requests[1].body.after,'job-12');assert.equal(JSON.parse(x.data.get('waypoint-duplicate-cursor')).after,'job-12');
 let recovered=await run([...x.data],{...result,page_after:'job-12',next_cursor:'job-24',failed_batches:1,retried_candidates:3});assert.equal(JSON.parse(recovered.data.get('waypoint-duplicate-cursor')).after,'job-24');
 x=await run([...x.data],{...result,page_after:'job-12',next_cursor:null,truncated:false});assert.equal(x.data.has('waypoint-duplicate-cursor'),false);
 x=await run([],{...result,page_after:null,next_cursor:null},false);assert.equal(JSON.parse(x.data.get('waypoint-duplicate-cursor')).after,'');
 const all=await run([...x.data],{...result,all_jobs:true},true,true);
 assert.equal(all.requests[1].body.all_jobs,true);
 assert.equal(JSON.parse(all.data.get('waypoint-duplicate-all-cursor')).after,'job-12');
 assert.equal(JSON.parse(all.data.get('waypoint-duplicate-cursor')).after,'');
 const unchanged=[['waypoint-duplicate-cursor',JSON.stringify({job:'fictional',after:'job-12'})]];
 const invalid=await run(unchanged,{...result,page_after:'job-12',job_id:'foreign'});
 assert.equal(JSON.parse(invalid.data.get('waypoint-duplicate-cursor')).after,'job-12');
 assert.ok(invalid.data.has('waypoint-duplicate-search'));
 const page=(after,next)=>({...result,all_jobs:true,page_after:after,next_cursor:next});
 const batch=await batchRun([page('','a'),page('a','b'),page('b','c')]);
 assert.equal(batch.requests.filter(request=>request.path.endsWith('search-start')).length,3);
 assert.equal(JSON.parse(batch.data.get('waypoint-duplicate-all-cursor')).after,'c');
 assert.match(batch.messages.at(-1),/Three groups checked/);
 const stopped=await batchRun([page('','a')],true);
 assert.equal(stopped.requests.filter(request=>request.path.endsWith('search-start')).length,1);
 assert.match(stopped.messages.at(-1),/stopped after the current model batch/);
 const done=await batchRun([page('',null)]);
 assert.equal(done.requests.filter(request=>request.path.endsWith('search-start')).length,1);
 assert.equal(done.data.has('waypoint-duplicate-all-cursor'),false);
 assert.match(done.messages.at(-1),/Reached the end/);
 const incomplete=await batchRun([{...page('','a'),examined:11,unexamined:1}]);
 assert.equal(incomplete.requests.filter(request=>request.path.endsWith('search-start')).length,1);
 assert.equal(JSON.parse(incomplete.data.get('waypoint-duplicate-all-cursor')).after,'');
 assert.match(incomplete.messages.at(-1),/incomplete group/);
 const cancelled=await batchRun([{...page('','a'),examined:3,unexamined:9,cancelled:true}],true);
 assert.equal(JSON.parse(cancelled.data.get('waypoint-duplicate-all-cursor')).after,'');
 assert.match(cancelled.messages.at(-1),/stopped; retry the incomplete group/);
 const beforeStart=await batchRun([],false,true);
 assert.equal(beforeStart.requests.filter(request=>request.path.endsWith('search-start')).length,0);
 console.log('Duplicate page UI checks passed.');
})().catch(error=>{console.error(error);process.exitCode=1;});
