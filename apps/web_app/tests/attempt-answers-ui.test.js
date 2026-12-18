const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('function renderAttemptAnswers(');
const end = source.indexOf('\nfunction ', start);
assert.ok(start >= 0 && end > start);
function element(tag, text = '') { return {tag, text, classList:{add(){}}, dataset:{}, attributes:{}, setAttribute(name,value){this.attributes[name]=value;}, getAttribute(name){return this.attributes[name]??null;}, removeAttribute(name){delete this.attributes[name];}, remove(){}, contains(){return false;}, children: [], get childNodes(){return this.children;}, append(...items) { this.children.push(...items); }, replaceChildren(...items) { this.children = items; }, addEventListener(event,fn) { this[event]=fn; }}; }
const context = {element, document:{activeElement:null}};
const owner = source.match(/^function beginAttemptPageRead\([^]*?^}/m)?.[0];
const paging = source.match(/^function appendAttemptPageControls\([^]*?^}/m)?.[0];
assert.ok(owner && paging);
vm.runInNewContext(`const attemptPageReadOwners = new WeakMap();\n${owner}\n${paging}\n${source.slice(start, end)}`, context);
const panel = element('div');
context.renderAttemptAnswers(panel, {available:true, unreadable:1, truncated:false, items:[
  {file:'answers/0000.json', data:{type:'fields_inspected',origin:'https://example.invalid',fields:[{question:'Work authorization',required:true,sensitive:true,field_type:{select:{options:['Yes','No']}}}],omitted:2}},
  {file:'answers/0001.json', data:{type:'fields_requested', fields:[{question:'Name',value:{text:'Fictional Candidate'}},{question:'Employer',value:{text:'Fictional Co'},source_career_history:{version:1,entry_label:'Engineer at Fictional Co',component:'employer',current_entry_status:'entry_changed_or_unchecked'}},{question:'Cover letter',value:{text:'Edited letter'},source_cover_letter_draft:{edited:true}}]}},
  {file:'answers/0002.json', data:{type:'fill_incomplete',answer_file:'answers/0001.json',completed_commands:[{label:'Name',verified:true},{label:'Email',verified:false},{label:'Legacy'}]}}
]});
const text = panel.children.flatMap(item => [item.text, ...item.children.map(child => child.text)]).join('\n');
assert.match(text, /Fictional Candidate/);
assert.match(text, /Name: Fictional Candidate/);
assert.match(text, /answer was edited/);
assert.match(text, /evidence applies only to the original text/);
assert.doesNotMatch(text, /\{"text"/);
assert.match(text, /Fill interrupted/);
assert.match(text, /current values are unconfirmed/);
assert.match(text, /Name · immediate readback matched/);
assert.match(text, /Email · immediate readback unconfirmed/);
assert.match(text, /Legacy · immediate readback not recorded/);
assert.match(text, /1 unreadable/);
context.renderAttemptAnswers(panel, {available:false,items:[]});
assert.ok(panel.children.some(item => item.text.includes('older attempt')));

context.renderAttemptAnswers(panel, {available:true,items:[],preparation:{items:[
  {entry_index:1,label:'Email',matched_at_capture:true},
  {entry_index:2,label:'Country',matched_at_capture:false}
],unreadable:1,truncated:false}});
const preparation = panel.children.flatMap(item => [item.text, ...item.children.map(child => child.text)]).join('\n');
assert.match(preparation, /Saved preparation entries/);
assert.match(preparation, /do not confirm submission/);
assert.doesNotMatch(preparation, /See the review summary/);
assert.match(preparation, /Email · Visual and form checks matched at capture/);
assert.match(preparation, /Country · Needs review at capture/);
assert.match(preparation, /1 unreadable/);
assert.doesNotMatch(preparation, /No answer snapshots/);
console.log('Answer history UI checks passed.');

assert.match(text, /Work authorization · required · sensitive or review required/);
assert.match(text, /2 questions were omitted/);
assert.match(text, /Page origin: https:\/\/example.invalid/);
assert.match(text, /Available choices: Yes · No/);

(async()=>{const calls=[];context.api=async(path,body)=>{calls.push(body.after);return {available:true,items:[{data:{type:'fields_inspected',fields:[{question:`Question ${body.after}`}]}}],next_after:body.after===0?64:null}};await context.loadAttemptAnswers(panel,'job','attempt');assert.match(panel.children[1].children[2].text,/Question 0/);await panel.children.find(item=>item.text==='Next history page').click();assert.match(panel.children[1].children[2].text,/Question 64/);await panel.children.find(item=>item.text==='First history page').click();assert.deepEqual(calls,[0,64,0]);console.log('Answer history paging checks passed.');})().catch(error=>{console.error(error);process.exitCode=1});

assert.match(text,/Saved history: Engineer at Fictional Co/);
assert.match(text,/does not independently verify the experience/);

assert.match(text,/source entry changed or is no longer checked/);
assert.match(text,/recorded answer is preserved/);
