const assert=require('node:assert/strict');
const fs=require('node:fs');
const vm=require('node:vm');
const test=require('node:test');
const nodeCrypto=require('node:crypto');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
const retryStart=source.indexOf('function appendSearchTaskRetry(');
const code=source.slice(retryStart,source.indexOf('\n/**',retryStart))+'\n'+source.slice(source.indexOf('function validQuickSearchPause('),source.indexOf('async function followWebSearch('))+'\n'+source.slice(source.indexOf('let webBatchStorageWarning=false;'),source.indexOf('function saveCandidateBatch('));
const key='waypoint-web-search-batch',request='b-0123456789abcdef0123456789abcdef',task='web-batch-'+request;
const provider='https://freeserp.ai/',queries=['first role','second role'],pages=2;
const pairs=[[queries[0],1],[queries[1],1],[queries[0],2],[queries[1],2]];
const digest=nodeCrypto.createHash('sha256').update(JSON.stringify(['waypoint-web-batch-v1',provider,pairs,true,null,null]),'utf8').digest('hex');
const receipt={task,digest},scope={task_id:task,request_digest:digest};
const first={query:'first role',page:1,data:{results:[]}},second={query:'second role',page:1,error:'Fixture failure',data:null};
const pause={http_status:429,retry_at:Math.floor(Date.now()/1000)+60,from_retry_after:true};
async function fixture(scenario,{saved=null,pending={active:false},storageDenied=false}={}){
 const storage=new Map(saved?[[key,JSON.stringify({...saved,groups:[]})]]:[]),calls=[],renders=[],notices=[];
 let mode=scenario,reads=0,time=0,release;
 const button={disabled:false,focus(){}};
 const form={elements:{queries:{value:queries.join('\n')},pages:{value:String(pages)}},querySelector:()=>button,addEventListener(_event,fn){this.submit=fn;}};
 const stop={hidden:true,addEventListener(_event,fn){this.click=fn;}};
 const status={text:'',children:[],get textContent(){return this.text;},set textContent(value){this.text=value;this.children=[];},replaceChildren(...items){this.children=items;},append(...items){this.children.push(...items);},querySelector(){return this.children.find(node=>node.tag==='button');}};
 const ctx={URL,TextEncoder,crypto:nodeCrypto.webcrypto,performance:{now:()=>time},newDraftRequestId:()=>request,
  webBatchRunning:false,webBatchReceipt:null,webBatchPage:0,webBatchRetryGeneration:0,
  searchPlanBinding:()=>null,setTimeout:fn=>fn(),notify:message=>notices.push(message),
  document:{querySelector:selector=>selector==='#web-search-batch'?form:selector==='#web-search-batch-cancel'?stop:selector==='#web-search-batch-status'?status:selector.includes('button')?button:{elements:{provider:{value:provider},prefer_fresh:{checked:true}}}},
  sessionStorage:{getItem:k=>{if(storageDenied)throw Error('denied');return storage.get(k)||null;},setItem:(k,v)=>{if(storageDenied)throw Error('denied');storage.set(k,v);},removeItem:k=>storage.delete(k)},
  element:(tag,text)=>({tag,text,addEventListener(_event,fn){this.click=fn;},focus(){}}),
  renderWebBatch:batch=>renders.push(JSON.parse(JSON.stringify(batch))),webBatchSummary:result=>result.recovered_partial?'Interrupted saved history':result.status,
  async api(path,body){
   calls.push([path,JSON.parse(JSON.stringify(body))]);
   if(path.endsWith('/batch-pending'))return pending;
   if(path.endsWith('/batch-start')){
    if(!storageDenied)assert.deepEqual(JSON.parse(storage.get(key)),{...receipt,groups:[]});
    assert.equal(body.request_digest,digest);
    if(mode==='lost'||mode==='deferred-lost')throw Error('Connection lost');
    if(mode==='empty')return {};
    if(mode==='foreign')return {task_id:'foreign',request_digest:'f'.repeat(64)};
    if(mode==='deferred')return {...scope,status:'deferred',provider_pause:pause};
    return {...scope,status:'started',checkpoint_saved:true};
   }
   if(path.endsWith('/batch-cancel'))return {ok:true};
   assert.equal(path,'/api/web-search/batch-status');assert.equal(body.task_id,task);assert.equal(body.request_digest,digest);
   reads++;
   const complete={...scope,status:'complete',processed:2,total:4,history:[first,second],prior_history:[]};
   if(mode==='cancel'){
    await new Promise(resolve=>{release=resolve;});
    return {...complete,cancelled:true,processed:0,history:[]};
   }
   if(mode==='wrong')return {...scope,request_digest:'f'.repeat(64),status:'running',processed:1,total:4,...first};
   if(mode==='malformed')return {...scope,status:'running',processed:1,total:4,query:first.query,page:1};
   if(mode==='wrong-order'&&body.acknowledged===1)return {...complete,history:[{...first,query:'wrong role'},second]};
   if(mode==='running'&&reads<=240)return {...scope,status:'running',processed:0,total:4};
   if(mode==='elapsed'){time=240001;return {...scope,status:'running',processed:0,total:4};}
   if(mode==='deferred-lost')return {...scope,status:'deferred',provider_pause:pause};
   if(mode==='restart')return {...scope,status:'failed',processed:1,total:4,history:[first],prior_history:[second],recovered_partial:true};
   if(body.acknowledged===0&&mode!=='running')return {...scope,status:'running',processed:1,total:4,...first};
   return complete;
  }};
 const controls=vm.runInNewContext(code+'\n({webBatchRequestDigest})',ctx);
 await new Promise(resolve=>setImmediate(resolve));
 return {storage,calls,renders,notices,status,stop,button,controls,submit:()=>form.submit({preventDefault(){},currentTarget:form}),setMode:value=>{mode=value;},release:()=>release?.()};
}
test('ordered mixed-language request digest agrees with the Rust fixture',async()=>{
 const f=await fixture('normal');
 const actual=await f.controls.webBatchRequestDigest({provider:'https://freeserp.ai/',pairs:[['Μηχανικός "υλικών"',1],['مهندس بيانات 😀',2],['R&D \\ engineer',1]],preferFresh:true,retrySource:'earlier-search',planDigest:'a'.repeat(64)});
 assert.equal(actual,'2abc39e3cd7610d8167d9e352ae6923f61ebf6f07fde0c46c66df4b1072ff62c');
});
test('ambiguous start acknowledgements collect exact digest and unchanged page acknowledgements',async()=>{
 for(const scenario of ['lost','empty','foreign']){
  const f=await fixture(scenario);await f.submit();
  assert.deepEqual(f.calls.filter(([path])=>path.endsWith('/batch-status')).map(([,body])=>body),[{...scope,acknowledged:0},{...scope,acknowledged:1}]);
  assert.equal(f.calls.filter(([path])=>path.endsWith('/batch-start')).length,1);
  assert.equal(f.storage.size,0);assert.equal(f.renders.at(-1).groups.length,2);
 }
});
test('wrong or incomplete status and changed history order do not acknowledge a page',async()=>{
 for(const scenario of ['wrong','malformed','wrong-order']){
  const f=await fixture(scenario);await f.submit();
  assert.deepEqual(JSON.parse(f.storage.get(key)),{...receipt,groups:[]});
  const retry=f.status.children.find(node=>node.text==='Resume search progress');assert.ok(retry);
  const before=f.calls.filter(([path])=>path.endsWith('/batch-status')).at(-1)[1].acknowledged;
  f.setMode('normal');await retry.click();
  assert.equal(f.calls.filter(([path])=>path.endsWith('/batch-status')).findIndex(([,body])=>body.acknowledged===before)>=0,true);
  assert.equal(f.calls.filter(([path])=>path.endsWith('/batch-start')).length,1);assert.equal(f.storage.size,0);
 }
});
test('bounded running and elapsed status preserve the exact original digest for retry',async()=>{
 const f=await fixture('running');await f.submit();
 assert.equal(f.calls.filter(([path])=>path.endsWith('/batch-status')).length,240);assert.ok(f.storage.has(key));
 await f.status.children.find(node=>node.text==='Resume search progress').click();
 assert.equal(f.calls.filter(([path])=>path.endsWith('/batch-status')).length,241);assert.equal(f.storage.size,0);
 const elapsed=await fixture('elapsed');await elapsed.submit();assert.equal(elapsed.calls.filter(([path])=>path.endsWith('/batch-status')).length,1);assert.ok(elapsed.storage.has(key));
});
test('deferral and lost deferral do not erase the previous actual result',async()=>{
 const prior={active:false,last:{task_id:'earlier',result:{status:'complete',history:[first],prior_history:[]}}};
 for(const scenario of ['deferred','deferred-lost']){
  const f=await fixture(scenario,{pending:prior});assert.equal(f.renders.at(-1).task,'earlier');
  await f.submit();assert.match(f.status.textContent,/rate limiting/);assert.equal(f.renders.at(-1).task,'earlier');
  assert.equal(f.storage.size,0);assert.equal(f.calls.filter(([path])=>path.endsWith('/batch-status')).length,scenario==='deferred-lost'?1:0);
 }
});
test('restart reuses exact pending pages and partial history without a new start',async()=>{
 const f=await fixture('restart',{saved:receipt,pending:{active:true,...scope,history:[first],prior_history:[second]}});
 assert.deepEqual(f.calls.filter(([path])=>path.endsWith('/batch-status')),[['/api/web-search/batch-status',{...scope,acknowledged:1}]]);
 assert.equal(f.renders.at(-1).recovery.recovered_partial,true);assert.equal(f.renders.at(-1).priorGroups[0].query,second.query);assert.equal(f.storage.size,0);
 assert.ok(!f.calls.some(([path])=>path.endsWith('/batch-start')));
 const unrelated=await fixture('restart',{saved:receipt,pending:{active:true,task_id:'unrelated',request_digest:'f'.repeat(64),history:[second]}});
 assert.equal(unrelated.calls.find(([path])=>path.endsWith('/batch-status'))[1].acknowledged,0);
});
test('cancellation uses runtime exact digest even when browser storage is unavailable',async()=>{
 const f=await fixture('cancel',{storageDenied:true}),operation=f.submit();
 while(!f.calls.some(([path])=>path.endsWith('/batch-status')))await new Promise(resolve=>setImmediate(resolve));
 await f.stop.click();
 assert.deepEqual(f.calls.find(([path])=>path.endsWith('/batch-cancel'))[1],scope);
 f.release();await operation;assert.equal(f.stop.hidden,true);
});
