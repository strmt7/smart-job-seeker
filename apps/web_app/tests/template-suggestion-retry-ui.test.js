const assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
const start=source.indexOf('async function followTemplateSuggestion('),end=source.indexOf('\nfunction batchTemplateSuggestions(',start);
assert.ok(start>=0 && end>start);
async function run(responses){
 const calls=[],scope={task_id:'template-suggest-b-'+'1'.repeat(32),request_digest:'a'.repeat(64)},receipt={task:scope.task_id,digest:scope.request_digest,document:'doc',job:'job',kind:'suggestion',owner:'single'};
 const context={performance:{now:()=>0},setTimeout:callback=>callback(),api:async(path,body)=>{calls.push({path,body});const next=responses.shift();if(next instanceof Error)throw next;return {...scope,...next};}};
 context.receipt=receipt;const follow=vm.runInNewContext(source.slice(start,end)+'; rememberTemplateAdvice(receipt); followTemplateSuggestion',context);
 try{return {result:await follow(receipt),calls};}catch(error){return {error,calls};}
}
(async()=>{
 const recovered=await run([new Error('lost response'),new Error('temporary failure'),{status:'running'},{status:'complete',document_id:'doc',job_id:'job',before:'original',digest:'b'.repeat(64),suggestion:{text:'fixture',sources:[]}}]);
 assert.equal(recovered.result.status,'complete');assert.equal(recovered.calls.length,4);
 assert.ok(recovered.calls.every(call=>call.path==='/api/documents/template-suggest-status' && call.body.task_id==='template-suggest-b-'+'1'.repeat(32)&&call.body.request_digest==='a'.repeat(64)));
 const failed=await run([new Error('one'),new Error('two'),new Error('three')]);
 assert.equal(failed.calls.length,3);assert.equal(failed.error.message,'three');
 console.log('Template suggestion retry checks passed.');
})().catch(error=>{console.error(error);process.exitCode=1;});
