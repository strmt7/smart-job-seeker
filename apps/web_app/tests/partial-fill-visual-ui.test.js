const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf(' async function reviewAfterFillFailure(');
const rescanStart = source.indexOf(' async function inspectCurrentPage(');
const rescanEnd = source.indexOf('\n rescan.addEventListener',rescanStart);
assert.ok(rescanStart > start && rescanEnd > rescanStart);
const end = source.indexOf('\n visualButton.addEventListener', start);
assert.ok(start >= 0 && end > start);
assert.ok(source.includes('catch(e){await reviewAfterFillFailure(e,fill);}'), 'the form fill handler must route failures to visual review');

async function exercise(message, visionFails=false, status={active:true,session_id:'fixture',completed_selectors:['#a','#foreign']}, extra={}){
  const events = [], fill = {disabled:true};
  const context = {
    fillCompleted:false, fillButton:fill, fillInProgress:true, visualButton:{disabled:true},
    result:{session_id:'fixture',fields:[{selector:'#a',label:'Name'},{selector:'#b',label:'Email'}]},
    fieldFocus:{hidden:true},fieldFocusSelect:{options:[],replaceChildren(){this.options=[];},append(option){this.options.push(option);}},
    Option:function(label,value){this.label=label;this.value=value;},
    api:async()=>status,
    notify:message=>events.push(['notify',message]),
    panel:{dataset:{},isConnected:true,append:item=>events.push(['warning',item.text])},
    job:{id:'saved'},activeJobId:'saved', activeReviewSession:'fixture',
    rescan:{disabled:false}, recoverReviewSession:async()=>events.push(['recover']),
    startFormReview:async(route,body,job)=>{events.push(['start',route,{...body},job]);return 'new-task';},
    followFormNavigation:async(task,job,previous)=>{
      assert.equal(context.panel.dataset.rescanning, 'true');
      events.push(['follow',task,job,previous.session_id]);
    },
    visualPanel:{replaceChildren:item=>events.push(item ? ['message',item.text] : ['clear-progress']),append:item=>events.push(['visual-error',item.text])},
    element:(_tag,text)=>({text,addEventListener:(type,fn)=>events.push([type,fn])}),
    prepareChangedFormLesson:()=>events.push(['lesson']),
    inspectVisual:async()=>{events.push(['inspect',context.fillInProgress,context.visualButton.disabled]);if(visionFails)throw new Error('fixture unavailable');},
    refresh:async()=>events.push(['refresh']),...extra,
  };
  const handle = vm.runInNewContext(`${source.slice(start,end) + source.slice(rescanStart,rescanEnd)}; reviewAfterFillFailure`,context);
  await handle(typeof message==='string'?{message}:message,fill);
  return {context,events,fill};
}
(async()=>{
  const manualEdits = new Map([[0,'Local correction']]);
  const requests = [];
  let earlier;
  const explicit = await exercise({code:'form_changed',message:'Changed'},false,undefined,{
    document:{activeElement:null},manualEdits,
    startFormReview:async(route,body)=>{requests.push([route,{...body}]);return 'explicit';},
    followFormNavigation:async(task,job,previous)=>{earlier=previous;},
  });
  explicit.context.fillInProgress=false;
  explicit.context.result.origin='https://fixture.invalid';
  await explicit.context.inspectCurrentPage(false);
  assert.deepEqual(requests,[['/api/form/rescan-start',{session_id:'fixture'}]]);
  assert.equal(earlier.manualEdits,manualEdits);
  assert.equal(earlier.fields,explicit.context.result.fields);
  assert.equal(earlier.jobId,'saved');
  assert.equal(earlier.origin,explicit.context.result.origin);
  assert.equal(earlier.suggestions,undefined);
  const partial = await exercise('Autofill stopped after 1 successful field commands; review the browser.');
  assert.ok(partial.events.some(event=>event[0]==='warning'));
  assert.ok(partial.events.some(event=>event[0]==='inspect' && event[1]===false && event[2]===false));
  assert.equal(partial.context.fillCompleted,true);
  assert.equal(partial.context.fieldFocus.hidden,false);
  assert.deepEqual(partial.context.fieldFocusSelect.options.map(option=>option.value),['#a']);
  assert.ok(partial.events.some(event=>event[0]==='warning'&&event[1].includes('1 completed field is absent')));
  assert.equal(partial.fill.disabled,true);
  const recordFailure = await exercise('No fields were filled because the attempt record could not be written: fixture');
  assert.ok(recordFailure.events.every(event=>event[0]!=='inspect'));
  assert.equal(recordFailure.fill.disabled,false);
  assert.equal(recordFailure.context.fillCompleted,false);
  const phoneHold = await exercise('No fields were filled: the phone-country control needs manual review. Clear the phone answer and retry other fields, then enter the phone number in the visible browser after checking the selected country.');
  assert.ok(phoneHold.events.every(event=>event[0]!=='inspect' && event[0]!=='warning'));
  assert.ok(phoneHold.events.some(event=>event[0]==='message' && event[1].includes('Clear the phone answer')));
  assert.equal(phoneHold.fill.disabled,false);
  assert.equal(phoneHold.context.fillCompleted,false);
  const preflight = await exercise('No fields were filled because network observation was unavailable: Check the employer site before retrying.');
  assert.ok(preflight.events.every(event=>event[0]!=='inspect'));
  assert.ok(preflight.events.some(event=>event[0]==='message' && event[1].includes('Check the employer site')));
  assert.equal(preflight.fill.disabled,true);
  assert.equal(preflight.context.fillCompleted,false);
  const existingValue = await exercise('No fields were filled because an existing value needs review: fixture. Unselect that field or inspect the browser, then retry.');
  assert.ok(existingValue.events.every(event=>event[0]!=='inspect'));
  assert.ok(existingValue.events.some(event=>event[0]==='message' && event[1].includes('Unselect that field')));
  assert.equal(existingValue.fill.disabled,false);
  assert.equal(existingValue.context.fillCompleted,false);
  for (const message of ['The lessons used for these suggestions changed; inspect the current page again','The lessons used for these suggestions changed or expired. Inspect the current page again','Form lessons could not be checked; inspect the current page again; manual-review status could not be saved: fixture']) {
    const stale = await exercise(message);
    assert.ok(stale.events.some(event=>event[0]==='message' && event[1].includes('No fields were filled in this attempt')));
    assert.ok(stale.events.every(event=>event[0]!=='inspect' && event[0]!=='warning'));
    assert.equal(stale.fill.disabled,true);
    assert.equal(stale.context.fillCompleted,false);
  }
  const listing = await exercise({code:'listing_changed',message:'The listing has changed.'});
  assert.equal(listing.fill.disabled,true);
  assert.equal(listing.context.fillButton,null);
  assert.equal(listing.context.fillCompleted,false);
  assert.ok(listing.events.some(([event,text])=>event==='message' && text.includes('No fields were filled. The saved job changed.')));
  assert.deepEqual(listing.events.map(([event])=>event),['notify','message','refresh']);
  const late = await exercise({code:'fill_review_invalidated',message:'Autofill stopped after checking one field. Job or destination changed.'});
  assert.equal(late.fill.disabled,true);
  assert.equal(late.context.fillButton,null);
  assert.deepEqual(late.events.map(([event])=>event),['notify','message','refresh']);
  assert.ok(late.events.some(([event,text])=>event==='message' && text.includes('checking one field') && !text.includes('No fields were filled')));
  const added = {code:'questions_added',message:'A new question appeared.'};
  const proposed = await exercise(added);
  assert.deepEqual(proposed.events.filter(([type])=>type==='start'||type==='follow'),[
    ['start','/api/form/rescan-start',{session_id:'fixture',after_addition:true,job_id:'saved'},'saved'],
    ['follow','new-task','saved','fixture']
  ]);
  assert.equal(proposed.context.fillCompleted,true);
  assert.equal(proposed.context.panel.dataset.rescanning, undefined);
  const interrupted = await exercise(added,false,undefined,{followFormNavigation:async()=>{throw Error('interrupted');}});
  assert.equal(interrupted.context.panel.dataset.rescanning, undefined);
  assert.ok(interrupted.events.some(([type])=>type==='recover'));
  assert.equal(proposed.fill.disabled,true);
  assert.ok(!proposed.events.some(([type])=>type==='inspect'));
  for (const extra of [{activeJobId:'other'}, {activeReviewSession:'replacement'}, {rescan:{disabled:true}}]) {
    const paused = await exercise(added,false,undefined,extra);
    assert.ok(!paused.events.some(([type])=>type==='start'||type==='inspect'));
  }
  const conflict = await exercise({...added,message:'Network observation was unavailable'});
  assert.ok(!conflict.events.some(([type])=>type==='start'));
  const failed = await exercise(added,false,undefined,{
    startFormReview:async()=>{throw Error('The previous answer changed');}
  });
  assert.equal(failed.context.rescan.disabled,false);
  assert.equal(failed.events.at(-1)[0],'recover');
  assert.ok(failed.events.some(([type,message])=>type==='message' && message.includes('could not be verified')));
  const changed = await exercise({code:'form_changed',message:'A question was added.'});
  assert.deepEqual(changed.events.slice(0,2).map(([type])=>type), ['notify','clear-progress']);
  assert.ok(changed.events.some(event=>event[0]==='warning' && event[1].includes('Inspect current page')));
  assert.ok(changed.events.every(event=>event[0]!=='inspect' && event[0]!=='lesson'));
  changed.events.find(event=>event[0]==='click')[1]();
  assert.ok(changed.events.some(event=>event[0]==='lesson'));
  for (const error of [
    {code:'fill_network_uncertain',message:'Activity requires review.'},
    'A non-GET/HEAD request or outgoing WebSocket frame was observed during filling.',
  ]) {
    const paused = await exercise(error);
    assert.ok(paused.events.every(event=>event[0]!=='inspect'));
    assert.ok(paused.events.some(event=>event[0]==='visual-error' && event[1].includes('Automatic visual review paused')));
  }
  const observed = await exercise('Autofill stopped. A non-GET/HEAD request was observed during filling.');
  assert.ok(observed.events.every(event=>event[0]!=='inspect'));
  assert.ok(observed.events.some(event=>event[0]==='visual-error' && event[1].includes('Automatic visual review paused')));
  const unavailable = await exercise('Autofill stopped. Network observation was unavailable during filling; requests may have occurred.');
  assert.ok(unavailable.events.every(event=>event[0]!=='inspect'));
  assert.ok(unavailable.events.some(event=>event[0]==='visual-error' && event[1].includes('Automatic visual review paused')));
  const uncertain = await exercise('Connection interrupted');
  assert.ok(uncertain.events.some(event=>event[0]==='inspect'));
  const changedSession = await exercise('Connection interrupted',false,{active:true,session_id:'different',completed_selectors:['#a']});
  assert.equal(changedSession.context.fieldFocus.hidden,true);
  assert.ok(changedSession.events.some(event=>event[0]==='warning'&&event[1].includes('could not be recovered')));
  const failedVision = await exercise('Connection interrupted',true);
  assert.ok(failedVision.events.some(event=>event[0]==='visual-error' && event[1].includes('Inspect the live form manually')));
  assert.equal(failedVision.fill.disabled,true);
  console.log('Partial-fill visual review UI checks passed.');
})().catch(error=>{console.error(error);process.exitCode=1;});
