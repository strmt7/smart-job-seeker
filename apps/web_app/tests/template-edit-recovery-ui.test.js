const assert=require('node:assert/strict');
const fs=require('node:fs');
const vm=require('node:vm');
const test=require('node:test');
const {webcrypto}=require('node:crypto');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
const archiveCode=source.slice(source.indexOf("const templateArchiveKey="),source.indexOf('function templateTextCheck('));
const startupCode=source.slice(source.indexOf('let templateEditRecovering=false;'),source.indexOf("document.querySelector('#resume-template-edit').addEventListener"));
const textCheck=source.split('\n').find(line=>line.startsWith('function templateTextCheck('));
const coverage=source.match(/^function pdfExtractionCoverageNotice\(coverage\) \{[\s\S]*?^\}/m)[0];
const excerpt=source.slice(source.indexOf('function templateAdviceExcerpt('),source.indexOf('async function templateAdviceDigest('));
const editKey='waypoint-template-edit',archiveKey='waypoint-template-archive',nonce='b-'+'1'.repeat(32),task='template-edit-'+nonce;
const request={id:'doc-Μ',job_id:'job-😀',reviewed:true,edits:[{before:'Built "π" \\ tools',after:'München'},
 {before:'Old',after:'',suggestion_digest:'a'.repeat(64),suggestion_job_id:'job-😀',job_evidence:{excerpt:{text:'Role 😀',start_byte:42,listing_sha256:'b'.repeat(64)},request_sha256:'c'.repeat(64),binding_sha256:'d'.repeat(64)}}]};
