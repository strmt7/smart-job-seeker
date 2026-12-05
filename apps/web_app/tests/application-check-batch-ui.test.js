const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const helper = source.slice(source.indexOf('function applicationCheckHasScope('),source.indexOf('function applicationCheckState(')) + source.slice(source.indexOf('function applicationCheckState('), source.indexOf('async function followApplicationCheck('));
const messageHelper = source.slice(source.indexOf('function applicationCheckMatches('), source.indexOf('function routeContactActions('));
const start = source.indexOf('async function runCandidateBatch()');
const end = source.indexOf('\ndocument.querySelector(\'#candidate-batch-start\')', start);
assert.ok(helper && messageHelper && start >= 0 && end > start);
const message = vm.runInNewContext(`${messageHelper}\napplicationCheckMessage`);
const listingIdentity={id:'job',canonical_url:'https://example.org/role',title:'Fictional role'};
const listingRevision='a'.repeat(64);
const stale='The application check is out of date. Inspect the current listing again.';

async function run(current, incompleteFirst = false) {
  const checks = new Map(), nodes = new Map();
  const requests = [];
  const node = () => ({textContent:'',replaceChildren(){},append(){}});
  const context = {
    candidateBatch: {items:[{url:'https://example.org/role',title:'Fictional role'}],index:0,phase:'check',task:'task',job:'job',events:[],stop:false,verify:true},
    candidateBatchRunning:false, applicationChecks:checks, selectedCandidates:new Map(),
    renderCandidateBatch(){}, saveCandidateBatch(){}, updateCandidateSelection(){}, refreshBatchWorkspace:async()=>{},
    performance:{now:()=>0},setTimeout:callback=>callback(), element:()=>node(),
    document:{querySelector:selector=>{if(!nodes.has(selector))nodes.set(selector,node());return nodes.get(selector);}},
    async api(path, body) {
      requests.push([path, body.task_id]);
      if (incompleteFirst && requests.length === 1) return {status: 'complete'};
      return {
        status:'complete',checked_url:listingIdentity.canonical_url,result:'Manual review needed',current,
        listing_identity:current?listingIdentity:null,listing_revision:current?listingRevision:null,
      };
    },
  };
  const execute = vm.runInNewContext(`${helper}\n${source.split('\n').find(line=>line.startsWith('function searchTitleNotice('))}\n${source.slice(start,end)}\nrunCandidateBatch`, context);
  await execute();
  if (incompleteFirst) {
    assert.equal(context.candidateBatch.task, 'task');
    assert.equal(context.candidateBatch.index, 0);
    assert.match(nodes.get('#candidate-batch-status').textContent, /Inspection paused: Application check result is incomplete/);
    await execute();
    assert.deepEqual(requests, [['/api/application-check/status', 'task'], ['/api/application-check/status', 'task']]);
    assert.equal(context.candidateBatch, null);
  }
  return {check:checks.get('job'),status:nodes.get('#candidate-batch-status').textContent};
}
(async()=>{
  for (const current of [true,false]) {
    const {check,status} = await run(current);
    assert.equal(check.url,'https://example.org/role');
    assert.equal(check.text,'Manual review needed');
    assert.equal(check.current,current);
    assert.equal(message(check,listingIdentity),current?'Manual review needed':stale);
    assert.equal(message(check,{...listingIdentity,canonical_url:'https://example.org/new-role'}),
      current?`${stale} Earlier check was “Manual review needed”`:stale);
    assert.match(status,/Finished: 1 of 1/);
  }
  assert.match((await run(true, true)).status, /Finished: 1 of 1/);
  console.log('Batch application-check UI checks passed.');
})().catch(error=>{console.error(error);process.exitCode=1;});
