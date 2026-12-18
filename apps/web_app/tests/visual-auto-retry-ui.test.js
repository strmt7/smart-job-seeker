const assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8'),helpers=source.slice(source.indexOf('function visualComparisonStatus('),source.indexOf('function showAutomaticFit(')),focus=source.slice(source.indexOf('async function focusFieldVision('),source.indexOf('\n fieldVisionButton.addEventListener',source.indexOf('async function focusFieldVision('))),visual=source.slice(source.indexOf(' async function inspectVisual('),source.indexOf('\n async function reviewAfterFillFailure(',source.indexOf(' async function inspectVisual(')));
function element(tag,text=''){
 return {tag,text,children:[],listeners:{},isConnected:true,
  setAttribute(name,value){(this.attributes??={})[name]=value;},
  removeAttribute(name){delete this[name];},
  querySelector(name){return this.children.find(child=>child.tag===name);},
  append(...items){
   for(const item of items){
    item.replaceWith=replacement=>this.children.splice(this.children.indexOf(item),1,replacement);
    this.children.push(item);
   }
  },
  replaceChildren(...items){this.children=[];this.append(...items);},
  addEventListener(name,fn){this.listeners[name]=fn}
 };
}
const walk=root=>[root,...root.children.flatMap(child=>walk(child))];
async function run(options={}){
 const {mismatches=3,coverage=true,retained=true,focusSaved=true,statusSaved=true,fresh='same',focusFresh='same',badFocused=false,cancel=false,detach=false,alreadySaved=false,unobserved=false,duplicate=false,domUnconfirmed=false,expire=false,running=false,startAck='normal',missing=false,ambiguous=false,inconsistent=false}=options;
 const calls=[],root=element('div'),storage=new Map(),expected=Array.from({length:mismatches+1},(_,i)=>({label:`Employment ${i} — Company`,expected:`Fictional ${i}`,status:i===0?'matches_transcription':'differs_from_transcription',dom_status:domUnconfirmed&&i===0?'unconfirmed':'matches'})),fields=expected.map((item,i)=>({label:item.label,selector:`#f${i}`}));
 // The optional replay retains the original misspelt heading and supplies
 // only the two handler results recorded against identical crop hashes.
 if(options.replay){
  expected.splice(0,expected.length,...options.replay.page.comparisons);
  fields.splice(0,fields.length,...options.replay.fields);
 }
 if(missing){expected[0].status=inconsistent?'differs_from_transcription':'unobserved';if(!domUnconfirmed)delete expected[0].dom_status;}
 if(ambiguous)expected[0].ambiguous=true;
 if(duplicate)fields.push({...fields[1],selector:'#other'});
 if(options.reusedSelector)fields.push({label:'Different question',selector:fields[1].selector});
 let focusedSelector=null,clock=0,nonce=0;const starts=new Map();
 const context={job:{id:'saved-job'},element,Date:{now:()=>clock},performance:{now:()=>clock},newDraftRequestId:()=>'b-'+(++nonce).toString(16).padStart(32,'0'),visualPanel:root,visualButton:{disabled:false},fieldVisionButton:{disabled:false,click(){}},fieldFocusSelect:{value:'',options:fields.map(field=>({value:field.selector}))},result:{session_id:'fixture',fields},fillInProgress:false,fillButton:null,fillCompleted:true,refresh:async()=>{},recoverFormVision(){},setTimeout:fn=>fn(),document:{createElement:tag=>element(tag)},sessionStorage:{getItem:key=>storage.get(key)||null,setItem:(key,v)=>storage.set(key,v),removeItem:key=>storage.delete(key)},api:async(path,body)=>{
  calls.push([path,body]);
  if(path.endsWith('visual-followup-stop')){
   assert.equal(body.job_id,'saved-job');
   assert.equal(body.session_id,'fixture');
   assert.equal(starts.get(body.task_id).target_selector,focusedSelector);
   assert.equal(body.target_selector,focusedSelector);
   if(options.failedStop)throw Error('journal failure');
   if(options.oldReceipt)return {session_id:'other',task_id:body.task_id,recorded:true};
   return {session_id:'fixture',task_id:body.task_id,recorded:true};
  }
  if(path.endsWith('visual-focus')){
   focusedSelector=body.selector;
   if(options.stopDuringFocus)walk(root).find(node=>node.text==='Stop remaining close-ups').listeners.click();
   return {value_retained:retained,unverified_count:0,failed_fields:[],record_saved:focusSaved,failed_attachments:0,unverified_attachments:0};}
  if(path.endsWith('visual-review-start')){const task=`form-visual-review-${body.request_id}`;starts.set(task,body);assert.equal(JSON.parse(storage.get('waypoint-form-vision')).task,task);assert.equal(JSON.parse(storage.get('waypoint-form-vision')).capture_metadata_known,false);if(startAck==='lost')throw Error('Interrupted transport');if(startAck==='empty')return {};if(startAck==='foreign')return {task_id:'foreign'};if(startAck==='refused')throw Object.assign(Error('Form session expired'),{httpStatus:400});return {task_id:task,segments:1,segment:0,half:null,target_selector:body.target_selector,coverage_complete:body.target_selector?false:coverage,page_signature:body.target_selector&&options.changedPage?'changed':'fictional',screenshot:'fictional',record_saved:true};}
  if(path.endsWith('visual-review-status')){
   const capture=starts.get(body.task_id);assert.ok(capture);assert.equal(body.target_selector,capture.target_selector);const full=capture.target_selector===null;
   if(options.replay){
    if(full)return {task_id:body.task_id,page_signature:'fictional',status:'complete',session_id:'fixture',segment:0,half:null,target_selector:null,
     visual_freshness:'same',record_saved:true,freshness_record_saved:true,visual_review:options.replay.page};
    const recorded=options.replay.closeups.find(entry=>entry.selector===focusedSelector);
    assert.ok(recorded);
    return {...recorded.reply,session_id:'fixture',task_id:body.task_id,page_signature:'fictional'};
   }
   const i=full?0:Number(focusedSelector.slice(2)),items=full?expected:[{...expected[i],status:'matches_transcription',dom_status:'matches',...options.changedComparison}];
   if(expire&&!full)clock=360000;
   if(!full)clock+=options.elapsedPerField||0;
   if((cancel||i===options.stopAt)&&!full)walk(root).find(node=>node.text==='Stop remaining close-ups').listeners.click();
   if(detach&&!full)for(const node of walk(root))node.isConnected=false;
   return {task_id:body.task_id,page_signature:!full&&options.changedPage?'changed':'fictional',status:running?'running':'complete',session_id:'fixture',segment:0,half:null,target_selector:full?null:focusedSelector,visual_freshness:full?fresh:focusFresh,form_identity_status:full?options.pageIdentity:options.detailIdentity,record_saved:statusSaved,freshness_record_saved:!alreadySaved,freshness_record_status:alreadySaved?'already_saved':'saved',visual_review:{comparisons:items,observations:items.filter((_,index)=>!(unobserved||missing)||!full||index!==0).map((item,index)=>({label:item.label,visible_value:full&&expected.indexOf(item)>0||!full&&badFocused?'misread':item.expected}))}};
  }
  throw Error('Unexpected endpoint');
 }};
 vm.createContext(context);vm.runInContext(helpers+'\n'+focus+'\n'+visual,context);
 const outcome=await context.inspectVisual();return {calls,root,outcome,context,storage};
}
// Use only the private results of the two fictional grouped-contact suites.
// The full-page case can have a failed negative control. It must still be
// marked unresolved after the recovered fields are shown.
async function replayContacts(fullFile,detailFile){
 const read=file=>JSON.parse(fs.readFileSync(file,'utf8'));
 const full=read(fullFile),detail=read(detailFile),first=full.cases[0];
 assert.ok(['contact-sections','contact-regions'].includes(first.id));
 assert.equal(first.frame_unchanged,true);
 assert.equal(first.raw_criterion_passed,false);
 assert.equal(first.focused.length,2);
 assert.equal(detail.complete,true);
 assert.equal(detail.stale_refused,true);
 assert.deepEqual(full.source_files,detail.source_files);
 assert.deepEqual(full.engine_files,detail.engine_files);
 assert.deepEqual(full.mapping.fields,detail.mapping.fields);
 assert.equal(detail.closeups.length,2);
 for(const [index,row] of detail.closeups.entries()){
  assert.equal(row.image_sha256,first.focused[index].image_base64_sha256);
  assert.equal(row.reply.screenshot_hash,row.image_sha256);
  assert.equal(row.reply.target_selector,row.selector);
  assert.equal(row.reply.visual_review.presence_assisted,true);
 }
 const replay={page:first.raw.Ok,fields:full.mapping.fields,closeups:detail.closeups};
 const {calls,outcome,storage}=await run({replay});
 assert.deepEqual(calls.filter(([path])=>path.endsWith('visual-focus')).map(([,body])=>body.selector),
  detail.closeups.map(row=>row.selector));
 assert.equal(outcome.comparisons.length,2);
 assert.ok(outcome.comparisons.every(item=>item.status==='not uniquely observed'));
 assert.equal(outcome.followup.resolved,2);
 assert.equal(outcome.followup.unchecked,0);
 assert.equal(storage.size,0);
 console.log('Replayed both captured fields. Original readings remain unresolved.');
}
(async()=>{
 if(process.argv[2]==='--contact-replay')await replayContacts(process.argv[3],process.argv[4]);
 let x=await run();assert.equal(x.calls.length,11);assert.deepEqual(x.calls.filter(c=>c[0].endsWith('visual-focus')).map(c=>c[1].selector),['#f1','#f2','#f3']);assert.equal(x.outcome.followup.resolved,3);assert.equal(x.outcome.followup.remaining,0);assert.ok(!walk(x.root).some(node=>node.text.includes('Full capture coverage is not established')));assert.ok(walk(x.root).some(n=>n.text.includes('earlier page captures historical')));
 x=await run({missing:true,mismatches:1});assert.deepEqual(x.calls.filter(c=>c[0].endsWith('visual-focus')).map(c=>c[1].selector),['#f0','#f1']);assert.equal(x.outcome.followup.resolved,2);assert.equal(x.outcome.followup.remaining,0);assert.equal(x.outcome.comparisons[0].status,'not uniquely observed');
 x=await run({missing:true,mismatches:4});assert.equal(x.outcome.followup.checked,5);assert.equal(x.outcome.followup.remaining,0);
 x=await run({missing:true,retained:false});assert.equal(x.calls.length,3);assert.equal(x.outcome.followup.stopped,true);
 x=await run({missing:true,badFocused:true,mismatches:1});assert.equal(x.outcome.followup.resolved,0);assert.equal(x.outcome.followup.unresolved,2);
 for(const options of [{ambiguous:true},{inconsistent:true},{domUnconfirmed:true},{coverage:false},{fresh:'changed'},{duplicate:true}]){x=await run({missing:true,...options});assert.equal(x.calls.length,2,JSON.stringify(options));assert.equal(x.outcome.followup,undefined);}
 x=await run({mismatches:5,elapsedPerField:45000});
 assert.equal(x.outcome.followup.checked,5);
 assert.equal(x.outcome.followup.remaining,0);
 assert.equal(x.outcome.followup.resolved,5);
 assert.deepEqual(x.calls.filter(([path])=>path.endsWith('visual-focus')).map(([,body])=>body.selector),['#f1','#f2','#f3','#f4','#f5']);
 assert.equal(walk(x.root).filter(n=>n.tag==='img'&&n.src).length,4); // Page plus three recent close-ups.
 assert.equal(walk(x.root).filter(n=>n.text.includes('Image saved in the application record')).length,2);
 x=await run({mismatches:8,elapsedPerField:90000});
 assert.equal(x.outcome.followup.checked,4);
 assert.equal(x.outcome.followup.remaining,4);
 assert.ok(walk(x.root).some(n=>n.text.includes('time limit was reached')));
 x=await run({mismatches:7,stopAt:5});
 assert.equal(x.outcome.followup.checked,5);
 assert.equal(x.outcome.followup.remaining,2);
 assert.equal(x.calls.filter(([path])=>path.endsWith('visual-followup-stop')).length,1);
 assert.equal(x.outcome.followup.stopped,true);
 for(const options of [{coverage:false},{fresh:'changed'},{statusSaved:false},{unobserved:true},{duplicate:true},{domUnconfirmed:true}]){x=await run(options);assert.equal(x.calls.length,2,JSON.stringify(options));assert.equal(x.outcome.followup,undefined);}
 for(const options of [{retained:false},{focusSaved:false}]){x=await run(options);assert.equal(x.calls.length,3);assert.equal(x.outcome.followup.stopped,true);assert.equal(x.outcome.followup.remaining,2);}
 x=await run({reusedSelector:true});
 assert.equal(x.outcome.followup,undefined);
 assert.equal(x.calls.length,2);
 for(const changed of [{changedPage:true},{changedComparison:{expected:'Another answer'}},{changedComparison:{label:'Another question'}}]){
  x=await run(changed);
  assert.equal(x.outcome.followup.resolved,0);
  assert.equal(x.outcome.followup.checked,0);
  assert.equal(x.outcome.followup.stopped,true);
  assert.equal(x.storage.size,0);
  assert.equal(x.calls.length,5);
  assert.doesNotMatch(JSON.stringify(x.calls),/Fictional|Another answer/);
  assert.ok(walk(x.root).some(node=>node.text.includes('changed since the page review')));
  assert.ok(!walk(x.root).some(node=>node.text.includes('Matched the reviewed answer at inspection')));
 }
 for(const identity of ['changed','unavailable']){
  x=await run({pageIdentity:identity});assert.equal(x.calls.length,2);assert.equal(x.outcome.status,'incomplete');
  assert.equal(x.storage.size,0);assert.ok(walk(x.root).some(n=>n.text.includes('Visual review incomplete')));
  x=await run({detailIdentity:identity});assert.equal(x.calls.length,5);assert.equal(x.outcome.followup.stopped,true);
  assert.equal(x.outcome.followup.checked,0);assert.equal(x.outcome.followup.remaining,2);assert.equal(x.storage.size,0);
 }
 x=await run({focusFresh:'changed'});
 assert.equal(walk(x.root).find(node=>node.text==='Stop remaining close-ups').hidden,true);
 assert.ok(walk(x.root).some(node=>node.text==='This close-up checks only the selected field.'));
 assert.equal(x.calls.length,5);assert.equal(x.outcome.followup.checked,0);assert.equal(x.outcome.followup.attempted,1);assert.equal(x.outcome.followup.stopped,true);
 x=await run({cancel:true});assert.equal(x.calls.length,6);assert.equal(x.outcome.followup.checked,1);assert.equal(x.outcome.followup.remaining,2);assert.equal(x.outcome.followup.stopped,true);
 assert.ok(walk(x.root).some(node=>node.text==='Stop recorded in the application history.'));
 x=await run({stopDuringFocus:true});
 assert.equal(x.outcome.followup.attempted,1);
 assert.equal(x.calls.filter(([path])=>path.endsWith('visual-followup-stop')).length,1);
 assert.ok(walk(x.root).some(node=>node.text==='Stop recorded in the application history.'));
 for(const failure of [{failedStop:true},{oldReceipt:true}]){
 x=await run({cancel:true,...failure});
 assert.equal(x.outcome.followup.attempted,1);
 assert.equal(x.calls.filter(([path])=>path.endsWith('visual-followup-stop')).length,1);
 assert.ok(walk(x.root).some(node=>node.text.includes('could not be confirmed')));
 }
 x=await run({detach:true});assert.equal(x.calls.length,5);assert.equal(x.outcome.followup.checked,0);assert.equal(x.storage.size,1);
 x=await run({alreadySaved:true});assert.equal(x.outcome.followup.resolved,3);assert.ok(!walk(x.root).some(n=>n.text.includes('capture check was not saved')));
 x=await run({expire:true});assert.equal(x.outcome.followup.checked,1);assert.equal(x.outcome.followup.remaining,2);
 for(const startAck of ['lost','empty','foreign']){x=await run({startAck});assert.equal(x.calls.length,1);assert.equal(x.outcome.status,'incomplete');const saved=JSON.parse(x.storage.get('waypoint-form-vision'));assert.equal(saved.task,`form-visual-review-${x.calls[0][1].request_id}`);assert.equal(saved.capture_metadata_known,false);assert.ok(walk(x.root).some(node=>node.text==='Recover the original visual result'));}
 x=await run({startAck:'refused'});assert.equal(x.calls.length,1);assert.equal(x.storage.size,0);
 x=await run({running:true});assert.equal(x.calls.length,241);assert.equal(x.outcome.status,'incomplete');assert.equal(x.storage.size,1);assert.equal(x.context.visualButton.disabled,false);
 x=await run({badFocused:true});assert.equal(x.outcome.followup.checked,3);assert.equal(x.outcome.followup.resolved,0);assert.ok(x.outcome.followup.checks.every(check=>check.result.comparisons[0].status==='transcription differs from reviewed answer'));
 assert.ok(x.calls.every(call=>['/api/form/visual-focus','/api/form/visual-review-start','/api/form/visual-review-status'].includes(call[0])));
 assert.equal(x.context.visualButton.disabled,false);assert.equal(x.context.fieldVisionButton.disabled,false);assert.equal(x.outcome.comparisons[1].status,'transcription differs from reviewed answer');
 console.log('Bounded multi-field visual follow-up, explicit warnings, archive, cancellation and stale-value checks passed.');
})().catch(error=>{console.error(error);process.exitCode=1});
