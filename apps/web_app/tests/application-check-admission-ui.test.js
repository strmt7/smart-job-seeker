const assert=require('node:assert/strict');
const fs=require('node:fs');
const vm=require('node:vm');
const test=require('node:test');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
const code=source.slice(source.indexOf('function pendingApplicationCheck()'),source.indexOf('function element(',source.indexOf('function pendingApplicationCheck()')));
const request='b-0123456789abcdef0123456789abcdef',task='application-check-'+request,key='waypoint-application-check';
const receipt={task,job:'job',sourceRoute:true,allowExternal:false,queued:false};
const choices={sourceRoute:true};
function fixture(scenario,{saved=null,active={task_id:null}}={}){
 const storage=new Map(saved?[[key,JSON.stringify(saved)]]:[]),calls=[],checks=new Map();
 let time=0,reads=0,refreshed=0;
 const context={applicationCheckFollowing:false,candidateBatch:null,applicationChecks:checks,
  newDraftRequestId:()=>request,performance:{now:()=>time},setTimeout:resolve=>resolve(),refresh:async()=>{refreshed++;},
  sessionStorage:{getItem:k=>storage.get(k)||null,setItem:(k,v)=>storage.set(k,v),removeItem:k=>storage.delete(k)},
  async api(path,body){
   calls.push([path,JSON.parse(JSON.stringify(body))]);
   if(path.endsWith('/pending'))return active;
   if(path.endsWith('/start')){
    assert.deepEqual(JSON.parse(storage.get(key)),receipt);
    if(scenario==='lost')throw Error('Connection lost');
    if(scenario==='empty')return {};
    if(scenario==='foreign')return {task_id:'foreign'};
    if(scenario==='refused')throw Object.assign(Error('Job not found'),{httpStatus:400});
    return {task_id:task};
   }
   assert.equal(path,'/api/application-check/status');
   reads++;
   const result={task_id:task,job_id:'job',source_route:true,allow_external:false,queued:scenario==='orphan',status:'complete',
    result:'Manual review',checked_url:'https://example.invalid/role/application',current:true,listing_url:'https://example.invalid/role',
    listing_identity:{id:'job',canonical_url:'https://example.invalid/role'},listing_revision:'a'.repeat(64)};
   if(scenario==='wrong')return {...result,queued:true};
   if(scenario==='wrong-stale')return {...result,job_id:'other',current:false,listing_identity:null};
   if(scenario==='malformed')return {...result,checked_url:null};
   if(scenario==='replaced')storage.set(key,JSON.stringify({...receipt,task:'application-check-other'}));
   if(scenario==='running'&&reads<=240)return {...result,status:'running'};
   if(scenario==='elapsed'){time=240001;return {...result,status:'running'};}
   return result;
  }};
 const controls=vm.runInNewContext(code+';({runStandaloneApplicationCheck,recoverPendingApplicationCheck,recoverUnclaimedApplicationCheck})',context);
 return {...controls,calls,checks,storage,context,get refreshed(){return refreshed;}};
}
test('standalone lost, empty and unrelated acknowledgements follow the same preallocated route',async()=>{
 for(const scenario of ['lost','empty','foreign']){
  const f=fixture(scenario);await f.runStandaloneApplicationCheck('job',choices);
  assert.deepEqual(f.calls.map(([path])=>path),['/api/application-check/start','/api/application-check/status']);
  assert.deepEqual(f.calls[0][1],{id:'job',source_application:true,allow_external:false,queued:false,request_id:request});
  assert.deepEqual(f.calls[1][1],{task_id:task,job_id:'job',source_application:true,allow_external:false,queued:false});
  assert.equal(f.checks.get('job').sourceRoute,true);assert.equal(f.storage.size,0);assert.equal(f.refreshed,1);
 }
});
test('foreign, stale-foreign or malformed terminal results retain the exact original receipt',async()=>{
 for(const scenario of ['wrong','wrong-stale','malformed']){
  const f=fixture(scenario);await assert.rejects(f.runStandaloneApplicationCheck('job',choices),/did not match|incomplete/);
  assert.deepEqual(JSON.parse(f.storage.get(key)),receipt);assert.equal(f.checks.size,0);
 }
 const refused=fixture('refused');await assert.rejects(refused.runStandaloneApplicationCheck('job',choices),/Job not found/);
 assert.equal(refused.storage.size,0);assert.equal(refused.calls.length,1);
});
test('replacement receipt cannot be retired or receive the old result',async()=>{
 const f=fixture('replaced');await f.runStandaloneApplicationCheck('job',choices);
 assert.equal(JSON.parse(f.storage.get(key)).task,'application-check-other');assert.equal(f.checks.size,0);assert.equal(f.refreshed,0);
});
test('running receipt returns control at the read or monotonic deadline and retries the same task',async()=>{
 const f=fixture('running');await assert.rejects(f.runStandaloneApplicationCheck('job',choices),/still running/);
 assert.equal(f.calls.length,241);assert.deepEqual(JSON.parse(f.storage.get(key)),receipt);
 await f.runStandaloneApplicationCheck('job',choices);assert.equal(f.calls.length,242);assert.equal(f.storage.size,0);assert.equal(f.checks.size,1);
 const elapsed=fixture('elapsed');await assert.rejects(elapsed.runStandaloneApplicationCheck('job',choices),/still running/);assert.equal(elapsed.calls.length,2);assert.deepEqual(JSON.parse(elapsed.storage.get(key)),receipt);
});
test('startup recovers the saved receipt rather than a different pending check and never adopts queued work',async()=>{
 const active={task_id:task,job_id:'job',source_route:true,allow_external:false,queued:true};
 const queued=fixture('normal',{active});assert.equal(await queued.recoverPendingApplicationCheck(),false);assert.equal(queued.calls.length,1);
 const saved=fixture('normal',{saved:receipt,active});assert.equal(await saved.recoverPendingApplicationCheck(),true);assert.equal(saved.calls.length,1);assert.equal(saved.calls[0][0],'/api/application-check/status');
 const wrongRoute=fixture('normal',{saved:{...receipt,sourceRoute:false}});
 await assert.rejects(wrongRoute.runStandaloneApplicationCheck('job',choices),/original listing check/);assert.equal(wrongRoute.calls.length,0);
});
const queueSource=source.slice(source.indexOf('async function runCandidateBatch()'),source.indexOf("\ndocument.querySelector('#candidate-batch-start')"));
test('queued application checks persist their receipt before admission and never recover a same-job standalone check',async()=>{
 const batch={items:[{url:'https://example.invalid/role',title:'Role'}],index:0,phase:'check',task:null,job:'job',events:[],stop:false,verify:true,allow_external:true};
 const checks=new Map(),calls=[],nodes=new Map();let saved,malformed=true;
 const node=()=>({textContent:'',replaceChildren(){},append(){},setAttribute(){},addEventListener(){}});
 const context={candidateBatch:batch,candidateBatchRunning:false,applicationChecks:checks,applicationCheckFollowing:false,selectedCandidates:new Map(),
  newDraftRequestId:()=>request,performance:{now:()=>0},setTimeout:fn=>fn(),element:node,renderCandidateBatch(){},updateCandidateSelection(){},refreshBatchWorkspace:async()=>{},
  document:{querySelector:selector=>{if(!nodes.has(selector))nodes.set(selector,node());return nodes.get(selector);}},
  async api(path,body){
   calls.push([path,JSON.parse(JSON.stringify(body))]);
   if(path.endsWith('/start')){
    assert.equal(saved.task,task);assert.deepEqual(saved.checkReceipt,{task,job:'job',sourceRoute:false,allowExternal:true,queued:true});
    throw Error('Connection lost');
   }
   assert.equal(path,'/api/application-check/status');
   assert.deepEqual(JSON.parse(JSON.stringify(body)),{task_id:task,job_id:'job',source_application:false,allow_external:true,queued:true});
   return {task_id:task,job_id:'job',source_route:false,allow_external:true,queued:!malformed,status:'complete',result:'Review',checked_url:'https://example.invalid/role',current:false};
  }
 };
 // Save through the exact context, not its VM global binding's receiver.
 context.saveCandidateBatch=()=>{saved=JSON.parse(JSON.stringify(context.candidateBatch));};
 const run=vm.runInNewContext(code+'\n'+queueSource+'\nrunCandidateBatch',context);
 await run();assert.equal(context.candidateBatch.index,0);assert.equal(context.candidateBatch.task,task);assert.equal(checks.size,0);
 assert.match(nodes.get('#candidate-batch-status').textContent,/did not match/);
 malformed=false;await run();assert.equal(context.candidateBatch,null);assert.equal(checks.size,1);
 assert.deepEqual(calls.map(([path])=>path),['/api/application-check/start','/api/application-check/status','/api/application-check/status']);
});

test('a queued check without a local queue requires an explicit exact recovery action',async()=>{
 const active={task_id:task,job_id:'job',source_route:true,allow_external:false,queued:true};
 const f=fixture('orphan',{active});
 assert.equal(await f.recoverPendingApplicationCheck(),false);
 assert.equal(f.calls.length,1);assert.equal(f.storage.size,0);assert.equal(f.checks.size,0);
 const queued={...receipt,queued:true};
 await assert.rejects(f.recoverUnclaimedApplicationCheck({...queued,task:'other'}),/earlier queued application check changed/);
 await f.recoverUnclaimedApplicationCheck(queued);
 assert.deepEqual(f.calls[1][1],{task_id:task,job_id:'job',source_application:true,allow_external:false,queued:true});
 assert.equal(f.checks.size,1);assert.equal(f.storage.size,0);assert.equal(f.calls.length,2);
 await assert.rejects(f.recoverUnclaimedApplicationCheck(queued),/earlier queued application check changed/);
});
