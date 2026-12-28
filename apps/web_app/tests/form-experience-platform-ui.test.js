const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

const html = fs.readFileSync('apps/web_app/web/index.html', 'utf8');
const form = html.match(/<form id="experience-form"[\s\S]*?<\/form>/);
assert.ok(form, 'experience form exists');
assert.match(form[0], /<option value="workable">Workable<\/option>/);
assert.match(form[0], /<input type="date" name="expires_on"/);

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf("const experiencePanel=document.querySelector('#experience-panel');");
assert.ok(start >= 0);
const requests = [];
const mockDocument={activeElement:null};
const control = (type='',text='') => ({type, textContent:text, children:[], attributes:{}, disabled:false, checked:false, value:'',
 addEventListener(event, cb){ this[event]=cb; }, replaceChildren(){ this.children=[]; },
 append(...children){ this.children.push(...children); }, reportValidity(){return true;},
 setAttribute(name,value){this.attributes[name]=value;}, removeAttribute(name){delete this.attributes[name];},
 focus(){mockDocument.activeElement=this;},
});
const controls = new Map();
const get = key => { if(!controls.has(key)) controls.set(key, control()); return controls.get(key); };
Object.assign(mockDocument,{querySelector:get,createElement:control});
const panel=get('#experience-panel');
panel.open=true;
panel.querySelector=get;
const formControl = get('#experience-form');
formControl.elements = {confirmed:control(), use_note_in_model:control(), note:control(), expires_on:control()};
// Read the actual editor choices so saved cards stay aligned with the form.
for(const [,name,body] of form[0].matchAll(/<select name="([^"]+)">([\s\S]*?)<\/select>/g)){
 formControl.elements[name]={options:Array.from(body.matchAll(/<option value="([^"]*)">([^<]+)<\/option>/g),
  ([,value,textContent])=>({value,textContent,cloneNode:()=>({value,textContent})}))};
}
const editorOf=row=>row.children.find(item=>item.type==='details');
const saveNote=control();
formControl.querySelector = () => saveNote;
formControl.querySelectorAll = () => [saveNote,...Object.values(formControl.elements)];
const data = new Map([['stage','enter_information'],['control','text'],['platform','workable'],['observation','ambiguous_label'],['response','inspect_context'],['outcome','unknown'],['confirmed','on']]);
class FormDataStub { get(key){ return data.get(key) ?? null; } has(key){ return data.has(key); } }
let listed = {experiences:[],as_of:0};
let delayChange=false, changeResponse, delayLists=false;
const listResponses=[];
const context = {TextEncoder,document:mockDocument, FormData:FormDataStub,
 api:async(path, payload)=>{
  requests.push({path,payload});
  if(delayChange&&path==='/api/form-experiences/correct-expiry')return new Promise(resolve=>{changeResponse=resolve;});
  if(delayLists&&path==='/api/form-experiences/list')return new Promise(resolve=>{listResponses.push(resolve);});
  return listed;
 }, element:control, window:{confirm:()=>true}};
