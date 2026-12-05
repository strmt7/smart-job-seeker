const assert=require('node:assert/strict');
const fs=require('node:fs');
const vm=require('node:vm');
const test=require('node:test');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
const start=source.indexOf('async function transcribePdfPage('),end=source.indexOf('\nfunction pendingDocumentVisual(',start);
const code=source.slice(start,end)+'\n;({transcribePdfPage,currentPdfTranscription})';
const key='waypoint-pdf-transcribe',nonce='b-'+'1'.repeat(32),task='pdf-transcribe-'+nonce,doc='fictional-pdf',page=1;
const png='iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+S9ZsAAAAASUVORK5CYII=';
function node(tag,text=''){return {tag,text,children:[],listeners:{},disabled:false,isConnected:true,append(...items){for(const item of items){this.children.push(item);item.parent=this;}},remove(){if(this.parent)this.parent.children=this.parent.children.filter(item=>item!==this);},addEventListener(event,fn){this.listeners[event]=fn;},setAttribute(){},focus(){}};}
const clone=value=>JSON.parse(JSON.stringify(value));
function fixture(scenario,{saved=null,active={active:false},storageDenied=false,region='left'}={}){
 const storage=new Map(saved?[[key,JSON.stringify(saved)]]:[]),calls=[],notices=[],panel=node('div'),button=node('button'),input=node('input');
 let mode=scenario,reads=0,time=0;const owned=saved||{task,doc,page,region};
 const scope={task_id:owned.task,document_id:owned.doc,page:owned.page,region:owned.region||'full'};
 const ctx={TextEncoder,performance:{now:()=>time},documentReviewGeneration:4,newDraftRequestId:()=>nonce,
  element:node,notify:message=>notices.push(message),setWorkspaceView(){},document:{createElement:node,querySelector:()=>input},
  sessionStorage:{getItem:k=>{if(storageDenied)throw Error('denied');return storage.get(k);},setItem:(k,v)=>{if(storageDenied)throw Error('denied');storage.set(k,v);},removeItem:k=>storage.delete(k)},setTimeout:fn=>fn(),
  async api(path,body){
   calls.push({path,body:clone(body)});
   if(path.endsWith('pending'))return active;
   if(path.endsWith('start')){
    assert.deepEqual(clone(body),{id:doc,page,region,request_id:nonce});
    if(!storageDenied)assert.deepEqual(JSON.parse(storage.get(key)),{task,doc,page,region});
    if(mode==='lost')throw Error('Connection lost');
    if(mode==='empty')return {};
    if(mode==='foreign')return {...scope,task_id:'foreign',page:0};
    if(mode==='refused')throw Object.assign(Error('Known refusal'),{httpStatus:400});
    return scope;
   }
   assert.deepEqual(clone(body),owned.task.startsWith('pdf-transcribe-')?{task_id:owned.task,document_id:doc,page,region}:{task_id:owned.task});
   reads++;
   const result={page,pages:2,region,text:'Exact fictional transcription',uncertain:true,image:png,document_sha256:'a'.repeat(64)};
   if(mode==='wrong-doc')return {...scope,document_id:'other',status:'complete',result};
   if(mode==='wrong-region')return {...scope,region:'right',status:'complete',result};
   if(mode==='wrong-page')return {...scope,status:'complete',result:{...result,page:0}};
   if(mode==='bad-image')return {...scope,status:'complete',result:{...result,image:'not a PNG'}};
   if(mode==='malformed')return {...scope,status:'complete',result:{...result,uncertain:null}};
   if(mode==='page-bound')return {...scope,status:'complete',result:{...result,pages:51}};
   if(mode==='running'&&reads<=240)return {...scope,status:'running'};
   if(mode==='elapsed'){time=240001;return {...scope,status:'running'};}
   if(mode==='detached')ctx.documentReviewGeneration=5;
   return {...scope,status:'complete',result};
  }};
 const controls=vm.runInNewContext(code,ctx);
 return {controls,storage,calls,notices,panel,button,input,ctx,setMode:value=>{mode=value;},
  run:(requested=region)=>controls.transcribePdfPage({id:doc},page,panel,4,button,requested),
  cards:()=>panel.children.filter(item=>item.tag==='section')};
}
const starts=f=>f.calls.filter(call=>call.path.endsWith('-start'));
const reads=f=>f.calls.filter(call=>call.path.endsWith('-status'));
test('lost, empty or foreign start acknowledgements recover exact selected area across all five regions',async()=>{
 for(const region of ['full','top','bottom','left','right']){
  for(const scenario of ['lost','empty','foreign']){
   const f=fixture(scenario,{region});await f.run();
   assert.equal(starts(f).length,1);assert.equal(reads(f).length,1);assert.equal(f.storage.size,0);assert.equal(f.cards().length,1);
   assert.equal(f.cards()[0].children.find(item=>item.tag==='textarea').value,'Exact fictional transcription');
  }
 }
});
test('wrong document, area, inner page, image or malformed status retains the original receipt',async()=>{
 for(const scenario of ['wrong-doc','wrong-region','wrong-page','bad-image','malformed','page-bound']){
  const f=fixture(scenario);await f.run();
  assert.deepEqual(JSON.parse(f.storage.get(key)),{task,doc,page,region:'left'});assert.equal(f.cards().length,0);
  await f.run('right');assert.equal(starts(f).length,1);assert.equal(reads(f).length,1);
  f.setMode('normal');await f.run();assert.equal(starts(f).length,1);assert.equal(reads(f).length,2);assert.equal(f.storage.size,0);
 }
 const refused=fixture('refused');await refused.run();assert.equal(refused.storage.size,0);assert.equal(reads(refused).length,0);
});
test('foreground count and elapsed limits retain the exact receipt for another explicit read',async()=>{
 const f=fixture('running');await f.run();assert.equal(reads(f).length,240);assert.ok(f.storage.has(key));
 await f.run();assert.equal(reads(f).length,241);assert.equal(starts(f).length,1);
 const elapsed=fixture('elapsed');await elapsed.run();assert.equal(reads(elapsed).length,1);assert.ok(elapsed.storage.has(key));
});
test('saved receipt has precedence over global pending and only exact pending page may be adopted',async()=>{
 const stored={task,doc,page,region:'left'};
 const f=fixture('normal',{saved:stored,active:{active:true,task_id:'unrelated',document:'other',page:0,region:'full'}});await f.run();
 assert.equal(starts(f).length,0);assert.equal(reads(f).length,1);assert.ok(!f.calls.some(call=>call.path.endsWith('pending')));
 const exact=fixture('normal',{active:{active:true,task_id:task,document:doc,document_id:doc,page,region:'left'}});await exact.run();
 assert.equal(starts(exact).length,0);assert.equal(reads(exact).length,1);
 const missing=fixture('normal',{active:{}});await missing.run();assert.equal(starts(missing).length,0);assert.equal(reads(missing).length,0);
 const invalid=fixture('normal');await invalid.controls.transcribePdfPage({id:doc},50,invalid.panel,4,invalid.button,'left');assert.equal(invalid.calls.length,0);
 const wrong=fixture('normal',{active:{active:true,task_id:'unrelated',document:'other',page:0,region:'full'}});await wrong.run();
 assert.equal(starts(wrong).length,0);assert.equal(reads(wrong).length,0);assert.equal(wrong.storage.size,0);
 const legacy=fixture('normal',{saved:{task:'legacy-task',doc,page},region:'full'});await legacy.run();assert.equal(starts(legacy).length,0);assert.deepEqual(reads(legacy)[0].body,{task_id:'legacy-task'});
});
test('a detached preview cannot retire the pending page or use stale transcription',async()=>{
 const f=fixture('detached');await f.run();assert.ok(f.storage.has(key));assert.equal(f.cards().length,0);
 f.ctx.documentReviewGeneration=4;f.setMode('normal');await f.run();assert.equal(starts(f).length,1);
 const card=f.cards()[0],text=card.children.find(item=>item.tag==='textarea');text.selectionStart=0;text.selectionEnd=text.value.length;
 f.ctx.documentReviewGeneration=5;card.children.find(item=>item.tag==='button').listeners.click();assert.equal(f.input.value,undefined);
});
test('storage denial retains the runtime receipt without repeating provider or model admission',async()=>{
 const f=fixture('wrong-doc',{storageDenied:true});await f.run();assert.ok(f.controls.currentPdfTranscription());
 f.setMode('normal');await f.run();assert.equal(starts(f).length,1);assert.equal(reads(f).length,2);assert.ok(!f.controls.currentPdfTranscription());
});
