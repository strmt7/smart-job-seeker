const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('function createFormTextEditor(');
const end = source.indexOf('let officePathRevision=', start);
const numberHelper = source.split('\n').find(line => line.startsWith('function isNumberField('));
const payload = source.split('\n').find(line => line.startsWith('function formAnswerPayload('));
assert.ok(start >= 0 && end > start && numberHelper && payload);

function node(tag, text = '', className = '') {
  return {
    tag, textContent: text, className, value: '', checked: false,
    children: [], attributes: {}, listeners: {},
    append(...children) { this.children.push(...children); },
    replaceChildren(...children) { this.children = children; },
    setAttribute(key, value) { this.attributes[key] = value; },
    addEventListener(name, listener) { this.listeners[name] = listener; },
    emit(name) { this.listeners[name]?.(); },
  };
}
const notices = [];
const ctx = {
  document: {createElement: tag => node(tag), createTextNode: text => node('#text', text)},
  element: node,
  Option: function (text, value) { Object.assign(this, node('option', text), {value}); },
  notify: text => notices.push(text),
  formPatternNotice: () => '', formEditorNotice: () => '',
  formFieldManualNotice: field => `Manual: ${field.label}`,
  attachFormLengthCounter: () => {}, attachNumberConstraints: () => {},
  preselectFormSuggestion: (selector, repeated) => !repeated.includes(selector),
  profileValuePicker: () => null,
  checkboxEvidenceControl: () => node('div','Checkbox evidence'),
  savedCoverLetterControl: () => node('details','Saved cover-letter draft'),
};
vm.createContext(ctx);
vm.runInContext(`${numberHelper}\n${payload}\n${source.slice(start,end)}`, ctx);

const fields = [
  {selector: '#first', label: 'First', field_type: {select: {options: ['A','B']}}},
  {selector: '#repeat', label: 'Repeat', field_type: {radio: {options: ['A','B']}}},
  {selector: '#text', label: 'Summary', field_type: 'text_area'},
  {selector: '#check', label: 'Check', field_type: 'checkbox'},
  {selector: '#manual', label: 'Manual', field_type: 'unsupported'},
];
const suggestions = [
  {field_selector: '#first', value: {text:'A'}},
  {field_selector: '#first', value: {text:'B'}},
  {field_selector: '#repeat', value: {text:'B'}},
];
const panel = node('div');
const result = {fields, suggestions, repeated_label_selectors: ['#repeat'], session_id:'fixture'};
const editors = ctx.appendFormFieldEditors(panel, {id:'fixture-job'}, result, {profile:{}});
assert.deepEqual(Array.from(editors.selections, item => item.box.value), ['#first','#repeat']);
assert.equal(editors.desiredSelection('#first'), 'A');
const fresh = ctx.appendFormFieldEditors(node('div'),{}, {...result,requires_selection:true}, {profile:{}});
assert.ok(fresh.selections.every(item => !item.box.checked));
assert.equal(fresh.desiredSelection('#first'), '');
fresh.selections[0].box.checked = true;
assert.equal(fresh.desiredSelection('#first'), 'A');
assert.equal(fresh.desiredSelection('#repeat'), '');
assert.equal(editors.desiredSelection('#repeat'), '');
editors.selections[1].input.value = 'A';
editors.selections[1].input.emit('input');
assert.equal(editors.desiredSelection('#repeat'), 'A');
assert.deepEqual(Array.from(editors.manualAnswers, item => item.selector), ['#text','#check']);
assert.equal(editors.manualAnswers[0].input.placeholder, 'Leave blank to handle manually');
assert.ok(panel.children.some(child => child.textContent === 'Saved cover-letter draft'));
assert.ok(panel.children.some(child => child.textContent === 'Manual: Manual'));
assert.equal(editors.desiredSelection('#manual'), '');
assert.deepEqual(editors.manualAnswers[1].input.children.map(option=>option.value), ['','true','false']);

