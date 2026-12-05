const assert=require('node:assert/strict');
const fs=require('node:fs');
const vm=require('node:vm');
const test=require('node:test');
const crypto=require('node:crypto');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
const start=source.indexOf('async function followTemplateSuggestion('),end=source.indexOf('\nfunction documentExtractionCoverageNotice',start);
const code=source.slice(start,end)+'\n;({templateAdviceDigest,currentTemplateAdvice,rememberTemplateAdvice,admitTemplateAdvice,followTemplateSuggestion,batchTemplateSuggestions,templateReplacementControl})';
const key='waypoint-template-advice';
const lines=['Built dashboards','Led research','Wrote reports'];
const evidence={excerpt:{text:'Quoted role 😀',start_byte:42,listing_sha256:'a'.repeat(64)},request_sha256:'b'.repeat(64),binding_sha256:'c'.repeat(64)};
const request={id:'doc',job_id:'job',before:lines[0]};
function node(tag,textContent=''){return {tag,textContent,disabled:false,isConnected:true,children:[],handlers:{},append(...items){this.children.push(...items);},replaceChildren(...items){this.children=items;},setAttribute(){},addEventListener(name,handler){this.handlers[name]=handler;},querySelectorAll(tag){return this.children.flatMap(child=>[...(child.tag===tag?[child]:[]),...(child.querySelectorAll?.(tag)||[])]);}};}
const clone=value=>JSON.parse(JSON.stringify(value));
function fixture(scenario,{storageDenied=false,saved=null}={}){
 const storage=new Map(saved?[[key,JSON.stringify(saved)]]:[]),calls=[],tasks=new Map(),notices=[];
 if(saved)tasks.set(saved.task,{id:saved.document,job_id:saved.job,before:lines[1],request_digest:saved.digest});
 let mode=scenario,nonce=0,reads=0,time=0,visible=true;
 const context={crypto:crypto.webcrypto,performance:{now:()=>time},TextEncoder,setTimeout:fn=>fn(),newDraftRequestId:()=> 'b-'+String(++nonce).padStart(32,'0'),
  element:(tag,text)=>node(tag,text),showAnswerEvidence:()=>{},notify:message=>notices.push(message),
  sessionStorage:{getItem:k=>{if(storageDenied)throw Error('denied');return storage.get(k);},setItem:(k,v)=>{if(storageDenied)throw Error('denied');storage.set(k,v);},removeItem:k=>storage.delete(k)},
  async api(path,body){
   calls.push({path,body:clone(body)});
   if(path.endsWith('-start')){
    const task=(path.includes('template-plan')?'template-plan-':'template-suggest-')+body.request_id;
    tasks.set(task,body);
    if(!storageDenied)assert.equal(JSON.parse(storage.get(key)).task,task);
    if(mode==='lost')throw Error('Connection lost');
    if(mode==='empty')return {};
    if(mode==='foreign')return {task_id:'foreign',request_digest:'f'.repeat(64)};
    if(mode==='refusal')throw Object.assign(Error('Known refusal'),{httpStatus:400});
    return {task_id:task,request_digest:body.request_digest};
   }
   const original=tasks.get(body.task_id);assert.ok(original);assert.equal(body.request_digest,original.request_digest);
   const scope={task_id:body.task_id,request_digest:original.request_digest};
   reads++;
   if(mode==='wrong'||mode==='second-wrong'&&original.before===lines[1])return {...scope,request_digest:'f'.repeat(64),status:'running'};
   if(mode==='malformed')return {...scope,status:'complete',suggestion:{}};
   if(mode==='running'&&reads<=240)return {...scope,status:'running'};
   if(mode==='elapsed'){time=240001;return {...scope,status:'running'};}
   if(mode==='detached')visible=false;
   if(path.includes('template-plan'))return {...scope,status:'complete',document_id:original.id,job_id:original.job_id,digest:'b'.repeat(64),plan:{passages:[{before:lines[0],reason:'Fixture',job_evidence:evidence}],coverage:{nonempty_lines:3,unique_lines:3,presented:3,repeated:0,unsupported:0,omitted:0}}};
   return {...scope,status:'complete',document_id:original.id,job_id:original.job_id,before:original.before,digest:'b'.repeat(64),suggestion:{text:'Revised '+original.before,sources:['Fictional source'],...(original.plan_evidence?{job_evidence:evidence}:{})}};
  }};
 const controls=vm.runInNewContext(code,context),owns=()=>visible;
 const changes=[],text={value:lines.join('\n'),selectionStart:0,selectionEnd:lines.join('\n').length},jobSelect={value:'job'};
 let busy=false;
 const section=controls.batchTemplateSuggestions({text,documentResult:{id:'doc'},jobSelect,changes,renderQueue:()=>{},isBusy:()=>busy,setBusy:value=>{busy=value;},isVisible:owns});
 return {controls,storage,calls,notices,changes,section,text,jobSelect,owns,setMode:value=>{mode=value;},show:()=>{visible=true;},
  single:()=>controls.admitTemplateAdvice('suggestion',request,'single',owns),
  startBatch:()=>section.children[0].children[1].handlers.click(),planBatch:()=>section.children[0].children[0].handlers.click(),
  resume:()=>section.children[0].children[2].handlers.click(),
  cards:()=>section.children[2].children.filter(item=>item.tag==='article')};
}
const starts=f=>f.calls.filter(call=>call.path.endsWith('-start'));
const reads=f=>f.calls.filter(call=>call.path.endsWith('-status'));
test('canonical template evidence digest matches Rust across Unicode and escapes',async()=>{
 const f=fixture('normal');
 assert.equal(await f.controls.templateAdviceDigest('suggestion',{id:'doc-Μ',job_id:'job-😀',before:'Built "π" \\ tools',plan_evidence:evidence}),'c613f54b0cf2e824119ec56a1f8c2a55caf74f1fe6a6981f753b02649d09f1eb');
});
test('uncertain single and automatic planning admissions collect exact original requests',async()=>{
 for(const scenario of ['lost','empty','foreign']){
  const f=fixture(scenario),result=await f.single();
  assert.equal(result.before,request.before);assert.equal(starts(f).length,1);assert.equal(reads(f).length,1);assert.equal(f.storage.size,0);
  const b=fixture(scenario);await b.planBatch();assert.equal(b.cards().length,1);assert.equal(starts(b).length,2);assert.equal(reads(b).length,2);assert.equal(b.storage.size,0);
 }
});
test('wrong or malformed status keeps the original small receipt, and no changed request is admitted',async()=>{
 for(const scenario of ['wrong','malformed']){
  const f=fixture(scenario);await assert.rejects(f.single());const receipt=JSON.parse(f.storage.get(key));
  assert.deepEqual(Object.keys(receipt).sort(),['digest','document','job','kind','owner','planned','task']);
  await assert.rejects(f.controls.admitTemplateAdvice('suggestion',{...request,before:lines[1]},'single',f.owns),/Recover the original/);
  f.setMode('normal');await f.single();assert.equal(starts(f).length,1);assert.equal(f.storage.size,0);
 }
 const refused=fixture('refusal');await assert.rejects(refused.single(),/Known refusal/);assert.equal(refused.storage.size,0);assert.equal(reads(refused).length,0);
});
test('monotonic and count bounds preserve receipts; detached view cannot consume late result',async()=>{
 const f=fixture('running');await assert.rejects(f.single(),/still running/);assert.equal(reads(f).length,240);assert.ok(f.storage.has(key));
 await f.single();assert.equal(reads(f).length,241);assert.equal(starts(f).length,1);
 const elapsed=fixture('elapsed');await assert.rejects(elapsed.single(),/still running/);assert.equal(reads(elapsed).length,1);assert.ok(elapsed.storage.has(key));
 const detached=fixture('detached');await assert.rejects(detached.single(),/review changed/);assert.ok(detached.storage.has(key));
 detached.show();detached.setMode('normal');await detached.single();assert.equal(starts(detached).length,1);
});
test('sequential batch resumes the uncertain second passage without repeating the first',async()=>{
 const f=fixture('second-wrong');await f.startBatch();assert.equal(f.cards().length,1);assert.equal(starts(f).length,2);
 const original=JSON.parse(f.storage.get(key));assert.equal(f.section.children[0].children[2].hidden,false);
 f.setMode('normal');await f.resume();
 assert.equal(f.cards().length,3);assert.equal(starts(f).length,3);assert.equal(reads(f)[2].body.task_id,original.task);
 assert.equal(f.storage.size,0);assert.equal(f.changes.length,0);
});
test('a changed reviewed queue stops the recovered batch before any additional passage',async()=>{
 const f=fixture('second-wrong');await f.startBatch();
 f.cards()[0].querySelectorAll('button')[0].handlers.click();assert.equal(f.changes.length,1);
 f.setMode('normal');await f.resume();assert.equal(f.cards().length,2);assert.equal(starts(f).length,2);
 assert.match(f.section.children[1].textContent,/no additional passage was started/);assert.equal(f.changes.length,1);
});
test('reload recovers one identified passage only and storage denial retains runtime receipt',async()=>{
 const prior={task:'template-suggest-b-'+'1'.repeat(32),digest:'a'.repeat(64),document:'doc',job:'job',kind:'suggestion',owner:'batch'};
 const f=fixture('normal',{saved:prior});await f.resume();assert.equal(starts(f).length,0);assert.equal(f.cards().length,1);assert.match(f.section.children[1].textContent,/no additional passage was started/);
 const denied=fixture('wrong',{storageDenied:true});await assert.rejects(denied.single());assert.ok(denied.controls.currentTemplateAdvice());denied.setMode('normal');await denied.single();assert.equal(starts(denied).length,1);
});

