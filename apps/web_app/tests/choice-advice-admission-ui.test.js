const assert = require('node:assert/strict');
const fs = require('node:fs');
const {webcrypto, createHash} = require('node:crypto');
const test = require('node:test');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('const choiceAdviceKey =');
const end = source.indexOf('const focusedControlReviewKey =', start);
assert.ok(start >= 0 && end > start);
const key = 'waypoint-choice-advice';
const requestId = 'b-0123456789abcdef0123456789abcdef';
const task = `form-choice-advice-${requestId}`;

function fixture(input, replies) {
  const saved = new Map(), calls = [];
  const receipt = {task, session: input.session, selector: input.selector, radio: input.radio,
    answerDigest: createHash('sha256').update(input.answer).digest('hex')};
  const context = vm.createContext({
    sessionStorage: {getItem: k => saved.get(k) ?? null, setItem: (k,v) => saved.set(k,v), removeItem: k => saved.delete(k)},
    crypto: webcrypto, TextEncoder, newDraftRequestId: () => requestId,
    formReviewFastPollLimit: 180, setTimeout: fn => fn(),
    async api(path, body) {
      calls.push([path,{...body}]);
      assert.ok(replies.length,path);
      const next = replies.shift();
      if (next instanceof Error) throw next;
      return typeof next === 'function' ? next(saved) : next;
    }
  });
  const collect = vm.runInContext(`${source.slice(start,end)}\ncollectChoiceAdvice`,context);
  const startCall = [input.radio ? '/api/form/custom-radio-advice-start' : '/api/form/custom-choice-advice-start',
    {session_id:input.session, selector:input.selector, snapshot_digest:input.snapshot, answer:input.answer, request_id:requestId}];
  const statusCall = ['/api/form/custom-choice-advice-status',{task_id:task,session_id:input.session,selector:input.selector,radio:input.radio,answer_sha256:receipt.answerDigest}];
  return {saved,calls,receipt,startCall,statusCall,collect: (visible=()=>true) => collect(input,visible)};
}

const pending = ['/api/form/custom-choice-advice-pending',{}];
const idle = {active:false};
for (const radio of [false,true]) {
  const input = {session:'fictional-review',selector:'#fictional',radio,answer:'Berlin',snapshot:'a'.repeat(64)};
  const exact = {status:'complete',session_id:input.session,radio,method:'exact',advice:{option:'Berlin',evidence:'Berlin'}};
  test(`${radio?'radio':'choice'} exact and model advice recover by their preallocated ID`, async () => {
    for (const ack of [Error('Interrupted transport'),{}, {task_id:'foreign-task'}, {task_id:task}]) {
      const outcome = ack?.task_id === task ? {...exact,method:undefined} : exact;
      let f;
      f = fixture(input,[idle,saved=>{
        assert.deepEqual(JSON.parse(saved.get(key)),f.receipt);
        assert.ok(!saved.get(key).includes(input.answer));
        if (ack instanceof Error) throw ack;
        return ack;
      },outcome]);
      assert.equal(await f.collect(),outcome);
      assert.deepEqual(f.calls,[pending,f.startCall,f.statusCall]);
      assert.equal(f.saved.has(key),false);
    }
  });
  test(`${radio?'radio':'choice'} direct exact advice clears its receipt only when the destination remains live`,async()=>{
    const direct=fixture(input,[idle,exact]);
    assert.equal(await direct.collect(),exact);
    assert.deepEqual(direct.calls,[pending,direct.startCall]);
    assert.equal(direct.saved.has(key),false);
    let visible=true;
    const gone=fixture(input,[idle,()=>{visible=false;return exact;},exact]);
    assert.equal(await gone.collect(()=>visible),null);
    assert.deepEqual(JSON.parse(gone.saved.get(key)),gone.receipt);
    assert.equal(await gone.collect(),exact);
    assert.deepEqual(gone.calls,[pending,gone.startCall,gone.statusCall]);
    assert.equal(gone.saved.has(key),false);
  });
  test(`${radio?'radio':'choice'} known refusal and unaccepted admission do not look up another owner`,async()=>{
    const refusal=Object.assign(Error('Form session expired'),{httpStatus:400});
    const denied=fixture(input,[idle,refusal]);
    await assert.rejects(denied.collect(),/expired/);
    assert.deepEqual(denied.calls,[pending,denied.startCall]);
    assert.equal(denied.saved.has(key),false);
    const missing=Object.assign(Error('Choice advice not found'),{httpStatus:400});
    const lost=fixture(input,[idle,Error('Interrupted transport'),missing]);
    await assert.rejects(lost.collect(),/Interrupted transport/);
    assert.deepEqual(lost.calls,[pending,lost.startCall,lost.statusCall]);
    assert.equal(lost.saved.has(key),false);
  });
}