// 105 options include a rejected 101st selection, page changes and hidden selections.
const multiField = {selector:'#multi',label:'Skills',field_type:{multi_select:{options:Array.from({length:105},(_,index)=>`Option ${String(index).padStart(3,'0')}`)}}};
const multi = ctx.appendFormFieldEditors(node('div'),{}, {fields:[multiField],suggestions:[],session_id:'fixture'}, {profile:{}});
const input = multi.manualAnswers[0].input;
const [filter,count,summary,list,paging] = input.children;
assert.equal(count.attributes.role, 'status');
assert.equal(summary.attributes.role, undefined);
const [previous,next] = paging.children;
const toggle = (index, checked) => {
  const box = list.children[index].children[0];
  box.checked = checked;
  box.emit('change');
  return box;
};
assert.equal(list.children.length,40);
assert.equal(previous.disabled,true);
for(let i=0;i<40;i++) toggle(i,true);
next.emit('click');
for(let i=0;i<40;i++) toggle(i,true);
next.emit('click');
for(let i=0;i<20;i++) toggle(i,true);
assert.equal(input._selected.size,100);
assert.equal(toggle(20,true).checked,false);
assert.deepEqual(notices,['Select at most 100 options for one field']);
assert.equal(count.textContent,'Showing 81–105 of 105 choices · 100 selected');
filter.value = 'Option 000';
filter.emit('input');
assert.equal(list.children.length,1);
assert.equal(list.children[0].children[0].value,'Option 000');
assert.equal(list.children[0].children[0].checked,true);
toggle(0,false);
assert.equal(input._selected.size,99);
assert.ok(!summary.textContent.includes('Option 000'));
filter.value='no match';
filter.emit('input');
assert.equal(count.textContent,'Showing 0–0 of 0 choices · 99 selected');
filter.value='';
filter.emit('input');
assert.equal(list.children.length,40);
assert.equal(list.children[0].children[0].checked,false);
const selected = JSON.parse(multi.desiredSelection('#multi'));
assert.equal(selected.length,99);
assert.equal(selected[0],'Option 001');
assert.equal(selected[98],'Option 099');
assert.deepEqual(JSON.parse(JSON.stringify(ctx.formAnswerPayload(multi.manualAnswers[0]))),{selector:'#multi',value:selected});

// Selector indexes read each mapping once, even across an entire captured inventory.
let selectorReads = 0;
const indexedFields = Array.from({length:200},(_,i)=>({selector:`#field-${i}`,label:`Field ${i}`,field_type:'date'}));
const indexedSuggestions = indexedFields.slice().reverse().map(field=>({
  get field_selector(){selectorReads++;return field.selector;},
  value:{date:'2026-12-06'}
}));
const indexed = ctx.appendFormFieldEditors(node('div'),{}, {fields:indexedFields,suggestions:indexedSuggestions,repeated_label_selectors:[]}, {profile:{}});
assert.equal(selectorReads,200);
assert.deepEqual(Array.from(indexed.selections,item=>item.box.value),indexedFields.map(field=>field.selector));
function checkReinspectionNotes() {
  const priorFields = ['Institution','Employer','Sensitive'].map((label,index)=>({
    label,selector:'#'+index,field_type:'text',sensitive:index===2,context:{sections:[{id:'old',label:'Earlier role'}]}
  }));
  const priorInputs = priorFields.map(()=>node('input'));
  const edits = new Map();
  ctx.trackManualEdits(edits,priorFields,[{selector:'#0',input:priorInputs[0]},{selector:'#2',input:priorInputs[2]}],
    [{box:{value:'#1'},input:priorInputs[1],original:'Original'}]);
  assert.equal(priorInputs[2].listeners.input,undefined);
  function edit(index,value,isTrusted=true) {
    priorInputs[index].value=value;
    priorInputs[index].listeners.input({isTrusted});
  }
  edit(0,'Model answer',false);
  edit(1,'Original');
  assert.equal(edits.size,0);
  edit(0,'First correction');
  edit(0,'');
  edit(1,'Corrected');
  edit(1,'Original');
  assert.equal(edits.size,0);
  edit(0,'<b>Manual correction</b>');
  const prior={jobId:'original',origin:'https://fixture.invalid',manualEdits:edits,fields:priorFields};
  const next={origin:prior.origin,review_mode:'active',fields:[]};
  const notesPanel=node('div');
  for (const [result,job] of [[next,'other'],[{...next,origin:'https://other.invalid'},'original'],
    [{...next,review_mode:'inspect_again'},'original']]) {
    assert.equal(ctx.appendEarlierEdits(notesPanel,prior,result,job),false);
  }
  assert.equal(notesPanel.children.length,0);
  assert.equal(ctx.appendEarlierEdits(notesPanel,prior,next,'original'),true);
  const notes=notesPanel.children[0];
  assert.equal(notes.tag,'details');
  assert.equal(notes.children[2].textContent,'Earlier field 1 · Earlier role › Institution');
  assert.equal(notes.children[3].textContent,'<b>Manual correction</b>');
  assert.deepEqual(next.fields,[]);
  edit(0,'Automatic replacement',false);
  assert.equal(edits.size,0);
}
checkReinspectionNotes();
console.log('Form editor ownership, first-match suggestions, selection cap, filtering and ordered indexing passed.');
