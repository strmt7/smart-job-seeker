const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('function duplicateComparison(');
const end = source.indexOf('\nfunction duplicateReviewPair(', start);
assert.ok(start >= 0 && end > start);
const fragment = source.slice(start, end);
function element(tag, text='') { return {tag,textContent:text,children:[],listeners:{},addEventListener(event,fn){this.listeners[event]=fn;},replaceChildren(...nodes){this.children=nodes;},append(...nodes){this.children.push(...nodes);}}; }
let starts=0, polls=0;
async function api(path, body) {
  if(path.endsWith('compare-start')) {
    assert.equal(body.first,'first');
    assert.equal(body.second,'second');
    starts++;
    return {task_id:'fixture-task'};
  }
  assert.equal(body.task_id,'fixture-task');
  polls++;
  if(polls===1) throw new Error('Connection lost');
  return {status:'complete',first_truncated:true,second_truncated:false,assessment:{verdict:'uncertain',evidence_incomplete:true,reason:'Fixture',first_excerpt:'',second_excerpt:''}};
}
const storage = new Map();
const sessionStorage = {getItem:key => storage.get(key) ?? null,setItem:(key,value) => storage.set(key,value),removeItem:key => storage.delete(key)};
const create = vm.runInNewContext(`(${fragment})`, {element,api,sessionStorage,setTimeout: fn => fn()});
(async()=>{
  const {compare,resultBox}=create({id:'first'},{id:'second'});
  await compare.listeners.click();
  assert.equal(compare.textContent,'Retry comparison');
  assert.match(resultBox.children[0].textContent,/Retry to recover/);
  const resumed = create({id:'first'},{id:'second'});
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
