const assert=require('node:assert/strict');
const fs=require('node:fs');
const vm=require('node:vm');
const test=require('node:test');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
const code=source.slice(source.indexOf('function appendSearchTaskRetry('),source.indexOf('\n/**',source.indexOf('function appendSearchTaskRetry(')))+'\n'+source.slice(source.indexOf('let webSearchFollowing='),source.indexOf('let webBatchRunning='));
const key='waypoint-web-search',request='b-0123456789abcdef0123456789abcdef',task='web-search-'+request;
const provider='https://example.invalid/provider',query='fictional role',plan='a'.repeat(64);
const receipt={task,provider,query,preferFresh:true,planDigest:plan,settled:false};
const pause={http_status:429,retry_at:Math.floor(Date.now()/1000)+60,from_retry_after:true};
function scope(r){return {task_id:r.task,provider:r.provider,query:r.query,prefer_fresh:r.preferFresh,plan_digest:r.planDigest};}
const older={...receipt,task:'web-search-older',query:'earlier role',settled:true};
async function fixture(scenario,{saved=null,pending={task_id:null}}={}){
 const storage=new Map(saved?[[key,JSON.stringify(saved)]]:[]),calls=[],rows=[];
 let time=0,reads=0,mode=scenario;
 const button={disabled:false,focus(){}},form={elements:{provider:{value:'https://EXAMPLE.invalid:443/provider'},query:{value:' fictional role '},prefer_fresh:{checked:true}},querySelector:()=>button,addEventListener(_event,fn){this.submit=fn;}};
 const panel={replaceChildren(...items){rows.splice(0,rows.length,...items);},append(...items){rows.push(...items);}};
 const context={URL,performance:{now:()=>time},newDraftRequestId:()=>request,searchPlanBinding:()=>plan,
  setTimeout:fn=>fn(),document:{querySelector:selector=>selector==='#web-search'?form:selector==='#web-search button[type=submit]'?button:panel},
  sessionStorage:{getItem:k=>storage.get(k)||null,setItem:(k,v)=>storage.set(k,v),removeItem:k=>storage.delete(k)},
  element:(tag,text)=>({tag,text,children:[],append(...items){this.children.push(...items);},addEventListener(_event,fn){this.click=fn;},focus(){}}),
  webCandidate:item=>({text:item.title}),searchCoverage:()=> 'fictional coverage',notify(){},
  async api(path,body){
   calls.push([path,JSON.parse(JSON.stringify(body))]);
   if(path.endsWith('/pending'))return pending;
   if(path.endsWith('/start')){
    const current=JSON.parse(storage.get(key));assert.equal(current.task,task);assert.equal(current.query,query);
    if(mode==='lost'||mode==='deferred-lost')throw Error('Connection lost');
    if(mode==='empty')return {};
    if(mode==='foreign')return {task_id:'other'};
    if(mode==='refused')throw Object.assign(Error('Plan changed'),{httpStatus:400});
    if(mode==='deferred')return {...scope(receipt),status:'deferred',provider_pause:pause};
    return {...scope(receipt),status:'started'};
   }
   assert.equal(path,'/api/web-search/status');
   if(body.task_id===older.task)return {...scope(older),status:'complete',data:{results:[{title:'Earlier fictional result'}]}};
   reads++;
   const result={...scope(receipt),status:'complete',data:{results:[{title:'Exact fictional result'}]}};
   if(mode==='wrong')return {...result,query:'other role'};
   if(mode==='malformed')return {...result,data:{}};
   if(mode==='replaced'||mode==='replaced-error')storage.set(key,JSON.stringify({...receipt,task:'web-search-replacement'}));
   if(mode==='replaced-error')throw Object.assign(Error('Web search not found'),{httpStatus:400});
   if(mode==='running'&&reads<=240)return {...result,status:'running'};
   if(mode==='elapsed'){time=240001;return {...result,status:'running'};}
   if(mode==='deferred-lost')return {...scope(receipt),status:'deferred',provider_pause:pause};
   if(mode==='missing')throw Object.assign(Error('Web search not found'),{httpStatus:400});
   return result;
  }
 };
 vm.runInNewContext(code,context);
 await new Promise(resolve=>setImmediate(resolve));
 return {storage,calls,rows,button,form,submit:()=>form.submit({preventDefault(){},currentTarget:form}),setMode:value=>{mode=value;}};
}
test('lost, empty and foreign acknowledgements collect one exact original request',async()=>{
 for(const scenario of ['lost','empty','foreign']){
  const f=await fixture(scenario);await f.submit();
  assert.deepEqual(f.calls.slice(1),[['/api/web-search/start',{provider,query,prefer_fresh:true,plan_digest:plan,request_id:request}],['/api/web-search/status',scope(receipt)]]);
  assert.ok(f.rows.some(row=>row.text==='Exact fictional result'));
  assert.equal(JSON.parse(f.storage.get(key)).settled,true);assert.equal(f.button.disabled,false);
 }
});
test('malformed or wrong scope preserves receipt and a changed query cannot replace it',async()=>{
 for(const scenario of ['wrong','malformed']){
  const f=await fixture(scenario);await f.submit();
  const stored=JSON.parse(f.storage.get(key));assert.deepEqual(stored,receipt);
  assert.ok(f.rows.some(row=>row.text==='Recover search results'));
  f.form.elements.query.value='other role';await f.submit();
  assert.equal(f.calls.filter(([path])=>path.endsWith('/start')).length,1);
  assert.deepEqual(JSON.parse(f.storage.get(key)),receipt);
  f.setMode('normal');await f.rows.find(row=>row.text==='Recover search results').click();
  assert.ok(f.rows.some(row=>row.text==='Exact fictional result'));
 }
});
test('known refusal and both exact deferred paths restore a prior settled receipt',async()=>{
 for(const scenario of ['refused','deferred','deferred-lost','missing']){
  const f=await fixture(scenario,{saved:older});await f.submit();
  assert.deepEqual(JSON.parse(f.storage.get(key)),older);
  assert.equal(f.calls.filter(([path])=>path.endsWith('/start')).length,1);
  assert.equal(f.calls.filter(([path,body])=>path.endsWith('/status')&&body.task_id===task).length,['deferred-lost','missing'].includes(scenario)?1:0);
  assert.ok(f.rows.some(row=>row.text.includes(scenario==='refused'?'Plan changed':scenario==='missing'?'not found':'rate limiting')));
 }
});
test('running status returns control after bounded reads and retries the same task',async()=>{
 const f=await fixture('running');await f.submit();assert.equal(f.calls.length,242);
 assert.deepEqual(JSON.parse(f.storage.get(key)),receipt);
 await f.rows.find(row=>row.text==='Recover search results').click();
 assert.equal(f.calls.length,243);assert.equal(JSON.parse(f.storage.get(key)).settled,true);
 const elapsed=await fixture('elapsed');await elapsed.submit();assert.equal(elapsed.calls.length,3);assert.deepEqual(JSON.parse(elapsed.storage.get(key)),receipt);
});
test('saved earlier result takes precedence over an unrelated pending lookup',async()=>{
 const f=await fixture('normal',{saved:older,pending:scope(receipt)});
 assert.deepEqual(f.calls,[['/api/web-search/status',scope(older)]]);
 assert.ok(f.rows.some(row=>row.text==='Earlier fictional result'));
 assert.deepEqual(JSON.parse(f.storage.get(key)),older);
});
test('a replacement receipt cannot receive the previous search results',async()=>{
 for(const scenario of ['replaced','replaced-error']){
  const f=await fixture(scenario);await f.submit();
  assert.equal(JSON.parse(f.storage.get(key)).task,'web-search-replacement');
  assert.ok(!f.rows.some(row=>row.text==='Exact fictional result'||row.text==='Web search not found'));
 }
});
