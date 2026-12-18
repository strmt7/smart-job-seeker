const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js','utf8');
const helpers = source.slice(source.indexOf('function recoveredVisualComparisonLabel('),source.indexOf('async function captureFilledFieldViews('));
const recovery = source.slice(source.indexOf('let recoveringFormVision = false;'),source.indexOf('\nvoid recoverFormVision();'));
assert.ok(helpers.includes('collectFormVisualStatus') && recovery.includes('async function recoverFormVision'));
const key = 'waypoint-form-vision';
const capture = {task:'fixture-capture',session:'original',segment:2,half:1,target_selector:null,comparisons_truncated:true,omitted_labels:['Missing label']};
const complete = {task_id:capture.task,status:'complete',session_id:capture.session,segment:capture.segment,half:capture.half,target_selector:null,
  record_saved:true,freshness_record_saved:true,visual_freshness:'same',
  visual_review:{observations:[{label:'City',visible_value:'Berlin'}],comparisons:[]}};
function node(tag,text='') {
  return {tag,text,children:[],listeners:{},isConnected:true,setAttribute(){},
    append(...children){this.children.push(...children)},
    replaceChildren(...children){this.children=children},
    addEventListener(name,fn){this.listeners[name]=fn},
    remove(){this.isConnected=false}};
}
function fixture(receipt=capture,replies=[]) {
  const saved=new Map([[key,JSON.stringify(receipt)]]),calls=[],panels=[];let clock=0;
  const context=vm.createContext({element:node,performance:{now:()=>clock},setTimeout:fn=>fn(),setWorkspaceView(){},
    document:{querySelector:()=>({before:panel=>panels.push(panel)})},
    sessionStorage:{getItem:k=>saved.get(k)??null,setItem:(k,v)=>saved.set(k,v),removeItem:k=>saved.delete(k)},refresh:async()=>{},
    async api(path,body){
      assert.equal(path,'/api/form/visual-review-status');
      calls.push({...body});
      assert.ok(replies.length);
      const next=replies.shift();
      if(next instanceof Error)throw next;
      return typeof next==='function'?next(saved,panels,value=>clock=value):next;
    }});
  const run=vm.runInContext(helpers+'\n'+recovery+'\nrecoverFormVision',context);
  return {run,saved,calls,panels,replies};
}
const text=panel=>panel.children.map(child=>child.text).join('\n');
const scope={task_id:capture.task,session_id:capture.session,segment:capture.segment,half:capture.half,target_selector:null};

test('a recovered half segment uses exact capture scope and remains historical',async()=>{
  const f=fixture(capture,[complete]);
  await f.run();
  assert.deepEqual(f.calls,[scope]);
  assert.match(text(f.panels[0]),/segment 3, half 2/);
  assert.match(text(f.panels[0]),/not a complete review of the current form/);
  assert.match(text(f.panels[0]),/Not compared: Missing label/);
  assert.equal(f.saved.has(key),false);
});

test('a recovered ambiguous field cannot appear verified even with a matching readback',async()=>{
  const comparison={label:'Email',status:'matches_transcription',dom_status:'matches',ambiguous:true};
  const f=fixture(capture,[{...complete,visual_review:{observations:[],comparisons:[comparison]}}]);
  await f.run();
  assert.match(text(f.panels[0]),/Email: multiple fields could match/i);
  assert.doesNotMatch(text(f.panels[0]),/matched at the time/);
  assert.deepEqual(f.calls,[scope]);
});

test('recovery returns control after 240 running statuses and retries the original receipt',async()=>{
  const running={...complete,status:'running'};
  const f=fixture(capture,Array(240).fill(running));
  await f.run();
  assert.equal(f.calls.length,240);
  assert.ok(f.calls.every(call=>JSON.stringify(call)===JSON.stringify(scope)));
  assert.deepEqual(JSON.parse(f.saved.get(key)),capture);
  assert.match(text(f.panels[0]),/still running/);
  assert.ok(f.panels[0].children.some(child=>child.text==='Retry recovering visual review'));
  f.replies.push(complete);
  await f.run();
  assert.equal(f.calls.length,241);
  assert.equal(f.saved.has(key),false);
});