vm.runInNewContext(source.slice(start), context);
(async()=>{
 assert.equal(context.formNoteDetails(' Αθήνα ',false).note,'Αθήνα');
 assert.throws(()=>context.formNoteDetails('Π'.repeat(257),true),/Shorten/);
 assert.throws(()=>context.formNoteDetails('A\nB',false),/one line/);
 assert.throws(()=>context.formNoteDetails(' ',true),/uncheck/);
 await get('#experience-related').click();
 assert.equal(requests[0].payload.platform, 'workable');
 data.delete('confirmed');
 await formControl.submit({preventDefault(){}});
 assert.ok(!requests.some(request => request.path === '/api/form-experiences/save'));
 data.set('confirmed','on');
 const savingNote=formControl.submit({preventDefault(){}});
 assert.equal(saveNote.disabled,true);
 await formControl.submit({preventDefault(){}});
 await savingNote;
 assert.equal(saveNote.disabled,false);
 assert.equal(get('#experience-draft-status').textContent,'Note saved.');
 assert.equal(requests.filter(request=>request.path==='/api/form-experiences/save').length,1);
 formControl.elements.confirmed.checked=true;
 formControl.change({target:formControl.elements.note});
 assert.equal(formControl.elements.confirmed.checked,false);
 const saved = requests.find(request => request.path === '/api/form-experiences/save');
 assert.equal(saved.payload.experience.platform, 'workable');
 assert.equal(saved.payload.confirmed, true);
 assert.equal(saved.payload.experience.expires_at,null);

 const deadline=new Date(2042,5,2).getTime()/1000;
 data.set('expires_on','2042-06-02');
 await formControl.submit({preventDefault(){}});
 assert.equal(requests.filter(request=>request.path==='/api/form-experiences/save').at(-1).payload.experience.expires_at,deadline);
 assert.equal(formControl.elements.expires_on.value,'');

 listed={as_of:deadline,experiences:[{id:'later',revision:1,experience:{...saved.payload.experience,
  observed_at:deadline+3600,enabled:true},same_platform:false}]};
 await context.loadExperiences();
 const [future]=get('#experience-list').children;
 assert.match(future.children[0].textContent,/^Not active yet/);
 assert.ok(future.children.some(child=>child.textContent.includes('Saved with a future date of')));
 listed={as_of:deadline,experiences:[{id:'reviewed',revision:4,experience:{...saved.payload.experience,
  expires_at:deadline,enabled:true,note:'Fictional retained context'},same_platform:false}]};
 await context.loadExperiences();
 const [row]=get('#experience-list').children;
 assert.match(row.children[0].textContent,/^Expired/);
 assert.ok(row.children.some(child=>child.textContent.includes('Fictional retained context')));
 assert.equal(editorOf(row).open,false);
 assert.equal(row.children[0].textContent,'Expired · Unclear question');
 assert.equal(row.children[1].textContent,'Workable · Fill in details · Text field');
 assert.equal(row.children[2].textContent,'Read nearby text. Not sure yet.');
 assert.match(get('#experience-status').textContent,/^1 saved note\./);
 await get('#experience-related').click();
 assert.equal(get('#experience-related-list').children[0].children[0].textContent,'No platform match · Unclear question');
 const expiryInput=editorOf(row).children.find(child=>child.children.some(input=>input.type==='date')).children[0];
 const saveExpiry=editorOf(row).children.find(child=>child.textContent==='Save expiry');
 assert.equal(expiryInput.value,'2042-06-02');
 await saveExpiry.click();
 assert.ok(!requests.some(request=>request.path==='/api/form-experiences/correct-expiry'));
 expiryInput.value='';
 delayChange=true;
 saveExpiry.focus();
 const saving=saveExpiry.click();
 assert.equal(mockDocument.activeElement,saveExpiry);
 assert.equal(saveExpiry.attributes['aria-disabled'],'true');
 await saveExpiry.click();
 assert.equal(requests.filter(request=>request.path==='/api/form-experiences/correct-expiry').length,1);
 changeResponse({revision:5});
 await saving;
 const corrected=requests.find(request=>request.path==='/api/form-experiences/correct-expiry');
 assert.equal(corrected.payload.id,'reviewed');
 assert.equal(corrected.payload.revision,4);
 assert.equal(corrected.payload.expires_at,null);
 assert.equal(corrected.payload.confirmed,true);
 const [refreshed]=get('#experience-list').children;
 assert.equal(editorOf(refreshed).open,true);
 const refreshedExpiry=editorOf(refreshed).children.find(child=>child.textContent==='Save expiry');
 assert.notEqual(refreshedExpiry,saveExpiry);
 assert.equal(mockDocument.activeElement,refreshedExpiry);
 const nextDate=editorOf(refreshed).children.find(child=>child.children.some(input=>input.type==='date')).children[0];
 nextDate.value='2042-06-03';
 const secondSave=refreshedExpiry.click();
 const other=get('#another-control');
 other.focus();
 changeResponse({revision:6});
 await secondSave;
 assert.equal(mockDocument.activeElement,other);

 delayLists=true;
 const stale=context.loadExperiences();
 const fresh=context.loadExperiences();
 listResponses[1]({experiences:[],as_of:0});
 await fresh;
 listResponses[0](listed);
 await stale;
 assert.equal(get('#experience-list').children.length,0);

 delayLists=false;
 await context.loadExperiences();
 const remove=editorOf(get('#experience-list').children[0]).children.find(child=>child.textContent==='Delete note');
 remove.focus();
 listed={experiences:[],as_of:deadline};
 await remove.click();
 assert.equal(mockDocument.activeElement,get('summary'));
 console.log('Form lesson platform and expiry UI checks passed.');
})().catch(error=>{console.error(error);process.exitCode=1;});
