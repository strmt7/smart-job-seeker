const assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
const begin=source.indexOf('function priorDuplicateDecisionText(');
assert.ok(begin>=0);
const line=source.slice(begin,source.indexOf('\n}',begin)+2);
const describe=vm.runInNewContext(`(${line})`);
assert.match(describe({status:'pending',previous_decision:{status:'different',changed_job:'a'}},'a'),/Previously marked as different.*This listing changed/);
assert.match(describe({status:'pending',previous_decision:{status:'same',preferred_job:'b',changed_job:'b'}},'a'),/other listing was kept.*other listing changed/);
assert.equal(describe({status:'same',previous_decision:{status:'same'}},'a'),null);
assert.equal(describe({status:'pending'},'a'),null);
assert.match(describe({status:'pending',previous_decision:{status:'different',changed_job:'a',change_kind:'application_route'}},'b'),/application link for the other listing changed/);

const start=source.indexOf('function duplicateReviewEvidence(');
const end=source.indexOf('\nfunction duplicateReview(',start);
assert.ok(start>=0 && end>start);
function element(tag,text='',className=''){
 return {tag,className,textContent:text,children:[],listeners:{},append(...nodes){this.children.push(...nodes);},addEventListener(event,fn){this.listeners[event]=fn;}};
}
const first={id:'first',title:'Primary listing',employer:'Fixture'};
const second={id:'second',title:'Other listing',employer:'Fixture'};
const requests=[], opened=[];
const calendar = source.slice(source.indexOf('function listingCalendarTime('),source.indexOf('function inspectedListingDeadlineNotice('));
const row=vm.runInNewContext(`${calendar}
${source.slice(start,end)}; Object.assign(duplicateReviewPair,{item:duplicateReviewItem})`,{
 element,URL,
 openJobDetails:(id)=>opened.push(id),
 priorDuplicateDecisionText:describe,
 duplicateComparison:()=>({compare:element('button'),resultBox:element('div')}),
 api:async(path,body)=>requests.push({path,body:JSON.parse(JSON.stringify(body))}),
 notify:()=>{},
 refresh:async()=>{},
});
(async()=>{
 const panel=row(first,{job_a:'first',job_b:'second',status:'pending',reason:'Fixture',revision:17,other:second});
 assert.match(panel.children[0].textContent,/Are these the same job/);
 const related = value => row(first,{job_a:'first',job_b:'second',status:'pending',reason:'Fixture',
   publisher_relationship:value,revision:17,other:second});
 const posted=related('same_posting');
 assert.equal(posted.children[1].children[0].textContent,'Two links to the same posting');
 assert.match(posted.children[1].children[1].textContent,/role, location or dates/);
 const reused=related('shared_application_link');
 assert.equal(reused.children[1].children[0].textContent,'Several listings use this page');
 const link=related('application_link');
 assert.match(link.children[1].children[1].textContent,/application link.*other saved address/);
 const shared=related('shared_job'),distinct=related('distinct_jobs');
 assert.equal(shared.children[1].children[0].textContent,'Shared job record');
 assert.match(shared.children[1].children[1].textContent,/own application/);
 assert.equal(distinct.children[1].children[0].textContent,'Separate job records');
 assert.equal(distinct.children[2].tag,'table');
 for(const value of [null,undefined,'different','shared_job '])assert.equal(related(value).children[1].tag,'table');
 const candidate={job_a:'first',job_b:'second',status:'pending',revision:17,reason:'Fixture',
   publisher_relationship:'distinct_jobs',other:second};
 const summary=row.item(first,candidate,{},2);
 assert.equal(summary.tag,'details');
 assert.equal(summary.children[0].children[1].textContent,'Separate records');
 assert.equal(row.item(first,{...candidate,publisher_relationship:null},{},2).children[0].children.length,1);
 assert.equal(summary.children[1].tag,'article');
 assert.equal(row.item(first,candidate,{},1).tag,'article');
 for(const patch of [{previous_decision:{status:'different'}},{other:first},{status:'same'}]){
   assert.equal(row.item(first,{...candidate,...patch},{},2).tag,'article');
 }
 const actions=panel.children.find(node=>node.tag==='div' && node.children.length===3);
 await actions.children.find(node=>node.textContent==='Same job, keep this listing').listeners.click();
 assert.deepEqual(requests,[{path:'/api/duplicates/decide',body:{keep_or_first:'first',other:'second',same:true,revision:17}}]);
 const dated=row({...first,source:'ashby',posted_at:'1704067200',first_seen:'1704153600',last_seen:'1704240000'},{job_a:'first',job_b:'second',status:'pending',reason:'Fixture',revision:17,other:{...second,source:'jobicy',posted_at:'1706745600',first_seen:'invalid',last_seen:null}});
 const facts = panel => {
  const table=panel.children.find(n=>n.tag==='table');
  assert.equal(table.children[0].tag,'caption');
  const columns=table.children[1].children[0].children;
  assert.ok(columns.every(n=>n.scope==='col'));
  assert.deepEqual(columns.map(n=>n.textContent),['Details','This job','Other job']);
  const result={};
  for(const entry of table.children[2].children){
   const [label,a,b]=entry.children;
   assert.equal(label.scope,'row');
   result[label.textContent]=[a.textContent,b.textContent];
  }
  return result;
 };
 const dates=facts(dated);
 assert.deepEqual(dates.Source,['Ashby','Jobicy']);
 assert.deepEqual(dates.Posted,['2024-01-01','2024-02-01']);
 assert.deepEqual(dates['First seen'],['2024-01-02','Not stated']);
 assert.deepEqual(dates['Last seen'],['2024-01-03','Not stated']);
 assert.deepEqual(dates.Title,['Primary listing','Other listing']);
 assert.ok(dated.children.some(n=>n.textContent.includes('Dates use UTC')));
 // A missing value is never evidence of agreement or disagreement.
 const compared = row({...first,canonical_url:'https://careers.example.invalid/jobs?private=1',location:'London',requisition_id:'0001'},
   {...candidate,other:{...second,location:'London ',requisition_id:'0001',canonical_url:'https://example.invalid/role',posted_at:'2026-03-22'}});
 const rows = compared.children.find(node=>node.tag==='table').children[2].children;
 const style = key=>rows.find(r=>r.children[0].textContent===key).className;
 assert.equal(style('Title'),'fact-different');
 assert.equal(style('Location'),'fact-same');
 assert.equal(style('Company'),'');
 assert.equal(style('Job ID'),'');
 assert.equal(style('Posted'),'');
 assert.equal(style('First seen'),'fact-empty');
 assert.equal(style('Website'),'fact-different fact-site');
 assert.deepEqual(facts(compared).Website,['careers.example.invalid','example.invalid']);
 assert.equal(facts(row({...first,canonical_url:'file:///private'},candidate)).Website,undefined);
 const more=compared.children.find(node=>node.textContent==='Show all rows');
 assert.equal(more.ariaExpanded,'false');
 more.listeners.click();
 assert.equal(more.ariaExpanded,'true');
 more.listeners.click();
 assert.equal(more.ariaExpanded,'false');
 assert.equal(requests.length,1);
 const publication=(a,b)=>facts(row({...first,posted_at:a},{job_a:'first',job_b:'second',status:'pending',revision:17,reason:'Fixture',other:{...second,posted_at:b}})).Posted;
 assert.deepEqual(publication('2026-03-22T23:59:59-05:00','unix:1706745600000'),['2026-03-23','2024-02-01']);
 assert.deepEqual(publication('2024-02-29','2026-10-10T00:01:00+02:00'),['2024-02-29','2026-10-09']);
 for(const value of ['2025-02-29','2026-11-31','2026-10-10T10:20','unix:123','1706745600000','0','malformed']) {
  assert.deepEqual(publication(value,null),['Not stated','Not stated']);
 }
 const details=dated.children.find(n=>n.tag==='details');
 assert.equal(details.children[1].textContent,'Fixture');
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
 const pages=[];
 const render=vm.runInNewContext(source.slice(end,source.indexOf('\nfunction filteredJobRows(',end))+';duplicateReview',{
  element:(...args)=>Object.assign(element(...args),{
   dataset:{},isConnected:true,setAttribute(key,value){this[key]=value;},getAttribute(key){return this[key];},
   replaceChildren(...nodes){this.children=nodes;},
  }),
  duplicateReviewItem(job,pair){
   return {id:pair.job_b, matches:selector=>selector==='details.duplicate-item' && pair.status==='pending' && !pair.previous_decision};
  },
  api:async(path,body)=>{
   assert.equal(path,'/api/duplicates/review-page');
   pages.push(body.after);
   const item=(id,title,patch)=>({...candidate,job_b:id,other:{id,title},...patch});
   if (body.after === 'last') return {
    pairs:[item('last','Other'),item('tie','Other')],total:14,next_cursor:null,
   };
   const pairs=body.after?[
    item('no-signal','Other',{score:100}),
    item('invalid','Other',{title_overlap:101}),
    item('low','Team listing',{score:100,title_overlap:50}),
    item('high','Primary Listing II',{score:0,title_overlap:80}),
    item('malformed','Other',{title_overlap:'100'}),
    item('tied','Listing Primary II',{title_overlap:80}),
    item('normalized','Listing Primary',{title_overlap:100}),
   ]:[
    item('near','Primary listing II',{title_overlap:100}),item('changed',first.title,{previous_decision:{status:'different'}}),
    item('saved',first.title,{status:'same'}),item('exact',first.title),item('also',first.title+' '),
   ];
   return {pairs,total:14,next_cursor:body.after?'last':'cursor'};
  },
 });
 const review=render(first,false);
 const [,controls,list]=review.children;
 const [,order,,next,reload]=controls.children;
 await reload.listeners.click();
 await new Promise(resolve=>setImmediate(resolve));
 const original=list.children.slice();
 assert.equal(order.hidden,false);
 order.listeners.click();
 assert.deepEqual(Array.from(list.children,x=>x.id),['exact','changed','saved','also','near']);
 assert.equal(order['aria-pressed'],'true');
 assert.equal(list.children[0],original[3]);
 order.listeners.click();
 assert.deepEqual(list.children,original);
 await next.listeners.click();
 assert.equal(order.hidden,false);
 assert.equal(order.textContent,'Similar titles first on this page');
 const changes=list.children.slice();
 order.listeners.click();
 assert.deepEqual(Array.from(list.children,x=>x.id),['normalized','high','tied','low','no-signal','invalid','malformed']);
 assert.equal(list.children[0],changes[6]);
 order.listeners.click();
 assert.deepEqual(list.children,changes);
 await next.listeners.click();
 assert.equal(order.hidden,true);
 assert.deepEqual(pages,[null,'cursor','last']);
 console.log('Duplicate review context checks passed.');
})().catch(error=>{console.error(error);process.exitCode=1;});
