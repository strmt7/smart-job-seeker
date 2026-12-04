const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js','utf8').replace(/\r\n/g,'\n');
const start = source.indexOf('function pendingLetterExport()');
const end = source.indexOf('\nconst letterExportRecovery =',start);
const follow = source.slice(source.indexOf('async function followLetterExport('), source.indexOf('\nasync function recheckExportText('));
assert.ok(start >= 0 && end > start);
function checkDraftFraming(){
 const line=source.split('\n').find(item=>item.startsWith('function showLetter('));
 const evidence=source.split('\n').find(item=>item.startsWith('function showDocumentEvidence('));
 const selection=source.split('\n').find(item=>item.startsWith('function draftSelectionSummary('));
 const selected=source.split('\n').find(item=>item.startsWith('function selectedFactsDetails('));
 const factText=source.split('\n').find(item=>item.startsWith('function draftFactText('));
 const coverage=source.match(/^function pdfExtractionCoverageNotice\(coverage\) \{[\s\S]*?^\}/m)?.[0];
 const style=source.match(/^function showTemplateStyleSample\([^\n]*\n[\s\S]*?^}/m)?.[0];
 assert.ok(line);
 assert.ok(evidence && selection && selected && coverage && style);
 const children=[], panel={replaceChildren(...items){children.push(...items);},append(...items){children.push(...items);}};
 const make=(tag,text='')=>({tag,text,value:'',setAttribute(){},addEventListener(){}});
 const show=vm.runInNewContext(`${evidence}\n${selection}\n${selected}\n${coverage}\n${style}\n${factText}\n${line}; showLetter`,{setWorkspaceView(){},document:{querySelector:()=>panel,createElement:make},element:make,letterExportControls:()=>[]});
 const body={paragraphs:[{text:'I used Python.',facts:[1]}],facts:['Used Python'],notice:'Review',kind:'cover_letter',template_used:false,framing:{opening:'I am applying for the Scientist position at Example Lab.',closing:'Thank you for considering my application.'}};
 show({id:'fixture',title:'Scientist',employer:'Example Lab'},body,'fixture');
 assert.equal(children.find(item=>item.tag==='textarea').value,'I am applying for the Scientist position at Example Lab.\n\nI used Python.\n\nThank you for considering my application.');
 assert.equal(children.filter(item=>String(item.text).startsWith('Cited qualifications:')).length,1);
 children.length=0;
 const signed={...body,text:'Dear hiring team,\n\nI used Python.\n\nKind regards,\nAvery O’Connor',signature:{status:'available',text:'Avery O’Connor'}};
 show({id:'fixture',title:'Scientist',employer:'Example Lab'},signed,'fixture');
 assert.equal(children.find(item=>item.tag==='textarea').value,signed.text);
 assert.ok(children.some(item=>item.text==='Avery O’Connor'));
 assert.ok(children.some(item=>String(item.text).includes('saved profile name')));
 children.length=0;
 show({id:'fixture',title:'Scientist',employer:'Example Lab'},{...body,signature:{status:'invalid'}},'fixture');
 assert.ok(children.some(item=>String(item.text).includes('profile name could not be used')));
}
async function fixture(active, saved, newer, duringDiscovery, returnedJob){
 const storage=new Map(saved ? [['waypoint-letter-export',JSON.stringify(saved)]] : []), calls=[], shown=[];
 const panel={hidden:true,replaceChildren(){},append(){}};
 const context={sessionStorage:{getItem:key=>storage.get(key)||null,setItem:(key,value)=>storage.set(key,value),removeItem:key=>storage.delete(key)},element:()=>({}),
  api:async(path,body)=>{
   if(path==='/api/letter/export-pending'){
    calls.push(path);
    if(duringDiscovery)storage.set('waypoint-letter-export',JSON.stringify(duringDiscovery));
    return active;
   }
   assert.equal(path,'/api/letter/export-status');
   assert.equal(body.job_id,saved?.job || active?.job_id);
   calls.push(body.task_id);
   if(newer)storage.set('waypoint-letter-export',JSON.stringify(newer));
   return {status:'complete',id:'fictional',name:'fictional.pdf',job_id:returnedJob || saved?.job || active?.job_id};
  },setTimeout:resolve=>resolve(),
  showExportedPdf:(_,result)=>shown.push(result),refreshDocumentLibrary:async()=>{},notify:()=>{}};
 const recover=vm.runInNewContext(`${follow}\n${source.slice(start,end)}; recoverPendingLetterExport`,context);
 return {recovered:await recover(panel),calls,shown,storage,panel};
}
function exportControlsFixture(send, poll, draftId) {
 const start = source.indexOf('function letterExportControls(');
 const end = source.indexOf('\nasync function followLetterExport(', start);
 assert.ok(start >= 0 && end > start);
 const storage = new Map(), shown = [];
 const element = (tag, textContent) => ({tag, textContent, setAttribute() {},
  replaceChildren(...children) { this.children = children; },
  addEventListener(_, listener) { this.click = listener; }});
 let next = 0;
 const pendingLetterExport = () => JSON.parse(storage.get('waypoint-letter-export') ?? 'null');
 const context = {api: send, followLetterExport: poll, element, pendingLetterExport, letterExportRequestRevision:0,
  forgetLetterExport(task) { if (pendingLetterExport()?.task===task) storage.delete('waypoint-letter-export'); },
  crypto: {getRandomValues: bytes => bytes.fill(++next)},
  sessionStorage: {setItem: (key, value) => storage.set(key, value), removeItem: key => storage.delete(key)},
  showExportedPdf: (_, result) => shown.push(result), refreshDocumentLibrary: async () => {}};
 const make = vm.runInNewContext(`${source.slice(start, end)}; letterExportControls`, context);
 const editor = {value: 'Reviewed for this job'};
 const [save, status] = make('fictional-job', 'cv', 'digest', draftId, editor, 'CV');
 return {save, status, editor, storage, shown};
}

