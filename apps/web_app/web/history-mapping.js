/* Advisory history mapping. Only the existing reviewed-fill action touches a site. */
(() => {
 'use strict';
 const node=(tag,text,cls)=>{const el=document.createElement(tag);if(text)el.textContent=text;if(cls)el.className=cls;return el;};
 /**
  * Creates advisory history-mapping controls without filling a live website.
  * @param {object} result Captured form schema and session evidence.
  * @param {object[]} answers Current answer editors with selectors and input controls.
  * @param {object} profile Saved candidate profile.
  * @param {object} options Optional session expiry and invalidation callbacks.
  * @returns {HTMLDetailsElement|null} Review panel, or null when no eligible history or fields are available.
  */
 function control(result,answers,profile,options={}){
  let history;try{history=CandidateHistory.parse(profile?.career_history||'');}catch(_){return null;}
  const records=[...history.employment.map(row=>({...row,kind:'employment',label:[row.title,row.employer].filter(Boolean).join(' at ')})),...history.education.map(row=>({...row,kind:'education',label:[row.qualification,row.institution].filter(Boolean).join(' at ')}))].filter(row=>row.reviewed===true);
  const blocked=new Set(result.model_review_selectors||[]);
  const targets=new Map(answers.map(answer=>[answer.selector,answer]));
  if(targets.size!==answers.length)return null;
  const fields=(result.fields||[]).filter(field=>!field.sensitive&&!blocked.has(field.selector)&&targets.has(field.selector)&&(['text','text_area','month'].includes(field.field_type)||(field.field_type&&typeof field.field_type==='object'&&['number','select','radio'].some(key=>key in field.field_type))));
  if(!records.length||!fields.length)return null;
  const bySelector=new Map(fields.map(field=>[field.selector,field]));
  if(bySelector.size!==fields.length)return null;
  const box=node('details',null,'history-mapping'),summary=node('summary','Suggest answers from career history'),content=node('div',null,'history-mapping-content');
  box.append(summary,content);
  content.append(node('p','Use checked jobs and education records to answer blank fields. Review each suggestion before copying it.','footnote'));
  const all=node('button','Suggest history answers for blank fields'),cancel=node('button','Stop preparing answers','secondary-button'),status=node('p','','footnote');all.type=cancel.type='button';cancel.hidden=true;status.setAttribute('aria-live','polite');
  const specific=node('details'),specificContent=node('div',null,'history-mapping-content');specific.append(node('summary','Choose fields or a particular entry'),specificContent);
  let currentTask=null,pendingBaseline=null,reviewEpoch=0;
  const recordLabel=node('label','History entry'),entry=document.createElement('select');entry.setAttribute('aria-label','History entry');entry.append(new Option('Choose from saved history','auto'));entry.value='auto';
  for(const record of records)entry.append(new Option(`${record.kind==='employment'?'Employment':'Education'} · ${record.label}`,record.id));
  recordLabel.append(entry);specificContent.append(recordLabel);
  const scope=node('fieldset'),legend=node('legend','Fields for this entry');scope.append(legend);
  const choices=[];
  const sectionPicker=document.createElement('select'),sectionLabel=node('label','Form section');
  sectionPicker.setAttribute('aria-label','Form section');sectionPicker.append(new Option('Choose fields below',''));
  const sections=new Map(),sectionCounts=new Map(),labelCounts=new Map(),captions=new Map();
  const fieldLabel=field=>field.label?.trim()||'Unlabelled field';
  for(const field of fields){
   const section=field.context?.sections?.at(-1);
   if(section?.id&&!sections.has(section.id)){
    const name=section.label?.trim()||'Untitled section';
    sections.set(section.id,name);
    sectionCounts.set(name,(sectionCounts.get(name)||0)+1);
   }
   const label=fieldLabel(field);
   labelCounts.set(label,(labelCounts.get(label)||0)+1);
  }
  let sectionNumber=0;
  for(const [id,label] of sections){
   sectionNumber++;
   const name=sectionCounts.get(label)>1?`${label} · Section ${sectionNumber}`:label;
   sections.set(id,name);
   sectionPicker.append(new Option(name,id));
  }
  if(sections.size){sectionLabel.append(sectionPicker);scope.append(sectionLabel);}
  const captionCounts=new Map();
  for(const field of fields){
   const label=fieldLabel(field),section=sections.get(field.context?.sections?.at(-1)?.id);
   const caption=labelCounts.get(label)>1&&section?`${section} — ${label}`:label;
   captions.set(field.selector,caption);
   captionCounts.set(caption,(captionCounts.get(caption)||0)+1);
  }
  for(const [index,field] of fields.entries()){
   const caption=captions.get(field.selector);
   if(captionCounts.get(caption)>1)captions.set(field.selector,`${caption} · Field ${index+1}`);
   const label=node('label',null,'history-check'),check=document.createElement('input');
   check.type='checkbox';check.value=field.selector;
   label.append(check,document.createTextNode(captions.get(field.selector)));
   scope.append(label);choices.push(check);
  }
  sectionPicker.addEventListener('change',()=>{
   for(const check of choices)check.checked=!!sectionPicker.value&&bySelector.get(check.value).context?.sections?.at(-1)?.id===sectionPicker.value;
   changedSelection();
  });
  specificContent.append(scope);
  const generate=node('button','Suggest answers'),recover=node('button','Check pending suggestions'),output=node('div',null,'history-mapping-result');generate.type=recover.type='button';specificContent.append(generate);recover.className='secondary-button';const actions=node('div',null,'history-mapping-actions');actions.append(all,recover,cancel);content.append(actions,status,specific,output);
  let busy=false,retired=false;
  // Selectors and captions can be identical after a repeated row is rebuilt.
  // Compare the captured schema and actual editor nodes separately from edits.
  const formIdentity=()=>JSON.stringify([result.session_id,result.model_review_selectors||[],result.fields]);
  const originalForm=formIdentity();
  const editors=answers.map(({selector,input})=>({selector,input}));
  /** @returns {boolean} Whether this review still belongs to the displayed controls. */
  function currentForm(){
   if(retired||!box.isConnected)return false;
   if(originalForm===formIdentity()&&editors.length===answers.length&&editors.every(({selector,input},i)=>
    answers[i].selector===selector&&answers[i].input===input&&input.isConnected!==false))return true;
   retireReview();
   return false;
  }
  /** Keep edits visible but prevent applying advice to a replaced row. */
  function retireReview(){
   if(retired)return;
   retired=true;
   reviewEpoch++;
   output.replaceChildren();
   status.textContent='The form changed. Inspect the form again to review new suggestions. Your edits were kept.';
   lockControls(true);
   options.onInvalidated?.();
  }
  const snapshot=()=>new Map(answers.map(answer=>[answer.selector,answer.input.value]));
  const receiptKey='waypoint-history-advice';
  /**
   * @param {object} receipt Original task, session and digest.
   * @returns {boolean} Whether it belongs to this form.
   */
  function validReceipt(receipt){
   return typeof receipt?.task_id==='string'&&/^history-advice-b-[0-9a-f]{32}$/.test(receipt.task_id)
    &&receipt.session_id===result.session_id&&/^[0-9a-f]{64}$/.test(receipt.request_digest||'');
  }
  /**
   * @param {object} a Original receipt.
   * @param {object} b Candidate receipt.
   * @returns {boolean} Exact task and scope match.
   */
  function sameReceipt(a,b){return Boolean(a&&b&&a.task_id===b.task_id&&a.session_id===b.session_id&&a.request_digest===b.request_digest);}
  /** @returns {object|null} Saved receipt for this exact session, not history content. */
  function storedReceipt(){
   try{const receipt=JSON.parse(sessionStorage.getItem(receiptKey)||'null');return validReceipt(receipt)?{task_id:receipt.task_id,session_id:receipt.session_id,request_digest:receipt.request_digest}:null;}catch(_){return null;}
  }
  /**
   * @param {object} receipt Original request.
   * @returns {void} Saves only its small receipt when storage is available.
   */
  function rememberReceipt(receipt){
   currentTask=receipt;try{sessionStorage.setItem(receiptKey,JSON.stringify(receipt));}catch(_){}
  }
  /**
   * @param {object} receipt Original request.
   * @returns {void} Retires only this matching receipt.
   */
  function clearReceipt(receipt){
   if(sameReceipt(currentTask,receipt)){currentTask=null;pendingBaseline=null;cancel.hidden=true;}
   try{if(sameReceipt(storedReceipt(),receipt))sessionStorage.removeItem(receiptKey);}catch(_){}
  }
  /**
   * @param {string} entryId Chosen history entry.
   * @param {string[]} selectors Ordered selected fields.
   * @returns {Promise<string>} Compact admission digest.
   */
  async function requestDigest(entryId,selectors){
   const bytes=await crypto.subtle.digest('SHA-256',new TextEncoder().encode(JSON.stringify(['waypoint-history-advice-v1',result.session_id,entryId,selectors])));
   return Array.from(new Uint8Array(bytes),value=>value.toString(16).padStart(2,'0')).join('');
  }
  /**
   * @param {object} receipt Original task.
   * @returns {object} Exact status parameters; legacy ids remain readable.
   */
  function statusScope(receipt){return {task_id:receipt.task_id,...(receipt.request_digest===undefined?{}:{session_id:receipt.session_id,request_digest:receipt.request_digest})};}
  /**
   * @param {object} receipt Original task.
   * @param {object} response Reply.
   * @returns {void} Refuses a mismatched or incomplete result.
   */
  function validateReply(receipt,response){
   if(receipt.request_digest!==undefined&&!sameReceipt(receipt,response))throw Error('History advice reply did not match the original request');
   if(!['running','complete','failed'].includes(response?.status))throw Error('History advice status is incomplete');
   if(response.status==='complete'&&(!Array.isArray(response.advice?.proposals)
     ||new Set(response.advice.proposals.map(item=>item?.selector)).size!==response.advice.proposals.length
     ||response.advice.proposals.some(item=>!bySelector.has(item?.selector)
       ||(typeof item.value?.text==='string')===(typeof item.value?.date==='string')
       ||typeof item.label!=='string'||typeof item.entry_id!=='string'||typeof item.component!=='string'||![item.source_sha256,item.review_sha256].every(hash=>typeof hash==='string'&&/^[0-9a-f]{64}$/.test(hash)))))throw Error('History advice proposals are incomplete');
  }
  /**
   * @param {object} proposal Suggested value and source.
   * @returns {string} Exact reviewed proposal identity.
   */
  function proposalIdentity(proposal){
   return JSON.stringify([proposal?.selector,proposal?.label??null,proposal?.entry_label??null,typeof proposal?.value?.text==='string'?['text',proposal.value.text]:['date',proposal?.value?.date],proposal?.entry_id??null,proposal?.component??null,proposal?.source_sha256??null,proposal?.review_sha256??null]);
  }
  /** @returns {Map} Conservative editor snapshot for a recovered request. */
  function recoveryBaseline(){const baseline=snapshot();for(const [selector,value] of baseline)if(value)baseline.set(selector,Symbol('review-existing-answer'));return baseline;}
  /**
   * @param {object} receipt Original request.
   * @param {Map} baseline Editor values before admission.
   * @returns {Promise<void>} Collects bounded exact status.
   */
  async function follow(receipt,baseline){
   let response;currentTask=receipt;pendingBaseline=baseline;cancel.hidden=false;cancel.disabled=false;
   const epoch=++reviewEpoch,owns=()=>box.isConnected&&epoch===reviewEpoch&&sameReceipt(currentTask,receipt);
   const deadline=performance.now()+600000;
   for(let count=0;count<600&&performance.now()<deadline;count++){
    if(!owns())return;
    try{response=await api('/api/form/history-advice-status',statusScope(receipt));}
    catch(error){if(owns()&&error.httpStatus===400&&error.message==='Local advice not found')clearReceipt(receipt);throw error;}
    if(!owns())return;
    validateReply(receipt,response);
    if(Number.isSafeInteger(response.expires_in_seconds))options.onExpiry?.(response.expires_in_seconds);
    const progress=response.progress;
    status.textContent=response.cancel_requested?'Stopping the current model request…':progress&&Number.isSafeInteger(progress.processed_fields)?`${progress.processed_fields} of ${progress.total_fields} questions processed · ${progress.proposed_fields} suggestions`:'Preparing history answers locally…';
    if(response.status!=='running')break;
    const remaining=deadline-performance.now();if(remaining<=0)break;
    await new Promise(resolve=>setTimeout(resolve,Math.min(1000,remaining)));
   }
   if(!owns())return;
   if(!response||response.status==='running')throw Error('Suggestions are still running. Check the pending result later.');
   clearReceipt(receipt);status.textContent='';
   if(!currentForm())return;
   if(response.status==='failed'&&response.inspect_again===true){retireReview();return;}
   if(response.status!=='complete')throw Error(response.error||'History suggestions need manual review');
   const advice=response.advice;
   const totalProposed=advice.proposals.length;
   output.replaceChildren(node('p',advice.mode==='form'?`${advice.cancelled?'Stopped after preparing':'Prepared'} ${totalProposed} history ${totalProposed===1?'suggestion':'suggestions'}. Check each answer against its source.`:`Review suggestions for ${advice.entry_label}. Check that this is the right entry and that every answer is correct.`, 'review-label'));
   const errors=[...new Set((Array.isArray(advice.issues)?advice.issues:[]).map(issue=>typeof issue?.error==='string'?issue.error.slice(0,240):'').filter(Boolean))].slice(0,3);
   if(errors.length){const details=node('details');details.open=!(advice.proposals||[]).length;details.append(node('summary','Why some answers need review'));for(const error of errors)details.append(node('p',error,'footnote'));output.append(details);}
   const list=node('div',null,'history-proposals');output.append(list);
   if(advice.selection){
    const names={current:'Confirmed current entry',latest_completed:'Most recent completed entry',only_entry:'Only checked entry in this category'};
    const rank=advice.selection.completed_rank;
    const label=Number.isSafeInteger(rank)&&rank>1?`Completed entry ${rank} among checked records, newest first`:names[advice.selection.basis]||'Suggested entry';
    output.append(node('p',`${label} · ${advice.selection.evidence}`,'footnote'));
   }
   const proposals=[];
   for(const proposal of advice.proposals||[]){
    const target=targets.get(proposal.selector),value=proposal.value?.text??proposal.value?.date;
    if(!target||typeof value!=='string')continue;
    const row=node('label',null,'history-proposal'),check=document.createElement('input');check.type='checkbox';
    const changed=target.input.value!==baseline.get(proposal.selector);
    check.disabled=changed;check.checked=false;
    row.append(check,node('span',captions.get(proposal.selector),'history-proposal-label'),node('strong',value,'history-proposal-value'));
    if(advice.mode==='form'&&typeof proposal.entry_label==='string')row.append(node('small',proposal.entry_label,'history-proposal-source'));
    if(changed)row.append(node('span','Your edited answer was kept.','review-label'));
    list.append(row);proposals.push({target,check,value,source:typeof proposal.entry_id==='string'&&typeof proposal.component==='string'&&typeof proposal.source_sha256==='string'?{entry_id:proposal.entry_id,component:proposal.component,source_sha256:proposal.source_sha256,review_sha256:proposal.review_sha256}:null,baseline:baseline.get(proposal.selector),identity:proposalIdentity(proposal)});
   }
   const selectAll=document.createElement('input');
   selectAll.type='checkbox';
   const count=node('span','','history-selection-count');
   count.setAttribute('aria-live','polite');
   const selection=node('div',null,'history-selection');
   if(proposals.length>1){
    const label=node('label',null,'history-check');
    label.append(selectAll,document.createTextNode('Select all shown suggestions'));
    selection.append(label);
   }
   selection.append(count);
   if(proposals.length)output.append(selection);
   if(advice.manual_review?.length){const details=node('details'),labels={not_history:'Use another answer source',wrong_subject:"Another person's information",record_selection_ambiguous:'Choose a history entry',record_role_unavailable:'No checked history entry matches the requested role',saved_value_or_type_unavailable:'The saved detail does not fit this field',ambiguous:'Choose the intended history detail',not_supported:'This question needs another answer source',cancelled:'Not checked before stopping',time_budget:'Not checked within this run',model_call_budget:'Not checked within this run',model_batch_failed:'The local model could not classify this question',answer_check_failed:'The answer check did not finish',answer_check_wrong_period:'The saved entry does not match the requested period',answer_check_wrong_granularity:'The saved detail does not match the requested detail',answer_check_does_not_answer:'The saved detail does not answer this question',answer_check_uncertain:'Check which saved detail fits'};details.append(node('summary',`${advice.manual_review.length} ${advice.manual_review.length===1?'question needs':'questions need'} separate review`));for(const item of advice.manual_review)details.append(node('p',`${captions.get(item.selector)||item.label||'Question'} — ${labels[item.reason]||'Review this question separately'}`,'footnote'));output.append(details);}
   const apply=node('button','Use selected suggestions');
   apply.type='button';
   let checking=false;
   const chosen=()=>proposals.filter(item=>item.check.checked&&!item.check.disabled);
   const refresh=()=>{
    const available=proposals.filter(item=>!item.check.disabled).length;
    const total=chosen().length;
    selectAll.disabled=!available;
    selectAll.checked=available>0&&total===available;
    selectAll.indeterminate=total>0&&total<available;
    count.textContent=available?total+' of '+available+' selected':'No suggestions left to copy';
    apply.disabled=checking||epoch!==reviewEpoch||!total;
   };
   selectAll.addEventListener('change',()=>{
    for(const item of proposals)if(!item.check.disabled)item.check.checked=selectAll.checked;
    refresh();
   });
   for(const item of proposals)item.check.addEventListener('change',refresh);
   refresh();
   apply.addEventListener('click',async()=>{
    if(checking||epoch!==reviewEpoch||!currentForm())return;
    const selected=chosen();
    if(!selected.length)return;
    checking=true;
    refresh();
    try{
     const fresh=await api('/api/form/history-advice-status',statusScope(receipt));
     if(epoch!==reviewEpoch||!currentForm())return;
     validateReply(receipt,fresh);
     if(fresh.status==='failed'){
      if(fresh.inspect_again===true){retireReview();return;}
      // A settled failure permanently retires the receipt, even if the user
      // restores the earlier profile. Keep all existing editor values intact.
      reviewEpoch++;
      output.replaceChildren();
      status.textContent=fresh.error||'The form or career history changed. Inspect the form again.';
      return;
     }
     if(fresh.status!=='complete')throw Error('History suggestions are still being checked.');
     const current=chosen();
     if(current.length!==selected.length||selected.some((item,i)=>item!==current[i])){
      throw Error('Your selection changed. Review it and try again. No answers were copied.');
     }
     const currentIdentities=new Set(fresh.advice.proposals.map(proposalIdentity));
     if(selected.some(item=>!currentIdentities.has(item.identity)))throw Error('A reviewed history suggestion changed. Your answers were kept; request new suggestions.');
     // Check every editor before making any changes, preserving edits atomically.
     if(selected.some(item=>item.target.input.value!==item.baseline))throw Error('An answer changed since this proposal. Your edits were kept; request new suggestions.');
     if(selected.some(item=>item.target.input.tagName==='SELECT'&&![...item.target.input.options].some(option=>option.value===item.value)))throw Error('A proposed option is no longer available. Your answers were kept; inspect again.');
     for(const item of selected){delete item.target.input._draftId;delete item.target.input._letterDraftId;item.target.input._updateLetterLink?.();item.target.input.value=item.value;item.target.input.dispatchEvent(new Event('input',{bubbles:true}));if(item.source)linkFormHistorySource(item.target.input,item.source,item.value);item.check.disabled=true;}
     notify('History answers copied for review. Editing an answer removes its saved-source link.');
    }catch(error){notify(error.message);}finally{checking=false;refresh();}
   });
   output.append(apply,node('p','This only updates your review. Choose “Fill reviewed fields” to enter the answers on the form.','footnote'));
  }
  /** @param {boolean} locked Whether the panel is busy or needs a fresh inspection. */
  function lockControls(locked){
   all.disabled=generate.disabled=recover.disabled=entry.disabled=sectionPicker.disabled=locked;
   for(const check of choices)check.disabled=locked;
  }
  /**
   * Runs one advisory history action at a time and restores controls after completion.
   * @param {Function} action Asynchronous action for the current mapping panel.
   * @returns {Promise<void>} Settles after result or error rendering; overlapping calls are ignored.
   */
  async function run(action){
   if(busy||!currentForm())return;
   busy=true;lockControls(true);
   try{await action();}
   catch(error){output.replaceChildren(node('p',error.message,'review-label'));}
   finally{busy=false;lockControls(retired);}
  }
  /**
   * @param {string} entryId Chosen history entry.
   * @param {string[]} selectors Ordered fields.
   * @returns {Promise<void>} Starts or reconnects exact work.
   */
  async function admit(entryId,selectors){
   const prior=currentTask||storedReceipt();
   if(prior){await follow(prior,pendingBaseline||recoveryBaseline());return;}
   const baseline=snapshot(),requestId=newDraftRequestId(),digest=await requestDigest(entryId,selectors);
   if(!currentForm())return;
   const receipt={task_id:'history-advice-'+requestId,session_id:result.session_id,request_digest:digest};
   rememberReceipt(receipt);pendingBaseline=baseline;reviewEpoch++;
   output.replaceChildren();status.textContent='Preparing history answers locally…';
   try{
    const started=await api('/api/form/history-advice-start',{session_id:receipt.session_id,entry_id:entryId,selectors,request_id:requestId,request_digest:digest});
    if(sameReceipt(receipt,started)&&box.isConnected&&Number.isSafeInteger(started.expires_in_seconds))options.onExpiry?.(started.expires_in_seconds);
   }catch(error){
    if(error.httpStatus>=400&&error.httpStatus<500&&error.httpStatus!==408){clearReceipt(receipt);throw error;}
   }
   await follow(receipt,baseline);
  }
  cancel.addEventListener('click',async()=>{
   const receipt=currentTask;if(!receipt)return;cancel.disabled=true;
   try{
    const reply=await api('/api/form/history-advice-cancel',{...statusScope(receipt),session_id:result.session_id});
    if(!box.isConnected||!sameReceipt(currentTask,receipt))return;
    if(receipt.request_digest!==undefined&&!sameReceipt(receipt,reply))throw Error('History advice cancellation did not match the original request');
    if(reply.cancel_requested!==true)throw Error('History advice cancellation was not acknowledged');
    status.textContent='Stopping the current model request…';
   }catch(error){notify(error.message);cancel.disabled=false;}
  });
  all.addEventListener('click',()=>run(async()=>{
   const selectors=fields.filter(field=>{const target=targets.get(field.selector);return typeof target.input.value==='string'&&!target.input.value.trim();}).map(field=>field.selector);
   if(!selectors.length&&!currentTask&&!storedReceipt())throw Error('No blank history-compatible fields are available. Choose specific fields to review an existing answer.');
   await admit('all',selectors);
  }));
  const changedSelection=()=>{reviewEpoch++;output.replaceChildren();};
  entry.addEventListener('change',changedSelection);for(const check of choices)check.addEventListener('change',changedSelection);
  generate.addEventListener('click',()=>run(async()=>{
   const selectors=choices.filter(check=>check.checked).map(check=>check.value);
   if((!entry.value||!selectors.length||selectors.length>20)&&!currentTask&&!storedReceipt())throw Error('Choose a history option and from one to twenty fields in one section.');
   await admit(entry.value,selectors);
  }));
  recover.addEventListener('click',()=>run(async()=>{
   const prior=currentTask||storedReceipt();
   if(prior){await follow(prior,pendingBaseline||recoveryBaseline());return;}
   const pending=await api('/api/form/history-advice-pending',{});
   if(!pending.active)throw Error('No history suggestions are awaiting collection.');
   if(pending.binding?.session_id!==result.session_id)throw Error('The pending suggestions belong to another review session.');
   const {entry_id,selectors,request_digest}=pending.binding;
   if(typeof entry_id!=='string'||!Array.isArray(selectors)||!selectors.every(selector=>typeof selector==='string')||typeof pending.task_id!=='string')throw Error('The pending history request is incomplete.');
   const receipt={task_id:pending.task_id,session_id:result.session_id,...(request_digest===undefined?{}:{request_digest})};
   if(receipt.task_id.startsWith('history-advice-')&&(!validReceipt(receipt)||await requestDigest(entry_id,selectors)!==request_digest))throw Error('The pending history request was not verified.');
   if(!box.isConnected)return;
   entry.value=entry_id==='all'?'auto':entry_id;
   for(const check of choices)check.checked=selectors.includes(check.value);
   if(validReceipt(receipt))rememberReceipt(receipt);
   await follow(receipt,recoveryBaseline());
  }));
  return box;
 }
 globalThis.HistoryMapping=Object.freeze({control});
})();
