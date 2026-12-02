const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const requestStart = source.indexOf('function listingEvidenceRequest(');
const start = source.indexOf('function showListingEmailLinks(');
const listingEvidenceRequest = vm.runInNewContext(`(${source.slice(requestStart,start)})`);
const end = source.indexOf('\nfunction ', start);
assert.ok(start >= 0 && end > start);
function element(tag, text = '') { return {tag,text,children:[],isConnected:true,append(...items){this.children.push(...items)},replaceChildren(...items){this.children=items},addEventListener(_type,handler){this.handler=handler},setAttribute(){},removeAttribute(){}}; }
const calls=[],requests=[],notices=[],storage=new Map();
const selectedContact={address:'jobs@example.org',label:'Page text',page_text_excerpt:'To apply, email jobs@example.org'};
let availableContacts=[selectedContact];
let result={address:'jobs@example.org',purpose:'application',evidence:'To apply, email jobs@example.org',verification:'agreed'};
const context={element,listingEvidenceRequest,notify:notice=>notices.push(notice),showEmailDraft:(...args)=>calls.push(args),setTimeout:fn=>fn(),sessionStorage:{getItem:key=>storage.get(key)||null,setItem:(key,value)=>storage.set(key,value),removeItem:key=>storage.delete(key)},api:async(path,body)=>{requests.push([path,body]);if(path==='/api/listing-salary-evidence')return {email_links:{status:'captured',contacts:availableContacts}};if(path.endsWith('pending'))return {active:false};if(path.endsWith('start'))return {task_id:'fixture-task'};return {status:'complete',job_id:'fixture',advice:{items:[result]}};}};
vm.runInNewContext(source.slice(start,end),context);
const panel=element('div'),job={id:'fixture'};
context.showListingEmailLinks(panel,{matches_current_url:false,extraction_provenance:{matches_current_listing:false},email_links:{status:'captured',contacts:[selectedContact],omitted:1,text_status:'truncated'}},job);
const text=panel.children.flatMap(item=>[item.text,...item.children.map(child=>child.text)]).join('\n');
assert.match(text,/unverified contacts/);
assert.match(text,/may not match/);
assert.match(text,/Some page links/);
assert.match(text,/To apply, email jobs@example.org/);
assert.match(text,/page text was truncated/);
assert.equal(calls.length,0);
const saved=element('div');
context.showListingEmailLinks(saved,{email_links:{status:'captured',contacts:[{address:'jobs@example.org',source:'saved_listing',excerpt_source:'saved_listing',page_text_excerpt:'Apply to jobs@example.org'}]}},job);
const savedText=saved.children.flatMap(item=>[item.text,...item.children.map(child=>child.text)]).join('\n');
assert.match(savedText,/Saved description: Apply/);
assert.match(savedText,/supplied by a job board/);
assert.doesNotMatch(savedText,/may not match the current listing/);
assert.equal(calls.length,0);
const current=element('div');
context.showListingEmailLinks(current,{
  matches_current_url:false,
  extraction_provenance:{matches_current_listing:false},
  email_links:{
    status:'captured',page_capture_matches_url:true,page_capture_matches_current_listing:true,
    page_capture_at:Date.parse('2026-12-01T00:00:00Z')/1000,
    contacts:[{address:'current@example.org',source:'page_text'}]
  }
},job);
assert.ok(current.children.some(item=>item.text==='Page contacts captured 2026-12-01 UTC.'));
assert.ok(current.children.every(item=>!/may not match/.test(item.text)));

const historical=element('div');
context.showListingEmailLinks(historical,{
  email_links:{status:'unavailable',page_capture_review:'historical',contacts:[]}
},job);
assert.ok(historical.children.some(item=>/Earlier page contacts remain/.test(item.text)));
assert.ok(historical.children.every(item=>item.tag!=='button'&&!item.children.some(child=>child.tag==='button')));

const conflict=element('div');
context.showListingEmailLinks(conflict,{
  email_links:{
    status:'captured',page_capture_review:'identity_conflict',
    contacts:[{address:'description@example.org',source:'saved_listing',excerpt_source:'saved_listing'}]
  }
},job);
assert.ok(conflict.children.some(item=>/another title, employer or requisition/.test(item.text)));
assert.ok(conflict.children.some(item=>item.children.some(child=>child.text==='description@example.org')));

const button=panel.children.flatMap(item=>item.children).find(item=>item.tag==='button');
(async()=>{
  await Promise.all([button.handler(),button.handler()]);
  assert.equal(calls.length,1);
  assert.equal(calls[0][0],job);
  assert.equal(calls[0][1],null);
  assert.equal(calls[0][2],'jobs@example.org');
  availableContacts=[{...selectedContact,page_text_excerpt:'Supplier inquiries: jobs@example.org'}];
  await button.handler();
  assert.equal(calls.length,1);
  assert.match(notices[0],/saved contact changed/);
  availableContacts=[];
  await button.handler();
  assert.equal(calls.length,1);
  assert.match(notices[1],/saved contact changed/);
  assert.deepEqual(requests.splice(0).map(item=>item[0]),Array(3).fill('/api/listing-salary-evidence'));
  const suggest=panel.children.find(item=>item.text==='Suggest contact purposes with local AI');
  await suggest.handler();
  assert.deepEqual(requests.map(item=>item[0]),['/api/listing-contacts/pending','/api/listing-contacts/start','/api/listing-contacts/status']);
  const advice=panel.children.find(item=>item.children.some(child=>child.text?.includes('Local AI suggestions')));
  assert.ok(advice.children.some(item=>item.text.includes('May be intended')));
  assert.ok(advice.children.some(item=>item.text.includes('Two local checks agreed')));
  result={address:'jobs@example.org',purpose:'uncertain',evidence:'To apply, email jobs@example.org',verification:'disagreed'};
  await suggest.handler();
  assert.ok(advice.children.some(item=>item.text.includes('checks disagreed')));
  assert.ok(advice.children.some(item=>item.text.includes('Purpose uncertain')));
  result={address:'updated@example.org',purpose:'application',evidence:'Apply to updated@example.org',verification:'agreed'};
  await suggest.handler();
  assert.ok(advice.children.some(item=>item.text.includes('saved contact inventory changed')));
  assert.ok(advice.children.every(item=>!item.text.includes('updated@example.org')));
  assert.equal(calls.length,1);
  console.log('Listing email link UI checks passed.');
})().catch(error=>{console.error(error);process.exitCode=1;});