test('single replacement controller protects an edited replacement and recovers original passage after reload',async()=>{
 const f=fixture('normal'),before={value:lines[0]},after={value:'',focus(){}},jobSelect={value:'job',addEventListener(){}};
 const c=f.controls.templateReplacementControl({text:f.text,before,after,documentResult:{id:'doc'},jobSelect,isVisible:f.owns});
 await c.button.handlers.click();
 assert.equal(after.value,'');after.value='Manual edit';
 c.panel.querySelectorAll('button')[0].handlers.click();
 assert.equal(after.value,'Manual edit');assert.equal(c.binding,null);assert.match(f.notices.at(-1),/edits were kept/);
 const prior={task:'template-suggest-b-'+'1'.repeat(32),digest:'a'.repeat(64),document:'doc',job:'job',kind:'suggestion',owner:'single'};
 const restored=fixture('normal',{saved:prior}),blank={value:''},replacement={value:'',focus(){}};
 const recovered=restored.controls.templateReplacementControl({text:restored.text,before:blank,after:replacement,documentResult:{id:'doc'},jobSelect,isVisible:restored.owns});
 assert.equal(recovered.resume.hidden,false);await recovered.resume.handlers.click();
 assert.equal(blank.value,lines[1]);assert.equal(starts(restored).length,0);assert.equal(replacement.value,'');
 recovered.panel.querySelectorAll('button')[0].handlers.click();assert.equal(replacement.value,'Revised '+lines[1]);assert.equal(recovered.binding.before,lines[1]);
});
