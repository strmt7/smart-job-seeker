const assert = require('node:assert/strict');
const fs = require('node:fs');
const test = require('node:test');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js','utf8');
const start = source.indexOf('const selectedChoiceReviewKey =');
const end = source.indexOf('const choiceSelectActionKey =', start);
assert.ok(start >= 0 && end > start);
const requestId = 'b-0123456789abcdef0123456789abcdef';
const task = `form-control-vision-${requestId}`;
const session = 'fictional-review', selector = '#fictional', snapshot = 'a'.repeat(64);
const cases = [
  ['waypoint-choice-vision','custom-choice',{field_selector:selector}],
  ['waypoint-choice-selected-vision','custom-choice-selected',{selected_selector:selector}],
  ['waypoint-choice-option-vision','custom-choice-option',{option_selector:selector,option_label:'Berlin'},'Berlin'],
  ['waypoint-radio-group-vision','custom-radio-group',{radio_selector:selector}],
  ['waypoint-radio-option-vision','custom-radio-option',{radio_selector:selector,radio_option:'Berlin'},'Berlin']
];
function fixture(key,kind,scope,option,replies) {
  const saved = new Map(), calls = [];
  const binding = {session,selector,...(option===undefined?{}:{option})};
  const receipt = {task,...binding};
  const context = vm.createContext({
    sessionStorage:{getItem:k=>saved.get(k)??null,setItem:(k,v)=>saved.set(k,v),removeItem:k=>saved.delete(k)},
    newDraftRequestId:()=>requestId,setTimeout:fn=>fn(),
    choiceSelectActionKey:'waypoint-choice-select-action',
    choiceFieldActionKey:'waypoint-choice-field-action',
    async api(path,body) {
      calls.push([path,{...body}]);
      assert.ok(replies.length,path);
      const next=replies.shift();
      if(next instanceof Error)throw next;
      return typeof next==='function'?next(saved):next;
    }
  });
  const collect=vm.runInContext(`${source.slice(start,end)}\ncollectChoiceReview`,context);
  const admission=['/api/form/'+kind+'-vision-start',{session_id:session,selector,...(option===undefined?{}:{option}),snapshot_digest:snapshot,request_id:requestId}];
  const status=['/api/form/control-vision-status',{task_id:task,session_id:session,...scope}];
  const before=[['/api/form/control-vision-pending',{}],...(kind==='custom-choice-selected'?[['/api/form/custom-choices',{session_id:session}]]:[])];
  return {saved,calls,receipt,admission,status,before,collect:(visible=()=>true)=>collect(key,binding,kind==='custom-choice-selected'?null:snapshot,visible)};
}
for(const [key,kind,scope,option] of cases){
  const complete={status:'complete',session_id:session,rank_task_id:kind,label:option||'City'};
  const pending=()=>[{active:false},...(kind==='custom-choice-selected'?[{snapshot_digest:snapshot}]:[])];
  test(`${kind} recovers a lost, empty or unrelated admission acknowledgement by exact ID`,async()=>{
    for(const ack of [Error('Interrupted transport'),{}, {task_id:'other-task'}, {task_id:task}]){
      let f;
      f=fixture(key,kind,scope,option,[...pending(),saved=>{
        assert.deepEqual(JSON.parse(saved.get(key)),f.receipt);
        if(ack instanceof Error)throw ack;
        return ack;
      },complete]);
      const value=await f.collect();
      assert.equal(value.outcome,complete);
      assert.deepEqual({...value.receipt},f.receipt);
      assert.deepEqual(f.calls,[...f.before,f.admission,f.status]);
      assert.equal(f.saved.has(key),false);
    }
  });
  test(`${kind} preserves a closed destination receipt and rejects known admission failures`,async()=>{
    let visible=true;
    const gone=fixture(key,kind,scope,option,[...pending(),()=>{visible=false;return {};},complete]);
    assert.equal(await gone.collect(()=>visible),null);
    assert.deepEqual(JSON.parse(gone.saved.get(key)),gone.receipt);
    assert.equal((await gone.collect()).outcome,complete);
    assert.deepEqual(gone.calls,[...gone.before,gone.admission,gone.status]);
    const refused=fixture(key,kind,scope,option,[...pending(),Object.assign(Error('Form session expired'),{httpStatus:400})]);
    await assert.rejects(refused.collect(),/expired/);
    assert.deepEqual(refused.calls,[...refused.before,refused.admission]);
    assert.equal(refused.saved.has(key),false);
    const missing=fixture(key,kind,scope,option,[...pending(),Error('Interrupted transport'),Object.assign(Error('Control visual review not found'),{httpStatus:400})]);
    await assert.rejects(missing.collect(),/Interrupted transport/);
    assert.deepEqual(missing.calls,[...missing.before,missing.admission,missing.status]);
    assert.equal(missing.saved.has(key),false);
  });
}
