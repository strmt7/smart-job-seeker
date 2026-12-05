const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('const selectedChoiceReviewKey =');
const end = source.indexOf('const choiceAdviceKey =', start);
assert.ok(start >= 0 && end > start);
const session = 'fictional-review', selector = '#city', visual = 'reviewed-visual';
const requestId = 'b-0123456789abcdef0123456789abcdef';
const task = `form-choice-action-${requestId}`;
const pending = ['/api/form/custom-choice-action-pending', {}];

function fixture(operation, scope, replies) {
  const binding = {session, selector, ...scope};
  const key = scope.option ? 'waypoint-choice-select-action' : 'waypoint-choice-field-action';
  const receipt = {task, ...binding};
  const saved = new Map(), calls = [];
  const context = vm.createContext({
    newDraftRequestId: () => requestId,
    setTimeout: fn => fn(),
    sessionStorage: {getItem:k=>saved.get(k)??null,setItem:(k,v)=>saved.set(k,v),removeItem:k=>saved.delete(k)},
    async api(path, body) {
      calls.push([path, {...body}]);
      assert.ok(replies.length, path);
      const next = replies.shift();
      if (next instanceof Error) throw next;
      return typeof next === 'function' ? next(saved) : next;
    }
  });
  const collect = vm.runInContext(`${source.slice(start,end)}\ncollectReviewedChoiceAction`, context);
  const admission = ['/api/form/custom-choice-'+operation, {session_id:session,selector,...scope,visual_task_id:visual,reviewed:true,source_reviewed:true,request_id:requestId}];
  const status = ['/api/form/custom-choice-action-status', {task_id:task,session_id:session,selector,...scope}];
  return {saved,calls,key,receipt,admission,status,collect:(visible=()=>true)=>collect(binding,visual,visible)};
}

for (const [operation,scope,result] of [
  ['open',{}, {opened:true}],
  ['select',{option:'Berlin'}, {selected:true,option:'Berlin'}],
  ['scroll',{direction:'down'}, {scrolled:true}],
  ['scroll',{direction:'up'}, {scrolled:true}]
]) {
  const name = operation + (scope.direction ? ' '+scope.direction : '');
  const complete = {status:'complete',record_saved:true,previous_fields_verified:true,...result};
  test(name+' uses only the preallocated action after interrupted, empty or foreign acknowledgement',async()=>{
    for (const acknowledgement of [Error('Interrupted transport'),{}, {task_id:'other-task'}, {task_id:task}]) {
      const f=fixture(operation,scope,[{active:false},saved=>{
        assert.deepEqual(JSON.parse(saved.get(f.key)),f.receipt);
        if (acknowledgement instanceof Error) throw acknowledgement;
        return acknowledgement;
      },complete]);
      assert.equal(await f.collect(),complete);
      assert.deepEqual(f.calls,[pending,f.admission,f.status]);
      assert.equal(f.saved.has(f.key),false);
    }
  });
  test(name+' preserves the original receipt on view close and never retries an uncertain action',async()=>{
    let visible=true;
    const f=fixture(operation,scope,[{active:false},()=>{visible=false;return {};},complete]);
    assert.equal(await f.collect(()=>visible),null);
    assert.deepEqual(JSON.parse(f.saved.get(f.key)),f.receipt);
    assert.equal(await f.collect(),complete);
    assert.deepEqual(f.calls,[pending,f.admission,f.status]);
    const missing=fixture(operation,scope,[{active:false},Error('Lost acknowledgement'),Object.assign(Error('Choice action not found'),{httpStatus:400})]);
    await assert.rejects(missing.collect(),/Inspect the live form and review new visual evidence/);
    assert.deepEqual(missing.calls,[pending,missing.admission,missing.status]);
    assert.equal(missing.saved.has(missing.key),false);
    const refused=fixture(operation,scope,[{active:false},Object.assign(Error('Review required'),{httpStatus:400})]);
    await assert.rejects(refused.collect(),/Review required/);
    assert.deepEqual(refused.calls,[pending,refused.admission]);
    assert.equal(refused.saved.has(refused.key),false);
  });
}
