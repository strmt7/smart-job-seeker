const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('let duplicateComparisonFollowing = false;');
const end = source.indexOf('\nfunction duplicateReviewPair(', start);
assert.ok(start >= 0 && end > start);
const fragment = source.slice(start, end);
function element(tag, text='') { return {tag,textContent:text,children:[],listeners:{},isConnected:true,setAttribute(){},addEventListener(event,fn){this.listeners[event]=fn;},replaceChildren(...nodes){this.children=nodes;},append(...nodes){this.children.push(...nodes);}}; }
const requestId="b-0123456789abcdef0123456789abcdef";
const task=`duplicate-compare-${requestId}`;
let starts=0, polls=0;
async function api(path, body) {
  if(path.endsWith('compare-start')) {
    assert.equal(body.first,'first');
    assert.equal(body.second,'second');assert.equal(body.revision,17);assert.equal(body.request_id,requestId);
    starts++;
    return {task_id:task};
  }
  assert.equal(body.task_id,task);assert.equal(body.first,'first');assert.equal(body.second,'second');assert.equal(body.revision,17);
  polls++;
  if(polls===1) throw new Error('Connection lost');
  return {status:'complete',first_id:'first',second_id:'second',pair_revision:17,first_truncated:true,second_truncated:false,assessment:{verdict:'uncertain',evidence_incomplete:true,reason:'Fixture',first_excerpt:'',second_excerpt:''}};
}
const storage = new Map();
const sessionStorage = {getItem:key => storage.get(key) ?? null,setItem:(key,value) => storage.set(key,value),removeItem:key => storage.delete(key)};
const create = vm.runInNewContext(`${fragment}; duplicateComparison`, {element,api,sessionStorage,setTimeout: fn => fn(),performance:{now:()=>0},newDraftRequestId:()=>requestId});
(async()=>{
  const {compare,resultBox}=create({id:'first'},{id:'second'},17);
  await compare.listeners.click();
  assert.equal(compare.textContent,'Retry comparison');
  assert.match(resultBox.children[0].textContent,/Retry to recover/);
  const resumed = create({id:'first'},{id:'second'},17);
  assert.equal(resumed.compare.textContent,'Resume comparison');
  await resumed.compare.listeners.click();
  assert.equal(starts,1);
  assert.equal(polls,2);
  assert.equal(resumed.compare.textContent,'Compare with local AI');
  assert.match(resumed.resultBox.children[0].textContent,/Insufficient evidence/);
  assert.ok(resumed.resultBox.children.some(node=>node.textContent.includes('only part')));
  assert.ok(resumed.resultBox.children.some(node=>node.textContent.includes('did not cite both')));
  assert.equal(storage.size,0);
  console.log('Duplicate comparison retry UI checks passed.');
})().catch(error=>{console.error(error);process.exitCode=1;});
