'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const path = require('node:path');
class Node {
  constructor(tag, text = '', className = '') { Object.assign(this, { tag, textContent: text, className, children: [], listeners: {}, attributes: {}, isConnected: true }); this.classList = { add: name => { this.className += ' ' + name; } }; }
  append(...nodes) { this.children.push(...nodes); }
  replaceChildren(...nodes) { this.children = nodes; }
  setAttribute(key, value) { this.attributes[key] = value; }
  addEventListener(type, listener) { this.listeners[type] = listener; }
  focus() { this.focused = true; }
}
function find(root, predicate) { if (predicate(root)) return root; for (const node of root.children) { const result = find(node, predicate); if (result) return result; } }
const disclosureWith = (root, label) => find(root, node => node.tag === 'details' && node.children[0]?.textContent === label);
const button = (root, text) => find(root, node => node.tag === 'button' && node.textContent === text);
const status = root => find(root, node => node.attributes.role === 'status');
const settle = () => new Promise(resolve => setImmediate(resolve));
function harness(api, onFinished, latest = () => null) {
  const timers = [], window = {}, buttons = [];
  const element = (tag, text, style) => {
    const node = new Node(tag, text, style);
    if (tag === 'button') buttons.push(node);
    return node;
  };
  const document = { createElement: element, querySelectorAll: selector => buttons.filter(node =>
    node.isConnected && node.className.split(' ').some(name => selector === '.' + name)) };
  vm.runInNewContext(fs.readFileSync(path.join(__dirname, '../web/source-copy.js'), 'utf8'), { window, URL, performance, crypto: require('node:crypto').webcrypto, document, setTimeout: callback => { timers.push(callback); } });
  const sourceApi = async (route, body) => {
    if (route === '/api/job-source/status' && body?.job_id) return latest(body.job_id, body.completed_copy === true);
    return api(route, body);
  };
  return {
    actions: (id, attempt, documents=[]) => window.WaypointSourceCopies.previewAction(id, attempt, {api:sourceApi, documents:typeof documents === 'function' ? documents : () => documents, element, onFinished}),
    preview: (preview, options) => window.WaypointSourceCopies.previewView(preview, element, options),
    create: (id, disclosure, documents=[], showProgress) => window.WaypointSourceCopies.create({ id }, { api:sourceApi, element, onFinished, disclosure, showProgress, documents:()=>documents }),
    saved: (id, attempt) => window.WaypointSourceCopies.savedPageDetails(id, attempt, {api, element, onFinished}),
    tick: async () => { assert(timers.length, 'Expected a scheduled status poll'); timers.shift()(); await settle(); },
  };
}
(async () => {
  const documents = Array.from({length: 5003}, (_, index) => ({
    id: `saved-${index}`, name: `Candidate PDF ${String(index).padStart(4, '0')}.pdf`, size: 1024,
  }));
  const checkId = 'c7'.repeat(16);
  let submitted;
  const instance = harness(async (route, body) => {
    if (route.endsWith('/visual-review-candidates')) {
      assert.equal(body.document_id, 'saved-204');
      return {reviews: [{attempt_id: checkId, started_at: 1, context_current: true,
        status: 'complete', report: {complete: true}}]};
    }
    if (route.endsWith('/pending')) return {active: false};
    if (route.endsWith('/preview-start')) {
      submitted = body;
      return {task_id: 'picked-pdfs'};
    }
    if (route.endsWith('/status')) return {task_id: 'picked-pdfs', job_id: 'long-library', status: 'complete'};
    throw Error(`Unexpected route ${route}`);
  });
  let libraryReads = 0;
  const picker = instance.actions('long-library', 'source', () => { libraryReads++; return documents; });
  assert.equal(libraryReads, 0, 'Closed PDF pickers defer scanning the library');
  const add = button(picker, 'Add PDF');
  add.listeners.click();
  const list = find(picker, node => node.className === 'source-document-list');
  const selectedFile = row => find(row, node => node.attributes['aria-label'] === 'Selected PDF');
  const cv = selectedFile(list.children[0]);
  assert.equal(cv.children.length, 51, 'Opening a row mounts only 50 available PDFs and the placeholder');
  assert(!cv.children.some(option => option.value === 'saved-204'));
  const next = button(picker, 'Next PDFs');
  for (let page = 1; page < 5; page++) next.listeners.click();
  assert(find(picker, node => node.textContent === 'Page 5 of 101'));
  assert(cv.children.some(option => option.value === 'saved-204'));
  cv.value = 'saved-204';
  cv.listeners.change();
  await button(list.children[0], 'Find saved visual check').listeners.click();
  const review = find(list.children[0], node => node.attributes['aria-label'] === 'Saved visual check');
  review.value = checkId;
  add.listeners.click();
  const letter = selectedFile(list.children[1]);
  const purpose = find(list.children[1], node => node.attributes['aria-label'] === 'Document purpose');
  purpose.value = 'cover_letter';
  purpose.listeners.change();
  const search = find(picker, node => node.attributes['aria-label'] === 'Find a saved PDF');
  search.value = '5002';
  search.listeners.input();
  assert.equal(cv.value, 'saved-204');
  assert.equal(review.value, checkId);
  assert.deepEqual(letter.children.map(option => option.value), ['', 'saved-5002']);
  letter.value = 'saved-5002';
  letter.listeners.change();
  await button(picker, 'Try autofill offline').listeners.click();
  assert.deepEqual(JSON.parse(JSON.stringify(submitted.selected_documents)), [
    {document_id: 'saved-204', role: 'cv', purpose: '', visual_attempt: checkId},
    {document_id: 'saved-5002', role: 'cover_letter', purpose: ''},
  ]);
})().catch(error => { console.error(error); process.exitCode = 1; });
(async () => {
  const starts = [], polled = [];
  const instance = harness(async (route, body) => {
    if (route.endsWith('/pending')) return {active: false};
    if (route.endsWith('/preview-start')) {
      starts.push(JSON.parse(JSON.stringify(body)));
      if (starts.length === 1) throw new TypeError('The local admission reply was interrupted');
      return {task_id: 'accepted-task'};
    }
    if (route.endsWith('/status')) {
      polled.push(body.task_id);
      return {job_id: 'selected-job', task_id: 'accepted-task', status: 'complete'};
    }
    throw Error(`Unexpected route ${route}`);
  });
  const preview = instance.actions('selected-job', 'saved-copy');
  await button(preview, 'Try autofill offline').listeners.click();
  assert.equal(starts.length, 2);
  assert.deepEqual(starts[0], starts[1]);
  assert.match(starts[0].operation_key, /^[a-f0-9]{32}$/);
  assert.equal(starts[0].attempt_id, 'saved-copy');
  assert.deepEqual(polled, ['accepted-task']);

  let refusals = 0;
  const refused = harness(async route => {
    if (route.endsWith('/pending')) return {active: false};
    assert.equal(route, '/api/job-source/preview-start');
    refusals++;
    throw Object.assign(new Error('The saved copy changed.'), {httpStatus: 409});
  }).actions('selected-job', 'stale-copy');
  await button(refused, 'Try autofill offline').listeners.click();
  assert.equal(refusals, 1);
  assert.equal(status(refused).textContent, 'The saved copy changed.');

  for (const activeJob of ['selected-job', 'other-job']) {
    const active = [];
    const owner = harness(async (route, body) => {
      if (route.endsWith('/pending')) return {active: true, job_id: activeJob, task_id: 'older-task', preview: true};
      assert.equal(route, '/api/job-source/status', 'The existing run cannot admit the current selection');
      active.push(body.task_id);
      return {job_id: activeJob, task_id: 'older-task', status: 'complete'};
    });
    const action = owner.actions('selected-job', 'different-copy');
    await button(action, 'Try autofill offline').listeners.click();
    assert.match(status(action).textContent, /already has a page task running/);
    assert.deepEqual(active, ['older-task']);
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
(async () => {
  const identity = {task_id:'run-stop', job_id:'prepared-job', preview:true};
  const progress = {...identity, status:'running', phase:'rehearsal',
    preparation:{source_attempt_id:'source-copy',saved_contacts:true,documents:[{document_id:'unresolved-pdf'}]}, cancelling:false};
  const saved = {...identity, status:'cancelled', kind:'recorded_preview',
    retained_preparation:{status:'saved',name:'stopped-preparation-manifest.json'}};
  let active = true, requests = 0, release, polls = 0, refreshed = 0;
  const h = harness(async (route, body) => {
    if (route.endsWith('/pending')) return {...identity, active};
    assert.equal(body.task_id, identity.task_id);
    if (route.endsWith('/status')) {
      polls++;
      return active ? progress : saved;
    }
    assert.equal(route, '/api/job-source/cancel');
    requests++;
    return new Promise(resolve => { release = resolve; });
  }, () => { refreshed++; }, () => active ? null : saved);
  const panel = h.create(identity.job_id);
  await settle();
  const record=disclosureWith(panel,'Record details');
  assert(record && !record.open);
  assert(find(record,node=>node.tag==='code' && node.textContent==='source-copy'));
  const live=status(panel);
  assert.match(live.textContent,/saved contacts/);
  assert.match(live.textContent,/1 PDF selected/);
  assert.doesNotMatch(live.textContent,/source-copy|unresolved-pdf/);
  const other=h.create('unrelated-job');
  await settle();
  assert.match(status(other).textContent,/prepared for another job/);
  assert.doesNotMatch(status(other).textContent,/source-copy|saved contacts|PDF/);
  assert(!disclosureWith(other,'Record details'));
  record.open=true;
  const current=live.textContent;
  let repeated=0;
  Object.defineProperty(live,'textContent',{get(){return this.value ?? current;},
    set(text){this.value=text;repeated++;}});
  await h.tick();
  assert.equal(repeated,0,'Polling the same progress must not repeat a live announcement');
  assert.equal(disclosureWith(panel,'Record details'),record);
  assert(record.open);
  const stop = button(panel, 'Stop preparation');
  const pending = stop.listeners.click();
  await h.tick();
  assert(stop.disabled, 'An older poll cannot reopen a stop request');
  await stop.listeners.click();
  assert.equal(requests, 1);
  release({ok:true,stop_state:'requested'});
  await pending;
  await h.tick();
  assert(stop.disabled, 'Accepted cancellation remains pending until the terminal report');
  assert.match(status(panel).textContent, /Stopping/);
  active = false;
  await h.tick();
  assert.equal(refreshed, 1);
  assert(stop.hidden);
  assert(!disclosureWith(panel,'Record details'));
  assert.match(status(panel).textContent, /Stopped\..*stopped-preparation-manifest/);
  const reopened = h.create(identity.job_id);
  await settle();
  assert.match(status(reopened).textContent, /Stopped\..*stopped-preparation-manifest/);
  assert.equal(polls, 5, 'One unchanged poll, two cancellation polls, startup and the terminal result');
  assert.equal(requests, 1);
})().catch(error => { console.error(error); process.exitCode = 1; });
(async () => {
  const identity = {task_id:'run-late', job_id:'prepared-job'};
  let rejectStop, acknowledged = false, done = false;
  const h = harness(async route => {
    if (route.endsWith('/pending')) return {...identity, active:true};
    if (route.endsWith('/cancel')) return new Promise((_, reject) => { rejectStop = reject; });
    assert.equal(route, '/api/job-source/status');
    return {...identity, status:done ? 'cancelled' : 'running', phase:'rehearsal',
      preparation:{}, cancelling:acknowledged};
  });
  const panel = h.create(identity.job_id);
  await settle();
  const stop = button(panel, 'Stop preparation');
  const pending = stop.listeners.click();
  acknowledged = true;
  await h.tick();
  rejectStop(Error('Lost response'));
  await pending;
  assert(stop.disabled, 'A lost response cannot undo server-confirmed cancellation');
  assert.doesNotMatch(status(panel).textContent, /Lost response/);
  done = true;
  await h.tick();
  assert.match(status(panel).textContent, /Stopped\./);
})().catch(error => { console.error(error); process.exitCode = 1; });
(async () => {
  let recovering = true, pendingReads = 0, savedReads = 0;
  const h = harness(async route => {
    assert.equal(route, '/api/job-source/pending');
    pendingReads++;
    return recovering ? {active:false,cleanup:{status:'recovering'}} : {active:false};
  }, undefined, job_id => {
    assert(!recovering, 'Read the interrupted record after the recovery commit');
    savedReads++;
    return {job_id,status:'interrupted',kind:'recorded_preview',record_saved:false,
      error:'The previous session ended before this attempt finished.',
      retained_preparation:{status:'saved'}};
  });
  const row = new Node('details');
  row.open = true;
  const panel = h.create('interrupted', row);
  await settle();
  assert.match(status(panel).textContent, /Recovering the previous attempt/);
  assert.equal(savedReads, 0);
  row.open = false;
  row.listeners.toggle();
  await h.tick();
  assert.equal(pendingReads, 1, 'Closed panels stop recovery polling');

  row.open = true;
  row.listeners.toggle();
  await settle();
  recovering = false;
  await h.tick();
  assert.equal(savedReads, 1);
  assert.match(status(panel).textContent, /Retained files are listed/);
  assert.equal(button(panel, 'Save page copy').disabled, false);
})().catch(error => { console.error(error); process.exitCode = 1; });
(async () => {
  for (const [outcome, inventory, expected] of [
    ['failed','saved',/Fictional original failure.*stopped-preparation-manifest\.json/],
    ['cancelled','saved',/Stopped\..*stopped-preparation-manifest\.json/],
    ['failed','unavailable',/Fictional original failure.*inventory is unavailable/],
  ]) {
    const saved = harness(async () => ({job_id:'fictional-job',attempt_id:'fictional-attempt',details:{
      kind:'recorded_preview',status:outcome,error:'Fictional original failure',
      retained_preparation:{status:inventory,name:'stopped-preparation-manifest.json'},
    }})).saved('fictional-job','fictional-attempt');
    saved.open = true;
    await saved.listeners.toggle();
    assert.match(saved.children[1].children[0].textContent,expected);
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
(async () => {
  const pendingDetails = [];
  const archived = harness((route, body) => {
    assert.equal(route, '/api/attempts/source-page-details');
    assert.equal(body.id, 'archive-job');
    assert.equal(body.attempt_id, 'archive-attempt');
    return new Promise(resolve => pendingDetails.push(resolve));
  }).saved('archive-job', 'archive-attempt');
  assert.equal(pendingDetails.length, 0);
  const answer = {job_id:'archive-job',attempt_id:'archive-attempt',details:{
    kind:'recorded_preview',preview:{views:[{kind:'page',section:12,fields:[]}]},
  }};
  archived.open = true;
  const closedRequest = archived.listeners.toggle();
  archived.open = false;
  archived.listeners.toggle();
  pendingDetails.shift()(answer);
  await closedRequest;
  assert.equal(find(archived, node => node.textContent === 'Page · Section 12'), undefined);
  archived.open = true;
  const wrong = archived.listeners.toggle();
  pendingDetails.shift()({...answer,attempt_id:'another-attempt'});
  await wrong;
  assert(find(archived, node => node.textContent === 'Saved page details did not match this attempt.'));
  const retry = button(archived, 'Retry saved page details').listeners.click();
  pendingDetails.shift()(answer);
  await retry;
  assert(find(archived, node => node.textContent === 'Page · Section 12'));

  for(const [enabled,action] of [[false,'Try autofill offline'],[true,'Try autofill offline'],[true,'Preview saved page']]){
    let request;const instance=harness(async(route,body)=>{if(route.endsWith('/pending'))return {active:false};if(route.endsWith('/preview-start')){request=body;return {task_id:'history-task'};}if(route.endsWith('/status'))return {status:'complete',task_id:'history-task',job_id:'history-job'};throw Error('Unexpected history route');});
    const controls=instance.actions('history-job','source');const label=find(controls,node=>node.tag==='label'&&node.children.some(child=>child.textContent==='Use checked career history'));const checkbox=label.children[0];assert.equal(Boolean(checkbox.checked),false);checkbox.checked=enabled;await button(controls,action).listeners.click();assert.equal(request.use_saved_history===true,enabled&&action==='Try autofill offline');assert.equal(request.career_history,undefined);assert.equal(request.use_saved_contacts,undefined);
  }
  for(const [enabled,action] of [[false,'Try autofill offline'],[true,'Try autofill offline'],[true,'Preview saved page']]){
    let request;const instance=harness(async(route,body)=>{if(route.endsWith('/pending'))return {active:false};if(route.endsWith('/preview-start')){request=body;return {task_id:'facts-task'};}if(route.endsWith('/status'))return {status:'complete',task_id:'facts-task',job_id:'facts-job'};throw Error('Unexpected facts route');});
    const controls=instance.actions('facts-job','source');const label=find(controls,node=>node.tag==='label'&&node.children.some(child=>child.textContent==='Use reviewed qualifications'));const checkbox=label.children[0];assert.equal(Boolean(checkbox.checked),false);checkbox.checked=enabled;await button(controls,action).listeners.click();assert.equal(request.use_reviewed_facts===true,enabled&&action==='Try autofill offline');assert.equal(request.facts,undefined);assert.equal(request.candidate_facts,undefined);
  }
  const factsOnly=harness(async()=>{}).preview({views:[],candidate_facts_current:false,rehearsal:{scope:'saved_candidate_materials',candidate_source:{contacts_selected:false,facts_selected:true,documents:[]}}},{});
  assert(find(factsOnly,node=>node.textContent.includes('Reviewed qualifications have changed')));
  assert(find(factsOnly,node=>node.textContent==='You selected your reviewed qualifications for autofill. Check the answers and remaining steps. The employer’s site may run additional checks.'));
  const historyOnly=harness(async()=>{}).preview({views:[],rehearsal:{scope:'saved_candidate_materials',candidate_source:{contacts_selected:false,history_selected:true,documents:[]}}},{});
  assert(find(historyOnly,node=>node.textContent==='You selected your checked career history for autofill. Check the answers and remaining steps. The employer’s site may run additional checks.'));
  const staleHistory=harness(async()=>{}).preview({views:[],candidate_profile_current:false,rehearsal:{scope:'saved_candidate_materials',candidate_source:{history_selected:true,documents:[]}}},{});
  assert(find(staleHistory,node=>node.textContent==='Your profile has changed. Check the saved answers against your current details.'));
  const pdfs=[{id:'one',name:'Candidate CV.pdf',size:1024},{id:'two',name:'Letter.pdf',size:2048},{id:'three',name:'Registration.pdf',size:512},{id:'four',name:'Template.docx',size:4096}];
  const checkId = 'ab'.repeat(16);
  let selectedRequest;
  const selectionHarness=harness(async(route,body)=>{
    if (route.endsWith('/visual-review-candidates')) {
      assert.equal(body.job_id, 'document-job');
      assert.equal(body.document_id, 'one');
      const check = {attempt_id:checkId, started_at:1, context_current:true, status:'complete', report:{complete:true}};
      return {reviews:[check, {...check, attempt_id:'cd'.repeat(16), context_current:false}]};
    }
    if(route.endsWith('/pending'))return {active:false};
    if(route.endsWith('/preview-start')){selectedRequest=body;return {task_id:'document-task'};}
    if(route.endsWith('/status'))return {task_id:'document-task',job_id:'document-job',status:'complete'};
    throw Error('Unexpected document route');
  });
  const picker=selectionHarness.actions('document-job','source',pdfs);
  const add=button(picker,'Add PDF');
  add.listeners.click();
  const rows=find(picker,node=>node.className==='source-document-list');
  const file=row=>find(row,node=>node.attributes['aria-label']==='Selected PDF');
  const purpose=row=>find(row,node=>node.attributes['aria-label']==='Document purpose');
  assert.equal(file(rows.children[0]).children.length,4,'Only saved PDFs are offered');
  assert.equal(file(rows.children[0]).value,'','No automatic candidate selection');
  await button(picker,'Try autofill offline').listeners.click();
  assert.equal(selectedRequest,undefined);assert.match(status(picker).textContent,/Choose a saved PDF/);
  file(rows.children[0]).value='one';add.listeners.click();file(rows.children[1]).value='two';
  await button(picker,'Try autofill offline').listeners.click();
  assert.equal(selectedRequest,undefined);assert.match(status(picker).textContent,/only one CV/);
  purpose(rows.children[1]).value='cover_letter';purpose(rows.children[1]).listeners.change();
  add.listeners.click();const supporting=rows.children[2];purpose(supporting).value='supporting';purpose(supporting).listeners.change();file(supporting).value='three';
  const description=find(supporting,node=>node.tag==='input');assert.equal(supporting.children[2].hidden,false);
  await button(picker,'Try autofill offline').listeners.click();assert.equal(selectedRequest,undefined);assert.match(status(picker).textContent,/Describe/);
  description.value='Professional registration';
  const search=find(picker,node=>node.attributes['aria-label']==='Find a saved PDF');search.value='letter';search.listeners.input();
  assert.equal(file(rows.children[0]).value,'one','Filtering retains an explicitly selected PDF');
  assert(file(rows.children[0]).children.some(option=>option.value==='one'));
  const cvRow = rows.children[0];
  file(cvRow).listeners.change();
  await button(cvRow, 'Find saved visual check').listeners.click();
  const linked = find(cvRow, node => node.attributes['aria-label'] === 'Saved visual check');
  assert.deepEqual(linked.children.map(option => option.value), ['', checkId]);
  linked.value = checkId;
  await button(picker,'Try autofill offline').listeners.click();
  assert.deepEqual(JSON.parse(JSON.stringify(selectedRequest.selected_documents)),[
    {document_id:'one',role:'cv',purpose:'',visual_attempt:checkId},{document_id:'two',role:'cover_letter',purpose:''},{document_id:'three',role:'supporting',purpose:'Professional registration'}]);
  assert.equal(selectedRequest.use_saved_contacts,undefined,'PDF-only mode never selects contacts');
  assert.equal(Object.keys(selectedRequest).some(key=>['filename','content','path'].includes(key)),false);
  file(cvRow).value = 'two';
  file(cvRow).listeners.change();
  assert.equal(linked.value, '', 'Choosing a different PDF clears the previous visual check');
  file(cvRow).value = 'one';
  file(cvRow).listeners.change();
  const retainedCheck = selectionHarness.preview({
    views:[], linked_visual_context_current:false,
    verified_candidate_inputs:{documents:[{filename:'resume.pdf', selection:{role:'cv'}, visual_review:{needs_followup:true}}]},
  }, {});
  assert(find(retainedCheck, node => node.textContent === 'Linked visual check has findings or incomplete checks.'));
  assert(find(retainedCheck, node => node.textContent === 'At least one linked visual check is from an earlier context.'));
  selectedRequest=undefined;file(rows.children[1]).value='one';
  await button(picker,'Try autofill offline').listeners.click();assert.equal(selectedRequest,undefined);assert.match(status(picker).textContent,/only once/);
  await button(picker,'Preview saved page').listeners.click();assert.equal(selectedRequest.selected_documents,undefined,'Preview ignores rehearsal selection');
  button(supporting,'Remove').listeners.click();assert.equal(rows.children.length,2);
  const materials=harness(async()=>{}).preview({views:[],rehearsal:{scope:'saved_candidate_materials',candidate_source:{contacts_selected:false,documents:[{filename:'resume.pdf',selection:{role:'cv'}}]}}},{});
  assert(find(materials,node=>node.textContent==='You selected your PDFs for autofill. Check the PDF contents, layout and remaining steps. The employer’s site may run additional checks.'));
  assert(find(materials,node=>node.textContent==='CV · resume.pdf'));

  for (const [enabled, action, expected] of [[false,'Try autofill offline',false],[true,'Try autofill offline',true],[true,'Preview saved page',false]]) {
    let request;
    const instance=harness(async(route,body)=>{
      if(route.endsWith('/pending')) return {active:false};
      if(route.endsWith('/preview-start')) {request=body;return {task_id:'research-task'};}
      if(route.endsWith('/status')) return {task_id:'research-task',job_id:'research-job',status:'complete',attempt_id:'research-record'};
      throw Error('Unexpected research UI route');
    });
    const controls=instance.actions('research-job','saved-record');
    assert.equal(button(controls,action).className,'button-secondary source-copy-start');
    find(controls,node=>node.tag==='label'&&node.children.some(child=>child.textContent==='Research technical issues online')).children[0].checked=enabled;
    await button(controls,action).listeners.click();
    assert.equal(request.public_research===true,expected);
    assert.equal(request.rehearse===true,action==='Try autofill offline');
  }
  for (const [enabled,action] of [[false,'Try autofill offline'],[true,'Try autofill offline'],[true,'Preview saved page']]) {
    let request;
    const instance=harness(async(route,body)=>{
      if(route.endsWith('/pending'))return {active:false};
      if(route.endsWith('/preview-start')){request=body;return {task_id:'snapshot-task'};}
      if(route.endsWith('/status'))return {task_id:'snapshot-task',job_id:'snapshot-job',status:'complete'};
      throw Error('Unexpected snapshot route');
    });
    const controls=instance.actions('snapshot-job','saved-record');
    const option=find(controls,node=>node.tag==='label'&&node.children.some(child=>child.textContent==='Use saved contact details')).children[0];
    assert.equal(Boolean(option.checked),false);option.checked=enabled;
    await button(controls,action).listeners.click();
    assert.equal(request.use_saved_contacts===true,enabled&&action==='Try autofill offline');
    assert.equal(Object.keys(request).some(key=>['profile','email','contacts'].includes(key)),false);
  }
  const degraded=harness(async()=>{}).preview({views:[],rehearsal:{scope:'fictional_saved_form',public_research:[{source_status:{degraded:true},result:{status:'needs_review'}}]}},{});
  assert(find(degraded,node=>node.textContent==='Some search services were unavailable. Results may be incomplete.'));
  const unavailable=harness(async()=>{}).preview({views:[],rehearsal:{scope:'fictional_saved_form',public_research:[{result:{status:'needs_review',reason:'no_progress'}}]}},{});
  assert(find(unavailable,node=>node.textContent==='The model could not make further progress with the available sources.'));
  const researchPanel=harness(async()=>{}).preview({views:[],rehearsal:{scope:'fictional_saved_form',public_research:[{result:{status:'advice_available',advice:'Check the documented input type.',evidence:[{url:'https://docs.example.invalid/browser'},{url:'javascript:alert(1)'},{url:'data:text/html,fictional'},{url:'vbscript:fictional'},{url:'http://docs.example.invalid/plain'},{url:'https://user:fictional@docs.example.invalid/private'}]}}]}},{});
  assert(find(researchPanel,node=>node.textContent==='Check the documented input type.'));
  assert(find(researchPanel,node=>node.textContent==='These notes do not approve or retry any application action.'));
  assert(find(researchPanel,node=>node.tag==='a'&&node.href==='https://docs.example.invalid/browser'&&node.rel==='noopener noreferrer'));
  const referenceLinks=[];find(researchPanel,node=>{if(node.tag==='a')referenceLinks.push(node);return false;});
  assert.deepEqual(referenceLinks.map(node=>node.href),['https://docs.example.invalid/browser']);
  for(const link of referenceLinks){const url=new URL(link.href);assert.equal(url.protocol,'https:');assert.equal(url.username,'');assert.equal(url.password,'');}
  const digest = 'a'.repeat(64);
  const preview = { views: [
    {kind:'page',label:'Page',image:'0001.png',sha256:digest,fields:[{label:'Parent name'}]},
    {kind:'frame',label:'Qualifications',image:'0002.png',sha256:digest,fields:[{label:'Child answer',required:true}]},
  ] };
  const shellPage = {...preview.views[0], fields:[], field_count:0};
  const application = {...preview.views[1], field_count:1, scope_view:2, origin:'https://apply.example.invalid'};
  const embeddedPanel = harness(async()=>{}).preview({views:[shellPage,application,{...application,section:2}]},{});
  assert(find(embeddedPanel, node => node.tag === 'option' && node.textContent === 'Frame 1 · Qualifications · https://apply.example.invalid'));
  button(embeddedPanel,'View embedded form').listeners.click();
  const embeddedSelect = find(embeddedPanel,node=>node.tag==='select');
  assert.equal(embeddedSelect.value,'1');
  assert(embeddedSelect.focused);
  assert(find(embeddedPanel,node=>node.textContent==='Child answer · Required'));
  assert(!button(embeddedPanel,'View embedded form'));
  const several = harness(async()=>{}).preview({views:[shellPage,application,
    {...application,scope_view:3,origin:'https://second.example.invalid'}],uninspected_frames:2},{});
  assert(!button(several,'View embedded form'));
  assert(find(several,node=>node.textContent==='Fields were found on 2 embedded pages. Choose a page from the view list.'));
  assert(find(several,node=>node.textContent==='2 embedded pages could not be inspected.'));
  assert(!button(harness(async()=>{}).preview({views:[shellPage,{...application,review_observation:true}]},{}),'View embedded form'));
  const candidatePanel=harness(async()=>{}).preview({...preview,rehearsal:{scope:'saved_candidate_contacts',fields:[]}},{});
  assert(find(candidatePanel,node=>node.textContent==='You selected your saved contact details for autofill. No documents were selected. Check the remaining steps and any requirements on the employer’s site.'));
  assert.equal(Boolean(find(candidatePanel,node=>typeof node.textContent==='string'&&node.textContent.startsWith('This was a test with sample details.'))),false);
  const noCandidateImage=harness(async()=>{}).preview({views:[],rehearsal:{scope:'saved_candidate_contacts',fields:[]}},{});
  assert(find(noCandidateImage,node=>typeof node.textContent==='string'&&node.textContent.startsWith('You selected your saved contact details for autofill.')));
  for (const [changes,closed] of [[{},true],[{native_closed:false},false],[{closure_reverified:false},false],[{scope:'live'},false],[{post_visual:{inspection:'uncertain',blocking_dialogs:[]}},false]]) {
    const action={view:1,status:'closed_in_saved_copy',scope:'fictional_saved_copy_only',native_closed:true,closure_reverified:true,post_visual:{inspection:'complete',blocking_dialogs:[]},followup_capture:'saved',to:2,...changes};
    const panel=harness(async()=>{}).preview({...preview,views:[preview.views[0],{...preview.views[1],after_dialog:true}],rehearsal:{scope:'fictional_saved_form',dialogs:[action],fields:[]}},{});
    assert(find(panel,node=>node.tag==='option'&&node.textContent==='Frame 1 · Qualifications · Updated'));
    assert(find(panel,node=>node.tag==='select'&&node.attributes['aria-label']==='Saved page view'));
    assert(find(panel,node=>node.textContent===(closed?'Dialog closed in saved copy.':'Dialog needs review.')));
    assert.equal(Boolean(button(panel,'View updated form')),closed);
    if(closed){button(panel,'View updated form').listeners.click();assert(find(panel,node=>node.textContent==='Child answer · Required'));}
  }
  const failedDialog=harness(async()=>{}).preview({...preview,rehearsal:{scope:'fictional_saved_form',dialogs:[{view:1,status:'needs_review',reason:'field_changed',followup_capture:'unavailable'}],fields:[]}},{});
  assert(find(failedDialog,node=>node.textContent==='Page values changed during the dialog check.'));
  assert(find(failedDialog,node=>node.textContent==='The updated form could not be saved. Further entry stopped.'));
  assert.equal(button(failedDialog,'View updated form'),undefined);
  const changedForm=harness(async()=>{}).preview({...preview,rehearsal:{scope:'fictional_saved_form',dialogs:[{view:1,status:'needs_review',reason:'form_changed',proposal:{reason:'Decline optional features'}}],fields:[]}},{});
  assert(find(changedForm,node=>node.textContent==='The form changed during dialog review.'));
  assert(find(changedForm,node=>node.textContent==='Suggested action: Decline optional features'));
  assert(!find(changedForm,node=>node.textContent==='Dialog closed in saved copy.'));
  for (const flag of [true, false, undefined, 'true']) {
    const panel = harness(async()=>{}).preview({views:[{kind:'page',label:'Page',image:'0001.png',sha256:digest,fields:[{label:'Long question',label_truncated:flag,required:true}]}]},{});
    assert(find(panel,node=>node.textContent===`Long question${flag === true ? '…' : ''} · Required`));
    assert.equal(Boolean(find(panel,node=>node.textContent==='Some field labels are shortened. Review the saved image for the full question.')),flag === true);
  }
  for (const [plan,messages] of [
    [{view:1,status:'needs_review',reason:'Local mapping unavailable'},['Check your contact details. Autofill couldn’t match them to the form.','Local mapping unavailable']],
    [{view:1,status:'proposed',proposed_fields:1,warnings:['Review this question']},['1 suggested answer from your contact details.','Review this question']],
    [{view:1,status:'proposed',proposed_fields:2,warnings:['One','Two','Three','Four'],omitted_warnings:1},['2 suggested answers from your contact details.','More matching notes are saved in this record.']],
  ]) {
    const panel=harness(async()=>{}).preview({...preview,rehearsal:{scope:'fictional_saved_form',fields:[],fact_plans:[plan]}},{});
    for(const message of messages)assert(find(panel,node=>node.textContent===message));
    assert.equal(find(panel,node=>node.textContent==='Four'),undefined,'Long note lists stay bounded');
    assert.equal(find(panel,node=>node.textContent==='Text and image match'),undefined,'A proposal never looks like entry verification');
  }
  for(const [status,recheck,message] of [
    ['visually_matched',{scope:'same_immutable_image',attempts:2,status:'complete',overlap_conflict:false},'A second image check was used.'],
    ['visually_matched',{scope:'same_native_target_detail',attempts:2,status:'complete',overlap_conflict:false},'A second image check was used.'],
    ['visual_unobserved',{scope:'same_immutable_image',attempts:2,status:'complete',overlap_conflict:true},'The image checks need review.'],
    ['visual_review_failed',{scope:'same_immutable_image',attempts:2,status:'failed',overlap_conflict:false},'The image checks need review.'],
    ['visually_matched',{scope:'wrong',attempts:2,status:'complete',overlap_conflict:false},null],
  ]) {
    const panel=harness(async()=>{}).preview({...preview,rehearsal:{scope:'fictional_saved_form',fields:[],visual_gate:{targets:[{view:1,label:'Field',status,transcription:{coverage_recheck:recheck}}]}}},{});
    if(message)assert(find(panel,node=>node.textContent===message));
    else assert.equal(find(panel,node=>node.textContent==='A second image check was used.'),undefined);
  }
  for(const [state,conflict,note] of [
    ['visually_matched',false,'A second image check was used.'],
    ['visual_unobserved',true,'The image checks need review.'],
  ]) {
    const calls=[];
    const panel=harness(async()=>{}).preview({...preview,rehearsal:{scope:'fictional_saved_form',fields:[{view:1,label:'Country',kind:'select',status:state,detail_image:'0084.png',detail_sha256:digest,transcription:{coverage_recheck:{scope:'same_native_field_detail',attempts:2,status:'complete',overlap_conflict:conflict}}}]}},
      {jobId:'job',attemptId:'attempt',api:async(route,body)=>{calls.push([route,body]);return {name:'0084.png',sha256:digest,image_base64:'iVBORw0KGgo='};}});
    assert(find(panel,node=>node.textContent===note));
    await button(panel,'View detail image').listeners.click();
    assert.equal(calls[0][0],'/api/attempts/screenshot');
    assert.equal(calls[0][1].name,'0084.png');
    assert(find(panel,node=>node.tag==='img'));
  }
  for (const [activity,message] of [
    [{status:'unavailable'},'Request activity was unavailable for this check.'],
    [{status:'observed',scope:'entry_and_review_interval',delta:{blocked:1}},'During this check, the saved page blocked 1 request. The website response remains unverified.'],
    [{status:'observed',scope:'entry_and_review_interval',delta:{blocked:3}},'During this check, the saved page blocked 3 requests. The website response remains unverified.'],
    [{status:'observed',scope:'entry_and_review_interval',delta:{blocked:0}},null],
    [{status:'observed',scope:'wrong',delta:{blocked:1}},null],
    [{status:'observed',scope:'entry_and_review_interval',delta:{blocked:'secret-url'}},null],
  ]) {
    const panel=harness(async()=>{}).preview({...preview,rehearsal:{scope:'fictional_saved_form',fields:[{view:1,label:'Upload',kind:'file',status:'visual_unobserved',replay_activity:activity}]}},{});
    assert(find(panel,node=>node.textContent==='Upload · Selected file needs visual review'));
    if(message)assert(find(panel,node=>node.textContent===message));
    else assert.equal(find(panel,node=>node.textContent.includes('During this check')),undefined);
    assert.equal(find(panel,node=>node.textContent==='Attachment and image match'),undefined);
  }
  for (const [native, state, visible] of [[true,'visually_matched',true],[false,'visually_matched',false],[true,'entry_unverified',false]]) {
    const formatted = harness(async () => {}).preview({...preview, rehearsal:{scope:'fictional_saved_form',fields:[{
      view:1,label:'International contact',kind:'text',native_verified:native,status:state,value_comparison:'international_telephone_presentation',
    }]}},{});
    assert.equal(Boolean(find(formatted,node=>node.textContent==='The form formats this number differently; the digits match.')),visible);
  }
  let release;
  const panel = harness(async () => {}).preview(preview,{jobId:'job',attemptId:'attempt',api:async (_route,body) => {
    if(body.name==='0001.png') return new Promise(resolve => { release=resolve; });
    return {name:body.name,sha256:'b'.repeat(64),image_base64:'fixture'};
  }});
  const select = find(panel,node => node.tag==='select');
  const show = button(panel,'View image');
  const first = show.listeners.click();
  select.value='1'; select.listeners.change();
  release({name:'0001.png',sha256:digest,image_base64:'fixture'});
  await first;
  assert.equal(find(panel,node => node.tag==='img'),undefined,'A previous selection cannot replace the current view');
  assert(find(panel,node => node.textContent==='Child answer · Required'));
  await show.listeners.click();
  assert(find(panel,node => node.textContent==='The saved image differs from its record.'));
  assert.equal(find(panel,node => node.tag==='img'),undefined);

  const terminal = {kind:'page',review_observation:true,observed_after_view:1,field_count:0,
    image:'0003.png',sha256:digest,final_review:false};
  const review = harness(async () => {}).preview({views:[preview.views[0], terminal],rehearsal:{
    scope:'fictional_saved_form',halted:true,sections:[{view:1,status:'stopped',reason:'no_editable_fields',review_view:2}],
  }},{jobId:'job',attemptId:'attempt',api:async (route, body) => {
    assert.equal(route,'/api/attempts/screenshot');
    assert.equal(body.attempt_id,'attempt');
    assert.equal(body.name,terminal.image);
    return {name:body.name,sha256:digest,image_base64:'fictional-image'};
  }});
  assert(find(review,node => node.textContent==='There’s nothing to fill in on the next page. Check what it asks you to do.'));
  button(review,'Review saved page').listeners.click();
  const reviewSelect = find(review,node => node.tag==='select');
  assert.equal(reviewSelect.value,'1');
  assert.equal(reviewSelect.focused,true);
  assert(find(review,node => node.textContent==='Autofill stopped here. Check this part of the form before continuing.'));
  assert.equal(find(review,node => node.textContent==='Autofill stopped. Check the saved form.'),undefined);
  assert.equal(find(review,node => node.textContent==='No fields were tested in this view.'),undefined);
  await button(review,'View image').listeners.click();
  assert(find(review,node => node.tag==='img'));
  const manualStep = {
    kind:'page', section:2, scope_view:1, fields:[{label:'Password',kind:'text',required:true}],
    field_count:1, image:'0004.png', sha256:digest,
    independent_entry:{blocked:true,barriers:['Sign-in required']},
  };
  const handoff = harness(async () => {}).preview({
    views:[{...preview.views[0],section:1,scope_view:1},manualStep],
    rehearsal:{scope:'fictional_saved_form',halted:true,
      fields:[{view:1,label:'Email',kind:'text',status:'visually_matched',native_verified:true}],
      sections:[{view:1,status:'advanced',to:2,control:'Continue'},
                {view:2,status:'stopped',reason:'page_needs_review'}]},
  },{});
  assert(find(handoff,node => node.textContent==='Email · Text and image match'));
  button(handoff,'Open manual review').listeners.click();
  const handoffSelect = find(handoff,node => node.tag==='select');
  assert.equal(handoffSelect.value,'1');
  assert.equal(handoffSelect.focused,true);
  assert(find(handoff,node => node.textContent==='Sign-in required'));
  assert(find(handoff,node => node.textContent==='Entry stopped before filling fields in this view.'));
  assert.equal(find(handoff,node => node.textContent==='No fields were tested in this view.'),undefined);
  handoffSelect.value='0';
  handoffSelect.listeners.change();
  assert(find(handoff,node => node.textContent==='Email · Text and image match'));
  {
    const page = {kind:'page', section:1, scope_view:1, independent_entry:{blocked:false},
      field_count:1, fields:[{label:'Schedule',kind:'select'}]};
    const checked = {view:1, label:'Schedule', kind:'select', image:'0005.png', sha256:digest,
      native_verified:true, status:'visually_matched', native_value:'Morning', intended_value:'Morning'};
    const back = root => button(root,'Review previous field checks');
    const saved = (views,steps,fields=[checked],reason='required_fields_unverified') =>
      ({views,rehearsal:{scope:'fictional_saved_form',halted:true,fields,
        sections:[...steps,{view:views.length,status:'stopped',reason}]}});
    const advance = view => ({view,status:'advanced',to:view+1,control:'Continue'});
    const update = view => ({view,status:'conditional_reinspection',next_view:view+1});
    const required = saved([page,page],[update(1)]);
    const blocked = saved([page,{...page,section:2,independent_entry:{blocked:true}}],
      [advance(1)],[checked],'page_needs_review');
    for (const record of [required,blocked]) {
      const calls = [];
      let finishImage;
      const panel = harness(async (route,body) => {
        calls.push({route,...body});
        if (route === '/api/attempts/screenshot') return new Promise(resolve => { finishImage = resolve; });
        return {job_id:'job',attempt_id:'saved',details:{kind:'recorded_preview',status:'complete',preview:record}};
      }).saved('job','saved');
      panel.open = true;
      await panel.listeners.toggle();
      const select = find(panel,node => node.tag==='select');
      if (record === blocked) button(panel,'Open manual review').listeners.click();
      assert.equal(select.value,'1');
      back(panel).listeners.click();
      assert.equal(select.value,'0');
      assert(select.focused && !find(panel,node => node.textContent.includes('Morning')));
      assert.deepEqual(calls,[{route:'/api/attempts/source-page-details',id:'job',attempt_id:'saved'}]);
      const pending = button(panel,'View field image').listeners.click();
      button(panel,'Where autofill stopped').listeners.click();
      finishImage({name:checked.image,sha256:digest,image_base64:'fixture'});
      await pending;
      assert.equal(select.value,'1');
      assert(back(panel) && !find(panel,node => node.tag==='img'));
      assert.equal(calls.length,2);
      assert.deepEqual(calls[1],{route:'/api/attempts/screenshot',id:'job',attempt_id:'saved',name:checked.image});
    }
    const render = (record, options={}) => harness(async () => {}).preview(record,options);
    const list = {...page,section:2,field_count:0,fields:[]};
    const frame = {...page,kind:'frame',scope_view:2};
    const secondCheck = {...checked,view:2};
    for (const [record,index] of [
      [saved([page,list,{...page,section:3}],[advance(1),advance(2)]),'0'],
      [saved([page,page,page],[update(1),update(2)]),'0'],
      [saved([page,frame,frame],[{view:1,status:'stopped',reason:'no_forward_control'},update(2)],
        [checked,secondCheck]),'1'],
    ]) {
      const panel = render(record);
      back(panel).listeners.click();
      assert.equal(find(panel,node => node.tag==='select').value,index);
      button(panel,'Where autofill stopped').listeners.click();
      assert.equal(find(panel,node => node.tag==='select').value,'2');
    }
    for (const change of [{kind:'file'},{sensitive:true},{native_verified:false},{status:'changed_after_entry'},{image:null}]) {
      assert(!back(render(saved([page,page,page],[update(1),update(2)],[checked,{...secondCheck,...change}]))));
    }
    for (const invalid of [
      saved([page,list,{...page,section:3}],[{...advance(1),to:3},advance(2)]),
      saved([page,frame,{...frame,scope_view:3}],[update(2)],[secondCheck]),
      saved([page,{...page,section:2}],[update(1)]),
      {...required,truncated:true},
      {...required,uninspected_frames:1},
      {...required,replay:{blocked:1}},
      {...required,rehearsal:{...required.rehearsal,visual_gate:{required:true,available:false}}},
      {...required,model_admission:{mode:'unavailable'}},
    ]) assert(!back(render(invalid)));
    const lowMemory = render({...required,model_admission:{memory:{stop_reason:'host_memory'}}});
    const wall = find(lowMemory,node => node.tag==='select');
    wall.value='1';
    wall.listeners.change();
    assert(!back(lowMemory) && find(lowMemory,node => node.textContent.includes('system memory ran low')));
    const partial = harness(async () => ({job_id:'job',attempt_id:'saved',
      details:{kind:'recorded_preview',status:'interrupted',preview:required}})).saved('job','saved');
    partial.open=true;
    await partial.listeners.toggle();
    assert.equal(find(partial,node => node.tag==='select').value,'1');
    assert(!back(partial));
    const source = {scope:'saved_candidate_materials',facts_selected:true,snapshot_sha256:digest};
    const candidate = {...required,verified_candidate_inputs:source,candidate_profile_current:true,candidate_facts_current:true,
      preparation_archive:{status:'saved',name:'preparation-manifest.json',bytes:660,files:5,sha256:digest},
      rehearsal:{...required.rehearsal,scope:source.scope,candidate_source:source}};
    assert(back(render(candidate)));
    assert(!back(render({...candidate,candidate_profile_current:false})));
    assert(!back(render(candidate,{currentCandidateFacts:null})));
    assert(!back(render({...candidate,verified_candidate_inputs:null})));
  }
  const summaryRecord = {scope:'offline_saved_summary',status:'pending_manual_review',
    expected_count:2,matched_count:1,
    comparisons:[{key:{sections:['Contact'],label:'Email'},status:'native_value_differs'}]};
  const isolatedReplay = {external_delivery:'not_performed_by_replay',blocked:0,
    cached_non_read_replies:0,unmanaged_child_sessions:0,unreplayed_transports:0,
    network_isolation:{loopback_exempt:false},isolation_recheck:{manifest_sha256:digest}};
  const summaryPreview = (final_review, final_summary, options = {}, replay = isolatedReplay, preparation_archive, savedCandidate) => {
    const panel = harness(async () => {}).preview({views:[preview.views[0],{...terminal,final_review,final_summary}],
      truncated:false,uninspected_frames:0,replay,manifest_sha256:digest,preparation_archive,
      verified_candidate_inputs:savedCandidate?.readback,
      candidate_profile_current:savedCandidate?.profileCurrent,
      candidate_facts_current:savedCandidate?.factsCurrent,
      linked_visual_context_current:savedCandidate?.contextCurrent,
      final_review_image_verified:savedCandidate?.imageVerified,
      final_review_detail_issue:savedCandidate?.detailIssue,
      rehearsal:{scope:savedCandidate?.source.scope || 'fictional_saved_form',candidate_source:savedCandidate?.source,
        halted:true,sections:[{view:1,status:'stopped',reason:'no_editable_fields',review_view:2}]}},options);
    button(panel,'Review saved page')?.listeners.click();
    return panel;
  };
  const pendingSummary = summaryPreview(false, summaryRecord);
  {
    const page = {scope:'scrolling_root',width:1280,height:1056};
    const ambiguous = {...summaryRecord,document_image:page,expected_count:1,matched_count:0,
      comparisons:[{key:{sections:['Contact'],label:'Email'},status:'visual_label_ambiguous'}]};
    const panel = summaryPreview(false,ambiguous,{jobId:'job',attemptId:'saved',api:async (route,body) => {
      assert.equal(route,'/api/attempts/screenshot');
      assert.deepEqual({...body},{id:'job',attempt_id:'saved',name:terminal.image});
      return {name:body.name,sha256:terminal.sha256,image_base64:'fixture'};
    }});
    assert(find(panel,node => node.textContent==='Contact · Email · More than one match in the screenshot. Check this answer.'));
    assert(find(panel,node => node.textContent==='We couldn’t verify the answer in the saved summary.'));
    const step = summaryPreview(false,{...ambiguous,matched_count:1,comparisons:[],
      reason:'The image did not establish a final application review screen'});
    assert(find(step,node => node.textContent==='We couldn’t confirm this was the final step. Check the page for more instructions.'));
    assert(!find(step,node => node.textContent==='The answer matches the saved summary.'));
    const reading = {image:'0006.png',sha256:'b'.repeat(64),source_sha256:terminal.sha256,layout:'white_gap_v1'};
    const twoViews = {...ambiguous,document_phase:{phase:'final_review'},reading_image:reading};
    const compact = summaryPreview(false,twoViews,{jobId:'job',attemptId:'saved',api:async (_,body) => {
      const source = body.name === terminal.image ? terminal : reading;
      return {name:source.image,sha256:source.sha256,image_base64:'fixture'};
    }});
    await button(compact,'View compact copy').listeners.click();
    assert.equal(find(compact,node => node.tag==='img').alt,'Saved view of compact copy');
    assert.equal(button(compact,'View compact copy').attributes['aria-current'],'true');
    await button(compact,'View full page').listeners.click();
    assert.equal(find(compact,node => node.tag==='img').alt,'Saved view of page');
    assert.equal(button(compact,'View compact copy').attributes['aria-current'],'false');
    assert.equal(button(compact,'View full page').attributes['aria-current'],'true');
    find(compact,node => node.tag==='img').listeners.error();
    assert.equal(button(compact,'View full page').attributes['aria-current'],'false');
    const key = {sections:['Home address'],label:'City'};
    const added = {sections:['Home address'],label:'Country'};
    const extra = {...twoViews,matched_count:1,native_revalidated:true,native_incomplete:false,
      extra_native_count:1,extra_visual_count:1,comparisons:[{key,status:'matched'}],
      native_rows:[key,added].map(key => ({answer:{key,value:'private answer'}})),
      visual:{phase:'final_review',observations:[key,added]},
      reason:'The summary and the prepared answers cover different fields'};
    const unexpected = summaryPreview(false,extra);
    assert(find(unexpected,n=>n.textContent==='Check the extra field in the saved summary (Home address · Country).'));
    assert(!find(unexpected,n=>n.textContent.includes('private answer')));
    for (const change of [{native_revalidated:false},{extra_visual_count:0},{native_rows:[{},{}]},
      {visual:{...extra.visual,observations:[key,{...added,sections:['Office']}]}}]) {
      const uncertain = summaryPreview(false,{...extra,...change});
      assert(find(uncertain,n=>n.textContent==='Check the extra field in the saved summary.'));
      assert(!find(uncertain,n=>n.textContent.includes('Home address · Country')));
    }
    const repeated = summaryPreview(false,{...twoViews,comparisons:[{key,status:'native_label_ambiguous'}]});
    assert(find(repeated,n=>n.textContent==='Home address · City · This field appears more than once in the saved summary. Check each answer.'));
    for (const change of [{overview_image:reading},{document_phase:{phase:'other_screen'}},
      {reading_image:{...reading,source_sha256:'e'.repeat(64)}},{reading_image:{...reading,image:terminal.image}}]) {
      const stale = summaryPreview(false,{...twoViews,...change});
      assert(!button(stale,'View compact copy'));
      assert(find(stale,node => node.textContent==='The compact copy could not be verified.'));
    }
    await button(panel,'View full page').listeners.click();
    assert(find(panel,node => node.tag==='img'));
    assert(find(panel,node => node.textContent==='Summary needs review'));
    assert(!find(panel,node => node.textContent==='Summary answers verified'));
    for (const invalid of [{scope:'frame'},{width:'1280'},{height:0},{width:-1}]) {
      const bad = summaryPreview(false,{...ambiguous,document_image:{...page,...invalid}});
      assert(button(bad,'View overview image') && !button(bad,'View full page'));
    }
  }
  const handoffView = {kind:'frame', scope_view:2, section:1, label:'Additional details'};
  const handoffStop = {status:'stopped', view:2, reason:'required_fields_unverified'};
  const handoffSelection = (sections, view=handoffView, additional=[]) => {
    const saved = harness(async () => {}).preview({
      views:[preview.views[0],view,...additional],
      rehearsal:{scope:'fictional_saved_form',halted:true,sections}
    }, {});
    return find(saved,node => node.tag==='select').value;
  };
  assert.equal(handoffSelection([handoffStop]), '1');
  for (const reason of ['ambiguous_control','incomplete_controls','navigation_needs_review',
    'control_changed','unsupported_control']) {
    assert.equal(handoffSelection([{...handoffStop,reason}]), '1', reason);
  }
  for (const view of [0, -1, 3, 1.5, '2', null]) {
    assert.equal(handoffSelection([{...handoffStop, view}]), '0');
  }
  assert.equal(handoffSelection([handoffStop], {kind:'unsupported'}), '0');
  assert.equal(handoffSelection([handoffStop,{status:'advanced',view:2,to:3}]), '0');
  const reviewStop = {...handoffStop,reason:'no_editable_fields',review_view:3};
  const linkedHandoff = {...handoffView,review_observation:true,observed_after_view:2,final_summary:summaryRecord};
  assert.equal(handoffSelection([reviewStop],handoffView,[linkedHandoff]), '2');
  for (const change of [{scope_view:1},{observed_after_view:1},{review_observation:false},{final_summary:null}]) {
    assert.equal(handoffSelection([reviewStop],handoffView,[{...linkedHandoff,...change}]), '0');
  }
  assert(find(pendingSummary,node => node.textContent==='Summary needs review'));
  assert(find(pendingSummary,node => node.textContent==='1 of 2 prepared answers verified in the saved summary.'));
  assert(find(pendingSummary,node => node.textContent==='Contact · Email · Summary value differs'));
  const verifiedRecord = {...summaryRecord,status:'answers_verified',matched_count:2,
    native_revalidated:true,native_incomplete:false,comparisons:[]};
  const checkedSummary = summaryPreview(true,verifiedRecord);
  assert(find(checkedSummary,node => node.textContent==='Summary answers verified'));
  const compactReview = {...verifiedRecord,document_image:{scope:'scrolling_root',width:1280,height:1056},
    reading_image:{layout:'white_gap_v1',source_sha256:digest,image:'0006.png',sha256:'b'.repeat(64)},
    document_phase:{phase:'final_review'},visual:{phase:'final_review'}};
  const loaded = (change, imageVerified) => summaryPreview(true,{...compactReview,...change},{},isolatedReplay,
    undefined,{source:{scope:'fictional_saved_form'},imageVerified});
  assert(find(loaded({},true),n=>n.textContent==='Summary answers verified'));
  for (const bad of [loaded({}),loaded({},false),loaded({reading_image:null},true),
    loaded({visual:{phase:'other_screen'}},true),loaded({document_phase:{phase:'unclear'}},true)]) {
    assert(!find(bad,n=>n.textContent==='Summary answers verified'));
  }
  assert(find(checkedSummary,node => node.textContent==='2 of 2 prepared answers verified in the saved summary.'));
  const mixedSummary = (verifiedParent, imageVerified) => {
    const panel = harness(async () => {}).preview({
      views:[{...preview.views[0],kind:'page',field_count:1,verified_frame_view:2},handoffView,
        {...terminal,kind:'frame',scope_view:2,observed_after_view:2,final_review:true,
          final_summary:{...verifiedRecord,verified_parent_view:verifiedParent}}],
      truncated:false,uninspected_frames:0,replay:isolatedReplay,manifest_sha256:digest,
      final_review_image_verified:imageVerified,
      rehearsal:{scope:'fictional_saved_form',halted:true,
        fields:[1,2].map(view=>({view,native_verified:true,status:'visually_matched'})),
        sections:[{view:1,status:'stopped',reason:'no_forward_control'},
          {view:2,status:'stopped',reason:'no_editable_fields',review_view:3,rechecked_parent_view:1}]}
    },{});
    button(panel,'Review saved page')?.listeners.click();
    return find(panel,node=>node.textContent==='Summary answers verified');
  };
  assert(mixedSummary(1,true));
  assert.equal(mixedSummary(undefined,true),undefined);
  assert.equal(mixedSummary(1,false),undefined);
  const checkedSelect = find(checkedSummary,node => node.tag==='select');
  assert.equal(checkedSelect.value,'1');
  checkedSelect.value='0';
  checkedSelect.listeners.change();
  assert(button(checkedSummary,'Open final review'));
  assert.equal(find(checkedSummary,node => node.textContent==='Autofill stopped. Check the saved form.'),undefined);
  for (const disputed of [
    summaryPreview(true,{...verifiedRecord,native_revalidated:false}),
    summaryPreview(true,verifiedRecord,{}, {...isolatedReplay,blocked:1}),
    summaryPreview(true,verifiedRecord,{}, isolatedReplay, {status:'incomplete'}),
  ]) {
    assert(find(disputed,node => node.textContent==='Summary needs review'));
    assert.equal(find(disputed,node => node.textContent==='Summary answers verified'),undefined);
  }
  const candidateSource = {scope:'saved_candidate_materials',snapshot_sha256:'e'.repeat(64),contacts_selected:true};
  const boundInputs = {source:candidateSource,readback:candidateSource,profileCurrent:true};
  const inventory = {status:'saved',name:'preparation-manifest.json',bytes:650,sha256:digest,files:4};
  const boundReview = summaryPreview(true,verifiedRecord,{},isolatedReplay,inventory,boundInputs);
  assert(find(boundReview,node => node.textContent==='Summary answers verified'));
  const qualifications = {...candidateSource,contacts_selected:false,facts_selected:true};
  const factsInputs = {...boundInputs,source:qualifications,readback:qualifications,factsCurrent:true};
  const documentsOnly = {...candidateSource,contacts_selected:false,
    documents:[{filename:'CV.pdf',visual_review:{context_sha256:digest}}]};
  const pdfInputs = {source:documentsOnly,readback:documentsOnly,contextCurrent:true};
  for (const current of [factsInputs, pdfInputs]) {
    const panel = summaryPreview(true,verifiedRecord,{},isolatedReplay,inventory,current);
    assert(find(panel,node => node.textContent==='Summary answers verified'));
  }
  for (const flag of [false,null,undefined]) {
    for (const inputs of [
      {...boundInputs,profileCurrent:flag},
      {...factsInputs,factsCurrent:flag},
      {...factsInputs,profileCurrent:flag},
      {...pdfInputs,contextCurrent:flag},
    ]) {
      const historical = summaryPreview(true,verifiedRecord,{},isolatedReplay,inventory,inputs);
      assert(find(historical,node => node.textContent==='Summary needs review'));
      assert.equal(find(historical,node => node.textContent==='Summary answers verified'),undefined);
      assert.equal(find(historical,node => node.textContent==='2 of 2 prepared answers verified in the saved summary.'),undefined);
      assert.equal(find(historical,node => node.textContent==='Saved PDF and linked visual check verified.'),undefined);
    }
  }
  const newerFlags = summaryPreview(true,verifiedRecord,{currentCandidateFacts:false},isolatedReplay,inventory,factsInputs);
  for (const halted of [false, true]) {
    const saved = {views:[{kind:'page',scope_view:1,section:1}],rehearsal:{
      scope:'fictional_saved_form',halted,sections:[{view:1,status:'stopped',reason:'no_forward_control'}]}};
    const latest = {job_id:'handoff',task_id:'c'.repeat(32),attempt_id:'c'.repeat(32),status:'complete',
      kind:'recorded_preview',record_saved:true,current_source:true,result:{preview:saved}};
    const instance = harness(async () => ({active:false}), undefined, () => latest);
    const panel = instance.create('handoff');
    await settle();
    assert.match(status(panel).textContent, /^Preparation needs review\./);
    assert.match(status(panel).className,/review-label/);
    const detail = instance.preview(saved, {});
    assert(find(detail,node => node.textContent==='No next step was found in this section.' && node.className==='review-label'));
    assert(!find(detail,node => node.textContent==='Summary answers verified'));
  }
  assert(find(newerFlags,node => node.textContent.startsWith('Reviewed qualifications have changed')));
  assert(find(newerFlags,node => node.textContent==='Summary needs review'));
  for (const current of [true,false,null]) {
    const latest = {job_id:'currency',task_id:'d'.repeat(32),attempt_id:'d'.repeat(32),status:'complete',
      kind:'recorded_preview',record_saved:true,current_candidate_profile:true,current_candidate_facts:current,
      result:{preview:{views:[{...terminal,final_review:true,final_summary:verifiedRecord}],
        truncated:false,uninspected_frames:0,replay:isolatedReplay,manifest_sha256:digest,
        preparation_archive:inventory,verified_candidate_inputs:qualifications,
        rehearsal:{scope:qualifications.scope,candidate_source:qualifications,halted:true}}}};
    const instance = harness(async () => ({active:false}), undefined, () => latest);
    const panel = instance.create('currency');
    await settle();
    assert.match(status(panel).textContent, current ? /^Final review verified/ : /^Preparation needs review\..*qualifications/);
    if (!current) assert.match(status(panel).className,/review-label/);
  }
  const missingReviewImage = summaryPreview(true,verifiedRecord,{},isolatedReplay,inventory,
    {...boundInputs,imageVerified:false});
  assert(find(missingReviewImage,node => node.textContent==='The final review image could not be verified. Check the saved evidence.'));
  assert(find(missingReviewImage,node => node.textContent==='Summary needs review'));
  assert.equal(find(missingReviewImage,node => node.textContent==='Summary answers verified'),undefined);
  // A missing entry image belongs to one earlier view, even with repeated captions.
  {
    const field = (view, section) => ({view, kind:'text', status:'visually_matched', native_verified:true,
      label:section + ' — City', summary_key:{sections:[section],label:'City'}, native_value:'private fixture value'});
    const fields = [field(1,'Current address'),field(2,'Previous address')];
    const data = {
      views:[preview.views[0],{...preview.views[0],scope_view:1,section:2},
        {...terminal,scope_view:1,observed_after_view:2,final_review:true,
          final_summary:{...verifiedRecord,attachment_matched_count:1}}],
      truncated:false,uninspected_frames:0,replay:isolatedReplay,manifest_sha256:digest,
      final_review_image_verified:false,final_review_entry_issue:0,
      rehearsal:{scope:'fictional_saved_form',fields,halted:true,
        visual_gate:{targets:fields.map(({view,label}) => ({view,label,status:'visually_matched',phase:'before_entry'}))},
        sections:[{view:1,status:'advanced',to:2},{view:2,status:'stopped',reason:'no_editable_fields',review_view:3}]}
    };
    const screen = changes => harness(async () => { throw Error('unexpected request'); }).preview({...data,...changes},{});
    for (const [index, section] of [[0,'Current address'],[1,'Previous address']]) {
      const row = screen({final_review_entry_issue:index});
      const pick = find(row,node=>node.tag==='select');
      assert.equal(pick.value,String(index));
      assert(find(row,node=>node.textContent===section+' · City · A saved image is missing or has changed. Review this answer again.'));
      assert(find(row,node=>node.tag==='strong' && node.textContent===section+' · City'));
      assert(!find(row,node=>/private fixture value|Target and image match|Text and image match/.test(node.textContent)));
      pick.value='2';
      pick.listeners.change();
      assert(find(row,node=>node.textContent==='Summary needs review'));
      assert(!find(row,node=>/Summary answers verified|attachment matches/.test(node.textContent)));
      button(row,'Back to field').listeners.click();
      assert.equal(pick.value,String(index));
    }
    for (const invalid of [-1,2,null,'0',0.5]) {
      assert(find(screen({final_review_entry_issue:invalid}),node=>node.textContent.startsWith('The final review image could not be verified.')));
    }
    assert(!find(screen({final_review_image_verified:true}),node=>node.textContent.includes('A saved image is missing')));
    const sensitive = screen({rehearsal:{...data.rehearsal,fields:[{...fields[0],sensitive:true}]}});
    assert(find(sensitive,node=>node.textContent.startsWith('The final review image could not be verified.')));
    assert(!button(sensitive,'Back to field'));
  }
  const missingDetail = summaryPreview(true,{...verifiedRecord,detail_reads:[
    {key:{sections:['Previous employer','Contact'],label:'Email'},images:[{part:'answer'}]}
  ]},{},isolatedReplay,inventory,{...boundInputs,imageVerified:false,detailIssue:0});
  assert(find(missingDetail,node => node.textContent==='Previous employer · Contact · Email · A saved image is missing or has changed. Review this answer again.'));
  assert(find(missingDetail,node => node.textContent==='Summary needs review'));
  assert.equal(find(missingDetail,node => node.textContent==='2 of 2 prepared answers verified in the saved summary.'),undefined);
  for (const [archive, candidate] of [
    [undefined,boundInputs],
    [{status:'saved'},boundInputs],
    [inventory,{source:candidateSource}],
    [inventory,{source:candidateSource,readback:{...candidateSource,snapshot_sha256:'f'.repeat(64)}}],
  ]) {
    const historical = summaryPreview(true,verifiedRecord,{},isolatedReplay,archive,candidate);
    assert(find(historical,node => node.textContent==='Summary needs review'));
    assert(find(historical,node => node.textContent==='We couldn’t verify the saved details or file list. Check the application record before using these answers.'));
    assert.equal(find(historical,node => node.textContent==='Summary answers verified'),undefined);
    const historicalSelect = find(historical,node => node.tag==='select');
    historicalSelect.value='0';
    historicalSelect.listeners.change();
    assert(button(historical,'Review saved page'));
  }
  const failedInventory = summaryPreview(true,verifiedRecord,{},isolatedReplay,
    {status:'incomplete',error:'Fictional PDF was unavailable.'},boundInputs);
  assert(find(failedInventory,node => node.textContent==='Fictional PDF was unavailable.'));
  const checkedFiles = summaryPreview(false,{...summaryRecord,attachment_matched_count:1,
    comparisons:[{key:{sections:['Documents'],label:'Cover letter'},status:'attachment_content_unverified',
      attachment:{status:'different'}}]});
  assert(find(checkedFiles,node => node.textContent==='1 attachment matches its prepared PDF.'));
  assert(find(checkedFiles,node => node.textContent==='Documents · Cover letter · Current file differs from the prepared PDF'));
  const detailSummary = summaryPreview(false,{...summaryRecord,detail_reads:[{
    key:{sections:['Contact'],label:'Email'},images:[
      {part:'heading',image:'0004.png',sha256:digest},{part:'answer',image:'0005.png',sha256:digest}
    ],
  }]},{jobId:'job',attemptId:'attempt',api:async (route,body) => {
    assert.equal(route,'/api/attempts/screenshot');
    assert.equal(body.name,'0005.png');
    assert.equal(body.attempt_id,'attempt');
    return {name:body.name,sha256:digest,image_base64:'fixture'};
  }});
  assert(button(detailSummary,'View heading 1 image'));
  assert(button(detailSummary,'View overview image'));
  assert(!button(detailSummary,'View enlarged overview'));
  await button(detailSummary,'View answer image').listeners.click();
  assert.equal(find(detailSummary,node => node.tag==='img').alt,'Saved view of Contact · Email · Answer');
  {
    const zoom = {layout:'white_margin_2x', source_sha256:terminal.sha256,
      image:'0006.png', sha256:'b'.repeat(64)};
    const reads = [];
    const image = {name:zoom.image, sha256:zoom.sha256, image_base64:'zoom'};
    let reply = () => image;
    const options = {jobId:'job',attemptId:'saved',api:async (route,body) => {
      reads.push({route,...body});
      return body.name === terminal.image
        ? {name:terminal.image,sha256:terminal.sha256,image_base64:'original'} : reply();
    }};
    const saved = summaryPreview(false,{...summaryRecord,overview_image:zoom},options);
    const enlarged = button(saved,'View enlarged overview');
    const original = button(saved,'View overview image');
    assert(enlarged && original && !reads.length);
    await enlarged.listeners.click();
    assert.deepEqual(reads,[{route:'/api/attempts/screenshot',id:'job',attempt_id:'saved',name:zoom.image}]);
    const displayed = () => find(saved,node => node.tag==='img');
    assert.equal(displayed().src,'data:image/png;base64,zoom');
    assert.equal(displayed().alt,'Saved view of enlarged overview');
    for (const change of [{name:terminal.image},{sha256:terminal.sha256}]) {
      reply = () => ({...image,...change});
      await enlarged.listeners.click();
      assert(!displayed());
      assert(find(saved,node => node.textContent==='The saved image differs from its record.'));
    }
    let resume;
    reply = () => new Promise(resolve => { resume = resolve; });
    const pending = enlarged.listeners.click();
    await original.listeners.click();
    resume(image);
    await pending;
    assert.equal(displayed().src,'data:image/png;base64,original');
    assert(find(saved,node => node.textContent==='Summary needs review'));
    const views = find(saved,node => node.tag==='select');
    views.value='0';
    views.listeners.change();
    assert(!displayed() && !button(saved,'View enlarged overview') && button(saved,'View image'));
    for (const change of [{layout:'unknown'},{image:terminal.image},{source_sha256:zoom.sha256},
      {image:'../0006.png'},{image:'0000.png'},{image:'4294967296.png'},{sha256:[zoom.sha256]}]) {
      const bad = summaryPreview(false,{...summaryRecord,overview_image:{...zoom,...change}},options);
      assert(!button(bad,'View enlarged overview') && button(bad,'View overview image'));
      assert(find(bad,node => node.textContent==='The enlarged overview could not be verified.'));
    }
    for (const imageVerified of [true,false]) {
      const reopened = summaryPreview(true,{...verifiedRecord,overview_image:zoom},options,
        isolatedReplay,inventory,{...boundInputs,imageVerified});
      assert.equal(Boolean(button(reopened,'View enlarged overview')),imageVerified);
      assert.equal(Boolean(find(reopened,node => node.textContent==='Summary answers verified')),imageVerified);
      assert(button(reopened,'View overview image'));
    }
  }
  const unbound = harness(async () => {}).preview({views:[preview.views[0],{...terminal,observed_after_view:3}],rehearsal:{
    scope:'fictional_saved_form',sections:[{view:1,status:'stopped',reason:'no_editable_fields',review_view:2}],
  }},{});
  assert.equal(button(unbound,'Review saved page'),undefined);

  const modelStopped = harness(async () => {}).preview({...preview,
    model_admission:{mode:'unavailable',reason:'Saved model settings are invalid'},
    rehearsal:{scope:'fictional_saved_form',halted:true,visual_gate:{required:true,available:false},fields:[]},
  },{});
  assert(find(modelStopped,node => node.textContent==='Model startup stopped. Saved model settings are invalid'));
  assert.equal(find(modelStopped,node => node.textContent==='Autofill stopped. Check the saved form.'),undefined);

  const memoryStopped = harness(async () => {}).preview({...preview,
    model_admission:{mode:'private',memory:{stop_reason:'host_memory'}},
    rehearsal:{scope:'saved_candidate_materials',halted:true,visual_gate:{required:true,available:false},fields:[]},
  },{});
  assert(find(memoryStopped,node => node.textContent==='Preparation stopped because system memory ran low. Check the saved form before retrying.'));
  assert.equal(find(memoryStopped,node => node.textContent==='Autofill stopped. Check the saved form.'),undefined);
  assert.equal(find(memoryStopped,node => node.textContent==='A loaded local vision model is required before autofill. Check the model settings.'),undefined);

  const gated = harness(async () => {}).preview({...preview, rehearsal:{scope:'fictional_saved_form',halted:true,fields:[],visual_gate:{required:true,available:false,targets:[{view:1,phase:'before_entry',label:'Parent name',status:'visual_unobserved',image:'0020.png',sha256:digest}]}}},{});
  assert(find(gated,node=>node.textContent==='A loaded local vision model is required before autofill. Check the model settings.'));
  assert(find(gated,node=>node.textContent==='Before entry \u00b7 Parent name \u00b7 Visual inspection needs review'));
  assert(button(gated,'View target image'));
  assert.equal(find(gated,node=>node.textContent==='Before entry \u00b7 Parent name \u00b7 Target and image match'),undefined);

  const blocked = harness(async () => {}).preview({views:[{
    ...preview.views[0], walls:['Custom country needs review'],wall_count:10,omitted_walls:2,
    independent_entry:{blocked:true,barriers:['captcha present']},
  }],rehearsal:{scope:'fictional_saved_form',fields:[
    {view:1,label:'Parent name',status:'before_entry_review_required',review_reason:'Image label could not be matched'},
    {view:1,label:'Other name',status:'entry_unverified'},
  ],sections:[{view:1,status:'stopped',reason:'page_needs_review'}]}},{});
  for (const text of ['2 additional review notes are recorded for this view.', 'Entry stopped before filling fields in this view.',
    'captcha present','Parent name · Autofill stopped before entering an answer here',
    'Other name · Entry could not be verified','Image label could not be matched','This section needs review before continuing.']) {
    assert(find(blocked,node=>node.textContent===text),text);
  }
  assert.equal(find(blocked,node=>node.textContent.includes('Text verified in form')),undefined);
  const notes = find(blocked,node=>node.tag==='details' && node.children.some(child=>child.tag==='summary' && child.textContent==='What needs checking'));
  assert(notes, 'Secondary review notes use the shared disclosure pattern');
  assert(find(notes,node=>node.tag==='li' && node.textContent==='Custom country needs review'));
  assert.equal(find(notes,node=>node.textContent==='captcha present'),undefined,'An entry barrier remains visible outside the collapsed review notes');
  const independent = harness(async () => {}).preview({views:[{
    ...preview.views[0],walls:['Custom country needs review'],wall_count:1,omitted_walls:1,
    independent_entry:{blocked:false,barriers:[]},
  }]},{});
  assert(find(independent,node=>node.textContent==='Other answers can still be checked, but this section needs your review.'));
  assert(find(independent,node=>node.textContent==='1 additional review note is recorded for this view.'));
  assert.equal(find(independent,node=>node.textContent==='Entry stopped before filling fields in this view.'),undefined);

  const choiceBarrier = 'A required custom control needs manual review: Country of residence';
  const stoppedOnChoice = {
    views: [
      {...preview.views[0], walls:['Earlier section note']},
      {...preview.views[1], walls:[choiceBarrier],
        wall_count:1, independent_entry:{blocked:false,barriers:[]}},
    ],
    rehearsal: {scope:'saved_candidate_materials',halted:true,sections:[
      {view:1,status:'advanced',to:2,control:'Continue'},
      {view:2,status:'stopped',reason:'page_needs_review'},
    ],fact_plans:[{view:2,status:'proposed',warnings:[choiceBarrier,'Review the saved notes']}]},
  };
  const choiceReview = harness(async () => {}).preview(stoppedOnChoice,{});
  const stoppedViewSelect = find(choiceReview, node => node.tag === 'select');
  assert.equal(stoppedViewSelect.value,'0');
  assert.equal(disclosureWith(choiceReview,'What needs checking').open,false);
  button(choiceReview,'Where autofill stopped').listeners.click();
  assert(!button(choiceReview,'Where autofill stopped'));
  assert.equal(stoppedViewSelect.value,'1');
  const choiceNotes = disclosureWith(choiceReview,'What needs checking');
  assert.equal(choiceNotes.open,true);
  assert(find(choiceNotes,node => node.textContent === choiceBarrier));
  assert.equal(find(choiceReview,node => node.tag === 'p' && node.textContent === choiceBarrier),undefined);
  assert(find(choiceReview,node => node.textContent === 'Review the saved notes'));
  const unavailableChoices = harness(async () => {}).preview({views:[preview.views[0]],rehearsal:{
    scope:'saved_candidate_materials',halted:true,sections:[{view:1,status:'stopped',
      reason:'dropdown_options_unverified',capture_reason:"Residence country. The saved dropdown's archived response could not be verified"}],
  }},{});
  assert(find(unavailableChoices,node => node.textContent === 'Check the choices in the saved list.'));
  assert(find(unavailableChoices,node => node.textContent.includes("The saved dropdown's archived response could not be verified")));
  const unansweredDropdown = harness(async () => {}).preview({views:[preview.views[0]],rehearsal:{
    scope:'saved_candidate_materials',halted:true,sections:[{view:1,status:'stopped',
      reason:'dropdown_answer_unverified',capture_reason:'Mailing country'}],
  }},{});
  assert(find(unansweredDropdown,node => node.textContent === 'Check which option to choose in the open list.'));
  assert(find(unansweredDropdown,node => node.textContent === 'Mailing country'));
  const staleChoiceReview = harness(async () => {}).preview({...stoppedOnChoice,
    rehearsal:{...stoppedOnChoice.rehearsal,sections:[...stoppedOnChoice.rehearsal.sections,
      {view:1,status:'stopped',reason:'time_budget_reached'}]},
  },{});
  assert(!button(staleChoiceReview,'Where autofill stopped'));
  const staleViewSelect = find(staleChoiceReview,node => node.tag === 'select');
  staleViewSelect.value = '1'; staleViewSelect.listeners.change();
  assert.equal(disclosureWith(staleChoiceReview,'What needs checking').open,false);

  const rehearsal = {...preview, rehearsal: {scope:'fictional_text_only', fields:[
    {view:2,label:'Child answer',status:'visual_unavailable',image:'0006.png',sha256:digest},
    {view:2,label:'Unclear field',status:'visual_review_failed'},
    {view:2,label:'Clear field',status:'visually_matched'},
  ]}};
  const tested = harness(async () => {}).preview(rehearsal,{jobId:'job',attemptId:'test',api:async (_route,body) => {
    assert.equal(body.name,'0006.png');
    return {name:body.name,sha256:digest,image_base64:'fixture'};
  }});
  assert.equal(find(tested,node => node.textContent==='View field image'),undefined);
  const testedSelect = find(tested,node => node.tag==='select');
  testedSelect.value='1'; testedSelect.listeners.change();
  assert(find(tested,node => node.textContent==='Child answer · Text verified in form · visual review unavailable'));
  assert(find(tested,node => node.textContent==='Unclear field · Text verified in form · image review failed'));
  assert(find(tested,node => node.textContent==='Clear field · Text and image match'));
  const qualificationBatches = harness(async () => {}).preview({
    ...rehearsal, rehearsal: {...rehearsal.rehearsal, qualification_plans: [
      {view:1,status:'proposed',plan:{proposals:[{}, {}, {}, {}]}},
      {view:1,status:'proposed',plan:{proposals:[{}],manual_review:[{}]}},
      {view:1,status:'needs_review',omitted_eligible_fields:2},
      {view:2,status:'proposed',plan:{proposals:[{}]}},
    ]},
  }, {});
  assert(find(qualificationBatches,node => node.textContent==='5 answers prepared from reviewed qualifications.'));
  assert(find(qualificationBatches,node => node.textContent==='Some qualification questions need review. See the saved answer plans.'));
  assert(!find(qualificationBatches,node => node.textContent==='4 answers prepared from reviewed qualifications.'));
  for (const [plan, message] of [
    [{view:1,status:'needs_review'}, 'Check which document to attach. No file was selected automatically.'],
    [{view:1,status:'proposed',decisions:[{document_id:null}]}, '1 upload control needs a document choice.'],
    [{view:1,status:'proposed',decisions:[{document_id:null},{document_id:null}]}, '2 upload controls need a document choice.'],
  ]) {
    const unchosen = harness(async () => {}).preview({...rehearsal,rehearsal:{...rehearsal.rehearsal,attachment_plans:[plan]}},{});
    assert(find(unchosen,node=>node.textContent===message));
    assert.equal(find(unchosen,node=>node.textContent==='Attachment and image match'),undefined);
  }
  await button(tested,'View field image').listeners.click();
  assert(find(tested,node => node.tag==='img'));
  const choice = harness(async () => {}).preview({
    ...preview, rehearsal: {scope:'fictional_saved_form', fields:[
      {view:2,kind:'select',label:'Country',status:'visually_matched'},
      {view:2,kind:'radio',label:'City',status:'visual_unavailable'},
      {view:2,kind:'file',label:'Resume',status:'visual_unavailable',attachment:{name:'sample-resume.pdf'}},
      {view:2,kind:'file',label:'Cover letter',status:'visual_unobserved'},
      {view:2,kind:'file',label:'Certificate',status:'visual_difference'},
    ]},
  }, {jobId:'job',attemptId:'test',api:async () => {}});
  const choiceSelect = find(choice,node => node.tag==='select');
  choiceSelect.value='1'; choiceSelect.listeners.change();
  assert(find(choice,node => node.textContent==='Country · Selection and image match'));
  assert(find(choice,node => node.textContent==='City · Selection verified in form · visual review unavailable'));
  assert(find(choice,node => node.textContent==='Resume · Attachment verified in form · visual review unavailable'));
  assert(find(choice,node => node.textContent==='Cover letter · Selected file needs visual review'));
  assert(find(choice,node => node.textContent==='Certificate · Selected file needs visual review'));
  assert(find(choice,node => node.textContent==='sample-resume.pdf'));
  const stages = harness(async () => {}).preview({
    views: [...preview.views, {kind:'frame', label:'Qualifications', scope_view:2, section:2,
      image:'0003.png', sha256:digest, fields:[{label:'Later answer'}]}],
    rehearsal: {scope:'fictional_saved_form', fields:[{view:3,label:'Later answer',status:'visual_unavailable'}],
      sections:[{view:2,status:'advanced',to:3,control:'Next step'},
        {view:3,status:'stopped',reason:'required_fields_unverified',
          unverified_required_fields:['Earlier employment — End month']}]},
  }, {jobId:'job',attemptId:'stages',api:async () => {}});
  const stageSelect = find(stages,node => node.tag==='select');
  stageSelect.value='1'; stageSelect.listeners.change();
  assert(find(stages,node => node.textContent==='Next step opened section 2 in the saved copy.'));
  stageSelect.value='2'; stageSelect.listeners.change();
  assert(find(stages,node => node.textContent==='Frame 1 · Qualifications · Section 2'));
  assert(find(stages,node => node.textContent==='Required fields need review before continuing.'));
  assert(find(stages,node => node.tag==='li' && node.textContent==='Earlier employment — End month'));
  assert(find(stages,node => node.textContent==='Later answer · Text verified in form · visual review unavailable'));

  const staleAnswer = harness(async () => {}).preview({
    views:[preview.views[0],{kind:'frame',section:1,scope_view:2,fields:[{label:'Contact'}]}],
    rehearsal:{scope:'fictional_saved_form',halted:true,
      fields:[{view:2,label:'Contact',kind:'text',status:'changed_after_entry',native_verified:false}],
      sections:[{view:1,status:'stopped',reason:'no_forward_control'},
        {view:2,status:'stopped',reason:'field_changed'}]},
  }, {});
  assert.equal(find(staleAnswer,node => node.tag==='select').value,'1');
  assert(find(staleAnswer,node => node.textContent==='Contact · Check this answer again. It may have changed.'));
  assert(find(staleAnswer,node => node.textContent==='An earlier answer may have changed. Check it before continuing.'));

  // A later entry can invalidate an earlier answer before a section stop is recorded.
  const greek = {
    views:[preview.views[0], {...preview.views[0], scope_view:1, section:1}],
    rehearsal:{scope:'fictional_saved_form', halted:true,
      sections:[{view:1, status:'conditional_reinspection', next_view:2}],
      fields:[{view:1, label:'Χώρα', status:'visually_matched', native_verified:true},
        {view:2, label:'Πόλη', summary_key:{sections:['Τρέχουσα διεύθυνση'], label:'Πόλη'},
          kind:'text', status:'visual_unobserved', native_verified:true, image:'0009.png', sha256:digest}]},
  };
  const applyCheck = (state, native) => ({...greek, rehearsal:{...greek.rehearsal, fields:[
    greek.rehearsal.fields[0], {...greek.rehearsal.fields[1], status:state, native_verified:native}]}});
  const greekWarning = 'Τρέχουσα διεύθυνση · Πόλη · Text verified in form · Check the label and value in the image';
  {
    const saved = applyCheck('visual_review_failed', true);
    const field = saved.rehearsal.fields[1];
    saved.rehearsal.grouped_readback_enabled = true;
    const focused = {image:'0011.png', sha256:'c'.repeat(64)};
    const check = {scope:'same_native_field_detail', attempts:2, status:'failed', image_layout:'matched_text_pixels_1x'};
    Object.assign(field, {detail_image:'0010.png', detail_sha256:'b'.repeat(64), focused_image:focused,
      transcription:{coverage_recheck:check}});
    const reads = [];
    const pixels = {name:focused.image, sha256:focused.sha256, image_base64:'rechecked'};
    let reply = () => pixels;
    const panel = harness(async (route, body) => {
      if (route === '/api/attempts/source-page-details') {
        return {job_id:'job', attempt_id:'rehearsal', details:{kind:'recorded_preview', status:'complete', preview:saved}};
      }
      reads.push({route, ...body});
      return reply();
    }).saved('job', 'rehearsal');
    panel.open = true;
    await panel.listeners.toggle();
    const stopped = () => find(panel, node =>
      node.textContent === 'Τρέχουσα διεύθυνση · Πόλη · Text verified in form · image review failed');
    const open = button(panel, 'View rechecked field');
    assert(stopped() && open && button(panel, 'View field image') && button(panel, 'View detail image'));
    assert(find(panel, node => node.textContent === 'The section, label and value came from one screenshot.'));
    assert.equal(reads.length, 0);
    await open.listeners.click();
    assert.deepEqual(reads, [{route:'/api/attempts/screenshot', id:'job', attempt_id:'rehearsal', name:'0011.png'}]);
    assert.equal(find(panel, node => node.tag === 'img').src, 'data:image/png;base64,rechecked');
    assert(stopped());
    reply = () => ({name:field.image, sha256:field.sha256, image_base64:'original'});
    await button(panel, 'View field image').listeners.click();
    assert.equal(find(panel, node => node.tag === 'img').src, 'data:image/png;base64,original');
    reply = () => ({...pixels, sha256:field.detail_sha256});
    await open.listeners.click();
    assert(find(panel, node => node.textContent === 'The saved image differs from its record.'));
    assert(!find(panel, node => node.tag === 'img'));
    assert(stopped());
    let release;
    reply = () => new Promise(resolve => { release = resolve; });
    const pending = open.listeners.click();
    const views = find(panel, node => node.tag === 'select');
    views.value = '0';
    views.listeners.change();
    release(pixels);
    await pending;
    assert(!button(panel, 'View rechecked field'));
    assert(!find(panel, node => node.tag === 'img'));
    views.value = '1';
    views.listeners.change();
    assert(stopped() && !find(panel, node => node.tag === 'img'));
    assert.equal(saved.rehearsal.halted, true);
    for (const invalid of [{focused_image:null}, {focused_image:{image:field.image, sha256:field.sha256}},
      {transcription:{coverage_recheck:{...check, image_layout:'separated_text_pixels'}}}]) {
      const other = harness(async () => {}).preview({...saved, rehearsal:{...saved.rehearsal,
        fields:[{...field, ...invalid}]}}, {});
      assert(!button(other, 'View rechecked field'));
    }
  }
  for (const [result, expected] of [
    [greek, greekWarning],
    [applyCheck('visual_difference',true), 'Τρέχουσα διεύθυνση · Πόλη · The screenshot and the saved answer don’t match'],
    [applyCheck('visual_review_failed',true), 'Τρέχουσα διεύθυνση · Πόλη · Text verified in form · image review failed'],
    [applyCheck('visual_unavailable',true), 'Τρέχουσα διεύθυνση · Πόλη · Text verified in form · visual review unavailable'],
    [applyCheck('before_entry_review_required'), 'Τρέχουσα διεύθυνση · Πόλη · Autofill stopped before entering an answer here'],
    [applyCheck('entry_unverified',false), 'Τρέχουσα διεύθυνση · Πόλη · Entry could not be verified'],
  ]) {
    const panel = harness(async () => {}).preview(result, {});
    assert.equal(find(panel, node => node.tag === 'select').value, '1');
    assert(panel.children.some(node => node.className === 'review-label' && node.textContent === expected));
    let occurrences = 0;
    find(panel, node => { if (node.textContent === expected) occurrences++; return false; });
    assert.equal(occurrences, 1);
    assert(!find(panel, node => node.textContent.includes('could not be reverified after entry')));
  }
  for (const result of [applyCheck('visually_matched',true), applyCheck('unknown',true),
    applyCheck('visual_unobserved',false), applyCheck('visual_unobserved',1),
    {...greek, rehearsal:{...greek.rehearsal, halted:false}},
    {...greek, rehearsal:{...greek.rehearsal, fields:[...greek.rehearsal.fields,
      {view:2, label:'Later', status:'visually_matched', native_verified:true}]}},
    {...greek, rehearsal:{...greek.rehearsal, sections:[{view:2,status:'conditional_reinspection',next_view:3}]}},
    {...greek, rehearsal:{...greek.rehearsal, sections:[{view:1,status:'stopped',reason:'required_fields_unverified'}]}},
  ]) {
    const panel = harness(async () => {}).preview(result, {});
    assert.equal(find(panel, node => node.tag === 'select').value, '0');
    assert.equal(find(panel, node => node.textContent === greekWarning), undefined);
  }

  const arabicWarning = (sections, label, fallback='المدينة') => {
    const record = {...greek, rehearsal:{...greek.rehearsal, fields:[greek.rehearsal.fields[0],
      {...greek.rehearsal.fields[1], label:fallback, summary_key:{sections,label}, native_value:'المنصورة'}]}};
    const panel = harness(async () => {}).preview(record, {});
    assert.equal(find(panel, node => node.tag === 'select').value, '1');
    const warning = panel.children.find(node => node.className === 'review-label').textContent;
    assert(!warning.includes('المنصورة'));
    const suffix = ' · Text verified in form · Check the label and value in the image';
    assert(warning.endsWith(suffix));
    return warning.slice(0, -suffix.length);
  };
  assert.equal(arabicWarning(['العنوان الحالي'], 'المدينة'), 'العنوان الحالي · المدينة');
  assert.equal(arabicWarning(['العنوان السابق'], 'المدينة'), 'العنوان السابق · المدينة');
  const shared = 'A'.repeat(480);
  for (const leaf of ['المدينة', 'المحافظة']) {
    const heading = arabicWarning([shared, 'العنوان الحالي'], leaf);
    assert(Array.from(heading).length <= 160);
    assert(heading.includes('…') && heading.endsWith('العنوان الحالي · ' + leaf));
  }
  assert.equal(arabicWarning([null, ' '], 'City', 'Home — City'), 'Home — City');
  assert.equal(arabicWarning(['Home\u202e'], '  City\nname  '), 'Home · City name');
  const shortened = arabicWarning([], 'X'.repeat(159) + '👩 City', 'X'.repeat(159) + '👩');
  assert(shortened.includes('…') && shortened.endsWith('👩 City'));

  const changedAddress = {
    views:[preview.views[0], {kind:'page', section:2, scope_view:1}],
    rehearsal:{scope:'fictional_saved_form', halted:true, fields:[
      {view:2, label:'City', summary_key:{sections:['Previous address'],label:'City'},
        kind:'text', status:'visually_matched', native_verified:true},
      {view:2, label:'City', summary_key:{sections:['Current address'],label:'City'},
        kind:'text', status:'changed_after_entry',
        native_verified:false, image:'0008.png', sha256:digest},
      {view:2, label:'Country', status:'entry_unverified', native_verified:false},
    ], sections:[{view:1, status:'advanced', to:2, control:'Continue'}]},
  };
  const lostAnswer = 'Current address · City · Check this answer again. It may have changed.';
  // A scripted choice invalidated a saved field two conditional views back.
  // Only an explicit entry index and a continuous same-section path can select it.
  const interrupted = {
    views: Array.from({length:3}, () => ({kind:'page', section:1, scope_view:1,
      independent_entry:{blocked:false}, fields:[{label:'City'}]})),
    rehearsal:{scope:'fictional_saved_form', halted:true, fields:[
      {...changedAddress.rehearsal.fields[1], view:1},
      {...changedAddress.rehearsal.fields[0], view:2},
      {...changedAddress.rehearsal.fields[2], view:3},
    ], sections:[
      {view:1, status:'conditional_reinspection', next_view:2},
      {view:2, status:'conditional_reinspection', next_view:3},
      {view:3, status:'stopped', reason:'field_changed', changed_entry:1},
    ]},
  };
  {
    const panel = harness(async () => {}).preview(interrupted, {});
    const views = find(panel, node => node.tag === 'select');
    assert.equal(views.value, '0');
    assert(panel.children.some(node => node.textContent === lostAnswer));
    assert(button(panel,'Original screenshot'));
    assert(!button(panel,'View field image'));
    button(panel,'Where autofill stopped').listeners.click();
    assert.equal(views.value, '2');
    assert(find(panel, node => node.textContent === 'Country · Entry could not be verified'));
    button(panel,'Back to field').listeners.click();
    assert.equal(views.value, '0');
  }
  {
    const saved = structuredClone(interrupted);
    const last = saved.rehearsal.fields.at(-1), view = saved.views.at(-1);
    const control = {origin:'https://fictional.invalid', selector:'#country', sections:['Current address'],
      logical:{schema:1, scopes:[], document_url:'https://fictional.invalid/apply', selector:'input:nth-child(2)'}};
    Object.assign(last, {image:'0011.png',sha256:'b'.repeat(64),control,
      failure_observation:{status:'observed',scope:'current_same_document_and_schema',
        entry_verified:false,control:structuredClone(control),native_value:'private partial input'}});
    view.fields = [{kind:'text',label:'Country',control:structuredClone(control),label_truncated:false}];
    view.field_count = 1;
    const requests = [];
    const show = (value,options={}) => harness().preview(value,{jobId:'job',attemptId:'attempt',api:(url,body) =>
      new Promise(resolve => requests.push({url,body,resolve})),...options});
    const panel = show(saved);
    button(panel,'Original screenshot').listeners.click();
    button(panel,'Last screenshot').listeners.click();
    const [before,after] = requests;
    assert.equal(before.body.name,'0008.png');
    assert.equal(after.url,'/api/attempts/screenshot');
    assert.deepEqual({...after.body},{id:'job',attempt_id:'attempt',name:'0011.png'});
    after.resolve({name:'0011.png',sha256:last.sha256,image_base64:'after'});
    await settle();
    before.resolve({name:'0008.png',sha256:digest,image_base64:'before'});
    await settle();
    assert.equal(find(panel,n=>n.tag==='img').src,'data:image/png;base64,after');
    assert(find(panel,n=>n.textContent==='When autofill stopped · Country'));
    assert.equal(button(panel,'Last screenshot').attributes['aria-current'],'true');
    assert(!find(panel,n=>n.textContent.includes('private partial input')));
    button(panel,'Original screenshot').listeners.click();
    requests[2].resolve({name:'0008.png',sha256:digest,image_base64:'before'});
    await settle();
    assert(find(panel,n=>n.textContent==='Original answer · Current address · City'));
    assert.equal(find(panel,n=>n.tag==='img').src,'data:image/png;base64,before');
    assert.equal(button(panel,'Last screenshot').attributes['aria-current'],'false');
    assert.equal(button(panel,'Original screenshot').attributes['aria-current'],'true');
    find(panel,n=>n.tag==='img').listeners.error();
    assert.equal(button(panel,'Original screenshot').attributes['aria-current'],'false');
    assert(!button(show(saved,{recordComplete:false}),'Last screenshot'));
    const picker = structuredClone(saved);
    picker.rehearsal.fields.at(-1).failure_observation.native_value = null;
    assert(!button(show(picker),'Last screenshot'));
    picker.views.at(-1).fields[0].kind = 'select';
    assert(button(show(picker),'Last screenshot'));
    picker.rehearsal.candidate_source = {contacts_selected:true};
    assert(!button(show(picker,{currentCandidateProfile:false}),'Last screenshot'));
    const hidden = structuredClone(saved);
    hidden.rehearsal.fact_plans = [{view:1,status:'proposed',warnings:[
      'a required hidden control needs manual review',
      'A required control is hidden. It may belong to another step or to a custom widget; inspect the visible browser and review all steps before proceeding.',
      'Check the start date.',
    ]}];
    const notes = show(hidden);
    assert(find(notes,n=>n.textContent==='A required field isn’t visible. Check the other steps in the form.'));
    assert(!find(notes,n=>n.textContent.includes('hidden control')));
    assert(find(notes,n=>n.textContent==='Check the start date.'));
    for (const change of [
      f => { delete f.failure_observation; },
      f => { f.sensitive = true; },
      f => { delete f.failure_observation.native_value; },
      f => { f.failure_observation.scope = 'other_document'; },
      f => { f.failure_observation.control.logical.scopes = ['other']; },
      f => { f.native_verified = true; },
      f => { f.image = '0008.png'; },
      (_,v) => { v.fields[0].kind = 'password'; },
      (_,v) => { v.fields[0].sensitive = true; },
      (_,v) => { v.fields[0].label = 'Changed'; },
      (_,v) => { v.fields[0].control.selector = '#other'; },
      (_,v) => { v.fields.push(v.fields[0]); v.field_count++; },
      (_,v) => { v.field_count++; },
    ]) {
      const bad = structuredClone(saved);
      change(bad.rehearsal.fields.at(-1),bad.views.at(-1));
      assert(!button(show(bad),'Last screenshot'),String(change));
    }
  }
  for (const change of [
    p => {p.rehearsal.sections[2].changed_entry = 2;},
    p => {p.rehearsal.sections[2].changed_entry = 99;},
    p => {p.rehearsal.sections[1].status = 'advanced';},
    p => {p.views[1].scope_view = 2;},
    p => {p.views[1].section = 2;},
    p => {p.views[1].review_observation = true;},
    p => {p.rehearsal.fields[0].sensitive = true;},
    p => {p.rehearsal.fields[0].native_verified = true;},
    p => {p.truncated = true;},
  ]) {
    const invalid = structuredClone(interrupted);
    change(invalid);
    const panel = harness(async () => {}).preview(invalid, {});
    assert.equal(find(panel, node => node.tag === 'select').value, '2');
    assert(!button(panel,'Back to field'));
  }
  const changedFrame = {
    views:[preview.views[0], {kind:'frame', section:1, scope_view:2}],
    rehearsal:{...changedAddress.rehearsal, sections:[{view:1, status:'stopped', reason:'no_forward_control'}]},
  };
  const singlePage = {
    views:[{...preview.views[0], fields:Array.from({length:40}, (_, i) => ({label:`Field ${i+1}`}))}],
    rehearsal:{...changedAddress.rehearsal, sections:[],
      fields:changedAddress.rehearsal.fields.map(field => ({...field, view:1}))},
  };
  for (const [saved, index] of [[changedAddress,'1'], [changedFrame,'1'], [singlePage,'0']]) {
    const panel = harness(async () => {}).preview(saved, {});
    const views = find(panel, node => node.tag === 'select');
    assert.equal(views.value, index);
    assert(!views.focused);
    const warning = find(panel, node => node.textContent === lostAnswer);
    assert(warning && panel.children.indexOf(warning) >= 0);
    assert(panel.children.indexOf(warning) < panel.children.findIndex(node => node.tag === 'label'));
    assert(find(panel, node => node.textContent === 'Country · Entry could not be verified'));
    assert(button(panel,'View field image'));
    if (index !== '0') {
      views.value = '0';
      views.listeners.change();
      assert.equal(find(panel, node => node.textContent === lostAnswer), undefined);
    }
  }
  const laterRecord = {job_id:'later-page', task_id:'d'.repeat(32), attempt_id:'d'.repeat(32),
    status:'complete', kind:'recorded_preview', record_saved:true, result:{preview:changedAddress}};
  {
    const label = 'Διεύθυνση — Ταχυδρομικός κώδικας', another = 'الإقامة — المحافظة';
    const field = {label,required:true,label_truncated:false};
    const view = {kind:'frame',scope_view:2,field_count:1,fields:[field]};
    const stop = {view:2,status:'stopped',reason:'required_fields_unverified',unverified_required_fields:[label]};
    const run = {scope:'fictional_saved_form',halted:true,sections:[stop],fields:[],fact_plans:[
      {view:2,status:'proposed',proposed_fields:0,
        warnings:[`Required field needs review: ${label}`,'Check the address type.']}]};
    const saved = {views:[{kind:'page',scope_view:1,fields:[]},view],rehearsal:run};
    const render = async (preview, override={}) => {
      const record = {...laterRecord,current_source:true,result:{preview},...override};
      const panel = harness(async () => ({active:false}), undefined, () => record).create(record.job_id);
      await settle();
      return panel;
    };
    const panel = await render(saved);
    assert.equal(status(panel).textContent, `Preparation needs review. Check the required field “${label}”.`);
    assert(find(panel, node => node.textContent === 'Check the address type.'));
    assert.equal(find(panel, node => node.textContent.includes(label) && node !== status(panel)), undefined);
    assert.equal(find(panel, node => /0 contact suggestions|No fields were tested|No form fields were detected/.test(node.textContent)), undefined);
    const multiple = await render({...saved,views:[saved.views[0],
      {...view,field_count:2,fields:[field,{...field,label:another}]}],
      rehearsal:{...run,sections:[{...stop,unverified_required_fields:[label,another]}]}});
    assert.equal(status(multiple).textContent,'Preparation needs review. Check 2 required fields in the saved copy.');
    for (const text of [label,another]) assert(find(multiple, node => node.tag === 'li' && node.textContent === text));
    const control = {selector:'#cv',logical:{selector:'form > input',scopes:[]}};
    const resume = {...field,kind:'file',label:'Work history — CV',control};
    const certificate = {...field,kind:'file'};
    const checked = {view:2,kind:'file',label:resume.label,control,status:'visually_matched',native_verified:true};
    const summary = '2 required field(s), such as attachments, dates or checkboxes, are not covered by these profile suggestions. Review them separately.';
    const old = 'Required field needs review: ' + resume.label;
    const warnings = ['Model flagged a field for manual review: ' + label,summary,old,
      'Required field needs review: ' + label, 'Check the address type.'];
    const documents = (fields, controls=[certificate,resume], extra={}) => render({...saved,
      views:[saved.views[0],{...view,field_count:controls.length,fields:controls}],
      rehearsal:{...run,fields,fact_plans:[{...run.fact_plans[0],warnings}]},...extra});
    const ready = await documents([checked]);
    assert(find(ready,node => node.textContent === 'Check the address type.'));
    assert(find(ready,node => node.textContent.includes('Attachment and image match')));
    assert.equal(find(ready,node => warnings.slice(0,4).includes(node.textContent)),undefined);
    for (const stale of [
      await documents([]),await documents([{...checked,view:1}]),await documents([checked,checked]),
      await documents([{...checked,status:'changed_after_entry'}]),await documents([{...checked,native_verified:false}]),
      await documents([{...checked,control:{...control,logical:{...control.logical,scopes:['other']}}}]),
      await documents([checked],[certificate,resume,resume]),
      await documents([checked],[certificate,{...resume,label_truncated:true}]),
      await documents([checked],undefined,{truncated:true}),
    ]) {
      for (const text of [old,summary]) assert(find(stale,node => node.textContent === text),text);
    }
    const empty = {views:[{kind:'page',field_count:0,fields:[]}],model_admission:{mode:'unused'},
      rehearsal:{...run,visual_gate:{required:true,available:false,targets:[]},
        sections:[{status:'stopped',reason:'no_editable_fields',view:1}]}};
    const unused = await render(empty);
    assert(find(unused,node => node.textContent === 'No editable fields were found. Check whether this position still accepts applications.'));
    assert.equal(find(unused,node => /model settings|No fields were tested/.test(node.textContent)),undefined);
    for (const changed of [{...empty,uninspected_frames:1},{...empty,model_admission:{mode:'unavailable'}},
      {...empty,views:[view]},{...empty,rehearsal:{...empty.rehearsal,fields:[checked]}}]) {
      assert(find(await render(changed),node => node.textContent.includes('Check the model settings.')));
    }
    for (const changed of [
      {...view,fields:[{...field,required:false}]}, {...view,fields:[{...field,label_truncated:true}]},
      {...view,fields:[{...field,label:another}]}, {...view,field_count:2,fields:[field,field]},
      {...view,field_count:2}, {...view,review_observation:true}, {...view,independent_entry:{blocked:true}},
    ]) {
      const fallback = await render({...saved,views:[saved.views[0],changed]});
      assert(!status(fallback).textContent.includes(label));
      assert(find(fallback,node => node.textContent === 'Required fields need review before continuing.'));
    }
    for (const preview of [
      {...saved,truncated:true}, {...saved,uninspected_frames:1}, {...saved,replay:{blocked:1}},
      {...saved,model_admission:{mode:'unavailable'}}, {...saved,model_admission:{memory:{stop_reason:'host_memory'}}},
      {...saved,rehearsal:{...run,sections:[stop,{status:'advanced',view:2,to:3}]}},
      {...saved,rehearsal:{...run,sections:[{...stop,unverified_required_fields:[label,label]}]}},
    ]) assert(!status(await render(preview)).textContent.includes(label));
    assert(!status(await render(saved,{current_source:false})).textContent.includes(label));
    assert(!status(await render(saved,{record_saved:false})).textContent.includes(label));
    assert(!find(harness(async () => {}).preview(saved,{recordComplete:false}),
      node => node.textContent === 'Check this required field'));
  }
  for (const current_source of [true, false]) {
    const panel = harness(async () => ({active:false}), undefined, () => ({...laterRecord, current_source}))
      .create(laterRecord.job_id);
    await settle();
    assert.equal(status(panel).textContent, current_source
      ? 'Preparation needs review. Recheck Current address · City in the saved copy.'
      : 'Preparation needs review. This record belongs to the earlier job link.');
  }
  for (const [saved, expected] of [[changedAddress,lostAnswer],[greek,greekWarning]]) {
    const reopened = harness(async route => {
      assert.equal(route, '/api/attempts/source-page-details');
      return {job_id:laterRecord.job_id, attempt_id:laterRecord.attempt_id,
        details:{kind:'recorded_preview', status:'complete', preview:saved}};
    }).saved(laterRecord.job_id, laterRecord.attempt_id);
    reopened.open = true;
    await reopened.listeners.toggle();
    assert.equal(find(reopened, node => node.tag === 'select').value, '1');
    assert(find(reopened, node => node.textContent === expected));
  }
  for (const blocked of [
    {...changedAddress, model_admission:{mode:'unavailable',reason:'Startup stopped'}},
    {...changedAddress, model_admission:{memory:{stop_reason:'host_memory'}}},
    {...changedAddress, rehearsal:{...changedAddress.rehearsal,
      sections:[{view:1, status:'stopped', reason:'required_fields_unverified'}]}},
    {...changedAddress, rehearsal:{...changedAddress.rehearsal,
      fields:[{...changedAddress.rehearsal.fields[1],view:'2'}]}},
  ]) {
    const panel = harness(async () => {}).preview(blocked, {});
    assert.equal(find(panel, node => node.tag === 'select').value, '0');
    assert.equal(find(panel, node => node.textContent === lostAnswer), undefined);
  }

  const earlierFields = Array.from({length:8}, (_, index) => ({
    view:1,label:`Earlier field ${index+1}`,kind:'text',status:'visually_matched'
  }));
  const laterEvidence = harness(async () => {}).preview({
    views:[
      preview.views[0],{kind:'unknown_view'},
      ...Array.from({length:7}, (_, index) => ({kind:'page',section:index+2})),
    ],
    rehearsal:{
      scope:'fictional_saved_form',
      fields:[...earlierFields,{view:9,label:'Later required answer',kind:'text',status:'before_entry_review_required',image:'0100.png',sha256:digest}],
      visual_gate:{targets:[
        ...Array.from({length:10}, (_, index) => ({view:1,label:`Earlier target ${index+1}`})),
        {view:9,label:'Later target',status:'visually_matched',image:'0030.png',sha256:digest},
      ]},
      sections:[{view:9,status:'stopped',reason:'required_fields_unverified'}],
    },
  }, {});
  const laterSelect = find(laterEvidence, node => node.tag==='select');
  assert.equal(laterSelect.children.length,8,'All saved views remain available');
  laterSelect.value='8';
  laterSelect.listeners.change();
  assert(find(laterEvidence,node => node.textContent==='Later required answer · Autofill stopped before entering an answer here'));
  assert(find(laterEvidence,node => node.textContent.includes('Later target · Target and image match')));
  assert(find(laterEvidence,node => node.textContent==='Required fields need review before continuing.'));
  assert(button(laterEvidence,'View field image'));
  assert(button(laterEvidence,'View target image'));
  assert(!find(laterEvidence,node => node.textContent.includes('Earlier field')));
  const popupStop = harness(async()=>{}).preview({views:[preview.views[0]],rehearsal:{
    scope:'fictional_saved_form',halted:true,
    sections:[{view:1,status:'stopped',reason:'related_page_needs_review'}],
  }},{});
  assert(find(popupStop,node => node.textContent==='The saved form opened a separate page. Review the application before continuing.'));
  const workerStop = harness(async()=>{}).preview({views:[preview.views[0]],rehearsal:{
    scope:'fictional_saved_form',halted:true,
    sections:[{view:1,status:'stopped',reason:'worker_needs_review'}],
  }},{});
  assert(find(workerStop,node => node.textContent==='The saved form’s background activity could not be verified. Review the application before continuing.'));
  const connectionStop = harness(async()=>{}).preview({views:[preview.views[0]],rehearsal:{
    scope:'fictional_saved_form',halted:true,
    sections:[{view:1,status:'stopped',reason:'transport_needs_review'}],
  }},{});
  assert(find(connectionStop,node => node.textContent==='Connection activity on the saved form needs review before continuing.'));
  const repeatedItem = harness(async()=>{}).preview({views:[preview.views[0]],rehearsal:{
    scope:'fictional_saved_form',halted:true,
    sections:[{view:1,status:'stopped',reason:'repeated_item_route'}],
  }},{});
  assert(find(repeatedItem,node => node.textContent==='This item has already appeared. Check for duplicate entries.'));
})().catch(error=>{console.error(error);process.exitCode=1;});

(async () => {
  let finish, starts = 0, pending = 0;
  const h = harness(async (route, body) => {
    if (route.endsWith('/pending')) { pending++; return { active: false }; }
    if (route.endsWith('/start')) { assert.match(body.operation_key, /^[a-f0-9]{32}$/); starts++; return { task_id: 'copy-a' }; }
    if (route.endsWith('/status')) return { task_id: 'copy-a', job_id: 'a', status: 'complete', attempt_id: 'record-a', result: {} };
    throw Error('Unexpected route');
  }, () => new Promise(resolve => { finish = resolve; }));
  let progressShown = false;
  const first = h.create('a', null, [], () => { progressShown = true; }), second = h.create('b');
  await settle(); assert.equal(pending, 1, 'Concurrent mounts share recovery');
  assert.equal(progressShown, false, 'Empty copies respect the closed section preference');
  const click = button(first, 'Save page copy').listeners.click();
  await settle();
  assert.equal(starts, 1); assert(finish);
  assert.ok(progressShown, 'The running copy remains discoverable');
  assert.equal(button(first, 'Save another copy').disabled, true, 'Completion refresh keeps start disabled');
  assert.equal(button(second, 'Save page copy').disabled, true);
  await button(second, 'Save page copy').listeners.click(); assert.equal(starts, 1);
  finish(); await click;
  assert.equal(button(first, 'Save another copy').disabled, false);
  assert.match(status(first).textContent, /Page copy incomplete/);
  assert.match(status(first).textContent, /Check the saved record/);
  assert.doesNotMatch(status(first).textContent, /0 resources/);

  for (const pending of [true, false, undefined, 'true']) {
    const inspection = harness(async route => {
      if (route.endsWith('/pending')) return {active:false};
      if (route.endsWith('/start')) return {task_id:'style-copy'};
      if (route.endsWith('/status')) return {task_id:'style-copy',job_id:'style-job',status:'complete',attempt_id:'style-record',result:{needs_review:true,report:{recorded_resources:2,records:[],discovery:{rounds:[{stylesheet_inspection_pending:pending}]}}}};
      throw Error('Unexpected route');
    });
    const panel=inspection.create('style-job');await settle();
    await button(panel,'Save page copy').listeners.click();
    const warning=find(panel,node=>node.textContent==='Some styling could not be inspected. Review this copy.');
    assert.equal(Boolean(warning),pending===true);
    if (warning) assert.equal(warning.className,'review-label');
  }

  let cancelled = false;
  const active = harness(async route => {
    if (route.endsWith('/pending')) return { active: true, task_id: 'copy-b', job_id: 'b' };
    if (route.endsWith('/cancel')) throw Error('Stop request could not reach the server.');
    if (route.endsWith('/status')) return cancelled ? { status: 'cancelled', task_id: 'copy-b', job_id: 'b' } : { status: 'running', task_id: 'copy-b', job_id: 'b', phase: 'resources' };
    throw Error('Unexpected route');
  });
  const own = active.create('b'), other = active.create('c'); await settle();
  assert.equal(find(own, node => node.tag === 'progress').hidden, false);
  assert.equal(find(other, node => node.tag === 'progress').hidden, true);
  await button(other, 'Stop current copy').listeners.click();
  assert.match(status(other).textContent, /Stop request could not reach the server/);
  assert.equal(button(other, 'Stop current copy').disabled, false);
  cancelled = true; await active.tick();
  assert.match(status(own).textContent, /^Stopped\./);
  assert.equal(button(own, 'Save another copy').disabled, false);

  let stopTask;
  const inspection = harness(async (route,body) => {
    const identity = {task_id:'inspection', job_id:'b', preview:true};
    if(route.endsWith('/pending'))return {...identity,active:true};
    if(route.endsWith('/cancel')){
      stopTask=body.task_id;
      return {stop_state:'requested',phase:'checking_fields'};
    }
    if(route.endsWith('/status'))return stopTask
      ? {...identity,status:'cancelled',kind:'recorded_preview',record_saved:true}
      : {...identity,status:'running',phase:'checking_fields'};
    throw Error('Unexpected route');
  });
  const priorActions=inspection.actions('a','previous');
  const inspecting=inspection.create('b');
  const elsewhere=inspection.create('a');
  await settle();
  assert.match(status(inspecting).textContent,/Checking the fields on the saved form/);
  assert.equal(find(inspecting,node=>node.tag==='progress').value,2);
  assert.match(status(elsewhere).textContent,/A preview is open for another job/);
  assert.equal(button(elsewhere,'Stop preview').disabled,false);
  const currentActions=inspection.actions('b','current');
  const launches=[priorActions,currentActions].flatMap(root =>
    [button(root,'Preview saved page'),button(root,'Try autofill offline')]);
  assert(launches.every(node=>node.disabled));
  assert(find(currentActions,node=>node.tag==='legend' && node.textContent==='Autofill options'));
  assert(disclosureWith(currentActions,'PDFs to attach'));
  const stopPreview=button(inspecting,'Stop preview');
  await stopPreview.listeners.click();
  assert.equal(stopTask,'inspection');
  assert.match(status(elsewhere).textContent,/Stopping the preview for another job/);
  assert.equal(button(elsewhere,'Stop preview').disabled,true);
  assert.equal(stopPreview.disabled,true);
  assert.match(status(inspecting).textContent,/Stopping the preview/);
  await inspection.tick();
  assert.match(status(inspecting).textContent,/^Stopped\./);
  assert.equal(stopPreview.hidden,true);
  assert(launches.every(node=>!node.disabled));

  const mismatch = harness(async route => route.endsWith('/pending') ? { active: true, task_id: 'expected', job_id: 'a' } : { task_id: 'wrong', job_id: 'a', status: 'complete' });
  const refused = mismatch.create('a'); await settle();
  assert.match(status(refused).textContent, /does not match this job/);
  assert.doesNotMatch(status(refused).textContent, /Page copy saved/);
  const html = fs.readFileSync(path.join(__dirname, '../web/index.html'), 'utf8');
  assert(html.indexOf('/source-copy.js') < html.indexOf('/app.js') && html.includes('/source-copy.js'));
  console.log('Source-copy shared recovery, refresh race, unknown accounting, cancellation errors and result binding passed.');
})().catch(error => { console.error(error); process.exitCode = 1; });

(async () => {
  const record = (job, attempt) => ({
    job_id: job, task_id: attempt, attempt_id: attempt, status: 'complete',
    current_source: true, record_saved: true,
    result: { archive_written: true, needs_review: false, report: { recorded_resources: 2, requests: 3 } },
  });
  let running = true, stopped = false, busy = false, pendingBusy = true, pending = 0, releaseOld;
  const lookedUp = [];
  const h = harness(async (route, body) => {
    if (route.endsWith('/pending')) {
      pending++;
      assert.equal(body.include_last, false, 'The active check should bypass saved report reads');
      if (pendingBusy) {
        pendingBusy = false;
        throw Object.assign(Error('Workspace database busy.'), {httpStatus:503});
      }
      return running ? { active: true, job_id: 'b', task_id: 'run-b' }
        : { active: false, last: record('b', 'run-b') };
    }
    if (route.endsWith('/cancel')) {
      assert.equal(body.task_id, 'run-b');
      stopped = true;
      return {};
    }
    if (route.endsWith('/status')) {
      assert.equal(body.task_id, 'run-b');
      if (busy) {
        busy = false;
        throw Object.assign(Error('Saved report worker busy.'), {httpStatus:503});
      }
      if (running) return { job_id: 'b', task_id: 'run-b', status: 'running', phase: 'resources' };
      return { ...record('b', 'run-b'), status: 'cancelled' };
    }
    throw Error('Unexpected route');
  }, undefined, id => {
    lookedUp.push(id);
    if (lookedUp.length === 2) return new Promise(resolve => { releaseOld = resolve; });
    return record(id, 'record-a');
  });
  const disclosure = new Node('details');
  disclosure.open = false;
  const panel = h.create('a', disclosure);
  await settle();
  assert.equal(pending, 0, 'Closed rows should not start recovery');
  assert.deepEqual(lookedUp, []);
  function toggle(open) {
    disclosure.open = open;
    disclosure.listeners.toggle();
  }
  toggle(true);
  await settle();
  assert.equal(pending,1);
  await h.tick();
  assert.equal(pending,2);
  assert.deepEqual(lookedUp, ['a']);
  assert.match(status(panel).textContent, /Another job’s page copy is running.*Page copy saved/);
  assert(find(panel, node => node.textContent === 'Saved under application record record-a.'));
  assert.equal(disclosureWith(panel, 'Capture details').hidden, false);
  assert.equal(button(panel, 'Save another copy').disabled, true);
  await button(panel, 'Stop current copy').listeners.click();
  assert(stopped);
  running = false;
  busy = true;
  await h.tick();
  assert.equal(button(panel, 'Save another copy').disabled, true, 'A busy report worker keeps the accepted task under observation');
  await h.tick();
  assert.match(status(panel).textContent, /^Page copy saved/);
  assert.equal(button(panel, 'Save another copy').disabled, false);
  toggle(false);
  toggle(true);
  await settle();
  assert(releaseOld);
  toggle(false);
  releaseOld(record('b', 'unrelated'));
  await settle();
  assert.equal(disclosureWith(panel, 'Capture details').hidden, true);
  toggle(true);
  await settle();
  assert.deepEqual(lookedUp, ['a', 'a', 'a']);
  assert.match(status(panel).textContent, /^Page copy saved/);
  assert(find(panel, node => node.textContent === 'Saved under application record record-a.'));
  assert(!find(panel, node => node.textContent.includes('unrelated')));
  console.log('Selected job recovery, workspace Stop, report contention and closed-row cleanup passed.');
})().catch(error => { console.error(error); process.exitCode = 1; });

(async () => {
  const job = 'fictional-preparation';
  const copy = 'a'.repeat(32);
  const run = 'b'.repeat(32);
  const eligible = {job_id:job,task_id:copy,attempt_id:copy,status:'complete',
    record_saved:true,current_source:true,result:{archive_written:true,needs_review:true}};
  const prior = {job_id:job,task_id:run,attempt_id:run,status:'complete',kind:'recorded_preview',
    record_saved:true,result:{preview:{views:[],source_page:{attempt_id:copy},
      rehearsal:{scope:'saved_candidate_materials',halted:true}}}};
  let lookup = eligible, submitted, copyQueries = 0, starts = 0;
  const instance = harness(async (route, body) => {
    if (route === '/api/job-source/pending') return {active:false};
    if (route === '/api/job-source/preview-start') {
      submitted = body;
      starts++;
      return {task_id:run};
    }
    if (route === '/api/job-source/status' && body.task_id === run) return prior;
    throw Error('Unexpected preparation route');
  }, undefined, (id, completedCopy) => {
    assert.equal(id, job);
    if (!completedCopy) return prior;
    copyQueries++;
    return lookup;
  });
  const panel = instance.create(job, undefined, [{id:'cv-fixture',name:'Fictional CV.pdf',size:120}]);
  const preparation = disclosureWith(panel, 'Prepare application');
  await settle();
  assert.match(status(panel).textContent, /^Preparation needs review\./);
  assert.match(status(panel).className, /review-label/);
  assert.equal(copyQueries, 0, 'Completed-copy lookup waits until preparation opens');
  const original=disclosureWith(panel,'Record details');
  assert(original && !original.open);
  assert(find(original,node=>node.textContent===copy));
  assert(!find(original,node=>node.className==='review-label'),'Keep warnings visible');
  async function toggle(open) {
    preparation.open = open;
    await preparation.listeners.toggle();
  }
  await toggle(true);
  assert.equal(copyQueries, 1);
  assert.equal(starts, 0, 'Opening preparation is read-only');
  const sourceDetails = disclosureWith(preparation, 'Record details');
  assert(sourceDetails && !sourceDetails.open);
  assert(find(sourceDetails, node => node.tag === 'code' && node.textContent === copy));
  assert(find(preparation, node => node.textContent === 'The saved page has gaps that need review.'));
  button(preparation, 'Add PDF').listeners.click();
  const pdf = find(preparation, node => node.attributes['aria-label'] === 'Selected PDF');
  pdf.value = 'cv-fixture';
  pdf.listeners.change();
  await button(preparation, 'Prepare offline for review').listeners.click();
  assert.equal(starts, 1);
  assert.equal(submitted.id, job);
  assert.equal(submitted.rehearse, true);
  assert.equal(submitted.attempt_id, copy, 'Preparation uses the completed copy rather than the newest run');
  assert.deepEqual(JSON.parse(JSON.stringify(submitted.selected_documents)), [{document_id:'cv-fixture',role:'cv',purpose:''}]);
  await toggle(false);
  lookup = {...eligible,current_source:false};
  await toggle(true);
  assert(!button(preparation, 'Prepare offline for review'));
  assert(find(preparation, node => node.textContent === 'Save a new page copy to use the current application link.'));
  await toggle(false);
  lookup = null;
  await toggle(true);
  assert(!button(preparation, 'Prepare offline for review'));
  assert(find(preparation, node => node.textContent === 'Save the application page above to prepare this job.'));
  assert.equal(starts, 1);
  console.log('Selected-job preparation, source binding, stale copies and PDF selection passed.');
})().catch(error => { console.error(error); process.exitCode = 1; });
