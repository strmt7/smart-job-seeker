const assert=require('node:assert/strict');
const fs=require('node:fs');
const vm=require('node:vm');
const test=require('node:test');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
const code=source.slice(source.indexOf('const documentReadKey='),source.indexOf('async function transcribePdfPage('));
const key='waypoint-document-reads',doc={id:'fictional-pdf',name:'Fictional.pdf'},png='iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+S9ZsAAAAASUVORK5CYII=';
function node(tag,textContent=''){
 return {tag,textContent,children:[],listeners:{},disabled:false,hidden:false,append(...xs){this.children.push(...xs);},replaceChildren(...xs){this.children=xs;},setAttribute(){},addEventListener(event,fn){this.listeners[event]=fn;},scrollIntoView(){}};
}
const clone=value=>JSON.parse(JSON.stringify(value));
function fixture(kind,scenario,{storageDenied=false,detail=kind==='extract'?'layout':1,saved=null}={}){
 const prefix=kind==='extract'?'document-extract-':'pdf-preview-',nonce='b-'+'1'.repeat(32),task=prefix+nonce;
 const storage=new Map(saved?[[key,JSON.stringify([saved])]]:[]),calls=[],shown=[],notices=[];
 const nodes={'#document-preview':node('div'),'#pdf-preview':node('div'),'#documents-section':node('section')};
 let mode=scenario,reads=0,time=0;
 const binding={task_id:task,document_id:doc.id,source_sha256:'a'.repeat(64),...(kind==='extract'?{mode:detail,name:doc.name}:{page_index:detail})};
 const result={...binding,status:'complete',...(kind==='extract'?{text:'Exact fictional text',coverage:{pages:2,pages_without_selectable_text:[2]}}:{page:{page:detail,pages:2,image:png}})};
 let controls;
 const ctx={TextEncoder,performance:{now:()=>time},setTimeout:fn=>fn(),newDraftRequestId:()=>nonce,
  element:node,document:{querySelector:selector=>nodes[selector],createElement:node},setWorkspaceView(){},bindDocumentReview(){},
  showDocument:value=>shown.push(value),notify:v=>notices.push(v),
  sessionStorage:{getItem:k=>{if(storageDenied)throw Error('denied');return storage.get(k);},setItem:(k,v)=>{if(storageDenied)throw Error('denied');storage.set(k,v);},removeItem:k=>storage.delete(k)},
  async api(path,body){
   calls.push({path,body:clone(body)});
   if(path.endsWith('start')){
    assert.deepEqual(clone(body),{id:doc.id,request_id:nonce,...(kind==='extract'?{mode:detail}:{page:detail})});
    if(!storageDenied)assert.deepEqual(JSON.parse(storage.get(key)),[{kind,task,document:doc.id,name:doc.name,detail}]);
    if(mode==='lost')throw Error('Lost acknowledgement');
    if(mode==='empty')return {};
    if(mode==='foreign')return {...binding,task_id:'foreign'};
    if(mode==='refused')throw Object.assign(Error('Worker unavailable'),{httpStatus:400});
    return binding;
   }
   assert.deepEqual(clone(body),{task_id:task,document_id:doc.id,...(kind==='extract'?{mode:detail}:{page:detail})});
   reads++;
   if(mode==='wrong-document')return {...result,document_id:'other'};
   if(mode==='wrong-detail')return {...result,...(kind==='extract'?{mode:'normal'}:{page_index:0})};
   if(mode==='wrong-hash')return {...result,source_sha256:'b'.repeat(64)};
   if(mode==='malformed')return {...result,...(kind==='extract'?{text:null}:{page:{page:detail,pages:2,image:'not PNG'}})};
   if(mode==='wrong-inner')return {...result,...(kind==='extract'?{coverage:{pages:2,pages_without_selectable_text:[3]}}:{page:{...result.page,page:0}})};
   if(mode==='running'&&reads<=240)return {...binding,status:'running'};
   if(mode==='elapsed'){time=240001;return {...binding,status:'running'};}
   if(mode==='detached')controls.invalidate();
   if(mode==='missing')throw Object.assign(Error(kind==='extract'?'Extraction task not found':'PDF preview not found'),{httpStatus:400});
   return result;
  }};
 controls=vm.runInNewContext(code+'\n;({reviewDocumentText,previewPdf,pendingDocumentReads,invalidate:beginDocumentReview})',ctx);
 const button=node('button');
 return {controls,calls,storage,shown,notices,nodes,run:()=>kind==='extract'?controls.reviewDocumentText(doc,button,{mode:detail}):controls.previewPdf(doc,detail),
  setMode:m=>{mode=m;},pending:()=>controls.pendingDocumentReads(),rendered:()=>kind==='extract'?shown.length>0:nodes['#pdf-preview'].children.some(n=>n.tag==='div'&&n.children.some(child=>child.tag==='img'))};
}
const starts=f=>f.calls.filter(c=>c.path.endsWith('start'));
const reads=f=>f.calls.filter(c=>c.path.endsWith('status'));
test('lost, empty or foreign start acknowledgement follows the exact document/mode/page',async()=>{
 for(const kind of ['extract','preview'])for(const mode of ['lost','empty','foreign','normal']){
  const f=fixture(kind,mode);await f.run();assert.equal(starts(f).length,1);assert.equal(reads(f).length,1);assert.equal(f.pending().length,0);assert.equal(f.rendered(),true);
 }
});
test('mismatched document, selection, digest, text coverage or image retains original read',async()=>{
 for(const kind of ['extract','preview'])for(const mode of ['wrong-document','wrong-detail','wrong-hash','malformed','wrong-inner']){
  const f=fixture(kind,mode);await f.run();assert.equal(f.pending().length,1);assert.equal(f.rendered(),false);
  f.setMode('normal');await f.run();assert.equal(starts(f).length,1);assert.equal(reads(f).length,2);assert.equal(f.pending().length,0);assert.equal(f.rendered(),true);
 }
});
test('bounded foreground preserves the original pointer with storage unavailable',async()=>{
 for(const kind of ['extract','preview']){
  const f=fixture(kind,'running',{storageDenied:true});await f.run();assert.equal(reads(f).length,240);assert.equal(f.pending().length,1);
  await f.run();assert.equal(reads(f).length,241);assert.equal(starts(f).length,1);assert.equal(f.pending().length,0);assert.equal(f.rendered(),true);
  const elapsed=fixture(kind,'elapsed');await elapsed.run();assert.equal(reads(elapsed).length,1);assert.equal(elapsed.pending().length,1);
 }
});
test('replacement view preserves pending original read; explicit reopen recovers without new admission',async()=>{
 for(const kind of ['extract','preview']){
  const f=fixture(kind,'detached');await f.run();assert.equal(f.pending().length,1);assert.equal(f.rendered(),false);
  f.setMode('normal');await f.run();assert.equal(starts(f).length,1);assert.equal(reads(f).length,2);assert.equal(f.pending().length,0);assert.equal(f.rendered(),true);
 }
});
test('explicit saved receipt resume and terminal unavailable handling never admit again',async()=>{
 for(const kind of ['extract','preview']){
  const detail=kind==='extract'?'layout':1,task=(kind==='extract'?'document-extract-':'pdf-preview-')+'b-'+'1'.repeat(32),saved={kind,task,document:doc.id,name:doc.name,detail,sha256:'a'.repeat(64)};
  const f=fixture(kind,'normal',{saved});await f.run();assert.equal(starts(f).length,0);assert.equal(reads(f).length,1);assert.equal(f.pending().length,0);
  const missing=fixture(kind,'missing',{saved});await missing.run();assert.equal(starts(missing).length,0);assert.equal(missing.pending().length,0);
  const refused=fixture(kind,'refused');await refused.run();assert.equal(reads(refused).length,0);assert.equal(refused.pending().length,0);
 }
});
