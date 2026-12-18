const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const receiptHelpers=source.slice(source.indexOf('const formVisualReceiptKey ='),source.indexOf('async function captureFilledFieldViews('));
const start = source.indexOf(' async function inspectVisual(targetSelector=null,destination=null){');
const end = source.indexOf('\n visualButton.addEventListener', start);
assert.ok(start >= 0 && end > start);
const calls = [], store = new Map(), messages = []; let refreshes=0,nonce=0;const starts=new Map();
const panel = {isConnected:true, replaceChildren(){}, append(item){if(item?.text)messages.push(item.text);}};
const context = {
  performance:{now:()=>0},newDraftRequestId:()=>'b-'+(++nonce).toString(16).padStart(32,'0'),
  result:{session_id:'fictional'}, fillInProgress:false, fillCompleted:false,
  visualButton:{disabled:false}, fillButton:null, visualPanel:panel,
  sessionStorage:{getItem:k=>store.get(k),setItem:(k,v)=>store.set(k,v),removeItem:k=>store.delete(k)},
  element:(_tag,text)=>({text,children:[],append(...items){this.children.push(...items)}}), document:{createElement:()=>({})}, refresh:async()=>{refreshes++;},
  setTimeout:fn=>fn(), visualComparisonStatus:()=>'', visualReviewNeedsQueueRefresh:()=>false,
  api:async(path, body)=>{
    if(path === '/api/form/visual-review-start'){
      calls.push(body);
      const task=`form-visual-review-${body.request_id}`;starts.set(task,calls.length);
      return {task_id:task, segment:body.segment, half:body.half, segments:1, target_selector:body.target_selector, page_signature:'page', coverage_complete:true, screenshot:'fixture', record_saved:true};
    }
    const full = starts.get(body.task_id) === 1;
    return {task_id:body.task_id,page_signature:'page',status:'complete', session_id:'fictional',segment:body.segment,half:body.half,target_selector:body.target_selector, visual_freshness:'same', record_saved:true, target_unobserved:calls[0]?.target_selector!=null,
      visual_review:{observations:full ? Array(20).fill({label:'x',visible_value:'y'}) : [], comparisons:[], observation_limit_reached:full}};
  }
};
(async()=>{
  const run = vm.runInNewContext(`${receiptHelpers}
${source.slice(start,end)}; inspectVisual`,context);
  await run();
  assert.deepEqual(calls.map(x=>x.half),[null,0,1]);
  assert.equal(store.size,0);
  calls.length=0; refreshes=0; messages.length=0; await run('fictional-selector');
  assert.equal(calls.length,1);
  assert.equal(calls[0].target_selector,'fictional-selector');
  assert.ok(messages.some(message=>message.includes('could not be identified') && message.includes('overlay or scrolling') && message.includes('manual review')));
  assert.equal(refreshes,1);
  assert.equal(store.size,0);
  assert.equal(context.visualButton.disabled,false);
  console.log('Dense visual segment retry UI check passed.');
})().catch(error=>{console.error(error);process.exitCode=1;});