async function checkScopedExport() {
 const requests = [], tasks = [];
 const interrupted = exportControlsFixture(async (path, body) => {
  assert.equal(path, '/api/letter/export-start');
  requests.push(body);
  if (requests.length <= 2) throw new Error('Reply lost');
  return {task_id: `reviewed-${body.request_id}`};
 }, async task => {
  tasks.push(task);
  if (tasks.length === 1) throw new Error('Status reply lost');
  return {id: 'this-job-pdf'};
 });
 await interrupted.save.click();
 assert.equal(requests.length, 2);
 assert.equal(requests[0].draft_id, null);
 assert.equal(requests[0].text, 'Reviewed for this job');
 assert.equal(requests[0].context_digest, 'digest');
 assert.equal(requests[0], requests[1]);
 assert.equal(interrupted.editor.readOnly, true);
 assert.equal(interrupted.save.textContent, 'Retry saving PDF');
 assert.deepEqual(JSON.parse(interrupted.storage.get('waypoint-letter-export')),
  {task:`reviewed-${requests[0].request_id}`,job:'fictional-job'});
 await interrupted.save.click();
 assert.equal(requests[2], requests[0]);
 assert.equal(interrupted.storage.size, 1);
 assert.equal(interrupted.editor.readOnly, true);
 await interrupted.save.click();
 assert.equal(requests.length, 3);
 assert.deepEqual(tasks, Array(2).fill(`reviewed-${requests[0].request_id}`));
 assert.equal(interrupted.editor.readOnly, false);
 assert.equal(interrupted.shown[0].id, 'this-job-pdf');

 const refused = [];
 const busy = exportControlsFixture(async (path, body) => {
  refused.push(path);
  assert.equal(body.draft_id, 'fictional-draft');
  const error = new Error('An export is running or awaiting its result');
  error.httpStatus = 400;
  throw error;
 }, () => assert.fail('A different role’s export must stay out of this editor'), 'fictional-draft');
 await busy.save.click();
 assert.deepEqual(refused, ['/api/letter/export-start']);
 assert.equal(busy.editor.readOnly, false);
 assert.equal(busy.status.children[0].textContent, 'An export is running or awaiting its result');
 assert.equal(busy.shown.length, 0);
 assert.equal(busy.storage.size, 0);

 const unavailable = exportControlsFixture(async () => {
  const error = new Error('Try again shortly');
  error.httpStatus = 503;
  throw error;
 }, () => assert.fail('A transient start reply leaves the exact receipt available'), 'fictional-draft');
 await unavailable.save.click();
 assert.equal(unavailable.storage.size, 1);
 assert.equal(unavailable.save.textContent, 'Retry saving PDF');
}

