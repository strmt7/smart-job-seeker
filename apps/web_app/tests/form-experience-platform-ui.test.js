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
const control = (type='',text='') => ({type, textContent:text, children:[], disabled:false, checked:false, value:'',
 addEventListener(event, cb){ this[event]=cb; }, replaceChildren(){ this.children=[]; },
 append(...children){ this.children.push(...children); }, reportValidity(){return true;},
});
const controls = new Map();
const get = key => { if(!controls.has(key)) controls.set(key, control()); return controls.get(key); };
const formControl = get('#experience-form');
formControl.elements = {confirmed:control(), use_note_in_model:control(), note:control(), expires_on:control()};
formControl.querySelector = () => control();
const data = new Map([['stage','enter_information'],['control','text'],['platform','workable'],['observation','ambiguous_label'],['response','inspect_context'],['outcome','unknown'],['confirmed','on']]);
class FormDataStub { get(key){ return data.get(key) ?? null; } has(key){ return data.has(key); } }
let listed = {experiences:[],as_of:0};
const context = {document:{querySelector:get,createElement:control}, FormData:FormDataStub,
 api:async(path, payload)=>{requests.push({path,payload}); return listed;}, element:control, window:{confirm:()=>true}};
vm.runInNewContext(source.slice(start), context);
(async()=>{
 await get('#experience-related').click();
 assert.equal(requests[0].payload.platform, 'workable');
 data.delete('confirmed');
 await formControl.submit({preventDefault(){}});
 assert.ok(!requests.some(request => request.path === '/api/form-experiences/save'));
 data.set('confirmed','on');
 await formControl.submit({preventDefault(){}});
 const saved = requests.find(request => request.path === '/api/form-experiences/save');
 assert.equal(saved.payload.experience.platform, 'workable');
 assert.equal(saved.payload.confirmed, true);
 assert.equal(saved.payload.experience.expires_at,null);

 const deadline=new Date(2042,5,2).getTime()/1000;
 data.set('expires_on','2042-06-02');
 await formControl.submit({preventDefault(){}});
 assert.equal(requests.filter(request=>request.path==='/api/form-experiences/save').at(-1).payload.experience.expires_at,deadline);
 assert.equal(formControl.elements.expires_on.value,'');

 listed={as_of:deadline,experiences:[{id:'reviewed',revision:4,experience:{...saved.payload.experience,
  expires_at:deadline,enabled:true,note:'Fictional retained context'},same_platform:false}]};
 await context.loadExperiences();
 const [row]=get('#experience-list').children;
 assert.match(row.children[0].textContent,/^Expired/);
 assert.ok(row.children.some(child=>child.textContent.includes('Fictional retained context')));
 const expiryInput=row.children.find(child=>child.children.some(input=>input.type==='date')).children[0];
 const saveExpiry=row.children.find(child=>child.textContent==='Save expiry');
 assert.equal(expiryInput.value,'2042-06-02');
 await saveExpiry.click();
 assert.ok(!requests.some(request=>request.path==='/api/form-experiences/correct-expiry'));
 expiryInput.value='';
 await saveExpiry.click();
 const corrected=requests.find(request=>request.path==='/api/form-experiences/correct-expiry');
 assert.equal(corrected.payload.id,'reviewed');
 assert.equal(corrected.payload.revision,4);
 assert.equal(corrected.payload.expires_at,null);
 assert.equal(corrected.payload.confirmed,true);
 console.log('Form lesson platform and expiry UI checks passed.');
})().catch(error=>{console.error(error);process.exitCode=1;});
