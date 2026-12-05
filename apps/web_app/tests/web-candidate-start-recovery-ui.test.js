const assert=require('node:assert/strict');
const fs=require('node:fs');
const vm=require('node:vm');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
const start=source.indexOf('const listingInspectionKey='),end=source.indexOf('\ndocument.querySelector(\'#candidate-batch-start\')',start);
assert.ok(start>=0&&end>start);
const node=()=>({textContent:'',replaceChildren(){},append(){},setAttribute(){},addEventListener(){}});
async function run(phase,scenario,serverError=false){
 const nodes=new Map(),checks=new Map();let starts=0,statuses=0;
 const context={URL,Number,performance:{now:()=>0},newDraftRequestId:()=> 'b-'+'a'.repeat(32),candidateBatch:{items:[{url:'https://example.test/job',title:'Fictional'}],index:0,phase,task:null,job:phase==='check'?'job-1':null,events:[],stop:false,verify:false,allow_external:true},candidateBatchRunning:false,applicationChecks:checks,selectedCandidates:new Map(),renderCandidateBatch(){},saveCandidateBatch(){},updateCandidateSelection(){},refreshBatchWorkspace:async()=>{},setTimeout:fn=>fn(),element:node,document:{querySelector:key=>{if(!nodes.has(key))nodes.set(key,node());return nodes.get(key);}},api:async(path,payload)=>{if(path.endsWith('/start')){if(phase==='check')assert.equal(payload.allow_external,true);starts++;const e=new Error(serverError?'Source not permitted':'Connection lost');if(serverError)e.httpStatus=400;throw e;}if(path.endsWith('/pending'))throw Error('A pending lookup must not replace the request');statuses++;if(scenario==='missing')throw Object.assign(Error('Listing inspection not found'),{httpStatus:400});return phase==='check'?{status:'complete',task_id:payload.task_id,job_id:payload.job_id,source_route:payload.source_application,allow_external:payload.allow_external,queued:payload.queued,checked_url:'https://example.test/job',result:'Review route',current:true} :{status:'complete',task_id:payload.task_id,requested_url:scenario==='wrong'?'https://example.test/unrelated':payload.requested_url,purpose:payload.purpose,saved_job_id:payload.saved_job_id,saved:{id:'job-1',existing:false},capture:{saved:true,complete:true,structured_source:'captured'}};},applicationCheckState:r=>({url:r.checked_url,text:r.result,current:r.current})};
 const execute=vm.runInNewContext(`${source.slice(source.indexOf('function applicationCheckHasScope('),source.indexOf('function applicationCheckState('))}\n${source.slice(source.indexOf('function listingDeadlinePast('),source.indexOf('function showListingDateEvidence('))}\n${source.split('\n').find(line=>line.startsWith('function searchTitleNotice('))}\n${source.slice(start,end)}\nrunCandidateBatch`,context);await execute();return {context,starts,statuses,status:nodes.get('#candidate-batch-status').textContent};
}
(async()=>{
 for(const phase of ['listing','check']){const r=await run(phase,'lost');assert.equal(r.starts,1);assert.equal(r.statuses,1);assert.match(r.status,/Finished: 1 of 1/);}
 const other=await run('listing','wrong');assert.equal(other.statuses,1);assert.match(other.status,/Inspection paused: Listing inspection status did not match/);assert.equal(other.context.candidateBatch.index,0);assert.ok(other.context.candidateBatch.task.startsWith('listing-inspection-'));
 const unknown=await run('listing','missing');assert.equal(unknown.statuses,1);assert.match(unknown.status,/Inspection paused: Listing inspection not found/);assert.equal(unknown.context.candidateBatch.index,0);assert.equal(unknown.context.candidateBatch.task,null);
 const rejected=await run('listing','lost',true);assert.match(rejected.status,/Finished: 1 of 1/);assert.equal(rejected.statuses,0);
 console.log('Candidate start-response recovery checks passed.');
})().catch(e=>{console.error(e);process.exitCode=1;});
