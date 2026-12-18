const assert=require('node:assert/strict');
const fs=require('node:fs');
const vm=require('node:vm');
const test=require('node:test');
const crypto=require('node:crypto');
const code=fs.readFileSync('apps/web_app/web/history-mapping.js','utf8');
const helpers=fs.readFileSync('apps/web_app/web/app.js','utf8').split('\n').filter(line=>line.startsWith('function clearFormHistorySource(')||line.startsWith('function linkFormHistorySource(')).join('\n');
const key='waypoint-history-advice',nonce='b-'+'1'.repeat(32),session='session-Μ',entry='entry-😀',selectors=['#first','[aria-label="Εργοδότης"]','input\\name'];
const digest='6f2d45145b9eba60b0a8999701e01039272f7b19a214d08efac162321ae969b0';
const receipt={task_id:'history-advice-'+nonce,session_id:session,request_digest:digest};
function node(tag,text=''){return {tagName:tag.toUpperCase(),textContent:text,value:'',children:[],listeners:{},isConnected:true,append(...items){this.children.push(...items);},replaceChildren(...items){this.children=items;},setAttribute(key,value){(this.attributes??={})[key]=value;},addEventListener(key,handler){this.listeners[key]=handler;},dispatchEvent(event){this.listeners[event.type]?.(event);},get options(){return this.children;}};}
const walk=root=>[root,...root.children.flatMap(item=>item?.children?walk(item):[])];
const clone=value=>JSON.parse(JSON.stringify(value));
const proposed={selector:selectors[0],label:'Employer',value:{text:'Fictional employer'},entry_id:entry,component:'employer',source_sha256:'c'.repeat(64),review_sha256:'f'.repeat(64)};
function fixture(scenario,{saved=false,storageDenied=false,existing=false}={}){
 const storage=new Map(saved?[[key,JSON.stringify(receipt)]]:[]),calls=[],notices=[],expiry=[];
 const inputs=selectors.map(()=>node('input'));if(existing)inputs[0].value='Existing answer';
 let mode=scenario,reads=0,time=0,release;
 const context={crypto:crypto.webcrypto,performance:{now:()=>time},TextEncoder,newDraftRequestId:()=>nonce,
  document:{createElement:node,createTextNode:text=>({textContent:text})},Option:function(text,value){return {text,value};},Event:class{constructor(type){this.type=type;}},setTimeout:fn=>fn(),
  sessionStorage:{getItem:k=>{if(storageDenied)throw Error('denied');return storage.get(k);},setItem:(k,v)=>{if(storageDenied)throw Error('denied');storage.set(k,v);},removeItem:k=>storage.delete(k)},
  CandidateHistory:{parse:()=>({employment:[{id:entry,employer:'Fictional employer',title:'Engineer',reviewed:true}],education:[]})},notify:message=>notices.push(message),
  async api(path,body){
   calls.push({path,body:clone(body)});
   if(path.endsWith('-start')){
    assert.equal(body.request_digest,digest);assert.deepEqual(clone(body.selectors),selectors);
    if(!storageDenied)assert.deepEqual(JSON.parse(storage.get(key)),receipt);
    if(mode==='lost')throw Error('Connection lost');
    if(mode==='empty')return {};
    if(mode==='foreign')return {...receipt,task_id:'foreign',expires_in_seconds:1};
    return {...receipt,expires_in_seconds:600};
   }
   if(path.endsWith('-pending'))return {active:true,task_id:'unrelated',binding:{session_id:session,entry_id:'auto',selectors:[selectors[2]]}};
   assert.deepEqual(clone(body),receipt);
   if(path.endsWith('-cancel'))return {...receipt,cancel_requested:true};
   reads++;
   if(mode==='wrong')return {...receipt,request_digest:'f'.repeat(64),status:'running',expires_in_seconds:1};
   if(mode==='malformed')return {...receipt,status:'complete',advice:{}};
   if(mode==='running'&&reads<=600)return {...receipt,status:'running'};
   if(mode==='elapsed'){time=600001;return {...receipt,status:'running'};}
   if(mode==='cancel')await new Promise(resolve=>{release=resolve;});
   if(mode==='apply-wait')await new Promise(resolve=>{release=resolve;});
   const proposal=mode==='changed-proposal'?{...proposed,source_sha256:'d'.repeat(64)}
    :mode==='changed-review'?{...proposed,review_sha256:'e'.repeat(64)}:proposed;
   return {...receipt,status:'complete',expires_in_seconds:580,advice:{entry_label:'Fictional entry',proposals:[proposal],manual_review:[]}};
  }};
 vm.createContext(context);vm.runInContext(helpers+'\n'+code,context);
 const result={session_id:session,fields:selectors.map((selector,i)=>({selector,label:'Employer',field_type:'text',sensitive:false,context:{sections:[{id:'job-'+i,label:'Employment'}]}}))};
 const editors=selectors.map((selector,i)=>({selector,input:inputs[i]}));
 const box=context.HistoryMapping.control(result,editors,{},{onExpiry:value=>expiry.push(value)});
 const find=text=>walk(box).find(el=>el.textContent===text);
 const scope=walk(box).find(el=>el.tagName==='FIELDSET');
 walk(box).find(el=>el.tagName==='SELECT').value=entry;
 for(const choice of walk(scope).filter(el=>el.type==='checkbox'))choice.checked=true;
 return {box,result,editors,inputs,storage,calls,notices,expiry,find,start:()=>find('Suggest answers').listeners.click(),recover:()=>find('Check pending suggestions').listeners.click(),setMode:value=>{mode=value;},release:()=>release?.(),select(){walk(box).find(el=>el.className==='history-proposal').children[0].checked=true;return find('Use selected suggestions');}};
}
const reads=f=>f.calls.filter(call=>call.path.endsWith('-status'));
const starts=f=>f.calls.filter(call=>call.path.endsWith('-start'));
test('lost, empty and foreign starts recover exactly one original history request',async()=>{
 for(const scenario of ['lost','empty','foreign']){
  const f=fixture(scenario);await f.start();
  assert.equal(starts(f).length,1);assert.equal(reads(f).length,1);
  assert.equal(f.storage.size,0);assert.equal(f.inputs[0].value,'');
  assert.ok(f.find('Use selected suggestions'));assert.deepEqual(f.expiry,[580]);
 }
});
test('wrong or incomplete status retains exact receipt and never adopts unrelated pending',async()=>{
 for(const scenario of ['wrong','malformed']){
  const f=fixture(scenario);await f.start();
  assert.deepEqual(JSON.parse(f.storage.get(key)),receipt);assert.equal(f.find('Use selected suggestions'),undefined);
  f.setMode('normal');await f.recover();
  assert.equal(starts(f).length,1);assert.equal(reads(f).length,2);
  assert.ok(!f.calls.some(call=>call.path.endsWith('-pending')));
  assert.equal(f.storage.size,0);assert.ok(f.find('Use selected suggestions'));
 }
});
test('foreground count and monotonic bounds retain exact recoverable work',async()=>{
 const f=fixture('running');await f.start();assert.equal(reads(f).length,600);assert.ok(f.storage.has(key));
 await f.recover();assert.equal(reads(f).length,601);assert.equal(f.storage.size,0);
 const elapsed=fixture('elapsed');await elapsed.start();assert.equal(reads(elapsed).length,1);assert.ok(elapsed.storage.has(key));
});
test('saved receipt takes precedence and recovered existing editors stay protected',async()=>{
 const f=fixture('normal',{saved:true,existing:true});await f.recover();assert.equal(starts(f).length,0);
 assert.equal(reads(f).length,1);assert.equal(f.storage.size,0);
 const apply=f.select();assert.equal(walk(f.box).find(el=>el.className==='history-proposal').children[0].disabled,true);
 await apply.listeners.click();assert.equal(f.inputs[0].value,'Existing answer');
});
test('fresh exact proposal source and value are required before copying',async()=>{
 const f=fixture('normal');await f.start();const apply=f.select();f.setMode('changed-proposal');
 await apply.listeners.click();assert.equal(f.inputs[0].value,'');assert.match(f.notices.at(-1),/suggestion changed/);
 f.setMode('changed-review');await apply.listeners.click();
 assert.equal(f.inputs[0].value,'');assert.match(f.notices.at(-1),/suggestion changed/);
 f.setMode('normal');await apply.listeners.click();assert.equal(f.inputs[0].value,'Fictional employer');
 assert.equal(f.inputs[0]._historySource.source_sha256,'c'.repeat(64));
});
test('a selection change during recheck leaves editors untouched and allows a fresh review',async()=>{
 const f=fixture('normal');await f.start();
 const apply=f.select(),check=walk(f.box).find(el=>el.className==='history-proposal').children[0];
 check.listeners.change();
 assert.equal(apply.disabled,false);
 f.setMode('apply-wait');
 const copying=apply.listeners.click();
 while(reads(f).length<2)await Promise.resolve();
 assert.equal(apply.disabled,true);
 check.checked=false;check.listeners.change();
 await apply.listeners.click();
 assert.equal(reads(f).length,2);
 f.release();await copying;
 assert.match(f.notices.at(-1),/selection changed/);
 assert.equal(f.inputs[0].value,'');
 assert.equal(apply.disabled,true);
 f.setMode('normal');check.checked=true;check.listeners.change();
 await apply.listeners.click();
 assert.equal(f.inputs[0].value,'Fictional employer');
 assert.equal(apply.disabled,true);
});
test('superseded view cannot copy a late complete proposal',async()=>{
 const f=fixture('normal');await f.start();const apply=f.select();f.setMode('apply-wait');const copying=apply.listeners.click();
 while(reads(f).length<2)await Promise.resolve();
 walk(f.box).find(el=>el.tagName==='SELECT').listeners.change();
 f.release();await copying;assert.equal(f.inputs[0].value,'');
});
test('a replaced employment section cannot inherit an in-flight suggestion',async()=>{
 const f=fixture('apply-wait'),pending=f.start();
 while(!reads(f).length)await new Promise(resolve=>setImmediate(resolve));
 f.result.fields[0].context.sections[0].id='replacement';
 f.inputs[1].value='Kept edit';
 f.release();await pending;
 assert.equal(f.find('Use selected suggestions'),undefined);
 assert.ok(walk(f.box).some(el=>/inspect the form again/i.test(el.textContent)));
 assert.equal(f.inputs[1].value,'Kept edit');
 assert.equal(f.storage.size,0);
});
test('the field picker and reviewed proposal identify the same repeated employment row',async()=>{
 const f=fixture('normal');await f.start();
 const scope=walk(f.box).find(el=>el.tagName==='FIELDSET');
 const choices=walk(scope).filter(el=>el.className==='history-check');
 assert.deepEqual(choices.map(el=>el.children[1].textContent),[
  'Employment · Section 1 — Employer',
  'Employment · Section 2 — Employer',
  'Employment · Section 3 — Employer'
 ]);
 assert.equal(walk(f.box).find(el=>el.className==='history-proposal-label').textContent,
  choices[0].children[1].textContent);
 const picker=walk(scope).find(el=>el.tagName==='SELECT');
 picker.value='job-1';picker.listeners.change();
 assert.deepEqual(choices.map(el=>el.children[0].checked),[false,true,false]);
 assert.equal(f.find('Use selected suggestions'),undefined);
});
test('rechecking must not write a selected value to a different editor or section',async()=>{
 for(const change of [
  f=>{f.editors[0].input=node('input');},
  f=>{f.inputs[0].isConnected=false;},
  f=>{f.result.fields[0].context.sections[0].id='job-4';},
  f=>{f.result.fields[0].sensitive=true;},
  f=>{f.result.model_review_selectors=[selectors[0]];}
 ]){
  const f=fixture('normal');await f.start();
  const apply=f.select();f.setMode('apply-wait');
  const pending=apply.listeners.click();
  while(reads(f).length<2)await Promise.resolve();
  change(f);f.inputs[1].value='Keep me';f.release();await pending;
  assert.equal(f.inputs[0].value,'');
  assert.equal(f.editors[0].input.value,'');
  assert.equal(f.inputs[1].value,'Keep me');
  assert.equal(f.find('Use selected suggestions'),undefined);
  assert.equal(apply.disabled,true);
 }
});
test('cancellation uses runtime receipt when session storage is unavailable',async()=>{
 const f=fixture('cancel',{storageDenied:true}),operation=f.start();
 while(reads(f).length===0)await new Promise(resolve=>setImmediate(resolve));
 await f.find('Stop preparing answers').listeners.click();
 assert.deepEqual(f.calls.find(call=>call.path.endsWith('-cancel')).body,receipt);
 f.release();await operation;assert.equal(f.find('Stop preparing answers').hidden,true);
});