async function checkArchiveRetry() {
 const sectionStart=source.indexOf('function showExportedPdf(');
 const sectionEnd=source.indexOf('\n/**\n * Reads the exact pending PDF export',sectionStart);
 assert.ok(sectionStart >= 0 && sectionEnd > sectionStart, 'Expected one bounded export result renderer');
 const recorded=[], doc={activeElement:null};
 let next;
 const panel={children:[],
  replaceChildren(...items){this.children=items;},append(...items){this.children.push(...items);},
  contains(item){return this.children.includes(item);},
  querySelector(tag){return this.children.find(item=>item.tag===tag);}};
 const make=(tag,textContent='')=>({tag,textContent,isConnected:true,
  addEventListener(_,listener){this.click=listener;},focus(){doc.activeElement=this;}});
 const render=vm.runInNewContext(`${source.slice(sectionStart,sectionEnd)}; showExportedPdf`,{
  element:make,document:doc,
  followLetterExport:async(task,job)=>{recorded.push({task,job});return await next;},
 });
 const task='reviewed-07070707070707070707070707070707';
 const saved={name:'Reviewed.pdf',kind:'cv',id:'this-document',job_id:'this-role',record_saved:false,record_error:'Archive unavailable'};
 render(panel,saved,task);
 const retry=panel.children.find(item=>item.textContent==='Retry saving application record');
 const preview=panel.children.find(item=>item.textContent==='Preview saved PDF');
 assert.ok(preview);
 retry.focus();
 next={...saved,id:'another-document',record_saved:true};
 await retry.click();
 assert.equal(doc.activeElement,retry);
 assert.ok(panel.contains(preview));
 assert.ok(panel.children.some(item=>item.textContent.includes('The saved export changed.')));
 next={...saved,record_saved:true,record_error:null};
 await retry.click();
 assert.deepEqual(recorded,[{task,job:'this-role'},{task,job:'this-role'}]);
 assert.equal(doc.activeElement.textContent,'Recheck PDF text');
 assert.ok(!panel.contains(retry));

 render(panel,saved,task);
 const retired=panel.children.find(item=>item.textContent==='Retry saving application record');
 let resolve;
 next=new Promise(done=>{resolve=done;});
 const delayed=retired.click();
 const newer=make('p','Current role result');
 panel.replaceChildren(newer);
 resolve({...saved,record_saved:true});
 await delayed;
 assert.deepEqual(panel.children,[newer]);
}

(async()=>{
 checkDraftFraming();
 await checkScopedExport();
 await checkArchiveRetry();
 const running=await fixture({task_id:'new-task',job_id:'fictional-job'}, null);
 assert.equal(running.recovered,true);assert.deepEqual(running.calls,['/api/letter/export-pending','new-task']);assert.equal(running.shown.length,1);assert.equal(running.storage.size,0);
 assert.equal(running.panel.hidden,false);
 const replay=await fixture({task_id:'new-task',job_id:'fictional-job'},{task:'saved-task',job:'old-job'});
 assert.equal(replay.recovered,true);assert.deepEqual(replay.calls,['saved-task']);
 const newer={task:'newer',job:'other-job'};
 const concurrent=await fixture({task_id:null},{task:'saved-task',job:'fictional-job'},newer);
 assert.equal(concurrent.recovered,true);
 assert.deepEqual(JSON.parse(concurrent.storage.get('waypoint-letter-export')),newer);
 const racing=await fixture({task_id:'other-task',job_id:'other-job'},null,null,newer);
 assert.equal(racing.recovered,false);
 assert.deepEqual(racing.calls,['/api/letter/export-pending']);
 assert.deepEqual(JSON.parse(racing.storage.get('waypoint-letter-export')),newer);
 await assert.rejects(fixture({task_id:null},{task:'saved-task',job:'fictional-job'},null,null,'another-role'), /different role/);
 const empty=await fixture({task_id:null},null);assert.equal(empty.recovered,false);assert.equal(empty.shown.length,0);
 assert.equal(empty.panel.hidden,true);
 console.log('PDF export recovery UI checks passed.');
})().catch(error=>{console.error(error);process.exitCode=1;});
