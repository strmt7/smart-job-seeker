const assert = require('node:assert/strict');
const fs = require('node:fs');
const test = require('node:test');
const vm = require('node:vm');
const {webcrypto} = require('node:crypto');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('let draftBatch=null');
const end = source.indexOf('function saveReviewQueue(', start);
assert.ok(start !== -1 && end > start);
const scopedRead = source.match(/^async function readReviewQueueJobs\(ids\) \{[\s\S]*?^\}/m)?.[0];
const requestId = source.match(/^function newDraftRequestId\(\) \{[\s\S]*?^\}/m)?.[0];
const reviewLabels = source.match(/^const reviewQueueLabels = new Map\(\[[\s\S]*?^\]\);/m)?.[0];
assert.ok(scopedRead && requestId && reviewLabels);
const routines = [scopedRead, requestId, reviewLabels];
const flush = () => new Promise(resolve => setImmediate(resolve));
const complete = (job, kind) => ({status:'complete', saved:true, current:true, job_id:job, kind});

function row(id, archived = false) {
  return {job:{id, title:id.toUpperCase(), employer:'Fictional employer', state:'shortlisted'}, archived};
}

function setup(handler, {ranked = false, reconciled = !ranked, batch, kind = 'cv'} = {}) {
  const nodes = new Map(), storage = new Map(), calls = [];
  // These are pre-migration tab receipts. New batches run through the
  // workspace and are covered by preparation-ui.test.js.
  storage.set('waypoint-draft-batch', JSON.stringify(batch ?? {
    ids: ['a','b'], kind, index:0, events:[], task:null, starting:false, stop:false,
  }));
  const context = {
    crypto:webcrypto,
    rankedRecovery:ranked,
    selectionReconciled:reconciled,
    reviewSelectedJobs:new Set(['a','b']),
    state:{jobs:ranked ? [] : [row('a'), row('b')]},
    document:{querySelector(selector) {
      if (!nodes.has(selector)) nodes.set(selector, {
        textContent:'', hidden:false, disabled:false, value:kind, children:[],
        addEventListener(name, fn) { this[name] = fn; },
        replaceChildren(...children) { this.children = children; },
      });
      return nodes.get(selector);
    }},
    sessionStorage:{getItem:key=>storage.get(key), setItem:(key,value)=>storage.set(key,value), removeItem:key=>storage.delete(key)},
    updateReviewSelection(){},
    element:(tag,text)=>({tag,text}),
    setTimeout:fn=>fn(),
    refresh:async()=>{ throw Error('Drafting must not require the full snapshot'); },
    api:async (path, body) => {
      calls.push({path,body});
      return handler(path,body);
    },
    readWorkspace:async (path, body) => {
      calls.push({path,body});
      if (path === '/api/jobs/review-queue') {
        const reply = handler(path,body);
        if (reply !== undefined) return reply;
        return {jobs:body.ids.map(id => {
          const item = context.state.jobs.find(saved => saved.job.id === id);
          return {...item?.job,id,status:item ? (item.archived ? 'archived' : 'ready') : 'missing'};
        })};
      }
      return handler(path,body);
    },
  };
  vm.runInNewContext([...routines, source.slice(start,end)].join('\n'), context);
  return {context,nodes,calls,storage};
}

const starts = fixture => fixture.calls.filter(call => call.path === '/api/draft/start');
const statuses = fixture => fixture.calls.filter(call => call.path === '/api/draft/status');
const click = async (fixture, selector = '#batch-draft') => {
  await fixture.nodes.get(selector).click();
  await flush();
};
function normal(path, body) {
  if (path === '/api/jobs/review-queue') return undefined;
  if (path === '/api/draft/pending') return {task_id:null};
  if (path === '/api/draft/start') return {task_id:body.request_id};
  if (path === '/api/draft/status') return complete(body.job_id, body.kind);
  throw Error(`Unexpected request ${path}`);
}

test('a batch starts and collects one document for the exact saved job and kind', async () => {
  const fixture = setup(normal, {kind:'both'});
  await click(fixture);
  const expected = [['a','cv'],['a','cover_letter'],['b','cv'],['b','cover_letter']];
  assert.deepEqual(starts(fixture).map(({body})=>[body.id,body.kind]), expected);
  assert.ok(starts(fixture).every(({body})=>body.batch === true));
  assert.deepEqual(statuses(fixture).map(({body})=>[body.job_id,body.kind]), expected);
  assert.match(fixture.nodes.get('#batch-draft-status').textContent, /finished: 4 of 4 documents/);
});

test('a batch skips an archived job and drafts the next role', async () => {
  const fixture = setup(normal);
  fixture.context.state.jobs[0].archived = true;
  await click(fixture);
  assert.deepEqual(starts(fixture).map(({body})=>body.id), ['b']);
  assert.match(fixture.nodes.get('#batch-draft-log').children[0].text, /Skipped.*job is archived/);
});

test('a resumed batch skips a job whose posting closed in another session', async () => {
  const batch = {ids:['a','b'],kind:'cv',index:0,events:[],task:null,starting:false,stop:false};
  for (const ranked of [false, true]) {
    const fixture = setup((path,body) => {
      if (path === '/api/jobs/review-queue') return {jobs:body.ids.map(id => ({
        id,title:`Role ${id}`,employer:'Fictional employer',status:id === 'a' ? 'unavailable' : 'ready',
      }))};
      return normal(path,body);
    }, {ranked,reconciled:false,batch});
    await click(fixture);
    assert.deepEqual(starts(fixture).map(({body})=>body.id), ['b']);
    assert.deepEqual(statuses(fixture).map(({body})=>body.job_id), ['b']);
    assert.match(fixture.nodes.get('#batch-draft-log').children[0].text, /Role a.*closed or unverified/);
    assert.equal(fixture.storage.has('waypoint-draft-batch'),false);
  }
});