test('incomplete and mismatched status never clear the original receipt or render observations',async()=>{
  for(const reply of [{},{...complete,task_id:'other'},{...complete,session_id:'other'},{...complete,segment:1},
    {...complete,half:0},{...complete,target_selector:'#other'},{...complete,visual_review:{}},{...complete,visual_review:{observations:[null],comparisons:[]}},Error('Interrupted transport')]){
    const f=fixture(capture,[reply]);
    await f.run();
    assert.deepEqual(JSON.parse(f.saved.get(key)),capture);
    assert.match(text(f.panels[0]),/Could not recover visual review/);
    assert.doesNotMatch(text(f.panels[0]),/City: Berlin/);
  }
});

test('closing the destination preserves the receipt and a replacement is never cleared',async()=>{
  const closed=fixture(capture,[(saved,panels)=>{panels[0].remove();return complete;}]);
  await closed.run();
  assert.deepEqual(JSON.parse(closed.saved.get(key)),capture);
  const replacement={...capture,task:'other-capture'};
  const replaced=fixture(capture,[saved=>{saved.set(key,JSON.stringify(replacement));return complete;}]);
  await replaced.run();
  assert.deepEqual(JSON.parse(replaced.saved.get(key)),replacement);
  assert.equal(replaced.panels[0].isConnected,false);
  assert.doesNotMatch(text(replaced.panels[0]),/City: Berlin/);
});

test('definitive stale status retires only the original capture',async()=>{
  const f=fixture(capture,[Object.assign(Error('The page URL or dimensions changed; this visual observation is no longer current. The stale-review event could not be saved to the application record.'),{httpStatus:400})]);
  await f.run();
  assert.equal(f.saved.has(key),false);
  assert.doesNotMatch(text(f.panels[0]),/Retry recovering visual review/);
});

test('legacy receipts recover a targeted close-up without claiming page-wide coverage',async()=>{
  const legacy={task:'legacy',session:'original',segment:0,half:null};
  const f=fixture(legacy,[{...complete,task_id:legacy.task,segment:0,half:null,target_selector:'#field'}]);
  await f.run();
  assert.deepEqual(f.calls,[{task_id:'legacy',session_id:'original',segment:0,half:null}]);
  assert.match(text(f.panels[0]),/Recovered visual review · field close-up/);
  assert.match(text(f.panels[0]),/not a complete review of the current form/);
});

test('monotonic elapsed budget prevents another read after a suspended or slow wait',async()=>{
  const f=fixture(capture,[(saved,panels,setClock)=>{setClock(360001);return {...complete,status:'running'};}]);
  await f.run();
  assert.equal(f.calls.length,1);
  assert.deepEqual(JSON.parse(f.saved.get(key)),capture);
  assert.match(text(f.panels[0]),/still running/);
});
test('unknown start metadata does not imply capture coverage',async()=>{
  const first={...capture,capture_metadata_known:false};
  const f=fixture(first,[complete]);
  await f.run();
  assert.match(text(f.panels[0]),/Coverage and omitted fields are unknown/);
});

test('a late poll cannot continue against a replacement page or consume its receipt',async()=>{
  const first={...capture,page_signature:'original'};
  const newer={...first,page_signature:'next'};
  const f=fixture(first,[saved=>{saved.set(key,JSON.stringify(newer));return {...complete,status:'running'};}]);
  await f.run();
  assert.equal(f.calls.length,1);
  assert.equal(f.panels[0].isConnected,false);
  assert.deepEqual(JSON.parse(f.saved.get(key)),newer);
  const mismatch=fixture(first,[{...complete,page_signature:'next'}]);
  await mismatch.run();
  assert.deepEqual(JSON.parse(mismatch.saved.get(key)),first);
  assert.doesNotMatch(text(mismatch.panels[0]),/City: Berlin/);
});

test('restart retires the lost task without starting a replacement or claiming success',async()=>{
  const f=fixture(capture,[Object.assign(Error('Visual review not found'),{httpStatus:400})]);
  await f.run();
  await f.run();
  assert.deepEqual(f.calls,[scope]);
  assert.equal(f.saved.has(key),false);
  assert.match(text(f.panels[0]),/Check the application record/);
  assert.doesNotMatch(text(f.panels[0]),/Retry|Recovered visual review/);
});
