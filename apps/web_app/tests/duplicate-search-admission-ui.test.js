const test=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const vm=require('node:vm');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
const fragment=source.slice(source.indexOf('const duplicateSearchKey='),source.indexOf('const { show: setWorkspaceView'));
const key='waypoint-duplicate-search',job='fixture',after='',allJobs=true,requestId='b-0123456789abcdef0123456789abcdef';
const receipt={job,task:`duplicate-search-${requestId}`,after,allJobs};
const pending=['/api/duplicates/search-pending',{}];
const admission=['/api/duplicates/search-start',{id:job,after,all_jobs:allJobs,request_id:requestId}];
const scope={task_id:receipt.task,job_id:job,after,all_jobs:allJobs};
const status=['/api/duplicates/search-status',scope];
const complete={status:'complete',job_id:job,page_after:after,all_jobs:allJobs,next_cursor:'next',saved:true,
  total_candidates:12,examined:12,unexamined:0,added:1,truncated:true};
function fixture(replies,initial=null) {
  const saved=new Map(),calls=[];let clock=0,visible=true,stop=false;
  if(initial)saved.set(key,JSON.stringify(initial));
  const context=vm.createContext({performance:{now:()=>clock},setTimeout:fn=>fn(),newDraftRequestId:()=>requestId,
    sessionStorage:{getItem:k=>saved.get(k)??null,setItem:(k,v)=>saved.set(k,v),removeItem:k=>saved.delete(k)},
    async api(path,body){calls.push([path,{...body}]);assert.ok(replies.length,path);const next=replies.shift();
      if(next instanceof Error)throw next;
      return typeof next==='function'?next(saved,{close:()=>visible=false,stop:()=>stop=true,time:value=>clock=value}):next;},
    notify(){},duplicateBatch:null});
  const collect=vm.runInContext(fragment+'\ncollectDuplicateSearch',context);
  return {saved,calls,replies,collect:(requested={after,allJobs},target=job)=>collect(target,requested,()=>stop,()=>visible),
    reopen:()=>visible=true};
}
test('lost, empty and unrelated acknowledgement follow the original preallocated search page',async()=>{
  for(const ack of [Error('Interrupted transport'),{}, {task_id:'foreign'}, {task_id:receipt.task}]){
    const f=fixture([{active:false},saved=>{assert.deepEqual(JSON.parse(saved.get(key)),receipt);if(ack instanceof Error)throw ack;return ack;},complete]);
    assert.equal(await f.collect(),complete);
    assert.deepEqual(f.calls,[pending,admission,status]);assert.equal(f.saved.size,0);
  }
});
test('pending search recovery uses its actual scope rather than the newly selected page',async()=>{
  const f=fixture([{active:true,task_id:'old',job_id:job,page_after:'earlier',all_jobs:false},
    {...complete,page_after:'earlier',all_jobs:false}]);
  assert.equal((await f.collect()).page_after,'earlier');
  assert.deepEqual(f.calls,[pending,['/api/duplicates/search-status',{task_id:'old',job_id:job,after:'earlier',all_jobs:false}]]);
  const legacy=fixture([complete],{job,task:'old'});
  await legacy.collect();
  assert.deepEqual(legacy.calls,[['/api/duplicates/search-status',{task_id:'old',job_id:job}]]);
  const other=fixture([{active:true,task_id:'earlier',job_id:'other-job',page_after:'',all_jobs:false}]);
  await assert.rejects(other.collect(),/other job/);
  assert.deepEqual(other.calls,[pending]);
  assert.deepEqual(JSON.parse(other.saved.get(key)),{job:'other-job',task:'earlier',after:'',allJobs:false});
});
test('malformed and foreign status preserve the original receipt; known refusal clears it',async()=>{
  for(const result of [{},{...complete,job_id:'other'},{...complete,page_after:'wrong'},{...complete,all_jobs:false},
    {...complete,saved:false},{...complete,examined:13},{...complete,next_cursor:17}]){
    const f=fixture([{active:false},{task_id:receipt.task},result]);
    await assert.rejects(f.collect(),/incomplete or did not match/);
    assert.deepEqual(JSON.parse(f.saved.get(key)),receipt);
  }
  const refusal=fixture([{active:false},Object.assign(Error('No candidates'),{httpStatus:400})]);
  await assert.rejects(refusal.collect(),/No candidates/);
  assert.deepEqual(refusal.calls,[pending,admission]);assert.equal(refusal.saved.size,0);
});
test('view closure and replacement cannot retire another receipt or advance a cursor',async()=>{
  const f=fixture([{active:false},{task_id:receipt.task},(saved,control)=>{control.close();return complete;}]);
  assert.equal(await f.collect(),null);assert.deepEqual(JSON.parse(f.saved.get(key)),receipt);
  f.reopen();f.replies.push(complete);assert.equal(await f.collect(),complete);
  assert.deepEqual(f.calls,[pending,admission,status,status]);assert.equal(f.saved.size,0);
  const replacement={...receipt,task:'replacement'};
  const g=fixture([(saved)=>{saved.set(key,JSON.stringify(replacement));return complete;}],receipt);
  assert.equal(await g.collect(),null);assert.deepEqual(JSON.parse(g.saved.get(key)),replacement);
});
test('cancellation binds the same exact search job and page',async()=>{
  const f=fixture([{active:false},(saved,control)=>{control.stop();return {task_id:receipt.task};},{requested:true},
    {...complete,examined:3,unexamined:9,cancelled:true}]);
  const result=await f.collect();
  assert.equal(result.cancelled,true);
  assert.deepEqual(f.calls,[pending,admission,['/api/duplicates/search-cancel',scope],status]);
});
test('count and elapsed bounds retain the original search receipt',async()=>{
  const running={...complete,status:'running'};
  const f=fixture([{active:false},{task_id:receipt.task},...Array(240).fill(running)]);
  await assert.rejects(f.collect(),/still running/);assert.equal(f.calls.length,242);
  assert.deepEqual(JSON.parse(f.saved.get(key)),receipt);
  f.replies.push(complete);assert.equal(await f.collect(),complete);assert.equal(f.saved.size,0);
  const slow=fixture([{active:false},{task_id:receipt.task},(saved,control)=>{control.time(240001);return running;}]);
  await assert.rejects(slow.collect(),/still running/);assert.deepEqual(slow.calls,[pending,admission,status]);
  assert.deepEqual(JSON.parse(slow.saved.get(key)),receipt);
});