test('a definitive admission refusal advances the batch to the next saved role', async () => {
  const fixture = setup((path,body) => {
    if (path === '/api/jobs/review-queue') return {jobs:body.ids.map(id => ({
      id,title:`Role ${id}`,employer:'Fictional employer',status:'ready',
    }))};
    if (path === '/api/draft/start' && body.id === 'a') {
      const error = Error('Check the closed or unverified posting before drafting.');
      error.code = 'draft_batch_job_unavailable';
      throw error;
    }
    return normal(path,body);
  });
  await click(fixture);
  assert.deepEqual(starts(fixture).map(({body})=>body.id), ['a','b']);
  assert.deepEqual(statuses(fixture).map(({body})=>body.job_id), ['b']);
  assert.match(fixture.nodes.get('#batch-draft-log').children[0].text, /Role a.*closed or unverified/);
  assert.equal(fixture.storage.has('waypoint-draft-batch'),false);
});

test('a mismatched eligibility read pauses without losing the batch or starting a draft', async () => {
  const fixture = setup((path,body) => {
    if (path === '/api/jobs/review-queue') return {jobs:[{
      id:'different-role',title:'Wrong role',employer:'Fictional employer',status:'ready',
    }]};
    return normal(path,body);
  });
  await click(fixture);
  assert.equal(starts(fixture).length,0);
  assert.equal(JSON.parse(fixture.storage.get('waypoint-draft-batch')).index,0);
  assert.match(fixture.nodes.get('#batch-draft-status').textContent, /paused.*did not match the queue/);
});

test('a lost start reply can be recovered from a pending or saved draft', async () => {
  for (const usePending of [true,false]) {
    let pending = null;
    const fixture = setup((path,body)=>{
      if (path === '/api/draft/pending') return usePending && pending ? {task_id:pending,job_id:'a'} : {task_id:null};
      if (path === '/api/draft/start' && body.id === 'a') {
        pending = body.request_id;
        throw Error('Connection lost');
      }
      if (path === '/api/draft/read') return {current:false,result:{kind:'cv'}};
      if (path === '/api/draft/status' && body.task_id === pending) {
        if (!usePending) throw Error('Draft task not found');
        pending = null;
      }
      return normal(path,body);
    });
    await click(fixture);
    assert.match(fixture.nodes.get('#batch-draft-status').textContent, /paused.*Connection lost/);
    await click(fixture);
    assert.equal(starts(fixture).length,2);
    assert.match(fixture.nodes.get('#batch-draft-status').textContent, /finished: 2 of 2 documents/);
    if (!usePending) assert.match(fixture.nodes.get('#batch-draft-log').children[0].text, /historical/);
  }
});

test('explicit skip requires confirmation that neither a pending nor saved draft exists', async () => {
  for (const result of ['missing','active','saved']) {
    let lost = null;
    const fixture = setup((path,body)=>{
      if (path === '/api/draft/pending' && lost && result === 'active') return {task_id:lost,job_id:'a'};
      if (path === '/api/draft/start' && body.id === 'a') {
        lost = body.request_id;
        throw Error('Connection lost');
      }
      if (path === '/api/draft/read') {
        if (result === 'saved') return {current:true,result:{kind:'cv'}};
        throw Error('Saved draft not found');
      }
      return normal(path,body);
    });
    await click(fixture);
    await click(fixture, '#batch-draft-skip');
    const message = fixture.nodes.get('#batch-draft-status').textContent;
    if (result === 'missing') {
      assert.match(message, /finished: 2 of 2 documents/);
      assert.match(fixture.nodes.get('#batch-draft-log').children[0].text, /Skipped/);
    } else {
      assert.match(message, result === 'active' ? /A draft is pending/ : /matching saved draft exists/);
      assert.equal(starts(fixture).length,1);
    }
  }
});

test('ranked recovery collects the active draft and checks each remaining exact role', async () => {
  const batch = {ids:['a','archived','missing','b'],kind:'cv',index:0,events:[],task:'owned-task',starting:false,stop:false};
  const fixture = setup((path,body)=>{
    if (path === '/api/jobs/review-queue') {
      return {jobs:body.ids.map(id => ({...row(id).job,
        status:['archived','missing'].includes(id) ? id : 'ready',
      }))};
    }
    return normal(path,body);
  }, {ranked:true,batch});
  assert.match(fixture.nodes.get('#batch-draft-status').textContent, /paused/);
  assert.equal(fixture.calls.length,0);
  await click(fixture);
  assert.deepEqual(fixture.calls.filter(({path})=>path === '/api/jobs/review-queue').flatMap(({body})=>body.ids), ['archived','missing','b']);
  assert.deepEqual(statuses(fixture).map(({body})=>[body.job_id,body.kind]), [['a','cv'],['b','cv']]);
  assert.deepEqual(starts(fixture).map(({body})=>body.id), ['b']);
  assert.equal(fixture.storage.has('waypoint-draft-batch'),false);
  assert.equal(fixture.nodes.get('#batch-draft').hidden,true);
});
