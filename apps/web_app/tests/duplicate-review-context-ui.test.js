const assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
const line=source.split('\n').find(value=>value.startsWith('function priorDuplicateDecisionText('));assert.ok(line);
const describe=vm.runInNewContext(`(${line})`);
assert.match(describe({status:'pending',previous_decision:{status:'different',changed_job:'a'}},'a'),/Previously marked as different.*This listing changed/);
assert.match(describe({status:'pending',previous_decision:{status:'same',preferred_job:'b',changed_job:'b'}},'a'),/other listing was kept.*other listing changed/);
assert.equal(describe({status:'same',previous_decision:{status:'same'}},'a'),null);
assert.equal(describe({status:'pending'},'a'),null);

const start=source.indexOf('function duplicateReviewPair(');
const end=source.indexOf('\nfunction duplicateReview(',start);
assert.ok(start>=0 && end>start);
function element(tag,text=''){
 return {tag,textContent:text,children:[],listeners:{},append(...nodes){this.children.push(...nodes);},addEventListener(event,fn){this.listeners[event]=fn;}};
}
const first={id:'first',title:'Primary listing',employer:'Fixture'};
const second={id:'second',title:'Other listing',employer:'Fixture'};
const requests=[];
const row=vm.runInNewContext(`(${source.slice(start,end)})`,{
 element,
 state:{jobs:[{job:first},{job:second}]},
 priorDuplicateDecisionText:describe,
 duplicateComparison:()=>({compare:element('button'),resultBox:element('div')}),
 api:async(path,body)=>requests.push({path,body:JSON.parse(JSON.stringify(body))}),
 notify:()=>{},
 refresh:async()=>{},
});
(async()=>{
 const panel=row(first,{job_a:'first',job_b:'second',status:'pending',reason:'Fixture',revision:17});
 const actions=panel.children.find(node=>node.children.length===3);
 await actions.children.find(node=>node.textContent==='Same job, keep this').listeners.click();
 assert.deepEqual(requests,[{path:'/api/duplicates/decide',body:{keep_or_first:'first',other:'second',same:true,revision:17}}]);
 console.log('Duplicate review context checks passed.');
})().catch(error=>{console.error(error);process.exitCode=1;});
