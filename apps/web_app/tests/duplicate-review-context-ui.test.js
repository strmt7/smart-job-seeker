const assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
const line=source.split('\n').find(value=>value.startsWith('function priorDuplicateDecisionText('));assert.ok(line);
const describe=vm.runInNewContext(`(${line})`);
assert.match(describe({status:'pending',previous_decision:{status:'different',changed_job:'a'}},'a'),/Previously marked as different.*This listing changed/);
assert.match(describe({status:'pending',previous_decision:{status:'same',preferred_job:'b',changed_job:'b'}},'a'),/other listing was kept.*other listing changed/);
assert.equal(describe({status:'same',previous_decision:{status:'same'}},'a'),null);
assert.equal(describe({status:'pending'},'a'),null);

const start=source.indexOf('function duplicateReviewEvidence(');
const end=source.indexOf('\nfunction duplicateReview(',start);
assert.ok(start>=0 && end>start);
function element(tag,text=''){
 return {tag,textContent:text,children:[],listeners:{},append(...nodes){this.children.push(...nodes);},addEventListener(event,fn){this.listeners[event]=fn;}};
}
const first={id:'first',title:'Primary listing',employer:'Fixture'};
const second={id:'second',title:'Other listing',employer:'Fixture'};
const requests=[], opened=[];
const row=vm.runInNewContext(`${source.slice(start,end)}; duplicateReviewPair`,{
 element,
 openJobDetails:(id)=>opened.push(id),
 priorDuplicateDecisionText:describe,
 duplicateComparison:()=>({compare:element('button'),resultBox:element('div')}),
 api:async(path,body)=>requests.push({path,body:JSON.parse(JSON.stringify(body))}),
 notify:()=>{},
 refresh:async()=>{},
});
(async()=>{
 const panel=row(first,{job_a:'first',job_b:'second',status:'pending',reason:'Fixture',revision:17,other:second});
 assert.match(panel.children[0].textContent,/Other listing/);
 const actions=panel.children.find(node=>node.children.length===3);
 await actions.children.find(node=>node.textContent==='Same job, keep this').listeners.click();
 assert.deepEqual(requests,[{path:'/api/duplicates/decide',body:{keep_or_first:'first',other:'second',same:true,revision:17}}]);
 const dated=row({...first,source:'ashby',posted_at:'1704067200',first_seen:'1704153600',last_seen:'1704240000'},{job_a:'first',job_b:'second',status:'pending',reason:'Fixture',revision:17,other:{...second,source:'jobicy',posted_at:'1706745600',first_seen:'invalid',last_seen:null}});
 const dates=dated.children.map(node=>node.textContent).join('\n');
 assert.match(dates,/Sources: this listing ashby · other listing jobicy/);
 assert.match(dates,/Source-reported posting dates \(UTC\): this listing 2024-01-01 · other listing 2024-02-01/);
 assert.match(dates,/First observed in this workspace: this listing 2024-01-02 · other listing not stated/);
 assert.match(dates,/Dates and identifiers alone do not prove/);
 const kept={job_a:'first',job_b:'second',status:'same',preferred_job:'second',other:second};
 const jump=row(first,kept).children.find(node=>node.textContent==='Open kept listing');
 assert.equal(jump.type,'button');
 jump.listeners.click();
 assert.deepEqual(opened,['second']);
 assert.ok(row(second,{...kept,other:first}).children.every(node=>node.tag!=='button'));
 assert.ok(row(first,{...kept,preferred_job:'absent'}).children.every(node=>node.tag!=='button'));
 assert.ok(row(first,{...kept,other:first}).children.every(node=>node.tag!=='button'));
 const scoped=[];
 row(first,kept,{openKept:id=>scoped.push(id)}).children[1].listeners.click();
 assert.deepEqual(scoped,['second']);
 console.log('Duplicate review context checks passed.');
})().catch(error=>{console.error(error);process.exitCode=1;});
