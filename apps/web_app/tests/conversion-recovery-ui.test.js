const assert=require('node:assert/strict');
const fs=require('node:fs');
const vm=require('node:vm');
const test=require('node:test');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
const code=source.slice(source.indexOf('let conversionFollowing='),source.indexOf("document.querySelector('#resume-conversion').addEventListener"));
const coverage=source.match(/^function pdfExtractionCoverageNotice\(coverage\) \{[\s\S]*?^\}/m)[0];
const key='waypoint-conversion',nonce='b-'+'1'.repeat(32),task='pdf-conversion-'+nonce,doc={id:'fictional-original',name:'Fictional.txt'},pdf='2'.repeat(32),legacy='3'.repeat(32);
const binding={task_id:task,source_document_id:doc.id,source_sha256:'a'.repeat(64)};
function node(tag,textContent=''){
 return {tag,textContent,children:[],hidden:false,disabled:false,setAttribute(){},replaceChildren(...items){this.children=items;},addEventListener(_,fn){this.click=fn;}};
}
const clone=v=>JSON.parse(JSON.stringify(v));
function fixture({mode='normal',saved=null,active={active:false},storageDenied=false,removeDenied=false}={}){
 const storage=new Map(saved===null?[]:[[key,typeof saved==='string'?saved:JSON.stringify(saved)]]),calls=[],notices=[];
 let report,time=0,reads=0,currentMode=mode,previewed=false;
 const resume=node('button');resume.after=n=>{report=n;};
 const response={...binding,status:'complete',id:pdf,name:'Fictional.pdf',pdf_sha256:'b'.repeat(64),text_check:{status:'matches'}};
 const context={element:node,document:{querySelector:selector=>selector==='#resume-conversion'?resume:report},performance:{now:()=>time},setTimeout:fn=>fn(),newDraftRequestId:()=>nonce,
  sessionStorage:{getItem:k=>{if(storageDenied)throw Error('denied');return storage.get(k);},setItem:(k,v)=>{if(storageDenied)throw Error('denied');storage.set(k,v);},removeItem:k=>{if(removeDenied)throw Error('denied');storage.delete(k);}},
  refreshDocumentLibrary:async()=>{},previewPdf:()=>{previewed=true;},notify:v=>notices.push(v),
  async api(path,body){
   calls.push({path,body:clone(body)});
   if(path.endsWith('pending'))return active;
   if(path.endsWith('start')){
    assert.deepEqual(clone(body),{id:doc.id,request_id:nonce});
    if(!storageDenied)assert.deepEqual(JSON.parse(storage.get(key)),{task,source:doc.id});
    if(currentMode==='lost')throw Error('Lost acknowledgement');
    if(currentMode==='empty')return {};
    if(currentMode==='foreign')return {...binding,task_id:'foreign'};
    if(currentMode==='refused')throw Object.assign(Error('Converter unavailable'),{httpStatus:400});
    return binding;
   }
   const legacyTask=saved===legacy;
   assert.deepEqual(clone(body),legacyTask?{task_id:legacy}:{task_id:task,source_document_id:doc.id});
   reads++;
   if(currentMode==='wrong-source')return {...response,source_document_id:'other'};
   if(currentMode==='wrong-hash')return {...response,source_sha256:'c'.repeat(64)};
   if(currentMode==='bad-output')return {...response,pdf_sha256:'invalid'};
   if(currentMode==='wrong-pdf')return {...response,id:doc.id};
   if(currentMode==='bad-check')return {...response,text_check:{status:'unknown'}};
   if(currentMode==='running'&&reads<=240)return {...binding,status:'running'};
   if(currentMode==='elapsed'){time=240001;return {...binding,status:'running'};}
   if(currentMode==='refused'||currentMode==='missing')throw Object.assign(Error('Conversion not found'),{httpStatus:400});
   return response;
  }};
 const api=vm.runInNewContext(coverage+'\n'+code+'\n;({pendingConversion,rememberConversion,clearConversion,startDocumentConversion,recoverPendingConversion,followConversion,conversionError})',context);
 const button=node('button');
 return {api,storage,calls,notices,resume,button,
  start:()=>api.startDocumentConversion(doc,button),recover:()=>api.recoverPendingConversion(),
  follow:async()=>{const receipt=api.pendingConversion();try{await api.followConversion(receipt);}catch(e){api.conversionError(e,receipt);}},
  setMode:m=>{currentMode=m;},saved:()=>api.pendingConversion(),report:()=>report,previewed:()=>previewed};
}
const starts=f=>f.calls.filter(c=>c.path.endsWith('start'));
const reads=f=>f.calls.filter(c=>c.path.endsWith('status'));
const pending=f=>f.calls.filter(c=>c.path.endsWith('pending'));
test('ignored, empty or foreign admission acknowledgement recovers the exact saved PDF',async()=>{
 for(const mode of ['lost','empty','foreign','normal']){
  const f=fixture({mode});await f.start();assert.equal(starts(f).length,1);assert.equal(reads(f).length,1);assert.equal(pending(f).length,0);
  assert.equal(f.saved(),null);assert.equal(f.report().children.length,2);assert.match(f.report().children[0].textContent,/Fictional.pdf saved/);
  f.report().children[1].click();assert.equal(f.previewed(),true);
 }
});
test('wrong source, source digest, output or comparison keeps the original receipt',async()=>{
 for(const mode of ['wrong-source','wrong-hash','bad-output','wrong-pdf','bad-check']){
  const f=fixture({mode});await f.start();assert.equal(f.saved()?.task,task);assert.ok(!f.resume.hidden);assert.equal(f.report().children.length,1);
  f.setMode('normal');await f.follow();assert.equal(starts(f).length,1);assert.equal(reads(f).length,2);assert.equal(f.saved(),null);
 }
});
test('running count and elapsed limit return control without losing the task',async()=>{
 const f=fixture({mode:'running',storageDenied:true});await f.start();assert.equal(reads(f).length,240);assert.equal(f.saved()?.task,task);
 await f.follow();assert.equal(reads(f).length,241);assert.equal(starts(f).length,1);assert.equal(f.saved(),null);
 const elapsed=fixture({mode:'elapsed'});await elapsed.start();assert.equal(reads(elapsed).length,1);assert.equal(elapsed.saved()?.task,task);
});
test('startup saved receipt takes precedence and discovery is explicit, not automatic collection',async()=>{
 for(const saved of [{task,source:doc.id,sha256:'a'.repeat(64)},legacy]){
  const f=fixture({saved,active:{active:true,task_id:'4'.repeat(32),source_document_id:'other'}});await f.recover();
  assert.equal(f.calls.length,0);assert.equal(f.saved()?.task,typeof saved==='string'?saved:task);assert.ok(!f.resume.hidden);
  await f.follow();assert.equal(reads(f).length,1);assert.equal(starts(f).length,0);assert.equal(f.saved(),null);
 }
 const f=fixture({active:{active:true,...binding}});await f.recover();assert.equal(pending(f).length,1);assert.equal(reads(f).length,0);assert.equal(f.saved()?.task,task);
 await f.follow();assert.equal(starts(f).length,0);assert.equal(f.saved(),null);
 const bad=fixture({active:{active:true,task_id:task,source_document_id:doc.id}});await assert.rejects(bad.recover(),/incomplete/);assert.equal(bad.saved(),null);
});
test('refused or unavailable original task does not start another conversion automatically',async()=>{
 const refused=fixture({mode:'refused'});await refused.start();assert.equal(starts(refused).length,1);assert.equal(reads(refused).length,1);assert.equal(refused.saved(),null);assert.match(refused.notices.at(-1),/Converter unavailable/);
 const missing=fixture({saved:{task,source:doc.id},mode:'missing'});await missing.recover();await missing.follow();assert.equal(starts(missing).length,0);assert.equal(missing.saved(),null);
 const denied=fixture({removeDenied:true});await denied.start();assert.equal(denied.saved(),null);
});
