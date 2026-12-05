const test=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const vm=require('node:vm');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
const start=source.indexOf('let duplicateComparisonFollowing = false;');
const end=source.indexOf('\nfunction duplicateReviewPair(',start);
assert.ok(start>=0&&end>start);
const key='waypoint-duplicate-comparison',requestId='b-0123456789abcdef0123456789abcdef';
const task=`duplicate-compare-${requestId}`,first='fixture-first',second='fixture-second',revision=17;
const receipt={task,first,second,revision};
const admission=['/api/duplicates/compare-start',{first,second,revision,request_id:requestId}];
const status=['/api/duplicates/compare-status',{task_id:task,first,second,revision}];
const complete={status:'complete',first_id:first,second_id:second,pair_revision:revision,assessment:{verdict:'uncertain',reason:'Fixture'}};
function node(tag,text=''){return {tag,textContent:text,children:[],listeners:{},isConnected:true,attributes:{},setAttribute(name,value){this.attributes[name]=value},
  addEventListener(event,fn){this.listeners[event]=fn},replaceChildren(...nodes){this.children=nodes},append(...nodes){this.children.push(...nodes)}};}
function fixture(replies,initial=null) {
  const saved=new Map(),calls=[];let clock=0,view;
  if(initial)saved.set(key,JSON.stringify(initial));
  const context=vm.createContext({element:node,setTimeout:fn=>fn(),performance:{now:()=>clock},newDraftRequestId:()=>requestId,
    sessionStorage:{getItem:k=>saved.get(k)??null,setItem:(k,v)=>saved.set(k,v),removeItem:k=>saved.delete(k)},
    async api(path,body){
      calls.push([path,{...body}]);assert.ok(replies.length,path);
      const next=replies.shift();
      if(next instanceof Error)throw next;
      return typeof next==='function'?next(saved,view,value=>clock=value):next;
    }});
  const create=vm.runInContext(source.slice(start,end)+'\nduplicateComparison',context);
  const open=(a=first,b=second,rev=revision)=>view=create({id:a},{id:b},rev);
  open();
  return {saved,calls,open,replies,get view(){return view},click:()=>view.compare.listeners.click()};
}
test('lost, empty and unrelated acknowledgement collect only the preallocated ordered pair',async()=>{
  for(const ack of [Error('Interrupted transport'),{}, {task_id:'foreign'}, {task_id:task}]){
    const f=fixture([saved=>{assert.deepEqual(JSON.parse(saved.get(key)),receipt);if(ack instanceof Error)throw ack;return ack;},complete]);
    assert.equal(f.view.resultBox.attributes['aria-live'],'polite');
    await f.click();
    assert.deepEqual(f.calls,[admission,status]);
    assert.equal(f.saved.size,0);
    assert.match(f.view.resultBox.children[0].textContent,/Insufficient evidence/);
  }
});
test('known refusal retires only the proposed receipt; foreign result keeps it',async()=>{
  const refused=fixture([Object.assign(Error('Pair changed'),{httpStatus:400})]);
  await refused.click();
  assert.deepEqual(refused.calls,[admission]);assert.equal(refused.saved.size,0);
  const foreign=fixture([{task_id:task},{...complete,first_id:'other'}]);
  await foreign.click();
  assert.deepEqual(JSON.parse(foreign.saved.get(key)),receipt);
  assert.match(foreign.view.resultBox.children[0].textContent,/did not match the original pair/);
});
test('another pair cannot overwrite a saved receipt, and a stale revision is never presented',async()=>{
  const f=fixture([],receipt);
  f.open(second,first);
  await f.click();
  assert.equal(f.calls.length,0);assert.deepEqual(JSON.parse(f.saved.get(key)),receipt);
  assert.match(f.view.resultBox.children[0].textContent,/Return to the original pair/);
  f.open(first,second,revision+1);f.replies.push(complete);
  await f.click();
  assert.deepEqual(f.calls,[status]);assert.equal(f.saved.size,0);
  assert.match(f.view.resultBox.children[0].textContent,/pair changed/);
});
test('closing a comparison preserves the exact receipt and resumes status only',async()=>{
  const f=fixture([{task_id:task},(saved,view)=>{view.resultBox.isConnected=false;return complete;}]);
  await f.click();
  assert.deepEqual(JSON.parse(f.saved.get(key)),receipt);
  f.open();f.replies.push(complete);
  await f.click();
  assert.deepEqual(f.calls,[admission,status,status]);assert.equal(f.saved.size,0);
});
test('count and monotonic elapsed bounds return control with the same receipt',async()=>{
  const running={...complete,status:'running'};
  const f=fixture([{task_id:task},...Array(240).fill(running)]);
  await f.click();
  assert.equal(f.calls.length,241);assert.deepEqual(JSON.parse(f.saved.get(key)),receipt);
  assert.match(f.view.resultBox.children[0].textContent,/still running/);
  f.replies.push(complete);await f.click();
  assert.equal(f.calls.length,242);assert.equal(f.saved.size,0);
  const slow=fixture([{task_id:task},(saved,view,setClock)=>{setClock(240001);return running;}]);
  await slow.click();
  assert.deepEqual(slow.calls,[admission,status]);assert.deepEqual(JSON.parse(slow.saved.get(key)),receipt);
});
test('legacy pair receipt remains recoverable without a new admission',async()=>{
  const legacy={task:'old-task',first,second};
  const f=fixture([complete],legacy);
  await f.click();
  assert.deepEqual(f.calls,[['/api/duplicates/compare-status',{task_id:'old-task',first,second}]]);
  assert.equal(f.saved.size,0);
});

test('an earlier pair can be collected without rendering its advice in this pair',async()=>{
  const earlier={task:'earlier',first:'other-first',second:'other-second'};
  const f=fixture([],earlier);
  await f.click();assert.equal(f.calls.length,0);
  const recover=f.view.resultBox.children.find(node=>node.textContent==='Check earlier comparison status');
  assert.ok(recover);
  f.replies.push({status:'complete',first_id:earlier.first,second_id:earlier.second,pair_revision:1,assessment:{verdict:'possibly_same',reason:'Unrelated advice'}});
  await recover.listeners.click();
  assert.deepEqual(f.calls,[['/api/duplicates/compare-status',{task_id:'earlier',first:earlier.first,second:earlier.second}]]);
  assert.equal(f.saved.size,0);
  assert.match(f.view.resultBox.children[0].textContent,/Its advice belongs to the original pair/);
  assert.doesNotMatch(f.view.resultBox.children[0].textContent,/Unrelated advice/);
});

test('an outdated earlier-recovery button cannot collect a replacement or start new work',async()=>{
  const earlier={task:'earlier',first:'other-first',second:'other-second'};
  for(const replacement of [null,{...earlier,task:'replacement'}]){
    const f=fixture([],earlier);await f.click();
    const recover=f.view.resultBox.children.find(node=>node.textContent==='Check earlier comparison status');
    if(replacement)f.saved.set(key,JSON.stringify(replacement));else f.saved.delete(key);
    await recover.listeners.click();
    assert.equal(f.calls.length,0);
    assert.match(f.view.resultBox.children[0].textContent,/receipt changed/);
  }
});
