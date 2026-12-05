const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const test = require('node:test');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
// Extract the controller independently of the saved-job picker and page initialization.
const controlsSource = source.slice(source.indexOf('const documentVisualKey='),source.indexOf('function showTextGeometryWarning'))
  + source.slice(source.indexOf('function visualReviewStopControl('),source.indexOf('function documentJobPicker('))
  + '\n;({visualReviewStopControl,pendingDocumentVisual,rememberDocumentVisual,clearDocumentVisual,validateDocumentVisual})';
const key='waypoint-document-visual',nonce='b-'+'1'.repeat(32),task='document-visual-'+nonce,doc='fictional-doc',job='fictional-job';
const scope={task_id:task,document_id:doc,job_id:job},binding={...scope,attempt_id:nonce.slice(2),document_sha256:'a'.repeat(64),context_sha256:'b'.repeat(64)};
const copy=v=>JSON.parse(JSON.stringify(v));
function node(tag,textContent=''){
 return {tag,textContent,children:[],listeners:{},disabled:false,append(...items){this.children.push(...items);},replaceChildren(...items){this.children=items;},addEventListener(event,fn){this.listeners[event]=fn;},setAttribute(){},scrollIntoView(){}};
}
function fixture({saved=null,mode='normal',denied=false}={}){
 const storage=new Map(saved?[[key,JSON.stringify(saved)]]:[]),calls=[],notices=[],panel=node('div'),field=node('fieldset'),select={value:job,selectedOptions:[{textContent:'Fictional job'}]};
 let currentMode=mode,reads=0,time=0;
 const reply={...binding,status:'complete',record_saved:true,report:{pages:2,pages_inspected:1,complete:false,document_sha256:'a'.repeat(64),error:'Stopped',findings:[{page:1,vision_status:'complete',issues:[],text_geometry:{status:'checked',overlapping_pairs:0,clipped_chars:0}}]}};
 const ctx={element:node,documentReviewGeneration:1,performance:{now:()=>time},setTimeout:fn=>fn(),newDraftRequestId:()=>nonce,
  sessionStorage:{getItem:k=>{if(denied)throw Error('denied');return storage.get(k);},setItem:(k,v)=>{if(denied)throw Error('denied');storage.set(k,v);},removeItem:k=>storage.delete(k)},
  documentJobPicker:()=>({field,select,selectionReady:true}),openDocumentEvidencePanel:()=>panel,
  showTextGeometryWarning(){},showPageVisionFindings(){},notify:m=>notices.push(m),refresh:async()=>{},
  async api(path,body){
   calls.push({path,body:copy(body)});
   if(path.endsWith('start')){
    assert.deepEqual(copy(body),{id:doc,job_id:job,request_id:nonce});
    if(!denied)assert.deepEqual(JSON.parse(storage.get(key)),{task,doc,job});
    if(currentMode==='lost')throw Error('Lost response');
    if(currentMode==='empty')return {};
    if(currentMode==='foreign')return {...binding,task_id:'foreign'};
    return binding;
   }
   assert.deepEqual(copy(body),saved?.task==='legacy'?{task_id:'legacy'}:scope);
   if(path.endsWith('cancel')){
    if(currentMode==='offline')throw Error('offline');
    if(currentMode==='wrong-cancel')return {...binding,job_id:'other',requested:true};
    return {...binding,requested:currentMode!=='finished'};
   }
   reads++;
   if(currentMode==='wrong-job')return {...reply,job_id:'other'};
   if(currentMode==='wrong-doc')return {...reply,document_id:'other'};
   if(currentMode==='wrong-context')return {...reply,context_sha256:'c'.repeat(64)};
   if(currentMode==='wrong-attempt')return {...reply,attempt_id:'f'.repeat(32)};
   if(currentMode==='wrong-report')return {...reply,report:{...reply.report,document_sha256:'c'.repeat(64)}};
   if(currentMode==='malformed')return {...reply,report:{...reply.report,pages:51}};
   if(currentMode==='running'&&reads<=240)return {...binding,status:'running',pages_processed:1};
   if(currentMode==='elapsed'){time=240001;return {...binding,status:'running',pages_processed:1};}
   if(currentMode==='detached')ctx.documentReviewGeneration++;
   if(currentMode==='missing')throw Object.assign(Error('Document visual review not found'),{httpStatus:400});
   return reply;
  }};
 const show=source.slice(source.indexOf('function showDocumentVisual('),source.indexOf('\nfunction pendingAtsCheck'));
 const controls=vm.runInNewContext(controlsSource+'\n'+show+'\n;({visualReviewStopControl,pendingDocumentVisual,rememberDocumentVisual,clearDocumentVisual,validateDocumentVisual,showDocumentVisual})',ctx);
 controls.showDocumentVisual({id:doc,name:'Fictional.pdf',job_id:job});
 const button=panel.children.find(n=>n.tag==='button'),stop=panel.children.find(n=>n.textContent==='Stop visual review');
 return {ctx,controls,calls,storage,panel,button,stop,select,notices,run:()=>button.listeners.click(),setMode:m=>{currentMode=m;},saved:()=>controls.pendingDocumentVisual()};
}
const starts=f=>f.calls.filter(c=>c.path.endsWith('start'));
const reads=f=>f.calls.filter(c=>c.path.endsWith('status'));
test('uncertain start returns only the original advisory review',async()=>{
 for(const mode of ['lost','empty','foreign','normal']){
  const f=fixture({mode});await f.run();assert.equal(starts(f).length,1);assert.equal(reads(f).length,1);assert.equal(f.saved(),null);assert.equal(f.button.textContent,'Review PDF pages with local vision');
 }
});
test('wrong original job, document, context, attempt, report or malformed pages retain receipt',async()=>{
 for(const mode of ['wrong-job','wrong-doc','wrong-context','wrong-attempt','wrong-report','malformed']){
  const f=fixture({mode});await f.run();assert.equal(f.saved()?.task,task);assert.equal(f.button.textContent,'Resume visual review');
  f.setMode('normal');await f.run();assert.equal(starts(f).length,1);assert.equal(reads(f).length,2);assert.equal(f.saved(),null);
 }
});
test('bounded polling and storage-unavailable fallback preserve review identity',async()=>{
 const f=fixture({mode:'running',denied:true});await f.run();assert.equal(reads(f).length,240);assert.equal(f.saved()?.task,task);
 await f.run();assert.equal(reads(f).length,241);assert.equal(starts(f).length,1);assert.equal(f.saved(),null);
 const elapsed=fixture({mode:'elapsed'});await elapsed.run();assert.equal(reads(elapsed).length,1);assert.equal(elapsed.saved()?.task,task);
});
test('detached view, wrong job picker, and missing original result never start new work automatically',async()=>{
 const detached=fixture({mode:'detached'});await detached.run();assert.equal(detached.saved()?.task,task);
 const wrong=fixture({saved:{task,doc,job}});wrong.select.value='another-job';await wrong.stop.listeners.click();await wrong.run();assert.equal(wrong.calls.length,0);
 const missing=fixture({saved:{task,doc,job},mode:'missing'});await missing.run();assert.equal(missing.saved(),null);assert.equal(starts(missing).length,0);
 const legacy=fixture({saved:{task:'legacy',doc,job}});await legacy.run();assert.equal(legacy.saved(),null);assert.equal(starts(legacy).length,0);
});
test('stop checks original saved document and job and keeps receipt on mismatched replies',async()=>{
 const absent=fixture();assert.equal(absent.stop.disabled,true);
 const f=fixture({saved:{task,doc,job},mode:'wrong-cancel'});assert.equal(f.stop.disabled,false);
 await f.stop.listeners.click();assert.equal(f.stop.disabled,false);assert.equal(f.saved()?.task,task);
 assert.deepEqual(f.calls[0],{path:'/api/documents/visual-review-cancel',body:scope});
 f.setMode('offline');await f.stop.listeners.click();assert.equal(f.stop.disabled,false);
 f.setMode('finished');await f.stop.listeners.click();assert.equal(f.stop.disabled,true);
 const legacy=fixture({saved:{task:'legacy',doc,job}});await legacy.stop.listeners.click();assert.deepEqual(legacy.calls[0].body,{task_id:'legacy'});
});
