const assert=require('node:assert/strict');
const fs=require('node:fs');
const vm=require('node:vm');
const test=require('node:test');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
const start=source.indexOf("const documentReviewKey='waypoint-document-review'"),end=source.indexOf('\nrestoreDocumentReview();',start);
const code=source.slice(start,end)+'\n;({documentReviewControl,currentDocumentReview,restoreDocumentReview})';
const key='waypoint-document-review',nonce='b-'+'1'.repeat(32),task='document-review-'+nonce,doc='fictional-document',name='Fictional.txt',sha='a'.repeat(64);
const scope={task_id:task,document_id:doc,document_sha256:sha};
const receipt={task,doc,name};
const clone=value=>JSON.parse(JSON.stringify(value));
function node(tag,textContent=''){return {tag,textContent,children:[],handlers:{},isConnected:true,disabled:false,append(...items){for(const item of items){this.children.push(item);item.parent=this;}},replaceChildren(...items){this.children=[];this.append(...items);},setAttribute(key,value){(this.attributes??={})[key]=value;},addEventListener(key,fn){this.handlers[key]=fn;},after(item){const i=this.parent.children.indexOf(this);this.parent.children.splice(i+1,0,item);item.parent=this.parent;},remove(){if(this.parent)this.parent.children=this.parent.children.filter(item=>item!==this);},querySelectorAll(tag){return this.children.flatMap(child=>[...(child.tag===tag?[child]:[]),...(child.querySelectorAll?.(tag)||[])]);}};}
const walk=root=>[root,...root.children.flatMap(item=>item?.children?walk(item):[])];
function fixture(scenario,{saved=null,storageDenied=false}={}){
 let mode=scenario,time=0,reads=0,visible=true,release;
 const storage=new Map(saved?[[key,JSON.stringify(saved)]]:[]),calls=[],notices=[],startup=node('section');
 const progress={total_bytes:26,presented_bytes:20,attempted_sections:2,failed_sections:1};
 const complete={...scope,...progress,status:'complete',excerpts:['Fictional qualification'],limited_sections:0,omitted_excerpts:0,rejected_excerpts:0,truncated:true,coverage:null};
 const context={performance:{now:()=>time},newDraftRequestId:()=>nonce,setTimeout:fn=>fn(),documentReviewGeneration:0,
  element:(tag,text)=>node(tag,text),document:{createElement:node,createTextNode:text=>({textContent:text}),querySelector:()=>startup},
  documentExtractionCoverageNotice:()=>null,refresh:async()=>{},notify:message=>notices.push(message),
  sessionStorage:{getItem:k=>{if(storageDenied)throw Error('denied');return storage.get(k);},setItem:(k,v)=>{if(storageDenied)throw Error('denied');storage.set(k,v);},removeItem:k=>storage.delete(k)},
  async api(path,body){
   calls.push({path,body:clone(body)});
   if(path==='/api/documents/suggest'){
    assert.deepEqual(clone(body),{id:doc,request_id:nonce});
    if(!storageDenied)assert.deepEqual(JSON.parse(storage.get(key)),receipt);
    if(mode==='lost')throw Error('Connection lost');
    if(mode==='empty')return {};
    if(mode==='foreign')return {...scope,task_id:'foreign',document_id:'other'};
    if(mode==='refused')throw Object.assign(Error('Known refusal'),{httpStatus:400});
    return scope;
   }
   if(path==='/api/facts')return {ok:true};
   if(saved?.task==='legacy-task')assert.deepEqual(clone(body),{task_id:'legacy-task'});
   else assert.deepEqual(clone(body),{task_id:task,document_id:doc});
   if(path.endsWith('-cancel'))return {...scope,status:'stopping'};
   reads++;
   if(mode==='wrong')return {...complete,document_id:'other'};
   if(mode==='wrong-source')return {...complete,document_sha256:'f'.repeat(64)};
   if(mode==='malformed')return {...complete,presented_bytes:27};
   if(mode==='running'&&reads<=240)return {...scope,...progress,status:'running'};
   if(mode==='elapsed'){time=240001;return {...scope,...progress,status:'running'};}
   if(mode==='detached')visible=false;
   if(mode==='cancel')await new Promise(resolve=>{release=resolve;});
   if(mode==='cancel')return {...scope,status:'cancelled'};
   return complete;
  }};
 const controls=vm.runInNewContext(code,context);
 const box=controls.documentReviewControl({document:{id:doc,name},isVisible:()=>visible});
 const find=(text,root=box)=>walk(root).find(el=>el.textContent===text);
 return {controls,box,storage,calls,notices,startup,find,submit:()=>find('Suggest qualifications with local model').handlers.click(),retry:()=>find('Retry document review').handlers.click(),setMode:value=>{mode=value;},show:()=>{visible=true;},hide:()=>{visible=false;},release:()=>release?.()};
}
const reads=f=>f.calls.filter(call=>call.path.endsWith('-status'));
const starts=f=>f.calls.filter(call=>call.path==='/api/documents/suggest');
test('uncertain document review start recovers one exact source and never saves a qualification automatically',async()=>{
 for(const scenario of ['lost','empty','foreign']){
  const f=fixture(scenario);await f.submit();
  assert.equal(starts(f).length,1);assert.equal(reads(f).length,1);assert.equal(f.storage.size,0);
  assert.ok(f.find('Add selected qualifications'));assert.ok(!f.calls.some(call=>call.path==='/api/facts'));
 }
});
test('wrong document, changed source or malformed progress preserves exact receipt for explicit retry',async()=>{
 for(const scenario of ['wrong','wrong-source','malformed']){
  const f=fixture(scenario);await f.submit();
  assert.deepEqual(JSON.parse(f.storage.get(key)),{...receipt,sha256:sha});assert.equal(f.find('Add selected qualifications'),undefined);
  f.setMode('normal');await f.retry();assert.equal(starts(f).length,1);assert.equal(reads(f).length,2);assert.equal(f.storage.size,0);
 }
 const refused=fixture('refused');await refused.submit();assert.equal(refused.storage.size,0);assert.equal(reads(refused).length,0);
});
test('bounded collection preserves progress and deferred receipt, and explicit retry does not restart',async()=>{
 const f=fixture('running');await f.submit();assert.equal(reads(f).length,240);assert.ok(f.storage.has(key));
 assert.ok(f.box.children.some(el=>el.attributes?.role==='status'&&/still running/.test(el.textContent)));
 await f.retry();assert.equal(reads(f).length,241);assert.equal(starts(f).length,1);assert.equal(f.storage.size,0);
 const elapsed=fixture('elapsed');await elapsed.submit();assert.equal(reads(elapsed).length,1);assert.ok(elapsed.storage.has(key));
});
test('a replaced document view cannot render or retire late results',async()=>{
 const f=fixture('detached');await f.submit();assert.ok(f.storage.has(key));assert.equal(f.find('Add selected qualifications'),undefined);
 f.show();f.setMode('normal');await f.retry();assert.equal(starts(f).length,1);assert.equal(f.storage.size,0);assert.ok(f.find('Add selected qualifications'));
});
test('startup offers explicit exact recovery without a new model call or task-only substitution',async()=>{
 for(const saved of [{...receipt,sha256:sha},{task:'legacy-task',name:'Older document'}]){
  const f=fixture('normal',{saved});f.controls.restoreDocumentReview();assert.equal(f.calls.length,0);
  const retry=f.find('Retry document review',f.startup);assert.equal(retry.hidden,false);
  await retry.handlers.click();assert.equal(starts(f).length,0);assert.equal(reads(f).length,1);assert.equal(f.storage.size,0);
  assert.ok(f.find('Add selected qualifications',f.startup));
 }
});
test('scoped cancellation uses the runtime receipt even when session storage is unavailable',async()=>{
 const f=fixture('cancel',{storageDenied:true}),operation=f.submit();
 while(reads(f).length===0)await Promise.resolve();
 await f.find('Stop').handlers.click();assert.deepEqual(f.calls.find(call=>call.path.endsWith('-cancel')).body,{task_id:task,document_id:doc});
 f.release();await operation;assert.ok(!f.controls.currentDocumentReview());assert.equal(f.find('Add selected qualifications'),undefined);
});
test('only explicit checked qualifications can be saved, and stale controls do not add them',async()=>{
 const f=fixture('normal');await f.submit();
 const choice=walk(f.box).find(el=>el.type==='checkbox');choice.checked=true;
 f.hide();await f.find('Add selected qualifications').handlers.click();assert.ok(!f.calls.some(call=>call.path==='/api/facts'));
 f.show();await f.find('Add selected qualifications').handlers.click();assert.deepEqual(f.calls.filter(call=>call.path==='/api/facts').map(call=>call.body),[{text:'Fictional qualification'}]);
});