const digest='7304f9bb9520c768d92696ff3005fb5da7a03f08f2fdf40e890c6a583010639e';
const receipt={task,digest,document:request.id,job:request.job_id};
const scope={task_id:task,request_digest:digest,document_id:receipt.document,job_id:receipt.job};
const complete={...scope,status:'complete',pdf_id:'2'.repeat(32),pdf_name:'Fictional.pdf',docx_id:'3'.repeat(32),docx_name:'Fictional.docx',record_saved:false,record_retryable:true,text_check:{status:'matches'}};
const clone=v=>JSON.parse(JSON.stringify(v));
function fixture({savedEdit=null,savedArchive=null,replies=[],api=null,storageDenied=false}={}){
 const storage=new Map(),calls=[],notices=[];
 for(const [key,value] of [[editKey,savedEdit],[archiveKey,savedArchive]])if(value!==null)storage.set(key,typeof value==='string'?value:JSON.stringify(value));
 const nodes=Object.fromEntries(['#resume-template-edit','#template-edit-status','#resume-template-archive','#template-archive-status'].map(key=>[key,{hidden:true,disabled:false,textContent:'',focus(){}}]));
 const body={};let time=0;
 const ctx={crypto:webcrypto,TextEncoder,performance:{now:()=>time},newDraftRequestId:()=>nonce,setTimeout:fn=>fn(),
  document:{querySelector:key=>nodes[key],activeElement:body,body},notify:m=>notices.push(m),refreshDocumentLibrary:async()=>{},
  sessionStorage:{getItem:k=>{if(storageDenied)throw Error('denied');return storage.get(k)??null;},setItem:(k,v)=>{if(storageDenied)throw Error('denied');storage.set(k,v);},removeItem:k=>storage.delete(k)},
  async api(path,body){calls.push([path,clone(body)]);const reply=api?await api(path,body,calls):await replies.shift();if(reply instanceof Error)throw reply;return reply;}
 };
 const controls=vm.runInNewContext([coverage,excerpt,textCheck,archiveCode,startupCode,';({templateEditDigest,reserveTemplateEdit,admitTemplateEdit,templateEditAdmissionRefused,followTemplateEdit,pendingTemplateEdit,pendingTemplateArchive,setTemplateArchiveReference,updateTemplateArchiveControl,retryTemplateArchive,recoverPendingTemplateEdit,resumeTemplateEdit})'].join('\n'),ctx);
 return {controls,storage,calls,nodes,notices,setTime:t=>{time=t;},edit:()=>controls.pendingTemplateEdit(),archive:()=>controls.pendingTemplateArchive()};
}
const statuses=f=>f.calls.filter(([path])=>path.endsWith('status'));
test('canonical Unicode ordered edit digest matches Rust and binds changes, job and evidence',async()=>{
 const f=fixture();assert.equal(await f.controls.templateEditDigest(request),digest);
 assert.notEqual(await f.controls.templateEditDigest({...request,edits:[...request.edits].reverse()}),digest);
 assert.notEqual(await f.controls.templateEditDigest({...request,job_id:null}),digest);
});
test('lost, empty or mismatched acknowledgement recovers only the preallocated reviewed queue',async()=>{
 for(const reply of [new Error('Lost response'),{}, {...scope,task_id:'other'},scope]){
  const f=fixture({replies:[reply,complete]});const saved=await f.controls.reserveTemplateEdit(request);
  assert.deepEqual(clone(saved),receipt);assert.deepEqual(JSON.parse(f.storage.get(editKey)),receipt);
  try{await f.controls.admitTemplateEdit(saved,request);}catch(_){}
  assert.deepEqual(f.calls[0],[ '/api/documents/edit-template-start',{...request,request_id:nonce,request_digest:digest}]);
  assert.equal((await f.controls.followTemplateEdit(saved)).pdf_id,complete.pdf_id);
  assert.deepEqual(f.calls[1],[ '/api/documents/edit-template-status',{task_id:task,request_digest:digest}]);
  assert.equal(f.edit(),null);assert.deepEqual(clone(f.archive()),receipt);
 }
});
test('admission timeout and service responses preserve uncertain edit identity; client refusals do not',()=>{
 const f=fixture();
 for(const status of [400,401,403,404,409,422])assert.equal(f.controls.templateEditAdmissionRefused({httpStatus:status}),true);
 for(const status of [undefined,408,500,502,503,504])assert.equal(f.controls.templateEditAdmissionRefused({httpStatus:status}),false);
});
test('wrong original digest or malformed saved-file receipt preserves the edit',async()=>{
 for(const bad of [{...complete,request_digest:'f'.repeat(64)},{...complete,pdf_id:'invalid'},{...complete,document_id:'other'},{...complete,job_id:null}]){
  const f=fixture({savedEdit:receipt,replies:[bad,complete]});
  await assert.rejects(f.controls.followTemplateEdit(receipt),/did not match|incomplete/);
  assert.deepEqual(clone(f.edit()),receipt);assert.equal(f.archive(),null);
  await f.controls.followTemplateEdit(receipt);assert.equal(f.edit(),null);
 }
});
test('bounded foreground and unavailable session storage retain the original scope',async()=>{
 let reads=0;const f=fixture({storageDenied:true,api:async(path)=>path.endsWith('start')?scope:++reads<=240?{...scope,status:'running'}:complete});
 const saved=await f.controls.reserveTemplateEdit(request);await f.controls.admitTemplateEdit(saved,request);
 assert.equal(await f.controls.followTemplateEdit(saved),null);assert.equal(statuses(f).length,240);assert.deepEqual(clone(f.edit()),receipt);
 assert.equal((await f.controls.followTemplateEdit(saved)).pdf_id,complete.pdf_id);assert.equal(statuses(f).length,241);
});
test('startup offers explicit matching recovery and never replaces saved original pointers',async()=>{
 const f=fixture({savedEdit:receipt,savedArchive:'old-record',replies:[{task_id:'unrelated',archive_task_id:'other-record'},complete]});
 assert.equal(await f.controls.recoverPendingTemplateEdit(),true);assert.equal(statuses(f).length,0);assert.deepEqual(clone(f.edit()),receipt);assert.equal(f.archive().task,'old-record');
 await f.controls.resumeTemplateEdit();assert.equal(f.edit(),null);assert.equal(f.archive().task,'old-record');assert.match(f.notices.at(-1),/saved/);
 const discovered=fixture({replies:[{task_id:task,task_scope:scope,archive_task_id:null},complete]});
 assert.equal(await discovered.controls.recoverPendingTemplateEdit(),true);assert.equal(statuses(discovered).length,0);assert.deepEqual(clone(discovered.edit()),receipt);
 await discovered.controls.resumeTemplateEdit();assert.equal(discovered.edit(),null);
});
test('legacy published edit keeps only the separate job-record retry',async()=>{
 const legacy='legacy-edit',waiting={status:'complete',record_saved:false,record_retryable:true,pdf_id:'saved-pdf'};
 const f=fixture({savedEdit:legacy,replies:[{status:'running'},waiting,waiting,{status:'complete',record_saved:true},{archive_task_id:null}]});
 await f.controls.followTemplateEdit(legacy);assert.equal(f.storage.has(editKey),false);assert.equal(f.storage.get(archiveKey),legacy);
 await f.controls.retryTemplateArchive();assert.match(f.nodes['#template-archive-status'].textContent,/try again/);
 await f.controls.retryTemplateArchive();assert.equal(f.archive(),null);assert.equal(f.nodes['#resume-template-archive'].hidden,true);
 assert.equal(f.nodes['#template-archive-status'].textContent,'Job record saved for the edited template.');
});
test('archive status validates exact stable scope and offers the next pending record',async()=>{
 const saved={...complete,record_saved:true};delete saved.record_retryable;
 const next={task_id:'template-edit-b-'+'9'.repeat(32),request_digest:'9'.repeat(64),document_id:'another-doc',job_id:'another-job'};
 const f=fixture({savedArchive:receipt,replies:[{...saved,request_digest:'f'.repeat(64)},saved,{archive_task_id:next.task_id,archive_scope:next},
  {...saved,...next},{archive_task_id:null}]});
 await f.controls.retryTemplateArchive();assert.deepEqual(clone(f.archive()),receipt);
 await f.controls.retryTemplateArchive();assert.equal(f.archive().task,next.task_id);assert.match(f.nodes['#template-archive-status'].textContent,/Another template job record/);
 await f.controls.retryTemplateArchive();assert.equal(f.archive(),null);
 assert.deepEqual(statuses(f).map(v=>v[1]),[{task_id:task,request_digest:digest},{task_id:task,request_digest:digest},{task_id:next.task_id,request_digest:next.request_digest}]);
});
test('retry leaves a different active edit alone and explains unavailable original archive',async()=>{
 const missing=Object.assign(new Error('Template edit not found'),{httpStatus:400});const f=fixture({savedEdit:'new-edit',savedArchive:'old-edit',replies:[new Error('Network failed'),missing,{archive_task_id:null}]});
 await f.controls.retryTemplateArchive();assert.equal(f.archive().task,'old-edit');
 await f.controls.retryTemplateArchive();assert.equal(f.archive(),null);assert.equal(f.edit().task,'new-edit');assert.match(f.nodes['#template-archive-status'].textContent,/edited files are still saved/);
});
test('late pending lookup preserves the newer publication, failed lookup preserves the original retry',async()=>{
 let release;const pending=new Promise(resolve=>{release=resolve;});
 const saved={status:'complete',record_saved:true},f=fixture({savedArchive:'first-edit',replies:[saved,pending]});
 const retry=f.controls.retryTemplateArchive();await new Promise(resolve=>setImmediate(resolve));
 f.controls.setTemplateArchiveReference('new-edit');release({archive_task_id:'older-pending'});await retry;
 assert.equal(f.archive().task,'new-edit');
 const failed=fixture({savedArchive:'finished-edit',replies:[saved,new Error('Network failed'),saved,{archive_task_id:null}]});
 await failed.controls.retryTemplateArchive();assert.equal(failed.archive().task,'finished-edit');assert.match(failed.nodes['#template-archive-status'].textContent,/Pending records could not be checked/);
 await failed.controls.retryTemplateArchive();assert.equal(failed.archive(),null);
});
