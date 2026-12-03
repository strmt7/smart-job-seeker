const assert=require('node:assert/strict');
const fs=require('node:fs');
const vm=require('node:vm');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
const candidate = source.slice(source.indexOf('function webCandidate('), source.indexOf('\nlet webSearchFollowing'));
const sponsored = source.split('\n').find(line => line.startsWith('function sponsoredMarkerMessage('));
assert.ok(sponsored);
const start=source.indexOf('function renderWebBatch('),end=source.indexOf('\nfunction webBatchSummary(',start);
assert.ok(candidate && start>=0 && end>start);
function node(tag,text=''){return {tag,textContent:text,children:[],listeners:{},append(...items){this.children.push(...items);},replaceChildren(...items){this.children=[...items];},addEventListener(event,fn){this.listeners[event]=fn;},setAttribute(){}};}
const panel=node('div'),selected=new Map(),notices=[];
const context={selectedCandidates:selected,candidateSelectionReady:true,lastRenderedWebBatch:null,queueCandidateSelectionSave(){},webBatchPage:0,element:node,searchCoverage:()=>'',repeatedCandidateDetails:()=>null,notify:text=>notices.push(text),updateCandidateSelection(){},document:{querySelector:()=>panel,createElement:tag=>node(tag),createTextNode:text=>node('text',text)}};
const render=vm.runInNewContext(`${sponsored}\n${candidate}\n${source.slice(start,end)}\nrenderWebBatch`,context);
const items=Array.from({length:120},(_,i)=>({url:`https://example.test/${i}`,title:`Role ${i}`,snippet:''}));
Object.assign(items[0],{title:'Untitled result from example.test',title_missing:true,engines:['fixture'],published_date:'2026-10-01',indexed_date:'2026-10-04',alternative_published_dates:['2026-10-02'],engines_limited:false,dates_limited:true});
items[1].indexed_date='2026-10-01';
const batch={groups:[{query:'roles',page:1,data:{results:items}},{query:'other',page:2,data:{results:[],repeated_references:[{url:'https://example.test/0',title:'Fictional role',title_missing:false,snippet:'Later fictional summary',engines:['second'],published_date:'2026-10-03',provider_sponsored_marker:true},{url:'https://example.test/1',title:'Alternative title',title_missing:false,indexed_date:'2026-10-02'},{url:'https://example.test/unrelated',engines:['wrong']}],repeated_references_omitted:1}}]};
function select(){const controls=panel.children[0],button=controls.children.find(item=>item.textContent==='Select this page');button.listeners.click();}
render(batch);const firstCard=panel.children.find(item=>item.tag==='article' && item.children.some(child=>child.href==='https://example.test/0'));assert.equal(firstCard.children[2].textContent,'Later fictional summary');assert.ok(firstCard.children.some(child=>child.textContent.includes('advertising or job sponsorship')));assert.equal(items[0].snippet,'');select();assert.equal(selected.size,40);assert.equal(selected.get('https://example.test/0').title,'Fictional role');assert.equal(selected.get('https://example.test/1').title,'Role 1');assert.equal(items[0].title_missing,true);assert.equal(JSON.stringify(selected.get('https://example.test/0').search_context),JSON.stringify({engines:['fixture','second'],published_date:'2026-10-01',indexed_date:'2026-10-04',alternative_published_dates:['2026-10-02','2026-10-03'],engines_limited:false,dates_limited:true,coverage_limited:true,provider_sponsored_marker:true}));assert.deepEqual(items[0].engines,['fixture']);
assert.equal(selected.get('https://example.test/1').search_context.indexed_date,'2026-10-01');assert.deepEqual(Array.from(selected.get('https://example.test/1').search_context.alternative_indexed_dates),['2026-10-02']);assert.equal(selected.get('https://example.test/1').search_context.dates_limited,false);
context.webBatchPage=1;render(batch);select();assert.equal(selected.size,80);
context.webBatchPage=2;render(batch);select();assert.equal(selected.size,100);assert.match(notices[0],/20 listings were not selected/);
const clear=panel.children[0].children.find(item=>item.textContent==='Clear selected listings');clear.listeners.click();assert.equal(selected.size,0);
context.webBatchPage=0;
const retried={priorGroups:[{query:'earlier',page:1,data:{results:[{url:'https://example.test/prior',title:'Earlier',snippet:'',engines:['first']}]}}],groups:[{query:'retry',page:2,data:{results:[{url:'https://example.test/prior',title:'Alternative title',snippet:'Later report',engines:['second']},{url:'https://example.test/new',title:'New',snippet:''}]}}]};
render(retried);
assert.ok(panel.children.some(item=>item.textContent.includes('Earlier results are retained')));
assert.ok(panel.children.some(item=>item.tag==='article' && item.children.some(child=>child.href==='https://example.test/prior')));
assert.ok(panel.children.some(item=>item.tag==='article' && item.children.some(child=>child.href==='https://example.test/new')));
assert.equal(panel.children.filter(item=>item.tag==='article').length,2);
const prior=panel.children.find(item=>item.tag==='article' && item.children.some(child=>child.href==='https://example.test/prior'));
assert.ok(prior.children.some(item=>item.textContent.includes('first, second')));
assert.equal(retried.groups[0].data.results.length,2);
assert.equal(retried.groups.length,1);
assert.ok(source.includes('pending.items.length<=100'));
for(const [reported,expected] of [[0,false],[2,true],[null,true]]){
 selected.clear();context.webBatchPage=0;
 const data={results:[{url:'https://example.test/coverage',title:'Role',snippet:''}],unresponsive_engines:reported};
 render({groups:[{query:'coverage',page:1,data}]});select();
 assert.equal(selected.get('https://example.test/coverage').search_context.coverage_limited,expected);
}
for(const state of [{inProgress:true},{recovery:{status:'complete',coverage:{unattempted_pages:1}}},{recovery:{status:'complete',limit_reached:true}},{recovery:{recovered_partial:true}}]){
 selected.clear();context.webBatchPage=0;
 render({...state,groups:[{query:'coverage',page:1,data:{results:[{url:'https://example.test/partial',title:'Role',snippet:''}],unresponsive_engines:0}}]});select();
 assert.equal(selected.get('https://example.test/partial').search_context.coverage_limited,true);
}
console.log('Web candidate page selection checks passed.');
