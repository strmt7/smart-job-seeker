const assert=require('node:assert/strict');
const fs=require('node:fs');
const vm=require('node:vm');
const test=require('node:test');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
const helpers=source.slice(source.indexOf('const listingInspectionKey='),source.indexOf('async function runCandidateBatch('));
const follow=source.slice(source.indexOf('function clearListingInspectionReference('),source.indexOf('let listingRecoveryRequest ='));
const recovery=source.slice(source.indexOf('let listingRecoveryRequest ='),source.indexOf('async function recoverSavedListingInspection('));
const request='b-0123456789abcdef0123456789abcdef',task='listing-inspection-'+request,key='waypoint-listing-inspection';
const url='https://example.invalid/role',context={engines:['fictional']};
const receipt={task,url,purpose:'standalone',savedJob:null,context};
function fixture(scenario,{saved=null,active=null}={}){
 const storage=new Map(saved?[[key,typeof saved==='string'?saved:JSON.stringify(saved)]]:[]),calls=[],notices=[];
 let now=0,reads=0,refreshes=0;
 const node=(tag,text='')=>({tag,text,children:[],actions:{},isConnected:true,append(...items){this.children.push(...items);},replaceChildren(...items){this.children=items;},addEventListener(name,fn){this.actions[name]=fn;}});
 const panel=node('div');
 const ctx={URL,performance:{now:()=>now},newDraftRequestId:()=>request,setTimeout:fn=>fn(),
  sessionStorage:{getItem:k=>storage.get(k)||null,setItem:(k,v)=>storage.set(k,v),removeItem:k=>storage.delete(k)},
  candidateBatch:null,element:node,document:{querySelector:()=>panel},openConfirmedSavedJob:async()=>{},
  refreshBatchWorkspace:async()=>{refreshes++;},notify:message=>notices.push(message),listingReviewOnlyMessage:()=> 'Manual review',inspectedListingDeadlineNotice:()=> '',
  async api(path,body){
   calls.push([path,JSON.parse(JSON.stringify(body))]);
   if(path.endsWith('/pending'))return active||{task_id:null};
   if(path.endsWith('/start')){
    assert.deepEqual(JSON.parse(storage.get(key)),receipt);
    if(scenario==='lost')throw Error('Connection lost');
    if(scenario==='empty')return {};
    if(scenario==='foreign')return {task_id:'other'};
    if(scenario==='refused')throw Object.assign(Error('Source not permitted'),{httpStatus:400});
    return {task_id:task};
   }
   assert.equal(path,'/api/listing-inspect/status');reads++;
   const result={task_id:task,requested_url:url,purpose:active?.purpose||'standalone',saved_job_id:null,status:'complete',saved:{id:'saved-role',existing:false}};
   if(scenario==='wrong')return {...result,purpose:'queue'};
   if(scenario==='malformed')return {...result,saved:null};
   if(scenario==='replaced')storage.set(key,JSON.stringify({...receipt,task:'listing-inspection-other'}));
   if(scenario==='running'&&reads<=240)return {...result,status:'running'};
   if(scenario==='elapsed'){now=240001;return {...result,status:'running'};}
   return result;
  }};
 const controls=vm.runInNewContext(helpers+'\n'+follow+'\n'+recovery+'\n({runStandaloneListingInspection,offerListingRecovery})',ctx);
 function find(text,from=panel){if(from.text===text)return from;for(const child of from.children){const found=find(text,child);if(found)return found;}}
 return {...controls,calls,storage,notices,find,ctx,get refreshes(){return refreshes;}};
}
test('uncertain standalone starts follow the exact preallocated URL and attribution',async()=>{
 for(const scenario of ['lost','empty','foreign']){
  const f=fixture(scenario),result=await f.runStandaloneListingInspection('https://EXAMPLE.invalid:443/role',{context});
  assert.equal(result.inspection_task_id,task);assert.equal(f.storage.size,0);assert.equal(f.refreshes,1);
  assert.deepEqual(f.calls,[['/api/listing-inspect/start',{url,purpose:'standalone',saved_job_id:null,search_context:context,request_id:request}],
   ['/api/listing-inspect/status',{task_id:task,requested_url:url,purpose:'standalone',saved_job_id:null}]]);
 }
});
test('wrong or incomplete status preserves the original receipt and a known refusal clears it',async()=>{
 for(const scenario of ['wrong','malformed']){
  const f=fixture(scenario);await assert.rejects(f.runStandaloneListingInspection(url,{context}),/did not match|incomplete/);
  assert.deepEqual(JSON.parse(f.storage.get(key)),receipt);assert.equal(f.refreshes,0);
 }
 const f=fixture('refused');await assert.rejects(f.runStandaloneListingInspection(url,{context}),/Source not permitted/);assert.equal(f.storage.size,0);assert.equal(f.calls.length,1);
});
test('same URL with different attribution or caller cannot replace an existing receipt',async()=>{
 for(const choices of [{context:{engines:['other']}},{purpose:'reinspection',savedJob:'job',context}]){
  const f=fixture('normal',{saved:receipt});await assert.rejects(f.runStandaloneListingInspection(url,choices),/Recover the original/);
  assert.deepEqual(JSON.parse(f.storage.get(key)),receipt);assert.equal(f.calls.length,0);
 }
});
test('a replacement pointer cannot be retired or receive the original result',async()=>{
 const f=fixture('replaced');await assert.rejects(f.runStandaloneListingInspection(url,{context}),/destination changed/);
 assert.equal(JSON.parse(f.storage.get(key)).task,'listing-inspection-other');assert.equal(f.refreshes,0);
});
test('bounded collection returns control and retries the same original scope',async()=>{
 const f=fixture('running');await assert.rejects(f.runStandaloneListingInspection(url,{context}),/still running/);
 assert.equal(f.calls.length,241);assert.deepEqual(JSON.parse(f.storage.get(key)),receipt);
 await f.runStandaloneListingInspection(url,{context});assert.equal(f.calls.length,242);assert.equal(f.storage.size,0);
 const elapsed=fixture('elapsed');await assert.rejects(elapsed.runStandaloneListingInspection(url,{context}),/still running/);
 assert.equal(elapsed.calls.length,2);assert.deepEqual(JSON.parse(elapsed.storage.get(key)),receipt);
});
test('explicit queued recovery preserves the earlier standalone pointer and never offers discard',async()=>{
 const earlier={...receipt,task:'listing-inspection-earlier'};
 const active={task_id:task,requested_url:url,url,purpose:'queue',saved_job_id:null};
 const f=fixture('normal',{saved:earlier,active});await f.offerListingRecovery();
 assert.ok(f.find('Recover previous inspection result'));assert.ok(f.find('Recover earlier queued inspection'));
 assert.equal(f.find('Discard finished inspection'),undefined);
 await f.find('Recover earlier queued inspection').actions.click();
 assert.deepEqual(f.calls[1][1],{task_id:task,requested_url:url,purpose:'queue',saved_job_id:null});
 assert.deepEqual(JSON.parse(f.storage.get(key)),earlier);assert.equal(f.refreshes,1);
 assert.equal(f.calls.length,2);
 const owned=fixture('normal',{active});owned.ctx.candidateBatch={phase:'listing',task};
 await owned.offerListingRecovery();assert.equal(owned.find('Recover earlier queued inspection'),undefined);
 assert.equal(owned.calls.length,1);
});
