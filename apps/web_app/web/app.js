const fragment = location.hash.slice(1);
const launchToken = /^[0-9a-f]{64}$/.test(fragment);
const token = launchToken ? fragment : (sessionStorage.getItem('waypoint-token') || '');
if (launchToken) { sessionStorage.setItem('waypoint-token', token); history.replaceState(null, '', '/'); }
let state = {jobs:[], facts:[], reviews:[], documents:[], profile:{}};
let rankedRecovery = false;
let openScopedSavedJob = null;
const rankedBatchRestorers = [];
let jobObservationSnapshotAt = Date.now();
let stateRefreshIssued = 0, stateRefreshApplied = 0;
const rankedRefreshPending = new Set();
let profileLoaded = false;
let profileSummarySequence = 0;
let qualificationSequence = 0;
let profileEditRevision = null;
let profileEditBaseline = null;
const activeJobKey = 'waypoint-active-job';
let activeJobId = (() => {
  try {
    const saved = sessionStorage.getItem(activeJobKey);
    return saved && saved.length <= 200 ? saved : null;
  } catch (_) { return null; }
})();
const listingDescriptions = new WeakMap();
const listingComparisons = new WeakMap();
let renderedJobPage = null;
let applicationJobRow;
let applicationJobShortlisting;
let documentJobCheckGeneration = 0;
let jobPage = 0;
const jobsPerPage = 100;
const JOB_SELECTION_LIMIT = 10000;
const FIT_BATCH_LIMIT = 100;
const FIT_SORT_LIMIT = 2000;
let reviewedOrder=null,reviewedOrderGeneration=0,attentionSnapshot=false;
let duplicateBatch=null;
const duplicateSearchKey='waypoint-duplicate-search';
let duplicateSearchFollowing=false;

/** @returns {object|null} The saved job and exact search page, or a legacy job-only receipt. */
function savedDuplicateSearchReceipt() {
  try {
    const saved=JSON.parse(sessionStorage.getItem(duplicateSearchKey)||'null');
    if([saved?.job,saved?.task].every(value=>typeof value==='string'&&value.trim())) {
      const hasScope=saved.after===null||typeof saved.after==='string';
      if((hasScope&&typeof saved.allJobs==='boolean') || (!saved.task.startsWith('duplicate-search-')&&saved.after===undefined&&saved.allJobs===undefined))return saved;
    }
  }catch(_){}
  sessionStorage.removeItem(duplicateSearchKey);
  return null;
}

/** @param {object} receipt Original saved search. @returns {object} Its HTTP status or cancellation scope. */
function duplicateSearchStatusScope(receipt) {
  return {task_id:receipt.task,job_id:receipt.job,...(receipt.after===undefined?{}:{after:receipt.after,all_jobs:receipt.allJobs})};
}

/** @param {object} receipt Original saved search. @returns {boolean} Whether its exact receipt was retired. */
function clearDuplicateSearchReceipt(receipt) {
  const saved=savedDuplicateSearchReceipt();
  if(saved?.task===receipt.task&&saved.job===receipt.job&&saved.after===receipt.after&&saved.allJobs===receipt.allJobs){
    sessionStorage.removeItem(duplicateSearchKey);
    return true;
  }
  return false;
}

/**
 * Follows one exact duplicate search with a bounded status window.
 * @param {string} job Saved job ID chosen by the user.
 * @param {{after: string|null, allJobs: boolean}} requested Normalized new search scope.
 * @param {() => boolean} shouldStop Whether the batch requested cancellation.
 * @param {() => boolean} stillActive Whether the caller still owns the destination.
 * @returns {Promise<object|null>} Valid saved terminal result, or null if the destination closes.
 * @throws {Error} A malformed or uncertain status preserves the original receipt.
 */
async function collectDuplicateSearch(job,requested,shouldStop,stillActive) {
  if(duplicateSearchFollowing)throw new Error('A duplicate search is already being followed.');
  duplicateSearchFollowing=true;
  let receipt=savedDuplicateSearchReceipt(),startError;
  try {
    if(!receipt) {
      const active=await api('/api/duplicates/search-pending',{});
      if(active?.active===true) {
        if(typeof active.job_id!=='string'||!active.job_id.trim()||typeof active.task_id!=='string'||!active.task_id.trim())throw new Error('The pending duplicate search identity was unavailable.');
        receipt={job:active.job_id,task:active.task_id};
        if((active.page_after===null||typeof active.page_after==='string')&&typeof active.all_jobs==='boolean') {
          receipt.after=active.page_after;receipt.allJobs=active.all_jobs;
        }else if(active.task_id.startsWith('duplicate-search-'))throw new Error('The pending duplicate search page was unavailable.');
        sessionStorage.setItem(duplicateSearchKey,JSON.stringify(receipt));
      }else if(active?.active!==false)throw new Error('The pending duplicate search status was unavailable.');
    }
    if(receipt&&receipt.job!==job)throw new Error('Resume the pending duplicate search for the other job first.');
    if(!stillActive())return null;
    if(!receipt&&shouldStop())return null;
    if(!receipt) {
      const requestId=newDraftRequestId();
      receipt={job,task:`duplicate-search-${requestId}`,after:requested.after,allJobs:requested.allJobs};
      sessionStorage.setItem(duplicateSearchKey,JSON.stringify(receipt));
      try {
        const started=await api('/api/duplicates/search-start',{id:job,after:receipt.after,all_jobs:receipt.allJobs,request_id:requestId});
        if(started?.task_id!==receipt.task)throw new Error('The duplicate search start reply did not match its request.');
      }catch(error) {
        if(error.httpStatus>=400&&error.httpStatus<500&&error.httpStatus!==408){clearDuplicateSearchReceipt(receipt);throw error;}
        startError=error;
      }
    }
    const scope=duplicateSearchStatusScope(receipt);
    if(shouldStop())await api('/api/duplicates/search-cancel',scope);
    const deadline=performance.now()+240000;
    for(let attempt=0;attempt<240&&stillActive();attempt++){
      const remaining=deadline-performance.now();
      if(remaining<=0)break;
      await new Promise(resolve=>setTimeout(resolve,Math.min(1000,remaining)));
      if(!stillActive())return null;
      if(performance.now()>=deadline)break;
      let result;
      try{result=await api('/api/duplicates/search-status',scope);}
      catch(error){
        if(error.httpStatus===400&&['Duplicate search not found','Duplicate search belongs to a different job or page'].includes(error.message)){
          clearDuplicateSearchReceipt(receipt);
          if(error.message==='Duplicate search not found')throw startError||error;
        }
        throw error;
      }
      if(!stillActive())return null;
      if(result?.job_id!==receipt.job||typeof result.all_jobs!=='boolean'
        || !(result.page_after===null||typeof result.page_after==='string')
        || (receipt.after!==undefined&&(result.page_after!==receipt.after||result.all_jobs!==receipt.allJobs))
        || !['running','complete','failed'].includes(result.status)
        || (result.status==='complete' && (result.saved!==true
          || ![result.total_candidates,result.examined,result.unexamined,result.added].every(value=>Number.isSafeInteger(value)&&value>=0)
          || result.examined>result.total_candidates||result.unexamined>result.total_candidates||result.added>result.examined
          || !(result.next_cursor===null||typeof result.next_cursor==='string')
          || typeof result.truncated!=='boolean'))) {
        throw new Error('The duplicate search status was incomplete or did not match the original job and page.');
      }
      if(result.status==='running')continue;
      if(!clearDuplicateSearchReceipt(receipt))return null;
      if(result.status!=='complete')throw new Error(result.error||'Duplicate search failed');
      return result;
    }
    if(stillActive())throw new Error('The duplicate search is still running. Retry to check the original page.');
    return null;
  }finally{duplicateSearchFollowing=false;}
}

/** @param {string} jobId Job whose current grouped scan should stop. */
async function stopDuplicateBatch(jobId) {
  if(!duplicateBatch||duplicateBatch.job!==jobId)return;
  duplicateBatch.stop=true;
  notify('The duplicate scan will stop after the current model batch.');
  try{
    const pending=savedDuplicateSearchReceipt();
    if(pending?.job===jobId)await api('/api/duplicates/search-cancel',duplicateSearchStatusScope(pending));
  }catch(error){notify(`Stop request could not be confirmed: ${error.message}. The current group may continue.`);}
}
const { show: setWorkspaceView, focusRegion: focusWorkspaceRegion } = window.WaypointWorkspaceNavigation.install(window);
/**
 * Restores the selection saved in the current tab.
 * @param {Storage} storage Session storage for that tab.
 * @returns {Set<string>} Job IDs in selection order, or an empty set if unavailable or invalid.
 */
function loadJobSelection(storage) {
  try {
    const ids = JSON.parse(storage.getItem('waypoint-selected-jobs') || '[]');
    return new Set(Array.isArray(ids) && ids.length <= JOB_SELECTION_LIMIT
      && ids.every(id => typeof id === 'string' && id.length > 0 && id.length <= 200) ? ids : []);
  } catch (_) { return new Set(); }
}

/**
 * Stores the selected job IDs in the current tab in selection order.
 * @param {Storage} storage Session storage for that tab.
 * @param {Set<string>} selection Current selection, up to the shared limit.
 * @returns {boolean} True when the new selection was saved.
 */
function saveJobSelection(storage, selection) {
  if (selection.size > JOB_SELECTION_LIMIT) return false;
  try {
    storage.setItem('waypoint-selected-jobs', JSON.stringify([...selection]));
    return true;
  } catch (_) { return false; }
}
/**
 * Detects saved availability states requiring review.
 * @param {object} row Workspace job row.
 * @returns {boolean} True for closed or unknown Jobicy status.
 */
function jobNeedsAvailabilityReview(row) { const status = row?.jobicy_status?.status; return status === 'closed' || status === 'unknown'; }
/**
 * Checks whether a job is not archived or awaiting availability review.
 * @param {object} row Workspace job row.
 * @returns {boolean} Whether the row remains eligible for active workspace processing.
 */
function activeWorkspaceJob(row) { return row?.archived !== true && !jobNeedsAvailabilityReview(row); }

/** Returns whether a saved job can enter application preparation. */
function canSelectJobForReview(row) {
  const stage = row?.job?.state;
  return (stage === 'shortlisted' || stage === 'prepared') && activeWorkspaceJob(row);
}

/**
 * Resolve selected review jobs in the order of the complete workspace rows.
 * @param {Set<string>} selection Current review selection.
 * @param {object[]} rows Complete workspace snapshot, including archived jobs.
 * @returns {string[]} Selected IDs that can still enter preparation.
 */
function selectedReviewJobIds(selection, rows) {
  const ids = [];
  if (!selection.size) return ids;
  const remaining = new Set(selection);
  for (const row of rows) {
    const id = row?.job?.id;
    if (!remaining.has(id) || !canSelectJobForReview(row)) continue;
    ids.push(id);
    remaining.delete(id);
    if (!remaining.size) break;
  }
  return ids;
}

/**
 * Removes selections absent from the authoritative list of active discovered jobs.
 * @param {Set<string>} selection Selection to update in place, preserving its order.
 * @param {object[]} rows Complete workspace snapshot, including archived jobs.
 */
function reconcileJobSelection(selection, rows) {
  if (!selection.size) return;
  const stale = new Set(selection);
  for (const row of rows) {
    const id = row?.job?.id;
    if (typeof id !== 'string' || !stale.has(id) || row.job.state !== 'discovered' || !activeWorkspaceJob(row)) continue;
    stale.delete(id);
    if (!stale.size) return;
  }
  for (const id of stale) selection.delete(id);
}
const manualBrowser = document.querySelector('#manual-browser');
manualBrowser.addEventListener('change', () => {
  document.querySelector('#manual-browser-status').textContent = manualBrowser.checked ? 'Visible mode on' : '';
});
const selectedJobs = loadJobSelection(sessionStorage);
let selectionReconciled=false;
const draftPriorities = new Map();
const reviewSelectedJobs = new Set();
let reviewQueue = (() => {
  try {
    const ids = JSON.parse(sessionStorage.getItem('waypoint-review-queue') || '[]');
    return Array.isArray(ids) && ids.length <= 20
      && ids.every(id => typeof id === 'string' && id.trim() && id.length <= 200)
      && new Set(ids).size === ids.length ? ids : [];
  } catch (_) { return []; }
})();
let reviewQueueRead = null;
let reviewQueueSaved = true;
let reviewQueueBusy = Boolean(pendingFormInspection());
let activeReviewSession = null, reviewSessionChecked = false;
const applicationChecks = new Map();
let checkingJobicy = false;
let applicationCheckFollowing = false;
const selectedCandidates = new Map();
let candidateSelectionReady=false,candidateSelectionCanSave=false,candidateSelectionRevision=0,candidateSelectionSaved=0,candidateSelectionVersion=0,candidateSelectionSaving=false,lastRenderedWebBatch=null;
let candidateBatch=null;
let candidateBatchRunning=false;
let shortlisting = false;
const shortlistRequests = new Set();
const jobVisibilityRequests = new Set();
let fitRenderGeneration = 0;
let fitObserver = null;
const fitBadges = new Map();
let fitBatch = null;
let fitBatchRunning = false;
let autoFitRunning = false;
let autoFitPaused = false;
let autoFitRescan = false;
let autoFitRankedEnabled = false;
const autoFitAttempted = new Set();
let autoFitBasis = '';
const message = document.querySelector('#message'); let timer;
/**
 * Displays a transient workspace notification, replacing the prior hide timer.
 * @param {string} text Notification text.
 * @returns {void}
 */
function notify(text) { message.textContent=text; message.classList.add('visible'); clearTimeout(timer); timer=setTimeout(()=>message.classList.remove('visible'),5000); }
/**
 * Calls a local workspace JSON endpoint with the current session token.
 * @param {string} path Workspace route.
 * @param {object} body Optional truthy JSON body; its presence selects POST.
 * @returns {Promise<object>} Parsed successful JSON response.
 * @throws {Error} HTTP or decoding failure; HTTP failures retain status and optional response code.
 */
async function api(path, body) {
  const options = {headers: {'X-Workspace-Token': token}};
  if (body) {
    options.method = 'POST';
    options.headers['Content-Type'] = 'application/json';
    options.body = JSON.stringify(body);
  }
  const response = await fetch(path, options);
  const data = await response.json().catch(error => {
    if (response.ok) throw error;
    return null;
  });
  if (!response.ok) {
    const error = new Error(data?.error || 'Request failed');
    error.httpStatus = response.status;
    if (typeof data?.code === 'string') error.code = data.code;
    throw error;
  }
  return data;
}
/**
 * Start a public check, reusing its generated local ID after an interrupted reply.
 * @param {function(object): Promise<object>} send Submit the request and return its admission.
 * @param {object} listing Saved listing identity required by the endpoint.
 * @returns {Promise<object>} The admitted task ID and any provider-specific metadata.
 * @throws {Error} An HTTP refusal, or a second interrupted reply.
 */
async function startPublicCheck(send, listing) {
  const requestId = Array.from(crypto.getRandomValues(new Uint8Array(16)), byte => byte.toString(16).padStart(2, '0')).join('');
  const request = {...listing, request_id: requestId};
  try { return await send(request); }
  catch (error) {
    if (error.httpStatus) throw error;
    return send(request);
  }
}
/**
 * Read the same task while it is running or its local reads are interrupted.
 * @param {function(): Promise<object>} poll Read the admitted task's current status.
 * @param {boolean} [delayFirst=false] Wait 750 ms before the first read.
 * @returns {Promise<object|null>} The terminal result, or null after 60 reads.
 * @throws {Error} A definitive HTTP refusal other than a temporary 503.
 */
async function waitForPublicCheck(poll, delayFirst = false) {
  for (let attempt = 0; attempt < 60; attempt++) {
    if (attempt || delayFirst) await new Promise(resolve => setTimeout(resolve, 750));
    try {
      const result = await poll();
      if (result.status !== 'running') return result;
    } catch (error) {
      if (error.httpStatus && error.httpStatus !== 503) throw error;
    }
  }
  return null;
}
/** @returns {object|null} Standalone receipt, retaining the original route choices. */
function pendingApplicationCheck() {
  try {
    const pending=JSON.parse(sessionStorage.getItem('waypoint-application-check')||'null');
    if(typeof pending?.task==='string'&&pending.task&&typeof pending.job==='string'&&pending.job){
      if(pending.queued!==true&&(!pending.task.startsWith('application-check-')||applicationCheckHasScope(pending)))return pending;
    }
  }catch(_){}
  return null;
}

/** @param {object} receipt Check receipt. @returns {boolean} Whether all route choices are known. */
function applicationCheckHasScope(receipt) {
  return [receipt?.sourceRoute,receipt?.allowExternal,receipt?.queued].every(value=>typeof value==='boolean');
}

/** @param {object} receipt Original check. @returns {object} Its exact status request. */
function applicationCheckStatusScope(receipt) {
  return {task_id:receipt.task,job_id:receipt.job,...(applicationCheckHasScope(receipt)?{
    source_application:receipt.sourceRoute,allow_external:receipt.allowExternal,queued:receipt.queued
  }:{})};
}

/** @param {object} active Pending server reply. @returns {object|null} Its original receipt. */
function applicationCheckPendingReceipt(active) {
  if(active?.task_id===null)return null;
  if(typeof active?.task_id!=='string'||!active.task_id||typeof active.job_id!=='string'||!active.job_id)throw new Error('Application check pending status is incomplete');
  const receipt={task:active.task_id,job:active.job_id};
  if([active.source_route,active.allow_external,active.queued].every(value=>typeof value==='boolean')){
    Object.assign(receipt,{sourceRoute:active.source_route,allowExternal:active.allow_external,queued:active.queued});
  }else if(receipt.task.startsWith('application-check-'))throw new Error('Application check pending status is incomplete');
  return receipt;
}

/** @param {object} first Original receipt. @param {object} second Current receipt. @returns {boolean} Exact match. */
function sameApplicationCheckReceipt(first,second) {
  return Boolean(first&&second&&['task','job','sourceRoute','allowExternal','queued'].every(key=>first[key]===second[key]));
}

/** @param {object} receipt Original standalone receipt. @returns {boolean} Whether it was retired. */
function clearApplicationCheck(receipt) {
  if(!sameApplicationCheckReceipt(receipt,pendingApplicationCheck()))return false;
  sessionStorage.removeItem('waypoint-application-check');return true;
}

/** @param {string} job Saved job. @param {object} choices Original route preferences. @returns {object} Preallocated receipt. */
function newApplicationCheckReceipt(job,{sourceRoute=false,allowExternal=false,queued=false}={}) {
  return {task:'application-check-'+newDraftRequestId(),job,sourceRoute,allowExternal,queued};
}

/** @param {object} receipt Preallocated receipt. @returns {Promise<void>} Verifies the matching acknowledgement. */
async function admitApplicationCheck(receipt) {
  const started=await api('/api/application-check/start',{id:receipt.job,source_application:receipt.sourceRoute,
    allow_external:receipt.allowExternal,queued:receipt.queued,request_id:receipt.task.slice('application-check-'.length)});
  if(started?.task_id!==receipt.task)throw new Error('Application check start reply did not match its request');
}

/**
 * Follows one original application-check receipt within a bounded read window.
 * @param {object} receipt Original saved task and scope.
 * @param {() => boolean} stillActive Whether its caller still owns the destination.
 * @returns {Promise<object|null>} Validated terminal result or null when the caller closes.
 * @throws {Error} Uncertain or mismatched status leaves the caller's receipt available.
 */
async function collectApplicationCheck(receipt,stillActive=()=>true) {
  const deadline=performance.now()+240000;
  for(let attempt=0;attempt<240&&stillActive();attempt++){
    const remaining=deadline-performance.now();if(remaining<=0)break;
    await new Promise(resolve=>setTimeout(resolve,Math.min(1000,remaining)));
    if(!stillActive())return null;
    if(performance.now()>=deadline)break;
    const result=await api('/api/application-check/status',applicationCheckStatusScope(receipt));
    if(!stillActive())return null;
    if(applicationCheckHasScope(receipt)&&(result?.task_id!==receipt.task||result.job_id!==receipt.job
      ||result.source_route!==receipt.sourceRoute||result.allow_external!==receipt.allowExternal||result.queued!==receipt.queued))throw new Error('Application check status did not match the original listing and route');
    if(result?.job_id!==undefined&&result.job_id!==receipt.job)throw new Error('Application check result belongs to a different saved job');
    if(result?.status==='running')continue;
    applicationCheckState(result,receipt.job);
    return result;
  }
  if(stillActive())throw new Error('Application check is still running; resume to check the original status');
  return null;
}

/**
 * Converts a completed application check into its saved-job display state.
 * @param {object} result Terminal receipt from the application check owner.
 * @param {string} [expectedJob] Saved job that can receive current listing evidence.
 * @returns {object} Display state with the checked route and available contacts.
 * @throws {Error} The receipt is incomplete or its current evidence belongs to a different job.
 */
function applicationCheckState(result, expectedJob){
 if(result?.status!=='complete'||typeof result.checked_url!=='string'||typeof result.result!=='string'||typeof result.current!=='boolean')throw new Error('Application check result is incomplete');
 const check={url:result.checked_url,text:result.result,current:result.current,contacts:Array.isArray(result.contacts)?result.contacts.slice(0,16):[]};
 if(result.source_route===true){
  if(typeof result.listing_url!=='string')throw new Error('Application check result is incomplete');
  check.sourceRoute=true;
  check.listingUrl=result.listing_url;
 }
 if(result.current){
  const identity=result.listing_identity;
  if(!identity||typeof identity!=='object'||Array.isArray(identity)||typeof identity.id!=='string'||typeof identity.canonical_url!=='string'||typeof result.listing_revision!=='string'||!/^[0-9a-f]{64}$/.test(result.listing_revision))throw new Error('Application check result is incomplete');
  if(expectedJob && identity.id!==expectedJob)throw new Error('Application check result belongs to a different saved job');
  check.listing=identity;
  check.revision=result.listing_revision;
 }
 return check;
}
/**
 * Collects the standalone check without replacing another caller's receipt.
 * @param {object} receipt Original standalone task and scope.
 * @returns {Promise<void>} Resolves after updating the exact saved job.
 */
async function followApplicationCheck(receipt) {
  if(applicationCheckFollowing)return;
  applicationCheckFollowing=true;
  try{
    const result=await collectApplicationCheck(receipt,()=>sameApplicationCheckReceipt(receipt,pendingApplicationCheck()));
    if(!result)return;
    const check=applicationCheckState(result,receipt.job);
    if(!clearApplicationCheck(receipt))return;
    applicationChecks.set(receipt.job,check);
    await refresh();
  }catch(error){
    if(error.message==='Application check not found'&&error.httpStatus===400)clearApplicationCheck(receipt);
    throw error;
  }finally{applicationCheckFollowing=false;}
}

let applicationCheckRecovering=false;
let unclaimedApplicationCheck=null;
/**
 * Recovers a standalone check, leaving a queued check with its original caller.
 * @returns {Promise<boolean>} True when a standalone check was available.
 */
async function recoverPendingApplicationCheck() {
  if(applicationCheckRecovering||applicationCheckFollowing)return false;
  applicationCheckRecovering=true;
  const batchAtLookup=candidateBatch?.phase==='check'?{task:candidateBatch.task,job:candidateBatch.job}:null;
  try{
    const saved=pendingApplicationCheck();
    if(saved){
      if(batchAtLookup?.task===saved.task)return false;
      await followApplicationCheck(saved);
      return true;
    }
    const pending=applicationCheckPendingReceipt(await api('/api/application-check/pending',{}));
    if(!pending||pendingApplicationCheck())return false;
    const ownsTask=batch=>batch&&(batch.task===pending.task||(!batch.task&&batch.job===pending.job));
    if(ownsTask(batchAtLookup)||(candidateBatch?.phase==='check'&&ownsTask(candidateBatch)))return false;
    if(pending.queued===true){
      unclaimedApplicationCheck=pending;
      if(typeof renderJobs==='function')renderJobs();
      return false;
    }
    sessionStorage.setItem('waypoint-application-check',JSON.stringify(pending));
    await followApplicationCheck(pending);
    return true;
  }finally{applicationCheckRecovering=false;}
}

/**
 * Explicitly collects a queued check whose original tab has no local queue.
 * Never starts another check or changes a standalone or candidate queue receipt.
 * @param {object} receipt The exact previously discovered queued check.
 * @returns {Promise<void>} Resolves after displaying its saved-job evidence.
 */
async function recoverUnclaimedApplicationCheck(receipt) {
  if(applicationCheckFollowing||applicationCheckRecovering)throw new Error('An application check is already being followed');
  if(!sameApplicationCheckReceipt(receipt,unclaimedApplicationCheck)||receipt.queued!==true)throw new Error('The earlier queued application check changed; refresh the workspace');
  applicationCheckRecovering=true;
  try{
    const result=await collectApplicationCheck(receipt,()=>sameApplicationCheckReceipt(receipt,unclaimedApplicationCheck));
    if(!result)return;
    const check=applicationCheckState(result,receipt.job);
    if(!sameApplicationCheckReceipt(receipt,unclaimedApplicationCheck))return;
    unclaimedApplicationCheck=null;
    applicationChecks.set(receipt.job,check);
    await refresh();
  }catch(error){
    if(error.httpStatus===400&&error.message==='Application check not found'&&sameApplicationCheckReceipt(receipt,unclaimedApplicationCheck)){
      unclaimedApplicationCheck=null;
      if(typeof renderJobs==='function')renderJobs();
    }
    throw error;
  }finally{applicationCheckRecovering=false;}
}

/**
 * Starts or resumes one standalone check, preserving its exact original route.
 * @param {string} job Saved listing ID.
 * @param {object} choices Requested route preferences.
 * @returns {Promise<void>} Resolves after collecting or reporting a retained receipt.
 */
async function runStandaloneApplicationCheck(job,choices) {
  if(applicationCheckFollowing||applicationCheckRecovering)throw new Error('An application check is already being followed');
  applicationCheckRecovering=true;
  try{
    let receipt=pendingApplicationCheck();
    if(receipt&&receipt.job!==job)throw new Error('Resume the pending application check first');
    if(receipt&&applicationCheckHasScope(receipt)&&choices?.sourceRoute===true&&!receipt.sourceRoute)throw new Error('Resume the original listing check before checking its source application link');
    if(!receipt){
      receipt=newApplicationCheckReceipt(job,choices);
      sessionStorage.setItem('waypoint-application-check',JSON.stringify(receipt));
      try{await admitApplicationCheck(receipt);}
      catch(error){
        if(error.httpStatus>=400&&error.httpStatus<500&&error.httpStatus!==408){clearApplicationCheck(receipt);throw error;}
      }
    }
    await followApplicationCheck(receipt);
  }finally{applicationCheckRecovering=false;}
}

/**
 * Creates a DOM element with text content and optional class.
 * @param {string} tag Element tag.
 * @param {string|null} text Text content, not interpreted as HTML.
 * @param {string} cls Optional class name.
 * @returns {HTMLElement} New detached element.
 */
function element(tag,text,cls){const e=document.createElement(tag);e.textContent=text;if(cls)e.className=cls;return e;}
/**
 * Updates the selected-job toolbar and persists a reconciled selection.
 * @returns {boolean} Whether selection persistence succeeded or was unnecessary.
 */
function updateSelection() {
  const saved = !selectionReconciled || saveJobSelection(sessionStorage, selectedJobs);
  const browseOnly = ['archived', 'availability'].includes(document.querySelector('#job-visibility-filter')?.value);
  const canSelect = selectionReconciled && !browseOnly && !shortlisting;
  const atLimit = selectedJobs.size >= JOB_SELECTION_LIMIT;
  document.querySelector('#selected-count').textContent = `${selectedJobs.size} selected${atLimit ? ' · selection limit reached' : ''}${!saved ? ' · selection may not survive reload' : ''}`;
  document.querySelector('#shortlist-selected').disabled = !canSelect || selectedJobs.size === 0;
  document.querySelector('#assess-selected').disabled = !canRunFitBatch();
  document.querySelector('#select-visible').disabled = !canSelect || atLimit;
  document.querySelector('#clear-selection').disabled = shortlisting || selectedJobs.size === 0;
  return saved;
}
/**
 * Derives a review label from nonblank unresolved search criteria.
 * @param {object} row Saved job row.
 * @returns {string|null} Review label or null.
 */
function constraintReviewLabel(row){return Array.isArray(row?.unknown_constraints)&&row.unknown_constraints.some(reason=>typeof reason==='string'&&reason.trim())?'Search criteria need review':null;}
/**
 * Appends the observed job text for a preference criterion, with unscored excerpts distinguished.
 * @param {HTMLElement} output Evidence destination.
 * @param {object} item Criterion and retained source evidence.
 * @returns {void} Nonpreference items are ignored.
 */
function showPreferenceEvidence(output,item){if(item.source!=='preference')return;if(item.status==='unknown'&&typeof item.review_evidence==='string'&&item.review_evidence){output.append(element('p',`Unscored job excerpt for review: ${item.review_evidence}`,'footnote'));if(typeof item.review_evidence_context==='string'&&item.review_evidence_context!==item.review_evidence)output.append(element('p',`Surrounding job text: ${item.review_evidence_context}`,'footnote'));return;}if(!item.qualification)return;output.append(element('p',`Job evidence: ${item.qualification}`,'footnote'));if(typeof item.evidence_context==='string' && item.evidence_context!==item.qualification)output.append(element('p',`Surrounding job text: ${item.evidence_context}`,'footnote'));}
/**
 * Formats the previous advisory score range and signed bound changes.
 * @param {object} change Prior bounds and percentage-point changes.
 * @returns {string} Range comparison or unavailable notice for invalid values.
 */
function repeatabilityRangeMessage(change){if(!change || !['previous_lower','previous_upper','lower_change','upper_change'].every(key=>Number.isInteger(change[key])))return 'Previous range unavailable. ';const {previous_lower:lower,previous_upper:upper,lower_change:dl,upper_change:du}=change;if(lower<0||upper>100||lower>upper||lower+dl<0||upper+du>100||lower+dl>upper+du)return 'Previous range unavailable. ';const signed=n=>n>0?`+${n}`:String(n);return `Previous range ${lower}–${upper}%; lower bound change ${signed(dl)}, upper bound change ${signed(du)} percentage points. `;}
/**
 * Summarizes changed weights, judgments and evidence among matched criteria.
 * @param {object} r Repeatability comparison counts.
 * @returns {string} Count message or empty text for invalid counts.
 */
function repeatabilityDimensionMessage(r){const keys=['changed_weights','changed_statuses','changed_evidence'];if(!keys.every(key=>Number.isSafeInteger(r[key])&&r[key]>=0))return '';const label=(count,kind)=>`${count} ${kind} ${count===1?'change':'changes'}`;return `Among matched criteria: ${label(r.changed_weights,'weight')}, ${label(r.changed_statuses,'judgment')} and ${label(r.changed_evidence,'evidence')}. These counts can overlap. `;}
/**
 * Describes whether selected qualification inputs stayed ordered, were reordered or changed.
 * @param {object} r Repeatability comparison.
 * @returns {string} Qualification comparison notice.
 */
function repeatabilityQualificationMessage(r){if(r?.qualification_inputs==='same_order')return 'The same selected qualifications were supplied in the same order. ';if(r?.qualification_inputs==='reordered')return 'The same selected qualifications were supplied in a different order. ';if(r?.qualification_inputs==='changed')return 'The selected qualifications changed between assessments. ';return 'Selected qualification comparison is unavailable. ';}
/**
 * Formats a literal text-overlap measurement without treating it as fit.
 * @param {number} score Overlap fraction between zero and one.
 * @returns {string} Percentage or explicit unavailable/zero-match notice.
 */
function literalOverlapLabel(score){if(typeof score!=='number'||!Number.isFinite(score)||score<0||score>1)return 'Text overlap unavailable';if(score===0)return 'No complete statement matches';return `${Math.round(score*100)}% text overlap`;}
/**
 * Formats verified entered and already-matching field counts when consistent.
 * @param {object} outcome Reviewed prefill receipt.
 * @returns {string} Count summary or generic verified-field review message.
 */
function prefillOutcomeSummary(outcome){const total=outcome?.filled,entered=outcome?.entered,existing=outcome?.already_matching;if(Number.isSafeInteger(total)&&total>=0&&Number.isSafeInteger(entered)&&entered>=0&&Number.isSafeInteger(existing)&&existing>=0&&entered+existing===total)return `Verified ${total} fields: ${entered} entered and ${existing} already matched.`;return 'Reviewed fields were verified; inspect the current form.';}
/**
 * Formats the advisory fit score range with separate coverage and audit notices.
 * @param {number} score Integer rubric midpoint.
 * @param {object} range Evidence-supported lower and upper bounds.
 * @param {string} preferenceCoverage Preference coverage state.
 * @param {string} requirementCoverage Requirement coverage state.
 * @param {boolean} auditIncomplete Whether requirement audit was incomplete.
 * @param {string} qualificationCoverage Qualification selection coverage state.
 * @returns {string} Advisory badge without a fabricated range for invalid evidence.
 */
function fitBadgeLabel(score,range,preferenceCoverage,requirementCoverage,auditIncomplete,qualificationCoverage){if(!Number.isInteger(score)||score<0||score>100)return 'Estimate unavailable';const coverage=(table,key,fallback)=>Object.hasOwn(table,key)?table[key]:fallback;const warning=coverage({possible_conflict:' · possible preference conflict',needs_review:' · check preferences',included:'',not_requested:''},preferenceCoverage,' · preference coverage unavailable')+coverage({possible_conflict:' · AI flagged possible required conflict',needs_review:' · required criterion unknown',none_identified:' · no required criteria identified',incomplete:' · requirement check incomplete',unavailable:' · required criteria unavailable',supported:''},requirementCoverage,' · required criteria unavailable')+(auditIncomplete===true&&!['incomplete','unavailable'].includes(requirementCoverage)?' · requirement check incomplete':typeof auditIncomplete!=='boolean'?' · requirement audit unavailable':'')+coverage({none:' · no reviewed qualifications',none_used:' · no qualifications used',selected:' · selected qualifications',limited:' · qualification input limited',unavailable:' · qualification coverage unavailable',complete:''},qualificationCoverage,' · qualification coverage unavailable');if(!range||!Number.isInteger(range.lower)||!Number.isInteger(range.upper)||range.lower<0||range.upper>100||range.lower>range.upper||score<range.lower||score>range.upper)return `AI estimate unavailable · range unavailable${warning}`;if(range.lower===0&&range.upper===100)return `Insufficient evidence · 0–100% range${warning}`;return `${score}% AI rubric midpoint · ${range.lower}–${range.upper}% range${warning}`;}
/**
 * Formats the advisory score headline only when the supplied range is consistent.
 * @param {object} a Assessment and summary.
 * @returns {string} Midpoint, insufficient-evidence or unavailable notice.
 */
function fitAssessmentHeadline(a){const r=a?.score_range,n=a?.score;if(!Number.isInteger(n)||n<0||n>100||!r||!Number.isInteger(r.lower)||!Number.isInteger(r.upper)||r.lower<0||r.upper>100||r.lower>n||n>r.upper)return 'AI estimate unavailable because its evidence range is missing or inconsistent. Assess the job again.';return r.lower===0&&r.upper===100?`Insufficient evidence for a useful estimate — ${a.summary}`:`Local AI rubric midpoint: ${n}% — ${a.summary}`;}
/**
 * Builds a lazy picker for up to three eligible reviewed facts.
 * @param {object[]} facts Available saved qualifications.
 * @param {Set<string>} selected Mutable set of prioritized fact IDs.
 * @returns {HTMLDetailsElement} Picker updating the supplied selection when checked.
 */
function draftPriorityPicker(facts,selected){const details=element('details','','fit-review draft-priority'),list=element('div'),summary=element('summary','Prioritize qualifications for drafts');details.append(summary,element('p','Choose up to three reviewed qualifications to send first when drafting a CV or cover letter. They may displace other facts and still need review.','footnote'),list);let built=false;details.addEventListener('toggle',()=>{if(!details.open||built)return;built=true;const available=facts.filter(f=>!f.requires_review&&typeof f.id==='string'&&typeof f.text==='string'&&f.text.trim()&&new TextEncoder().encode(f.text).length<=1000).slice(0,500);if(!available.length){list.append(element('p','No reviewed qualifications are available.','footnote'));return;}for(const fact of available){const label=element('label',fact.text),input=document.createElement('input');input.type='checkbox';input.checked=selected.has(fact.id);input.addEventListener('change',()=>{if(input.checked&&selected.size>=3){input.checked=false;notify('Choose at most three qualifications');return;}if(input.checked)selected.add(fact.id);else selected.delete(fact.id);});label.prepend(input);list.append(label);}});return details;}
// Excerpts are suggestions only: a sentence may depend on its surrounding context.
/**
 * Extracts bounded distinct sentence-like or line excerpts for user review.
 * @param {string} text Original qualification text.
 * @returns {object} Excerpts, skipped count and source truncation flag; not attested new facts.
 */
function qualificationParts(text){
  if(typeof text!=='string')return {parts:[],skipped:0,truncated:false};
  const limit=30000, source=text.slice(0,limit), truncated=text.length>limit;
  const candidates=source.split(/\n+|(?<=[.!?])\s+/u).map(part=>part.trim()).filter(Boolean);
  const encoder=new TextEncoder(), parts=[], seen=new Set(); let skipped=0;
  if(truncated && candidates.length){candidates.pop();skipped++;}
  for(const part of candidates){if(encoder.encode(part).length>1000 || parts.length>=40){skipped++;continue;}if(!seen.has(part)){seen.add(part);parts.push(part);}}
  return {parts,skipped,truncated};
}
/**
 * Creates the explicit qualification correction form carrying the prior text.
 * @param {object} fact Saved qualification ID and original text.
 * @returns {HTMLDetailsElement} Correction control refreshing affected views after successful save.
 */
function qualificationCorrectionControl(fact){
 const details=element('details','','qualification-correction');details.append(element('summary','Edit qualification'));
 const form=element('form');const label=element('label','Qualification');const text=element('textarea');text.rows=3;text.maxLength=4000;text.value=fact.text;label.append(text);
 const actions=element('div','','form-actions');const save=element('button','Save correction','button-secondary');save.type='submit';const cancel=element('button','Cancel','button-secondary');cancel.type='button';const status=element('p','','footnote');actions.append(save,cancel);form.append(label,element('p','Saving replaces this qualification and invalidates affected drafts and approvals. Submitted records stay unchanged.','footnote'),actions,status);details.append(form);
 cancel.addEventListener('click',()=>{text.value=fact.text;status.textContent='';details.open=false;});
 form.addEventListener('submit', async event => {
   event.preventDefault();
   if (save.disabled) return;
   if (!text.value.trim()) { status.textContent = 'Enter the corrected qualification.'; return; }
   const restoreFocus = form.contains(document.activeElement);
   save.disabled = cancel.disabled = true;
   status.textContent = 'Saving correction…';
   try {
     const result = await api('/api/facts/correct', {id: fact.id, expected_text: fact.text, text: text.value});
     const savedNotice = Array.isArray(result.submitted_untouched) && result.submitted_untouched.length
       ? 'Qualification updated. Existing submitted records were preserved.'
       : 'Qualification updated. Review dependent drafts and approvals.';
     try {
       await refreshAfterQualificationChange();
       if (restoreFocus && document.activeElement === document.body) document.querySelector('#facts').focus();
       notify(savedNotice);
     } catch (error) {
       status.textContent = `${savedNotice} The list could not refresh. ${error.message}`;
     }
   } catch (error) {
     status.textContent = error.message;
   } finally {
     save.disabled = cancel.disabled = false;
   }
 });
 return details;
}

/**
 * Builds a review picker for independently accurate shorter excerpts of a long fact.
 * @param {object} fact Saved original qualification.
 * @returns {HTMLDetailsElement|null} Review control or null for ordinary short text.
 */
function qualificationSplitControl(fact){
  if(typeof fact?.text!=='string' || new TextEncoder().encode(fact.text).length<=1000)return null;
  const details=element('details','','fit-review'), summary=element('summary','Review shorter qualification excerpts');
  details.append(summary,element('p','These excerpts can lose context or change meaning. Select only statements that are independently accurate; adding one attests it as your qualification. The original stays unchanged.','review-label'));
  const result=qualificationParts(fact.text), choices=[];
  if(result.truncated || result.skipped)details.append(element('p',`Some text could not be offered (${result.skipped} long or excess excerpts${result.truncated?', source limited to 30,000 characters':''}). Review it manually.`, 'review-label'));
  for(const part of result.parts){const label=element('label','','field-selection'),box=document.createElement('input');box.type='checkbox';label.append(box,document.createTextNode(` ${part}`));details.append(label);choices.push({box,part});}
  if(!choices.length){details.append(element('p','No complete short excerpts were found. Add a shorter qualification manually.','footnote'));return details;}
  const button=element('button','Add selected qualifications');button.type='button';button.addEventListener('click',async()=>{const selected=choices.filter(c=>c.box.checked&&!c.box.disabled);if(!selected.length){notify('Select qualifications to add');return;}button.disabled=true;let count=0;const errors=[];for(const choice of selected){try{await api('/api/facts',{text:choice.part});choice.box.disabled=true;choice.box.checked=false;count++;}catch(error){errors.push(error.message);}}const saved=errors.length?`Added ${count}; ${errors.length} failed: ${errors[0]}`:`Added ${count} ${count===1?'qualification':'qualifications'}`;try{await refreshAfterQualificationChange();notify(saved);}catch(error){notify(`${saved}. The list could not refresh. ${error.message}`);}finally{button.disabled=false;}});details.append(button);return details;
}
/**
 * Renders initially selected facts and any smaller set supplied to drafting.
 * @param {object} selection Fact selection receipt.
 * @returns {HTMLDetailsElement|null} Evidence disclosure or null when the selected list is unavailable.
 */
function selectedFactsDetails(selection){if(!Array.isArray(selection?.selected_facts))return null;const details=element('details','','fit-review');details.append(element('summary',`Review ${selection.selected_facts.length} selected qualifications`),element('p','These facts were selected for this task. Later context limits can omit some; relevant facts may also have been missed. Check your full profile.','footnote'));if(Array.isArray(selection.draft_used_facts)){details.append(element('p',`Sent to drafting: ${selection.draft_used_facts.length} ${selection.draft_used_facts.length===1?'qualification':'qualifications'}`,'review-label'));for(const fact of selection.draft_used_facts)if(typeof fact==='string')details.append(element('p',fact,'footnote'));details.append(element('p','All initially selected qualifications','review-label'));}for(const fact of selection.selected_facts)if(typeof fact==='string')details.append(element('p',fact,'footnote'));return details;}
/**
 * Summarizes independent qualification selection checks and retained fallbacks.
 * @param {object} selection Selection and cross-check receipt.
 * @returns {string} Advisory check message or empty text when not needed.
 */
function factCrossCheckMessage(selection){const c=selection?.cross_check;if(!c||c.status==='not_needed')return '';if(c.status!=='completed'){const status={context_incomplete:'was skipped because the job or instructions may be incomplete',input_limit:'was skipped because the selected facts exceed its input limit',invalid:'returned an incomplete or invalid result',unavailable:'was unavailable'}[c.status] || 'did not complete';return `Additional qualification check ${status}; selected facts were retained. Review the full profile.`;}const removed=Array.isArray(c.removed_facts)?c.removed_facts:[];return `Additional local-model check marked ${c.removed} of ${c.proposed} selected facts as unrelated${c.reintroduced?`; ${c.reintroduced} included again by fallback`:''}. The model can be wrong; review the full profile.${removed.length?' Check these facts: '+removed.join('; '):''}`;}
/**
 * Shows how the answer covers supplied qualifications and any suggested omissions.
 * @param {HTMLElement} container Parent for the coverage and review notes.
 * @param {object} omissions Saved exact-coverage or model-review result.
 */
function showAnswerOmissions(container, omissions) {
  if (omissions.status === 'verbatim_covered') {
    container.append(element('p', 'The draft includes the full text of every supplied qualification.', 'footnote'));
    return;
  }
  if (omissions.status !== 'completed' || !Array.isArray(omissions.omissions)) {
    container.append(element('p', 'The missing-detail check was unavailable or incomplete. Review the sources and question.', 'review-label'));
    return;
  }
  const scope = Number.isInteger(omissions.sources_supplied) ? ` from ${omissions.sources_supplied} supplied qualifications` : '';
  const limit = omissions.limit_reached ? ' · Review limit reached' : '';
  container.append(element('p', `Possible missing details: ${omissions.omissions.length}${scope}${limit}. The model can miss details or flag optional ones. Other qualifications may be relevant. Review the question and sources.`, 'footnote'));
  for (const item of omissions.omissions) {
    const source = item.source ? ` (full qualification: ${item.source})` : '';
    container.append(element('p', `Qualification ${item.source_index}: ${item.excerpt} — ${item.reason}${source}`, 'review-label'));
  }
}
/**
 * Renders answer selection, omission, factual and numeric evidence checks with review limits.
 * @param {HTMLElement} container Destination for evidence notices.
 * @param {object} answer Prepared answer and evidence receipt.
 * @returns {void} The displayed check covers original text, not later edits.
 */
function showAnswerEvidence(container,answer){if(answer?.factual_repair_used)container.append(element('p','The draft was revised after unsupported claims were flagged. Review the final wording against its sources.','review-label'));if(answer?.length_review?.status==='needs_edit')container.append(element('p',`Editing required: ${answer.length_review.reason}. Adjust the draft to fit the field before filling.`,'review-label'));const selection=answer?.selection;if(selection && Number.isInteger(selection.examined) && Number.isInteger(selection.pool) && Number.isInteger(selection.selected)){container.append(element('p',`Qualification selection: ${selection.method==='all_pool_facts'?`all ${selection.pool} pooled facts supplied`:`${selection.examined} of ${selection.pool} pooled facts evaluated; ${selection.selected} used`}${selection.failed_batches?`; ${selection.failed_batches} ${selection.failed_batches===1?'batch':'batches'} failed`:''}${selection.budget_truncated?'; selection budget reached':''}${selection.selection_capped?'; selection limit reached':''}${selection.oversized_facts?`; ${selection.oversized_facts} facts too large for selection`:''}${selection.fallback_selected?`; ${selection.fallback_selected} fallback facts`:''}${Number.isInteger(selection.used_in_draft)?`; ${selection.used_in_draft} facts sent to drafting`:''}${selection.draft_fact_budget_omitted?`; ${selection.draft_fact_budget_omitted} selected facts omitted to fit the local context`:''}${selection.selected_passage_displaced_fact?'; a selected fact was displaced to retain the passage':''}${selection.listing_truncated?'; fact selection used separate job excerpts and omitted other text':''}${selection.draft_listing_truncated||selection.draft_question_truncated||selection.draft_instructions_truncated?'; job, question or writing instructions shortened for drafting':''}. ${selection.selected_passage_retained?'The selected template passage is included but is not independently verified.':'The pool comes from the first '+selection.available_bounded+' bounded reviewed facts.'} Relevant facts can be missed.`,'footnote'));}if(selection?.template_context_omitted)container.append(element('p',`${selection.template_context_omitted} other ${selection.template_context_omitted===1?"qualification was":"qualifications were"} left out because no writing instructions were supplied. Add instructions to request additional details.`,'footnote'));const selectedFacts=selectedFactsDetails(selection);if(selectedFacts)container.append(selectedFacts);const crossCheck=factCrossCheckMessage(selection);if(crossCheck)container.append(element('p',crossCheck,'review-label'));if(answer?.omission_check)showAnswerOmissions(container,answer.omission_check);const check=answer?.evidence_check;if(check?.numeric_review)container.append(element('p','A number or its unit in the draft does not match the cited facts. Review the entire answer and original evidence.','review-label'));if(!check || check.status!=='completed' || !Array.isArray(check.claims)){container.append(element('p','The local evidence check was unavailable or incomplete. Review every claim against the cited facts.','review-label'));return;}if(check.repair_used)container.append(element('p','The first evidence response was invalid; the check used one retry.','footnote'));container.append(element('p',`Local evidence check: ${check.claims.length} claims examined${check.limit_reached?'; claim limit reached':''}. The check applies to the original generated text. Edits are not checked. The model can miss or misjudge claims; review the entire draft against the facts.`,'footnote'));for(const claim of check.claims)container.append(element('p',`${claim.status}: ${claim.excerpt} — ${claim.explanation}`,'review-label'));}
/**
 * Binds an answer editor to the original draft evidence notice and marks it stale on later edits.
 * @param {HTMLInputElement|HTMLTextAreaElement} input Answer editor.
 * @param {HTMLElement} status Evidence status region.
 * @returns {void} Installs at most one edit listener for the editor.
 */
function bindDraftEvidence(input,status){input._draftEvidenceStatus=status;if(!input._draftEvidenceListener){input._draftEvidenceListener=true;input.addEventListener('input',()=>{if(input._draftEvidenceStatus){input._draftEvidenceStatus.textContent='This answer was edited after insertion. The displayed evidence check does not cover the edited text; review it again.';input._draftEvidenceStatus.className='review-label';}});}status.textContent='The displayed evidence check applies to the original generated text. Review every claim before using it.';status.className='footnote';}
/**
 * Clears the saved-history provenance attached to an answer editor.
 * @param {HTMLElement} input Answer editor.
 * @returns {void} Does not change its displayed value.
 */
function clearFormHistorySource(input){delete input._historySource;delete input._historySourceValue;}
/**
 * Binds an editor value to the supplied reviewed history reference.
 * @param {HTMLElement} input Answer editor.
 * @param {object} source Entry, component and source digest.
 * @param {string} value Exact linked editor value.
 * @returns {void} Future input or change events remove the link.
 */
function linkFormHistorySource(input,source,value){if(!input._historySourceListening){const clear=()=>clearFormHistorySource(input);input.addEventListener('input',clear);input.addEventListener('change',clear);input._historySourceListening=true;}input._historySource={entry_id:source.entry_id,component:source.component,source_sha256:source.source_sha256};input._historySourceValue=value;}
/**
 * Checks whether the answer editor value changed or carries an explicit source link.
 * @param {object} item Answer editor and original suggestion.
 * @returns {boolean} Whether the explicit answer payload is used.
 */
function formSuggestionUsesAnswerPayload(item){return item.input.value!==item.original||Boolean(item.input._historySource||item.input._draftId||item.input._letterDraftId);}
/**
 * Copies a generated answer into the review editor and updates its draft evidence reference.
 * @param {HTMLElement} input Answer editor.
 * @param {object} answer Generated answer text.
 * @param {string} taskId Draft task ID.
 * @param {boolean} available Whether the draft reference can be retained.
 * @returns {void} Clears conflicting history/letter links, updates the counter and focuses the editor.
 */
function useFormDraft(input,answer,taskId,available){clearFormHistorySource(input);input.value=answer.text;delete input._letterDraftId;input._updateLetterLink?.();input._draftId=available===true?taskId:undefined;input._updateLength?.();input.focus();}
/**
 * Recognizes plain and constrained native number field types.
 * @param {object} field Captured field metadata.
 * @returns {boolean} Whether its type is numeric.
 */
function isNumberField(field){return field?.field_type==='number'||(field?.field_type?.number!==null&&typeof field?.field_type?.number==='object');}
/**
 * Appends available bounded site-declared numeric limits for review.
 * @param {HTMLElement} container Field review region.
 * @param {object} field Captured number field metadata.
 * @returns {void} No notice for nonnumeric or unavailable constraints.
 */
function attachNumberConstraints(container,field){if(!isNumberField(field))return;const c=field.field_type?.number;if(!c||typeof c!=='object')return;const parts=[['minimum',c.min],['maximum',c.max],['increment',c.step]].filter(([,v])=>typeof v==='string'&&v.length>0&&v.length<=128).map(([k,v])=>`${k}: ${v}`);if(parts.length)container.append(element('span',`Site-declared number limits: ${parts.join(' · ')}. The live site validates the answer before entry.`,'footnote'));}
/**
 * Serializes a reviewed answer editor using its native value type and current source references.
 * @param {object} item Editor, selector and field kind.
 * @returns {object} Selector, value and optional matching draft/history provenance.
 */
function formAnswerPayload(item){return {selector:item.selector,value:item.kind==='multi_select'?Array.from(item.input._selected):item.kind==='checkbox'?item.input.value==='true':item.input.value,...(item.input._draftId?{draft_id:item.input._draftId}:{}),...(item.input._letterDraftId?{letter_draft_id:item.input._letterDraftId}:{}),...(item.input._historySource&&item.input.value===item.input._historySourceValue?{history_source:item.input._historySource}:{})};}
/**
 * Formats the saved email attachment evidence link status.
 * @param {string} status Retained draft evidence status.
 * @returns {string} Review notice or empty text.
 */
function emailDraftEvidenceMessage(status){return {linked:'Matching generated-document source material was added to the application record.',historical:'Some linked document evidence is from an older context; review it before applying.',incomplete:'Document evidence lookup was incomplete; inspect the application record.', 'incomplete-historical':'Document evidence lookup was incomplete and some evidence is from an older context; review the record.'}[status] || '';}
/**
 * Formats the saved attachment provenance and lookup coverage.
 * @param {string} status Retained document evidence state.
 * @param {boolean} incomplete Whether lookup was limited.
 * @returns {string} Evidence notice retaining historical or incomplete distinctions.
 */
function attachmentDraftEvidenceMessage(status,incomplete){let text={linked_current:'The application record includes the generated draft evidence and any retained original template. Review findings and edits; they are not proof of correctness.',linked_historical:'The application record includes historical draft evidence from an older context. Review the document and current qualifications.',template_only_current:'The original template was added to the application record; generated draft evidence was unavailable.',template_only_historical:'The original template was added to the record, but it is from an older context and draft evidence was unavailable.',reviewed_text_only:'A reviewed export was found; generated draft evidence and an original template were unavailable.',lookup_incomplete:'Draft evidence lookup was incomplete; inspect the application record manually.',record_unavailable:'Draft evidence was found but could not be added to an application record.',not_found:''}[status] || '';if(incomplete && status!=='lookup_incomplete')text+=(text?' ':'')+'The evidence lookup was incomplete; other records may not have been checked.';return text;}
/**
 * Adds a valid reviewed range to the original AI badge without inventing reviewed evidence.
 * @param {string} ai Existing advisory badge text.
 * @param {number|null} score Optional reviewed midpoint.
 * @param {object} range Reviewed range bounds.
 * @returns {string} Combined badge or explicit unavailable review.
 */
function fitBadgeWithReview(ai,score,range){if(score===null||score===undefined)return ai;if(!Number.isInteger(score)||score<0||score>100||!range||!Number.isInteger(range.lower)||!Number.isInteger(range.upper)||range.lower<0||range.upper>100||range.lower>range.upper||score<range.lower||score>range.upper)return `${ai} · Review unavailable`;return range.lower===0&&range.upper===100?`${ai} · Reviewed: insufficient evidence`:`${ai} · Reviewed ${score}% (${range.lower}–${range.upper}%)`;}
/**
 * Returns the warning for a captured rich-text field.
 * @param {object} field Captured field metadata.
 * @returns {string} Plain-text replacement warning or empty text.
 */
function formEditorNotice(field){return field.editing_mode==='rich_text'?`${field.label}: rich text editor. Filling replaces its contents with plain text and may remove formatting.`:'';}
/**
 * Returns the site-declared format pattern as advisory evidence.
 * @param {object} field Captured field metadata.
 * @returns {string|null} Pattern review notice or null when absent.
 */
function formPatternNotice(field){return typeof field.pattern==='string'?`${field.label}: site-declared format pattern ${field.pattern || '(empty)'}. The browser may ignore an invalid pattern; review the field.`:null;}
/**
 * Adds a live UTF-16 length and site-limit display to eligible text editors.
 * @param {HTMLElement} container Field review region.
 * @param {HTMLElement} input Answer input.
 * @param {object} field Captured UTF-16 length constraints.
 * @returns {void} Updates on editor input and explicit counter refresh.
 */
function attachFormLengthCounter(container,input,field){const minimum=field.min_length_utf16,maximum=field.max_length_utf16;if((!Number.isInteger(minimum)&&!Number.isInteger(maximum))||!['text','email','text_area'].includes(field.field_type))return;const note=element('span','','footnote');note.setAttribute('aria-live','polite');const update=()=>{const used=input.value.length,tooShort=used>0&&Number.isInteger(minimum)&&used<minimum,tooLong=Number.isInteger(maximum)&&used>maximum;note.textContent=`${used}${Number.isInteger(maximum)?` of ${maximum}`:''} UTF-16 code units${Number.isInteger(minimum)?`; minimum ${minimum} for a nonempty value`:''}${tooShort?' — below minimum':tooLong?' — exceeds the page limit':''}`;note.className=tooShort||tooLong?'review-label':'footnote';};input._updateLength=update;input.addEventListener('input',update);container.append(note);update();}
/**
 * Displays retained search-provider attribution and its coverage and URL caveats.
 * @param {HTMLElement} panel Evidence destination.
 * @param {object} result Saved listing capture and search attribution.
 * @returns {void} Does not establish posting date or availability.
 */
function showSavedSearchContext(panel,result){const context=result?.search_context;if(result?.search_context_status==='omitted_size_limit')panel.append(element('p','Search attribution could not be retained with the saved capture.','review-label'));if(!context)return;const engines=Array.isArray(context.engines)?context.engines.filter(value=>typeof value==='string').join(', '):'';const dates=[context.published_date,...(Array.isArray(context.alternative_published_dates)?context.alternative_published_dates:[])].filter(value=>typeof value==='string'&&value);panel.append(element('p',`Search provider reported${engines?` engines: ${engines}`:' no engine names'}${dates.length?`; dates: ${dates.join(', ')}`:''}. These reports are unverified and do not establish when this job was posted.`,'footnote'));if(context.indexed_date||context.alternative_indexed_dates?.length)panel.append(element('p',`Provider-reported index captures: ${[context.indexed_date,...(context.alternative_indexed_dates||[])].filter(Boolean).join(', ')}. These do not confirm the job is still open.`,'footnote'));if(context.provider_sponsored_marker===true)panel.append(element('p','The search provider marked this result as sponsored; this may refer to advertising or job sponsorship. Verify the listing.','review-label'));if(context.coverage_limited)panel.append(element('p','Search attribution coverage was limited; additional reports may be missing.','footnote'));if(context.engines_limited||context.dates_limited)panel.append(element('p','Search attribution was bounded; additional provider reports may be omitted.','footnote'));if(result.search_context_matches_url!==true)panel.append(element('p','This search attribution may refer to a different listing URL.','review-label'));}
/**
 * Displays extraction source, completeness, freshness and advisory employer/role observations.
 * @param {HTMLElement} panel Evidence destination.
 * @param {object} result Saved listing source evidence.
 * @param {object} job Current saved job identity.
 * @returns {void} Retains uncertainty instead of confirming the current listing.
 */
function showListingProvenance(panel,result,job){const source=result?.extraction_provenance;if(!source)return;
 const matchesUrl=source.matches_current_url===undefined?result.matches_current_url:source.matches_current_url;
 if(source.superseded===true)panel.append(element('p','This extraction came from an earlier capture. Check the current page for updates.','review-label'));
 if(typeof source.possible_closure_evidence==='string'&&source.possible_closure_evidence)panel.append(element('p',`Possible closure wording: ${source.possible_closure_evidence}. Verify the role and current status on the original page.`,'review-label'));if(typeof source.deadline_excerpt==='string'&&source.deadline_excerpt)panel.append(element('p',`Possible application deadline selected by local AI: ${source.deadline_excerpt}. Verify the meaning, date and timezone on the original page.`,'review-label'));const audit=source.employer_audit;if(audit&&['supported','conflict','uncertain'].includes(audit.status)){const labels={supported:'Model found possible support for the employer',conflict:'Model found a possible employer conflict',uncertain:'Model could not establish the employer'};panel.append(element('p',`${labels[audit.status]}. This assessment can be wrong; verify the original page.`,'review-label'));if(typeof audit.evidence==='string'&&audit.evidence)panel.append(element('p',`Model-cited page text: ${audit.evidence}`,'footnote'));}const kind=source.kind==='local_model'?'Local model extracted listing details from page text.':'Listing details came from structured page data.';panel.append(element('p',kind,'footnote'));if(source.matches_current_listing!==true||matchesUrl!==true)panel.append(element('p','This saved source may not match the current listing. Compare the job and original page before relying on it.','review-label'));if(Array.isArray(source.partial_structured_fields)&&source.partial_structured_fields.length){const fields=source.partial_structured_fields.map(value=>value==='requisition_id'?'requisition number':value==='description'?'description':'').filter(Boolean);if(fields.length)panel.append(element('p',`Incomplete structured data supplied: ${fields.join(', ')}. Verify that it belongs to this vacancy.`,'review-label'));}if(source.page_text_truncated===true)panel.append(element('p','The page text sent to the local model was truncated.','review-label'));for(const warning of (Array.isArray(source.warnings)?source.warnings:[]).slice(0,10))if(typeof warning==='string')panel.append(element('p',warning,'review-label'));if(['captured','truncated'].includes(source.page_tail_status)&&typeof source.page_tail_text==='string'&&source.page_tail_text.length<=16000){const sample=element('details','','answer-draft');sample.append(element('summary','Review captured page tail'),element('p','This is a bounded source sample; intervening text may be missing and the notice may concern another role. Verify the original listing.','review-label'),element('p',source.page_tail_text,'reinspection-text'));panel.append(sample);}else if(source.page_tail_status==='omitted_size_limit')panel.append(element('p','The page-tail sample could not be retained because the capture reached its size limit.','review-label'));else if(['captured','truncated'].includes(source.page_tail_status))panel.append(element('p','The saved page-tail sample is unavailable or invalid; verify the original listing.','review-label'));if(source.kind==='local_model' && ['review','unavailable'].includes(source.other_roles_status)){const assessments=Array.isArray(source.other_role_assessments)?source.other_role_assessments:[];showOtherRoles(panel,{job:{extraction:'local_model',url:source.superseded!==true&&source.matches_current_listing===true&&matchesUrl===true?source.source_url:'',employer:job?.employer||'',other_roles_status:source.other_roles_status,other_open_roles:assessments.map(item=>item.title),other_role_assessments:assessments}});}}
/**
 * Builds the expected displayed-listing binding for a scoped evidence read.
 * @param {object} job Current displayed saved job.
 * @returns {object} Job ID and exact displayed title, employer, source, URL and content hash fields.
 */
function listingEvidenceRequest(job) {
  const {title, employer, source, canonical_url = null, content_hash = null} = job;
  return {id: job.id, expected_listing: {title, employer, source, canonical_url, content_hash}};
}
/**
 * Renders captured contact evidence, its identity/freshness caveats and explicit unsent-draft or advisory-purpose controls.
 * @param {HTMLElement} panel Contact evidence region.
 * @param {object} result Saved contact capture.
 * @param {object} job Current saved job.
 * @returns {void} A contact is not a verified recipient; draft action rechecks its captured reference.
 */
function showListingEmailLinks(panel,result,job){const email=result?.email_links;if(!email)return;
 const reviewMessages={
  historical:'Earlier page contacts remain in the saved capture. Check the current listing for contact details.',
  identity_conflict:'The captured posting describes another title, employer or requisition. Check the current listing for email contacts.',
  url_unverified:'The captured posting URL needs verification before using its email contacts.'
 };
 const review=reviewMessages[email.page_capture_review];
 if(typeof review==='string')panel.append(element('p',review,'review-label'));
 if(email.status!=='captured'){
  if(!review)panel.append(element('p','Email contacts could not be inspected in this capture.','footnote'));
  return;
 }
 const contacts=Array.isArray(email.contacts)?email.contacts:[];if(!contacts.length){if(!review)panel.append(element('p','No email contacts were found in the inspected sources. Check the original listing for contact details.','footnote'));}else{panel.append(element('strong','Email contacts on saved listing'),element('p','These are unverified contacts. Check the recipient on the original listing. Open the draft editor to review a contact.','footnote'));if(contacts.some(item=>item.source!=='saved_listing')){
 const matchesUrl=email.page_capture_matches_url===undefined?result.matches_current_url:email.page_capture_matches_url;
 const matchesListing=email.page_capture_matches_current_listing===undefined?result.extraction_provenance?.matches_current_listing:email.page_capture_matches_current_listing;
 if(matchesUrl!==true||matchesListing!==true)panel.append(element('p','This saved source may not match the current listing.','review-label'));
 if(Number.isSafeInteger(email.page_capture_at)&&email.page_capture_at>0&&email.page_capture_at<=253402300799){
  const date=new Date(email.page_capture_at*1000).toISOString().slice(0,10);
  panel.append(element('p',`Page contacts captured ${date} UTC.`,'footnote'));
 }
 }if(contacts.some(item=>item.source==='saved_listing'||item.excerpt_source==='saved_listing'))panel.append(element('p','Saved descriptions may be pasted or supplied by a job board; check the original listing.','footnote'));for(const item of contacts){if(typeof item.address!=='string')continue;const row=element('div','','web-candidate'),button=element('button','Use in unsent email draft');row.append(element('p',`${item.address}${item.label?` · ${item.label}`:''}`));if(typeof item.page_text_excerpt==='string'&&item.page_text_excerpt)row.append(element('p',`${item.excerpt_source==='saved_listing'?'Saved description':'Page text'}: ${item.page_text_excerpt}`,'footnote'));button.type='button';let checking=false;
 button.addEventListener('click',async()=>{
  if(checking)return;
  checking=true;
  button.setAttribute('aria-disabled','true');
  try{
   const fresh=(await api('/api/listing-salary-evidence',listingEvidenceRequest(job))).email_links;
   if(!button.isConnected)return;
   const unchanged=fresh?.status==='captured'&&fresh.contacts?.some(contact=>
    contact.address===item.address&&contact.source===item.source&&contact.label===item.label&&
    contact.page_text_excerpt===item.page_text_excerpt&&contact.excerpt_source===item.excerpt_source);
   if(unchanged)showEmailDraft(job,{suggestedRecipient:item.address});
   else notify('The saved contact changed. Reopen this job to review its current contacts.');
  }catch(_){
   if(button.isConnected)notify('Contact verification failed. Check the original listing before drafting.');
  }finally{
   checking=false;
   button.removeAttribute('aria-disabled');
  }
 });
 row.append(button);panel.append(row);}}if(contacts.length){const suggest=element('button','Suggest contact purposes with local AI'),advice=element('div','','answer-draft');suggest.type='button';suggest.addEventListener('click',async()=>{suggest.disabled=true;advice.replaceChildren(element('p','Checking contact context locally…'));try{let pending;try{pending=JSON.parse(sessionStorage.getItem('waypoint-contact-advice')||'null');}catch(_){}if(!pending){const active=await api('/api/listing-contacts/pending',{});if(active.active)pending={task:active.task_id,job:active.job_id};}if(pending&&pending.job!==job.id)throw new Error('Another job has contact advice pending; return to that job to finish it');if(!pending){const started=await api('/api/listing-contacts/start',{id:job.id});pending={task:started.task_id,job:job.id};}sessionStorage.setItem('waypoint-contact-advice',JSON.stringify(pending));let outcome;do{await new Promise(resolve=>setTimeout(resolve,1000));if(!advice.isConnected)return;outcome=await api('/api/listing-contacts/status',{task_id:pending.task});}while(outcome.status==='running');sessionStorage.removeItem('waypoint-contact-advice');if(outcome.status!=='complete')throw new Error(outcome.error||'Contact advice failed');if(outcome.job_id!==job.id||!Array.isArray(outcome.advice?.items))throw new Error('Contact advice did not match this job');const items=outcome.advice.items;
 if(items.length!==contacts.length||items.some((item,index)=>item.address!==contacts[index].address))throw new Error('The saved contact inventory changed. Reload the workspace to review the current contacts');
 advice.replaceChildren(element('p','Local AI suggestions can be wrong. Verify each recipient on the original listing.','review-label'));const descriptions={application:'May be intended for job applications',other:'May have another stated purpose',uncertain:'Purpose uncertain'};for(const item of items){advice.append(element('p',`${item.address}: ${descriptions[item.purpose]||'Purpose uncertain'}`));if(item.evidence)advice.append(element('p',`Source quote: ${item.evidence}`,'footnote'));if(item.verification==='disagreed')advice.append(element('p','Local checks disagreed; the purpose remains uncertain.','review-label'));else if(item.verification==='unavailable')advice.append(element('p','The second local check was unavailable; the purpose remains uncertain.','review-label'));else if(item.verification==='agreed')advice.append(element('p','Two local checks agreed; both can still be wrong.','footnote'));}}catch(error){if(/not found|listing changed/i.test(error.message))sessionStorage.removeItem('waypoint-contact-advice');advice.replaceChildren(element('p',`${error.message}. Verify contacts manually.`,'review-label'));}finally{suggest.disabled=false;}});panel.append(suggest,advice);}if(email.listing_text_status==='truncated')panel.append(element('p','The saved description was truncated for contact discovery.','footnote'));if(!review&&(email.link_status==='unavailable'||email.link_limit_reached||email.omitted>0))panel.append(element('p','Some page links or contacts may not have been inspected or shown.','review-label'));if(!review&&(email.text_status==='truncated'||email.text_status==='unavailable'))panel.append(element('p',email.text_status==='truncated'?'The inspected page text was truncated.':'Page text was unavailable for contact discovery.','footnote'));}
/**
 * Checks a supported listing deadline against the supplied current time.
 * @param {string} value Calendar date or timestamp with timezone.
 * @param {number} now Current Unix milliseconds; defaults to Date.now().
 * @returns {boolean} True after the parsed deadline, with a conservative two-day allowance for date-only values.
 */
function listingDeadlinePast(value,now=Date.now()){
 if(typeof value!=='string'||!Number.isFinite(now))return false;
 const match=/^(\d{4}-\d{2}-\d{2})(?:T\d{2}:\d{2}(?::\d{2}(?:\.\d{1,3})?)?(?:Z|[+-]\d{2}:\d{2}))?$/.exec(value);
 if(!match)return false;
 const day=Date.parse(`${match[1]}T00:00:00Z`);
 if(!Number.isFinite(day)||new Date(day).toISOString().slice(0,10)!==match[1])return false;
 const deadline=value===match[1]?day+48*60*60*1000:Date.parse(value);
 return Number.isFinite(deadline)&&now>deadline;
}
/**
 * Formats deadline evidence from a listing inspection, distinguishing structured and advisory excerpts.
 * @param {object} result Inspected listing and save result.
 * @returns {string} Possible deadline review notice or empty text.
 */
function inspectedListingDeadlineNotice(result){if(typeof result?.saved?.existing!=='boolean')return '';const existing=result.saved.existing?' The saved listing was not updated.':'';if(result?.job?.extraction==='structured'&&listingDeadlinePast(result.job.valid_through_evidence))return ` The inspected listing stated a deadline that may have passed; verify whether it is still open.${existing}`;const excerpt=result?.job?.deadline_excerpt;if(result?.job?.extraction==='local_model'&&typeof excerpt==='string'&&excerpt.length>0&&excerpt.length<=250)return ` Local AI found a possible application deadline: ${excerpt}. Verify it on the original page.${existing}`;return '';}
/**
 * Displays original listing salary evidence, captured date and current-URL uncertainty.
 * @param {HTMLElement} panel Salary evidence region.
 * @param {object} result Retained listing salary capture.
 * @returns {void} The display does not decide salary match.
 */
function showCapturedSalary(panel, result) {
  const source = result.salary_evidence;
  const amount = source && typeof source === 'object' ? source.value : null;
  const scalar = value => ((typeof value === 'string' && value.length <= 80) || typeof value === 'number') ? String(value) : '';
  const low = scalar(amount?.minValue), high = scalar(amount?.maxValue);
  const single = scalar(amount?.value ?? amount);
  const bounds = low && high ? `${low}–${high}` : low ? `From ${low}` : high ? `Up to ${high}` : single;
  const parts = [bounds, scalar(source?.currency), scalar(amount?.unitText)].filter(Boolean);
  if (result.matches_current_url !== true) {
    const message = result.matches_current_url === false
      ? 'This capture is from a different URL than the current listing. Verify it before relying on the salary.'
      : 'The capture URL could not be compared with the current listing. Verify the salary source.';
    panel.append(element('p', message, 'review-label'));
  }
  const time = result.captured_at;
  const captured = Number.isSafeInteger(time) && time > 0 && time <= 253402300799
    ? `Captured ${new Date(time * 1000).toISOString().slice(0, 10)} UTC. ` : 'Capture date unavailable. ';
  const label = parts.length ? `Original listing salary: ${parts.join(' · ')}` : 'The original listing contains salary data that needs manual review.';
  panel.append(element('p', label), element('p', `${captured}The listing may have changed. Verify the amount, currency, period and gross or net with the employer. This is not a salary match.`, 'footnote'));
}
/**
 * Displays board-published pay tiers and component summaries without inferring the applicable tier.
 * @param {HTMLElement} panel Salary evidence region.
 * @param {object} observation Published compensation observation.
 * @returns {boolean} Whether compensation was available and rendered.
 */
function showTieredCompensation(panel, observation) {
  const pay = observation?.compensation;
  if (!pay) return false;
  const labels = {
    Salary: 'Salary', Bonus: 'Bonus', Commission: 'Commission',
    EquityPercentage: 'Equity percentage', EquityCashValue: 'Equity cash value',
  };
  function componentList(items) {
    const list = element('ul');
    for (const item of items) {
      const kind = Object.hasOwn(labels, item.kind) ? labels[item.kind] : item.kind || 'Pay component';
      const hasMin = item.minimum != null, hasMax = item.maximum != null;
      let amount = '';
      if (hasMin && hasMax) amount = item.minimum === item.maximum ? item.minimum : `${item.minimum}–${item.maximum}`;
      else if (hasMin) amount = `from ${item.minimum}`;
      else if (hasMax) amount = `up to ${item.maximum}`;
      if (amount && item.kind === 'EquityPercentage') amount += '%';
      const interval = item.interval === 'NONE' ? '' : item.interval;
      const fields = [kind, amount, item.currency, interval, item.summary].filter(Boolean);
      list.append(element('li', fields.join(' · ')));
    }
    return list;
  }
  panel.append(element('p', 'Ashby published compensation'));
  for (const tier of pay.tiers) {
    const details = element('details');
    details.append(element('summary', tier.title || 'Published pay tier'));
    if (tier.summary) details.append(element('p', tier.summary));
    if (tier.notes) details.append(element('p', tier.notes));
    if (tier.components.length) details.append(componentList(tier.components));
    panel.append(details);
  }
  if (pay.summary || pay.salary_summary || pay.summary_components.length) {
    const details = element('details');
    details.append(element('summary', 'Publisher’s pay summary'));
    for (const text of new Set([pay.summary, pay.salary_summary].filter(Boolean))) details.append(element('p', text));
    if (pay.summary_components.length) details.append(componentList(pay.summary_components));
    panel.append(details);
  }
  if (pay.incomplete) panel.append(element('p', 'Some published compensation could not be displayed. Check the original listing.', 'review-label'));
  const time = observation.observed_at;
  const observed = Number.isSafeInteger(time) && time > 0 && time <= 253402300799
    ? `Observed ${new Date(time * 1000).toISOString().slice(0, 10)} UTC. ` : '';
  panel.append(element('p', `${observed}Check which tier and pay basis apply to your offer.`, 'footnote'));
  return true;
}
/**
 * Displays supported board-published salary or tiered compensation.
 * @param {HTMLElement} panel Salary evidence region.
 * @param {object} observation Published salary range and source.
 * @param {object|null} tiered Optional tiered compensation observation.
 * @returns {boolean} Whether a supported observation was rendered.
 */
function showBoardSalary(panel, observation, tiered) {
  if (tiered) return showTieredCompensation(panel, tiered);
  const range = observation?.range;
  if (!range || (range.minimum == null && range.maximum == null)) return false;
  const board = {jobicy: 'Jobicy', lever: 'Lever'}[observation.source];
  if (!board) return false;
  const fields = [];
  if (range.minimum != null) fields.push(`minimum ${range.minimum}`);
  if (range.maximum != null) fields.push(`maximum ${range.maximum}`);
  fields.push(range.currency || 'currency unspecified', range.period || 'pay period unspecified');
  panel.append(element('p', `${board} published pay: ${fields.join(' · ')}`));
  if (range.terms) panel.append(element('p', range.terms));
  const time = observation.observed_at;
  const observed = Number.isSafeInteger(time) && time > 0 && time <= 253402300799
    ? `Observed ${new Date(time * 1000).toISOString().slice(0, 10)} UTC. ` : '';
  panel.append(element('p', `${observed}Check which location, pay components and gross or net basis apply to you.`, 'footnote'));
  return true;
}
/**
 * Builds saved Greenhouse pay evidence and the explicit refresh action.
 * @param {HTMLElement} panel Pay review region.
 * @param {object|null} observation Retained check, when available.
 * @param {object} job Displayed saved job.
 * @param {Function} reloadListing Reloads the job context after a detected change.
 * @returns {void} The check remains bound to the displayed job and reports its status.
 */
function showGreenhousePay(panel, observation, job, reloadListing) {
  const evidence = element('div');
  const button = element('button');
  button.type = 'button';
  const notice = element('p', '', 'footnote');
  notice.setAttribute('role', 'status');
  function amount(cents) {
    if (cents == null) return '';
    const digits = cents.padStart(3, '0');
    const fraction = digits.slice(-2);
    return digits.slice(0, -2) + (fraction === '00' ? '' : '.' + fraction);
  }
  function render(saved) {
    evidence.replaceChildren();
    button.textContent = saved ? 'Recheck Greenhouse pay' : 'Check Greenhouse pay';
    if (!saved) return;
    const date = new Date(saved.checked_at * 1000).toISOString().slice(0, 16).replace('T', ' ');
    evidence.append(element('p', `Greenhouse pay details · checked ${date} UTC`));
    if (!saved.pay.ranges.length && !saved.pay.incomplete) {
      evidence.append(element('p', 'Greenhouse returned no published pay ranges for this posting.'));
    }
    for (const range of saved.pay.ranges) {
      const low = amount(range.minimum_cents), high = amount(range.maximum_cents);
      const bounds = low && high ? (low === high ? low : `${low}–${high}`) : low ? `from ${low}` : high ? `up to ${high}` : '';
      evidence.append(element('p', [range.title || 'Published pay range', bounds, range.currency || 'currency unspecified'].filter(Boolean).join(' · ')));
      if (range.disclosure) {
        const details = element('details');
        details.append(element('summary', 'Employer’s pay disclosure'), element('p', range.disclosure));
        evidence.append(details);
      }
    }
    if (saved.pay.incomplete) evidence.append(element('p', 'Some published pay details could not be read. Check the original posting.', 'review-label'));
  }
  render(observation);
  button.addEventListener('click', async () => {
    if (button.getAttribute('aria-disabled') === 'true') return;
    button.setAttribute('aria-disabled', 'true');
    notice.textContent = 'Checking this posting with Greenhouse…';
    try {
      const displayed = listingEvidenceRequest(job);
      const {task_id} = await startPublicCheck(request => api('/api/greenhouse-pay/check', request), displayed);
      const result = await waitForPublicCheck(() => api('/api/greenhouse-pay/poll', {task_id}));
      if (!result) throw new Error('The pay check is still being saved. Reopen pay details to see the result.');
      if (result.status === 'changed') { await reloadListing(); return; }
      if (result.status !== 'complete') throw new Error(result.error || 'Greenhouse pay check failed.');
      const current = await api('/api/listing-salary-evidence', displayed);
      if (!current.greenhouse_pay) { await reloadListing(); return; }
      render(current.greenhouse_pay);
      notice.textContent = 'Pay check complete.';
    } catch (error) {
      if (error.code === 'listing_changed') { await reloadListing(); return; }
      notice.textContent = error.message;
    } finally { button.removeAttribute('aria-disabled'); }
  });
  panel.append(evidence, button, notice);
}
/**
 * Displays captured posting/deadline evidence with identity, supersession and URL review caveats.
 * @param {HTMLElement} panel Date evidence region.
 * @param {object} result Saved listing capture.
 * @returns {void} Original date values are not proof the role is open or closed.
 */
function showListingDateEvidence(panel,result){
 if(result.posting_source_review==='url_unverified'){
  panel.append(element('p','The saved posting URL could not be matched to the captured page. Check the role, salary and dates on the original listing.','review-label'));
  return;
 }
 if(result.posting_source_review==='identity_conflict'){
  panel.append(element('p','The capture describes a different title, employer or requisition. Compare the saved role with the original listing.','review-label'));
  return;
 }
 const posting=typeof result.posting_date_evidence==='string'?result.posting_date_evidence:'';
 const deadline=typeof result.valid_through_evidence==='string'?result.valid_through_evidence:'';
 const superseded=result.later_current_capture_at!=null;
 if(superseded&&(posting||deadline||result.salary_evidence!=null)){
  panel.append(element('p','These values came from an earlier capture. Check the current listing for updates.','review-label'));
 }
 if(!posting&&!deadline)return;
 if(result.salary_evidence==null&&result.matches_current_url!==true){
  const warning=result.matches_current_url===false
   ?'This capture is from a different URL than the current listing. Verify its dates.'
   :'The capture URL could not be compared with the current listing. Verify its dates.';
  panel.append(element('p',warning,'review-label'));
 }
 if(posting)panel.append(element('p',`Listing stated posting date: ${posting}`));
 if(deadline)panel.append(element('p',`Listing stated valid through: ${deadline}`));
 if(deadline&&!superseded&&result.matches_current_url===true&&listingDeadlinePast(deadline)){
  panel.append(element('p','The stated deadline may have passed. Check the current listing before spending time on this role.','review-label'));
 }
 const saved=Number.isSafeInteger(result.captured_at)&&result.captured_at>0&&result.captured_at<=253402300799
  ?`Captured ${new Date(result.captured_at*1000).toISOString().slice(0,10)} UTC. `
  :'Capture date unavailable. ';
 panel.append(element('p',`${saved}These are original listing values, not proof that the role is open or closed. Verify dates and timezone with the employer.`,'footnote'));
}
/**
 * Formats a choice-advice refusal or inconclusive-model notice.
 * @param {string} reason Advisory reason code.
 * @returns {string} Manual-review message.
 */
function choiceAdviceAbstentionMessage(reason){if(reason==='model_abstained')return 'The local model did not select an option. Review the answer and visible choices.';if(reason==='verification_inconclusive')return 'A second model check could not confirm the proposed option. Review the answer and visible choices.';return 'No option could be suggested. Review the answer and visible choices.';}
/**
 * Displays all form review reasons, grouping multiple ordinary custom-control warnings without hiding major obstruction notices.
 * @param {HTMLElement} panel Review warning region.
 * @param {string[]} reasons Retained manual-review reasons.
 * @returns {void} Grouped reasons remain individually expandable.
 */
function appendFormReviewReasons(panel,reasons){const prefixes=['a required custom control needs manual review: ','a custom control needs manual review: '],grouped=reasons.filter(reason=>typeof reason==='string' && prefixes.some(prefix=>reason.startsWith(prefix)) && reason!=='a custom control needs manual review: A dialog covers a form field; resolve it in the visible browser, then inspect again' && reason!=='a custom control needs manual review: A field may be obscured, clipped or transparent; check overlays and the visible browser');let inserted=false;for(const reason of reasons){if(grouped.length>3 && grouped.includes(reason)){if(!inserted){const box=document.createElement('details');box.className='review-label';box.append(element('summary',`${grouped.length} custom-control warnings — expand to review`));for(const item of grouped)box.append(element('p',item,'review-label'));panel.append(box);inserted=true;}continue;}panel.append(element('p',reason,'review-label'));}}
/**
 * Removes duplicate model review reasons already shown on their sensitive fields.
 * @param {object} result Inspected fields and manual-review inventory.
 * @returns {string[]} Remaining form-level review reasons.
 */
function visibleFormReviewReasons(result){const fields=Array.isArray(result.fields)?result.fields:[],selectors=Array.isArray(result.model_review_selectors)?result.model_review_selectors:[],shown=new Set(fields.filter(field=>field.sensitive&&selectors.includes(field.selector)).map(field=>`Model flagged a field for manual review: ${field.label}`));return (Array.isArray(result.manual_review)?result.manual_review:[]).filter(reason=>!shown.has(reason));}
/**
 * Builds a manual saved-value picker for an eligible text editor, including scoped history references.
 * @param {object} profile Candidate profile.
 * @param {HTMLElement} input Answer editor.
 * @param {object} field Captured field metadata.
 * @param {string} sessionId Current review session for history-value lookup.
 * @returns {HTMLElement|null} Picker or null when the field or values are ineligible.
 */
function profileValuePicker(profile,input,field,sessionId){
 if(!['text','email','text_area'].includes(field.field_type)||field.sensitive||!profile||typeof profile!=='object')return null;
 const names=[['full_name','Full name'],['preferred_name','Preferred name'],['first_name','First name'],['last_name','Last name'],['email','Email'],['phone','Complete phone number'],['phone_national','National phone number'],['phone_country_code','Phone calling code'],['phone_extension','Phone extension'],['address','Street address'],['address_line1','Address line 1'],['address_line2','Address line 2'],['address_line3','Address line 3'],['city','City'],['region','State or region'],['postal_code','Postal code'],['country','Country'],['linkedin','LinkedIn URL'],['website','Portfolio URL']];
 const available=names.filter(([key])=>typeof profile[key]==='string'&&profile[key].trim()&&profile[key].length<=2000).map(([key,label])=>[key,label,profile[key]]);
 available.push(...(globalThis.CandidateHistory?.choices(profile)||[]));
 if(!available.length)return null;
 const row=element('div','','profile-value-picker'),select=document.createElement('select'),button=element('button','Use saved value');
 select.setAttribute('aria-label',`Saved profile value for ${field.label}`);select.append(new Option('Choose a saved profile field',''));
 for(const [key,label] of available)select.append(new Option(label,key));
 button.type='button';button.addEventListener('click',async()=>{const selected=available.find(([key])=>key===select.value);if(!selected){notify('Choose a saved profile field first');return;}const key=select.value,baseline=input.value;button.disabled=true;try{let value=selected[2],source=null;if(sessionId&&key.startsWith('history:')){const parts=key.split(':');const resolved=await api('/api/form/history-value',{session_id:sessionId,selector:field.selector,entry_id:parts[1],component:parts[2]});value=resolved.value?.text??resolved.value?.date;source=resolved.history_source;if(typeof value!=='string'||!source||source.entry_id!==parts[1]||source.component!==parts[2]||typeof source.source_sha256!=='string')throw Error('The saved history value could not be linked; inspect again.');if(input.value!==baseline||select.value!==key)throw Error('Your answer or source selection changed. Your edits were kept.');}delete input._draftId;delete input._letterDraftId;input._updateLetterLink?.();input.value=value;input.dispatchEvent(new Event('input',{bubbles:true}));if(source)linkFormHistorySource(input,source,value);input.focus();}catch(error){notify(error.message);}finally{button.disabled=false;}});
 row.append(select,button,element('p','Choose the value yourself and check that it answers this question.','footnote'));return row;
}
let recaptureFollowing = false;
const formRecaptureKey = 'waypoint-form-recapture';
const formRecaptureSeenKey = 'waypoint-form-recapture-seen';

/**
 * Reads an identified capture without issuing another browser operation.
 * @param {unknown} value Candidate receipt with a task and review session.
 * @returns {{task: string, session: string}|null} The receipt when both IDs are usable.
 */
function formRecaptureReceipt(value) {
  return typeof value?.task === 'string' && value.task.trim()
    && typeof value.session === 'string' && value.session.trim() ? value : null;
}

/** @returns {{task: string, session: string}|null} The current tab's valid capture receipt. */
function savedFormRecapture() {
  try {
    const saved = formRecaptureReceipt(JSON.parse(sessionStorage.getItem(formRecaptureKey) || 'null'));
    if (saved) return saved;
  } catch (_) {}
  sessionStorage.removeItem(formRecaptureKey);
  return null;
}

/**
 * Reads a pending capture or the most recent unseen result from the current owner.
 * @param {string|null} sessionId Review selected for a new capture, when present.
 * @returns {Promise<{task: string, session: string}|null>} Work available to collect.
 */
async function readFormRecapture(sessionId) {
  const reply = await api('/api/form/recapture-pending', {});
  if (typeof reply?.active !== 'boolean') throw new Error('The pending page capture reply was incomplete.');
  const current = reply.active ? reply : reply.last;
  if (!reply.active && current == null) return null;
  const receipt = formRecaptureReceipt({task: current?.task_id, session: current?.session_id});
  if (!receipt) throw new Error('The pending page capture reply was incomplete.');
  if (reply.active) return receipt;
  const unseen = receipt.task !== sessionStorage.getItem(formRecaptureSeenKey);
  return unseen && (!sessionId || receipt.session === sessionId) ? receipt : null;
}

/**
 * Retires a receipt only if the tab still holds that exact capture.
 * @param {{task: string, session: string}} receipt Capture to retire.
 * @returns {void}
 */
function clearFormRecapture(receipt) {
  const saved = savedFormRecapture();
  if (saved?.task === receipt.task && saved.session === receipt.session) sessionStorage.removeItem(formRecaptureKey);
}

/**
 * Collects one capture and renders its verified result or recorded uncertainty.
 * @param {{task: string, session: string}} receipt Exact capture and review session.
 * @param {HTMLElement} output Destination for the result.
 * @returns {Promise<void>} Resolves after rendering an identified terminal reply.
 */
async function followFormRecapture(receipt, output) {
  let result;
  do {
    await new Promise(resolve => setTimeout(resolve, 700));
    result = await api('/api/form/recapture-status', {task_id: receipt.task});
  } while (result?.status === 'running');

  const checks = ['fields_verified', 'attachments_verified', 'page_verified', 'context_current', 'event_saved'];
  const complete = result?.status === 'complete' && typeof result.captured === 'boolean'
    && checks.every(check => typeof result[check] === 'boolean');
  const uncertain = result?.status === 'uncertain' && typeof result.error === 'string' && result.error.trim();
  if (result?.session_id !== receipt.session || (!complete && !uncertain)) {
    throw new Error('The page capture status reply was incomplete or did not match this review.');
  }

  clearFormRecapture(receipt);
  sessionStorage.setItem(formRecaptureSeenKey, receipt.task);
  if (uncertain) {
    output.replaceChildren(element('p', result.error, 'review-label'));
    return;
  }
  const text = result.captured ? 'Page capture saved to the attempt record.' : 'Page capture remained incomplete.';
  const guidance = typeof result.guidance === 'string' && result.guidance.trim()
    ? result.guidance : 'Inspect the live page and saved images. Capture does not prove correctness or submission.';
  output.replaceChildren(element('p', text, 'review-label'), element('p', guidance, 'footnote'));
  if (checks.some(check => !result[check])) {
    output.append(element('p', 'Some field, attachment, page, context or record checks did not complete; review the session manually.', 'review-label'));
  }
}

/**
 * Owns admission and collection while a capture read is in progress.
 * @param {() => HTMLElement} showOutput Shows the destination when work begins.
 * @param {string|null} [sessionId=null] A review to capture. Startup recovery passes no session.
 * @returns {Promise<boolean>} Whether a capture was collected.
 */
async function runFormRecapture(showOutput, sessionId = null) {
  if (recaptureFollowing) throw new Error('A recapture is already being checked');
  recaptureFollowing = true;
  let checkReview = false;
  let receipt = null;
  try {
    receipt = savedFormRecapture() || await readFormRecapture(sessionId);
    if (sessionId && receipt && receipt.session !== sessionId) {
      throw new Error('Another review session has a capture pending');
    }
    if (!receipt && !sessionId) return false;
    const output = showOutput();
    checkReview = true;
    if (!receipt) {
      const started = await api('/api/form/recapture-start', {session_id: sessionId});
      receipt = formRecaptureReceipt({task: started?.task_id, session: sessionId});
      if (!receipt) throw new Error('The page capture start reply was incomplete.');
    }
    sessionStorage.setItem(formRecaptureKey, JSON.stringify(receipt));
    await followFormRecapture(receipt, output);
    return true;
  } catch (error) {
    if (receipt && error.message === 'Recapture not found') clearFormRecapture(receipt);
    throw error;
  } finally {
    if (checkReview) await recoverReviewSession().catch(() => {});
    recaptureFollowing = false;
  }
}

/**
 * Creates a capture control for the displayed review.
 * @param {string} sessionId The exact review this control can capture.
 * @returns {HTMLElement} The control and its status region.
 */
function recaptureControl(sessionId) {
  const box = element('div', '', 'answer-draft');
  const button = element('button', 'Capture current page again');
  const output = element('div');
  output.setAttribute('aria-live', 'polite');
  button.type = 'button';
  button.addEventListener('click', async () => {
    button.disabled = true;
    output.replaceChildren(element('p', 'Capturing the current page in the background…', 'footnote'));
    try {
      await runFormRecapture(() => output, sessionId);
    } catch (error) {
      output.replaceChildren(element('p', `Capture needs review: ${error.message} Use this control again to check the capture.`, 'review-label'));
    } finally {
      button.disabled = false;
    }
  });
  box.append(button, element('p', 'Save bounded page segments to the current attempt. The site may change while capturing; manual review remains required.', 'footnote'), output);
  return box;
}

/** @returns {Promise<void>} Presents and follows a restored capture without starting another. */
async function recoverFormRecapture() {
  const box = element('div', '', 'answer-draft');
  const output = element('div');
  output.setAttribute('aria-live', 'polite');
  const show = () => {
    if (!box.isConnected) document.querySelector('#session-recovery').before(box);
    output.replaceChildren(element('p', 'Recovering a pending page capture…', 'footnote'));
    return output;
  };
  const retry = element('button', 'Retry page capture status');
  retry.type = 'button';
  retry.hidden = true;
  const recover = async () => {
    retry.hidden = true;
    try {
      if (!await runFormRecapture(show) && box.isConnected) {
        output.replaceChildren(element('p', 'No page capture is available to recover.', 'review-label'));
      }
    } catch (error) {
      show().replaceChildren(element('p', `Could not recover page capture: ${error.message}`, 'review-label'));
      retry.hidden = false;
    }
  };
  retry.addEventListener('click', recover);
  box.append(output, retry);
  await recover();
}
const formAnswerKey = 'waypoint-form-answer';
let formAnswerFollowing = false;

/** @returns {{task: string, label?: string, session?: string, selector?: string}|null} The tab's answer receipt, including older unbound receipts. */
function savedFormAnswer() {
  try {
    const saved = JSON.parse(sessionStorage.getItem(formAnswerKey) || 'null');
    const hasId = value => typeof value === 'string' && value.trim();
    if (hasId(saved?.task) && ((saved.session == null && saved.selector == null)
        || (hasId(saved.session) && hasId(saved.selector)))) return saved;
  } catch (_) {}
  sessionStorage.removeItem(formAnswerKey);
  return null;
}

/**
 * Clears the receipt only if it still belongs to the answer being collected.
 * @param {{task: string, session?: string, selector?: string}} receipt Expected answer task and field binding.
 * @returns {void}
 */
function clearFormAnswer(receipt) {
  const saved = savedFormAnswer();
  if (saved?.task === receipt.task && saved.session === receipt.session && saved.selector === receipt.selector) {
    sessionStorage.removeItem(formAnswerKey);
  }
}

/**
 * Collects a saved answer or starts one for the chosen live field.
 * @param {string|null} [sessionId=null] Review selected for a new answer, if any.
 * @param {{selector: string, label: string}|null} [field=null] Field selected in the live review.
 * @param {() => boolean} [stillVisible] Whether a live destination still exists.
 * @returns {Promise<{receipt: object, outcome: object}|null>} The exact answer, or null when collection yields.
 */
async function collectFormAnswer(sessionId = null, field = null, stillVisible = () => true) {
  if (formAnswerFollowing) throw new Error('An answer is already being checked');
  let receipt = savedFormAnswer();
  if (!receipt && !field) return null;
  if (receipt && field && (receipt.session !== sessionId || receipt.selector !== field.selector)) {
    throw new Error('Finish or recover the pending answer first');
  }
  formAnswerFollowing = true;
  let startError;
  try {
    if (!receipt) {
      const requestId = newDraftRequestId();
      receipt = {task: `form-answer-${requestId}`, session: sessionId, selector: field.selector, label: field.label};
      sessionStorage.setItem(formAnswerKey, JSON.stringify(receipt));
      try {
        await api('/api/form/answer-start', {session_id: sessionId, selector: field.selector, request_id: requestId});
      } catch (error) {
        if (error.httpStatus >= 400 && error.httpStatus < 500 && error.httpStatus !== 408) {
          clearFormAnswer(receipt);
          throw error;
        }
        // The response may have been lost after admission. Read our ID without another start.
        startError = error;
      }
    }

    let outcome;
    do {
      await new Promise(resolve => setTimeout(resolve, 1000));
      if (!stillVisible()) return null;
      outcome = await api('/api/form/answer-status', {task_id: receipt.task,
        ...(receipt.session == null ? {} : {session_id: receipt.session, selector: receipt.selector})});
      if (!stillVisible()) return null;
    } while (outcome?.status === 'running');

    const matches = receipt.session == null
      || (outcome?.session_id === receipt.session && outcome?.selector === receipt.selector);
    if (outcome?.status === 'failed' && (matches || (!outcome.session_id && !outcome.selector))) {
      clearFormAnswer(receipt);
      throw new Error(outcome.error || 'Draft failed');
    }
    const answer = outcome?.answer;
    if (outcome?.status !== 'complete' || !matches || typeof answer?.text !== 'string' || !answer.text.trim()
        || !Array.isArray(answer.sources) || answer.sources.some(item => typeof item !== 'string')) {
      throw new Error('The answer status reply was incomplete or did not match this field.');
    }
    clearFormAnswer(receipt);
    return {receipt, outcome};
  } catch (error) {
    if (receipt && error.message === 'Answer draft not found') {
      clearFormAnswer(receipt);
      if (startError) throw startError;
    }
    throw error;
  } finally {
    formAnswerFollowing = false;
  }
}

/**
 * Creates an advisory action for a reviewed checkbox.
 * @param {string} sessionId Current review session.
 * @param {{selector: string, label: string}} field Checkbox descriptor.
 * @returns {HTMLElement} The evidence action and its read-only output.
 */
function checkboxEvidenceControl(sessionId, field) {
  const box = element('div', '', 'answer-draft');
  const button = element('button', 'Review qualification evidence');
  const output = element('div');
  output.setAttribute('aria-live', 'polite');
  button.type = 'button';
  button.addEventListener('click', async () => {
    button.disabled = true;
    output.replaceChildren(element('p', 'Checking reviewed qualifications locally…', 'footnote'));
    try {
      const collected = await collectFormAnswer(sessionId, field);
      if (!collected) return;
      const answer = collected.outcome.answer;
      output.replaceChildren(element('p', answer.text),
        element('p', 'Review the question and every cited qualification. This advice does not select or fill the checkbox.', 'review-label'));
      for (const source of answer.sources) output.append(element('p', `Source: ${source}`, 'footnote'));
      showAnswerEvidence(output, answer);
    } catch (error) {
      const message = error.message === 'The model returned no answer; review this question manually'
        ? 'No explanation was returned. This does not establish that you lack the qualification; review the question and your evidence manually.'
        : `Evidence review unavailable: ${error.message}`;
      output.replaceChildren(element('p', message, 'review-label'));
    } finally {
      button.disabled = false;
    }
  });
  box.append(button, output);
  return box;
}
/**
 * Explains why an inspected field requires review or manual input.
 * @param {object} field Captured field and sensitivity metadata.
 * @param {object} result Current review session and visibility.
 * @returns {string} Field-specific notice including hidden-browser caveat.
 */
function formFieldManualNotice(field,result){const browserHint=result.visible===false?' This browser is hidden; close this review and inspect again with a visible browser to enter it manually. Page changes may not be retained.':'';if(field.sensitive && Array.isArray(result.model_review_selectors) && result.model_review_selectors.includes(field.selector))return `${field.label}: This field needs additional review. Check and answer it in the browser if appropriate.${browserHint}`;if(field.sensitive)return `${field.label}: This field requires manual handling in the browser.${browserHint}`;return `${field.label}: ${field.required?`Needs an answer in the browser.${browserHint}`:'Not mapped'}`;}
/**
 * Checks whether the review result permits the UI to offer the existing reviewed-fill action.
 * @param {object} result Captured review warnings.
 * @returns {boolean} False for missing inventory or the listed blocking warnings; not an authorization grant.
 */
function formAllowsFill(result){return Array.isArray(result.manual_review) && !result.manual_review.includes('captcha present') && !result.manual_review.includes('ambiguous form controls need manual review') && !result.manual_review.includes('The application changed during inspection; this view is informational only. Inspect again before filling.');}
/**
 * Checks whether an editor suggestion should be initially selected.
 * @param {string} selector Captured field selector.
 * @param {string[]} repeated Selectors with repeated-answer context.
 * @returns {boolean} False for fields found in the repeated selector list.
 */
function preselectFormSuggestion(selector,repeated){return !Array.isArray(repeated) || !repeated.includes(selector);}
/**
 * Checks whether a hidden review with sensitive fields or review warnings needs a visible browser.
 * @param {object} result Captured review result.
 * @returns {boolean} Whether visible-browser handling is needed.
 */
function formRequiresVisibleBrowser(result){return result.visible===false && ((result.fields || []).some(field=>field.sensitive) || (result.manual_review || []).length>0);}
/**
 * Checks whether the current review may already have attempted filling.
 * @param {object} result Review session receipt.
 * @returns {boolean} Conservatively true unless filling is explicitly known not to have been attempted.
 */
function formMayHavePriorFill(result){return result.fill_attempted!==false;}

/**
 * Closes the exact review through its owner and verifies the acknowledgement.
 * @param {string} sessionId Review the user chose to close.
 * @returns {Promise<void>} Resolves after the owner acknowledges the close.
 * @throws {Error} The request failed or its acknowledgement was incomplete.
 */
async function closeFormReviewSession(sessionId) {
  const result = await api('/api/form/close', {session_id: sessionId});
  if (result?.ok !== true) throw new Error('The form close reply was incomplete.');
}

/**
 * Hands a closed review off to a new visible inspection for the same saved job.
 * @param {string} jobId Saved job to inspect again.
 * @param {string} sessionId Current review to close first.
 * @param {() => void} onClosed Updates the current preview after the acknowledged close.
 * @param {boolean} [sourceRoute=false] Preserve the publisher's application route.
 * @returns {Promise<void>} Resolves after collecting the visible inspection.
 */
async function reopenVisibleFormReview(jobId, sessionId, onClosed, sourceRoute = false) {
  await closeFormReviewSession(sessionId);
  onClosed();
  const task = await startFormReview('/api/form/inspect-start', {id: jobId, visible: true,
    require_no_session: true, ...(sourceRoute ? {source_application: true} : {})}, jobId);
  await followFormInspection(task, jobId);
}
/**
 * Calculates the weighted midpoint and lower/upper score bounds for a valid hypothetical rubric.
 * @param {object[]} rubric One to twelve criteria with supported importance and judgment.
 * @returns {object|null} Integer score and bounds, or null for invalid inputs.
 */
function fitRubricScore(rubric){if(!Array.isArray(rubric)||!rubric.length||rubric.length>12)return null;let total=0,supported=0,unknown=0;for(const item of rubric){const weight=item.importance==='required'?3:item.importance==='preferred'?1:0;if(!weight||!['supported','unknown','contradicted'].includes(item.status))return null;total+=weight;if(item.status==='supported')supported+=weight;else if(item.status==='unknown')unknown+=weight;}const round=(n,d)=>Math.floor((n*100+Math.floor(d/2))/d);return {score:round(supported*2+unknown,total*2),lower:round(supported,total),upper:round(supported+unknown,total)};}
/**
 * Creates two disjoint exact excerpt criteria from one original criterion.
 * @param {object} item Original criterion.
 * @param {string} first First selected excerpt.
 * @param {string} second Second selected excerpt.
 * @returns {object[]|null} Two inherited criteria with unknown judgment, or null if invalid/overlapping.
 */
function fitSplitItems(item,first,second){if(typeof item.excerpt!=="string"||typeof first!=="string"||typeof second!=="string")return null;first=first.trim();second=second.trim();if(!first||!second||first===second||!item.excerpt.includes(first)||!item.excerpt.includes(second))return null;const a=item.excerpt.indexOf(first),b=item.excerpt.lastIndexOf(second),c=item.excerpt.indexOf(second),d=item.excerpt.lastIndexOf(first);if(!(a+first.length<=b||c+second.length<=d))return null;return [first,second].map(excerpt=>({...item,excerpt,status:'unknown'}));}
/**
 * Builds temporary criterion-split editors for the reviewed calculation.
 * @param {object} item Original criterion.
 * @param {Function} update Refreshes the scenario when input changes.
 * @returns {object} Disclosure and item getter returning null when closed, false for invalid or the split criteria.
 */
function fitSplitControls(item,update){const box=element('details','','fit-split'),summary=element('summary','Split this criterion for this calculation');box.append(summary,element('p','Enter two separate exact excerpts from this criterion. Each inherits its importance; choose a judgment for each. Closing this section restores the original criterion.','footnote'));const parts=[];for(let i=1;i<=2;i++){const label=element('label',`Part ${i} excerpt`),input=document.createElement('input'),statusLabel=element('label',`Part ${i} judgment`),select=document.createElement('select');input.setAttribute('type','text');input.setAttribute('aria-label',`Part ${i} excerpt for ${item.excerpt}`);input.maxLength=800;select.setAttribute('aria-label',`Part ${i} judgment for ${item.excerpt}`);for(const status of ['unknown','supported','contradicted']){const option=element('option',status);option.value=status;select.append(option);}select.value='unknown';label.append(input);statusLabel.append(select);box.append(label,statusLabel);input.addEventListener('input',update);select.addEventListener('change',update);parts.push({input,select});}box.addEventListener('toggle',update);return {box,items(){if(!box.open)return null;const result=fitSplitItems(item,parts[0].input.value,parts[1].input.value);if(!result)return false;return result.map((part,index)=>({...part,status:parts[index].select.value}));}};}
/**
 * Displays retained prior reviewed scenarios as historical evidence.
 * @param {HTMLElement} panel Review history region.
 * @param {object[]} history Saved previous assessment reviews.
 * @param {number} omitted Count of older reviews not retained.
 * @returns {void} Does not change the current score.
 */
function showFitReviewHistory(panel,history,omitted){if(!Array.isArray(history)||!history.length)return;const box=element('details','','fit-review-history');box.append(element('summary',`Previous reviewed scenarios (${history.length})`),element('p','These reviews belong to earlier assessments. They are historical and do not affect the current score; the job or your qualifications may have changed.','review-label'));if(Number.isInteger(omitted)&&omitted>0)box.append(element('p',`${omitted} older reviews are not retained.`, 'footnote'));for(const entry of history){const review=entry.review || {},items=Array.isArray(entry.rubric)?entry.rubric:[],decisions=Array.isArray(review.decisions)?review.decisions:[];const date=Number.isSafeInteger(review.reviewed_at)&&review.reviewed_at>0?new Date(review.reviewed_at*1000).toLocaleDateString():'Date unavailable';box.append(element('p',`${date} · ${Number.isInteger(review.score)?`${review.score}% reviewed scenario`:'Score unavailable'} · model ${typeof entry.model==='string'?entry.model:'unknown'}`));items.forEach((item,index)=>{const decision=decisions[index];box.append(element('p',`${item.excerpt || 'Criterion unavailable'} · ${decision?.importance || 'importance unavailable'} · ${decision?.status || 'judgment unavailable'}`,'footnote'));});}panel.append(box);}
/**
 * Describes whether the submitted listing and writing-instruction character coverage was complete.
 * @param {object} c Input coverage counts and sampling mode.
 * @returns {string} Unavailable, inconsistent or partial-input notice, or empty text for complete coverage.
 */
function fitInputCoverageNotice(c){if(!c || !['listing_used_chars','listing_total_chars','instructions_used_chars','instructions_total_chars'].every(key=>Number.isSafeInteger(c[key])&&c[key]>=0))return 'Input coverage is unavailable; review the full job and instructions.';if(c.listing_used_chars>c.listing_total_chars||c.instructions_used_chars>c.instructions_total_chars)return 'Input coverage is inconsistent; review the full job and instructions.';if(c.listing_used_chars===c.listing_total_chars&&c.instructions_used_chars===c.instructions_total_chars)return '';const sampling=c.listing_used_chars<c.listing_total_chars&&['beginning_middle_end','evenly_spaced'].includes(c.listing_sampling)?' The job input samples spaced passages from the beginning to the end; text between those passages was omitted.':'';return `Partial inputs: supplied ${c.listing_used_chars} of ${c.listing_total_chars} job characters and ${c.instructions_used_chars} of ${c.instructions_total_chars} instruction characters to the assessment.${sampling} The range does not account for omitted text; review the full sources.`;}
/**
 * Formats valid reviewed job-criteria and preference score ranges separately.
 * @param {object} review Saved reviewed scenario.
 * @returns {string} Reviewed breakdown or empty text for absent valid dimensions.
 */
function reviewedDimensionText(review){const dims=review?.dimensions;if(!dims || typeof dims!=='object')return '';const parts=[];for(const [key,label] of [['job_requirements','Job criteria'],['user_preferences','Your preferences']]){const item=dims[key],range=item?.score_range;if(!Number.isInteger(item?.criteria)||item.criteria<1||!Number.isInteger(item.score)||item.score<0||item.score>100||!Number.isInteger(range?.lower)||!Number.isInteger(range?.upper)||range.lower<0||range.upper>100||range.lower>item.score||range.upper<item.score)continue;parts.push(`${label}: ${item.score}% (${range.lower}–${range.upper}% range, ${item.criteria} ${item.criteria===1?'criterion':'criteria'})`);}return parts.length?`Reviewed breakdown — ${parts.join(' · ')}. This covers only the criteria shown, not omitted requirements.`:'';}
/**
 * Builds the explicit rubric review and hypothetical split controls for the current assessment.
 * @param {object[]} rubric Original advisory criteria.
 * @param {object} reviewContext Optional job, revision, saved review and completion callback.
 * @returns {HTMLDetailsElement|null} Review disclosure or null for an invalid rubric.
 */
function fitReviewControls(rubric,reviewContext){if(!fitRubricScore(rubric))return null;let revision=reviewContext?.revision;const saved=reviewContext?.review?.decisions;const box=element('details','','fit-review'),summary=element('summary','Review this estimate'),result=element('p','','footnote'),saveStatus=element('p','','footnote');box.append(summary,element('p','Change a judgment or importance, exclude a criterion, or split a grouped criterion to see its effect. Required criteria have three times the weight of preferred criteria. Your saved review appears beside the unchanged AI estimate on the job badge. Split scenarios are temporary. Check the original listing and qualifications.','footnote'));const selections=[],importances=[],splits=[];for(let index=0;index<rubric.length;index++){const item=rubric[index],prior=Array.isArray(saved)?saved[index]:null,label=element('label',`${item.source}: ${item.excerpt}`),select=document.createElement('select'),importanceLabel=element('label','Importance'),importance=document.createElement('select');select.setAttribute('aria-label',`Judgment for ${item.excerpt}`);for(const status of ['supported','unknown','contradicted','exclude']){const option=element('option',status);option.value=status;select.append(option);}select.value=['supported','unknown','contradicted','exclude'].includes(prior?.status)?prior.status:item.status;importance.setAttribute('aria-label',`Importance for ${item.excerpt}`);for(const level of ['required','preferred']){const option=element('option',level);option.value=level;importance.append(option);}importance.value=['required','preferred'].includes(prior?.importance)?prior.importance:item.importance;label.append(select);importanceLabel.append(importance);box.append(label,importanceLabel);selections.push(select);importances.push(importance);const split=item.source==='listing'?fitSplitControls(item,update):null;splits.push(split);if(split){split.box.addEventListener('toggle',()=>{select.disabled=split.box.open;});box.append(split.box);}}function update(){const items=[];for(let i=0;i<rubric.length;i++){const split=splits[i]?.items();if(split===false){result.textContent='Enter two separate exact excerpts from the original criterion to calculate the split.';return;}if(split){items.push(...split.map(part=>({...part,importance:importances[i].value})));continue;}if(selections[i].value!=='exclude')items.push({...rubric[i],status:selections[i].value,importance:importances[i].value});}const calculated=fitRubricScore(items);result.textContent=calculated?calculated.lower===0&&calculated.upper===100?'Review scenario: insufficient evidence · 0–100% range':`Review scenario: ${calculated.score}% · ${calculated.lower}–${calculated.upper}% range`:'Review scenario unavailable (select 1–12 criteria).';}for(const select of [...selections,...importances])select.addEventListener('change',()=>{update();if(reviewContext?.jobId && revision)saveStatus.textContent='Changes are not saved.';});update();box.append(result);if(reviewContext?.jobId && revision){const save=element('button','Save reviewed scenario');save.type='button';save.addEventListener('click',async()=>{if(splits.some(split=>split?.box.open)){saveStatus.textContent='Close split scenarios before saving; split changes are temporary.';return;}if(!window.confirm('Have you reviewed these judgments and weights against the job and your qualifications?'))return;save.disabled=true;try{const decisions=selections.map((select,index)=>({status:select.value,importance:importances[index].value}));const response=await api('/api/fit/review',{id:reviewContext.jobId,revision,decisions,reviewed:true});revision=response.review_revision;if(reviewContext.onSaved)reviewContext.onSaved(response.user_review);saveStatus.textContent=`Saved reviewed scenario: ${response.user_review.score}% · ${response.user_review.score_range.lower}–${response.user_review.score_range.upper}% range. The AI badge is unchanged. ${reviewedDimensionText(response.user_review)}`;}catch(error){saveStatus.textContent=error.message;}finally{save.disabled=false;}});box.append(save,saveStatus);if(Array.isArray(saved))saveStatus.textContent=`Your saved review is loaded. A new AI assessment moves it into review history. Changes here remain unsaved until you save again. ${reviewedDimensionText(reviewContext.review)}`;}return box;}
/**
 * Updates the badge and its selected-job mirror when retained.
 * @param {HTMLElement} badge Original fit badge.
 * @param {string} text Already formatted badge text.
 * @returns {void} Makes affected badges visible.
 */
function showFitBadge(badge,text){badge.textContent=text;badge.hidden=false;if(badge._selectedMirror){badge._selectedMirror.textContent=text;badge._selectedMirror.hidden=false;}}
/**
 * Classifies a visual comparison using current freshness, unique observations and matching live-value evidence.
 * @param {object} item Expected comparison target.
 * @param {object[]} expected Expected comparison inventory.
 * @param {object[]} observations Transcribed image observations.
 * @param {boolean} allFresh Whether all captured observations stayed current.
 * @param {object[]} segmentComparisons Optional native detail comparisons.
 * @returns {string} Observed match, discrepancy or explicit unconfirmed/ambiguous status.
 */
function visualComparisonStatus(item,expected,observations,allFresh,segmentComparisons=[]){
 if(!allFresh)return 'capture changed or freshness could not be confirmed';
 if(item.ambiguous===true)return 'not uniquely observed';
 const {same,matches,checks}=visualFieldEvidence(item,expected,observations,segmentComparisons);
 if(checks.some(check=>check.dom_status==='unconfirmed'))return 'live field value not confirmed';
 if(same.length!==1||matches.length!==1)return 'not uniquely observed';
 const nativeMatch=checks.some(check=>check.status==='matches_transcription'&&check.dom_status==='matches'&&check.normalization?.method==='native_display'&&['month','time','date_time_local'].includes(check.normalization.field_type)&&check.normalization.visible_value===matches[0].visible_value&&check.normalization.canonical_value===item.expected);
 return matches[0].visible_value===item.expected||nativeMatch?(checks.some(check=>check.dom_status==='matches')?'transcription and live value match reviewed answer':'live field value not confirmed'):'transcription differs from reviewed answer';
}
/**
 * Groups expected labels, image observations and same-value detail checks for one comparison.
 * @param {object} item Expected target label and value.
 * @param {object[]} expected Expected comparison inventory.
 * @param {object[]} observations Visual observations.
 * @param {object[]} segmentComparisons Optional retained detail comparisons.
 * @returns {object} Matching expected items, observed items and checks.
 */
function visualFieldEvidence(item,expected,observations,segmentComparisons=[]){
 const normalize=label=>label.replace(/[\u0009-\u000d\u0020\u0085\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000]+/g,' ').replace(/^ | $/g,'').toLowerCase(),label=normalize(item.label),leaf=label.split('—').at(-1).trim(),same=expected.filter(other=>{const name=normalize(other.label);return label.includes('—')?(name===label||(!name.includes('—')&&name===leaf)):name.split('—').at(-1).trim()===leaf;}),matches=observations.filter(other=>{const name=normalize(other.label);return name===label||(!label.includes('—')&&name.includes('—')&&name.split('—').at(-1).trim()===label);}),checks=[item,...segmentComparisons.filter(other=>normalize(other.label)===label && other.expected===item.expected)];
 return {same,matches,checks};
}
/**
 * Resolves a uniquely labelled retry field only among eligible selector options.
 * @param {object[]} fields Captured fields.
 * @param {Iterable} available Available retry options.
 * @param {string} label Expected field label.
 * @returns {string|null} Unique eligible selector or null.
 */
function visualRetrySelector(fields,available,label){if(!Array.isArray(fields)||typeof label!=='string')return null;const allowed=new Set(Array.from(available || [],option=>option.value)),matches=fields.filter(field=>field&&field.label===label&&typeof field.selector==='string'&&allowed.has(field.selector));return matches.length===1?matches[0].selector:null;}
/**
 * Selects bounded field-review candidates only when the current comparison inventory remains unambiguous.
 * @param {object[]} expected Expected comparison inventory.
 * @param {object[]} observations Visual observations.
 * @param {boolean} allFresh Whether captured observations remained current.
 * @param {boolean} coverage Whether required coverage was established.
 * @param {object[]} segmentComparisons Retained detail checks.
 * @param {object[]} fields Captured fields.
 * @param {Iterable} available Eligible retry options.
 * @returns {object} Up to three distinct selectors and remaining/total counts; empty when evidence is insufficient.
 */
function visualAutoRetryCandidates(expected,observations,allFresh,coverage,segmentComparisons,fields,available){
 const empty={selectors:[],remaining:0,total:0};
 if(!allFresh||coverage!==true||!Array.isArray(expected)||!expected.length)return empty;
 const checks=expected.map(item=>{
  const status=visualComparisonStatus(item,expected,observations,allFresh,segmentComparisons),evidence=visualFieldEvidence(item,expected,observations,segmentComparisons);
  const missing=status==='not uniquely observed'&&item.ambiguous!==true&&item.status==='unobserved'&&evidence.same.length===1&&evidence.matches.length===0&&evidence.checks.every(check=>check.status==='unobserved'&&check.ambiguous!==true&&check.dom_status!=='unconfirmed');
  return {item,status,missing};
 });
 if(checks.some(check=>!check.missing&&!['transcription differs from reviewed answer','transcription and live value match reviewed answer'].includes(check.status)))return empty;
 const unresolved=checks.filter(check=>check.missing||check.status==='transcription differs from reviewed answer'),selectors=unresolved.map(check=>visualRetrySelector(fields,available,check.item.label));
 if(selectors.some(selector=>!selector)||new Set(selectors).size!==selectors.length)return empty;
 return {selectors:selectors.slice(0,3),remaining:Math.max(0,selectors.length-3),total:selectors.length};
}
/**
 * Formats a retained comparison result without presenting old observations as current.
 * @param {object} item Saved comparison and native readback state.
 * @returns {string} Historical comparison notice.
 */
function recoveredVisualComparisonLabel(item){if(item?.dom_status==='unconfirmed')return 'live field value was not confirmed; inspect it manually';if(item?.status==='matches_transcription'&&item?.dom_status==='matches')return 'transcription and live field value matched at the time of the check';if(item?.status==='matches_transcription')return 'transcription matched; live field value was not confirmed';if(item?.status==='differs_from_transcription')return 'transcription differed from the reviewed answer';if(item?.status==='unobserved')return 'not uniquely observed or not confirmed';return 'comparison unavailable';}
/**
 * Checks whether visual review reported a discrepancy or unconfirmed live value.
 * @param {object} review Visual review result.
 * @returns {boolean} Whether manual-review queue refresh is needed.
 */
function visualReviewNeedsQueueRefresh(review){return Array.isArray(review?.comparisons) && review.comparisons.some(item=>item.status==='differs_from_transcription' || item.dom_status==='unconfirmed');}
const formVisualReceiptKey = 'waypoint-form-vision';

/**
 * Reads a pending page or field capture, retaining compatibility with receipts
 * saved before the target selector was included.
 * @returns {object|null} The validated receipt, with bounded omitted labels.
 */
function savedFormVisualReceipt() {
  try {
    const saved = JSON.parse(sessionStorage.getItem(formVisualReceiptKey) || 'null');
    if ([saved?.task, saved?.session].every(value => typeof value === 'string' && value.trim())
      && Number.isSafeInteger(saved.segment) && saved.segment >= 0 && saved.segment < 6
      && [undefined, null, 0, 1].includes(saved.half)
      && (saved.target_selector === undefined || saved.target_selector === null
        || (typeof saved.target_selector === 'string' && saved.target_selector.trim() && saved.segment === 0 && saved.half == null))) {
      return {...saved, half: saved.half ?? null, omitted_labels: Array.isArray(saved.omitted_labels)
        ? saved.omitted_labels.slice(0,200).filter(label => typeof label === 'string' && label.length <= 200) : []};
    }
  } catch (_) {}
  sessionStorage.removeItem(formVisualReceiptKey);
  return null;
}

/**
 * Retires only the exact saved capture. A replacement receipt is left intact.
 * @param {object} receipt Original task, review and capture location.
 * @returns {void}
 */
function clearFormVisualReceipt(receipt) {
  const saved = savedFormVisualReceipt();
  if (saved?.task === receipt.task && saved.session === receipt.session && saved.segment === receipt.segment
    && saved.half === receipt.half && saved.target_selector === receipt.target_selector) {
    sessionStorage.removeItem(formVisualReceiptKey);
  }
}

/**
 * Retrieves one status for the original review and capture. Rejects malformed
 * results before they can retire the receipt or be combined with other images.
 * @param {object} receipt Original task, review and capture location.
 * @returns {Promise<object>} Running, complete or failed status for that capture.
 */
async function formVisualStatus(receipt) {
  const {task, session, segment, half, target_selector} = receipt;
  const result = await api('/api/form/visual-review-status', {task_id:task, session_id:session,
    segment, half, ...(target_selector === undefined ? {} : {target_selector})});
  if (result?.session_id !== session || result.segment !== segment || result.half !== half
    || (target_selector !== undefined && result.target_selector !== target_selector)
    || !['running', 'complete', 'failed'].includes(result.status)
    || (result.status === 'complete' && (!Array.isArray(result.visual_review?.observations)
      || !result.visual_review.observations.every(item => typeof item?.label === 'string' && typeof item.visible_value === 'string')
      || !Array.isArray(result.visual_review?.comparisons)
      || !result.visual_review.comparisons.every(item => typeof item?.label === 'string' && typeof item.status === 'string')))) {
    throw new Error('The visual review status was incomplete or did not match the original capture.');
  }
  return result;
}

/**
 * Follows the exact capture for at most 240 status reads or six elapsed minutes.
 * A suspended tab may return later; it starts no further read after the deadline.
 * @param {object} receipt Original task and capture scope.
 * @param {() => boolean} stillVisible Whether the original destination remains connected.
 * @returns {Promise<object|null>} Terminal status, or null if the destination closes.
 * @throws {Error} On timeout or unavailable status; a retry can follow the same receipt.
 */
async function collectFormVisualStatus(receipt, stillVisible) {
  const deadline = performance.now() + 360000;
  for (let attempt=0; attempt<240 && stillVisible(); attempt++) {
    const remaining = deadline - performance.now();
    if (remaining <= 0) break;
    await new Promise(resolve => setTimeout(resolve, Math.min(1500, remaining)));
    if (!stillVisible()) return null;
    if (performance.now() >= deadline) break;
    const result = await formVisualStatus(receipt);
    if (!stillVisible()) return null;
    if (result.status !== 'running') return result;
  }
  if (stillVisible()) throw new Error('Visual review is still running. Recover the pending result later.');
  return null;
}

/**
 * @param {Error} error Status collection failure.
 * @returns {boolean} Whether the error definitively ends capture recovery.
 */
function formVisualReceiptEnded(error) {
  return error.httpStatus === 400 && (['Visual review not found',
    'The visual review belongs to a different capture or review',
    'The form session expired; this visual observation is no longer current'].includes(error.message)
    || error.message.startsWith('The page URL or dimensions changed; this visual observation is no longer current.'));
}

/**
 * Collects a bounded batch of focused evidence views for selected filled fields.
 * @param {Function} request Scoped workspace API callback.
 * @param {string} sessionId Current review session.
 * @param {string[]} selectors Ordered selected field selectors.
 * @param {Function} onProgress Receives saved and total counts.
 * @param {Function} stillActive Checks whether this view is still current.
 * @returns {Promise<object>} Saved/total counts, optional remaining work and stop reason; stops on unverified state.
 */
async function captureFilledFieldViews(request,sessionId,selectors,onProgress,stillActive){
 const limit=12, total=selectors.length;let saved=0;
 for(const selector of selectors.slice(0,limit)){
  if(!stillActive())return {saved,total,reason:'The review panel was closed.'};
  onProgress(saved,total);
  let focused;try{focused=await request('/api/form/visual-focus',{session_id:sessionId,selector});}catch(error){return {saved,total,reason:`Capture stopped: ${error.message}`};}
  if(focused.record_saved!==true)return {saved,total,reason:'The focused capture could not be saved.'};
  saved++;
  if(focused.value_retained!==true||focused.visual_freshness!=='same'||focused.unverified_count!==0||!Array.isArray(focused.failed_fields)||focused.failed_fields.length||focused.failed_attachments!==0||focused.unverified_attachments!==0)return {saved,total,reason:'The page, a filled value, or an attachment could not be verified after scrolling.'};
 }
 return {saved,total,more:total>limit,reason:total>limit?'Batch limit reached; continue with the next selected field.':null};
}
const singleFitStorageKey = 'waypoint-single-fit';

/**
 * Validates the job and task IDs in a manual assessment receipt.
 * @param {unknown} job Saved job ID from the receipt.
 * @param {unknown} task Assessment task ID from the receipt.
 * @returns {{job: string, task: string}|null} The exact IDs when both are present.
 */
function singleFitTask(job, task) {
 return typeof job === 'string' && job && typeof task === 'string' && task ? {job, task} : null;
}

/**
 * Reads the current tab's saved assessment and clears an unusable receipt.
 * @returns {{job: string, task: string}|null} The task available for collection.
 */
function readSingleFitTask() {
 const raw = sessionStorage.getItem(singleFitStorageKey);
 if (raw === null) return null;
 let saved;
 try { saved = JSON.parse(raw); } catch (_) {}
 const task = singleFitTask(saved?.job, saved?.task);
 if (!task) sessionStorage.removeItem(singleFitStorageKey);
 return task;
}

/**
 * Removes the tab receipt only if it still refers to the given assessment.
 * @param {{job: string, task: string}} receipt Task whose collection or discard ended.
 * @returns {void}
 */
function clearSingleFitTask(receipt) {
 const saved = readSingleFitTask();
 if (saved?.job === receipt.job && saved.task === receipt.task) sessionStorage.removeItem(singleFitStorageKey);
}

/**
 * Looks up the assessment admitted by the local owner.
 * @returns {Promise<{job: string, task: string}|null>} The active task, or null when the owner is idle.
 * @throws {Error} The lookup failed or returned an incomplete receipt.
 */
async function lookupSingleFitTask() {
 const current = await api('/api/fit/pending', {});
 if (current?.active === false) return null;
 const pending = singleFitTask(current?.job_id, current?.task_id);
 if (current?.active !== true || !pending) throw new Error('Pending assessment receipt is incomplete');
 return pending;
}

/**
 * Recognizes the exact stale or mismatched assessment-task errors.
 * @param {Error} error Assessment request error.
 * @returns {boolean} Whether task reference recovery is unavailable.
 */
function fitTaskReferenceUnavailable(error){return error.message==='Assessment not found'||error.message==='This assessment belongs to another saved job';}
/**
 * Updates the visible fit badge from a completed assessment and invalidates a retained attention order when needed.
 * @param {string} job Saved job ID.
 * @param {object} result Assessment receipt and optional reviewed scenario.
 * @returns {void} Does not invent a score for missing assessment evidence.
 */
function showAutomaticFit(job,result){if(attentionSnapshot)reviewedOrderChanged();const badge=fitBadges.get(job),score=result.assessment?.score;if(badge && Number.isInteger(score)){badge.dataset.updated='1';showFitBadge(badge,fitBadgeWithReview(fitBadgeLabel(score,result.assessment?.score_range,result.assessment?.preference_coverage,result.assessment?.requirement_coverage,result.assessment?.requirement_audit_incomplete,result.assessment?.qualification_coverage),result.user_review?.score,result.user_review?.score_range));}}
/**
 * Queues bounded fit badge reads for visible cards in the current render generation.
 * @param {object[]} entries Card, badge and saved job identity entries.
 * @param {number} generation Render generation that owns the results.
 * @returns {void} Registers lazy observations or starts a bounded fallback read.
 */
function loadFitBadges(entries,generation){
 const queue=[];let running=false;
 async function drain(){if(running)return;running=true;let active=[];try{while(queue.length && generation===fitRenderGeneration){active=queue.splice(0,20);const result=await api('/api/fit/batch',{ids:active.map(entry=>entry.id)});if(generation!==fitRenderGeneration)return;if(!Array.isArray(result.results))throw new Error('Invalid assessment response');const lookup=new Map(active.map(entry=>[entry.id,entry.badge])),seen=new Set();for(const item of result.results){const badge=lookup.get(item.id);if(!badge || seen.has(item.id))continue;seen.add(item.id);if(badge.dataset.updated)continue;if(item.status==='current' && Number.isInteger(item.score)){showFitBadge(badge,fitBadgeWithReview(fitBadgeLabel(item.score,item.score_range,item.preference_coverage,item.requirement_coverage,item.requirement_audit_incomplete,item.qualification_coverage),item.review_score,item.review_range));}else if(item.status==='stale'){showFitBadge(badge,'AI estimate out of date');}else if(item.status!=='missing'){showFitBadge(badge,'AI estimate unavailable');}}for(const entry of active){if(!seen.has(entry.id)&&!entry.badge.dataset.updated)showFitBadge(entry.badge,'AI estimate unavailable');}active=[];}}catch(_){if(generation===fitRenderGeneration)for(const entry of [...active,...queue])if(!entry.badge.dataset.updated)showFitBadge(entry.badge,'AI estimate unavailable');queue.length=0;}finally{running=false;}}
 if(!('IntersectionObserver' in window)){queue.push(...entries.slice(0,100));void drain();return;}
 const byCard=new Map(entries.map(entry=>[entry.card,entry]));
 fitObserver=new IntersectionObserver(changes=>{if(generation!==fitRenderGeneration)return;for(const change of changes)if(change.isIntersecting){const entry=byCard.get(change.target);if(entry){queue.push(entry);byCard.delete(change.target);fitObserver.unobserve(change.target);}}void drain();},{rootMargin:'300px'});
 for(const entry of entries)fitObserver.observe(entry.card);
}
/**
 * Creates the lazy pay, fit evidence and assessment review panel for a saved job.
 * @param {object} row Saved job row and constraint evidence.
 * @param {HTMLElement} fitBadge Badge to update from current assessment state.
 * @returns {HTMLDetailsElement} Review disclosure with scoped salary and assessment actions.
 */
function matchDetails(row,fitBadge){
 const box=element('details','','match-details'), summary=element('summary','Pay and match details');box.append(summary);
 summary.dataset.jobFocus = 'match-details';
 summary.dataset.listingEvidence = row.job.id;
 const salary = element('div', '', 'salary-evidence');
 box.append(salary);
 let salaryLoaded = false;
 const loadSalary = async () => {
  salaryLoaded = true;
  salary.replaceChildren(element('p', 'Checking saved salary evidence…', 'footnote'));
  try {
   const result = await api('/api/listing-salary-evidence', listingEvidenceRequest(row.job));
   salary.replaceChildren();
   const hasBoardPay = showBoardSalary(salary, result.board_salary, result.board_compensation);
   if (result.listing_capture_status === 'unreadable') {
    salary.append(element('p', 'The saved listing capture could not be read. Check the original listing before using its dates or contact details.', 'review-label'));
   } else if (result.salary_evidence != null) showCapturedSalary(salary, result);
   else if (!hasBoardPay && !result.greenhouse_pay_supported) salary.append(element('p', 'No structured salary evidence is available in the saved capture.', 'footnote'));
   if (result.greenhouse_pay_supported) showGreenhousePay(salary, result.greenhouse_pay, row.job, loadSalary);
   showListingDateEvidence(salary, result);
   showSavedSearchContext(salary, result);
   showListingProvenance(salary, result, row.job);
   showListingEmailLinks(salary, result, row.job);
  } catch (error) {
   salaryLoaded = false;
   if (error.code === 'listing_changed') {
    const retry = element('button', 'Refresh saved jobs');
    retry.type = 'button';
    retry.dataset.jobFocus = 'match-details';
    retry.addEventListener('click', async () => {
     if (retry.getAttribute('aria-disabled') === 'true') return;
     retry.setAttribute('aria-disabled', 'true');
     try {
      await refresh();
      if (document.activeElement === document.body) {
       const summaries = document.querySelectorAll('summary[data-listing-evidence]');
       [...summaries].find(item => item.dataset.listingEvidence === row.job.id && item.getClientRects().length)?.focus();
      }
     } catch (failure) { notify(failure.message); }
     finally { retry.removeAttribute('aria-disabled'); }
    });
    salary.replaceChildren(element('p', error.message, 'review-label'), retry);
   } else {
    salary.replaceChildren(element('p', `Could not read saved salary evidence: ${error.message}. Close and reopen to retry.`, 'review-label'));
   }
  }
 };
 box.addEventListener('toggle', () => { if (box.open && !salaryLoaded) return loadSalary(); });
 box.append(element('p','Text overlap is the share of reviewed qualification statements found literally in the saved job title or description; it does not include employer, location, or search instructions. An AI estimate is a separate, subjective assessment that considers the reviewed qualifications and search preferences. Neither percentage is a probability or a guarantee of suitability.'));
 for(const reason of row.unknown_constraints || [])box.append(element('p',`Constraint needs review: ${reason}`,'review-label'));
 const matches=Array.isArray(row.matched)?row.matched:[];
 if(row.match_basis==='no_reviewed_qualifications')box.append(element('p','Add reviewed qualifications to calculate text overlap.'));else if(row.match_basis==='no_description')box.append(element('p','The saved listing has no description, so a text-overlap score is unavailable.'));else if(matches.length){box.append(element('p','Qualifications found in the saved job text:'));const list=document.createElement('ul');for(const fact of matches)list.append(element('li',fact));box.append(list);}else box.append(element('p','No complete qualification statement matched literally. Individual words or skills can still match; use the AI assessment and review the job for a fuller comparison.'));
 const assess=element('button','Assess with local AI'),output=element('div','','fit-output');
 function showAssessment(a,notice,userReview,reviewRevision,reviewHistory,historyOmitted){fitBadge.dataset.updated='1';showFitBadge(fitBadge,fitBadgeWithReview(fitBadgeLabel(a.score,a.score_range,a.preference_coverage,a.requirement_coverage,a.requirement_audit_incomplete,a.qualification_coverage),userReview?.score,userReview?.score_range));output.replaceChildren(element('p',fitAssessmentHeadline(a)),element('p',notice,'footnote'),element('p','This is a subjective estimate, not a probability. A qualification not shown in the supplied facts is unknown, not evidence that you lack it. Check the model explanation and the original job. The assessment uses a bounded mix of text matches and sampled qualifications from the first 500 reviewed facts. A local model selects up to 20 facts in at most six batches; details, unexamined facts, and failed batches can affect the result. Verify every statement and the full listing.','footnote'));if(a.dimensions){for(const [key,label] of [['job_requirements','Job criteria'],['user_preferences','Your preferences'],['required','Required criteria'],['preferred','Preferred criteria']]){const d=a.dimensions[key];if(d && Number.isInteger(d.criteria) && Number.isInteger(d.score) && Number.isInteger(d.score_range?.lower) && Number.isInteger(d.score_range?.upper))output.append(element('p',`${label}: ${d.score_range.lower===0&&d.score_range.upper===100?'insufficient evidence':`${d.score}% estimate`}; evidence range ${d.score_range.lower}–${d.score_range.upper}%, based on ${d.criteria} model-selected ${d.criteria===1?'criterion':'criteria'}.`,'footnote'));}output.append(element('p','These breakdowns describe the original rubric before temporary exclusions; they overlap and are not independent scores. Missing groups mean no criteria were identified, not that the group matches.','footnote'));}if(a.repeatability){const r=a.repeatability;const delta=r.score_change>0?`+${r.score_change}`:String(r.score_change);output.append(element('p',`Previous assessment on the same saved inputs and model name: ${r.previous_score}%; change ${delta} percentage points. ${repeatabilityRangeMessage(r.range_change)}${repeatabilityDimensionMessage(r)}${repeatabilityQualificationMessage(r)}${r.same_rubric?'The recorded criteria and judgments matched.':'The recorded criteria or judgments changed; review the current estimate and source material.'} ${Number.isInteger(r.added_criteria)?`Exact excerpt comparison: ${r.added_criteria} added, ${r.removed_criteria} removed, ${r.changed_judgments} with changed weight, judgment or cited evidence. Different wording is counted as a replacement, even when it means the same thing. `:''}${r.identity_basis==='digest_context_snapshots'?'The reported model digest and context matched at the start and end of each assessment; the runtime or model could still change between checks.':'This older comparison used the model name only and did not verify weights or context.'} This compares only the preceding assessment.`,'review-label'));}if(a.selection){const x=a.selection;output.append(element('p',`Qualification selection: ${x.examined} of ${x.pool} pooled facts evaluated${Number.isInteger(x.sampled_examined)?` (${x.sampled_examined} sampled beyond the lexical candidates)`:' '}, ${x.selected} used${x.method==='bounded_semantic_with_lexical_fallback'?` (${x.semantic_selected} model-selected, ${x.fallback_selected} fallback)`:''}; ${x.failed_batches} failed batches${x.budget_truncated?', batch limit reached':''}${x.selection_capped?', selection limit reached':''}${x.oversized_facts?`, ${x.oversized_facts} facts too large for selection`:''}${x.listing_truncated?', selection used separate job excerpts and omitted other text':''}${x.preferences_truncated?', preferences shortened for selection':''}. The pool came from ${x.available_bounded} bounded reviewed facts.`,'footnote'));}{const selectedFacts=selectedFactsDetails(a.selection);if(selectedFacts)output.append(selectedFacts);const check=factCrossCheckMessage(a.selection);if(check)output.append(element('p',check,'review-label'));}if(a.preference_audit && a.preference_audit.status!=='no_instructions'){const r=a.preference_audit;const status={completed:`completed; ${r.added} possible preferences added`,invalid:'returned invalid results; no preferences added',unavailable:'unavailable; no preferences added',input_limit:'skipped because the input exceeded the local limit',criterion_limit:'skipped because the criterion limit was reached'}[r.status] || 'status unavailable';output.append(element('p',`Additional preference check: ${status}${r.instructions_truncated?'; only part of the instructions was checked':''}${r.criterion_limit_reached?'; criterion limit reached':''}${r.audit_limit_reached?'; check reached its three-preference limit':''}. Model extraction can miss or misinterpret preferences; review all instructions and the rubric.`,'review-label'));}if(a.requirement_audit){const r=a.requirement_audit;const status={completed:`completed; ${r.added} possible requirements added`,invalid:'returned invalid results; no requirements added',unavailable:'unavailable; no requirements added',input_limit:'skipped because the input exceeded the local limit',criterion_limit:'skipped because the criterion limit was reached'}[r.status] || 'status unavailable';output.append(element('p',`Additional requirement check: ${status}${r.listing_truncated?'; only part of the listing was checked':''}${r.criterion_limit_reached?'; criterion limit reached':''}${r.audit_limit_reached?'; check reached its three-requirement limit':''}. The local model can miss or misinterpret requirements; review the full listing and rubric.`,'review-label'));}if(a.redundancy_review){const r=a.redundancy_review;if(r.status==='completed'){const excerpts=(r.possible_redundant_ids||[]).map(id=>a.rubric?.[id-1]?.excerpt).filter(Boolean);output.append(element('p',excerpts.length?`Possible overlapping criteria: ${excerpts.join('; ')}${r.listing_truncated?' (review used a shortened listing)':''}. Check the original listing; the model can be wrong. These criteria still count in the score, but you can exclude them temporarily below.`:`No possible duplicate criteria identified in this review${r.listing_truncated?' of the shortened listing':''}; duplicates can still be missed.`,'review-label'));}else if(r.status!=='not_needed')output.append(element('p',`Duplicate-criteria review ${r.status}; review the rubric for overlap.`,'review-label'));}if(a.unknown_qualification_search){const u=a.unknown_qualification_search;output.append(element('p',`Additional evidence search: ${u.status}; ${u.selected} of ${u.total} unknown requirements selected, ${u.proposed} possible facts proposed. Proposals are subject to the qualification cross-check.`,'footnote'));}if(a.qualification_check){const q=a.qualification_check;output.append(element('p',`Qualification cross-check: ${q.status}; ${q.checked} checked, ${q.downgraded} moved to unknown${q.reconciled?`, ${q.reconciled} supported after a tie-breaker`:""}. Model agreement is not proof; review the facts and requirements.`,'footnote'));}if(a.preference_comparison){const p=a.preference_comparison;output.append(element('p',`Preference comparison: ${p.status}; ${p.selected} of ${p.total} extracted preferences selected${p.listing_truncated?', listing excerpt shortened':''}. Review every judgment against the full listing.`,'footnote'));}if(a.source_coverage){const c=a.source_coverage;if(c.description_present===false)output.append(element('p','The saved job has no description. Add or refresh the listing before relying on its requirement assessment.','review-label'));if(Number.isInteger(c.reviewed_facts_total) && Number.isInteger(c.reviewed_facts_bounded) && (c.reviewed_facts_oversized>0 || c.reviewed_facts_over_limit>0))output.append(element('p',`Qualification input limit: ${c.reviewed_facts_bounded} of ${c.reviewed_facts_total} reviewed facts were available for selection; ${c.reviewed_facts_oversized} exceeded the per-fact size limit and ${c.reviewed_facts_over_limit} exceeded the inventory limit. Omitted qualifications were not assessed. Split long facts or review them manually.`, 'review-label'));else if(!Number.isInteger(c.reviewed_facts_total) || !Number.isInteger(c.reviewed_facts_bounded) || !Number.isInteger(c.reviewed_facts_oversized) || !Number.isInteger(c.reviewed_facts_over_limit))output.append(element('p','Qualification input coverage is unavailable for this assessment; reassess to check omitted facts.','review-label'));const coverageNotice=fitInputCoverageNotice(c);if(coverageNotice)output.append(element('p',coverageNotice,'review-label'));}if(['criteria-v1','criteria-v2'].includes(a.scoring_version)&&Number.isInteger(a.score)&&Number.isInteger(a.score_range?.lower)&&Number.isInteger(a.score_range?.upper)&&a.score_range.lower>=0&&a.score_range.upper<=100&&a.score_range.lower<=a.score&&a.score<=a.score_range.upper){output.append(element('p',`Rubric range: ${a.score_range.lower}–${a.score_range.upper}%. Required criteria weigh 3, preferred criteria weigh 1; unknown criteria span the range and contribute half in the displayed midpoint. Preferences without cited job-listing evidence remain unknown. A citation shows where the text appears but does not prove the model interpreted it correctly; review it against the original listing. This range covers only extracted criteria and does not include omitted facts, omitted requirements, or model mistakes.`,'footnote'));if(a.scoring_basis){const b=a.scoring_basis;output.append(element('p',`Scoring weights: ${b.supported_weight} supported, ${b.unknown_weight} unknown, ${b.contradicted_weight} contradicted, out of ${b.total_weight}. The largest single criterion accounts for ${b.largest_criterion_share_percent}% of the rubric weight. Different extracted criteria can still change the estimate.`, 'footnote'));}if(a.sensitivity && Number.isInteger(a.sensitivity.minimum) && Number.isInteger(a.sensitivity.maximum) && Number.isInteger(a.sensitivity.largest_change))output.append(element('p',`Removing one extracted criterion at a time gives ${a.sensitivity.minimum}–${a.sensitivity.maximum}%; the largest change is ${a.sensitivity.largest_change} percentage points. This is a sensitivity check, not a confidence interval, and does not account for missing criteria or incorrect judgments.`, 'footnote'));if(a.criteria_limit_reached||a.rubric?.length===12)output.append(element('p','The assessment reached the 12-criterion limit; additional requirements may be missing.','review-label'));for(const item of a.rubric){output.append(element('p',`${item.importance} · ${item.status} · ${item.source}: ${item.excerpt} — ${item.explanation}`,'footnote'));showPreferenceEvidence(output,item);}const controls=fitReviewControls(a.rubric,{jobId:row.job.id,review:userReview,revision:reviewRevision,onSaved:review=>{reviewedOrderChanged();showFitBadge(fitBadge,fitBadgeWithReview(fitBadgeLabel(a.score,a.score_range,a.preference_coverage,a.requirement_coverage,a.requirement_audit_incomplete,a.qualification_coverage),review.score,review.score_range));}});if(controls)output.append(controls);showFitReviewHistory(output,reviewHistory,historyOmitted);}for(const e of a.evidence){output.append(element('p',`${e.source==='preference'?'Job evidence':'Qualification'}: ${e.qualification}`),element('p',`${e.source==='preference'?'Preference':'Listing'} excerpt: ${e.job_excerpt}`),element('p',e.explanation,'footnote'));}for(const concern of a.concerns)output.append(element('p',`Check: ${concern}`,'review-label'));}
 let loaded = false, assessmentViewVersion = 0;
 box.addEventListener('toggle',async()=>{
  if(!box.open || loaded || assess.disabled)return;
  loaded=true;
  const version=assessmentViewVersion;
  try{
   const result=await api('/api/fit/read',{id:row.job.id});
   if(version!==assessmentViewVersion)return;
   if(result.status==='current')showAssessment(result.assessment,`Saved assessment · ${result.model}`,result.user_review,result.review_revision,result.review_history,result.review_history_omitted);
   else if(result.status==='stale')output.replaceChildren(element('p','Saved assessment is out of date. Assess the job again.','review-label'));
  }catch(error){
   if(version!==assessmentViewVersion)return;
   loaded=false;
   output.replaceChildren(element('p',`${error.message} Close and reopen these details to retry loading the saved assessment.`,'review-label'));
  }
 });
 assess.type='button';
 const stop=element('button','Stop assessment','button-secondary');
 stop.type='button';stop.hidden=true;
 let activeTask=null,stopState='idle';
 stop.addEventListener('click',async()=>{
  if(!activeTask || stopState!=='idle')return;
  const task=activeTask;
  stopState='requested';stop.disabled=true;
  output.replaceChildren(element('p','Stopping assessment…','footnote'));
  try{
   const result=await api('/api/fit/cancel',{task_id:task,job_id:row.job.id});
   if(activeTask!==task)return;
   if(!['stopping','finished'].includes(result?.status))throw new Error('Assessment stop reply is incomplete');
   stopState='acknowledged';
   output.replaceChildren(element('p',result.status==='finished'?'Collecting assessment result…':'Stopping assessment…','footnote'));
  }catch(error){
   if(activeTask===task && stopState==='requested'){
    stopState='idle';stop.disabled=false;notify(error.message);
   }
  }
 });
 assess.addEventListener('click',async()=>{
  if(assess.disabled)return;
  if(autoFitRunning){notify('Wait for the current automatic assessment to finish, or turn off automatic estimates.');return;}
  assessmentViewVersion++;
  loaded=false;
  assess.disabled=true;stopState='idle';
  output.replaceChildren(element('p','Checking the local model…'));
  let pending;
  try{
   pending=readSingleFitTask() || await lookupSingleFitTask();
   if(!pending){
    try{
     const started=await api('/api/fit/start',{id:row.job.id});
     pending=singleFitTask(row.job.id,started?.task_id);
     if(!pending)throw new Error('Assessment start receipt is incomplete');
    }catch(error){
     pending=await lookupSingleFitTask().catch(()=>null);
     if(!pending)throw error;
    }
   }
   sessionStorage.setItem(singleFitStorageKey,JSON.stringify(pending));
   if(pending.job!==row.job.id){const job=state.jobs.find(item=>item.job.id===pending.job)?.job;throw new Error(`Resume the pending assessment for ${job?.title || 'the other job'} first.`);}
   activeTask=pending.task;stop.hidden=false;stop.disabled=false;
   let result;
   do{
    await new Promise(resolve=>setTimeout(resolve,1000));
    result=await api('/api/fit/status',{task_id:pending.task,job_id:row.job.id});
    if(!['running','complete','failed','stopped'].includes(result?.status)
       || (result.status==='complete' && (result.saved!==true || !result.assessment
          || typeof result.assessment!=='object' || Array.isArray(result.assessment)))){
     throw new Error('Assessment status reply is incomplete');
    }
    if(result.status==='running'){
     if(result.phase==='stopping'){stopState='acknowledged';stop.disabled=true;}
     const statusText=stopState!=='idle'?'Stopping assessment…':({
      checking_model:'Checking the local model…',
      selecting_evidence:'Selecting relevant qualifications…',
      building_rubric:'Reading the job requirements…',
      checking_qualifications:'Checking qualifications against the listing…',
      checking_grouped_requirements:'Checking requirements with several parts…',
      checking_preferences:'Checking your preferences…',
      auditing_rubric:'Checking the assessment for gaps…',
      finishing_assessment:'Finishing the assessment…'
     }[result.phase] || 'Assessing the listing locally…');
     if(output.firstElementChild?.textContent!==statusText)output.replaceChildren(element('p',statusText,'footnote'));
    }
   }while(result.status==='running');
   // Retire this UI identity before a late cancel response can replace a result.
   activeTask=null;
   if(result.status==='complete'){
    if(attentionSnapshot)reviewedOrderChanged();
    showAssessment(result.assessment,'Saved securely for this job.',result.user_review,result.review_revision,result.review_history,result.review_history_omitted);
    loaded=true;
   }
   clearSingleFitTask(pending);
   if(result.status==='stopped'){output.replaceChildren(element('p','Assessment stopped. No new assessment was saved.','footnote'));return;}
   if(result.status==='failed')throw new Error(result.error || 'Assessment failed');
  }catch(e){
   activeTask=null;
   if(pending && fitTaskReferenceUnavailable(e))clearSingleFitTask(pending);
   const retained=readSingleFitTask();
   output.replaceChildren(element('p',`${e.message}${retained?.job===row.job.id?' Select Assess again to retry the pending result.':''}`,'review-label'));
   if(retained?.job===row.job.id){
    const discard=element('button','Discard pending assessment');discard.type='button';
    discard.addEventListener('click',async()=>{
     if(assess.disabled || discard.disabled)return;
     assessmentViewVersion++;
     assess.disabled=true;discard.disabled=true;
     try{
      const result=await api('/api/fit/discard',{task_id:retained.task,job_id:retained.job});
      if(result?.discarded!==true)throw new Error('Assessment discard reply is incomplete');
      clearSingleFitTask(retained);
      output.replaceChildren(element('p','Pending assessment discarded.','footnote'));
      scheduleAutomaticFit();
     }catch(error){discard.disabled=false;notify(error.message);}
     finally{assess.disabled=false;}
    });
    output.append(discard);
   }
  }finally{activeTask=null;stop.hidden=true;assess.disabled=false;scheduleAutomaticFit();}
 });
 box.append(assess,stop,output);return box;
}
let duplicateCoverageTimer=null;
/**
 * Displays duplicate-comparison coverage and schedules or cancels its refresh timer.
 * @param {object|null} coverage Current comparison coverage counts.
 * @param {boolean} pendingFallback Whether older indexing remains pending.
 * @returns {void} Coverage remains heuristic, not proof that duplicates are absent.
 */
function showDuplicateCoverage(coverage,pendingFallback){const node=document.querySelector('#duplicate-index-status');node.hidden=!(coverage?.total || pendingFallback);node.textContent=coverage?.total?`Duplicate comparisons: ${coverage.pending} pending, ${coverage.bounded} limited by comparison bounds, ${coverage.missing_employer} missing usable employer information, of ${coverage.total} jobs.${pendingFallback&&!coverage.pending?' Older cross-employer requisitions are still being rechecked.':''} Matching is heuristic and can miss duplicates.`:pendingFallback?'Checking older jobs for possible duplicates in the background. Review listings carefully while this is incomplete.':'';if((coverage?.pending || pendingFallback)&&duplicateCoverageTimer===null)duplicateCoverageTimer=setTimeout(pollDuplicateCoverage,5000);else if(!coverage?.pending&&!pendingFallback&&duplicateCoverageTimer!==null){clearTimeout(duplicateCoverageTimer);duplicateCoverageTimer=null;}}
/**
 * Refreshes duplicate comparison coverage and its background indexing status.
 * @returns {Promise<void>} Updates the current status or retains a retry after failure.
 */
async function pollDuplicateCoverage(){duplicateCoverageTimer=null;try{const coverage=await api('/api/duplicate-coverage',{});state.duplicate_coverage=coverage;state.duplicate_index_pending=coverage.index_pending===true || coverage.pending>0;showDuplicateCoverage(coverage,state.duplicate_index_pending);}catch(error){const node=document.querySelector('#duplicate-index-status');node.hidden=false;node.textContent=`Could not refresh duplicate comparison coverage: ${error.message}`;duplicateCoverageTimer=setTimeout(pollDuplicateCoverage,10000);}}
/**
 * Builds a lazy per-job review reason resolution disclosure.
 * @param {object} job Saved job identity.
 * @param {Function} refreshJob Refreshes the affected job after changes.
 * @param {boolean} expanded Whether to load the disclosure immediately.
 * @returns {HTMLDetailsElement} Scoped review-reason controls.
 */
function reviewReasonManager(job, refreshJob = refresh, expanded = false) {
  const box = element('details', '', 'review-reason-manager');
  box.dataset.jobId = job.id;
  box.open = expanded;
  const summary = element('summary', 'Resolve individual review reasons');
  summary.dataset.jobFocus = 'review-reasons';
  const list = element('div', '', 'review-reason-list');
  box.append(summary, list);
  let loaded = false;

  async function load() {
    if (!box.open || loaded || !box.isConnected) return;
    loaded = true;
    list.replaceChildren(element('p', 'Loading review reasons…', 'footnote'));
    try {
      const {reasons} = await readWorkspace('/api/review/reasons', {id: job.id});
      if (!Array.isArray(reasons) || reasons.length > 20 || reasons.some(item => !item
          || typeof item.reason !== 'string' || !Number.isSafeInteger(item.revision) || item.revision < 0)) {
        throw new Error('Invalid review reasons');
      }
      if (!box.isConnected) return;
      list.replaceChildren();
      if (!reasons.length) list.append(element('p', 'No review reasons remain.', 'footnote'));
      for (const {reason, revision} of reasons) {
        const row = element('div', '', 'review-reason-row');
        const resolve = element('button', 'Resolve');
        resolve.type = 'button';
        resolve.setAttribute('aria-label', `Resolve review reason: ${reason}`);
        resolve.addEventListener('click', async () => {
          if (document.activeElement === resolve) summary.focus({preventScroll: true});
          resolve.disabled = true;
          try {
            const outcome = await api('/api/review/resolve', {id: job.id, reason, revision});
            const notice = outcome.removed ? 'Review reason resolved.' : 'The reason changed. Check it again.';
            try {
              await refreshJob();
              notify(notice);
            } catch (error) {
              notify(`${notice} Job details could not refresh. ${error.message}`);
              loaded = false;
              await load();
            }
          } catch (error) {
            notify(error.message);
          } finally { resolve.disabled = false; }
        });
        row.append(element('span', reason), resolve);
        list.append(row);
      }
    } catch (error) {
      loaded = false;
      list.replaceChildren(element('p', `Could not load review reasons. ${error.message} Close and reopen to retry.`, 'review-label'));
    }
  }
  box.addEventListener('toggle', load);
  if (expanded) queueMicrotask(load);
  return box;
}
/**
 * Creates controls for a saved publisher-reported application address.
 * @param {object} row Ranked row with application route and listing availability.
 * @param {object} job Saved job whose origin and stage control the available actions.
 * @returns {HTMLDivElement|null} Source link and actions when the address is usable.
 */
function sourceApplicationLink(row, job) {
  if (!row.source_application_url || !job.canonical_url) return null;
  let source, route;
  try {
    source = new URL(job.canonical_url);
    route = new URL(row.source_application_url);
  } catch (_) {
    return null;
  }
  if (source.protocol !== 'https:' || route.protocol !== 'https:' || route.origin !== source.origin
      || source.username || source.password || route.username || route.password || route.search || route.hash) return null;

  const box = element('div');
  const link = element('a', 'View source-reported application');
  link.href = route.href;
  link.target = '_blank';
  link.rel = 'noopener noreferrer';
  const pendingCheck=pendingApplicationCheck();
  const check = element('button',pendingCheck?.job===job.id&&pendingCheck.sourceRoute===true?'Resume source application check':'Check source application page');
  check.type = 'button';
  check.addEventListener('click', async () => {
    try {
      await runStandaloneApplicationCheck(job.id,{sourceRoute:true});
    } catch (error) {
      notify(`${error.message}${pendingApplicationCheck()?' · Use Resume application check to retry.':''}`);
      renderJobs();
    }
  });
  box.append(link, check);

  if (activeWorkspaceJob(row) && ['shortlisted', 'prepared'].includes(job.state)) {
    const inspect = element('button', 'Inspect source application form');
    inspect.type = 'button';
    inspect.addEventListener('click', async () => {
      inspect.disabled = true;
      notify('Inspecting source application. This may take a while.');
      try {
        const task = await startFormReview('/api/form/inspect-start', {id: job.id, source_application: true,
          visible: manualBrowser.checked, require_no_session: true}, job.id);
        await followFormInspection(task, job.id);
      } catch (error) {
        notify(error.message);
        await refresh().catch(() => {});
        await recoverReviewSession();
      } finally {
        inspect.disabled = false;
      }
    });
    box.append(inspect);
  }
  box.append(element('p', 'The source supplied this application link. Check its current status before using it.', 'footnote'));
  return box;
}
/**
 * Checks a retained application check against the displayed listing and destination.
 * @param {object} check Saved check and listing revision.
 * @param {object} job Current saved job.
 * @param {object} row Current source-reported application route.
 * @returns {boolean} Whether the captured listing identity and destination match.
 */
function applicationCheckMatches(check,job,row){
 if(!check.current||!check.listing||!check.revision)return false;
 const destinationMatches=check.sourceRoute
  ?check.listingUrl===job.canonical_url&&check.url===row?.source_application_url
  :check.url===job.canonical_url;
 return destinationMatches&&Object.entries(check.listing).every(([key,value])=>job[key]===value);
}
/**
 * Formats current check evidence or explicitly historical guidance when the listing changed.
 * @param {object} check Retained application check.
 * @param {object} job Current saved job.
 * @param {object} row Current application route context.
 * @returns {string} Current or stale review notice.
 */
function applicationCheckMessage(check,job,row){
 if(applicationCheckMatches(check,job,row))return check.text;
 const stale='The application check is out of date. Inspect the current listing again.';
 return check.revision?`${stale} Earlier check was “${check.text}”`:stale;
}
/**
 * Builds unsent-draft actions for currently bound captured contact evidence.
 * @param {object} check Application check and captured contacts.
 * @param {object} job Current saved job.
 * @param {object} row Current route context.
 * @returns {HTMLElement|null} Contact controls or null for stale/absent inventory.
 */
function routeContactActions(check,job,row){
 if(!applicationCheckMatches(check,job,row)||!Array.isArray(check.contacts)||!check.contacts.length)return null;
 const box=element('div','','fit-review');
 box.append(element('p','Unverified contacts from inspected pages. Check the source before addressing an application.','footnote'));
 for(const contact of check.contacts){
  if(typeof contact.address!=='string'||!contact.address)continue;
  const contactRow=element('div','','web-candidate'),button=element('button','Use in unsent email draft');
  button.type='button';
  contactRow.append(element('p',contact.address));
  if(contact.observed_on==='application page'||contact.observed_on==='listing')contactRow.append(element('p',`Found on the ${contact.observed_on}.`,'footnote'));
  if(typeof contact.page_text_excerpt==='string'&&contact.page_text_excerpt)contactRow.append(element('p',`Page text: ${contact.page_text_excerpt}`,'footnote'));
  else if(typeof contact.label==='string'&&contact.label)contactRow.append(element('p',`Link label: ${contact.label}`,'footnote'));
  let checking=false;
  button.addEventListener('click',async()=>{
   if(checking)return;
   if(!check.current){notify('Inspect the current application page again before drafting.');return;}
   checking=true;
   button.setAttribute('aria-disabled','true');
   try{
    const result=await api('/api/application-check/contact-current',{
     id:job.id,checked_url:check.url,source_application:check.sourceRoute===true,listing_revision:check.revision
    });
    if(result.current!==true){
     check.current=false;
     if(button.isConnected)notify('The saved listing changed. Inspect the current application page again before drafting.');
    }else if(button.isConnected&&check.current){
     showEmailDraft(job,{suggestedRecipient:contact.address});
    }
   }catch(_){
    if(button.isConnected)notify('Contact verification failed. Check the original listing before drafting.');
   }finally{
    checking=false;
    button.removeAttribute('aria-disabled');
   }
  });
  contactRow.append(button);
  box.append(contactRow);
 }
 return box;
}
/**
 * Returns the warning for a saved material whose archive manifest is incomplete.
 * @param {boolean} flag Whether a manifest entry is incomplete.
 * @returns {string|null} Review warning or null.
 */
function materialArchiveNotice(flag){return flag===true?'A document was saved, but its manifest entry is incomplete. Inspect the materials folder and manifest before using this record.':null;}
/**
 * Returns the saved-listing snapshot comparison notice.
 * @param {string} status Current comparison status.
 * @returns {string} Match, changed or unavailable notice without claiming live vacancy state.
 */
function listingSnapshotNotice(status){if(status==='matches')return 'The saved listing snapshot matches the current workspace listing; the live vacancy may have changed.';if(status==='changed')return 'The current workspace listing differs from this attempt’s saved listing. Review the original before continuing.';return 'The saved listing could not be compared with the current workspace listing.';}
/**
 * Renders bounded historical attempt review activity and retained unsent packet evidence.
 * @param {HTMLElement} panel Attempt review region.
 * @param {object} summary Saved activity and archive summary.
 * @param {Function} downloadDraft Explicit local draft download callback.
 * @returns {void} Retains incomplete coverage and historical limitations.
 * @throws {Error} Invalid saved review summary shape.
 */
function renderAttemptReviewSummary(panel,summary,downloadDraft){
 if(!summary || typeof summary.available!=='boolean' || !['unavailable','partial','complete'].includes(summary.coverage) || !Array.isArray(summary.activity) || summary.activity.length>40 || summary.activity.some(item=>!item || typeof item.title!=='string' || item.title.length>200 || typeof item.guidance!=='string' || item.guidance.length>1000 || typeof item.needs_review!=='boolean'))throw new Error('Invalid saved review summary');
 panel.replaceChildren(element('p','Recent recorded activity. Earlier issues may have been resolved; the current form and submission status are not assessed.','footnote'));
 const packet=summary.email_packet;
 if(packet?.status==='verified'&&Number.isSafeInteger(packet.files)&&packet.files>=3){
  const files=element('div','','answer-draft');
  files.append(element('strong',`Saved email draft · ${packet.files} verified files`),element('p','Review the recipient and attachments before using this saved draft.','footnote'));
  if(typeof downloadDraft==='function'){
   const button=element('button','Download saved .eml'),status=element('p','','footnote');
   button.type='button';status.setAttribute('role','status');
   let downloading=false;
   button.addEventListener('click',async()=>{
    if(downloading)return;
    downloading=true;button.setAttribute('aria-disabled','true');status.className='footnote';status.textContent='Verifying saved files…';
    try{await downloadDraft();status.textContent='Download requested.';}
    catch(error){status.textContent=error.message;status.className='review-label';}
    finally{downloading=false;button.removeAttribute('aria-disabled');}
   });
   files.append(button,status);
  }
  panel.append(files);
 }else if(packet){
  const notice=packet.status==='incomplete'?'Email draft preparation stopped before the packet was saved.':packet.status==='legacy'?'This older draft has no saved file inventory.':'The saved email packet could not be verified. Inspect the saved files or prepare a fresh draft.';
  panel.append(element('p',notice,'review-label'));
 }
 if(!summary.available){panel.append(element('p','No activity log is available for this attempt. Review its saved answers, screenshots and materials.','review-label'));return;}
 if(summary.coverage!=='complete')panel.append(element('p','Only part of the activity log could be summarized. Older events or damaged entries may be missing.','review-label'));
 if(Number.isSafeInteger(summary.unreadable_events)&&summary.unreadable_events>0)panel.append(element('p',`${summary.unreadable_events} ${summary.unreadable_events===1?'entry':'entries'} could not be read completely.`,'review-label'));
 if(Number.isSafeInteger(summary.omitted_activity)&&summary.omitted_activity>0)panel.append(element('p',`${summary.omitted_activity} earlier ${summary.omitted_activity===1?'activity item is':'activity items are'} not shown.`,'footnote'));
 if(Number.isSafeInteger(summary.other_events)&&summary.other_events>0)panel.append(element('p',`${summary.other_events} other ${summary.other_events===1?'log event is':'log events are'} not included in this summary.`,'footnote'));
 if(!summary.activity.length)panel.append(element('p','No supported activity items were found. This does not establish a successful attempt.','footnote'));
 for(const item of [...summary.activity].reverse()){
  const row=element('div','','web-candidate attempt-review-activity');row.append(element('strong',item.title));
  if(Number.isSafeInteger(item.time)&&item.time>0){const date=new Date(item.time*1000);if(!Number.isNaN(date.getTime()))row.append(element('p',date.toLocaleString(),'footnote'));}
  row.append(element('p',item.guidance,item.needs_review?'review-label':'footnote'));panel.append(row);
 }
}
/**
 * Reads the exact archived job/attempt review summary and renders it.
 * @param {HTMLElement} panel Review region.
 * @param {string} jobId Saved job ID.
 * @param {string} attemptId Archived attempt ID.
 * @returns {Promise<void>} Displays the matching summary or its read error.
 */
async function loadAttemptReviewSummary(panel,jobId,attemptId){
 panel.replaceChildren(element('p','Loading saved review summary…','footnote'));
 const input={id:jobId,attempt_id:attemptId};
 try{renderAttemptReviewSummary(panel,await api('/api/attempts/review-summary',input),()=>downloadArchivedEmail(input));}
 catch(error){panel.replaceChildren(element('p',`Could not load the review summary: ${error.message}`,'review-label'));}
}
/**
 * Downloads the retained unsent email draft through the workspace API.
 * @param {object} input Exact saved job and attempt request.
 * @returns {Promise<void>} Initiates a local EML download and later revokes its temporary URL.
 * @throws {Error} Unavailable or rejected saved draft.
 */
async function downloadArchivedEmail(input){
 const response=await fetch('/api/attempts/email-draft',{method:'POST',headers:{'X-Workspace-Token':token,'Content-Type':'application/json'},body:JSON.stringify(input)});
 if(!response.ok){const error=await response.json().catch(()=>({}));throw new Error(error.error||'The saved email draft could not be opened.');}
 const objectUrl=URL.createObjectURL(await response.blob()),link=document.createElement('a');
 link.href=objectUrl;link.download='application-draft.eml';link.click();
 setTimeout(()=>URL.revokeObjectURL(objectUrl),1000);
}
/**
 * Renders historical answer and preparation snapshots with their review and coverage limitations.
 * @param {HTMLElement} panel Answer-history destination.
 * @param {object} history Retained answer history page and preparation evidence.
 * @returns {void} Does not claim current field values or delivery.
 * @throws {Error} Invalid answer-history inventory.
 */
function renderAttemptAnswers(panel,history){panel.classList.add('answer-history');panel.replaceChildren(element('p','Requested answers and recorded checks are snapshots. Sites can change values, and these records do not confirm submission.','footnote'));if(history.available===false){panel.append(element('p','This older attempt has no separate answer snapshots. Check its event log.','review-label'));return;}if(!Array.isArray(history.items))throw new Error('Invalid answer history');
  const preparation=history.preparation;
  const hasPreparation=Array.isArray(preparation?.items) && (preparation.items.length>0 || preparation.unreadable>0 || preparation.truncated===true);
  if(hasPreparation){
    const group=element('div','','web-candidate answer-history-entry');
    group.append(element('strong','Saved preparation entries'),element('p','These checks describe the form as it appeared during preparation. See the review summary for the overall outcome.','footnote'));
    for(const entry of preparation.items){
      const label=entry.label || 'Field';
      const check=entry.matched_at_capture===true?'Visual and form checks matched at capture':'Needs review at capture';
      group.append(element('p',`${label} · ${check}`));
    }
    if(preparation.unreadable || preparation.truncated){
      group.append(element('p',`Preparation history may be incomplete${preparation.unreadable?` · ${preparation.unreadable} unreadable file(s)`:''}.`,'review-label'));
    }
    panel.append(group);
  }
  if(history.items.some(item=>Array.isArray(item?.data?.fields)&&item.data.fields.slice(0,100).some(field=>field.source_career_history?.version===1)))panel.append(element('p','Saved history identifies the checked details used at the time. It does not independently verify the experience.','footnote'));if(!history.items.length && !hasPreparation)panel.append(element('p','No answer snapshots were found.'));for(const item of history.items){const data=item?.data;if(!data||typeof data!=='object')continue;const block=element('div','','web-candidate answer-history-entry');if(data.type==='fields_inspected'){block.append(element('strong','Questions observed'),element('p','These questions were seen during inspection; this does not mean they were answered.','footnote'));if(typeof data.origin==='string'&&data.origin.length<=2048)block.append(element('p',`Page origin: ${data.origin}`,'footnote'));if(Number.isSafeInteger(data.time)&&data.time>0)block.append(element('p',`Inspected ${new Date(data.time*1000).toLocaleString()}`,'footnote'));const fields=Array.isArray(data.fields)?data.fields:[];for(const field of fields.slice(0,200)){block.append(element('p',`${field.question || 'Field'}${field.required?' · required':''}${field.sensitive?' · sensitive or review required':''}`));const type=field.field_type,options=type&&typeof type==='object'?(type.select?.options || type.multi_select?.options || type.radio?.options):null;if(Array.isArray(options)){const choices=options.slice(0,30).filter(option=>typeof option==='string').map(option=>option.length>200?option.slice(0,200)+'…':option);block.append(element('p',`Available choices: ${choices.join(' · ') || 'none recorded'}${options.length>30?` · ${options.length-30} more not shown`:''}`,'footnote'));}}if(data.omitted>0)block.append(element('p',`${data.omitted} questions were omitted from this record.`,'review-label'));}else if(data.type==='fields_requested'){block.append(element('strong','Reviewed answers'));if(Number.isSafeInteger(data.time)&&data.time>0&&data.time<=253402300799)block.append(element('p',new Date(data.time*1000).toLocaleString(),'footnote'));const fields=Array.isArray(data.fields)?data.fields:[];for(const field of fields.slice(0,100)){const question=typeof field.review_label==='string'?field.review_label:typeof field.question==='string'?field.question:'Field';const raw=field.value;const value=typeof raw?.text==='string'?raw.text:typeof raw?.date==='string'?raw.date:typeof raw?.bool==='boolean'?(raw.bool?'Yes':'No'):Array.isArray(raw?.text_list)?raw.text_list.filter(value=>typeof value==='string').join(', '):typeof raw?.file_ref?.name==='string'?raw.file_ref.name:JSON.stringify(raw ?? null);block.append(element('p',`${question}: ${value.length>4000?value.slice(0,4000)+'…':value}`));const history=field.source_career_history;if(history?.version===1&&typeof history.entry_label==='string'&&typeof history.component==='string'){block.append(element('p',`Saved history: ${history.entry_label}`,'footnote'));const status=history.current_entry_status;if(status==='entry_unchanged')block.append(element('p','Your checked history entry still matches this source snapshot.','footnote'));else if(status==='entry_changed_or_unchecked')block.append(element('p','This source entry changed or is no longer checked. The recorded answer is preserved.','review-label'));else block.append(element('p','The saved source could not be compared with your current checked history.','review-label'));}const letter=field.source_cover_letter_draft;if(letter && typeof letter.edited==='boolean')block.append(element('p',letter.edited?'Based on a saved cover-letter draft; this answer was edited. Draft evidence applies only to the original text.':'Matches a saved cover-letter draft. Draft evidence is advisory.','footnote'));}if(fields.length>100)block.append(element('p','Only the first 100 fields are shown.','review-label'));}else if(data.type==='fill_commands_verified'||data.type==='fill_incomplete'){block.append(element('strong',data.type==='fill_commands_verified'?'Checked after filling':'Fill interrupted'),element('p',`Answer request: ${data.answer_file || 'unavailable'}`,'footnote'),element('p',data.type==='fill_commands_verified'?'These fields matched when checked after filling; their values may have changed since.':'These fields were attempted or already matched before the error; their current values are unconfirmed.','review-label'));const commands=Array.isArray(data.completed_commands)?data.completed_commands:[];for(const command of commands.slice(0,100)){const label=String(command.label || command.selector || 'Field');const check=data.type==='fill_incomplete'?(command.verified===true?' · immediate readback matched':command.verified===false?' · immediate readback unconfirmed':' · immediate readback not recorded'):'';block.append(element('p',label+check));}if(commands.length>100)block.append(element('p','Only the first 100 fields are shown.','review-label'));}panel.append(block);}if(history.truncated || history.unreadable)panel.append(element('p',`Answer history may be incomplete${history.unreadable?` · ${history.unreadable} unreadable file(s)`:''}.`,'review-label'));}
/**
 * Loads a historical visual comparison for the selected saved screenshot task.
 * @param {HTMLElement} panel Capture review destination.
 * @param {string} jobId Saved job ID.
 * @param {string} attemptId Archived attempt ID.
 * @param {string} taskId Saved visual review task ID.
 * @returns {Promise<void>} Displays retained transcription evidence or its unavailable status.
 */
async function loadSavedCaptureReview(panel,jobId,attemptId,taskId){panel.replaceChildren(element('p','Loading saved visual transcription…','footnote'));try{const record=await api('/api/attempts/visual-result',{id:jobId,attempt_id:attemptId,task_id:taskId});if(record.status==='failed'){panel.replaceChildren(element('p','The visual review did not complete.','review-label'));return;}const review=record.visual_review;if(record.status!=='complete'||!Array.isArray(review?.observations)||!Array.isArray(review?.comparisons)||review.observations.length>20||review.comparisons.length>200)throw new Error('Invalid saved visual review');panel.replaceChildren(element('p','This is the original local-model transcription, recorded before later live-value and freshness checks. It may be wrong and does not prove current values or submission. A screenshot alone cannot reliably distinguish a placeholder from an entered answer.','footnote'));for(const item of review.observations){if(typeof item?.label!=='string'||typeof item?.visible_value!=='string'||item.label.length>2000||item.visible_value.length>2000)throw new Error('Invalid saved observation');panel.append(element('p',`${item.label}: ${item.visible_value}`));}for(const item of review.comparisons){if(typeof item?.label!=='string'||item.label.length>2000||typeof item.expected!=='string'||item.expected.length>2000||!['matches_transcription','differs_from_transcription','unobserved'].includes(item.status))throw new Error('Invalid saved comparison');panel.append(element('p',`${item.label}: ${{matches_transcription:'Matches transcription',differs_from_transcription:'Differs from transcription',unobserved:'Not observed'}[item.status]} · Expected: ${item.expected}`,'footnote'));}if(review.observation_limit_reached)panel.append(element('p','The observation limit was reached; some fields may be missing.','review-label'));}catch(error){panel.replaceChildren(element('p',error.message,'review-label'));}}
/**
 * Loads one bounded page of screenshot references with their historical evidence context.
 * @param {HTMLElement} panel Capture history destination.
 * @param {string} jobId Saved job ID.
 * @param {string} attemptId Archived attempt ID.
 * @param {number} after Sequence cursor; zero for the first page.
 * @returns {Promise<void>} Displays matching screenshot controls, coverage and paging or the read error.
 */
async function loadAttemptScreenshots(panel,jobId,attemptId,after=0){panel.replaceChildren(element('p','Loading screenshot list…','footnote'));try{const result=await api('/api/attempts/screenshots',{id:jobId,attempt_id:attemptId,after});if(!Array.isArray(result.items)||result.items.length>24||result.items.some(name=>typeof name!=='string'||!/^\d{4,10}\.png$/.test(name)))throw new Error('Invalid screenshot list');panel.replaceChildren(element('p','These are saved snapshots. They do not prove that the page still contains these values or that an application was submitted.','footnote'));if(result.truncated)panel.append(element('p','Only part of the screenshot directory was inspected.','review-label'));if(result.unreadable)panel.append(element('p',`${result.unreadable} screenshot entries could not be read.`,'review-label'));if(Number.isSafeInteger(result.missing_references)&&result.missing_references>0)panel.append(element('p',`${result.missing_references} screenshot files referenced by inspected events are missing or unavailable. Further references may be missing if event history is incomplete.`,'review-label'));if(result.context_status==='partial')panel.append(element('p','Only part of the event history was inspected; some capture context may be missing.','review-label'));else if(result.context_status==='unavailable')panel.append(element('p','Capture event context is unavailable for this attempt.','footnote'));if(!result.items.length)panel.append(element('p','No screenshots were found on this page.'));const view=element('div','','attempt-screenshot-view');let loading=false;for(const name of result.items){const context=result.contexts?.[name],labels=new Map([['page_inspected','Form inspection'],['fields_filled','After filling'],['fill_failure_viewport','Fill interrupted'],['attachment_viewport','After attachment'],['page_capture_segment','Page segment'],['page_capture_changed','Page changed'],['visual_capture','Visual review'],['visual_focus_capture','Focused visual review'],['control_focus_capture','Focused control'],['control_visual_capture','Control visual review'],['visual_freshness_checked','Freshness check']]),label=labels.get(context?.type)||'Context unavailable',time=Number.isSafeInteger(context?.time)&&context.time>0&&context.time<=253402300799?` · ${new Date(context.time*1000).toLocaleString()}`:'';const field=typeof context?.field_label==='string'&&context.field_label.length<=500?Array.from(context.field_label).slice(0,120).join(''):'';const button=element('button',`View capture ${name.slice(0,-4)} · ${label}${field?` · ${field}${Array.from(context.field_label).length>120?'…':''}`:''}${time}`);button.type='button';button.addEventListener('click',async()=>{if(loading)return;loading=true;button.disabled=true;view.replaceChildren(element('p','Loading capture…','footnote'));try{const image=await api('/api/attempts/screenshot',{id:jobId,attempt_id:attemptId,name});if(image.name!==name||typeof image.image_base64!=='string'||image.image_base64.length>8388612)throw new Error('Invalid screenshot');const img=document.createElement('img');img.className='attempt-screenshot';img.alt=`Saved application capture ${name.slice(0,-4)}`;img.addEventListener('error',()=>view.replaceChildren(element('p','The saved screenshot could not be displayed.','review-label')));img.src=`data:image/png;base64,${image.image_base64}`;view.replaceChildren(img);if(context?.type==='page_capture_segment'){const outcomes={changed:'This capture changed while it was recorded; its segments may show different states.',incomplete:'This capture did not record completion; its segments may be incomplete.',partial:'This capture exceeded its coverage limits; parts of the page are missing.',unknown:'This capture’s outcome is unavailable.',complete:'This capture was recorded as complete; it may still miss page changes or hidden content.'};view.append(element('p',outcomes[context.capture_outcome] || outcomes.unknown,context.capture_outcome==='complete'?'footnote':'review-label'));}const followup=context?.visual_followup;if(followup&&['same','changed','unavailable','page_changed'].includes(followup.status)){const status={same:'The later capture matched at the time of the check.',changed:'The page image changed during the check.',unavailable:'The later capture could not be verified.',page_changed:'The page address or dimensions changed during the check.'}[followup.status];view.append(element('p',`${status} This is historical and does not prove current values or correctness.`,followup.status==='same'?'footnote':'review-label'));if(Number.isSafeInteger(followup.live_values_verified)&&Number.isSafeInteger(followup.live_values_unconfirmed))view.append(element('p',`Live-value cross-checks at that time: ${followup.live_values_verified} matched; ${followup.live_values_unconfirmed} unconfirmed. Other fields may not have been checked.`,'footnote'));}if(typeof context?.visual_task_id==='string'&&/^(?:[0-9a-fA-F]{32}|form-visual-review-b-[0-9a-f]{32})$/.test(context.visual_task_id)){const details=element('button','View saved visual transcription'),review=element('div');details.type='button';details.addEventListener('click',()=>void loadSavedCaptureReview(review,jobId,attemptId,context.visual_task_id));if(context.coverage_complete===false)view.append(element('p','This capture does not cover the entire form.','review-label'));if(context.comparisons_truncated===true){view.append(element('p','Some filled fields were omitted from the comparison. Recorded field names may be incomplete:','review-label'));if(Array.isArray(context.omitted_labels)&&context.omitted_labels.length<=20){for(const label of context.omitted_labels){if(typeof label==='string'&&label.length<=500)view.append(element('p',label,'footnote'));}}if(context.omitted_labels_limited===true)view.append(element('p','Additional omitted field names are not shown.','footnote'));}view.append(details,review);}}catch(error){view.replaceChildren(element('p',error.message,'review-label'));}finally{loading=false;button.disabled=false;}});panel.append(button);}panel.append(view);if(after>0){const first=element('button','First capture page');first.type='button';first.addEventListener('click',()=>void loadAttemptScreenshots(panel,jobId,attemptId,0));panel.append(first);}if(Number.isSafeInteger(result.next_after)&&result.next_after>after){const next=element('button','Next capture page');next.type='button';next.addEventListener('click',()=>void loadAttemptScreenshots(panel,jobId,attemptId,result.next_after));panel.append(next);}}catch(error){panel.replaceChildren(element('p',error.message,'review-label'));}}
/**
 * Loads one bounded page of historical answer snapshots and its preparation evidence.
 * @param {HTMLElement} panel Answer history destination.
 * @param {string} jobId Saved job ID.
 * @param {string} attemptId Archived attempt ID.
 * @param {number} after Sequence cursor; zero for the first page.
 * @returns {Promise<void>} Displays the matching answer page or its read error.
 */
async function loadAttemptAnswers(panel,jobId,attemptId,after=0){panel.replaceChildren(element('p','Loading answer history…'));try{const history=await api('/api/attempts/answers',{id:jobId,attempt_id:attemptId,after});renderAttemptAnswers(panel,history);if(after>0){const first=element('button','First history page');first.type='button';first.addEventListener('click',()=>loadAttemptAnswers(panel,jobId,attemptId,0));panel.append(first);}if(Number.isSafeInteger(history.next_after)&&history.next_after>after){const next=element('button','Next history page');next.type='button';next.addEventListener('click',()=>loadAttemptAnswers(panel,jobId,attemptId,history.next_after));panel.append(next);}}catch(error){panel.replaceChildren(element('p',error.message,'review-label'));}}

/**
 * Formats the saved structured remote indicator for display.
 * @param {boolean|null} status Remote flag; null or absent is unknown.
 * @returns {string} Remote, hybrid/on-site or unconfirmed wording.
 */
function remoteStatusText(status){return status===true?'Fully remote work stated':status===false?'Hybrid or on-site work stated':'Remote status unconfirmed';}
/**
 * Returns elapsed whole seconds since the current workspace observation snapshot.
 * @returns {number|null} Nonnegative elapsed seconds or null for invalid timing.
 */
function observationElapsedSeconds(){const elapsed=Date.now()-jobObservationSnapshotAt;return Number.isSafeInteger(elapsed)&&elapsed>=0?Math.floor(elapsed/1000):null;}
/**
 * Updates recorded observation age using elapsed time since its snapshot.
 * @param {object} value Saved observation status and age in seconds.
 * @param {number} elapsed Additional elapsed seconds.
 * @returns {object} Recent/old status and age, or explicit unknown for invalid evidence.
 */
function currentListingObservation(value,elapsed=0){if(!value||!['recent','old'].includes(value.status)||!Number.isSafeInteger(value.age_seconds)||value.age_seconds<0||!Number.isSafeInteger(elapsed)||elapsed<0||!Number.isSafeInteger(value.age_seconds+elapsed))return {status:'unknown'};const age_seconds=value.age_seconds+elapsed;return {status:value.status==='old'||age_seconds>72*3600?'old':'recent',age_seconds};}
/**
 * Checks whether a listing observation is not currently recent.
 * @param {object} value Saved observation.
 * @param {number} elapsed Additional elapsed seconds.
 * @returns {boolean} Whether observation freshness needs review.
 */
function jobObservationNeedsReview(value,elapsed=0){return currentListingObservation(value,elapsed).status!=='recent';}
/**
 * Builds an explicit source-board refresh control for a saved job.
 * @param {object} job Saved job.
 * @param {object|null} target Supported source discovery target.
 * @returns {HTMLButtonElement|null} Refresh action or null without a target.
 */
function refreshSourceBoard(job,target){if(!target)return null;const button=element('button','Refresh source board');button.type='button';button.addEventListener('click',()=>{document.querySelector('details.job-tools').open=true;document.querySelector('details.discovery-panel').open=true;notify(`Refreshing ${target.source} board ${target.board}. A missing listing is not automatically classified as closed.`);void startDiscovery([target],null,job.id);});return button;}
/**
 * Formats the current recorded age with its availability caveat.
 * @param {object} value Saved observation.
 * @param {number} elapsed Additional elapsed seconds.
 * @returns {string} Human-readable age or unknown notice.
 */
function listingObservationText(value,elapsed=0){value=currentListingObservation(value,elapsed);if(value.status==='unknown')return 'Last recorded time unknown · availability unverified';const hours=Math.floor(value.age_seconds/3600),age=hours<1?'less than an hour ago':hours<48?`${hours} ${hours===1?'hour':'hours'} ago`:`${Math.floor(hours/24)} days ago`;return `Last recorded ${age}${value.status==='old'?' · refresh recommended':''} · availability unverified`;}
/**
 * Describes a reopened prior duplicate decision after one listing changed.
 * @param {object} pair Pending pair and previous decision.
 * @param {string} jobId Displayed job ID.
 * @returns {string|null} Historical decision and changed-listing notice, or null.
 */
function priorDuplicateDecisionText(pair,jobId){const prior=pair?.previous_decision;if(pair?.status!=='pending'||!prior)return null;const previous=prior.status==='different'?'Previously marked as different positions.':prior.status==='same'?(prior.preferred_job===jobId?'Previously marked as the same position; this listing was kept.':'Previously marked as the same position; the other listing was kept.'):null;if(!previous)return null;const changed=prior.changed_job===jobId?'This listing changed.':'The other listing changed.';return `${previous} ${changed} Review the pair again.`;}
/**
 * Reads or selects the exact saved duplicate-review pair.
 * @param {string} id First saved job ID.
 * @param {string} other Distinct counterpart job ID.
 * @param {boolean} boardMatch Whether the selected pair came from related board postings.
 * @returns {Promise<object>} Matching pair with verified counterpart identity.
 * @throws {Error} Invalid or mismatched pair response, or workspace request failure.
 */
async function openDuplicatePair(id, other, boardMatch = false) {
 const {pair} = await api('/api/duplicates/select-pair', {id, other, ...(boardMatch ? {board_match: true} : {})});
 if (!pair || !['pending', 'same', 'different'].includes(pair.status)
     || ![pair.job_a, pair.job_b].includes(id) || ![pair.job_a, pair.job_b].includes(other)
     || pair.other?.id !== other) {
  throw new Error('The review did not return the selected listings.');
 }
 return pair;
}

/**
 * Builds a lazy picker for comparing another saved job.
 * @param {object} job Displayed saved job.
 * @param {Function} showPair Receives an admitted pair for review.
 * @returns {HTMLDetailsElement} Scoped counterpart picker.
 */
function duplicatePairPicker(job, showPair) {
 const picker = element('details', '', 'duplicate-pair-picker');
 const feedback = element('p', '', 'footnote');
 feedback.setAttribute('role', 'status');
 picker.append(element('summary', 'Compare another saved job'), feedback);
 picker.addEventListener('toggle', setup);

 function setup() {
  if (!picker.open) return;
  picker.removeEventListener('toggle', setup);
  const {field, select} = documentJobPicker('Saved job to compare', null, {disabledId: job.id});
  const open = element('button', 'Open pair review');
  open.type = 'button';
  picker.append(field, open);
  open.addEventListener('click', async () => {
   const other = select.value;
   if (!other || other === job.id) { feedback.textContent = 'Choose a different saved job.'; return; }
   open.disabled = field.disabled = true;
   feedback.textContent = 'Opening duplicate review…';
   try {
    const pair = await openDuplicatePair(job.id, other);
    if (!picker.isConnected) return;
    picker.open = false;
    feedback.textContent = '';
    showPair(pair);
   } catch (error) {
    if (picker.isConnected) { feedback.textContent = error.message; open.focus(); }
   } finally { open.disabled = field.disabled = false; }
  });
 }
 return picker;
}

/**
 * Builds the related board-posting evidence and paging controller.
 * @param {object} job Current Greenhouse saved job.
 * @param {Function} showPair Receives a selected exact review pair.
 * @returns {object} Section, initial load and invalidating hide controls.
 */
function relatedGreenhouseReview(job, showPair) {
 const section = element('section', '', 'duplicate-board-postings');
 section.hidden = true;
 const heading = element('h4', 'Other postings for this job');
 heading.tabIndex = -1;
 const status = element('p', '', 'footnote');
 status.setAttribute('role', 'status');
 const list = element('ul');
 const controls = element('div', '', 'multi-paging');
 const previous = element('button', 'Previous related postings');
 const next = element('button', 'Next related postings');
 for (const button of [previous, next]) button.type = 'button';
 controls.append(previous, next);
 section.append(heading, status, list, controls);

 let request = 0, page = 0, nextCursor = null, opening = false;
 const anchors = [null];

 async function load(index, moveFocus = false) {
  const current = ++request;
  previous.disabled = next.disabled = true;
  status.textContent = 'Loading related postings…';
  try {
   const data = await api('/api/duplicates/related', {id: job.id, after: anchors[index]});
   if (!section.isConnected || current !== request) return;
   if (data.job_id !== job.id || !Array.isArray(data.jobs) || data.jobs.some(other =>
    typeof other.id !== 'string' || !other.id || other.id === job.id || typeof other.title !== 'string')
    || (data.next_cursor !== null && (typeof data.next_cursor !== 'string' || data.next_cursor !== data.jobs.at(-1)?.id))) {
    throw new Error('The board returned an invalid related-posting page.');
   }
   page = index;
   nextCursor = data.next_cursor;
   section.hidden = page === 0 && data.jobs.length === 0;
   status.textContent = data.jobs.length ? `${data.jobs.length} ${data.jobs.length === 1 ? 'posting' : 'postings'} on page ${page + 1}`
    : 'No more related postings.';
   list.replaceChildren(...data.jobs.map(other => {
    const row = element('li');
    const label = [other.title, other.location].filter(Boolean).join(' · ');
    const button = element('button', `Review ${label}`);
    button.type = 'button';
    button.addEventListener('click', async () => {
     if (opening || current !== request) return;
     opening = true;
     button.disabled = true;
     try {
      const pair = await openDuplicatePair(job.id, other.id, true);
      if (section.isConnected && current === request) showPair(pair);
     } catch (error) {
      if (section.isConnected && current === request) {
       status.textContent = error.message;
       button.disabled = false;
       button.focus();
      }
     } finally {
      opening = false;
      button.disabled = false;
     }
    });
    row.append(button);
    if (other.canonical_url) row.append(element('p', other.canonical_url, 'footnote'));
    return row;
   }));
  } catch (error) {
   if (section.isConnected && current === request) {
    section.hidden = false;
    status.textContent = `Could not load related postings. ${error.message}`;
   }
  } finally {
   if (section.isConnected && current === request) {
    previous.disabled = page === 0;
    next.disabled = nextCursor === null;
    controls.hidden = previous.disabled && next.disabled;
    if (moveFocus && !section.hidden) heading.focus();
   }
  }
 }

 previous.addEventListener('click', () => load(page - 1, true));
 next.addEventListener('click', () => {
  anchors[page + 1] = nextCursor;
  return load(page + 1, true);
 });
 return {section, load: () => load(0), hide() { request++; section.hidden = true; }};
}

let duplicateComparisonFollowing = false;

/**
 * Builds the ordered pair's advisory comparison and exact receipt recovery.
 * @param {object} job First saved listing.
 * @param {object} other Second saved listing.
 * @param {number} revision Current duplicate review revision.
 * @returns {{compare: HTMLButtonElement, resultBox: HTMLElement}} Controls and output.
 */
function duplicateComparison(job, other, revision) {
  const compare = element('button', 'Compare with local AI');
  const resultBox = element('div', '', 'duplicate-comparison');
  resultBox.setAttribute('aria-live','polite');
  const key = 'waypoint-duplicate-comparison';
  const samePair = receipt => receipt?.first === job.id && receipt.second === other.id;
  compare.type = 'button';

  function savedReceipt() {
    try {
      const receipt = JSON.parse(sessionStorage.getItem(key) || 'null');
      if ([receipt?.task,receipt?.first,receipt?.second].every(value=>typeof value==='string' && value.trim())
        && (receipt.revision === undefined || (Number.isSafeInteger(receipt.revision) && receipt.revision > 0))
        && (!receipt.task.startsWith('duplicate-compare-') || receipt.revision !== undefined)) return receipt;
    } catch (_) {}
    sessionStorage.removeItem(key);
    return null;
  }
  const sameReceipt = (saved,receipt) => saved?.task===receipt.task && saved.first===receipt.first && saved.second===receipt.second && saved.revision===receipt.revision;
  function clearReceipt(receipt) {
    if(sameReceipt(savedReceipt(),receipt))sessionStorage.removeItem(key);
  }
  if (samePair(savedReceipt())) compare.textContent = 'Resume comparison';

  function offerEarlierRecovery(expected) {
    const recover=element('button','Check earlier comparison status');
    recover.type='button';
    recover.addEventListener('click',()=>follow(expected));
    resultBox.append(recover);
  }

  async function follow(expectedEarlier=null) {
    if (compare.disabled || duplicateComparisonFollowing) return;
    compare.disabled = true;
    duplicateComparisonFollowing = true;
    resultBox.replaceChildren(element('p','Comparing the listings locally…'));
    let receipt = savedReceipt(), startError;
    const earlier=receipt && !samePair(receipt);
    const stillVisible = () => resultBox.isConnected;
    try {
      if(expectedEarlier && (!earlier || !sameReceipt(receipt,expectedEarlier)))throw new Error('The earlier comparison receipt changed. Check the current pair before starting again.');
      if(earlier && !expectedEarlier) {
        resultBox.replaceChildren(element('p','Another comparison is pending. Return to the original pair, or check whether the earlier comparison ended without displaying its advice here.','review-label'));
        offerEarlierRecovery(receipt);
        return;
      }
      if (!receipt) {
        if (!Number.isSafeInteger(revision) || revision < 1) throw new Error('Refresh the duplicate pair before comparing.');
        const requestId = newDraftRequestId();
        receipt = {task:`duplicate-compare-${requestId}`,first:job.id,second:other.id,revision};
        sessionStorage.setItem(key,JSON.stringify(receipt));
        try {
          const started = await api('/api/duplicates/compare-start',{first:receipt.first,second:receipt.second,revision,request_id:requestId});
          if(started?.task_id!==receipt.task)throw new Error('The comparison start reply did not match its request.');
        } catch(error) {
          if(error.httpStatus>=400 && error.httpStatus<500 && error.httpStatus!==408) {
            clearReceipt(receipt);
            throw error;
          }
          startError=error;
        }
      }
      const scope = {task_id:receipt.task,first:receipt.first,second:receipt.second,...(receipt.revision===undefined?{}:{revision:receipt.revision})};
      const deadline = performance.now()+240000;
      for(let attempt=0;attempt<240 && stillVisible();attempt++) {
        const remaining=deadline-performance.now();
        if(remaining<=0)break;
        await new Promise(resolve=>setTimeout(resolve,Math.min(1000,remaining)));
        if(!stillVisible())return;
        if(performance.now()>=deadline)break;
        let result;
        try {
          result=await api('/api/duplicates/compare-status',scope);
        } catch(error) {
          if(error.httpStatus===400 && ['Duplicate comparison not found','Duplicate comparison belongs to a different pair or revision'].includes(error.message)) {
            clearReceipt(receipt);
            if(error.message==='Duplicate comparison not found')throw startError||error;
          }
          throw error;
        }
        if(!stillVisible())return;
        if(result?.first_id!==receipt.first || result.second_id!==receipt.second
          || (receipt.revision!==undefined && result.pair_revision!==receipt.revision)
          || !['running','complete','failed'].includes(result.status)
          || (result.status==='complete' && (!['possibly_same','possibly_different','uncertain'].includes(result.assessment?.verdict)
            || typeof result.assessment.reason!=='string'))) {
          throw new Error('The comparison status was incomplete or did not match the original pair.');
        }
        if(result.status==='running')continue;
        clearReceipt(receipt);
        if(earlier) {
          resultBox.replaceChildren(element('p',result.status==='complete'
            ? 'The earlier comparison finished. Its advice belongs to the original pair. You can compare this pair now.'
            : `The earlier comparison ended: ${result.error||'Comparison failed'}. You can compare this pair now.`,'review-label'));
          return;
        }
        if(result.status!=='complete')throw new Error(result.error||'Comparison failed');
        if(receipt.revision!==undefined && receipt.revision!==revision)throw new Error('The duplicate pair changed; refresh and compare again.');
        const assessment=result.assessment;
        const labels={possibly_same:'May be the same position',possibly_different:'May be different positions',uncertain:'Insufficient evidence'};
        resultBox.replaceChildren(
          element('p',`${labels[assessment.verdict]}: ${assessment.reason}`),
          element('p','Review the original listings before deciding. The model can draw the wrong conclusion from exact quotes.','footnote')
        );
        if(assessment.evidence_incomplete)resultBox.append(element('p','The model did not cite both listings. The comparison remains uncertain.','review-label'));
        if(result.first_truncated || result.second_truncated)resultBox.append(element('p','The model saw only part of one or both listings. Review the complete listings before deciding.','review-label'));
        if(assessment.first_excerpt)resultBox.append(element('p',`This listing: ${assessment.first_excerpt}`,'footnote'));
        if(assessment.second_excerpt)resultBox.append(element('p',`Other listing: ${assessment.second_excerpt}`,'footnote'));
        return;
      }
      if(stillVisible())throw new Error('The comparison is still running. Retry to check the original result.');
    } catch(error) {
      if(stillVisible()) {
        const saved=savedReceipt();
        resultBox.replaceChildren(element('p',`${error.message}${samePair(saved)?' Retry to recover the comparison.':''}`,'review-label'));
        if(saved && !samePair(saved))offerEarlierRecovery(saved);
      }
    } finally {
      duplicateComparisonFollowing=false;
      compare.textContent=samePair(savedReceipt())?'Retry comparison':'Compare with local AI';
      compare.disabled=false;
    }
  }
  compare.addEventListener('click',()=>follow());
  return {compare,resultBox};
}

/**
 * Renders saved publication and observation dates without deciding vacancy identity.
 * @param {object} job First saved listing.
 * @param {object} other Second saved listing.
 * @returns {HTMLElement[]} Source and date evidence for the pair.
 */
function duplicateReviewEvidence(job,other) {
  const date = value => {
    if(typeof value!=='string' || !/^\d{1,13}$/.test(value))return 'not stated';
    const seconds=Number(value);
    if(!Number.isSafeInteger(seconds) || seconds<=0)return 'not stated';
    const utc=new Date(seconds*1000);
    return Number.isFinite(utc.getTime())?utc.toISOString().split('T')[0]:'not stated';
  };
  const source = value => typeof value==='string' && value.trim()?value.replace(/_/g,' '):'not stated';
  if(![job,other].some(item=>item.source || item.posted_at || item.first_seen || item.last_seen))return [];
  return [
    element('p',`Sources: this listing ${source(job.source)} · other listing ${source(other.source)}.`,'footnote'),
    element('p',`Source-reported posting dates (UTC): this listing ${date(job.posted_at)} · other listing ${date(other.posted_at)}.`,'footnote'),
    element('p',`First observed in this workspace: this listing ${date(job.first_seen)} · other listing ${date(other.first_seen)}. Last observed: this listing ${date(job.last_seen)} · other listing ${date(other.last_seen)}.`,'footnote'),
    element('p','Different dates can reflect reposting, syndication or corrections. Dates and identifiers alone do not prove two jobs are the same or still available.','footnote')
  ];
}

/**
 * Renders the selected saved pair, comparison evidence and explicit duplicate decisions.
 * @param {object} job Displayed saved job.
 * @param {object} pair Saved pair and counterpart evidence.
 * @param {object} options Optional kept-job navigation and pair refresh callbacks.
 * @returns {HTMLElement} Pair review article preserving existing/saved decisions.
 */
function duplicateReviewPair(job, pair, {openKept = openJobDetails, refreshPair = refresh} = {}) {
 const entry = element('article', '', 'duplicate-review-pair');
 const otherId = pair.job_a === job.id ? pair.job_b : pair.job_a;
 const other = pair.other?.id === otherId ? pair.other : null;
 const description = other ? `${other.title} · ${other.employer} · ${other.location || 'Location not stated'}` : 'another listing';
 if (pair.status === 'different') {
  entry.append(element('p', `Previously marked as different jobs. Other listing: ${description}`, 'review-label'));
  return entry;
 }
 if (pair.status === 'same') {
  const outcome = pair.preferred_job === job.id ? 'Same position confirmed. This listing is kept.' : 'Same position confirmed. Use the kept listing.';
  entry.append(element('p', `${outcome} Other listing: ${description}`, 'review-label'));
  if (other && pair.preferred_job === otherId) {
   const open = element('button', 'Open kept listing', 'button-secondary');
   open.type = 'button';
   open.addEventListener('click', () => openKept(otherId));
   entry.append(open);
  }
  return entry;
 }
 entry.append(element('p', `Possible duplicate: ${description}. ${pair.reason}`, 'review-label'));
 if (pair.status !== 'pending' || !other) return entry;
 if (other.canonical_url) entry.append(element('p', other.canonical_url, 'footnote'));
 const previous = priorDuplicateDecisionText(pair, job.id);
 if (previous) entry.append(element('p', previous, 'footnote'));
 if (job.requisition_id || other.requisition_id) {
  entry.append(element('p', `Saved identifiers: this listing ${job.requisition_id || 'not stated'} · other listing ${other.requisition_id || 'not stated'}.`, 'footnote'));
 }
 entry.append(...duplicateReviewEvidence(job,other));
 const actions = element('div', '', 'multi-paging');
 const {compare, resultBox} = duplicateComparison(job, other, pair.revision);
 const keep = element('button', 'Same job, keep this');
 const different = element('button', 'Different jobs');
 for (const [button, same] of [[keep, true], [different, false]]) {
  button.type = 'button';
  button.addEventListener('click', async () => {
   keep.disabled = different.disabled = true;
   try {
    await api('/api/duplicates/decide', { keep_or_first: job.id, other: otherId, same, revision: pair.revision });
   } catch (error) {
    notify(error.message);
    await refreshPair().catch(() => {});
    keep.disabled = different.disabled = false;
    return;
   }
   notify('Duplicate decision saved');
   await refreshPair().catch(() => notify('Decision saved. Refresh the listing to see the current pair.'));
  });
 }
 actions.append(compare, keep, different);
 entry.append(actions, resultBox);
 return entry;
}

/**
 * Builds the lazy paged duplicate-review disclosure for one saved job.
 * @param {object} job Displayed saved job.
 * @param {boolean} expanded Whether the first page should load immediately.
 * @param {boolean} allowSelection Whether a different saved counterpart may be chosen.
 * @param {object} actions Optional scoped pair-action callbacks.
 * @returns {HTMLDetailsElement} Paged pair review with explicit selection when enabled.
 */
function duplicateReview(job, expanded, allowSelection = false, actions) {
 const panel = element('details', '', 'duplicate-review');
 panel.dataset.jobId = job.id;
 panel.open = expanded;
 const list = element('div', '', 'duplicate-review-list');
 const status = element('p', '', 'footnote duplicate-review-status');
 status.setAttribute('role', 'status');
 const controls = element('div', '', 'multi-paging');
 const previous = element('button', 'Previous pairs');
 const next = element('button', 'Next pairs');
 const reload = element('button', 'Refresh pairs');
 for (const button of [previous, next, reload]) button.type = 'button';
 previous.disabled = next.disabled = true;
 controls.append(previous, next, reload);
 panel.append(element('summary', 'Duplicate review'));
 if (allowSelection) panel.append(duplicatePairPicker(job, showSelectedPair));
 const related = allowSelection && job.source === 'greenhouse' ? relatedGreenhouseReview(job, showSelectedPair) : null;
 if (related) panel.append(related.section);
 panel.append(status, controls, list);

 const anchors = [null];
 let index = 0;
 let nextCursor = null;
 let loading = false;
 let loaded = false;
 let requestedPage = 0;
 function showSelectedPair(pair) {
  related?.hide();
  requestedPage++;
  loading = false;
  loaded = true;
  index = 0;
  nextCursor = null;
  anchors.length = 1;
  previous.disabled = next.disabled = true;
  reload.disabled = false;
  reload.textContent = 'Show all pairs';
  status.textContent = 'Selected pair';
  const selected = duplicateReviewPair(job, pair, actions);
  selected.tabIndex = -1;
  list.replaceChildren(selected);
  selected.focus();
 }
 async function load(page, after) {
  if (loading || !panel.isConnected) return;
  const request = ++requestedPage;
  loading = true;
  previous.disabled = next.disabled = reload.disabled = true;
  status.textContent = 'Loading duplicate comparisons…';
  try {
   const data = await api('/api/duplicates/review-page', { id: job.id, after });
   if (!panel.isConnected || request !== requestedPage) return;
   if (!Array.isArray(data.pairs) || !Number.isSafeInteger(data.total) || data.total < data.pairs.length
       || data.pairs.some(pair => pair.job_a !== job.id && pair.job_b !== job.id)
       || (data.next_cursor !== null && (typeof data.next_cursor !== 'string' || !data.next_cursor))) {
    throw new Error('The duplicate review returned an invalid page.');
   }
   list.replaceChildren(...data.pairs.map(pair => duplicateReviewPair(job, pair, actions)));
   index = page;
   anchors[index] = after;
   anchors.length = index + 1;
   nextCursor = data.next_cursor;
   loaded = true;
   reload.textContent = 'Refresh pairs';
   status.textContent = data.total === 0 ? 'No saved duplicate comparisons.'
    : `Page ${index + 1} · ${data.pairs.length} shown · ${data.total} ${data.total === 1 ? 'comparison' : 'comparisons'}`;
  } catch (error) {
   if (panel.isConnected && request === requestedPage) status.textContent = `Could not load duplicate review. ${error.message}`;
  } finally {
   if (request === requestedPage) {
    loading = false;
    previous.disabled = index === 0;
    next.disabled = nextCursor === null;
    reload.disabled = false;
   }
  }
 }
 previous.addEventListener('click', () => load(index - 1, anchors[index - 1]));
 next.addEventListener('click', () => load(index + 1, nextCursor));
 function loadFirst() {
  void load(0, null);
  void related?.load();
 }
 reload.addEventListener('click', loadFirst);
 const revealed = () => { if (panel.open && !loaded && !loading) loadFirst(); };
 panel.addEventListener('toggle', revealed);
 if (expanded) queueMicrotask(revealed);
 return panel;
}
/**
 * Returns the current local job rows matching visibility, review, observation and search filters.
 * @returns {object[]} Filtered rows in current workspace order.
 */
function filteredJobRows() {
  const query = document.querySelector('#filter').value.toLowerCase();
  const visibility = document.querySelector('#job-visibility-filter')?.value;
  const reviewIds = document.querySelector('#review-only').checked
    ? new Set(state.reviews.map(review => review.job_id)) : null;
  const observationOnly = document.querySelector('#observation-filter')?.checked;
  const elapsed = observationOnly ? observationElapsedSeconds() : null;
  return state.jobs.filter(row => {
    const {job} = row;
    if (visibility === 'archived' && row.archived !== true) return false;
    if (visibility === 'availability' && !jobNeedsAvailabilityReview(row)) return false;
    if ((!visibility || visibility === 'active') && !activeWorkspaceJob(row)) return false;
    if (reviewIds && !reviewIds.has(job.id)) return false;
    if (observationOnly && !jobNeedsAvailabilityReview(row) && !jobObservationNeedsReview(row.observation, elapsed)) return false;
    return !query || `${job.title} ${job.employer} ${job.location}`.toLowerCase().includes(query);
  });
}
/**
 * Orders a copy of the supplied rows by reviewed score, keeping exclusions last and ties stable.
 * @param {object[]} rows Original rows.
 * @param {Map<string,number>} scores Available reviewed scores keyed by job ID.
 * @returns {object[]} Ordered rows with missing scores after scored rows within their group.
 */
function orderByReviewedFit(rows, scores) {
  const entries = rows.map((row, index) => ({
    row, index, score: scores.get(row.job?.id ?? row.id),
    excluded: row.excluded === true || (Array.isArray(row.excluded_reasons) && row.excluded_reasons.length > 0),
  }));
  return entries.sort((a, b) => {
    if (a.excluded !== b.excluded) return a.excluded ? 1 : -1;
    if (a.score === b.score) return a.index - b.index;
    if (a.score === undefined) return 1;
    if (b.score === undefined) return -1;
    return b.score - a.score;
  }).map(item => item.row);
}

/**
 * Invalidates the retained reviewed/attention sort and restores its toolbar defaults.
 * @returns {void}
 */
function resetReviewedOrder(){reviewedOrderGeneration++;reviewedOrder=null;attentionSnapshot=false;document.querySelector('#sort-reviewed').disabled=false;document.querySelector('#sort-attention').disabled=false;document.querySelector('#sort-default').hidden=true;document.querySelector('#sort-reviewed-status').textContent='';}
/**
 * Invalidates the current sort generation and notifies users of changed fit data.
 * @returns {void} Does not silently reorder the retained snapshot.
 */
function reviewedOrderChanged(){const button=document.querySelector('#sort-reviewed'),attention=document.querySelector('#sort-attention'),wasRunning=button.disabled||attention.disabled;reviewedOrderGeneration++;button.disabled=false;attention.disabled=false;if(reviewedOrder||wasRunning)document.querySelector('#sort-reviewed-status').textContent='Fit information changed; sort again to update this snapshot.';}

/**
 * Returns a current reviewed score only for a valid informative range.
 * @param {object} item Saved fit score, status and reviewed range.
 * @returns {number|undefined} Eligible score, or undefined for stale/invalid/uninformative evidence.
 */
function reviewedFitScore(item) {
  const range = item.review_range, score = item.review_score;
  if (item.status === 'current' && Number.isInteger(score) && score >= 0 && score <= 100
      && range && Number.isInteger(range.lower) && Number.isInteger(range.upper)
      && range.lower >= 0 && range.upper <= 100 && range.lower <= score && score <= range.upper
      && !(range.lower === 0 && range.upper === 100)) return score;
}

/**
 * Returns the advisory attention priority from coverage and possible conflicts.
 * @param {object} item Current or historical assessment evidence.
 * @returns {number} Priority zero through three; unknown or incomplete evidence is not highest fit.
 */
function fitAttentionPriority(item){if(item.status!=='current')return 1;const r=item.requirement_coverage,p=item.preference_coverage;if(r==='possible_conflict'||p==='possible_conflict')return 3;if(r==='needs_review'||p==='needs_review')return 2;if(r!=='supported'||!['included','not_requested'].includes(p)||item.qualification_coverage!=='complete')return 1;return 0;}

/**
 * Confirms that the saved inputs used to sort still match the workspace.
 * @param {?string} revision Revision returned by the assessment batch reads.
 * @returns {Promise<void>} Resolves when the revision is current or there were no rows.
 * @throws {Error} The revision changed or the verification response was incomplete.
 */
async function checkFitSortRevision(revision) {
  if (!revision) return;
  const response = await api('/api/fit/batch', {ids: [], sort_revision: revision});
  if (response?.sort_revision !== revision) throw new Error('The saved assessment revision could not be verified.');
}

/**
 * Reads one consistent revision of saved scores for the requested jobs.
 * @param {string[]} ids Jobs in the view's default order.
 * @param {boolean} attention Whether to score assessment attention instead of reviewed fit.
 * @param {() => boolean} isCurrent Whether the requesting view still owns this sort.
 * @param {(message: string) => void} progress Displays assessment coverage as batches return.
 * @returns {Promise<?{scores: Map<string,number>, message: string, revision: ?string}>} Scores and their revision, or null after a superseding action.
 * @throws {Error} A batch failed or contained incomplete or conflicting results.
 */
async function collectFitSort(ids, attention, isCurrent, progress) {
  const scores = new Map(), counts = [0, 0, 0, 0];
  const label = attention ? 'saved assessments' : 'saved reviews';
  let revision = null;
  progress(`Checking ${label}: 0 of ${ids.length} jobs…`);
  for (let offset = 0; offset < ids.length; offset += 20) {
    if (!isCurrent()) return null;
    const batch = ids.slice(offset, offset + 20);
    const response = await api('/api/fit/batch', {ids: batch, sort_revision: revision});
    if (!isCurrent()) return null;
    const items = response?.results;
    if (!Array.isArray(items) || items.length !== batch.length
        || new Set(items.map(item => item?.id)).size !== batch.length
        || items.some(item => !batch.includes(item?.id))) {
      throw new Error(attention ? 'Saved assessment results were incomplete' : 'Saved review results were incomplete');
    }
    if (typeof response.sort_revision !== 'string' || !/^[a-f0-9]{64}$/.test(response.sort_revision)
        || (revision && revision !== response.sort_revision)) {
      throw new Error('The saved assessment revision could not be verified.');
    }
    revision = response.sort_revision;
    for (const item of items) {
      const score = attention ? fitAttentionPriority(item) : reviewedFitScore(item);
      if (score !== undefined) scores.set(item.id, score);
      if (attention) counts[score]++;
    }
    progress(`Checking ${label}: ${offset + batch.length} of ${ids.length} jobs…`);
  }
  const message = attention
    ? `Fit review order — possible conflicts: ${counts[3]}; unknown required criteria or preferences: ${counts[2]}; missing assessments or incomplete input: ${counts[1]}; no flagged issue: ${counts[0]}. Search-constraint mismatches remain last. This is an AI snapshot, not an eligibility decision; sort again after an assessment changes.`
    : `Sorted ${scores.size} reviewed matches; other jobs remain in default order. Constraint mismatches remain last. This is a snapshot; sort again after changing a review.`;
  return {scores, message, revision};
}

/**
 * Collects and verifies a bounded current fit-sort snapshot before updating the visible ordering.
 * @param {boolean} attention Choose attention priority instead of reviewed score.
 * @returns {Promise<void>} Updates only the owning sort generation and reports failures.
 */
async function sortSavedFit(attention) {
  const rows = filteredJobRows();
  const buttons = ['#sort-reviewed', '#sort-attention'].map(selector => document.querySelector(selector));
  const status = document.querySelector('#sort-reviewed-status');
  if (rows.length > FIT_SORT_LIMIT) {
    status.textContent = attention ? 'Narrow the search to 2,000 jobs or fewer to prioritize fit review.'
      : 'Narrow the search to 2,000 jobs or fewer to sort reviewed matches.';
    return;
  }
  const generation = ++reviewedOrderGeneration;
  const isCurrent = () => generation === reviewedOrderGeneration;
  attentionSnapshot = attention;
  for (const button of buttons) button.disabled = true;
  try {
    const result = await collectFitSort(rows.map(row => row.job.id), attention, isCurrent, message => {
      status.textContent = message;
    });
    if (!result || !isCurrent()) return;
    await checkFitSortRevision(result.revision);
    if (!isCurrent()) return;
    reviewedOrder = result.scores;
    jobPage = 0;
    document.querySelector('#sort-default').hidden = false;
    status.textContent = result.message;
    renderJobs();
  } catch (error) {
    if (isCurrent()) status.textContent = attention ? `Could not prioritize fit review: ${error.message}`
      : `Could not sort reviewed matches: ${error.message}`;
  } finally {
    if (isCurrent()) for (const button of buttons) button.disabled = false;
  }
}

/**
 * Starts the reviewed-score ordering of the filtered saved jobs.
 * @returns {Promise<void>} Settles the current reviewed-score sort.
 */
function sortByReviewedFit() { return sortSavedFit(false); }
/**
 * Starts the assessment-attention ordering of the filtered saved jobs.
 * @returns {Promise<void>} Settles the current attention sort.
 */
function sortByFitAttention() { return sortSavedFit(true); }

/**
 * Updates the current saved job selection and its best-effort tab persistence.
 * @param {string|null} jobId Selected saved job ID or null.
 * @returns {boolean} True when the selected job changed.
 */
function setActiveJob(jobId) {
  if (activeJobId === jobId) return false;
  activeJobId = jobId;
  try {
    if (jobId) sessionStorage.setItem(activeJobKey, jobId);
    else sessionStorage.removeItem(activeJobKey);
  } catch (_) { /* Selection still works without browser storage. */ }
  return true;
}

/**
 * Opens the selected saved job details using scoped lookup when available.
 * @param {string} jobId Saved job ID.
 * @returns {Promise<void>|undefined} Scoped lookup promise or immediate local selection/focus.
 */
function openJobDetails(jobId) {
  if (openScopedSavedJob) return openScopedSavedJob(jobId).catch(error => notify(error.message));
  if (setActiveJob(jobId)) renderJobs();
  setWorkspaceView('job', 'push');
  focusWorkspaceRegion('workspace-pane');
  document.querySelector('#job-details-heading').focus({ preventScroll: true });
}

/**
 * Opens the job named by an accepted save receipt.
 * @param {string} id Exact ID returned by the save.
 * @param {() => boolean} [isCurrent] Whether the user still wants this job opened.
 * @returns {Promise<void>} Resolves after opening the current job or yielding to a newer selection.
 * @throws {Error} The saved job could not be read or no longer exists.
 */
async function openConfirmedSavedJob(id, isCurrent = () => true) {
  const hasJob = () => state.jobs.some(row => row.job.id === id);
  if (!openScopedSavedJob && !hasJob()) await refreshBatchWorkspace();
  if (!isCurrent()) return;
  if (openScopedSavedJob) return openScopedSavedJob(id, isCurrent);
  if (!hasJob()) throw new Error('The saved job is no longer available.');
  openJobDetails(id);
}

/**
 * Returns keyboard focus to the saved jobs pane and its relevant control.
 * @returns {void}
 */
function returnToSavedJobs() {
  focusWorkspaceRegion('jobs-pane');
  const selected = document.querySelector('#jobs .job-title[aria-pressed="true"]');
  const target = selected ?? document.querySelector(rankedRecovery ? '#jobs input[type="search"]' : '#filter');
  target.scrollIntoView({ behavior: 'instant', block: 'nearest' });
  target.focus({ preventScroll: true });
}

/**
 * Builds the explicit shortlist control for a saved job and refreshes that job after admission.
 * @param {object} job - Saved job identity.
 * @param {Function} refreshJob - Refreshes the affected view.
 * @returns {HTMLButtonElement} Button with duplicate-request protection.
 */
function shortlistJobButton(job, refreshJob = refresh) {
  const button = element('button', 'Shortlist', 'job-primary');
  button.type = 'button';
  button.disabled = shortlisting;
  button.dataset.shortlistJob = job.id;
  button.dataset.jobFocus = 'preparation';
  if (shortlistRequests.has(job.id)) button.setAttribute('aria-disabled', 'true');
  button.addEventListener('click', async () => {
    if (shortlisting || shortlistRequests.has(job.id)) return;
    setShortlistPending(job.id, true);
    try {
      await api('/api/shortlist', { id: job.id });
      try {
        await refreshJob();
        notify('Job shortlisted');
      } catch (error) {
        notify(`Job shortlisted. The view could not refresh. ${error.message}`);
      }
    } catch (error) {
      if (error.code === 'shortlist_inactive') {
        try { await refreshJob(); }
        catch (readError) {
          notify(`${error.message} Job details could not refresh. ${readError.message}`);
          return;
        }
      }
      notify(error.message);
    } finally {
      setShortlistPending(job.id, false);
    }
  });
  return button;
}

/**
 * Updates the shortlist reservation and accessibility state of controls for the matching saved job.
 * @param {string} jobId - Saved job ID.
 * @param {boolean} pending - Whether the shortlist operation is pending.
 * @returns {void} Updates matching controls and reservation state.
 */
function setShortlistPending(jobId, pending) {
  if (pending) shortlistRequests.add(jobId);
  else shortlistRequests.delete(jobId);
  for (const button of document.querySelectorAll('button[data-shortlist-job]')) {
    if (button.dataset.shortlistJob !== jobId) continue;
    if (pending) button.setAttribute('aria-disabled', 'true');
    else button.removeAttribute('aria-disabled');
  }
}

/**
 * Builds an archive or restore control bound to the current saved visibility revision.
 * @param {object} row - Current saved row and archive revision.
 * @param {object} options - Optional scoped apply and reload callbacks.
 * @returns {HTMLButtonElement} Explicit visibility control with conflict recovery.
 */
function jobVisibilityButton(row, { apply, reload = refresh } = {}) {
  const { job } = row;
  const archived = row.archived !== true;
  const revision = row.archive_revision ?? 0;
  const savedNotice = archived ? 'Job archived' : 'Job restored';
  const button = element('button', archived ? 'Archive job' : 'Restore job', 'button-secondary');
  button.type = 'button';
  button.dataset.jobFocus = 'visibility';
  button.dataset.jobVisibility = job.id;
  if (jobVisibilityRequests.has(job.id)) button.setAttribute('aria-disabled', 'true');
  button.addEventListener('click', async () => {
    if (jobVisibilityRequests.has(job.id)) return;
    if (!Number.isSafeInteger(revision) || revision < 0) {
      notify('Job visibility could not be verified. Reload the workspace to try again.');
      return;
    }
    jobVisibilityRequests.add(job.id);
    button.setAttribute('aria-disabled', 'true');
    try {
      const saved = await api('/api/jobs/visibility', { id: job.id, archived, archive_revision: revision });
      if (saved?.archived !== archived || !Number.isSafeInteger(saved.archive_revision) || saved.archive_revision !== revision + 1) {
        throw new Error('The saved job visibility could not be verified. Reload the workspace before trying again.');
      }
      if (apply) {
        apply(saved);
        notify(savedNotice);
        return;
      }
      const refreshFloor = Math.max(stateRefreshApplied, ...rankedRefreshPending);
      const readInProgress = refreshFloor > stateRefreshApplied;
      applySavedJobVisibility(job.id, saved, refreshFloor);
      if (readInProgress) {
        try {
          await refresh();
        } catch (_) {
          notify(`${savedNotice}. The workspace could not refresh.`);
          return;
        }
      }
      const latest = state.jobs.find(item => item.job.id === job.id);
      if ((latest?.archive_revision ?? 0) > saved.archive_revision) {
        notify('Job visibility changed again. Review the current status.');
      } else {
        notify(savedNotice);
      }
    } catch (error) {
      if (error.httpStatus === 409) {
        try {
          await reload();
          notify('This job changed in another window. Review its current status before trying again.');
        } catch (_) {
          notify('This job changed in another window. Reload the workspace before trying again.');
        }
      } else {
        if (error.httpStatus) notify(error.message);
        else {
          try {
            await reload();
            notify('The job visibility change could not be confirmed. Review its current status.');
          } catch (_) {
            notify('The job visibility change could not be confirmed. Reload the workspace before trying again.');
          }
        }
      }
    } finally {
      jobVisibilityRequests.delete(job.id);
      for (const action of document.querySelectorAll('button[data-job-visibility]')) {
        if (action.dataset.jobVisibility === job.id) action.removeAttribute('aria-disabled');
      }
    }
  });
  return button;
}

/**
 * Applies a newer acknowledged archive revision and excludes archived jobs from selections.
 * @param {string} id - Saved job ID.
 * @param {object} saved - Acknowledged visibility and archive revision.
 * @param {number} refreshFloor - Oldest accepted refresh sequence.
 * @returns {void} Updates local state and dependent views when the revision advances.
 */
function applySavedJobVisibility(id, saved, refreshFloor) {
  const row = state.jobs.find(item => item.job.id === id);
  if (!row || (row.archive_revision ?? 0) >= saved.archive_revision) return;
  stateRefreshApplied = Math.max(stateRefreshApplied, refreshFloor);
  state.jobs = state.jobs.map(item => item === row
    ? { ...item, archived: saved.archived, archive_revision: saved.archive_revision }
    : item);
  if (saved.archived) {
    selectedJobs.delete(id);
    reviewSelectedJobs.delete(id);
  }
  resetReviewedOrder();
  renderJobs();
  renderReviewQueue(reviewQueue.includes(id));
  scheduleAutomaticFit();
}

/**
 * Builds a manual review toggle using the displayed review revision when clearing reasons.
 * @param {object} job - Saved job.
 * @param {object|null} reviewEntry - Current review reason summary, if present.
 * @param {Function} refreshJob - Refreshes the affected job.
 * @returns {HTMLButtonElement} Explicit review action with duplicate-click protection.
 */
function jobReviewButton(job, reviewEntry, refreshJob = refresh) {
  const title = reviewEntry ? (reviewEntry.reason_count > 1 ? 'Clear all review reasons' : 'Clear review flag') : 'Mark for review';
  const button = element('button', title, 'button-secondary');
  button.type = 'button';
  button.dataset.jobFocus = 'review-flag';
  let saving = false;
  button.addEventListener('click', async () => {
    if (saving) return;
    saving = true;
    button.setAttribute('aria-disabled', 'true');
    try {
      const outcome = await api('/api/review', {
        id: job.id, required: !reviewEntry,
        ...(reviewEntry ? { revision: reviewEntry.revision } : {}),
      });
      const notice = !reviewEntry ? 'Marked for manual review.'
        : outcome.changed ? 'Review flag cleared.' : 'Review reasons changed. Check them again.';
      try {
        await refreshJob();
        notify(notice);
      } catch (error) {
        notify(`${notice} Job details could not refresh. ${error.message}`);
      }
    } catch (error) {
      notify(error.message);
    } finally {
      saving = false;
      button.removeAttribute('aria-disabled');
    }
  });
  return button;
}

/**
 * Selects a saved job and navigates to its application workspace.
 * @param {string} jobId - Saved job ID.
 * @returns {void} Updates workspace selection, history and focus.
 */
function openApplicationJob(jobId) {
  if (setActiveJob(jobId)) renderJobs();
  setWorkspaceView('applications', 'push');
  focusWorkspaceRegion('workspace-pane');
  document.querySelector('#applications-title').focus({ preventScroll: true });
}

/**
 * Formats source-reported Jobicy availability and its saved observation time.
 * @param {object} row - Saved row with optional Jobicy status.
 * @returns {string} Status notice or empty text without valid observation evidence.
 */
function jobicyStatusText(row) {
  const observation = row.jobicy_status;
  const label = { open: 'Jobicy reports this listing open', closed: 'Jobicy reports this listing closed',
    unknown: 'Jobicy could not verify availability' }[observation?.status];
  if (!label || !Number.isSafeInteger(observation.checked_at)) return '';
  const time = new Date(observation.checked_at * 1000);
  return Number.isNaN(time.getTime()) ? label : `${label} · Checked ${time.toLocaleString()}`;
}

/**
 * Builds an explicit source availability check for a supported saved Jobicy listing.
 * @param {object} row - Saved row and support flag.
 * @returns {HTMLButtonElement|null} Availability control or null when unsupported.
 */
function jobicyStatusButton(row) {
  if (row.jobicy_status_supported !== true) return null;
  const button = element('button', 'Check saved Jobicy listings', 'button-secondary');
  button.type = 'button';
  button.dataset.jobFocus = 'jobicy-check';
  button.title = 'Check this listing and up to 99 other saved Jobicy listings';
  if (checkingJobicy) button.setAttribute('aria-disabled', 'true');
  button.addEventListener('click', async () => {
    if (checkingJobicy) return;
    checkingJobicy = true;
    button.setAttribute('aria-disabled', 'true');
    try {
      const {task_id: task, listings} = await startPublicCheck(request => api('/api/jobicy-status/start', request), {id: row.job.id});
      notify(`Checking ${listings} saved Jobicy ${listings === 1 ? 'listing' : 'listings'}…`);
      const outcome = await waitForPublicCheck(() => api('/api/jobicy-status/poll', {task_id: task}), true);
      if (!outcome) throw new Error('Jobicy availability is still being saved. Reopen saved jobs to see the result.');
      if (outcome.status !== 'complete') throw new Error(outcome.error || 'Jobicy availability could not be checked');
      await refresh();
      notify('Jobicy availability check complete.');
    } catch (error) {
      notify(error.message);
    } finally {
      checkingJobicy = false;
      document.querySelector('#selected-job [data-job-focus="jobicy-check"]')?.removeAttribute('aria-disabled');
    }
  });
  return button;
}

/**
 * Builds job-specific detail controls appropriate to eligibility and saved state.
 * @param {object} row - Current saved job row.
 * @param {object|null} reviewEntry - Current review flag summary.
 * @returns {HTMLElement} Details action group.
 */
function jobDetailsActions(row, reviewEntry) {
  const {job} = row;
  const actions = element('div', '', 'selected-actions');
  const active = activeWorkspaceJob(row);
  if (active && job.state === 'discovered') actions.append(shortlistJobButton(job));
  if (active && ['shortlisted', 'prepared'].includes(job.state)) {
    const prepare = element('button', 'Open application preparation', 'job-primary');
    prepare.type = 'button';
    prepare.dataset.jobFocus = 'preparation';
    prepare.addEventListener('click', () => openApplicationJob(job.id));
    actions.append(prepare);
  }
  const original = originalJobLink(job);
  if (original) actions.append(original);
  actions.append(jobReviewButton(job, reviewEntry));
  return actions;
}

/**
 * Builds an external link to the saved canonical listing when available.
 * @param {object} job - Saved job with canonical URL.
 * @returns {HTMLAnchorElement|null} Link opening in a separate tab or null when no URL is saved.
 */
function originalJobLink(job) {
  if (!job.canonical_url) return null;
  const original = element('a', job.source === 'jobicy' ? 'View Jobicy listing' : 'View original job', 'selected-link');
  original.href = job.canonical_url;
  original.target = '_blank';
  original.rel = 'noopener noreferrer';
  original.dataset.jobFocus = 'original';
  return original;
}

/**
 * Reads and caches a matching saved description per displayed row identity.
 * @param {object} row - Saved row with job ID and content hash.
 * @returns {Promise<object>} Validated saved description; rejects an invalid response or failed read.
 */
function readSavedDescription(row) {
  if (!listingDescriptions.has(row)) {
    const pending = api('/api/listing-description', { id: row.job.id, content_hash: row.job.content_hash ?? null }).then(result => {
      if (result?.job_id !== row.job.id || typeof result.description !== 'string' || typeof result.truncated !== 'boolean') {
        throw new Error('The saved description response did not match this job.');
      }
      return result;
    }).catch(error => {
      listingDescriptions.delete(row);
      throw error;
    });
    listingDescriptions.set(row, pending);
  }
  return listingDescriptions.get(row);
}

/**
 * Displays the matching saved description and truncation notice or an explicit retry.
 * @param {object} row - Saved job row.
 * @param {HTMLElement} output - Description destination.
 * @returns {Promise<void>} Updates the destination only while it is attached.
 */
async function showSavedDescription(row, output) {
  output.replaceChildren(element('p', 'Loading saved description…'));
  try {
    const result = await readSavedDescription(row);
    if (!output.isConnected) return;
    output.replaceChildren(element('p', result.description.trim() || 'No description was saved for this listing.'));
    if (result.truncated) output.append(element('p', 'This excerpt was limited to the first 30,000 bytes.', 'footnote'));
  } catch (error) {
    if (!output.isConnected) return;
    const retry = element('button', 'Retry reading description', 'button-secondary');
    retry.type = 'button';
    retry.addEventListener('click', () => void showSavedDescription(row, output));
    output.replaceChildren(element('p', error.message, 'review-label'), retry);
  }
}

/**
 * Renders the selected job details, review evidence and scoped actions.
 * @param {object} row - Selected saved row.
 * @param {boolean} shown - Whether a matching job card is already shown.
 * @param {number} observationElapsed - Elapsed observation age in seconds.
 * @param {object|null} scoped - Optional scoped job actions and refresh context.
 * @returns {object|null} Selected card and badge binding when needed, otherwise null.
 */
function renderSelectedJob(row, shown, observationElapsed, scoped = null) {
  const panel = document.querySelector('#selected-job');
  const previouslyOpenedReview = panel.querySelector('.duplicate-review[open]')?.dataset.jobId;
  const previouslyOpenedReasons = panel.querySelector('.review-reason-manager[open]')?.dataset.jobId;
  panel.dataset.jobId = row?.job.id ?? '';
  const status = document.querySelector('#selected-job-status');
  const title = element('h2', row?.job.title ?? 'Select a saved job');
  title.id = 'job-details-heading';
  title.tabIndex = -1;
  title.dataset.jobFocus = 'heading';
  const back = element('button', 'Back to saved jobs', 'return-to-jobs');
  back.type = 'button';
  back.dataset.jobFocus = 'back';
  back.addEventListener('click', returnToSavedJobs);
  panel.replaceChildren(back);
  const visibility = row && !shown ? 'The selected job is outside these results.' : '';
  if (status.textContent !== visibility) status.textContent = visibility;
  if (!row) {
    panel.append(title, element('p', state.jobs.length
      ? 'Find the role you want in saved jobs.'
      : 'Find a job or add its listing URL to start reviewing it here.'));
    if (!state.jobs.length) {
      const find = element('button', 'Find jobs', 'job-primary');
      find.type = 'button';
      find.addEventListener('click', () => document.querySelector('#open-job-search').click());
      panel.append(find);
    }
    return null;
  }
  const { job } = row;
  const reviewEntry = scoped ? scoped.review : state.reviews.find(review => review.job_id === job.id);
  const head = element('div', '', 'selected-heading');
  const location = job.location ? job.location.split('\n').join(' · ') : '';
  head.append(title, element('p', [job.employer, location].filter(Boolean).join(' · ')));
  if (job.requisition_id) head.append(element('p', `Requisition ID · ${job.requisition_id}`, 'footnote'));
  const signals = element('div', '', 'selected-signals');
  signals.append(element('strong', job.state.replaceAll('_', ' '), 'selected-job-state'),
    element('span', jobicyStatusText(row) || listingObservationText(row.observation, observationElapsed)));
  if (row.archived === true) signals.append(element('strong', 'Archived'));
  const scores = element('div', '', 'selected-scores');
  const selectedFit = element('span', '', 'score ai-score');
  selectedFit.hidden = true;
  const fitBadge = fitBadges.get(job.id) ?? selectedFit;
  if (fitBadge !== selectedFit) fitBadge._selectedMirror = selectedFit;
  else fitBadges.set(job.id, selectedFit);
  scores.append(element('span', literalOverlapLabel(row.score), 'score'), selectedFit);
  const fitDetails = matchDetails(row, fitBadge);
  fitDetails.classList.add('selected-match');
  panel.append(head, signals, scores);
  if (row.remote_location_matches === true) {
    panel.append(element('p', 'Jobicy lists a requested remote location.', 'footnote'));
  }
  if (applicationChecks.has(job.id)) {
    const checked = applicationChecks.get(job.id);
    panel.append(element('p', `Application route: ${applicationCheckMessage(checked, job, row)}`, 'selected-review-notice'));
    const contacts = routeContactActions(checked, job, row);
    if (contacts) panel.append(contacts);
  }
  if (constraintReviewLabel(row)) {
    panel.append(element('p', 'Open Why this score? to review search criteria for this job.', 'selected-review-notice'));
  }
  if (reviewEntry) {
    panel.append(element('p', `Manual review needed: ${reviewEntry.reason || 'Check this listing.'}`, 'selected-review-notice'));
    panel.append(reviewReasonManager(job, scoped?.refreshJob, previouslyOpenedReasons === job.id));
  }
  const description = element('div', '', 'selected-description');
  const descriptionText = element('div');
  description.append(element('h3', 'Saved description'), descriptionText);
  if (scoped) {
    panel.append(fitDetails);
    const original = originalJobLink(job);
    const actions = element('div', '', 'selected-actions');
    if (scoped.preparationAction) actions.append(scoped.preparationAction);
    if (original) actions.append(original);
    actions.append(jobReviewButton(job, reviewEntry, scoped.refreshJob));
    actions.append(scoped.visibilityAction);
    panel.append(actions);
    panel.append(description, duplicateReview(job, previouslyOpenedReview === job.id, true, scoped.duplicateActions),
      attemptHistory(job, 'Saved application records'));
    void showSavedDescription(row, descriptionText);
    return {id: job.id, badge: fitBadge, card: panel};
  }
  const actions = jobDetailsActions(row, reviewEntry);
  const jobicy = jobicyStatusButton(row);
  if (jobicy) actions.append(jobicy);
  actions.append(jobVisibilityButton(row));
  panel.append(fitDetails, actions);
  if (listingComparisons.has(row)) showReinspectionPreview(panel, listingComparisons.get(row));
  panel.append(description, duplicateReview(job, previouslyOpenedReview === job.id, true));
  if (!activeWorkspaceJob(row)) panel.append(attemptHistory(job, 'Saved application records'));
  void showSavedDescription(row, descriptionText);
  return shown ? null : { id: job.id, badge: fitBadge, card: panel };
}

/**
 * Renders saved application preparation controls and historical records for the selected job.
 * @param {object|null} row - Current saved job row.
 * @param {object} options - Optional scoped refresh and preparation eligibility.
 * @returns {void} Changes the application panel when its row or shortlist state changes.
 */
function renderApplicationJob(row, { refreshJob = refresh, allowPreparation = activeWorkspaceJob(row) } = {}) {
  if (row === applicationJobRow && shortlisting === applicationJobShortlisting) return;
  applicationJobRow = row;
  applicationJobShortlisting = shortlisting;
  const panel = document.querySelector('#application-job');
  panel.dataset.jobId = row?.job.id ?? '';
  panel.replaceChildren();
  if (!row) {
    const jobs = element('button', 'Go to saved jobs', 'button-secondary');
    jobs.type = 'button';
    jobs.addEventListener('click', returnToSavedJobs);
    panel.append(element('p', 'Choose a saved job to start preparing an application.'), jobs);
    return;
  }
  const { job } = row;
  const eligible = ['shortlisted', 'prepared'].includes(job.state);
  const location = job.location ? job.location.split('\n').join(' · ') : '';
  panel.append(element('h3', job.title), element('p', [job.employer, location].filter(Boolean).join(' · ')),
    element('p', job.state.replaceAll('_', ' '), 'selected-job-state'));
  if (row.archived === true) panel.append(element('p', 'Archived', 'review-label'));
  if (row.jobicy_status) panel.append(element('p', jobicyStatusText(row), 'footnote'));
  if (allowPreparation && eligible) panel.append(preparationActions(job, refreshJob));
  else if (allowPreparation && job.state === 'discovered' && !jobNeedsAvailabilityReview(row)) {
    panel.append(element('p', 'Shortlist this role to draft application materials or inspect its form.'), shortlistJobButton(job, refreshJob));
  } else {
    if (job.state === 'prepared') panel.append(packetAction(job, refreshJob));
    const details = element('button', 'Open job details', 'button-secondary');
    details.type = 'button';
    details.dataset.jobFocus = 'details';
    details.addEventListener('click', () => openJobDetails(job.id));
    panel.append(details);
  }
  const savedDrafts = element('button', 'Saved AI drafts');
  savedDrafts.type = 'button';
  savedDrafts.addEventListener('click', () => showStoredDrafts(job));
  const records = attemptHistory(job, 'Saved application records');
  records.firstElementChild.dataset.jobFocus = 'records';
  panel.append(savedDrafts, records);
}

/**
 * Builds the explicit packet preparation or existing packet read control.
 * @param {object} job - Saved job and preparation state.
 * @param {Function} refreshJob - Refreshes job state after a new packet.
 * @returns {HTMLButtonElement} Packet action with existing-packet recovery.
 */
function packetAction(job, refreshJob) {
  const prepared = job.state === 'prepared';
  const draft = element('button', prepared ? 'View draft' : 'Prepare draft', 'job-primary');
  draft.dataset.jobFocus = 'preparation';
  draft.type = 'button';
  draft.addEventListener('click', async () => {
    const restoreFocus = document.activeElement === draft;
    draft.disabled = true;
    try {
      const request = {id: job.id};
      let existing = prepared;
      const result = await (prepared ? api('/api/packet/read', request) : api('/api/packet/prepare', request).catch(error => {
        if (error.code !== 'packet_exists') throw error;
        existing = true;
        return api('/api/packet/read', request);
      }));
      showPacket(job, result);
      if (restoreFocus && (document.activeElement === document.body || document.activeElement === draft)) {
        const heading = document.querySelector('#packet h3');
        heading.tabIndex = -1;
        heading.focus({preventScroll:true});
      }
      if (!existing) {
        try { await refreshJob(); }
        catch (error) { notify(`Draft prepared. The view could not refresh. ${error.message}`); }
      }
    } catch (error) {
      if (error.code === 'packet_inactive') {
        try { await refreshJob(); }
        catch (readError) {
          notify(`${error.message} Job details could not refresh. ${readError.message}`);
          return;
        }
      }
      notify(error.message);
    } finally {
      draft.disabled = false;
    }
  });
  return draft;
}

/**
 * Builds eligible application review, unsent draft and locally generated document controls.
 * @param {object} job - Eligible saved job.
 * @param {Function} refreshJob - Refreshes the affected job after preparation.
 * @returns {HTMLElement} Preparation action group; inspection and drafting require explicit clicks.
 */
function preparationActions(job, refreshJob) {
  const actions = element('div', '', 'selected-actions');
  const inspect = element('button', 'Inspect form');
  inspect.type = 'button';
  inspect.addEventListener('click', async () => {
    inspect.disabled = true;
    notify('Inspecting application form…');
    try {
      const task = await startFormReview('/api/form/inspect-start', {id: job.id, visible: manualBrowser.checked}, job.id);
      await followFormInspection(task, job.id);
    } catch (error) {
      notify(error.message);
      await refreshJob().catch(() => {});
      await recoverReviewSession();
    } finally {
      inspect.disabled = false;
    }
  });
  const email = element('button', 'Prepare email');
  email.type = 'button';
  email.addEventListener('click', () => showEmailDraft(job));
  actions.append(packetAction(job, refreshJob), inspect, email, reviewQueueJobAction(job));

  const ai = element('details', '', 'workspace-disclosure ai-draft-actions');
  ai.append(element('summary', 'Draft with local AI'));
  const priorityIds = draftPriorities.get(job.id) ?? new Set();
  draftPriorities.set(job.id, priorityIds);
  ai.append(draftPriorityPicker(state.facts, priorityIds));
  const draftActions = element('div', '', 'selected-actions');
  for (const [kind, label] of [['cv', 'Draft CV'], ['cover_letter', 'Draft cover letter']]) {
    const button = element('button', label);
    button.type = 'button';
    button.addEventListener('click', async () => {
      button.disabled = true;
      notify('Drafting and revising locally. This may take several minutes.');
      try {
        await startSelectedDraft(job.id, kind, [...priorityIds]);
      } catch (error) {
        const pending = pendingDraft();
        notify(pending ? `${error.message} Reload the page to recover the pending draft.` : error.message);
      } finally {
        button.disabled = false;
      }
    });
    draftActions.append(button);
  }
  ai.append(draftActions);
  const panel = element('div');
  panel.append(actions, ai);
  return panel;
}

/**
 * Builds a lazy, scoped application archive disclosure with revision-bound paging and explicit saved-order rebuilding.
 * @param {object} job - Saved job identity.
 * @param {string} label - Disclosure label.
 * @returns {HTMLDetailsElement} History controls that retain incomplete and unreadable evidence.
 */
function attemptHistory(job, label = 'Application records') {
  const panel = element('details', '', 'attempt-records');
  const list = element('div');
  const status = element('p', '', 'footnote');
  status.setAttribute('role', 'status');
  const controls = element('div', '', 'multi-paging');
  const previous = element('button', 'Newer records');
  const next = element('button', 'Older records');
  const refresh = element('button', 'Refresh history');
  const rebuild = element('button', 'Rebuild saved order');
  rebuild.hidden = true;
  const progress = element('p', '', 'footnote');
  progress.setAttribute('role', 'status');
  progress.hidden = true;
  for (const button of [previous, next, refresh, rebuild]) button.type = 'button';
  previous.disabled = next.disabled = true;
  controls.append(previous, next, refresh, rebuild);
  panel.append(element('summary', label), status, controls, list, progress);

  let page = 0;
  let revision = null;
  let sequence = 0;
  let loading = false;
  let rebuildSequence = 0;
  let rebuilding = false;
  let completedOrder = null;
  const validRevision = value => typeof value === 'string' && /^[0-9a-f]{64}$/.test(value);
  async function load(target, order, trigger) {
    const request = ++sequence;
    loading = true;
    list.setAttribute('aria-busy', 'true');
    status.textContent = 'Loading records…';
    try {
      const body = {id: job.id, page: target};
      if (order) body.history_revision = order;
      const data = await api('/api/attempts/list', body);
      if (request !== sequence || !panel.isConnected || !panel.open) return;
      if (data.page !== target || !Array.isArray(data.attempts) || typeof data.has_more !== 'boolean'
          || (data.history_revision != null && !validRevision(data.history_revision))
          || (order && order !== data.history_revision)) {
        throw new Error('The saved application history returned an invalid page.');
      }
      list.replaceChildren();
      if (!data.attempts.length) {
        list.append(element('p', emptyAttemptNotice(data), data.truncated || data.unreadable ? 'review-label' : 'footnote'));
      }
      const remainingHandoffs = new Map((data.email_handoffs || []).map(item => [item.attempt_id, item]));
      for (const record of data.attempts) {
        appendAttemptHistoryRecord(list, job, record, remainingHandoffs.get(record.attempt_id));
        remainingHandoffs.delete(record.attempt_id);
      }
      if (data.scan_truncated || data.email_handoffs_truncated) {
        list.append(element('p', 'Only a limited number of records were inspected.', 'review-label'));
      }
      for (const item of remainingHandoffs.values()) {
        list.append(element('p', `Email handoff ${item.attempt_id}: ${item.state}. Its application folder is not on this page. Check the mailbox before retrying.`, 'review-label'));
      }
      if (data.unreadable) list.append(element('p', `${data.unreadable} record(s) could not be read.`, 'review-label'));
      page = target;
      revision = data.history_revision || null;
      const restoreFocus = trigger && document.activeElement === trigger;
      previous.disabled = page === 0;
      next.disabled = !data.has_more;
      status.textContent = data.attempts.length ? `Page ${page + 1} · ${data.attempts.length} ${data.attempts.length === 1 ? 'record' : 'records'}` : '';
      if ((data.has_more || page > 0) && !revision) {
        list.append(element('p', 'This archive was only partly read. The page order may change.', 'footnote'));
      }
      const hideRebuild = !rebuilding && !completedOrder && data.scan_truncated !== true;
      if (hideRebuild && document.activeElement === rebuild) refresh.focus();
      rebuild.hidden = hideRebuild;
      if (restoreFocus && trigger.disabled) [previous, next, refresh].find(button => !button.disabled).focus();
    } catch (error) {
      if (request !== sequence || !panel.isConnected || !panel.open) return;
      const restoreFocus = trigger && document.activeElement === trigger;
      list.replaceChildren();
      previous.disabled = next.disabled = true;
      status.textContent = error.message;
      if (restoreFocus) refresh.focus();
    } finally {
      if (request === sequence) {
        loading = false;
        list.setAttribute('aria-busy', 'false');
      }
    }
  }
  async function rebuildOrder() {
    if (rebuilding) return;
    if (completedOrder) {
      const order = completedOrder;
      completedOrder = null;
      rebuild.textContent = 'Rebuild saved order';
      return load(0, order, rebuild);
    }
    const request = ++rebuildSequence;
    const originalPageRequest = sequence;
    const owns = () => request === rebuildSequence && panel.isConnected && panel.open;
    progress.hidden = false;
    progress.textContent = 'Checking saved archive records…';
    rebuilding = true;
    rebuild.setAttribute('aria-disabled', 'true');
    let restart = true;
    let retries = 0;
    let membership = null;
    let scanned = 0;
    try {
      while (owns()) {
        const result = await api('/api/attempts/rebuild-order', {id: job.id, restart});
        if (!owns()) return;
        restart = false;
        if (result.status === 'complete' || result.status === 'refresh') {
          if (result.status === 'complete' && !validRevision(result.history_revision)) {
            throw new Error('The saved application history returned an invalid order.');
          }
          progress.textContent = 'Archive check finished.';
          if (sequence === originalPageRequest || result.status === 'refresh') {
            rebuilding = false;
            return load(0, result.history_revision ?? null, rebuild);
          }
          completedOrder = result.history_revision;
          rebuild.textContent = 'Open rebuilt history';
          rebuild.hidden = false;
          return;
        }
        if (result.status === 'retry') {
          if (++retries === 4) throw new Error('Archive changed during indexing. Resume the saved rebuild.');
        } else {
          if (result.status !== 'rebuilding' || !validRevision(result.membership)
              || !Number.isSafeInteger(result.scanned) || !Number.isSafeInteger(result.total)
              || result.scanned < 1 || result.scanned >= result.total
              || (membership === result.membership && scanned >= result.scanned)) {
            throw new Error('The saved application history returned invalid progress.');
          }
          membership = result.membership;
          scanned = result.scanned;
          retries = 0;
          progress.textContent = `Checked ${scanned} of ${result.total} archive records.`;
        }
        await new Promise(resolve => setTimeout(resolve, 100));
      }
    } catch (error) {
      if (owns()) progress.textContent = error.message;
    } finally {
      if (owns()) {
        rebuilding = false;
        rebuild.setAttribute('aria-disabled', 'false');
      }
    }
  }
  previous.addEventListener('click', () => { if (!loading) return load(page - 1, revision, previous); });
  next.addEventListener('click', () => { if (!loading) return load(page + 1, revision, next); });
  refresh.addEventListener('click', () => load(0, null, refresh));
  rebuild.addEventListener('click', rebuildOrder);
  panel.addEventListener('toggle', () => {
    if (panel.open) return load(0, null);
    sequence++;
    loading = false;
    rebuildSequence++;
    rebuilding = false;
    completedOrder = null;
    progress.hidden = true;
    rebuild.hidden = true;
    rebuild.textContent = 'Rebuild saved order';
    rebuild.setAttribute('aria-disabled', 'false');
    list.setAttribute('aria-busy', 'false');
  });
  return panel;
}

/**
 * Appends the historical record, evidence limitations and available review controls without asserting current submission state.
 * @param {HTMLElement} attemptsList - Archive results destination.
 * @param {object} job - Saved job identity.
 * @param {object} record - Exact archived attempt summary.
 * @param {object|null} handoff - Matching retained email handoff, if any.
 * @returns {void} Appends a record entry and scoped controls.
 */
function appendAttemptHistoryRecord(attemptsList, job, record, handoff) {
const entry=element('div','','attempt-entry'),date=new Date(record.started_at*1000);entry.append(element('p',`${Number.isNaN(date.getTime())?'Unknown date':date.toLocaleString()} · ${record.status.replaceAll('_',' ')}`),element('p',`Folder: ${record.folder}`,'footnote'),element('p','Submission status is not monitored. Check the employer site or your email.','footnote'));entry.append(element('p',listingSnapshotNotice(record.listing_snapshot_comparison),record.listing_snapshot_comparison==='matches'?'footnote':'review-label'));const materialNotice=materialArchiveNotice(record.material_manifest_incomplete);if(materialNotice)entry.append(element('p',materialNotice,'review-label'));if(record.status==='record_incomplete')entry.append(element('p','The initial archive did not finish; saved listing, documents or screenshots may be missing. Review the folder and start a new preparation attempt.','review-label'));else if(record.page_capture_matches_current_url===false)entry.append(element('p',`The saved page capture came from a different URL than the listing used when this attempt began${record.page_capture_source_url?`: ${record.page_capture_source_url}`:'.'}`,'review-label'));else if(record.source_page_copy?.status==='interrupted')entry.append(element('p','The previous session ended before the page copy finished. Partial files remain in this record.','review-label'));else if(record.source_page_copy?.status==='failed')entry.append(element('p','The page copy could not finish. Check this record for available files.','review-label'));else if(record.source_page_copy?.status==='unreadable')entry.append(element('p','The saved page-copy summary could not be read; inspect its folder.','review-label'));else if(record.source_page_copy?.archive_written===true)entry.append(element('p',`A page copy was saved with ${Number.isSafeInteger(record.source_page_copy.resources)?record.source_page_copy.resources:'unconfirmed'} resource files${record.source_page_copy.needs_review?' and gaps requiring review':''}. The extracted listing capture is separate.`,'footnote'));else if(record.page_capture_available===false&&record.source_page_copy?.kind!=='recorded_preview'&&!record.source_page_copy?.details_available)entry.append(element('p','No original page capture was saved for this attempt; check its saved listing text.','footnote'));else if(record.page_capture_available===true && record.page_capture_matches_current_url===null)entry.append(element('p','The saved page capture could not be matched to the listing URL for this attempt.','footnote'));if (record.source_page_copy?.details_available === true && window.WaypointSourceCopies?.savedPageDetails) {
    entry.append(window.WaypointSourceCopies.savedPageDetails(job.id, record.attempt_id, {
      api, element, onFinished: refresh, documents: () => state.documents, renderEvidence: showAnswerEvidence,
    }));
  } else if(record.source_page_copy?.kind==='recorded_preview'&&window.WaypointSourceCopies?.previewView)entry.append(window.WaypointSourceCopies.previewView(record.source_page_copy.preview,element,{api,jobId:job.id,attemptId:record.attempt_id}));if(record.source_page_copy?.status==='complete'&&record.source_page_copy.archive_written===true&&window.WaypointSourceCopies?.previewAction)entry.append(window.WaypointSourceCopies.previewAction(job.id,record.attempt_id,{api,element,onFinished:refresh,documents:()=>state.documents}));if(record.source_page_copy?.status==='complete'&&record.source_page_copy.archive_written===true&&window.WaypointSourceCopies?.outlineView)entry.append(window.WaypointSourceCopies.outlineView(record.source_page_copy.form_outline,element,{api,jobId:job.id,attemptId:record.attempt_id,renderEvidence:showAnswerEvidence}));if(record.page_capture_available===true && record.page_capture_coverage==='partial')entry.append(element('p','The original page capture is incomplete; parts may be missing.','review-label'));else if(record.page_capture_available===true && record.page_capture_coverage!=='dimensions_covered')entry.append(element('p','The original page capture coverage could not be verified.','review-label'));if(record.followup_capture_available===true)entry.append(element('p',record.followup_capture_files==='present'?'A follow-up capture is saved in the attempt folder.':record.followup_capture_files==='missing_or_inaccessible'?'Some follow-up capture files are missing or inaccessible.':'Follow-up capture file availability is unknown.',record.followup_capture_files==='present'?'footnote':'review-label'));if(record.page_capture_available===true && record.page_capture_files==='missing_or_inaccessible')entry.append(element('p','Some original page capture files are missing or inaccessible.','review-label'));else if(record.page_capture_available===true && record.page_capture_files==='unknown')entry.append(element('p','The saved capture file inventory is unavailable for this record.','footnote'));for(const [integrity,label] of [[record.page_capture_integrity,'Original'],[record.followup_capture_integrity,'Follow-up']]){if(integrity==='match')entry.append(element('p',`${label} capture files listed in the unsigned manifest match their fingerprints. This does not prove authenticity.`,'footnote'));else if(integrity==='partial_match')entry.append(element('p',`${label} capture metadata and images match older unsigned fingerprints; the viewer and extracted files were not checked.`,'footnote'));else if(integrity==='mismatch')entry.append(element('p',`${label} capture differs from its saved fingerprints. Review the files.`,'review-label'));else if(integrity==='budget_exhausted')entry.append(element('p',`${label} capture fingerprints were not checked: the history check reached its read limit.`,'review-label'));else if(integrity==='legacy')entry.append(element('p',`${label} capture predates fingerprint recording.`,'footnote'));else if(integrity==='unavailable' && (label==='Original'?record.page_capture_available:record.followup_capture_available))entry.append(element('p',`${label} capture fingerprints could not be checked.`,'review-label'));}const reviewButton=element('button','View review summary'),reviewPanel=element('div','','answer-draft');reviewButton.type='button';reviewButton.addEventListener('click',async()=>{reviewButton.disabled=true;try{await loadAttemptReviewSummary(reviewPanel,job.id,record.attempt_id);}finally{reviewButton.disabled=false;}});entry.append(reviewButton,reviewPanel);const answersButton=element('button','View answer history'),answersPanel=element('div','','answer-draft');answersButton.type='button';answersButton.addEventListener('click',async()=>{answersButton.disabled=true;try{await loadAttemptAnswers(answersPanel,job.id,record.attempt_id);}finally{answersButton.disabled=false;}});entry.append(answersButton,answersPanel);const capturesButton=element('button','View saved screenshots'),capturesPanel=element('div','','answer-draft');capturesButton.type='button';capturesButton.addEventListener('click',async()=>{capturesButton.disabled=true;try{await loadAttemptScreenshots(capturesPanel,job.id,record.attempt_id);}finally{capturesButton.disabled=false;}});entry.append(capturesButton,capturesPanel);if(handoff){const descriptions={reserved:'Email handoff was started but its outcome is unresolved. Check your mailbox before any retry.',uncertain:'Email delivery is uncertain. Check your mailbox before any retry.',accepted:'Gmail accepted the message; recipient delivery is not confirmed.',not_sent:'The email transport reported that the message was not sent.'};const message=handoff.reconciliation==='user_reports_sent'?'You reported that the message was sent after checking. Delivery is not independently verified.':handoff.reconciliation==='user_reports_not_sent'?'You reported that the message was not sent after checking. Any new attempt needs a fresh approval.':descriptions[handoff.state] || 'Email handoff status is unknown; review before retrying.';entry.append(element('p',message,'review-label'));if(handoff.reconciliation && !record.email_reconciliation_file)entry.append(element('p','The reconciliation is in the database, but its folder copy is missing.','review-label'));else if(!handoff.reconciliation && handoff.state!=='reserved' && !record.email_outcome_file)entry.append(element('p','The outcome is in the database, but its folder copy is missing.','review-label'));if(['reserved','uncertain'].includes(handoff.state)){for(const [label,decision] of [['I checked: message was sent','sent'],['I checked: message was not sent','not_sent']]){const resolve=element('button',label);resolve.type='button';resolve.addEventListener('click',async()=>{if(!window.confirm('Have you checked the mailbox and related records? This records your report and does not send an email. An incorrect report could cause duplicate applications.'))return;resolve.disabled=true;try{const result=await api('/api/gmail/reconcile-handoff',{id:job.id,attempt_id:record.attempt_id,decision,reviewed:true});entry.append(element('p',result.record_saved?'Your report was recorded. No email was sent.':'Your report was recorded in the database, but its folder copy could not be saved. No email was sent.','review-label'));for(const control of entry.querySelectorAll('.email-reconcile'))control.disabled=true;}catch(error){entry.append(element('p',error.message,'review-label'));resolve.disabled=false;}});resolve.className='email-reconcile';entry.append(resolve);}}}appendSavedExportRecheck(entry,job,record);if(record.document_visual_review){const button=element('button','View saved document review'),review=element('div','','answer-draft');button.type='button';button.addEventListener('click',async()=>{button.disabled=true;try{const saved=await api('/api/documents/visual-review-read',{job_id:job.id,attempt_id:record.attempt_id});review.replaceChildren(element('p',`Document: ${saved.document_name} · SHA-256 ${saved.document_sha256}`),element('p','The PDF snapshot and review are saved in this preparation folder. The review is advisory.','footnote'));if(saved.status==='failed')review.append(element('p',`Review incomplete: ${saved.error}`,'review-label'));else{const r=saved.report;review.append(element('p',`${r.pages_inspected} of ${r.pages} pages inspected.`));for(const page of r.findings){review.append(element('p',`Page ${page.page}`));if(!page.issues.length)review.append(element('p','No model issues reported; this is not a pass.'));for(const issue of page.issues)review.append(element('p',`${issue.category}: ${issue.description}`,'review-label'));}}}catch(e){review.replaceChildren(element('p',e.message,'review-label'));}finally{button.disabled=false;}});entry.append(button,review);}if(record.gmail_review){const button=element('button','Review saved Gmail packet'),preview=element('div','','answer-draft');button.type='button';button.addEventListener('click',async()=>{button.disabled=true;try{const saved=await api('/api/gmail/review-application',{id:job.id,attempt_id:record.attempt_id});preview.replaceChildren(element('p',`From: ${saved.sender}`),element('p',`To: ${saved.recipient}`),element('p',`Subject: ${saved.subject}`),element('pre',saved.message),element('p',`Attachments: ${saved.attachments.map(item=>item.name).join(', ') || 'None'}`),element('p','Smart Jobseeker has not sent this packet. Check your mail client for any external delivery, and review every detail.','footnote'));for(const attachment of saved.attachments){const labels={current:'linked review matches this job context',stale:'linked review is stale',invalid:'linked review could not be verified',not_linked:'no visual review linked'};preview.append(element('p',`${attachment.name}: ${labels[attachment.visual_review_status] || 'visual review status unavailable'}. Model findings are advisory.`, 'review-label'));for(const page of attachment.visual_review_findings || [])for(const issue of page.issues || [])preview.append(element('p',`Page ${page.page}: ${issue.category}: ${issue.description}`,'review-label'));}const coverage=saved.duplicate_coverage;if(!coverage || !['pending','bounded','missing_employer','total'].every(key=>Number.isSafeInteger(coverage[key]) && coverage[key]>=0))throw new Error('Duplicate comparison coverage is unavailable; reopen this review.');preview.append(element('p',`Duplicate comparison coverage: ${coverage.pending} pending, ${coverage.bounded} limited, ${coverage.missing_employer} missing employer information, of ${coverage.total} jobs. Matching can miss duplicates.`,'footnote'));const acknowledgement=element('label','I checked the limited duplicate coverage and accept that a duplicate may have been missed.'),ack=document.createElement('input');ack.type='checkbox';acknowledgement.prepend(ack);if(coverage.bounded || coverage.missing_employer)preview.append(acknowledgement);const approve=element('button','Approve reviewed packet (does not send)');approve.type='button';if(coverage.pending){approve.disabled=true;preview.append(element('p','Wait for duplicate indexing to finish, then reopen this review.','review-label'));}approve.addEventListener('click',async()=>{approve.disabled=true;try{const approved=await api('/api/gmail/approve-application',{id:job.id,attempt_id:record.attempt_id,mime_sha256:saved.mime_sha256,context_sha256:saved.context_sha256,reviewed:true,acknowledge_incomplete_duplicates:ack.checked});preview.append(element('p','Review approval recorded for 10 minutes. Application delivery is not available yet; nothing was sent.','review-label'));const rehearsal=element('button','Rehearse without sending');rehearsal.type='button';rehearsal.addEventListener('click',async()=>{rehearsal.disabled=true;try{const result=await api('/api/gmail/rehearse-application',{id:job.id,attempt_id:record.attempt_id,approval_id:approved.approval_id});preview.append(element('p',result.record_saved?'Offline rehearsal passed. The result is saved in this application record.':result.record_status==='unconfirmed'?'Offline rehearsal passed. Its saved record is unconfirmed.':'Offline rehearsal passed. The record could not be saved.','review-label'));}catch(error){preview.append(element('p',error.message,'review-label'));}finally{rehearsal.disabled=false;}});preview.append(rehearsal);}catch(error){preview.append(element('p',error.message,'review-label'));approve.disabled=false;}});preview.append(approve);}catch(error){preview.replaceChildren(element('p',error.message,'review-label'));}finally{button.disabled=false;}});entry.append(button,preview);}attemptsList.append(entry);
}

/**
 * Restores focus to a job action after rerendering, with an appropriate fallback for a removed control.
 * @param {HTMLElement} panel - Current job panel.
 * @param {string} key - Former data-job-focus identifier.
 * @returns {void} Focuses a matching or fallback control when available.
 */
function restoreJobControl(panel, key) {
  const replacement = [...panel.querySelectorAll('[data-job-focus]')]
    .find(control => control.dataset.jobFocus === key)
    ?? (key === 'review-reasons' ? panel.querySelector('[data-job-focus="review-flag"]') : null)
    ?? (key === 'preparation' ? panel.querySelector('[data-job-focus="visibility"], [data-job-focus="details"]') : null);
  replacement?.focus({preventScroll: true});
}

/**
 * Renders the filtered saved-job page and its selected detail, application and fit controls.
 * @param {object} options - Optionally reuses an unchanged visible page.
 * @returns {void} Updates workspace DOM, bindings and pagination outside recovery mode.
 */
function renderJobs({ reuseVisiblePage = false } = {}) {
  if (rankedRecovery) return;
  const rows = filteredJobRows();
  const filtered = reviewedOrder ? orderByReviewedFit(rows, reviewedOrder) : rows;
  const pages = Math.max(1, Math.ceil(filtered.length / jobsPerPage));
  jobPage = Math.min(jobPage, pages - 1);
  const jobs = filtered.slice(jobPage * jobsPerPage, (jobPage + 1) * jobsPerPage);
  const count = document.querySelector('#job-count');
  const label = `${filtered.length} ${filtered.length === 1 ? 'job' : 'jobs'}`;
  if (count.textContent !== label) count.textContent = label;
  document.querySelector('#job-pagination').hidden = pages <= 1;
  const pageLabel = document.querySelector('#job-page-label');
  const pageText = `Page ${jobPage + 1} of ${pages} · ${jobs.length} shown`;
  if (pageLabel.textContent !== pageText) pageLabel.textContent = pageText;
  document.querySelector('#job-page-previous').disabled = jobPage === 0;
  document.querySelector('#job-page-next').disabled = jobPage + 1 >= pages;

  const activeRow = state.jobs.find(row => row.job.id === activeJobId) ?? jobs[0];
  setActiveJob(activeRow?.job.id ?? null);
  const visibility = document.querySelector('#job-visibility-filter')?.value;
  const observationElapsed = observationElapsedSeconds();
  if (reuseVisiblePage && renderedJobPage && renderedJobPage.refreshSequence === stateRefreshApplied
      && renderedJobPage.activeRow === activeRow && renderedJobPage.visibility === visibility
      && renderedJobPage.observationElapsed === observationElapsed && renderedJobPage.jobs.length === jobs.length
      && jobs.every((row, index) => row === renderedJobPage.jobs[index])) return;

  renderedJobPage = null;
  const focused = document.activeElement;
  const focusKey = focused?.dataset.jobFocus;
  const focusPanel = focusKey ? focused.closest('#selected-job, #application-job') : null;
  const focusJob = focusPanel?.dataset.jobId;
  showDuplicateCoverage(state.duplicate_coverage, state.duplicate_index_pending);
  fitObserver?.disconnect();
  fitBadges.clear();
  const generation = ++fitRenderGeneration;
  const container = document.querySelector('#jobs');
  const context = {
    expandedRecords: new Set([...container.querySelectorAll('.job-more[open]')].map(node => node.dataset.jobId)),
    expandedDuplicateReviews: new Set([...container.querySelectorAll('.duplicate-review[open]')].map(node => node.dataset.jobId)),
    reviewById: new Map(state.reviews.map(review => [review.job_id, review])),
    observationElapsed,
    fitEntries: [],
  };
  const cards = document.createDocumentFragment();
  for (const row of jobs) cards.append(renderSavedJobCard(row, context));
  if (!jobs.length) {
    const message = visibility === 'archived' ? 'No archived jobs match these filters.'
      : visibility === 'availability' ? 'No checked jobs are closed or unverified.'
      : state.jobs.length ? 'No jobs match the current filters.'
        : 'Find a job or add a listing URL to start your saved list.';
    cards.append(element('p', message, 'empty'));
  }
  container.replaceChildren(cards);

  const offPage = renderSelectedJob(activeRow, jobs.some(row => row.job.id === activeJobId), context.observationElapsed);
  if (offPage) context.fitEntries.unshift(offPage);
  renderApplicationJob(activeRow);
  if (focusJob && focusJob === activeJobId && !focusPanel.closest('[hidden]')) {
    restoreJobControl(focusPanel, focusKey);
  }
  updateSelection();
  updateReviewSelection();
  loadFitBadges(context.fitEntries, generation);
  renderedJobPage = { jobs, activeRow, visibility, observationElapsed, refreshSequence: stateRefreshApplied };
}

/**
 * Changes ranked-page recovery mode and restores normal batch controls when leaving it.
 * @param {boolean} active - Whether ranked recovery is active.
 * @returns {void} Updates recovery state and pane class.
 */
function setRankedRecovery(active) {
  if (active !== rankedRecovery) autoFitRankedEnabled = false;
  rankedRecovery = active;
  if (!active) {
    openScopedSavedJob = null;
    restoreRankedBatchControls();
  }
  document.querySelector('#jobs-pane').classList.toggle('ranked-recovery', active);
}

const rankedPagesOnReloadKey = 'waypoint-ranked-pages-on-reload';

/**
 * Best-effort stores whether ranked saved pages should reopen after reload.
 * @param {boolean} enabled - Whether to retain the recovery preference.
 * @returns {void} Updates session storage if available.
 */
function rememberRankedPagesOnReload(enabled) {
  try {
    if (enabled) sessionStorage.setItem(rankedPagesOnReloadKey, 'true');
    else sessionStorage.removeItem(rankedPagesOnReloadKey);
  } catch (_) {}
}

/**
 * Builds the bounded saved-job recovery view when the full workspace snapshot cannot be used.
 * @param {object} options - Size-limit and explicit resume flags.
 * @returns {void} Rebuilds scoped saved-job controls and restores the prior selected job when possible.
 */
function showRankedRecovery({sizeLimit = false, resume = false} = {}) {
  restoreRankedBatchControls();
  setRankedRecovery(true);
  document.querySelector('#job-count').textContent = resume ? 'Browsing ranked saved jobs.' : 'Ranked jobs could not be loaded.';
  document.querySelector('#job-pagination').hidden = true;
  const {field, select, reload: reloadRoles, choose} = documentJobPicker('Saved job to open', activeJobId, {filterArchive: true});
  const open = element('button', 'Open job details');
  const retry = element('button', resume ? 'Load full ranked view' : 'Retry ranked jobs', 'button-secondary');
  const message = element('p', '', 'footnote');
  message.setAttribute('role', 'status');
  open.type = retry.type = 'button';
  const panel = document.querySelector('#selected-job');
  const selectedStatus = document.querySelector('#selected-job-status');
  let selectionRequest = 0;
  let selectedRevision = 0;
  let recheckRequest = 0;
  let selectedDetails;
  let recheckError;
  const isCurrentRecovery = () => openScopedSavedJob === selectSavedJob;

  async function readSelected(id) {
    const result = await readWorkspace('/api/jobs/selected', {id});
    if (result.row?.job?.id !== id) throw new Error('The saved job is no longer available.');
    return result;
  }

  function displaySelected(selected, id) {
    setActiveJob(id);
    drawSelected(selected);
    setWorkspaceView('job', 'push');
    focusWorkspaceRegion('workspace-pane');
    document.querySelector('#job-details-heading').focus({preventScroll:true});
    message.textContent = '';
  }

  function drawSelected(selected) {
    selectedRevision++;
    selectedDetails = selected;
    const {row, review} = selected;
    const {job} = row;
    const id = job.id;
    const stillShowing = () => isCurrentRecovery() && activeJobId === id && panel.dataset.jobId === id;
    const refreshJob = async () => {
      await refreshSelectedJob(id);
      if (isCurrentRecovery()) ranked.refresh();
    };
    const duplicateActions = {
      refreshPair: refreshJob,
      async openKept(other) {
        const request = ++selectionRequest;
        try {
          const next = await readSelected(other);
          if (!stillShowing() || request !== selectionRequest) return;
          displaySelected(next, other);
          void choose(other);
        } catch (error) {
          if (stillShowing() && request === selectionRequest) notify(error.message);
        }
      },
    };
    const visibilityAction = jobVisibilityButton(row, {
      apply(saved) {
        if (stillShowing() && (selectedDetails.row.archive_revision ?? 0) < saved.archive_revision) {
          updateSelectedDetails({...selectedDetails, row: {...selectedDetails.row, ...saved}});
        }
        if (reviewQueue.includes(id)) renderReviewQueue(true);
        if (isCurrentRecovery()) void reloadRoles();
        ranked.refresh();
      },
      async reload() {
        await refreshJob();
        if (reviewQueue.includes(id)) renderReviewQueue(true);
        if (isCurrentRecovery()) void reloadRoles();
      },
    });
    const allowPreparation = activeWorkspaceJob(row);
    let preparationAction;
    if (allowPreparation) {
      if (job.state === 'discovered') preparationAction = shortlistJobButton(job, refreshJob);
      else if (['shortlisted', 'prepared'].includes(job.state)) {
        preparationAction = element('button', 'Open application preparation', 'job-primary');
        preparationAction.type = 'button';
        preparationAction.dataset.jobFocus = 'preparation';
        preparationAction.addEventListener('click', () => openApplicationJob(id));
      }
    }
    fitObserver?.disconnect();
    fitBadges.clear();
    const entry = renderSelectedJob(row, true, 0, {review, refreshJob, visibilityAction, preparationAction, duplicateActions});
    renderApplicationJob(row, {refreshJob, allowPreparation});
    loadFitBadges([entry], ++fitRenderGeneration);
  }

  /**
   * Renders current selected-job details and restores the equivalent focused control when present.
   * @param {object} selected Scoped workspace response containing the job row and review evidence.
   * @returns {void}
   */
  function updateSelectedDetails(selected) {
    const focused = document.activeElement;
    const focusKey = focused?.dataset.jobFocus;
    const owner = focused?.closest('#selected-job, #application-job');
    drawSelected(selected);
    if (owner && focusKey) restoreJobControl(owner, focusKey);
  }

  /**
   * Refreshes the displayed saved job while its selection, render and read are current.
   * @param {string} id Exact saved job shown when the refresh starts.
   * @param {boolean} [reportFailure=false] Show a read failure in the selected-job status.
   * @returns {Promise<void>} Resolves after refreshing, reporting a failure or yielding to a newer view.
   * @throws {Error} A current read failed and the caller owns its error message.
   */
  async function refreshSelectedJob(id, reportFailure = false) {
    if (!isCurrentRecovery() || !id || activeJobId !== id || panel.dataset.jobId !== id) return;
    const selection = selectionRequest;
    const revision = selectedRevision;
    const request = ++recheckRequest;
    const current = () => isCurrentRecovery() && selection === selectionRequest && revision === selectedRevision
      && request === recheckRequest && activeJobId === id && panel.dataset.jobId === id;
    try {
      const selected = await readSelected(id);
      if (!current()) return;
      if (JSON.stringify(selected) !== JSON.stringify(selectedDetails)) updateSelectedDetails(selected);
      else if (recheckError && selectedStatus.textContent === recheckError) selectedStatus.textContent = '';
      recheckError = undefined;
    } catch (error) {
      if (!current()) return;
      if (!reportFailure) throw error;
      recheckError = `Could not refresh the selected job. ${error.message}`;
      selectedStatus.textContent = recheckError;
    }
  }

  async function selectSavedJob(id, stillChosen = () => true) {
    const request = ++selectionRequest;
    const isLatest = () => isCurrentRecovery() && request === selectionRequest && stillChosen();
    try {
      const selected = await readSelected(id);
      if (!isLatest()) return;
      displaySelected(selected, id);
      if (select.value !== id) void choose(id);
    } catch (error) {
      if (isLatest()) throw error;
    }
  }
  openScopedSavedJob = selectSavedJob;
  open.addEventListener('click', async () => {
    const id = select.value;
    if (!id) { message.textContent = 'Choose a saved job first.'; return; }
    open.disabled = true;
    try { await selectSavedJob(id, () => select.value === id); }
    catch (error) { message.textContent = error.message; }
    finally { open.disabled = false; }
  });
  retry.addEventListener('click', async () => {
    retry.disabled = true;
    try { await refresh(); }
    catch (error) { message.textContent = error.message; }
    finally { retry.disabled = false; }
  });
  const jobs = document.querySelector('#jobs');
  const shortlist = recoveredShortlistSelection(async ids => {
    ranked.refresh();
    const current = activeJobId;
    if (!current || !ids.includes(current)) return;
    const request = selectionRequest;
    const selected = await readSelected(current);
    if (isCurrentRecovery() && request === selectionRequest && activeJobId === current) drawSelected(selected);
  }, () => {
    ranked.syncSelection();
    updateSelection();
  });
  const remember = sizeLimit || resume ? rememberRankedPagesOnReload : null;
  const ranked = rankedRecoveryPages(selectSavedJob, () => {
    shortlist.sync();
    updateSelection();
  }, remember, () => refreshSelectedJob(activeJobId, true));
  jobs.replaceChildren(field, open, retry, message, ranked.panel, shortlist.panel);
  const fitPanel = rankedBatchPanel('#fit-batch-status', ['#assess-selected', '#stop-fit-batch'], null, renderFitBatch);
  fitPanel.prepend(element('p', `Assess up to ${FIT_BATCH_LIMIT} selected jobs sequentially.`, 'footnote'));
  const batchPanels = [fitPanel];
  if (draftBatch) batchPanels.push(rankedBatchPanel('#batch-draft-status', ['#batch-draft', '#batch-draft-stop', '#batch-draft-skip'], '#batch-draft-log', renderDraftBatch));
  shortlist.panel.after(...batchPanels);
  renderFitBatch();
  if (resume) ranked.panel.open = true;

  const previous = activeJobId;
  if (previous) {
    const request = ++selectionRequest;
    const stillRestoring = () => isCurrentRecovery() && request === selectionRequest && activeJobId === previous;
    selectedStatus.textContent = 'Opening the saved job…';
    void readSelected(previous).then(selected => {
      if (stillRestoring()) drawSelected(selected);
    }).catch(error => {
      if (stillRestoring()) selectedStatus.textContent = error.message;
    });
  }
  scheduleAutomaticFit();
}

/**
 * Creates the cursor-based ranked browser and its scoped selection controls.
 * @param {Function} openJob Opens a saved job by its exact ID.
 * @param {Function} selectionChanged Redraws shared actions after a selection change.
 * @param {Function|null} saveOpen Remembers whether the browser is open across reloads when supplied.
 * @param {() => Promise<void>} recheckSelectedJob Refreshes the open detail after a ranked-view update.
 * @returns {{panel: HTMLDetailsElement, syncSelection: Function}} Ranked panel and selection synchronizer.
 */
function rankedRecoveryPages(openJob, selectionChanged, saveOpen, recheckSelectedJob) {
  const panel = element('details', '', 'ranked-pages');
  const filters = element('form', '', 'ranked-page-filters');
  const search = document.createElement('input');
  search.type = 'search';
  search.maxLength = 512;
  const searchLabel = element('label', 'Filter ranked jobs');
  searchLabel.append(search);
  const visibility = document.createElement('select');
  visibility.append(new Option('Active jobs', 'active'), new Option('Archived jobs', 'archived'),
    new Option('Availability needs review', 'availability'), new Option('All saved jobs', 'all'));
  const viewLabel = element('label', 'Ranked job visibility');
  viewLabel.append(visibility);
  const review = document.createElement('input');
  review.type = 'checkbox';
  const reviewLabel = element('label', ' Needs manual review');
  reviewLabel.prepend(review);
  const observation = document.createElement('input');
  observation.type = 'checkbox';
  const observationLabel = element('label', ' Listing may need rechecking');
  observationLabel.prepend(observation);
  const apply = element('button', 'Apply ranked filters');
  apply.type = 'submit';
  filters.append(searchLabel, viewLabel, reviewLabel, observationLabel, apply);

  const results = element('ol', '', 'ranked-page-results');
  const status = element('p', '', 'footnote');
  status.setAttribute('role', 'status');
  const navigation = element('div', '', 'multi-paging');
  const previous = element('button', 'Previous ranked page');
  const next = element('button', 'Next ranked page');
  const refreshPage = element('button', 'Refresh ranked pages');
  const selectVisible = element('button', 'Select visible jobs');
  const clearSelection = element('button', 'Clear job selection', 'button-secondary');
  const sortReviewed = element('button', 'Sort ranked jobs by reviewed fit');
  const sortAttention = element('button', 'Prioritize ranked fit review');
  const resetOrder = element('button', 'Restore ranked order');
  const sortStatus = element('p', '', 'footnote');
  sortStatus.setAttribute('aria-live', 'polite');
  const selectedCount = element('p', '', 'footnote');
  selectedCount.setAttribute('aria-live', 'polite');
  selectedCount.setAttribute('aria-atomic', 'true');
  for (const button of [previous, next, refreshPage, selectVisible, clearSelection, sortReviewed, sortAttention, resetOrder]) {
    button.type = 'button';
  }
  const sortControls = element('div', '', 'multi-paging');
  sortControls.append(sortReviewed, sortAttention, resetOrder);
  const selectionControls = element('div', '', 'multi-paging');
  selectionControls.append(selectVisible, clearSelection);
  navigation.append(previous, next, refreshPage);
  panel.append(element('summary', 'Browse ranked pages'), filters, status, sortControls, sortStatus,
    selectionControls, selectedCount, results, navigation);

  let trail = [null], nextCursor = null, filtersApplied, total = 0;
  let request = 0, pending = false, choices = [];
  let localChange = 0;
  let sorted = null, sortedPage = 0, sortedFitRevision = 0, sortedCursor = null, assessmentRevision = null, visibleRows = [];
  const pageSize = 50;
  const limit = JOB_SELECTION_LIMIT;
  function syncSelection() {
    for (const {id, box} of choices) {
      box.checked = selectedJobs.has(id);
      box.disabled = shortlisting || (!box.checked && selectedJobs.size >= limit);
    }
    selectVisible.setAttribute('aria-disabled', String(shortlisting || pending || selectedJobs.size >= limit
      || choices.every(({box}) => box.checked)));
    clearSelection.setAttribute('aria-disabled', String(shortlisting || selectedJobs.size === 0));
    const count = `${selectedJobs.size} selected`;
    if (selectedCount.textContent !== count) selectedCount.textContent = count;
  }
  function saveSelection() {
    const saved = saveJobSelection(sessionStorage, selectedJobs);
    syncSelection();
    selectionChanged();
    if (!saved) notify('The job selection may not survive reload.');
  }
  selectVisible.addEventListener('click', () => {
    if (selectVisible.getAttribute('aria-disabled') === 'true' || shortlisting) return;
    for (const {id} of choices) {
      if (selectedJobs.size >= limit) break;
      selectedJobs.add(id);
    }
    saveSelection();
  });
  clearSelection.addEventListener('click', () => {
    if (shortlisting || !selectedJobs.size) return;
    selectedJobs.clear();
    saveSelection();
  });
  function updateNavigation() {
    previous.setAttribute('aria-disabled', String(pending || (sorted ? sortedPage === 0 : trail.length === 1)));
    next.setAttribute('aria-disabled', String(pending || (sorted ? (sortedPage + 1) * pageSize >= sorted.length : nextCursor === null)));
    refreshPage.setAttribute('aria-disabled', String(pending));
    sortReviewed.setAttribute('aria-disabled', String(pending || total === 0));
    sortAttention.setAttribute('aria-disabled', String(pending || total === 0));
    resetOrder.hidden = !sorted;
    resetOrder.setAttribute('aria-disabled', String(pending));
    syncSelection();
  }
  const readPage = (wanted, cursor) => readWorkspace('/api/jobs/ranked-page', {...wanted, cursor});

  function showRows(rows, wanted, current) {
    visibleRows = rows;
    choices = [];
    results.replaceChildren(...rows.map(job => {
      const row = element('li', '', 'ranked-page-job');
      const open = element('button', job.title, 'job-title');
      open.type = 'button';
      open.setAttribute('aria-label', `Open ${job.title} at ${job.employer}`);
      open.addEventListener('click', async () => {
        open.disabled = true;
        try { await openJob(job.id, current); }
        catch (error) { if (current()) status.textContent = error.message; }
        finally { open.disabled = false; }
      });
      const details = [job.employer, job.location, job.excluded && 'Outside search criteria',
        job.archived && 'Archived', job.availability_review && 'Availability needs review'].filter(Boolean);
      row.append(open, element('p', details.join(' · '), 'footnote'));
      if (job.can_shortlist && ['active', 'all'].includes(wanted.visibility)) {
        const label = element('label', ' Select job');
        const box = document.createElement('input');
        box.type = 'checkbox';
        box.setAttribute('aria-label', `Select ${job.title} at ${job.employer}`);
        box.addEventListener('change', () => {
          if (!shortlisting && !box.checked) selectedJobs.delete(job.id);
          if (!shortlisting && box.checked && selectedJobs.size < limit) selectedJobs.add(job.id);
          saveSelection();
        });
        label.prepend(box);
        row.append(label);
        choices.push({id: job.id, box});
      }
      if (job.can_queue_review) row.append(reviewQueueJobAction(job));
      return row;
    }));
  }

  /**
   * Loads the requested page or retains the previous confirmed page on a read failure.
   * @param {Array<object|null>} page Cursor trail ending at the page to read.
   * @param {object} wanted Applied search and visibility filters.
   * @param {{knownChange?: boolean, checkSelection?: boolean, keepPrevious?: boolean}} [options] Known change, selected-job refresh and failure recovery flags.
   * @returns {Promise<void>} Resolves after applying the current response or displaying a retry status.
   */
  async function load(page, wanted, {knownChange = false, checkSelection = false, keepPrevious = true} = {}) {
    const sequence = ++request;
    const current = () => panel.isConnected && sequence === request;
    const sameView = filtersApplied && Object.entries(wanted).every(([key, value]) => filtersApplied[key] === value);
    const changeAtStart = localChange;
    let changed = knownChange;
    pending = true;
    choices = [];
    results.replaceChildren();
    updateNavigation();
    status.textContent = 'Loading ranked jobs…';
    try {
      let data = await readPage(wanted, page[page.length - 1]);
      if (!current()) return;
      if (data?.status === 'changed') {
        changed = true;
        page = [null];
        data = await readPage(wanted, null);
        if (!current()) return;
      }
      if (data?.status !== 'current') throw new Error('Ranked jobs changed again. Refresh to retry.');
      if (!Array.isArray(data.jobs) || data.jobs.some(job => typeof job?.id !== 'string'
          || typeof job.title !== 'string' || typeof job.employer !== 'string')
          || (page.length === 1 && (!Number.isSafeInteger(data.total) || data.total < 0))) {
        throw new Error('The saved ranked page response is incomplete.');
      }
      sorted = null;
      sortStatus.textContent = '';
      if (page.length === 1) {
        total = data.total;
        page = [data.first];
      }
      filtersApplied = wanted;
      nextCursor = data.next;
      trail = page;
      showRows(data.jobs, wanted, current);
      const label = total === 1 ? 'job' : 'jobs';
      status.textContent = (changed ? 'Saved jobs changed. ' : '')
        + (total ? `Page ${trail.length} · ${data.jobs.length} shown · ${total} ${label}` : 'No ranked jobs match these filters.');
      if (changed || checkSelection) void recheckSelectedJob();
    } catch (error) {
      if (!current()) return;
      const readUnavailable = !error.httpStatus || error.httpStatus >= 500;
      if (keepPrevious && sameView && !changed && readUnavailable && changeAtStart === localChange) {
        showRows(visibleRows, filtersApplied, current);
        const pageNumber = sorted ? sortedPage + 1 : trail.length;
        status.textContent = `Could not load ranked jobs. ${error.message} Showing confirmed page ${pageNumber}.`;
      } else {
        filtersApplied = null;
        trail = [null];
        nextCursor = null;
        total = 0;
        sorted = null;
        sortStatus.textContent = '';
        showRows([], wanted, current);
        status.textContent = `Could not load ranked jobs. ${error.message}`;
      }
    } finally {
      if (current()) {
        pending = false;
        updateNavigation();
      }
    }
  }

  function displaySortedPage(index, wanted, current) {
    sortedPage = index;
    const rows = sorted.slice(index * pageSize, (index + 1) * pageSize);
    showRows(rows, wanted, current);
    status.textContent = `Page ${index + 1} · ${rows.length} shown · ${total} ${total === 1 ? 'job' : 'jobs'}`;
  }

  async function sortRankedFit(attention) {
    if (pending || !total) return;
    if (total > FIT_SORT_LIMIT) {
      sortStatus.textContent = 'Narrow the ranked search to 2,000 jobs or fewer to sort saved assessments.';
      return;
    }
    const sequence = ++request;
    const current = () => panel.isConnected && sequence === request;
    const fitRevision = reviewedOrderGeneration;
    const isCurrent = () => current() && fitRevision === reviewedOrderGeneration;
    const wanted = filtersApplied;
    const first = trail[0];
    pending = true;
    updateNavigation();
    sortStatus.textContent = 'Reading matching ranked pages…';
    try {
      const entries = [];
      let cursor = first;
      let verificationCursor = first;
      do {
        const page = await readPage(wanted, cursor);
        if (!isCurrent()) return;
        if (page.status === 'changed') return await load([null], wanted, true);
        if (page.status !== 'current' || !page.jobs.length || entries.length + page.jobs.length > total) {
          throw new Error('The saved ranked pages were incomplete. Refresh to retry.');
        }
        if (!entries.length && page.next) verificationCursor = page.next;
        entries.push(...page.jobs);
        cursor = page.next;
      } while (cursor && entries.length < total);
      const ids = entries.map(job => job.id);
      if (cursor || ids.length !== total || new Set(ids).size !== total) {
        throw new Error('The saved ranked pages were incomplete. Refresh to retry.');
      }
      const result = await collectFitSort(ids, attention, isCurrent, message => { sortStatus.textContent = message; });
      if (!result || !isCurrent()) return;
      const latest = await readPage(wanted, verificationCursor);
      if (!isCurrent()) return;
      if (latest.status === 'changed') return await load([null], wanted, {knownChange:true});
      if (latest.status !== 'current') throw new Error('The saved rank order is unavailable. Refresh to retry.');
      await checkFitSortRevision(result.revision);
      if (!isCurrent()) return;
      sorted = orderByReviewedFit(entries, result.scores);
      sortedFitRevision = fitRevision;
      sortedCursor = verificationCursor;
      assessmentRevision = result.revision;
      sortStatus.textContent = result.message;
      displaySortedPage(0, wanted, current);
    } catch (error) {
      if (current()) {
        if (error.code === 'fit_sort_changed') return await restoreAfterAssessmentChange(wanted);
        showRows(visibleRows, wanted, current);
        sortStatus.textContent = `Could not sort ranked jobs. ${error.message}`;
      }
    } finally {
      if (current()) {
        if (fitRevision !== reviewedOrderGeneration) {
          showRows(visibleRows, wanted, current);
          sortStatus.textContent = 'Fit information changed. Sort again to check the current reviews.';
        }
        pending = false;
        updateNavigation();
      }
    }
  }

  async function restoreAfterAssessmentChange(wanted) {
    const reload = request + 1;
    await load([trail[0]], wanted);
    if (panel.isConnected && request === reload) sortStatus.textContent = 'Fit information changed. Sort again to check the current reviews.';
  }

  async function loadSortedPage(index) {
    const sequence = ++request;
    const current = () => panel.isConnected && sequence === request;
    const wanted = filtersApplied;
    pending = true;
    updateNavigation();
    try {
      const latest = await readPage(wanted, sortedCursor);
      if (!current()) return;
      if (latest.status === 'changed') return await load([null], wanted, {knownChange:true});
      if (latest.status !== 'current') throw new Error('The saved rank order is unavailable.');
      if (sortedFitRevision === reviewedOrderGeneration) await checkFitSortRevision(assessmentRevision);
      if (!current()) return;
      if (sortedFitRevision !== reviewedOrderGeneration) {
        return await restoreAfterAssessmentChange(wanted);
      }
      displaySortedPage(index, wanted, current);
    } catch (error) {
      if (current()) {
        if (error.code === 'fit_sort_changed') return await restoreAfterAssessmentChange(wanted);
        showRows(visibleRows, wanted, current);
        sortStatus.textContent = `Could not open the sorted page. ${error.message}`;
      }
    } finally {
      if (current()) {
        pending = false;
        updateNavigation();
      }
    }
  }

  const searchFirstPage = (checkSelection = false) => load([null], {query: search.value, visibility: visibility.value,
    review_only: review.checked, observation_only: observation.checked}, {checkSelection});
  filters.addEventListener('submit', event => { event.preventDefault(); void searchFirstPage(); });
  refreshPage.addEventListener('click', () => { if (!pending) void searchFirstPage(true); });
  previous.addEventListener('click', () => {
    if (pending) return;
    if (sorted && sortedPage > 0) void loadSortedPage(sortedPage - 1);
    else if (!sorted && trail.length > 1) void load(trail.slice(0, -1), filtersApplied);
  });
  next.addEventListener('click', () => {
    if (pending) return;
    if (sorted && (sortedPage + 1) * pageSize < sorted.length) void loadSortedPage(sortedPage + 1);
    else if (!sorted && nextCursor !== null) void load([...trail, nextCursor], filtersApplied);
  });
  sortReviewed.addEventListener('click', () => void sortRankedFit(false));
  sortAttention.addEventListener('click', () => void sortRankedFit(true));
  resetOrder.addEventListener('click', () => {
    if (!sorted || pending) return;
    if (document.activeElement === resetOrder) sortReviewed.focus({preventScroll: true});
    void load([trail[0]], filtersApplied);
  });
  panel.addEventListener('toggle', () => {
    if (!panel.isConnected) return;
    saveOpen?.(panel.open);
    if (panel.open && request === 0) void searchFirstPage();
  });
  updateNavigation();
  return {
    panel,
    syncSelection,
    refresh() {
      localChange++;
      if (panel.open && !pending && filtersApplied) void load(trail, filtersApplied, {keepPrevious: false});
    },
  };
}

/**
 * Builds the saved-job card with review markers and context-bound controls.
 * @param {object} row - Saved job row.
 * @param {object} context - Expanded disclosures, review entries, elapsed observation time and fit bindings.
 * @returns {HTMLElement} Saved-job card with matching action and evidence context.
 */
function renderSavedJobCard(row, { expandedRecords, expandedDuplicateReviews, reviewById, observationElapsed, fitEntries }) {
 const { job } = row;
 const card = element('article', '', 'job');
 const details = document.createElement('div');
 const side = document.createElement('div');
 if (activeWorkspaceJob(row) && job.state === 'discovered') {
   const label = element('label', '', 'job-select');
   const checkbox = document.createElement('input');
   checkbox.type = 'checkbox';
   checkbox.dataset.jobId = job.id;
   checkbox.checked = selectedJobs.has(job.id);
   checkbox.disabled = shortlisting;
   checkbox.setAttribute('aria-label', `Select ${job.title} at ${job.employer}`);
   checkbox.addEventListener('change', () => {
     if (checkbox.checked) {
       if (selectedJobs.size < JOB_SELECTION_LIMIT) selectedJobs.add(job.id);
       else if (!selectedJobs.has(job.id)) {
         checkbox.checked = false;
         notify('Selection limit reached. Deselect a job to add another.');
       }
     } else selectedJobs.delete(job.id);
     updateSelection();
   });
   label.append(checkbox, document.createTextNode(' Select job'));
   details.append(label);
 }
 if(canSelectJobForReview(row)){const label=element('label','','job-review-select'),checkbox=document.createElement('input');checkbox.type='checkbox';checkbox.checked=reviewSelectedJobs.has(job.id);checkbox.setAttribute('aria-label',`Select ${job.title} at ${job.employer} for review`);checkbox.addEventListener('change',()=>{if(checkbox.checked){if(reviewSelectedJobs.size>=20){checkbox.checked=false;notify('Select at most 20 jobs for one queue');return;}reviewSelectedJobs.add(job.id);}else reviewSelectedJobs.delete(job.id);updateReviewSelection();});label.append(checkbox,document.createTextNode(' Select for review'));details.append(label);}
 const title=element('h3'),selectJob=element('button',job.title,'job-title');selectJob.type='button';selectJob.setAttribute('aria-label',`Show details for ${job.title} at ${job.employer}`);selectJob.setAttribute('aria-pressed',String(job.id===activeJobId));selectJob.addEventListener('click',()=>openJobDetails(job.id));title.append(selectJob);details.append(title,element('p',job.employer),element('p',job.location ? job.location.split('\n').join(' · ') : 'Location not stated'),element('p',remoteStatusText(row.remote_status),'footnote'),element('p',jobicyStatusText(row)||listingObservationText(row.observation,observationElapsed),jobNeedsAvailabilityReview(row)||currentListingObservation(row.observation,observationElapsed).status==='old'?'review-label':'footnote'));if(jobObservationNeedsReview(row.observation,observationElapsed)){const refreshBoard=refreshSourceBoard(job,row.source_board);if(refreshBoard)details.append(refreshBoard);}for(const reason of row.excluded_reasons || [])details.append(element('p',`Outside search criteria: ${reason}`,'review-label'));for(const reason of row.unknown_constraints || [])details.append(element('p',`Search criterion needs review: ${reason}`,'review-label'));
 const compactCount=details.childNodes.length;const more=document.createElement('details');more.className='job-more';more.dataset.jobId=job.id;more.open=expandedRecords.has(job.id) || pendingApplicationCheck()?.job===job.id || applicationChecks.has(job.id) || duplicateBatch?.job===job.id;if(job.canonical_url){const a=element('a',job.source==='jobicy'?'View Jobicy listing':'View original job');a.href=job.canonical_url;a.target='_blank';a.rel='noopener noreferrer';details.append(a,savedListingReinspection(job));if(window.WaypointSourceCopies)details.append(window.WaypointSourceCopies.create(job,{api,element,disclosure:more,onFinished:refresh,documents:()=>state.documents,renderEvidence:showAnswerEvidence}));}
 const sourceRoute=sourceApplicationLink(row,job);if(sourceRoute)details.append(sourceRoute);
 if(job.source==='jobicy')details.append(element('p','Source: Jobicy · Open the listing to find the employer application.','footnote'));
 if(applicationChecks.has(job.id)){const check=applicationChecks.get(job.id);details.append(element('p',applicationCheckMessage(check,job,row),'footnote'));}
 if(unclaimedApplicationCheck?.job===job.id){
  const receipt=unclaimedApplicationCheck,recover=element('button','Recover earlier queued application check');
  recover.type='button';recover.addEventListener('click',async()=>{
   recover.disabled=true;
   try{await recoverUnclaimedApplicationCheck(receipt);}catch(error){notify(error.message);}finally{recover.disabled=false;}
  });
  details.append(recover,element('p','Collects the earlier check only; it does not advance another tab’s inspection queue.','footnote'));
 }
 if(job.canonical_url && job.source!=='jobicy'){const pending=pendingApplicationCheck(),check=element('button',pending?.job===job.id?'Resume application check':'Check application page'),externalLabel=element('label','','review-label'),external=document.createElement('input');external.type='checkbox';externalLabel.append(external,document.createTextNode(' Allow one external public application destination'));check.disabled=Boolean(pending && pending.job!==job.id);check.addEventListener('click',async()=>{check.disabled=true;try{await runStandaloneApplicationCheck(job.id,{allowExternal:external.checked});}catch(error){notify(`${error.message}${pendingApplicationCheck()?' · Use Resume application check to retry.':''}`);renderJobs();}finally{check.disabled=false;}});details.append(externalLabel,element('p','External checks inspect a policy-permitted destination without query, including simple fragment routes, or follow one unambiguous qualifying link. Opening it may trigger site actions; Smart Jobseeker does not fill or submit the form.','footnote'),check);}
 side.append(element('span',literalOverlapLabel(row.score),'score'));
 const fitBadge=element('span','','score ai-score');fitBadge.hidden=true;side.append(fitBadge);fitEntries.push({id:job.id,badge:fitBadge,card});fitBadges.set(job.id,fitBadge);if(job.id!==activeJobId)details.append(matchDetails(row,fitBadge));
 const findDuplicates=element('button','Find related duplicates with AI'),scanMore=element('button','Scan next group with AI'),scanAll=element('button','Scan up to 3 groups of all jobs'),stopScan=element('button','Stop after current model batch');findDuplicates.type=scanMore.type=scanAll.type=stopScan.type='button';stopScan.hidden=!(duplicateBatch && duplicateBatch.job===job.id);if(duplicateBatch)findDuplicates.disabled=scanMore.disabled=scanAll.disabled=true;stopScan.addEventListener('click',()=>{if(duplicateBatch && duplicateBatch.job===job.id){stopScan.disabled=true;void stopDuplicateBatch(job.id);}});
 async function runDuplicateSearch(paged,allJobs=false,fromBatch=false){
  if(duplicateBatch&&!fromBatch){notify('A duplicate scan is already running.');return null;}
  findDuplicates.disabled=scanMore.disabled=scanAll.disabled=true;
  notify('Searching related saved jobs locally');
  const requestedCursorKey=allJobs?'waypoint-duplicate-all-cursor':'waypoint-duplicate-cursor';
  let requestedAfter=null;
  if(paged||allJobs){
   let cursor;try{cursor=JSON.parse(sessionStorage.getItem(requestedCursorKey)||'null');}catch(_){}
   requestedAfter=cursor?.job===job.id&&typeof cursor.after==='string'?cursor.after:'';
  }
  try{
   const result=await collectDuplicateSearch(job.id,{after:requestedAfter,allJobs},
    ()=>fromBatch&&duplicateBatch?.stop===true,
    ()=>fromBatch?duplicateBatch?.job===job.id:card.isConnected);
   if(!result)return null;
   const cursorKey=result.all_jobs===true?'waypoint-duplicate-all-cursor':'waypoint-duplicate-cursor';
   if(typeof result.page_after==='string'){
    if(!Number.isSafeInteger(result.examined) || !Number.isSafeInteger(result.total_candidates) || result.examined!==result.total_candidates || result.unexamined!==0)sessionStorage.setItem(cursorKey,JSON.stringify({job:job.id,after:result.page_after}));
    else if(typeof result.next_cursor==='string')sessionStorage.setItem(cursorKey,JSON.stringify({job:job.id,after:result.next_cursor}));
    else sessionStorage.removeItem(cursorKey);
   }else if(result.truncated)sessionStorage.setItem(cursorKey,JSON.stringify({job:job.id,after:''}));
   else sessionStorage.removeItem(cursorKey);
   await refresh();notify(`Compared ${result.examined} of ${result.total_candidates} candidates; ${result.added} flagged for your review${result.unexamined?`; ${result.unexamined} not assessed`:''}${result.failed_batches?`; ${result.failed_batches} batch(es) failed`:''}${result.truncated?'; more candidates may remain':''}${result.retried_candidates?`; ${result.retried_candidates} candidate(s) retried individually`:''}${result.source_texts_shortened?`; ${result.source_texts_shortened} source listing(s) shortened`:''}${result.target_text_shortened||result.candidate_texts_shortened?`; model input shortened for ${result.candidate_texts_shortened || 0} candidate(s)${result.target_text_shortened?' and the target':''}`:''}. Review full listings; duplicates may be missed.`);
   return result;
  }catch(e){
   if(['No unreviewed employer or requisition candidates were found','No further unreviewed saved jobs were found'].includes(e.message)&&requestedAfter!==null){
    let saved;try{saved=JSON.parse(sessionStorage.getItem(requestedCursorKey)||'null');}catch(_){}
    if(saved?.job===job.id&&saved.after===requestedAfter)sessionStorage.removeItem(requestedCursorKey);
   }
   notify(`${e.message}${savedDuplicateSearchReceipt()?.job===job.id?' Select the same search again to retry.':''}`);
   return null;
  }finally{if(!duplicateBatch)findDuplicates.disabled=scanMore.disabled=scanAll.disabled=false;}
 }
 async function runDuplicateBatch(){
  if(duplicateBatch){notify('A duplicate scan is already running.');return;}
  const batch={job:job.id,stop:false};duplicateBatch=batch;stopScan.hidden=false;findDuplicates.disabled=scanMore.disabled=scanAll.disabled=true;
  try{for(let group=0;group<3 && !batch.stop;group++){const result=await runDuplicateSearch(true,true,true);if(!result)return;if(result.all_jobs!==true){notify('Recovered a different duplicate search; start the all-jobs scan again.');return;}if(!Number.isSafeInteger(result.examined)||result.examined!==result.total_candidates||result.unexamined!==0){notify(batch.stop?'Duplicate scan stopped; retry the incomplete group to continue.':'The scan stopped at an incomplete group; retry it before continuing.');return;}if(typeof result.next_cursor!=='string'){notify('Reached the end of the current all-jobs scan. New or changed listings may need another review.');return;}}if(batch.stop)notify('Duplicate scan stopped after the current model batch.');else notify('Three groups checked. Start the scan again to continue.');}finally{if(duplicateBatch===batch)duplicateBatch=null;await refresh().catch(()=>{});}
 }
 findDuplicates.addEventListener('click',()=>runDuplicateSearch(false));scanMore.addEventListener('click',()=>runDuplicateSearch(true));scanAll.addEventListener('click',()=>runDuplicateBatch());details.append(findDuplicates,scanMore,scanAll,stopScan,element('p','Related scans cover up to 12 indexed employer or matching-requisition candidates at a time. The all-jobs scan checks up to three groups of 12 saved jobs in ID order, including employers with no matching tokens; it can require many runs and may miss duplicates. The first group may overlap the initial search. Progress is kept for one job in this tab; restarting can include newly added earlier jobs.','footnote'));details.append(attemptHistory(job));
const reviewEntry = reviewById.get(job.id);
 const needsReview = Boolean(reviewEntry);
if(needsReview)details.append(element('p',`Manual review needed: ${reviewEntry.reason || 'Check this listing.'}`,'review-label'));
details.append(duplicateReview(job,expandedDuplicateReviews.has(job.id)));
more.append(element('summary','Details and records'));
while(details.childNodes.length>compactCount)more.append(details.childNodes[compactCount]);
if(job.id===activeJobId)card.classList.add('selected');
else more.append(jobDetailsActions(row, reviewEntry));
if(more.childNodes.length>1)details.append(more);
side.append(element('span',job.state.replaceAll('_',' '),'job-state'));
 if(row.archived===true)side.append(element('span','Archived','job-state'));
if(needsReview)side.append(element('span',reviewEntry.reason_count>1?`Manual review · ${reviewEntry.reason_count}`:'Manual review','job-review-badge'));
card.addEventListener('click',event=>{if(!event.target.closest('button,a,input,summary,details,label'))openJobDetails(job.id);});
 card.append(details, side);
 return card;
}

/**
 * Reads the valid pending unsent email draft task and job binding from this session.
 * @returns {object|null} Retained task/job pair or null; removes invalid stored data.
 */
function pendingEmailAnswer() {
  const key = 'waypoint-email-answer';
  try {
    const saved = JSON.parse(sessionStorage.getItem(key) || 'null');
    if (typeof saved?.task === 'string' && saved.task && typeof saved.job === 'string' && saved.job) return saved;
    if (saved) sessionStorage.removeItem(key);
  } catch {
    sessionStorage.removeItem(key);
  }
  return null;
}

/**
 * Clears only the pending unsent email draft that matches both supplied identifiers.
 * @param {string} task - Original task ID.
 * @param {string} job - Original saved job ID.
 * @returns {void} Removes matching session receipt if present.
 */
function clearEmailAnswer(task, job) {
  const saved = pendingEmailAnswer();
  if (saved?.task === task && saved.job === job) sessionStorage.removeItem('waypoint-email-answer');
}

let emailComposerRequest = 0;
/**
 * Reads saved email composition context while preserving the current workspace owner.
 * @param {string} id - Saved job ID.
 * @returns {Promise<object|null>} Validated current context or null for superseded work; rejects a current read error.
 */
async function readEmailComposer(id) {
  const request = ++emailComposerRequest;
  const selected = activeJobId;
  const panel = document.querySelector('#packet');
  const displayed = panel.firstChild;
  const isCurrent = () => request === emailComposerRequest && selected === activeJobId && displayed === panel.firstChild;
  try {
    const context = await readWorkspace('/api/email-draft/context', {id});
    if (!isCurrent()) return null;
    if ((context.job !== null && context.job?.id !== id) || !Array.isArray(context.documents)) {
      throw new Error('The saved email context is incomplete.');
    }
    return {...context, unreadable_documents: unreadableDocumentCount(context)};
  } catch (error) {
    if (isCurrent()) throw error;
    return null;
  }
}

/**
 * Recovers the matching pending unsent email draft after reopening its saved job context.
 * @returns {Promise<void>} Reopens the exact composer or clears a receipt whose job is unavailable.
 */
async function recoverEmailAnswer() {
  const saved = pendingEmailAnswer();
  if (!saved) return;
  const context = await readEmailComposer(saved.job);
  const pending = pendingEmailAnswer();
  if (!context || pending?.task !== saved.task || pending.job !== saved.job) return;
  if (context.job === null) {
    clearEmailAnswer(saved.task, saved.job);
    notify('The job for the pending email draft is unavailable.');
    return;
  }
  await showEmailDraft(context.job, {recoveredTask: saved.task, context});
}

/**
 * Builds controls for selecting and acknowledging a current, complete advisory PDF review for one job.
 * @param {HTMLElement} owner - Owning UI region used to reject detached responses.
 * @param {HTMLElement} focusOwner - Control to regain focus on retry.
 * @param {string} jobId - Saved job ID.
 * @param {string} label - Accessible document label.
 * @returns {object} Review select, findings panel, acknowledgment controls and scoped load callback.
 */
function linkedPdfReviews(owner, focusOwner, jobId, label) {
  const reviews = document.createElement('select'), detail = element('div', '', 'answer-draft');
  const ack = document.createElement('input'), ackLabel = element('label', 'I reviewed these visual findings');
  ack.type = 'checkbox';
  ackLabel.prepend(ack);
  ackLabel.hidden = true;
  reviews.setAttribute('aria-label', `Visual review for ${label}`);
  reviews.append(new Option('No linked visual review', ''));
  reviews.disabled = true;
  let options = [], request = 0;
  reviews.addEventListener('change', () => {
    ack.checked = false;
    detail.replaceChildren();
    const chosen = options.find(item => item.attempt_id === reviews.value);
    ackLabel.hidden = !chosen;
    if (!chosen) return;
    detail.append(element('p', 'Review the PDF and every finding. Model observations may be wrong.', 'footnote'));
    const findings = chosen.report.findings || [];
    for (const page of findings) {
      for (const issue of page.issues || []) {
        detail.append(element('p', `Page ${page.page}: ${issue.category}: ${issue.description}`, 'review-label'));
      }
    }
    if (!findings.some(page => page.issues?.length)) detail.append(element('p', 'No issues reported; this is not proof of correctness.', 'review-label'));
  });
  async function load(documentId) {
    const current = ++request;
    const isCurrent = () => current === request && owner.isConnected;
    reviews.replaceChildren(new Option('No linked visual review', ''));
    options = [];
    detail.replaceChildren();
    ack.checked = false;
    ackLabel.hidden = true;
    reviews.disabled = true;
    if (!documentId) return;
    const progress = element('p', 'Checking saved PDF reviews…', 'footnote');
    progress.setAttribute('role', 'status');
    detail.append(progress);
    try {
      const data = await api('/api/documents/visual-review-candidates', {job_id: jobId, document_id: documentId});
      if (!isCurrent()) return;
      if (!Array.isArray(data?.reviews)) throw new Error('Invalid PDF review results');
      options = data.reviews.filter(item => item?.status === 'complete' && item.context_current && item.report?.complete);
      detail.replaceChildren();
      for (const item of options) {
        reviews.append(new Option(`Review ${new Date(item.started_at * 1000).toLocaleString()}`, item.attempt_id));
      }
      reviews.disabled = options.length === 0;
      if (!options.length) detail.append(element('p', 'No current visual review found for this PDF and job.', 'review-label'));
      if (data.truncated || data.unreadable) detail.append(element('p', 'The review search was limited or some records could not be read.', 'review-label'));
    } catch (error) {
      if (!isCurrent()) return;
      const retry = element('button', 'Retry linked PDF reviews', 'button-secondary');
      retry.type = 'button';
      retry.addEventListener('click', () => {
        if (!isCurrent()) return;
        focusOwner.focus({preventScroll: true});
        void load(documentId);
      });
      detail.replaceChildren(element('p', `Could not load visual reviews: ${error.message}`, 'review-label'), retry);
    }
  }
  return {reviews, detail, ack, ackLabel, load};
}

/**
 * Adds the checkbox and linked review controls for one saved PDF.
 * @param {HTMLElement} pane Container for this document's controls.
 * @param {{id: string}} job Saved role used to find the PDF's reviews.
 * @param {{id: string, name: string}} doc The selectable PDF's metadata.
 * @param {Function} [onChange] Receives the same control record after selection changes.
 * @returns {object} The row and its selection, review and acknowledgement controls.
 */
function emailAttachment(pane, job, doc, onChange) {
  const row = element('div', '', 'document-row'), label = element('label', doc.name);
  const box = document.createElement('input');
  box.type = 'checkbox';
  box.value = doc.id;
  label.prepend(box);
  const {reviews, detail, ack, ackLabel, load} = linkedPdfReviews(row, box, job.id, doc.name);
  const attachment = {row, box, reviews, ack};
  box.addEventListener('change', () => {
    const loading = load(box.checked ? doc.id : null);
    onChange?.(attachment);
    return loading;
  });
  row.append(label, reviews, detail, ackLabel);
  pane.append(row);
  return attachment;
}

/**
 * Mounts the email attachment picker and keeps chosen PDFs available across pages.
 * @param {HTMLFormElement} form Unsent email form that owns the picker.
 * @param {{id: string}} job Saved role for any linked visual reviews.
 * @param {{id: string, name: string}[]} documents Ready PDF metadata in saved order.
 * @returns {() => object[]} The selected attachment controls in the original library order.
 */
function emailAttachmentPicker(form, job, documents) {
  const pageSize = 50;
  const selectionLimit = 5;
  const selected = new Map();
  const title = element('h4', 'Selected PDFs');
  const selectedRows = element('div');
  const filterLabel = element('label', 'Find a PDF attachment');
  const filter = document.createElement('input');
  filter.type = 'search';
  filter.value = '';
  filterLabel.append(filter);
  filterLabel.hidden = documents.length <= pageSize;
  const pages = element('nav', '', 'multi-paging');
  pages.setAttribute('aria-label', 'PDF attachment pages');
  const previous = element('button', 'Previous PDFs');
  const next = element('button', 'Next PDFs');
  const pageStatus = element('span');
  pageStatus.setAttribute('role', 'status');
  previous.type = next.type = 'button';
  pages.append(previous, pageStatus, next);
  const options = element('div');
  form.append(title, selectedRows, filterLabel, pages, options);
  let page = 0;

  function chosen() {
    return documents.map(doc => selected.get(doc.id)).filter(Boolean);
  }

  function render() {
    const query = filter.value.trim().toLowerCase();
    const matching = documents.filter(doc => !selected.has(doc.id) && doc.name.toLowerCase().includes(query));
    const pageCount = Math.max(1, Math.ceil(matching.length / pageSize));
    page = Math.min(page, pageCount - 1);
    pages.hidden = pageCount === 1;
    previous.disabled = page === 0;
    next.disabled = page === pageCount - 1;
    pageStatus.textContent = `Page ${page + 1} of ${pageCount}`;
    title.hidden = selected.size === 0;
    title.textContent = `Selected PDFs (${selected.size} of ${selectionLimit})`;
    options.replaceChildren();
    const available = new Map();
    for (const doc of matching.slice(page * pageSize, (page + 1) * pageSize)) {
      const attachment = emailAttachment(options, job, doc, current => {
        if (current.box.checked) selected.set(doc.id, current);
        else selected.delete(doc.id);
        selectedRows.replaceChildren(...chosen().map(item => item.row));
        const displayed = render();
        const focus = current.box.checked ? current.box : displayed.get(doc.id)?.box || filter;
        focus.focus();
      });
      attachment.box.disabled = selected.size === selectionLimit;
      available.set(doc.id, attachment);
    }
    if (query && !matching.length) options.append(element('p', 'No available PDFs match this search.', 'footnote'));
    return available;
  }

  filter.addEventListener('input', () => { page = 0; render(); });
  previous.addEventListener('click', () => {
    page = Math.max(0, page - 1);
    render();
    if (previous.disabled) next.focus();
  });
  next.addEventListener('click', () => {
    page++;
    render();
    if (next.disabled) previous.focus();
  });
  render();
  return chosen;
}

/**
 * Opens an unsent email form for the selected saved job.
 * @param {{id: string, title: string, employer: string}} job Listing currently shown in the workspace.
 * @param {object} [options] Context for an explicit recipient or a recovered draft.
 * @param {?string} [options.recoveredTask] Existing draft task to resume for this job.
 * @param {string} [options.suggestedRecipient] Reviewed recipient bound to this listing.
 * @param {?object} [options.context] Already verified composer response from recovery.
 * @returns {Promise<void>} Opens the form when its context still matches or reports a read error.
 */
async function showEmailDraft(job, {recoveredTask = null, suggestedRecipient = '', context = null} = {}) {
  if (!context) {
    try {
      const current = await readEmailComposer(job.id);
      if (!current) return;
      if (!current.job) throw new Error('The job for this email is no longer saved.');
      if (suggestedRecipient && ['title', 'employer', 'canonical_url', 'content_hash']
        .some(field => (current.job[field] ?? null) !== (job[field] ?? null))) {
        throw new Error('The saved listing changed. Review the current contact before preparing the email.');
      }
      job = current.job;
      context = current;
    } catch (error) {
      notify(error.message);
      return;
    }
  }
  setWorkspaceView('applications');
  const panel = document.querySelector('#packet');
  const saved = pendingEmailAnswer();
  let pendingTask = recoveredTask || (saved?.job === job.id ? saved.task : null);
  panel.replaceChildren(element('h3', `Email application: ${job.title} · ${job.employer}`),
    element('p', 'Create an unsent email file. Open it in your mail client, check the recipient and attachments, and send only when you decide.'));
  const documentNotice = unreadableDocumentMessage(context.unreadable_documents);
  const form = document.createElement('form');
  function field(label, type, name, value) {
    const wrapper = element('label', label), input = document.createElement(type);
    input.name = name;
    if (type === 'input') input.type = 'text';
    input.required = true;
    input.value = value;
    wrapper.append(input);
    form.append(wrapper);
    return input;
  }
  const recipient = field('Recipient email', 'input', 'recipient', suggestedRecipient);
  recipient.type = 'email';
  const subject = field('Subject', 'input', 'subject', `Application: ${job.title}`);
  subject.maxLength = 200;
  const message = field('Message', 'textarea', 'message', '');
  message.rows = 10;
  message.maxLength = 30000;
  const suggest = element('button', 'Suggest email with local AI'), draft = element('div', '', 'answer-draft');
  const listing = {title: job.title, employer: job.employer};
  suggest.type = 'button';
  async function followEmailAnswer() {
    suggest.disabled = true;
    draft.replaceChildren(element('p', 'Drafting locally…'));
    try {
      if (!pendingTask) {
        if (pendingEmailAnswer()) throw new Error('Finish the pending email draft for the other job first');
        const started = await api('/api/email-answer/start', {id: job.id, ...listing});
        pendingTask = started.task_id;
        sessionStorage.setItem('waypoint-email-answer', JSON.stringify({task: pendingTask, job: job.id}));
      }
      const request = {task_id: pendingTask, job_id: job.id, ...listing};
      while (draft.isConnected) {
        const outcome = await api('/api/email-answer/status', request);
        if (!draft.isConnected) return;
        if (outcome.status === 'running') {
          await new Promise(resolve => setTimeout(resolve, 1000));
          continue;
        }
        clearEmailAnswer(pendingTask, job.id);
        pendingTask = null;
        if (outcome.status !== 'complete') throw new Error(outcome.error || 'Draft failed');
        if (outcome.session_id !== job.id || outcome.selector !== 'email_body') throw new Error('The email suggestion belongs to a different job or question.');
        draft.replaceChildren(element('p', outcome.answer.text),
          element('p', 'Review every claim and the recipient before using this draft.', 'footnote'));
        for (const source of outcome.answer.sources) draft.append(element('p', `Source: ${source}`, 'footnote'));
        showAnswerEvidence(draft, outcome.answer);
        const evidenceState = element('p', 'Evidence applies to the original generated text only.', 'footnote');
        evidenceState.setAttribute('aria-live', 'polite');
        draft.append(evidenceState);
        const use = element('button', 'Use this email draft');
        use.type = 'button';
        use.addEventListener('click', () => {
          message.value = outcome.answer.text;
          bindDraftEvidence(message, evidenceState);
          message.focus();
        });
        draft.append(use);
        return;
      }
    } catch (error) {
      if (error.message === 'Answer draft not found') {
        clearEmailAnswer(pendingTask, job.id);
        pendingTask = null;
      }
      const text = error.code === 'listing_changed' ? 'The listing changed. Reopen this email draft to review the current job.'
        : pendingTask ? `${error.message} Retry to recover the draft.` : error.message;
      draft.replaceChildren(element('p', text, 'review-label'));
    } finally {
      suggest.disabled = false;
      suggest.textContent = pendingTask ? 'Retry email draft' : 'Suggest email with local AI';
    }
  }
  suggest.addEventListener('click', followEmailAnswer);
  form.append(suggest, draft, element('p', 'Choose up to five saved PDF attachments (10 MiB total).'));
  if (documentNotice) {
    const warning = element('p', documentNotice, 'review-label');
    warning.setAttribute('role', 'status');
    form.append(warning);
  }
  const selectedAttachments = emailAttachmentPicker(form, job, context.documents.filter(doc => /\.pdf$/i.test(doc.name)));
  const submit = element('button', 'Save unsent email draft'), gmail = element('button', 'Prepare Gmail application packet');
  submit.type = gmail.type = 'submit';
  gmail.value = 'gmail';
  form.append(submit, gmail, element('p', 'Preparing a Gmail packet saves an unsent message using the connected app-password account. Review it before any future submission.', 'footnote'));
  form.addEventListener('submit', async event => {
    event.preventDefault();
    const chosen = selectedAttachments();
    const reviewed = chosen.filter(item => item.reviews.value);
    if (reviewed.some(item => !item.ack.checked)) {
      notify('Review and acknowledge visual findings first');
      return;
    }
    const gmailPacket = event.submitter === gmail;
    submit.disabled = gmail.disabled = true;
    try {
      const response = await fetch(gmailPacket ? '/api/gmail/prepare-application' : '/api/email-draft', {
        method: 'POST', headers: {'X-Workspace-Token': token, 'Content-Type': 'application/json'},
        body: JSON.stringify({id: job.id, recipient: recipient.value, subject: subject.value, message: message.value,
          documents: chosen.map(item => item.box.value),
          visual_reviews: reviewed.map(item => ({document_id: item.box.value, attempt_id: item.reviews.value, reviewed: item.ack.checked}))})
      });
      if (!response.ok) {
        const error = await response.json();
        throw new Error(error.error || 'Draft could not be created');
      }
      const objectUrl = URL.createObjectURL(await response.blob()), link = document.createElement('a');
      link.href = objectUrl;
      link.download = 'application-draft.eml';
      link.click();
      setTimeout(() => URL.revokeObjectURL(objectUrl), 1000);
      const evidenceNotice = emailDraftEvidenceMessage(response.headers.get('X-Waypoint-Document-Evidence'));
      notify(`${gmailPacket ? 'Unsent Gmail packet saved to the application record' : 'Unsent email draft saved to the application record'}${evidenceNotice ? ' ' + evidenceNotice : ''}`);
    } catch (error) {
      notify(error.message);
    } finally {
      submit.disabled = gmail.disabled = false;
    }
  });
  panel.append(form);
  panel.scrollIntoView();
  if (pendingTask) void followEmailAnswer();
}
/** @returns {string} A draft admission ID in the format accepted by the app. */
function newDraftRequestId() {
  const bytes = crypto.getRandomValues(new Uint8Array(16));
  return 'b-' + Array.from(bytes, byte => byte.toString(16).padStart(2, '0')).join('');
}

let draftFollowing=false;
const unsavedDraftKey = 'waypoint-unsaved-draft';

/**
 * Reads a draft receipt retained by this tab.
 * @param {string} [key] Receipt storage key. Defaults to the active draft.
 * @returns {{task: string, job: string}|null} Exact task and role when available.
 */
function pendingDraft(key = 'waypoint-draft') {
  try {
    const pending = JSON.parse(sessionStorage.getItem(key) || 'null');
    return typeof pending?.task === 'string' && typeof pending.job === 'string' ? pending : null;
  } catch (_) {
    return null;
  }
}

/**
 * Clears a receipt only if it still identifies the completed or missing task.
 * @param {string} task Draft task ID.
 * @param {string} jobId Saved role that owns the task.
 * @param {string} [key] Receipt storage key. Defaults to the active draft.
 */
function clearPendingDraft(task, jobId, key = 'waypoint-draft') {
  const pending = pendingDraft(key);
  if (pending?.task === task && pending.job === jobId) sessionStorage.removeItem(key);
}

/**
 * Starts one local draft and follows its known task even if the reply is lost.
 * @param {string} jobId Saved role that owns the draft.
 * @param {string} kind CV or cover-letter kind.
 * @param {string[]} priorityIds Reviewed qualifications selected for this draft.
 * @param {object} [template] Optional reviewed-template fields for the start endpoint.
 * @returns {Promise<void>} The exact draft is displayed when available.
 * @throws {Error} An explicit admission refusal or a failed draft lookup.
 */
async function startSelectedDraft(jobId, kind, priorityIds, template = {}) {
  if (draftFollowing || pendingDraft()) throw new Error('A draft is already pending.');
  const task = newDraftRequestId();
  sessionStorage.setItem('waypoint-draft', JSON.stringify({task, job: jobId}));
  try {
    await api('/api/draft/start', {...template, id: jobId, kind, priority_ids: priorityIds, request_id: task});
  } catch (error) {
    if (error.httpStatus) {
      clearPendingDraft(task, jobId);
      throw error;
    }
  }
  await followDraft(task, jobId);
}
/**
 * Displays retained draft content as historical when its source context is no longer current.
 * @param {HTMLElement} panel - Draft display region.
 * @param {object} draft - Historical generated draft.
 * @returns {void} Replaces the panel with historical content and reassessment guidance.
 */
function showHistoricalDraft(panel,draft){panel.replaceChildren(element('h3','Earlier draft needs a new assessment'),element('p','The job, qualifications, profile or template changed during or after this draft. It is historical; draft again before exporting.','review-label'));if(draft?.framing?.opening)panel.append(element('p',draft.framing.opening));for(const paragraph of draft?.paragraphs || [])panel.append(element('p',paragraph.text));if(draft?.framing?.closing)panel.append(element('p',draft.framing.closing));if(draft?.signature?.status==='available')panel.append(element('p',draft.signature.text));}
/**
 * Opens the saved AI draft archive for one job with cursor paging and current-context checks.
 * @param {object} job - Saved job identity and display details.
 * @returns {Promise<void>} Displays the first saved-draft page or read failure.
 */
async function showStoredDrafts(job) {
  setWorkspaceView('applications');
  const panel = document.querySelector('#packet');
  const output = element('div');
  output.append(element('p', 'Loading drafts…'));
  const heading = element('h3', `Saved AI drafts: ${job.title} · ${job.employer}`);
  heading.tabIndex = -1;
  panel.replaceChildren(heading, output);
  const pageStarts = [];
  let requestedPage = 0, requestedDraft = 0;

  async function openDraft(entry, button, page) {
    const request = ++requestedDraft;
    ++requestedPage;
    button.disabled = true;
    try {
      const response = await api('/api/draft/read', { id: job.id, draft_id: entry.id });
      if (!button.isConnected || request !== requestedDraft) return;
      if (response.current) {
        if (response.job?.id !== job.id) throw new Error('The saved draft belongs to a different job.');
        showLetter(response.job, response.result.draft, response.result.digest, entry.id);
      } else {
        showHistoricalDraft(output, response.result.draft);
        const back = element('button', 'Back to saved drafts');
        back.type = 'button';
        back.addEventListener('click', () => loadPage(pageStarts[page], page, true));
        output.append(back);
      }
    } catch (error) {
      if (button.isConnected && request === requestedDraft) notify(error.message);
    } finally {
      if (button.isConnected) button.disabled = false;
    }
  }

  async function loadPage(start, page, restoreFocus) {
    const request = ++requestedPage;
    ++requestedDraft;
    try {
      const list = await api('/api/draft/list', start ? { id: job.id, start } : { id: job.id });
      if (!output.isConnected || request !== requestedPage) return;
      pageStarts[page] = list.drafts[0]?.id;
      output.replaceChildren(element('p', 'Review every claim before exporting.', 'footnote'));
      if (!list.drafts.length) output.append(element('p', 'No saved AI drafts for this job.'));
      for (const entry of list.drafts) {
        const label = entry.kind === 'cv' ? 'CV' : 'Cover letter';
        const button = element('button', `${label} · ${new Date(entry.created_at * 1000).toLocaleString()}`);
        button.type = 'button';
        button.addEventListener('click', () => openDraft(entry, button, page));
        output.append(button);
      }
      if (page > 0 || list.next_start) {
        const nav = element('nav');
        nav.setAttribute('aria-label', 'Saved draft pages');
        const position = element('span', `Page ${page + 1}`);
        position.tabIndex = -1;
        nav.append(position);
        function pageButton(label, first, index) {
          const button = element('button', label);
          button.type = 'button';
          button.addEventListener('click', () => loadPage(first, index, true));
          nav.append(button);
        }
        if (page > 0) pageButton('Newer drafts', pageStarts[page - 1], page - 1);
        if (list.next_start) pageButton('Older drafts', list.next_start, page + 1);
        output.append(nav);
        if (restoreFocus) position.focus();
      } else if (restoreFocus) {
        heading.focus();
      }
    } catch (error) {
      if (!output.isConnected || request !== requestedPage) return;
      if (restoreFocus) notify(error.message);
      else output.replaceChildren(element('p', `Could not load saved drafts: ${error.message}`, 'review-label'));
    }
  }
  await loadPage(null, 0, false);
}
/**
 * Collects a pending draft bound to its saved job and retains unsaved output recovery when needed.
 * @param {string} task - Original draft task ID.
 * @param {string} jobId - Original saved job ID.
 * @returns {Promise<void>} Displays current or historical output; rejects a failed or mismatched task.
 */
async function followDraft(task, jobId) {
  if (draftFollowing) return;
  draftFollowing = true;
  try {
    const request = { task_id: task, job_id: jobId };
    let result = await api('/api/draft/status', request);
    while (result.status === 'running') {
      await new Promise(resolve => setTimeout(resolve, 1500));
      result = await api('/api/draft/status', request);
    }
    clearPendingDraft(task, jobId);
    if (result.status !== 'complete') throw new Error(result.error || 'Drafting failed');
    if (result.job_id !== jobId) throw new Error('The completed draft belongs to a different job.');
    if (result.current === false) {
      setWorkspaceView('applications');
      showHistoricalDraft(document.querySelector('#packet'), result.draft);
    } else {
      if (result.current !== true || result.job?.id !== jobId) throw new Error('The job for this draft is unavailable.');
      showLetter(result.job, result.draft, result.digest, task);
    }
    if (result.saved === false) {
      sessionStorage.setItem(unsavedDraftKey, JSON.stringify({task, job: jobId}));
      showDraftSaveRetry(document.querySelector('#packet'), task, jobId, result.kind);
    } else if (result.saved === true) {
      clearPendingDraft(task, jobId, unsavedDraftKey);
    }
  } catch (error) {
    if (error.message === 'Draft task not found') {
      clearPendingDraft(task, jobId);
      clearPendingDraft(task, jobId, unsavedDraftKey);
    }
    throw error;
  } finally {
    draftFollowing = false;
  }
}

/**
 * Adds a secure-save retry for the already generated draft shown in `panel`.
 * @param {HTMLElement} panel Draft review area and its current editor.
 * @param {string} task The completed generation task ID.
 * @param {string} jobId Saved role that owns the task.
 * @param {string} [kind] Document kind returned by the draft status endpoint.
 */
function showDraftSaveRetry(panel, task, jobId, kind) {
  const notice = element('div');
  const status = element('p', 'The generated draft could not be saved securely. You can retry while the workspace stays open.', 'review-label');
  status.setAttribute('role', 'status');
  const retry = element('button', 'Retry saving generated draft');
  retry.type = 'button';
  retry.addEventListener('click', async () => {
    const hadFocus = document.activeElement === retry;
    retry.disabled = true;
    status.textContent = 'Checking the generated draft…';
    try {
      const request = {task_id: task, job_id: jobId};
      if (kind) request.kind = kind;
      const result = await api('/api/draft/status', request);
      if (!notice.isConnected) return;
      if (result.status !== 'complete' || result.job_id !== jobId || (kind && result.kind !== kind)) {
        throw new Error('The saved result did not match this generated draft.');
      }
      if (result.saved !== true) {
        status.textContent = 'The generated draft still could not be saved securely.';
        return;
      }
      clearPendingDraft(task, jobId, unsavedDraftKey);
      status.textContent = 'Generated draft saved.';
      status.className = 'footnote';
      if (hadFocus && (document.activeElement === retry || document.activeElement === document.body)) {
        status.tabIndex = -1;
        status.focus({preventScroll: true});
      }
      retry.hidden = true;
    } catch (error) {
      if (error.message === 'Draft task not found') clearPendingDraft(task, jobId, unsavedDraftKey);
      if (notice.isConnected) status.textContent = `Could not save this generated draft: ${error.message}`;
    } finally {
      retry.disabled = false;
    }
  });
  notice.append(status, retry);
  panel.prepend(notice);
}

/** @returns {Promise<boolean>} Whether this tab had an exact draft task to recover. */
async function recoverPendingDraft() {
  if (sessionStorage.getItem('waypoint-draft-batch') || draftFollowing) return false;
  let pending = pendingDraft() || pendingDraft(unsavedDraftKey);
  if (!pending) {
    const active = await api('/api/draft/pending', {});
    if (draftFollowing || pendingDraft() || pendingDraft(unsavedDraftKey) || sessionStorage.getItem('waypoint-draft-batch')) return false;
    if (typeof active?.task_id === 'string' && typeof active.job_id === 'string') {
      pending = {task: active.task_id, job: active.job_id};
      sessionStorage.setItem('waypoint-draft', JSON.stringify(pending));
    }
  }
  if (!pending) return false;
  await followDraft(pending.task, pending.job);
  return true;
}
/**
 * Appends the retained draft evidence and model check limitations.
 * @param {HTMLElement} panel - Draft evidence destination.
 * @param {object} draft - Generated document and advisory evidence fields.
 * @returns {void} Displays available observations without treating model judgments as verification.
 */
function showDocumentEvidence(panel,draft){const framing=draft?.framing_check;if(framing){const status=framing.status;if(['neutral','needs_review','uncertain'].includes(status)&&typeof framing.explanation==='string')panel.append(element('p',`Opening and closing check: ${status} — ${framing.explanation}. Model judgments can be wrong; review both.`,'review-label'));else panel.append(element('p','Opening and closing check was unavailable or invalid. Review both manually.','review-label'));}const check=draft?.evidence_check;if(!check || !['completed','partial'].includes(check.status) || !Array.isArray(check.items)){panel.append(element('p','The local paragraph evidence check was unavailable or incomplete. Review every claim against the cited facts.','review-label'));return;}if(check.repair_used)panel.append(element('p','The first evidence response was incomplete; the check used one shorter retry.','footnote'));if(check.status==='partial')panel.append(element('p',`Some paragraphs could not be checked: ${(check.unchecked || []).map(item=>`${item.id} (${item.reason})`).join(', ') || 'details unavailable'}. Review every claim against the cited facts.`,'review-label'));panel.append(element('p','Local paragraph evidence check applies to the original generated paragraphs only, not later edits or the opening and closing. Model judgments can be wrong; review the entire document.','footnote'));for(const item of check.items)panel.append(element('p',`Paragraph ${item.id}: ${item.status} — ${item.explanation}`,'review-label'));}
/**
 * Formats one draft evidence fact for display.
 * @param {string} fact - Draft fact text or serialized career-history evidence.
 * @returns {string} Display text for the fact.
 */
function draftFactText(fact){if(typeof fact!=='string'||fact.length>32000)return String(fact);try{const source=JSON.parse(fact),values=source.values;if(source.source_type!=='candidate_entered_history'||!['employment','education'].includes(source.record_type)||!values||Array.isArray(values)||typeof values!=='object')return fact;const fields=source.record_type==='employment'?[['title','Role'],['employer','Employer']]:[['qualification','Listed qualification'],['institution','Institution'],['field_of_study','Field of study']];fields.push(['location','Location'],['start_date','Start date'],['end_date','End date'],['description','Details']);const lines=[source.record_type==='employment'?'Employment history':'Education history'];for(const [key,label]of fields){const value=values[key];if(value!==null&&value!==undefined&&typeof value!=='string')return fact;if(value)lines.push(`${label}: ${value}`);else if(key==='start_date'||key==='end_date')lines.push(`${label}: not provided`);}lines.push(source.ongoing===true?'Ongoing: confirmed':source.ongoing===false?'End date recorded':'Ongoing status: not confirmed');lines.push('Candidate-entered details, checked for reuse; not independently verified.');if(source.record_type==='education')lines.push('Qualification completion is not verified by this record.');return lines.join('\n');}catch(_){return fact;}}
/**
 * Summarizes the draft input selection and any omitted, capped or sampled evidence.
 * @param {object} selection - Retained selection coverage and model-check metadata.
 * @returns {string} Review notice describing selection limits and source coverage.
 */
function draftSelectionSummary(selection){if(!selection || !Number.isSafeInteger(selection.pool) || !Number.isSafeInteger(selection.examined) || !Number.isSafeInteger(selection.used_in_draft))return 'Qualification selection details are unavailable. Check the full profile for relevant experience.';let text=selection.method==='all_pool_facts'?`All ${selection.pool} pooled qualifications were supplied`:`The local model evaluated ${selection.examined} of ${selection.pool} pooled qualifications`;text+=`; ${selection.used_in_draft} qualifications were used`;if(selection.failed_batches)text+=`; ${selection.failed_batches} selection ${selection.failed_batches===1?'batch':'batches'} failed`;if(selection.fallback_selected)text+=`; ${selection.fallback_selected} fallback qualifications selected`;if(selection.cross_check?.status==='completed')text+=`; additional model check marked ${selection.cross_check.removed} facts unrelated${selection.cross_check.reintroduced?`, ${selection.cross_check.reintroduced} restored by fallback`:''}${selection.cross_check.removed_facts?.length?`: ${selection.cross_check.removed_facts.join('; ')}`:''}`;else if(selection.cross_check && selection.cross_check.status!=='not_needed')text+=`; additional model check ${selection.cross_check.status}`;if(selection.budget_truncated)text+='; selection budget reached';if(selection.selection_capped)text+='; selection limit reached';if(selection.draft_fact_budget_omitted)text+=`; ${selection.draft_fact_budget_omitted} selected qualifications omitted from the draft input`;if(selection.contact_omitted)text+=`; ${selection.contact_omitted} contact ${selection.contact_omitted===1?'detail':'details'} omitted from the draft input`;const shortened=[];if(selection.job_truncated)shortened.push('job description or details');if(selection.instructions_truncated)shortened.push('writing instructions');if(selection.template_truncated)shortened.push('template text');if(shortened.length)text+='; shortened input: '+shortened.join(', ');if(selection.template_sampled_sections)text+='; template style was sampled from different sections';if(Array.isArray(selection.template_sampled_scanned_pages)&&selection.template_sampled_scanned_pages.length)text+=`; scanned page excerpts: ${selection.template_sampled_scanned_pages.join(', ')}`;if(Number.isSafeInteger(selection.history_sources_available)&&selection.history_sources_available>0){const sources=Array.isArray(selection.history_sources_used)?selection.history_sources_used:null;text+=sources?`; ${sources.length} of ${selection.history_sources_available} checked career records supplied as drafting sources`:'; career-history source coverage is unavailable';text+='; these are candidate-entered details, not independently verified claims';}return `${text}. The pool includes up to the first 500 reviewed facts and checked career history. The model can miss relevant experience; review the full profile and document.`;}
/**
 * Starts a template redraft from its review control and reports admission errors.
 * @param {HTMLButtonElement} button The redraft control to disable while working.
 * @param {string} jobId Saved role that owns the generated draft.
 * @param {string} kind CV or cover-letter kind.
 * @param {string} draftId Source draft that supplies the reviewed template.
 * @param {object} options Exact style passage or scanned-page review fields.
 * @returns {Promise<void>} The control is available again when the action finishes.
 */
async function startTemplateRedraft(button, jobId, kind, draftId, options) {
  button.disabled = true;
  try {
    await startSelectedDraft(jobId, kind, [...(draftPriorities.get(jobId) || [])],
      {template_draft_id: draftId, ...options});
  } catch (error) {
    notify(pendingDraft() ? `${error.message} Reload the page to recover the pending draft.` : error.message);
  } finally {
    button.disabled = false;
  }
}

/**
 * Displays the extracted style sample and offers to reuse an exact passage.
 * @param {HTMLElement} panel Draft review area.
 * @param {object} selection Source selection evidence returned with the draft.
 * @param {object} [job] Saved role that owns the draft.
 * @param {object} [draft] Generated draft providing template context.
 * @param {string} [draftId] Stored source draft ID required to start a redraft.
 */
function showTemplateStyleSample(panel, selection, job, draft, draftId) {
  const sample = selection?.template_style_sample;
  if (typeof sample !== 'string' || !sample || sample.length > 700) return;
  const details = element('details', '', 'answer-draft');
  const summary = element('summary', 'Template text supplied for style');
  const note = selection.template_user_focused
    ? 'This includes the passage you selected and a short opening excerpt; it is not the full template.'
    : selection.template_sampled_sections
      ? 'These are excerpts from different parts of the extracted template. The model did not receive the full template.'
      : 'This is the extracted template text supplied for style. Extraction may omit content.';
  details.append(summary, element('p', note, 'footnote'), element('pre', sample, 'template-style-sample'));
  if (job && draft && draftId) {
    if (draft.template_vision && !draft.template_vision.reviewed_text) {
      details.append(element('p', 'Review and redraft the scanned transcription first before choosing a style passage.', 'review-label'));
    } else {
      const label = element('label', 'Choose an exact passage from the extracted template for style');
      const focus = document.createElement('textarea');
      focus.rows = 3;
      focus.maxLength = 300;
      focus.setAttribute('aria-label', 'Exact template passage for style');
      label.append(focus);
      const button = element('button', 'Redraft using this style passage');
      button.type = 'button';
      button.addEventListener('click', () => {
        if (!focus.value.trim()) {
          notify('Enter an exact passage from the extracted template');
          return;
        }
        const options = {template_style_focus: focus.value};
        if (draft.template_vision?.reviewed_text) {
          options.reviewed_template_text = draft.template_vision.reviewed_text;
          options.template_reviewed = true;
        }
        return startTemplateRedraft(button, job.id, draft.kind, draftId, options);
      });
      details.append(element('p', 'Copy a short exact passage from the extracted template. It guides style and is not independently verified as a qualification.', 'footnote'), label, button);
    }
  }
  panel.append(details);
}

/**
 * Displays a page transcription and the redraft actions available for its source.
 * @param {HTMLElement} panel Draft review area.
 * @param {object} vision Transcription, page image and previously reviewed pages.
 * @param {object} [job] Saved role that owns the draft.
 * @param {object} [draft] Generated draft with scanned-page coverage.
 * @param {string} [draftId] Stored source draft ID required to start a redraft.
 */
function showTemplateVision(panel, vision, job, draft, draftId) {
  const details = element('details', '', 'answer-draft');
  details.append(element('summary', 'Review scanned template transcription'), element('p',
    `The local model transcribed page ${vision.page} of ${vision.pages} for style guidance. This can invent, omit or misread text. Compare it with the original PDF and verify every draft claim. ${vision.other_pages_not_transcribed} other pages were not transcribed.${vision.uncertain ? ' The transcription has uncertainty.' : ''}`, 'review-label'));
  if (typeof vision.image === 'string' && vision.image.length) {
    const image = document.createElement('img');
    image.className = 'draft-template-image';
    image.alt = `Template page ${vision.page} used for transcription`;
    image.src = `data:image/png;base64,${vision.image}`;
    details.append(image);
  } else {
    details.append(element('p', 'The transcription image is unavailable; open the original PDF to review it.', 'review-label'));
  }
  const prior = Array.isArray(vision.reviewed_pages) ? vision.reviewed_pages : [];
  for (const item of prior) {
    if (Number.isInteger(item.page) && typeof item.text === 'string') {
      details.append(element('h4', `Previously reviewed page ${item.page}`), element('p', item.text, 'footnote'),
        element('p', 'The earlier page image is not retained here; open the original PDF to inspect it again.', 'footnote'));
    }
  }
  const text = document.createElement('textarea');
  text.rows = 8;
  text.setAttribute('aria-label', 'Review and correct scanned template transcription');
  text.value = vision.reviewed_text || vision.text;
  details.append(text);
  panel.append(details);
  if (!job || !draft || !draftId) return;

  const redo = element('button', 'Redraft with reviewed transcription');
  redo.type = 'button';
  redo.addEventListener('click', () => {
    const reviewed = readReviewedTemplateText(text);
    if (!reviewed || !window.confirm('Have you compared and corrected this transcription against the page image? It will be used as style guidance for a new draft.')) return;
    return startTemplateRedraft(redo, job.id, draft.kind, draftId,
      {reviewed_template_text: reviewed, template_reviewed: true});
  });
  details.append(redo);

  const coverage = draft.template_pdf_coverage;
  const empty = coverage?.pages_without_selectable_text;
  const blank = coverage?.structurally_blank_pages;
  if (!Array.isArray(empty) || !Array.isArray(blank)) return;
  const pages = empty.filter(page => Number.isInteger(page) && page >= 1 && page <= 50 && page !== vision.page && !blank.includes(page));
  if (!pages.length) return;
  const label = element('label', 'Transcribe a different scanned page');
  const select = document.createElement('select');
  select.setAttribute('aria-label', 'Scanned template page');
  for (const page of pages) {
    const option = element('option', `Page ${page}`);
    option.value = String(page);
    select.append(option);
  }
  label.append(select);
  const change = element('button', 'Redraft using selected page');
  change.type = 'button';
  change.addEventListener('click', () => startTemplateRedraft(change, job.id, draft.kind, draftId,
    {template_scan_page: Number(select.value)}));
  details.append(element('p', 'Replace the previous scanned text, or keep reviewed pages and add this page. At most three scanned pages are combined; other pages remain untranscribed.', 'footnote'), label, change);
  if (prior.length >= 2) return;

  const keep = element('button', 'Keep reviewed page and add selected page');
  keep.type = 'button';
  keep.addEventListener('click', () => {
    const reviewed = readReviewedTemplateText(text);
    if (!reviewed) return;
    const next = Number(select.value);
    if (prior.some(item => item.page === next)) {
      notify('Choose a scanned page that has not already been retained');
      return;
    }
    if (!window.confirm('Have you compared and corrected this page against the image? The reviewed text will be kept as style guidance.')) return;
    return startTemplateRedraft(keep, job.id, draft.kind, draftId,
      {reviewed_template_text: reviewed, template_reviewed: true, retain_reviewed_pages: true, template_scan_page: next});
  });
  details.append(keep);
}

/**
 * Validates the local transcription limit while preserving the original text.
 * @param {HTMLTextAreaElement} editor Reviewed transcription input.
 * @returns {string|null} Exact review text, or null after reporting invalid input.
 */
function readReviewedTemplateText(editor) {
  const reviewed = editor.value;
  if (reviewed.trim() && new TextEncoder().encode(reviewed).length <= 12000) return reviewed;
  notify('The reviewed transcription must contain at most 12,000 bytes');
  return null;
}

function showLetter(job,draft,contextDigest,draftId){setWorkspaceView('applications');const label=draft.kind==='cv'?'CV':'Cover letter';const panel=document.querySelector('#packet');panel.replaceChildren(element('h3',`${label} draft: ${job.title} · ${job.employer}`),element('p',draft.notice),element('p',draft.template_used?'Uses the saved template text for style guidance; original formatting is not preserved.':'No template was selected.'));const templateCoverageNotice=pdfExtractionCoverageNotice(draft.template_pdf_coverage);if(templateCoverageNotice)panel.append(element('p',`Template: ${templateCoverageNotice} ${draft.template_vision?`${1+(Array.isArray(draft.template_vision.reviewed_pages)?draft.template_vision.reviewed_pages.length:0)} scanned page(s) were included as style guidance.`:'The model used selectable text only.'}`, 'review-label'));if(draft.template_vision)showTemplateVision(panel,draft.template_vision,job,draft,draftId);if(draft.framing?.opening)panel.append(element('p',draft.framing.opening),element('p','Opening based on the job details; review before use.','footnote'));for(const paragraph of draft.paragraphs){panel.append(element('p',paragraph.text,'draft-paragraph-text'),element('p',`Cited qualifications: ${paragraph.facts.map(index=>index).join(', ')}`,'footnote'));}showDocumentEvidence(panel,draft);showTemplateStyleSample(panel,draft.selection,job,draft,draftId);if(draft.framing?.closing)panel.append(element('p',draft.framing.closing));if(draft.kind==='cover_letter'){if(draft.signature?.status==='available'){panel.append(element('p',draft.signature.text),element('p','Signature uses your saved profile name. Check the spelling before use.','footnote'));}else{panel.append(element('p',draft.signature?.status==='invalid'?'Your profile name could not be used. Correct it in Profile or add a signature in the editor.':'Add your name in Profile or include a signature in the editor before using this letter.','review-label'));}}panel.append(element('h4','Qualifications supplied'));draft.facts.forEach((fact,index)=>panel.append(element('p',`${index+1}. ${draftFactText(fact)}`,'draft-source-text')));const editable=document.createElement('textarea');editable.rows=12;editable.setAttribute('aria-label',`Editable ${label} draft`);editable.value=typeof draft.text==='string'?draft.text:[draft.framing?.opening,...draft.paragraphs.map(p=>p.text),draft.framing?.closing].filter(Boolean).join('\n\n');panel.append(element('p',draftSelectionSummary(draft.selection),'footnote'),element('p','Review and edit this text before using it. Export uses a simple layout and does not preserve your template formatting.'),editable);{const selectedFacts=selectedFactsDetails(draft.selection);if(selectedFacts)panel.append(selectedFacts);}panel.append(...letterExportControls(job.id,draft.kind,contextDigest,draftId,editable,label));}

/**
 * Builds export controls for one reviewed draft. A transport retry submits the
 * same request and follows only its admitted task. The editor supplies the
 * reviewed text and stays read-only while that exact request is unresolved.
 * @param {string} job Saved role ID.
 * @param {string} kind CV or cover-letter template kind.
 * @param {string} contextDigest Binding to the inputs used for drafting.
 * @param {string|null} draftId Original generation task when available.
 * @param {HTMLTextAreaElement} editor Reviewed draft text.
 * @param {string} label Displayed document type.
 * @returns {HTMLElement[]} The save button and its scoped status panel.
 */
function letterExportControls(job, kind, contextDigest, draftId, editor, label) {
  const saveLabel = `Save reviewed ${label} as PDF`;
  const save = element('button', saveLabel);
  const status = element('div', '', 'export-status');
  status.setAttribute('role', 'status');
  save.type = 'button';
  let request = null;
  let task = null;
  save.addEventListener('click', async () => {
    save.disabled = true;
    editor.readOnly = true;
    status.replaceChildren(element('p', 'Creating PDF locally…'));
    try {
      if (!task) {
        if (!request) {
          if (pendingLetterExport()) throw new Error('Reload this tab to recover the pending PDF export.');
          const bytes = crypto.getRandomValues(new Uint8Array(16));
          const requestId = Array.from(bytes, byte => byte.toString(16).padStart(2, '0')).join('');
          request = {
            id: job,
            kind,
            text: editor.value,
            context_digest: contextDigest,
            draft_id: draftId || null,
            reviewed: true,
            request_id: requestId,
          };
          ++letterExportRequestRevision;
        }
        const expectedTask = `reviewed-${request.request_id}`;
        sessionStorage.setItem('waypoint-letter-export', JSON.stringify({task: expectedTask, job}));
        const start = () => api('/api/letter/export-start', request);
        const started = await start().catch(error => {
          if (error.httpStatus) throw error;
          return start();
        });
        if (started?.task_id !== expectedTask) throw new Error('Could not confirm the requested PDF export.');
        task = started.task_id;
        request = null;
      }
      const completedTask = task;
      const result = await followLetterExport(completedTask, job);
      task = null;
      showExportedPdf(status, result, completedTask);
      await refreshDocumentLibrary().catch(error => notify(`Saved, but the document list could not refresh: ${error.message}`));
    } catch (error) {
      if (request && error.httpStatus >= 400 && error.httpStatus < 500 && ![408, 429].includes(error.httpStatus)) {
        forgetLetterExport(`reviewed-${request.request_id}`);
        request = null;
      }
      if (error.terminal || error.message === 'Letter export not found') {
        forgetLetterExport(task);
        task = null;
      }
      status.replaceChildren(element('p', error.message, 'review-label'));
    } finally {
      save.disabled = false;
      editor.readOnly = Boolean(request || task);
      save.textContent = request || task ? 'Retry saving PDF' : saveLabel;
    }
  });
  return [save, status];
}
/**
 * Polls the exact reviewed PDF export and clears only its matching session receipt.
 * @param {string} task The task's admission ID.
 * @param {string} [job] Saved role that owns the export.
 * @returns {Promise<object>} The completed PDF and its reviewed-text result.
 * @throws {Error} A transport failure or terminal conversion or publication error.
 */
async function followLetterExport(task, job) {
  let result;
  do {
    await new Promise(resolve => setTimeout(resolve, 1000));
    result = await api('/api/letter/export-status', {task_id: task, ...(job ? {job_id: job} : {})});
  } while (result.status === 'running');
  forgetLetterExport(task);
  if (result.status !== 'complete') {
    const error = new Error(result.error || 'PDF export failed');
    error.terminal = true;
    throw error;
  }
  if (job && result.job_id !== job) {
    const error = new Error('The saved PDF belongs to a different role.');
    error.terminal = true;
    throw error;
  }
  return result;
}
/**
 * Starts and follows the exact saved export text comparison without claiming visual quality.
 * @param {object} result - Saved job, document and optional attempt IDs.
 * @param {HTMLElement} output - Recheck status destination.
 * @returns {Promise<void>} Displays the comparison and archive result or explicit unavailable status.
 */
async function recheckExportText(result,output){output.textContent='Checking saved PDF text…';try{const started=await api('/api/documents/export-text-recheck-start',{job_id:result.job_id,document_id:result.id,...(result.attempt_id?{attempt_id:result.attempt_id}:{})});let check;const deadline=Date.now()+120000;do{if(Date.now()>deadline)throw new Error('The text check is still running; try again later');await new Promise(resolve=>setTimeout(resolve,1000));check=await api('/api/documents/export-text-recheck-status',{task_id:started.task_id});}while(check.status==='running');if(check.status!=='complete')throw new Error(check.error || 'Text recheck failed');const status=check.text_check?.status;output.textContent=(status==='matches'?'Selectable PDF text matched the reviewed draft when checked, after whitespace normalization.':status==='differs'?'Selectable PDF text differs from the reviewed draft.':'Selectable PDF text could not be checked.')+(check.record_saved===true?' The result was saved in the application record.':' The result could not be saved in the application record.')+' Review the visual layout separately.';}catch(error){output.textContent=`Text recheck unavailable: ${error.message}`;}}
/**
 * Reports whether an empty saved attempt list is complete or only partially inspected.
 * @param {object} data - Archive inventory with truncation and unreadable counts.
 * @returns {string} Empty-archive or incomplete-read message.
 */
function emptyAttemptNotice(data){return data.truncated || data.unreadable?'No records were found in the portion checked. Some records may be missing.':'No saved preparation attempts found.';}
/**
 * Appends an explicit selectable-text comparison control for an archived export if its document ID is known.
 * @param {HTMLElement} entry - Attempt record entry.
 * @param {object} job - Saved job identity.
 * @param {object} record - Saved attempt and export document binding.
 * @returns {void} Adds the scoped control and result region when available.
 */
function appendSavedExportRecheck(entry,job,record){if(typeof record.export_document_id!=='string'||!record.export_document_id)return;const button=element('button','Recheck saved PDF text'),output=element('p','','review-label');button.type='button';button.addEventListener('click',async()=>{button.disabled=true;try{await recheckExportText({job_id:job.id,id:record.export_document_id,attempt_id:record.attempt_id},output);}finally{button.disabled=false;}});entry.append(button,output);}
/**
 * Renders the saved PDF and the actions available for its review evidence.
 * @param {HTMLElement} panel Status area for this completed export.
 * @param {object} result PDF identity, text check and application record result.
 * @param {string} [task] Exact export task for retrying publication of its archive.
 */
function showExportedPdf(panel, result, task) {
  panel.replaceChildren(element('p', `${result.name} saved under Documents. Review its layout before attaching.`));
  const textStatus = result.text_check?.status;
  if (textStatus === 'matches') {
    panel.append(element('p', 'Selectable PDF text matched the reviewed draft after whitespace normalization. Review the visual layout.', 'footnote'));
  } else if (textStatus === 'differs') {
    panel.append(element('p', 'Selectable PDF text differs from the reviewed draft. Review the PDF and correct it before attaching.', 'review-label'));
  } else if (result.text_check?.reason_code === 'missing_pdf_tools') {
    panel.append(element('p', 'Selectable PDF text could not be checked. Set up PDF tools in Settings > Local tools and setup, then use Recheck PDF text. Review the PDF manually before attaching.', 'review-label'));
  } else {
    panel.append(element('p', 'Selectable PDF text could not be checked against the reviewed draft. Review it manually before attaching.', 'review-label'));
  }
  if (result.record_saved === true) {
    panel.append(element('p', 'The reviewed text, PDF, and any selected template were saved in the job’s application records.', 'footnote'));
    if (result.draft_provenance_saved === true) {
      panel.append(element('p', 'The original generated draft and its advisory evidence checks were also saved. They do not verify later edits.', 'footnote'));
    } else if (result.draft_provenance_saved === false) {
      panel.append(element('p', 'The generated draft evidence was unavailable and was not added to the application record.', 'review-label'));
    }
    const recheck = element('button', 'Recheck PDF text');
    const recheckResult = element('p', '', 'review-label');
    recheck.type = 'button';
    recheck.addEventListener('click', async () => {
      recheck.disabled = true;
      try {
        await recheckExportText(result, recheckResult);
      } finally {
        recheck.disabled = false;
      }
    });
    panel.append(recheck, recheckResult);
  } else if (result.record_saved === false) {
    const message = element('p', '', 'review-label');
    const reportUnavailable = reason => {
      message.textContent = `The PDF is saved in Documents. The application record could not be completed. ${reason || ''}`.trim();
    };
    reportUnavailable(result.record_error);
    panel.append(message);
    if (/^reviewed-[0-9a-f]{32}$/i.test(task ?? '') && result.job_id) {
      const retry = element('button', 'Retry saving application record');
      retry.type = 'button';
      retry.addEventListener('click', async () => {
        const restoreFocus = document.activeElement === retry;
        const stillCurrent = () => retry.isConnected && panel.contains(retry);
        retry.disabled = true;
        message.textContent = 'Saving the application record…';
        try {
          const current = await followLetterExport(task, result.job_id);
          if (!stillCurrent()) return;
          if (current.id !== result.id) throw new Error('The saved export changed.');
          if (current.record_saved === true) {
            showExportedPdf(panel, current, task);
            if (restoreFocus) panel.querySelector('button')?.focus();
          } else {
            reportUnavailable(current.record_error);
          }
        } catch (error) {
          if (stillCurrent()) reportUnavailable(error.message);
        } finally {
          if (stillCurrent()) {
            retry.disabled = false;
            if (restoreFocus) retry.focus();
          }
        }
      });
      panel.append(retry);
    }
  }
  const doc = {id: result.id, name: result.name, job_id: result.job_id};
  const preview = element('button', 'Preview saved PDF');
  const visual = element('button', 'Review PDF visually');
  preview.type = visual.type = 'button';
  preview.addEventListener('click', () => {
    previewPdf(doc);
    document.querySelector('#pdf-preview').scrollIntoView({behavior: 'smooth', block: 'start'});
  });
  visual.addEventListener('click', () => showDocumentVisual(doc));
  panel.append(preview, visual);
  if (result.kind === 'cv') {
    const ats = element('button', 'Check CV against job');
    ats.type = 'button';
    ats.addEventListener('click', () => showAtsCheck(doc));
    panel.append(ats);
  }
}

/**
 * Reads the exact pending PDF export already known in this browser session.
 * @returns {object|null} The saved task and role, or null without a usable receipt.
 */
function pendingLetterExport() {
  try {
    const pending = JSON.parse(sessionStorage.getItem('waypoint-letter-export') || 'null');
    return typeof pending?.task === 'string' && pending.task ? pending : null;
  } catch (_) {
    sessionStorage.removeItem('waypoint-letter-export');
    return null;
  }
}

/**
 * Clears the saved export receipt only when it belongs to the given task.
 * @param {string|null} task The task ID whose receipt may be cleared.
 */
function forgetLetterExport(task) {
  if (task && pendingLetterExport()?.task === task) sessionStorage.removeItem('waypoint-letter-export');
}

let letterExportRequestRevision = 0;

/**
 * Recovers a known export, or discovers an active export when the tab has no receipt.
 * @param {HTMLElement} panel Dedicated recovery status beside the draft editor.
 * @returns {Promise<boolean>} True when a recovered PDF was displayed.
 */
async function recoverPendingLetterExport(panel) {
  let pending = pendingLetterExport();
  if (!pending) {
    const revision = letterExportRequestRevision;
    const active = await api('/api/letter/export-pending', {});
    if (revision !== letterExportRequestRevision || pendingLetterExport()) return false;
    if (typeof active?.task_id !== 'string' || !active.task_id) return false;
    pending = {task: active.task_id, job: active.job_id};
    sessionStorage.setItem('waypoint-letter-export', JSON.stringify(pending));
  }
  panel.hidden = false;
  panel.replaceChildren(element('p', 'Recovering PDF export…'));
  let result;
  try {
    result = await followLetterExport(pending.task, pending.job);
  } catch (error) {
    if (error.message === 'Letter export not found') forgetLetterExport(pending.task);
    throw error;
  }
  showExportedPdf(panel, result, pending.task);
  await refreshDocumentLibrary().catch(error => notify(`Saved, but the document list could not refresh: ${error.message}`));
  return true;
}

const letterExportRecovery = document.querySelector('#letter-export-recovery');
void recoverPendingLetterExport(letterExportRecovery).catch(error => {
  letterExportRecovery.hidden = false;
  letterExportRecovery.replaceChildren(element('p', `Could not recover PDF export: ${error.message}`, 'review-label'));
});

function showPacket(job, packet){setWorkspaceView('applications');const panel=document.querySelector('#packet');panel.replaceChildren(element('h3',`${job.title} · ${job.employer}`),element('p',`Draft from profile revision ${packet.profile_revision}. Supported passages: ${packet.supported_spans}.`));if(packet.invalidated_at)panel.append(element('p','This draft is stale because a supporting fact changed.'));for(const issue of packet.unsupported)panel.append(element('p',issue));const text=element('pre',packet.body);panel.append(text);}
/** @typedef {{id: string, name: string, size: number}} SavedDocument */
let conversionFollowing=false,conversionAdmission=false,conversionRuntime;
const conversionKey='waypoint-conversion';

/** @param {object|string} value Saved reference or legacy task ID. @returns {object|null} Original conversion identity. */
function conversionReference(value){
 if(typeof value==='string')return /^[0-9a-f]{32}$/.test(value)?{task:value}:null;
 if(typeof value?.task!=='string'||!value.task.trim())return null;
 const stable=value.task.startsWith('pdf-conversion-');
 if(stable&&(!/^pdf-conversion-b-[0-9a-f]{32}$/.test(value.task)||typeof value.source!=='string'||!value.source))return null;
 if(!stable&&!/^[0-9a-f]{32}$/.test(value.task))return null;
 if(value.sha256!==undefined&&(typeof value.sha256!=='string'||!/^[0-9a-f]{64}$/.test(value.sha256)))return null;
 return {task:value.task,...(typeof value.source==='string'&&value.source?{source:value.source}:{}),...(value.sha256===undefined?{}:{sha256:value.sha256})};
}
/** @returns {object|null} Original receipt with runtime fallback when tab storage is unavailable. */
function pendingConversion(){
 if(conversionRuntime!==undefined)return conversionRuntime;
 try{
  const raw=sessionStorage.getItem(conversionKey);if(!raw)return null;
  try{return conversionReference(JSON.parse(raw))||conversionReference(raw);}catch(_){return conversionReference(raw);}
 }catch(_){return null;}
}
/** @param {object} a Original receipt. @param {object} b Current receipt. @returns {boolean} Exact task/source match. */
function sameConversion(a,b){return Boolean(a&&b&&a.task===b.task&&a.source===b.source);}
/** @param {object} receipt Original request. @returns {void} Keeps the small receipt before admission. */
function rememberConversion(receipt){
 conversionRuntime=receipt;try{sessionStorage.setItem(conversionKey,JSON.stringify(receipt));}catch(_){}
}
/** @param {object} receipt Original request. @returns {void} Retires only the matching pointer. */
function clearConversion(receipt){
 if(!sameConversion(receipt,pendingConversion()))return;
 conversionRuntime=null;
 try{sessionStorage.removeItem(conversionKey);}catch(_){}
}
/** @param {object} receipt Original reference. @returns {object} Scoped status request, or legacy task-only request. */
function conversionScope(receipt){return {task_id:receipt.task,...(receipt.task.startsWith('pdf-conversion-')?{source_document_id:receipt.source}:{})};}
/** @param {object} receipt Original reference. @param {object} reply Admission or status. @returns {void} Refuses changed source evidence. */
function checkConversionScope(receipt,reply){
 if(!receipt.task.startsWith('pdf-conversion-'))return;
 if(reply?.task_id!==receipt.task||reply.source_document_id!==receipt.source||!/^[0-9a-f]{64}$/.test(reply.source_sha256||'')
  ||receipt.sha256!==undefined&&receipt.sha256!==reply.source_sha256)throw new Error('Conversion reply did not match the original source document');
}
/** @param {object} receipt Original reference. @param {object} reply Status result. @returns {void} Validates the complete PDF receipt. */
function validateConversion(receipt,reply){
 checkConversionScope(receipt,reply);
 if(!['running','failed','complete'].includes(reply?.status))throw new Error('Conversion status is incomplete');
 if(reply.status==='complete'&&(typeof reply.id!=='string'||!reply.id||typeof reply.name!=='string'||!reply.name.toLowerCase().endsWith('.pdf')
  ||receipt.task.startsWith('pdf-conversion-')&&(!/^[0-9a-f]{32}$/.test(reply.id)||reply.id===receipt.source||!/^[0-9a-f]{64}$/.test(reply.pdf_sha256||''))
  ||!['matches','differs','unavailable','not_checked'].includes(reply.text_check?.status)))throw new Error('Converted PDF receipt is incomplete');
}
/** @param {object} receipt Original reference. @param {object} reply Checked response. @returns {void} Learns the admitted source digest. */
function rememberConversionSource(receipt,reply){
 if(receipt.task.startsWith('pdf-conversion-')&&receipt.sha256===undefined){
  receipt.sha256=reply.source_sha256;rememberConversion(receipt);
 }
}
/**
 * Synchronizes the resume conversion button with retained and in-flight conversion state.
 * @returns {void} Changes visibility and enabled state of the resume control.
 */
function updateConversionControl(){
 const button=document.querySelector('#resume-conversion');button.hidden=!pendingConversion();button.disabled=conversionFollowing||conversionAdmission;
}
/**
 * Displays the current conversion status in its live status region.
 * @param {string} text - Conversion progress or outcome notice.
 * @returns {void} Creates or replaces the status content.
 */
function conversionProgress(text){
 let report=document.querySelector('#conversion-result');
 if(!report){report=element('div');report.id='conversion-result';document.querySelector('#resume-conversion').after(report);}
 const status=element('p',text,'footnote');status.setAttribute('role','status');status.setAttribute('aria-atomic','true');
 report.replaceChildren(status);
}
/** @param {object} result Verified saved PDF and its text check. @returns {Promise<void>} Refreshes the library and offers preview. */
async function showConvertedPdf(result){
  await refreshDocumentLibrary().catch(error=>notify(`Saved, but the document list could not refresh: ${error.message}`));
  const check=result.text_check?.status,docx=result.text_check?.scope==='docx_extract',source=docx?'extracted DOCX text':'source text';
  const detail=check==='matches'?` Selectable PDF text matches the ${source} after whitespace normalization.`:check==='differs'?` Selectable PDF text differs from the ${source}; inspect it carefully.`:check==='unavailable'?' Selectable text could not be compared; inspect it carefully.':' Selectable text was not compared.';
  const coverageNotice=pdfExtractionCoverageNotice(result.text_check?.pdf_coverage);
  const summary=`${result.name} saved.${detail}${result.text_check?.reason_code==='missing_pdf_tools'?' Set up PDF tools in Settings > Local tools and setup, or check the configured Python override, then convert again to check its text.':''} Review its layout before use.${docx?' DOCX extraction can miss content; inspect both documents.':''}${coverageNotice?` ${coverageNotice}`:''}${result.text_check?.accepted_revision_view===true?' The PDF uses a temporary accepted view of removed revisions; the original DOCX keeps its revision history.':''}`;
  let report=document.querySelector('#conversion-result');
  if(!report){report=element('div');report.id='conversion-result';document.querySelector('#resume-conversion').after(report);}
  const preview=element('button','Preview converted PDF');preview.type='button';preview.addEventListener('click',()=>previewPdf({id:result.id,name:result.name}));
  report.replaceChildren(element('p',summary,'review-label'),preview);notify('PDF conversion completed.');
}
/** Collects only an admitted conversion, including durable results after restart.
 * @param {object} receipt Original task and source.
 * @returns {Promise<void>} Shows a verified PDF or returns control with the pointer intact.
 */
async function followConversion(receipt){
 if(conversionFollowing||!sameConversion(receipt,pendingConversion()))return;
 conversionFollowing=true;updateConversionControl();
 const owns=()=>sameConversion(receipt,pendingConversion());
 try{
  conversionProgress('Converting the original document locally…');
  const deadline=performance.now()+240000;
  for(let reads=0;reads<240&&performance.now()<deadline;reads++){
   if(!owns())return;
   await new Promise(resolve=>setTimeout(resolve,1000));
   if(!owns())return;
   const result=await api('/api/documents/convert-pdf-status',conversionScope(receipt));
   if(!owns())return;
   validateConversion(receipt,result);rememberConversionSource(receipt,result);
   if(result.status==='running')continue;
   clearConversion(receipt);
   if(result.status!=='complete')throw new Error(result.error||'Conversion failed');
   await showConvertedPdf(result);return;
  }
  if(owns())conversionProgress('Conversion is still running. Use Resume pending PDF conversion to retrieve the original result.');
 }finally{conversionFollowing=false;updateConversionControl();}
}
/** @param {Error} error Failed request. @param {object} [receipt] Original task. @returns {void} Retains recoverable work and explains the retry. */
function conversionError(error,receipt){
 if(receipt&&error.httpStatus===400&&error.message==='Conversion not found')clearConversion(receipt);
 updateConversionControl();
 const pending=pendingConversion();
 const message=`${error.message}${pending?' · Resume the pending conversion to retry.':' · Check Documents for any previously saved PDF before starting again.'}`;
 conversionProgress(message);notify(message);
}

/** Starts conversion of the selected saved document with a preallocated receipt.
 * @param {SavedDocument} doc Original document.
 * @param {HTMLButtonElement} button Control to disable while collecting.
 * @returns {Promise<void>} Checks only the original result after uncertain admission.
 */
async function startDocumentConversion(doc,button){
 if(pendingConversion()){notify('Resume the pending PDF conversion first.');return;}
 if(conversionAdmission||conversionFollowing){notify('Checking the current PDF conversion. Try again in a moment.');return;}
 conversionAdmission=true;button.disabled=true;
 let receipt,admissionError;
 try{
  const requestId=newDraftRequestId();
  receipt={task:'pdf-conversion-'+requestId,source:doc.id};rememberConversion(receipt);updateConversionControl();
  notify(/\.md$/i.test(doc.name)?'Converting Markdown as plain text; this can take up to 60 seconds':'Converting locally; this can take up to 60 seconds');
  try{
   const started=await api('/api/documents/convert-pdf-start',{id:doc.id,request_id:requestId});
   if(!sameConversion(receipt,pendingConversion()))return;
   checkConversionScope(receipt,started);rememberConversionSource(receipt,started);
  }catch(error){admissionError=error;}
  await followConversion(receipt);
 }catch(error){
  if(receipt&&error.httpStatus===400&&error.message==='Conversion not found'){
   clearConversion(receipt);conversionError(admissionError||error);
  }else conversionError(error,receipt);
 }finally{button.disabled=false;conversionAdmission=false;updateConversionControl();}
}

/** Discovers pending work only if this tab has no original receipt.
 * @returns {Promise<void>} Presents an explicit resume control without starting or saving another PDF.
 */
async function recoverPendingConversion(){
 if(conversionAdmission||conversionFollowing)return;
 conversionAdmission=true;
 try{
  if(pendingConversion()){updateConversionControl();return;}
  const active=await api('/api/documents/convert-pdf-pending',{});
  if(active?.active===true){
   const receipt=conversionReference({task:active.task_id,source:active.source_document_id,sha256:active.source_sha256});
   if(!receipt||receipt.task.startsWith('pdf-conversion-')&&!receipt.sha256)throw new Error('Pending conversion receipt is incomplete');
   if(!pendingConversion())rememberConversion(receipt);
  }else if(active?.active!==false)throw new Error('Pending conversion status is incomplete');
 }finally{conversionAdmission=false;updateConversionControl();}
}

document.querySelector('#resume-conversion').addEventListener('click',()=>{
 const receipt=pendingConversion();if(receipt)followConversion(receipt).catch(error=>conversionError(error,receipt));
});
const documentReadKey='waypoint-document-reads';
const documentReadPrefixes={extract:'document-extract-',preview:'pdf-preview-'};
let documentReadRuntime;
const documentReadsFollowing=new Set();

/** @param {object} value Saved read reference. @returns {object|null} Exact normalized read identity. */
function documentReadReference(value){
 if(!['extract','preview'].includes(value?.kind))return null;
 const prefix=documentReadPrefixes[value.kind];
 if(!prefix||typeof value.task!=='string'||!value.task.startsWith(prefix)||!/^b-[0-9a-f]{32}$/.test(value.task.slice(prefix.length))
  ||typeof value.document!=='string'||!value.document||typeof value.name!=='string'||!value.name)return null;
 if(value.kind==='extract'&&!['normal','layout'].includes(value.detail)||value.kind==='preview'&&(!Number.isSafeInteger(value.detail)||value.detail<0||value.detail>=50))return null;
 if(value.sha256!==undefined&&(typeof value.sha256!=='string'||!/^[0-9a-f]{64}$/.test(value.sha256)))return null;
 return {kind:value.kind,task:value.task,document:value.document,name:value.name,detail:value.detail,...(value.sha256===undefined?{}:{sha256:value.sha256})};
}
/** @returns {object[]} Bounded tab references with an in-memory fallback. */
function pendingDocumentReads(){
 if(documentReadRuntime!==undefined)return documentReadRuntime;
 let values;
 try{values=JSON.parse(sessionStorage.getItem(documentReadKey)||'[]');}catch(_){}
 documentReadRuntime=Array.isArray(values)?values.map(documentReadReference).filter(Boolean).slice(0,8):[];
 return documentReadRuntime;
}
/**
 * Best-effort persists pending document read receipts for this session.
 * @returns {void} Stores current read state or removes an empty receipt collection.
 */
function persistDocumentReads(){
 try{
  if(pendingDocumentReads().length)sessionStorage.setItem(documentReadKey,JSON.stringify(documentReadRuntime));
  else sessionStorage.removeItem(documentReadKey);
 }catch(_){}
}
/** @param {object} receipt Original read. @returns {boolean} Whether the exact reference remains retained. */
function ownsDocumentRead(receipt){return pendingDocumentReads().some(value=>value.task===receipt.task&&value.kind===receipt.kind&&value.document===receipt.document&&value.detail===receipt.detail);}
/** @param {string} kind Preview or extraction. @param {object} doc Saved source. @param {string|number} detail Mode or page.
 * @returns {{receipt:object,newlyReserved:boolean}} Exact pending read, or a fresh reference reserved before POST.
 */
function reserveDocumentRead(kind,doc,detail){
 const existing=pendingDocumentReads().find(value=>value.kind===kind&&value.document===doc.id&&value.detail===detail);
 if(existing)return {receipt:existing,newlyReserved:false};
 if(pendingDocumentReads().filter(value=>value.kind===kind).length>=4)throw new Error('Resume pending original document reads before starting another');
 const receipt=documentReadReference({kind,task:documentReadPrefixes[kind]+newDraftRequestId(),document:doc.id,name:doc.name,detail});
 if(!receipt)throw new Error('Invalid original document read');
 pendingDocumentReads().push(receipt);persistDocumentReads();return {receipt,newlyReserved:true};
}
/** @param {object} receipt Original read. @returns {void} Clears only its exact retained identity. */
function clearDocumentRead(receipt){
 if(!ownsDocumentRead(receipt))return;
 documentReadRuntime=pendingDocumentReads().filter(value=>value.task!==receipt.task);persistDocumentReads();
}
/** @param {object} receipt Original read. @returns {object} Exact scoped status body. */
function documentReadScope(receipt){
 return {task_id:receipt.task,document_id:receipt.document,...(receipt.kind==='extract'?{mode:receipt.detail}:{page:receipt.detail})};
}
/** @param {object} receipt Original reference. @param {object} reply Admission or status. @returns {void} Checks source and operation identity. */
function checkDocumentReadScope(receipt,reply){
 if(reply?.task_id!==receipt.task||reply.document_id!==receipt.document||!/^[0-9a-f]{64}$/.test(reply.source_sha256||'')
  ||receipt.sha256!==undefined&&receipt.sha256!==reply.source_sha256
  ||(receipt.kind==='extract'?(reply.mode!==receipt.detail||typeof reply.name!=='string'||!reply.name||reply.name!==receipt.name):reply.page_index!==receipt.detail))
  throw new Error('Document read reply did not match the original document and selection');
}
/** @param {object} receipt Original reference. @param {object} reply Checked reply. @returns {void} Remembers the original source digest. */
function rememberDocumentReadSource(receipt,reply){
 if(receipt.sha256===undefined&&ownsDocumentRead(receipt)){receipt.sha256=reply.source_sha256;persistDocumentReads();}
}
/** @param {object|null} coverage PDF extraction counts. @returns {boolean} Valid bounded page accounting. */
function validDocumentReadCoverage(coverage){
 if(!coverage||!Number.isSafeInteger(coverage.pages)||coverage.pages<1||coverage.pages>50||!Array.isArray(coverage.pages_without_selectable_text))return false;
 return ['pages_without_selectable_text','structurally_blank_pages','pages_with_images_and_text','pages_with_unknown_image_inventory','pages_with_form_fields']
  .every(key=>coverage[key]===undefined||Array.isArray(coverage[key])&&coverage[key].length<=coverage.pages&&coverage[key].every((page,index,values)=>Number.isSafeInteger(page)&&page>=1&&page<=coverage.pages&&(index===0||page>values[index-1])));
}
/** @param {object} receipt Original read. @param {object} reply Status reply. @returns {void} Checks result shape before rendering or retiring. */
function validateDocumentRead(receipt,reply){
 checkDocumentReadScope(receipt,reply);
 if(!['running','complete','failed'].includes(reply?.status))throw new Error('Document read status is incomplete');
 if(reply.status!=='complete')return;
 if(receipt.kind==='extract'){
  if(typeof reply.text!=='string'||new TextEncoder().encode(reply.text).length>200000
   ||receipt.name.toLowerCase().endsWith('.pdf')&&!validDocumentReadCoverage(reply.coverage)
   ||reply.coverage!==null&&reply.coverage!==undefined&&!validDocumentReadCoverage(reply.coverage))throw new Error('Document extraction result is incomplete');
 }else{
  const page=reply.page;
  if(page?.page!==receipt.detail||!Number.isSafeInteger(page.pages)||page.pages<=page.page||page.pages>50
   ||typeof page.image!=='string'||page.image.length>4*1024*1024||page.image.length%4!==0||!/^iVBORw0KGgo[A-Za-z0-9+/]*={0,2}$/.test(page.image))throw new Error('PDF preview result is incomplete or describes a different page');
 }
}
/** @param {object} receipt Original read. @returns {Promise<void>} Checks the original admission acknowledgement. */
async function admitDocumentRead(receipt){
 const route=receipt.kind==='extract'?'/api/documents/extract-start':'/api/documents/preview-start';
 const started=await api(route,{id:receipt.document,request_id:receipt.task.slice(documentReadPrefixes[receipt.kind].length),...(receipt.kind==='extract'?{mode:receipt.detail}:{page:receipt.detail})});
 checkDocumentReadScope(receipt,started);rememberDocumentReadSource(receipt,started);
}
/** @param {object} receipt Original read. @returns {Promise<object>} Reads status for the matching document and selection. */
function documentReadStatus(receipt){
 const route=receipt.kind==='extract'?'/api/documents/extract-status':'/api/documents/preview-status';
 return api(route,documentReadScope(receipt));
}
/**
 * Collect a local document result, allowing two consecutive transport retries.
 * @param {() => Promise<object>} readStatus Reads the same admitted task.
 * @param {{visible?:Function,onReply?:Function}} [options] Current owner and reply qualification.
 * @returns {Promise<object|null>} First terminal response, or null on deadline or detached view.
 */
async function followDocumentRead(readStatus,{visible=()=>true,onReply=()=>{}}={}) {
  let failures=0;
  const deadline=performance.now()+240000;
  for(let reads=0;reads<240&&performance.now()<deadline;reads++){
    if(!visible())return null;
    await new Promise(resolve=>setTimeout(resolve,500));
    if(!visible())return null;
    let result;
    try{
      result=await readStatus();failures=0;
    }catch(error){
      if(error.httpStatus||++failures>2)throw error;
      continue;
    }
    if(!visible())return null;
    onReply(result);
    if(result.status!=='running')return result;
  }
  return null;
}
let pdfPreviewBusy=false,documentReviewGeneration=0;
const DOCUMENTS_PER_PAGE = 50;
let documentPage = 0;
let documentLibraryInitialized = false;
let documentLibrarySequence = 0, documentLibraryTemplates = null;
let documentExtractionIssued = 0;
let documentExtractionView = null;
/**
 * Advances the document-review generation and clears a busy prior preview.
 * @returns {number} New generation used to reject superseded document responses.
 */
function beginDocumentReview(){documentReviewGeneration++;if(pdfPreviewBusy)document.querySelector('#pdf-preview').replaceChildren();return documentReviewGeneration;}
/** Opens the saved document's exact extracted text and preserves the accepted newer view.
 * @param {object} doc Saved document. @param {HTMLButtonElement} button Explicit read control.
 * @param {{mode?:string,jobId?:string}} [options] Extraction mode and selected role.
 * @returns {Promise<void>} Renders qualified text or leaves the original receipt for explicit retry.
 */
async function reviewDocumentText(doc,button,{mode='normal',jobId}={}){
 const request=++documentExtractionIssued,previousGeneration=documentReviewGeneration;
 let generation,receipt,admissionError,following=false;
 setWorkspaceView('documents');
 const panel=document.querySelector('#document-preview');
 button.disabled=true;
 const mayOwn=()=> (documentReviewGeneration===previousGeneration||documentReviewGeneration===documentExtractionView?.generation)
  &&request>(documentExtractionView?.request??0);
 const visible=()=>generation===undefined?mayOwn():generation===documentReviewGeneration;
 const showProgress=()=>{
  if(generation!==undefined||!mayOwn())return;
  generation=beginDocumentReview();documentExtractionView={request,generation};bindDocumentReview(doc.id);
  panel.replaceChildren(element('h3',`Review text: ${doc.name}`),element('p','Extracting text locally…'));
  if(!document.querySelector('#documents-section').hidden)panel.scrollIntoView({block:'start'});
 };
 const retry=(message)=>{
  const notice=element('p',message,'review-label');notice.setAttribute('role','status');
  panel.replaceChildren(notice);
  if(receipt&&ownsDocumentRead(receipt)){
   const button=element('button','Retry original extraction');button.type='button';
   button.addEventListener('click',()=>reviewDocumentText(doc,button,{mode,jobId}));panel.append(button);
  }
 };
 try{
  const reserved=reserveDocumentRead('extract',doc,mode);receipt=reserved.receipt;
  if(documentReadsFollowing.has(receipt.task)){notify('The original extraction is already being collected');return;}
  documentReadsFollowing.add(receipt.task);following=true;
  if(reserved.newlyReserved){
   try{await admitDocumentRead(receipt);showProgress();}
   catch(error){
    if(error.httpStatus){clearDocumentRead(receipt);throw error;}
    admissionError=error;
   }
  }else showProgress();
  const result=await followDocumentRead(()=>documentReadStatus(receipt),{visible:()=>visible()&&ownsDocumentRead(receipt),onReply:reply=>{
   validateDocumentRead(receipt,reply);rememberDocumentReadSource(receipt,reply);showProgress();
  }});
  if(!visible()||!ownsDocumentRead(receipt))return;
  if(!result){showProgress();if(generation===documentReviewGeneration)retry('Extraction is still running. Retry the original extraction.');return;}
  clearDocumentRead(receipt);
  if(result.status!=='complete')throw new Error(result.error||'Document extraction failed');
  showDocument({id:doc.id,name:receipt.name,text:result.text,coverage:result.coverage,job_id:jobId},false);
  documentExtractionView.generation=documentReviewGeneration;
 }catch(error){
  if(receipt&&error.httpStatus===400&&error.message==='Extraction task not found'){clearDocumentRead(receipt);error=admissionError||error;}
  if(generation===documentReviewGeneration)retry(error.message);
  else if(generation===undefined&&request===documentExtractionIssued)notify(error.message);
 }finally{if(following)documentReadsFollowing.delete(receipt.task);button.disabled=false;}
}

/**
 * Opens document review scoped to the selected saved document.
 * @param {object} doc - Saved document identity.
 * @returns {HTMLElement} Current document-review task region.
 */
function openDocumentEvidencePanel(doc) {
  beginDocumentReview();
  bindDocumentReview(doc.id);
  setWorkspaceView('documents', 'push');
  return document.querySelector('#document-review-task');
}

/**
 * Render one saved PDF page in the current document panel.
 * @param {{id: string, name: string}} doc Saved document identity and filename.
 * @param {number} [page=0] Zero-based page index.
 * @returns {Promise<void>} Settles after the page or a failure is ready.
 */
async function previewPdf(doc, page = 0) {
  setWorkspaceView('documents');
  if (pdfPreviewBusy) {
    notify('A PDF preview is already running');
    return;
  }
  const generation = beginDocumentReview();
  pdfPreviewBusy = true;
  bindDocumentReview(doc.id);
  const panel = document.querySelector('#pdf-preview');
  const heading = element('h3', `PDF preview: ${doc.name}`);
  panel.replaceChildren(heading, element('p', 'Rendering locally…'));
  let receipt,admissionError;
  const visible=()=>generation===documentReviewGeneration;
  const retry=message=>{
    const notice=element('p',message,'review-label');notice.setAttribute('role','status');
    panel.replaceChildren(heading,notice);
    if(receipt&&ownsDocumentRead(receipt)){
      const button=element('button','Retry original PDF page');button.type='button';
      button.addEventListener('click',()=>previewPdf(doc,page));panel.append(button);
    }
  };
  try {
    const reserved=reserveDocumentRead('preview',doc,page);receipt=reserved.receipt;
    if(reserved.newlyReserved){
      try{await admitDocumentRead(receipt);}
      catch(error){if(error.httpStatus){clearDocumentRead(receipt);throw error;}admissionError=error;}
    }
    const result=await followDocumentRead(()=>documentReadStatus(receipt),{visible:()=>visible()&&ownsDocumentRead(receipt),onReply:reply=>{
      validateDocumentRead(receipt,reply);rememberDocumentReadSource(receipt,reply);
    }});
    if(!visible()||!ownsDocumentRead(receipt))return;
    if(!result){retry('PDF preview is still running. Retry the original page.');return;}
    clearDocumentRead(receipt);
    if(result.status!=='complete')throw new Error(result.error||'PDF preview failed');
    const view = result.page;
    const pageNumber = view.page + 1;
    panel.replaceChildren(heading, element('p', `Page ${pageNumber} of ${view.pages}. Check every page, including text, spacing and clipping.`));
    const image = document.createElement('img');
    image.alt = `Page ${pageNumber} of ${doc.name}`;
    image.src = `data:image/png;base64,${view.image}`;
    const frame = element('div', '', 'pdf-page-frame');
    frame.append(image);
    panel.append(frame);
    const controls = element('div', '', 'pdf-controls');
    for (const [label, index] of [['Previous page', view.page - 1], ['Next page', view.page + 1]]) {
      const button = element('button', label);
      button.type = 'button';
      button.disabled = index < 0 || index >= view.pages;
      button.addEventListener('click', () => previewPdf(doc, index));
      controls.append(button);
    }
    const regionLabel = element('label', 'Transcription area');
    const regionSelect = document.createElement('select');
    regionSelect.setAttribute('aria-label', 'Transcription area');
    for (const [value, label] of [['full', 'Full page'], ['top', 'Top half'], ['bottom', 'Bottom half'], ['left', 'Left half'], ['right', 'Right half']]) {
      const option = element('option', label);
      option.value = value;
      regionSelect.append(option);
    }
    regionLabel.append(regionSelect);
    controls.append(regionLabel);
    const transcribe = element('button', 'Transcribe selected area locally');
    transcribe.type = 'button';
    transcribe.addEventListener('click', () => transcribePdfPage(doc, view.page, panel, generation, transcribe, regionSelect.value));
    const close = element('button', 'Close preview');
    close.type = 'button';
    close.addEventListener('click', () => {
      beginDocumentReview();
      panel.replaceChildren();
    });
    controls.append(transcribe, close);
    panel.append(controls, element('p', 'Opposite halves overlap. Review both areas to cover the page; each transcription can miss or misread text.', 'footnote'));
    panel.scrollIntoView({ behavior: 'instant', block: 'start' });
  } catch(error){
    if(receipt&&error.httpStatus===400&&error.message==='PDF preview not found'){clearDocumentRead(receipt);error=admissionError||error;}
    if(visible())retry(error.message);
  } finally {
    pdfPreviewBusy = false;
  }
}
/**
 * Transcribes or reconnects to the exact saved PDF page and selected area.
 * @param {object} doc Saved PDF metadata.
 * @param {number} page Zero-based original page.
 * @param {HTMLElement} panel Current preview panel.
 * @param {number} generation Original preview generation.
 * @param {HTMLButtonElement} button Explicit transcription control.
 * @param {string} region Exact normalized area.
 * @returns {Promise<void>} Displays verified receipt-bound advisory text and image.
 */
async function transcribePdfPage(doc,page,panel,generation,button,region='full'){
 if(button.disabled)return;
 button.disabled=true;
 const visible=()=>generation===documentReviewGeneration&&panel.isConnected!==false;
 let pending=null,progress=null;
 try{
  if(!Number.isSafeInteger(page)||page<0||page>=pdfTranscriptionPageLimit||!pdfTranscriptionRegions.includes(region))throw new Error('Invalid PDF page or area');
  panel.querySelector?.('.pdf-transcription-status')?.remove();
  progress=element('p','Checking the original page transcription…','pdf-transcription-status');
  progress.setAttribute('role','status');progress.setAttribute('aria-atomic','true');panel.append(progress);
  pending=currentPdfTranscription();
  if(!pending){
   const active=await api('/api/documents/transcribe-pending',{});
   if(!visible())return;
   if(typeof active?.active!=='boolean')throw new Error('The pending page transcription is incomplete');
   if(active.active){
    pending=pdfTranscriptionReference({task:active.task_id,doc:active.document,page:active.page,region:active.region});
    if(!pending||pending.task.startsWith('pdf-transcribe-')&&active.document_id!==pending.doc)throw new Error('The pending page transcription is incomplete');
   }
  }
  if(pending&&(pending.doc!==doc.id||pending.page!==page||pending.region!==region))throw new Error('Another page transcription is pending; open its original document, page and area to resume');
  if(!pending){
   const requestId=newDraftRequestId();pending={task:'pdf-transcribe-'+requestId,doc:doc.id,page,region};
   rememberPdfTranscription(pending);
   try{await api('/api/documents/transcribe-start',{id:doc.id,page,region,request_id:requestId});}
   catch(error){
    if(error.httpStatus>=400&&error.httpStatus<500&&error.httpStatus!==408){clearPdfTranscription(pending);throw error;}
   }
  }else if(!currentPdfTranscription())rememberPdfTranscription(pending);
  const owns=()=>visible()&&samePdfTranscription(pending,currentPdfTranscription());
  progress.textContent='Transcribing this page locally; check every word against the image.';
  const deadline=performance.now()+240000;
  let response;
  for(let count=0;count<240;count++){
   const remaining=deadline-performance.now();if(remaining<=0)break;
   if(!owns())return;
   await new Promise(resolve=>setTimeout(resolve,Math.min(1500,remaining)));
   if(!owns())return;
   if(performance.now()>=deadline)break;
   const body={task_id:pending.task,...(pending.task.startsWith('pdf-transcribe-')?{document_id:pending.doc,page:pending.page,region:pending.region}:{})};
   try{response=await api('/api/documents/transcribe-status',body);}
   catch(error){if(owns()&&error.httpStatus===400&&error.message==='PDF transcription not found')clearPdfTranscription(pending);throw error;}
   if(!owns())return;
   validatePdfTranscription(pending,response);
   if(response.status!=='running')break;
  }
  if(!owns())return;
  if(!response||response.status==='running')throw new Error('Page transcription is still running; retry the original document, page and area');
  clearPdfTranscription(pending);
  if(response.status!=='complete')throw new Error(response.error||'Page transcription failed');
  progress.remove?.();
  renderPageTranscription(panel,response.result,visible);
 }catch(error){if(visible()){if(progress)progress.textContent=`${error.message}. Review the page manually.`;else notify(error.message);}}
 finally{button.disabled=false;}
}

const pdfTranscriptionKey='waypoint-pdf-transcribe';
const pdfTranscriptionRegions=['full','top','bottom','left','right'];
const pdfTranscriptionPageLimit=50;
let pdfTranscriptionRuntime=null;

/** @param {object} value Stored page receipt. @returns {object|null} Exact normalized page identity. */
function pdfTranscriptionReference(value){
 if(typeof value?.task!=='string'||!value.task.trim()||typeof value.doc!=='string'||!value.doc||!Number.isSafeInteger(value.page)||value.page<0||value.page>=pdfTranscriptionPageLimit)return null;
 if(value.task.startsWith('pdf-transcribe-')&&(!/^pdf-transcribe-b-[0-9a-f]{32}$/.test(value.task)||typeof value.region!=='string'))return null;
 const region=value.region??'full';if(!pdfTranscriptionRegions.includes(region))return null;
 return {task:value.task,doc:value.doc,page:value.page,region};
}
/** @returns {object|null} Original retained page reference, including runtime fallback. */
function currentPdfTranscription(){
 try{return pdfTranscriptionReference(JSON.parse(sessionStorage.getItem(pdfTranscriptionKey)||'null'))||pdfTranscriptionRuntime;}
 catch(_){return pdfTranscriptionRuntime;}
}
/** @param {object} a Original receipt. @param {object} b Current receipt. @returns {boolean} Exact page and region match. */
function samePdfTranscription(a,b){return Boolean(a&&b&&a.task===b.task&&a.doc===b.doc&&a.page===b.page&&a.region===b.region);}
/** @param {object} receipt Original page request. @returns {void} Saves the small reference before admission. */
function rememberPdfTranscription(receipt){
 pdfTranscriptionRuntime=receipt;try{sessionStorage.setItem(pdfTranscriptionKey,JSON.stringify(receipt));}catch(_){}
}
/** @param {object} receipt Original request. @returns {void} Clears only its matching pointer. */
function clearPdfTranscription(receipt){
 if(samePdfTranscription(pdfTranscriptionRuntime,receipt))pdfTranscriptionRuntime=null;
 try{if(samePdfTranscription(pdfTranscriptionReference(JSON.parse(sessionStorage.getItem(pdfTranscriptionKey)||'null')),receipt))sessionStorage.removeItem(pdfTranscriptionKey);}catch(_){}
}
/** @param {object} receipt Original page and region. @param {object} response Status reply. @returns {void} Refuses mismatched or incomplete image/text results. */
function validatePdfTranscription(receipt,response){
 const stable=receipt.task.startsWith('pdf-transcribe-');
 if(stable&&(response?.task_id!==receipt.task||response.document_id!==receipt.doc||response.page!==receipt.page||response.region!==receipt.region))throw new Error('Page transcription reply did not match the original document, page and area');
 if(!['running','complete','failed'].includes(response?.status))throw new Error('Page transcription status is incomplete');
 if(response.status!=='complete')return;
 const result=response.result;
 if(result?.page!==receipt.page||result.region!==receipt.region||!Number.isSafeInteger(result.pages)||result.pages<=result.page||result.pages>pdfTranscriptionPageLimit
  ||typeof result.text!=='string'||!result.text.trim()||new TextEncoder().encode(result.text).length>12000||typeof result.uncertain!=='boolean'
  ||typeof result.image!=='string'||!result.image.length||result.image.length>4*1024*1024
  ||stable&&(!/^iVBORw0KGgo[A-Za-z0-9+/]*={0,2}$/.test(result.image)||result.image.length%4!==0||!/^[0-9a-f]{64}$/.test(result.document_sha256||'')))throw new Error('Page transcription result is incomplete or describes a different area');
}

/** @param {HTMLElement} panel Preview destination. @param {object} result Verified page receipt content. @param {Function} visible Current preview predicate. @returns {void} Renders advisory text beside the exact image. */
function renderPageTranscription(panel,result,visible){
 const section=element('section','','answer-draft pdf-transcription');
 const area=({top:'top half',bottom:'bottom half',left:'left half',right:'right half'})[result.region]||'full page';
 section.append(element('h4',`AI transcription · page ${result.page+1} of ${result.pages} · ${area}`),element('p',`This is unverified model output and may invent, omit or misread content. Compare every word with this exact page image before using it.${result.uncertain?' The transcription has uncertainty.':''}`,'review-label'));
 const image=document.createElement('img');image.alt=`Page ${result.page+1} ${area} used for transcription`;image.src=`data:image/png;base64,${result.image}`;
 const text=document.createElement('textarea');text.value=result.text;text.readOnly=true;text.rows=10;text.setAttribute('aria-label','Unverified AI page transcription');
 const use=element('button','Use selected text as a qualification');use.type='button';
 use.addEventListener('click',()=>{
  if(!visible()||section.isConnected===false)return;
  const selected=text.value.slice(text.selectionStart,text.selectionEnd).trim();
  if(!selected){notify('Select and verify text against the image first');return;}
  if(new TextEncoder().encode(selected).length>4000){notify('Selection exceeds the qualification limit');return;}
  document.querySelector('#fact-form input').value=selected;setWorkspaceView('profile');document.querySelector('#fact-form input').focus();notify('Check the qualification and add it explicitly');
 });
 section.append(image,text,use);panel.append(section);
}

const documentVisualKey='waypoint-document-visual';
let documentVisualRuntime=null;

/** @param {object} value Saved review receipt. @returns {object|null} Original document/job and optional learned evidence digests. */
function documentVisualReference(value){
 if(typeof value?.task!=='string'||!value.task.trim()||typeof value.doc!=='string'||!value.doc||typeof value.job!=='string'||!value.job)return null;
 if(value.task.startsWith('document-visual-')&&!/^document-visual-b-[0-9a-f]{32}$/.test(value.task))return null;
 if(['sha256','context'].some(key=>value[key]!==undefined&&!/^[0-9a-f]{64}$/.test(value[key])))return null;
 return {task:value.task,doc:value.doc,job:value.job,...(value.sha256===undefined?{}:{sha256:value.sha256}),...(value.context===undefined?{}:{context:value.context})};
}
/** @returns {object|null} Exact pending review, including storage-unavailable fallback. */
function pendingDocumentVisual(){
 try{return documentVisualRuntime||documentVisualReference(JSON.parse(sessionStorage.getItem(documentVisualKey)||'null'));}
 catch(_){return documentVisualRuntime;}
}
/** @param {object} a Original receipt. @param {object} b Current receipt. @returns {boolean} Matches task, document and job. */
function sameDocumentVisual(a,b){return Boolean(a&&b&&a.task===b.task&&a.doc===b.doc&&a.job===b.job);}
/** @param {object} receipt Original review. @returns {void} Retains only the small evidence reference. */
function rememberDocumentVisual(receipt){
 documentVisualRuntime=receipt;try{sessionStorage.setItem(documentVisualKey,JSON.stringify(receipt));}catch(_){}
}
/** @param {object} receipt Original review. @returns {void} Clears only its matching pointer. */
function clearDocumentVisual(receipt){
 if(sameDocumentVisual(documentVisualRuntime,receipt))documentVisualRuntime=null;
 try{if(sameDocumentVisual(documentVisualReference(JSON.parse(sessionStorage.getItem(documentVisualKey)||'null')),receipt))sessionStorage.removeItem(documentVisualKey);}catch(_){}
}
/** @param {object} receipt Original review. @returns {object} Exact status/cancellation request; legacy requests remain task-only. */
function documentVisualScope(receipt){return {task_id:receipt.task,...(receipt.task.startsWith('document-visual-')?{document_id:receipt.doc,job_id:receipt.job}:{})};}
/** @param {object} receipt Original review. @param {object} reply Scoped response. @returns {void} Refuses mismatched evidence identity. */
function checkDocumentVisualScope(receipt,reply){
 if(!receipt.task.startsWith('document-visual-'))return;
 const current=pendingDocumentVisual();
 const learned=sameDocumentVisual(receipt,current)?current:receipt;
 if(reply?.task_id!==receipt.task||reply.document_id!==receipt.doc||reply.job_id!==receipt.job||reply.attempt_id!==receipt.task.slice(-32)
  ||!/^[0-9a-f]{64}$/.test(reply.document_sha256||'')||!/^[0-9a-f]{64}$/.test(reply.context_sha256||'')
  ||learned.sha256!==undefined&&learned.sha256!==reply.document_sha256
  ||learned.context!==undefined&&learned.context!==reply.context_sha256)throw new Error('Visual review reply did not match the original document, job or evidence');
}
/** @param {object} receipt Original review. @param {object} reply Checked response. @returns {void} Learns immutable source/context digests. */
function rememberDocumentVisualEvidence(receipt,reply){
 if(receipt.task.startsWith('document-visual-')&&(receipt.sha256===undefined||receipt.context===undefined)){
  receipt.sha256=reply.document_sha256;receipt.context=reply.context_sha256;rememberDocumentVisual(receipt);
 }
}
/** @param {object} receipt Original review. @param {object} reply Status response. @returns {void} Validates terminal report before retirement. */
function validateDocumentVisual(receipt,reply){
 checkDocumentVisualScope(receipt,reply);
 if(!['running','failed','complete'].includes(reply?.status))throw new Error('Visual review status is incomplete');
 const stable=receipt.task.startsWith('document-visual-');
 if(reply.status==='running'){
  if(stable&&(!Number.isSafeInteger(reply.pages_processed)||reply.pages_processed<0||reply.pages_processed>50))throw new Error('Visual review progress is incomplete');
  return;
 }
 if(stable&&typeof reply.record_saved!=='boolean')throw new Error('Visual review attempt receipt is incomplete');
 if(reply.status==='failed')return;
 const report=reply.report;
 if(!report||!Array.isArray(report.findings)||!Number.isSafeInteger(report.pages)||report.pages<1||report.pages>50
  ||!Number.isSafeInteger(report.pages_inspected)||report.pages_inspected<0||report.pages_inspected>report.pages
  ||typeof report.complete!=='boolean'||report.complete!==(report.pages_inspected===report.pages)
  ||report.findings.length<report.pages_inspected||report.findings.length>Math.min(report.pages,report.pages_inspected+1)
  ||stable&&report.document_sha256!==reply.document_sha256
  ||report.findings.some((page,i)=>page?.page!==i+1||page.vision_status!==(i<report.pages_inspected?'complete':'failed')
    ||!Array.isArray(page.issues)||page.issues.some(issue=>typeof issue?.category!=='string'||typeof issue.description!=='string')
    ||page.suggestions!==undefined&&(!Array.isArray(page.suggestions)||page.suggestions.some(value=>typeof value!=='string'))
    ||page.content_check?.items!==undefined&&(!Array.isArray(page.content_check.items)||page.content_check.items.some(item=>!item))))
  throw new Error('Visual review report is incomplete or does not match the archived PDF');
}
/**
 * Appends advisory warnings for overlapping, clipped or unavailable selectable text geometry.
 * @param {HTMLElement} output - Page findings region.
 * @param {object|null} geometry - Recorded text geometry result.
 * @returns {void} Displays only relevant geometry and manual-review notices.
 */
function showTextGeometryWarning(output,geometry){if(geometry?.status==='checked'){if(geometry.overlapping_pairs>0)output.append(element('p','Selectable text may overlap. Inspect this page; font effects and duplicate text can cause false warnings.','review-label'));if(geometry.clipped_chars>0)output.append(element('p','Selectable text extends beyond the visible page bounds and may be clipped. Inspect this page.','review-label'));else if(!Number.isInteger(geometry.clipped_chars) || geometry.clipped_chars<0)output.append(element('p','Page-boundary text could not be checked; inspect this page manually.','review-label'));}else if(geometry?.status==='no_selectable_text')output.append(element('p','No selectable text was available for the text geometry check.','review-label'));else output.append(element('p','Text geometry could not be checked; inspect this page manually.','review-label'));}
/**
 * Appends advisory page issues, optional suggestions and the retained second-check evidence.
 * @param {HTMLElement} output - Page findings region.
 * @param {object} page - Page-specific visual review result.
 * @returns {void} Preserves failed and unresolved observations without treating a lack of issues as a pass.
 */
function showPageVisionFindings(output,page){if(page.vision_status==='failed')output.append(element('p','The model did not review this page; inspect it manually.','review-label'));else if(!page.issues.length)output.append(element('p','No issues reported by the model; this is not a pass.'));for(const issue of page.issues)output.append(element('p',`${issue.category}: ${issue.description}`,'review-label'));if(Array.isArray(page.suggestions)&&page.suggestions.length){output.append(element('h5','Optional suggestions'));for(const suggestion of page.suggestions)output.append(element('p',suggestion,'footnote'));}const check=page.content_check;if(check&&Number.isSafeInteger(check.examined)&&Number.isSafeInteger(check.total)){const details=element('details'),summary=element('summary',`Content check: ${check.examined} of ${check.total} observations reviewed`);details.append(summary,element('p','A second local-model judgment is advisory. Unknown or unchecked observations remain for review.','footnote'));for(const item of check.items||[])details.append(element('p',`Original observation: ${item.original?.description||'Unavailable'}`,'footnote'),element('p',`${({confirmed:'Retained for review',not_issue:'Removed after review',suggestion:'Optional suggestion',unknown:'Unresolved',unsupported_change:'Unsupported factual change rejected'})[item.verdict]||'Unresolved'}: ${item.reason}`,['confirmed','unknown'].includes(item.verdict)?'review-label':'footnote'));if(!check.items?.length)details.append(element('p',`Check unavailable: ${check.status}. Original observations were retained.`,'review-label'));output.append(details);}}
/** Creates an explicit stop action for the pending document and its original job.
 * @param {object} doc Saved document. @param {Function} visible Current view ownership.
 * @param {Function} selectedJob Current reviewed job.
 * @returns {{stop:HTMLButtonElement,notice:HTMLElement,sync:Function}} Cancellation controls.
 */
function visualReviewStopControl(doc,visible=()=>true,selectedJob=()=>pendingDocumentVisual()?.job){
 const stop=element('button','Stop visual review'),notice=element('p','','footnote');
 stop.type='button';
 const matches=pending=>Boolean(pending&&pending.doc===doc.id&&pending.job===selectedJob());
 const sync=()=>{stop.disabled=!matches(pendingDocumentVisual());};sync();
 notice.setAttribute('role','status');
 stop.addEventListener('click',async()=>{
  const pending=pendingDocumentVisual();
  if(!visible()||!matches(pending)){stop.disabled=true;return;}
  stop.disabled=true;
  const owns=()=>visible()&&matches(pending)&&sameDocumentVisual(pending,pendingDocumentVisual());
  try{
   const result=await api('/api/documents/visual-review-cancel',documentVisualScope(pending));
   if(!owns())return;
   checkDocumentVisualScope(pending,result);
   if(typeof result.requested!=='boolean')throw new Error('Visual review cancellation is incomplete');
   rememberDocumentVisualEvidence(pending,result);
   notice.textContent=result.requested?'Stopping visual review…':'The review has already finished.';
  }catch(error){if(owns()){notice.textContent=`Could not stop review: ${error.message}`;stop.disabled=false;}}
 });
 return {stop,notice,sync};
}
/**
 * Creates a cursor-paged picker for jobs associated with a document.
 * @param {string} label Accessible field name.
 * @param {string|null} preferredId Saved role to verify and select when available.
 * @param {{disabledId?: string, filterArchive?: boolean, onSelectionChange?: Function}} options Picker controls and selection listener.
 * @returns {{field: HTMLFieldSetElement, select: HTMLSelectElement, selectionReady: boolean, reload: Function, choose: Function}} Picker and scoped read controls.
 */
function documentJobPicker(label, preferredId, {disabledId, filterArchive = false, onSelectionChange} = {}) {
  const pageSize = 50;
  const field = element('fieldset', '', 'document-job-picker');
  field.setAttribute('aria-label', label);
  const select = document.createElement('select');
  select.setAttribute('aria-label', label);
  select.append(new Option('Choose a saved job', ''));
  select.disabled = true;

  const searchLabel = element('label', 'Find a saved job');
  const search = document.createElement('input');
  search.type = 'search';
  search.maxLength = 512;
  searchLabel.append(search);

  field.append(searchLabel);
  const archive = filterArchive ? document.createElement('select') : null;
  if (archive) {
    const filterLabel = element('label', 'Archive status');
    archive.append(new Option('All saved jobs', 'all'), new Option('Unarchived', 'unarchived'), new Option('Archived', 'archived'));
    archive.value = 'all';
    filterLabel.append(archive);
    field.append(filterLabel);
  }

  const status = element('p', '', 'footnote');
  status.setAttribute('role', 'status');
  const previous = element('button', 'Previous jobs');
  const next = element('button', 'Next jobs');
  const retry = element('button', 'Retry saved job search');
  previous.type = next.type = retry.type = 'button';
  previous.disabled = next.disabled = retry.hidden = true;
  const paging = element('div', '', 'multi-paging');
  paging.append(previous, next, retry);
  field.append(select, paging, status);

  let trail = [null], nextCursor = null, failedPage = null;
  let request = 0, typingTimer, loading = false, verifiedSelection = !preferredId;
  let selectedId = preferredId || '', selected = null, visible = [];

  function showRoles(roles, query, refreshed, archiveFilter) {
    visible = roles;
    const displayed = selected && !roles.some(role => role.id === selected.id) ? [selected, ...roles] : roles;
    const options = displayed.map(role => {
      const disabled = role.id === disabledId;
      const outsideArchive = archiveFilter && archiveFilter !== 'all'
        && (archiveFilter === 'archived') !== role.archived;
      const option = new Option(
        [role.title, role.employer, role.location, role.requisition_id, disabledId && role.canonical_url, role.archived && 'Archived',
          disabled && 'Current job', outsideArchive && 'Outside archive filter'].filter(Boolean).join(' · '), role.id,
      );
      option.disabled = disabled;
      return option;
    });
    select.replaceChildren(new Option('Choose a saved job', ''), ...options);
    select.value = selectedId;
    select.disabled = options.length === 0;
    onSelectionChange?.(select.value);
    previous.disabled = trail.length === 1;
    next.disabled = nextCursor === null;
    const first = (trail.length - 1) * pageSize + 1;
    const last = first + roles.length - 1;
    const range = first === last ? String(first) : first + '–' + last;
    const kind = query.trim() ? 'matching' : 'saved';
    const summary = roles.length
      ? 'Showing ' + kind + (first === last ? ' job ' : ' jobs ') + range + '.'
      : selected ? 'No matching jobs. Current selection retained.' : 'No matching jobs.';
    status.textContent = (refreshed ? 'Saved jobs changed. ' : '') + summary;
  }

  async function load(page, trigger) {
    const current = ++request;
    const query = search.value;
    const archiveFilter = archive?.value;
    const selection = selectedId;
    loading = true;
    retry.setAttribute('aria-disabled', 'true');
    status.textContent = 'Finding saved jobs…';
    try {
      const match = cursor => readWorkspace('/api/documents/roles', {
        query, cursor, selected: selection || null, ...(archiveFilter ? {archive: archiveFilter} : {}),
      });
      let result = await match(page[page.length - 1]);
      if (current !== request) return;
      const refreshed = result.status === 'changed';
      if (refreshed) {
        page = [null];
        result = await match(null);
      }
      if (current !== request) return;
      if (result.status !== 'current' || !Array.isArray(result.roles)) throw new Error('Invalid saved role page');
      if (selection === selectedId) {
        selected = result.selected;
        selectedId = selected?.id || '';
      }
      verifiedSelection = true;
      trail = page;
      nextCursor = result.next || null;
      failedPage = null;
      const hadFocus = trigger && document.activeElement === trigger;
      retry.hidden = true;
      showRoles(result.roles, query, refreshed, archiveFilter);
      if (hadFocus && (trigger.disabled || trigger.hidden)) {
        [previous, next, select, search].find(control => !control.disabled).focus();
      }
    } catch (error) {
      if (current !== request) return;
      failedPage = page;
      retry.hidden = false;
      status.textContent = 'Could not load saved jobs. ' + error.message;
    } finally {
      if (current === request) {
        loading = false;
        retry.removeAttribute('aria-disabled');
      }
    }
  }

  select.addEventListener('change', () => {
    selected = visible.find(role => role.id === select.value) || (selected?.id === select.value ? selected : null);
    selectedId = selected?.id || '';
    onSelectionChange?.(selectedId);
  });
  search.addEventListener('input', () => {
    request++;
    loading = true;
    trail = [null];
    nextCursor = null;
    previous.disabled = next.disabled = true;
    clearTimeout(typingTimer);
    typingTimer = setTimeout(() => load(trail), 160);
  });
  archive?.addEventListener('change', () => {
    clearTimeout(typingTimer);
    return load([null]);
  });
  previous.addEventListener('click', () => { if (!loading && trail.length > 1) return load(trail.slice(0, -1), previous); });
  next.addEventListener('click', () => { if (!loading && nextCursor) return load([...trail, nextCursor], next); });
  retry.addEventListener('click', () => { if (!loading && failedPage) return load(failedPage, retry); });
  void load(trail);
  function reload() {
    clearTimeout(typingTimer);
    return load(trail);
  }
  return {field, select, get selectionReady() { return verifiedSelection; }, reload, choose(id) {
    selectedId = id;
    selected = null;
    select.value = '';
    onSelectionChange?.('');
    return reload();
  }};
}

/** Opens advisory PDF review for a saved document and one saved job.
 * @param {{id:string,name:string,job_id?:string}} doc Saved source.
 * @returns {void} Renders explicit admission, bounded recovery and report controls.
 */
function showDocumentVisual(doc){
 const panel=openDocumentEvidencePanel(doc),generation=documentReviewGeneration;
 const visible=()=>generation===documentReviewGeneration;
 panel.replaceChildren(element('h3',`Visual review: ${doc.name}`),element('p','Inspect the PDF page by page with the local vision model and review the results yourself. This does not certify accuracy.','footnote'));
 const pending=pendingDocumentVisual();
 let stopper;
 const jobs=documentJobPicker('Job for visual document review',pending?.doc===doc.id?pending.job:doc.job_id,{onSelectionChange:()=>stopper?.sync()});
 const {field,select}=jobs;stopper=visualReviewStopControl(doc,visible,()=>select.value);
 const button=element('button',pending?.doc===doc.id?'Resume visual review':'Review PDF pages with local vision'),preview=element('button','Open PDF preview'),edit=element('button','Open document editor'),output=element('div','','answer-draft');
 const progress=element('p','','footnote');progress.setAttribute('role','status');progress.setAttribute('aria-atomic','true');
 button.type=preview.type=edit.type='button';
 preview.addEventListener('click',()=>previewPdf(doc));
 edit.addEventListener('click',()=>reviewDocumentText(doc,edit,{jobId:select.value}));
 button.addEventListener('click',async()=>{
  if(!visible())return;
  if(!jobs.selectionReady||!select.value){notify('Choose a saved job after the job list loads');return;}
  const jobId=select.value,job=select.selectedOptions[0].textContent;
  let receipt=pendingDocumentVisual(),admissionError;
  if(receipt&&(receipt.doc!==doc.id||receipt.job!==jobId)){notify('Resume the pending visual review for its original document and job first');return;}
  button.disabled=field.disabled=true;
  output.replaceChildren(progress);progress.textContent='Reviewing pages sequentially. This may take several minutes…';
  const owns=()=>visible()&&sameDocumentVisual(receipt,pendingDocumentVisual());
  try{
   if(!receipt){
    const requestId=newDraftRequestId();
    receipt={task:'document-visual-'+requestId,doc:doc.id,job:jobId};rememberDocumentVisual(receipt);
    stopper.stop.disabled=false;
    try{
     const started=await api('/api/documents/visual-review-start',{id:doc.id,job_id:jobId,request_id:requestId});
     if(!owns())return;
     checkDocumentVisualScope(receipt,started);rememberDocumentVisualEvidence(receipt,started);
    }catch(error){admissionError=error;}
   }
   const deadline=performance.now()+240000;
   for(let reads=0;reads<240&&performance.now()<deadline;reads++){
    if(!owns())return;
    await new Promise(resolve=>setTimeout(resolve,1500));
    if(!owns())return;
    const result=await api('/api/documents/visual-review-status',documentVisualScope(receipt));
    if(!owns())return;
    validateDocumentVisual(receipt,result);rememberDocumentVisualEvidence(receipt,result);
    if(result.status==='running'){
     progress.textContent=`Reviewing pages sequentially: ${result.pages_processed||0} completed. This may take several minutes…`;continue;
    }
    clearDocumentVisual(receipt);stopper.stop.disabled=true;
    if(result.status!=='complete')throw new Error(result.error||'Visual review failed');
    const report=result.report;
    output.replaceChildren(element('p',result.record_saved?'Review and the exact PDF were saved in this job’s application records.':'The review finished, but its report could not be saved.','review-label'),element('p',`Snapshot for ${job}: ${report.pages_inspected} of ${report.pages} pages reviewed. ${report.complete?'All pages were sent to the model.':'Some pages were not reviewed; inspect them manually.'}`,'review-label'),element('p','Model findings may be wrong or incomplete. Check every page and claim yourself, revise the document, and run the review again.','footnote'));
    if(!report.complete&&report.error)output.append(element('p',`Review stopped: ${report.error}`,'review-label'));
    if(typeof report.reference_date_utc==='string'&&/^\d{4}-\d{2}-\d{2}$/.test(report.reference_date_utc))output.append(element('p',`Review date: ${report.reference_date_utc} (UTC).`,'footnote'));
    const coverage=report.source_coverage;if(coverage&&Number.isSafeInteger(coverage.supplied)&&Number.isSafeInteger(coverage.available)&&Number.isSafeInteger(coverage.omitted))output.append(element('p',`${coverage.supplied} of ${coverage.available} candidate sources supplied; ${coverage.omitted} omitted. Source coverage does not verify the claims.`,'footnote'));
    for(const page of report.findings){output.append(element('h4',`Page ${page.page}`));showTextGeometryWarning(output,page.text_geometry);showPageVisionFindings(output,page);}
    return;
   }
   if(owns())progress.textContent='Visual review is still running. Use Resume visual review for the original document and job.';
  }catch(error){
   if(!visible()||pendingDocumentVisual()&&!owns())return;
   if(error.httpStatus===400&&error.message==='Document visual review not found'&&owns()){
    clearDocumentVisual(receipt);stopper.stop.disabled=true;
    error=admissionError||error;
   }
   const remaining=pendingDocumentVisual();
   output.replaceChildren(element('p',`${error.message}. Visual review is incomplete; inspect the PDF manually. ${remaining?.doc===doc.id?'Use Resume visual review to retry.':'Check the job’s application records for any saved failure report before starting again.'}`,'review-label'));
  }finally{
   if(visible()){
    const remaining=pendingDocumentVisual();
    button.textContent=remaining?.doc===doc.id?'Resume visual review':'Review PDF pages with local vision';
    button.disabled=field.disabled=false;stopper.sync();
    await refresh().catch(()=>{});
   }
  }
 });
 panel.append(field,button,stopper.stop,stopper.notice,preview,edit,output);panel.scrollIntoView({block:'start'});
}
/**
 * Reads the retained ATS check receipt for a task, document and saved job.
 * @returns {object|null} Valid stored receipt or null when absent or unreadable.
 */
function pendingAtsCheck(){try{const p=JSON.parse(sessionStorage.getItem('waypoint-ats-check')||'null');return p && typeof p.task==='string' && typeof p.doc==='string' && typeof p.job==='string'?p:null;}catch(_){return null;}}
/**
 * Removes the tab's saved CV check when it still identifies `completed`.
 * @param {{task: string, doc: string, job: string}|null} completed Finished or missing check.
 */
function clearPendingAtsCheck(completed) {
  const saved = pendingAtsCheck();
  if (completed && saved && saved.task === completed.task && saved.doc === completed.doc && saved.job === completed.job) {
    sessionStorage.removeItem('waypoint-ats-check');
  }
}

/**
 * Opens the local readability check for a saved CV and a chosen posting.
 * @param {{id: string, name: string, job_id?: string}} doc Document and optional preferred role.
 */
function showAtsCheck(doc) {
  const panel = openDocumentEvidencePanel(doc);
  const generation = documentReviewGeneration;
  const isCurrent = () => documentReviewGeneration === generation;
  panel.replaceChildren(element('h3', `CV readability check: ${doc.name}`),
    element('p', 'Choose the posting for a local text extraction and literal term comparison. This is not a score from an employer’s screening system.', 'footnote'));
  const saved = pendingAtsCheck();
  const button = element('button', saved?.doc === doc.id ? 'Resume CV check' : 'Check CV against job');
  const output = element('div', '', 'answer-draft');
  let selectedJob = '';
  const {field, select} = documentJobPicker('Job for CV check', saved?.doc === doc.id ? saved.job : doc.job_id, {
    onSelectionChange(jobId) {
      if (!isCurrent() || jobId === selectedJob) return;
      selectedJob = jobId;
      output.replaceChildren();
      const pending = pendingAtsCheck();
      button.textContent = pending?.doc === doc.id && pending.job === jobId ? 'Resume CV check' : 'Check CV against job';
    },
  });
  button.type = 'button';
  button.addEventListener('click', async () => {
    if (button.disabled || !isCurrent()) return;
    const jobId = select.value;
    if (!jobId) { notify('Choose a saved job'); return; }
    const ownsPanel = () => isCurrent() && select.value === jobId;
    const jobLabel = select.selectedOptions[0].textContent;
    button.disabled = field.disabled = true;
    output.replaceChildren(element('p', 'Checking the document locally…'));
    let pending = pendingAtsCheck();
    try {
      if (!pending) {
        const {active} = await api('/api/documents/ats-check-active', {});
        if (active) pending = {task: active.task_id, doc: active.document_id, job: active.job_id};
      }
      if (pending && (pending.doc !== doc.id || pending.job !== jobId)) {
        throw new Error('Resume the pending CV check for its original document and job first');
      }
      if (!pending) {
        if (!ownsPanel()) return;
        const started = await api('/api/documents/ats-check-start', {id: doc.id, job_id: jobId});
        pending = {task: started.task_id, doc: doc.id, job: jobId};
      }
      const savedNow = pendingAtsCheck();
      if (!savedNow || (savedNow.task === pending.task && savedNow.doc === pending.doc && savedNow.job === pending.job)) {
        sessionStorage.setItem('waypoint-ats-check', JSON.stringify(pending));
      }
      let result;
      do {
        await new Promise(resolve => setTimeout(resolve, 500));
        result = await api('/api/documents/ats-check-status', {task_id: pending.task});
      } while (result.status === 'running');
      clearPendingAtsCheck(pending);
      if (!ownsPanel()) return;
      if (result.status !== 'complete') {
        const error = new Error(result.error || 'CV check failed');
        error.terminal = true;
        throw error;
      }
      button.textContent = 'Check CV against job';
      const report = result.report;
      output.replaceChildren(
        element('p', `Snapshot for ${jobLabel}. Run this check again after changing the document or posting.`, 'footnote'),
        element('p', `Extracted ${report.extracted_words} words and ${report.extracted_characters} characters. Review the extracted order and compare it with the original PDF.`),
        element('p', report.limitations, 'footnote'),
      );
      for (const note of report.structure_notes) output.append(element('p', note, 'review-label'));
      output.append(element('h4', 'Extracted reading order: first 12 lines'));
      for (const line of report.reading_order_preview) output.append(element('p', line));
      if (report.preview_line_truncated) output.append(element('p', 'Some preview lines are shortened to 240 characters.', 'footnote'));
      output.append(element('h4', 'Frequent words in the posting'));
      for (const term of report.terms) {
        output.append(element('p', `${term.term} · ${term.present ? 'found in CV' : 'not found in CV'} · ${term.posting_occurrences} occurrences`));
        if (!term.present) {
          for (const fact of term.matching_qualifications || []) {
            output.append(element('p', `Reviewed qualification containing this word: ${fact}`, 'footnote'));
          }
          if (term.qualifications_truncated) output.append(element('p', 'Additional matching qualifications are not shown.', 'footnote'));
        }
      }
      output.append(element('p', 'A shared word does not prove relevance or a qualification. Add only claims that are accurate and supported.', 'footnote'));
      if (report.terms_truncated) output.append(element('p', 'Showing only 30 terms.', 'footnote'));
    } catch (error) {
      if (error.message === 'CV check not found') clearPendingAtsCheck(pending);
      if (ownsPanel()) {
        button.textContent = error.terminal ? 'Check CV against job' : 'Resume CV check';
        output.replaceChildren(element('p', error.terminal ? error.message : `${error.message}. Retry to recover a pending check.`, 'review-label'));
      }
    } finally {
      button.disabled = field.disabled = false;
    }
  });
  const edit = element('button', 'Open CV editor for this job');
  edit.type = 'button';
  edit.addEventListener('click', () => {
    if (!isCurrent()) return;
    if (!select.value) { notify('Choose a saved job'); return; }
    void reviewDocumentText(doc, edit, {jobId: select.value});
  });
  panel.append(field, button, edit, output);
  panel.scrollIntoView({block: 'start'});
}
/**
 * Renders saved personal details and search/document instructions without modifying the editor.
 * @param {object} profile - Current saved profile values.
 * @returns {void} Replaces summary sections and their empty states.
 */
function renderProfileSummary(profile){const summary=document.querySelector('#profile-summary');summary.replaceChildren();const name=profile.full_name || [profile.first_name,profile.last_name].filter(Boolean).join(' '),location=[profile.city,profile.region,profile.country].filter(Boolean).join(', ');const entries=[['Full name',name],['Preferred name',profile.preferred_name],['Phone',profile.phone],['Location',location],['Email',profile.email],['LinkedIn',profile.linkedin],['Website',profile.website]].filter(([,value])=>typeof value==='string' && value.trim());if(!entries.length)summary.append(element('p','No personal details saved yet. Select Edit to add them.','footnote'));for(const [label,value] of entries){const row=element('div','','profile-summary-row');row.append(element('span',label),element('span',value));summary.append(row);}const preferences=document.querySelector('#preferences-summary');preferences.replaceChildren();for(const [label,value] of [['Remote filter',profile.search_remote_only==='on'?'Remote roles':null],['Allowed locations',profile.search_locations],['Job search',profile.instructions],['Documents',profile.document_instructions]])if(typeof value==='string' && value.trim()){preferences.append(element('strong',label),element('p',value));}if(!preferences.childNodes.length)preferences.append(element('p','No instructions saved yet.','footnote'));}
/**
 * Synchronizes a profile template selector with the saved order.
 * @param {HTMLSelectElement} select Selector to update in place.
 * @param {string} selected Current selection, including an unavailable ID, or an empty string.
 * @param {{id: string, name: string}[]} templates Eligible PDF and DOCX metadata in library order.
 * @returns {void} Keeps existing option nodes while their choices and labels match.
 */
function setTemplateOptions(select, selected, templates) {
  const placeholder = 'Choose a saved PDF or DOCX';
  const unavailableLabel = 'Unavailable document — choose a replacement or clear';
  const missing = selected !== '' && !templates.some(doc => doc.id === selected);
  const options = select.options;
  const last = options[options.length - 1];
  const matches = options.length === templates.length + (missing ? 2 : 1)
    && options[0].value === '' && options[0].textContent === placeholder
    && (!missing || (last.value === selected && last.textContent === unavailableLabel))
    && templates.every(({id, name}, index) => options[index + 1].value === id && options[index + 1].textContent === name);
  if (!matches) {
    const choices = document.createDocumentFragment();
    choices.append(new Option(placeholder, ''));
    for (const {id, name} of templates) choices.append(new Option(name, id));
    if (missing) choices.append(new Option(unavailableLabel, selected));
    select.replaceChildren(choices);
  }
  if (select.value !== selected) select.value = selected;
}
/**
 * Formats current-context generation and saved visual-review availability evidence.
 * @param {object} report - Document/job check report with provenance and visual coverage.
 * @returns {string[]} Review lines retaining unknown or incomplete coverage.
 */
function documentJobCheckLines(report){const lines=[];const p=report.provenance||{},v=report.visual||{};if(p.status==='found')lines.push(p.context_current===true?'Generated draft evidence matches the current saved job and profile context.':p.context_current===false?'The generated draft context has changed. Review or regenerate the document.':'Generated draft evidence was found, but its current context could not be verified.');else lines.push(p.status==='not_found'?'No matching generation evidence found in checked records. Imported PDFs may have no generation record.':'Generated draft records could not be inspected.');if(p.incomplete===true)lines.push('The draft-record lookup was incomplete.');if(v.status==='available'&&Number.isSafeInteger(v.recorded)&&v.recorded>=0&&Number.isSafeInteger(v.current_completed)&&v.current_completed>=0&&v.current_completed<=v.recorded)lines.push(`${v.current_completed} current completed visual review(s) among ${v.recorded} matching recorded review(s). Completed reviews may still contain findings.`);else lines.push('Visual-review records could not be inspected.');if(v.incomplete===true)lines.push('The visual-review lookup was incomplete.');return lines;}
/**
 * Renders one historical document visual review with its context, page coverage and bounded findings.
 * @param {HTMLElement} output - Saved review destination.
 * @param {object} saved - Archived visual-review evidence.
 * @returns {void} Displays retained findings and limitations.
 */
function renderSavedDocumentReview(output,saved){output.replaceChildren(element('h4','Saved visual findings'));output.append(element('p',saved.context_current===true?'The saved job context still matches. Findings remain advisory.':saved.context_current===false?'The job or profile context has changed since this review.':'The current job context could not be verified.','review-label'));if(saved.status!=='complete')output.append(element('p',`Saved review incomplete: ${saved.error||saved.status||'unknown status'}`,'review-label'));const r=saved.report||{};output.append(element('p',Number.isSafeInteger(r.pages_inspected)&&Number.isSafeInteger(r.pages)?`${r.pages_inspected} of ${r.pages} pages inspected.`:'Page coverage unavailable.','footnote'));if(r.complete!==true)output.append(element('p','The saved report is incomplete.','review-label'));const findings=Array.isArray(r.findings)?r.findings:[];for(const page of findings.slice(0,50)){output.append(element('strong',Number.isSafeInteger(page.page)?`Page ${page.page}`:'Page identifier unavailable'));output.append(element('p',`Vision check: ${page.vision_status||'unavailable'}`,'footnote'));const geometry=page.text_geometry;if(geometry?.status==='checked'&&Number.isSafeInteger(geometry.overlapping_pairs)&&Number.isSafeInteger(geometry.clipped_chars))output.append(element('p',`Text geometry: ${geometry.overlapping_pairs} overlapping pairs; ${geometry.clipped_chars} clipped characters.`,'footnote'));else output.append(element('p','Text geometry checks unavailable.','review-label'));if(!Array.isArray(page.issues)){output.append(element('p','Issue details unavailable.','review-label'));continue;}if(!page.issues.length)output.append(element('p','No model issues reported for this page; inspect it yourself.','footnote'));for(const issue of page.issues.slice(0,30))output.append(element('p',`${issue.category||'Finding'}: ${String(issue.description||'No detail recorded').slice(0,2000)}`,'footnote'));if(page.issues.length>30)output.append(element('p','Additional issues are omitted from this view.','review-label'));}if(findings.length>50)output.append(element('p','Additional page findings are omitted from this view.','review-label'));}
/**
 * Adds saved visual reviews for the exact PDF and role in a document check.
 * @param {HTMLElement} output Container owned by the current check.
 * @param {object} report Verified document check with its PDF hash and review references.
 * @param {{id: string, name: string}} doc Saved document used for the check.
 * @param {string} jobId Role used for the check.
 * @param {() => boolean} isCurrent Whether the check still owns the displayed selection.
 */
function appendSavedDocumentReviews(output, report, doc, jobId, isCurrent) {
  const refs = Array.isArray(report.visual?.references)
    ? report.visual.references.filter(item => /^[a-f0-9]{32}$/i.test(item?.attempt_id)) : [];
  if (!refs.length) return;

  const box = document.createElement('details');
  box.append(element('summary', 'Saved visual reviews'));
  const select = document.createElement('select');
  select.setAttribute('aria-label', 'Saved visual review');
  for (const ref of refs.slice(0, 12)) {
    const context = ref.context_current === true ? 'Current context'
      : ref.context_current === false ? 'Historical context' : 'Context unknown';
    select.append(new Option(`${context} · ${ref.status || 'unknown'} · ${ref.attempt_id.slice(0, 8)}`, ref.attempt_id));
  }
  select.value = refs[0].attempt_id;
  const button = element('button', 'Open saved findings');
  const findings = element('div', '', 'saved-visual-findings');
  button.type = 'button';
  select.addEventListener('change', () => findings.replaceChildren());
  button.addEventListener('click', async () => {
    if (!isCurrent() || button.disabled) return;
    const attempt = select.value;
    const ownsFindings = () => isCurrent() && select.value === attempt;
    button.disabled = select.disabled = true;
    findings.replaceChildren(element('p', 'Checking the saved review against the current PDF…'));
    try {
      const saved = await api('/api/documents/job-check-review', {
        job_id: jobId, document_id: doc.id, attempt_id: attempt,
      });
      if (!ownsFindings()) return;
      if (saved.job_id !== jobId || saved.document_id !== doc.id || saved.attempt_id !== attempt
          || saved.document_sha256 !== report.document_sha256 || saved.requires_user_review !== true) {
        throw new Error('Saved review does not match this document check; check the document again');
      }
      renderSavedDocumentReview(findings, saved);
    } catch (error) {
      if (ownsFindings()) findings.replaceChildren(element('p', error.message, 'review-label'));
    } finally {
      button.disabled = select.disabled = false;
    }
  });
  box.append(select, button, findings);
  if (report.visual.references_omitted > 0) box.append(element('p', 'Additional recorded reviews are not listed here.', 'footnote'));
  output.append(box);
}

/**
 * Opens the saved evidence check for a PDF and the role selected in the picker.
 * @param {{id: string, name: string}} doc Saved PDF to check.
 */
function showDocumentJobCheck(doc) {
  beginDocumentReview();
  bindDocumentReview(doc.id);
  setWorkspaceView('documents');
  const generation = ++documentJobCheckGeneration;
  const panel = document.querySelector('#document-job-check');
  panel.replaceChildren(element('h3', `Document checks: ${doc.name}`),
    element('p', 'Check saved evidence for one job. This does not inspect the PDF again or authorize an application.', 'footnote'));
  const button = element('button', 'Check saved evidence');
  const output = element('div', '', 'document-job-results');
  button.type = 'button';
  button.disabled = true;
  let selectedJob = '', request = 0;
  const {field, select} = documentJobPicker('Job for document checks', activeJobId, {
    onSelectionChange(jobId) {
      if (generation !== documentJobCheckGeneration || jobId === selectedJob) return;
      selectedJob = jobId;
      request++;
      output.replaceChildren();
      button.disabled = !jobId;
    },
  });
  button.addEventListener('click', async () => {
    const jobId = select.value;
    if (!jobId || button.disabled || generation !== documentJobCheckGeneration) return;
    const check = ++request;
    const isCurrent = () => generation === documentJobCheckGeneration && check === request && select.value === jobId;
    button.disabled = true;
    output.replaceChildren(element('p', 'Checking saved document and job evidence…'));
    try {
      const report = await api('/api/documents/job-check', {job_id: jobId, document_id: doc.id});
      if (!isCurrent()) return;
      if (report.document_id !== doc.id || report.job_id !== jobId || report.requires_user_review !== true
          || typeof report.document_sha256 !== 'string' || !/^[a-f0-9]{64}$/.test(report.document_sha256)) {
        throw new Error('Document check returned incomplete or mismatched evidence');
      }
      output.replaceChildren(element('h4', `Saved checks for ${report.job_title}`));
      for (const line of documentJobCheckLines(report)) output.append(element('p', line, 'footnote'));
      output.append(element('p', report.note || 'Review the full PDF, its factual content and its suitability for this job.', 'review-label'));
      appendSavedDocumentReviews(output, report, doc, jobId, isCurrent);
      const review = element('button', 'Review PDF visually for this job');
      const ats = element('button', 'Check CV against this job');
      review.type = ats.type = 'button';
      review.addEventListener('click', () => {
        if (!isCurrent()) return;
        const pending = pendingDocumentVisual();
        if (pending?.doc === doc.id && pending.job !== jobId) {
          notify('A visual review is pending for this document and another job. Resume it before starting a different review.');
          return;
        }
        showDocumentVisual({...doc, job_id: jobId});
      });
      ats.addEventListener('click', () => {
        if (!isCurrent()) return;
        const pending = pendingAtsCheck();
        if (pending?.doc === doc.id && pending.job !== jobId) {
          notify('A CV check is pending for this document and another job. Resume it before starting a different check.');
          return;
        }
        showAtsCheck({...doc, job_id: jobId});
      });
      output.append(review, ats);
    } catch (error) {
      if (isCurrent()) output.replaceChildren(element('p', error.message, 'review-label'));
    } finally {
      if (isCurrent()) button.disabled = false;
    }
  });
  panel.append(field, button, output);
  panel.scrollIntoView({behavior: 'instant', block: 'start'});
}
/**
 * Formats the attachment-preparation format guidance for a saved document.
 * @param {object} doc - Saved document name.
 * @returns {string} PDF review, supported conversion or unavailable conversion notice.
 */
function documentPreparationStatus(doc){return /\.pdf$/i.test(doc.name)?'PDF format · review before attaching':/\.(docx|txt|md|png|jpe?g)$/i.test(doc.name)?'Convert to PDF before attaching':'PDF conversion unavailable for this format';}
/**
 * Tests a document against the name query and selected format/template filter.
 * @param {object} doc - Saved document ID and name.
 * @param {string} query - Case-insensitive name substring.
 * @param {string} format - Selected format filter.
 * @param {object} profile - Current template bindings.
 * @returns {boolean} Whether the document is included in the current filter.
 */
function documentMatchesFilter(doc,query,format,profile={}){if(!doc.name.toLowerCase().includes(query.trim().toLowerCase()))return false;if(format==='pdf')return /\.pdf$/i.test(doc.name);if(format==='convertible')return /\.(docx|txt|md|png|jpe?g)$/i.test(doc.name);if(format==='templates')return doc.id===profile.cv_template_id||doc.id===profile.cover_template_id;return true;}
/**
 * Returns the newer available template-binding snapshot.
 * @returns {object} Library template bindings when newer than profile summary, otherwise saved profile.
 */
function currentDocumentTemplates() {
  return documentLibraryTemplates && documentLibrarySequence > profileSummarySequence
    ? documentLibraryTemplates : state.profile;
}

/** Renders the current page from the complete filtered library in saved order. */
function renderDocuments() {
  const docs = document.querySelector('#documents');
  const filter = document.querySelector('#document-filter');
  const unreadable = state.unreadable_documents ?? 0;
  const warning = document.querySelector('#document-library-warning');
  const warningText = unreadableDocumentMessage(unreadable);
  if (warning.textContent !== warningText) warning.textContent = warningText;
  const empty = state.documents.length === 0;
  document.querySelector('.document-layout').hidden = empty;
  document.querySelector('#document-library-empty').hidden = !empty || unreadable > 0;
  if (!documentLibraryInitialized) {
    document.querySelector('#document-intake').open = empty;
    documentLibraryInitialized = true;
  }
  const format = document.querySelector('#document-format-filter').value;
  const templates = currentDocumentTemplates();
  const matches = state.documents.filter(doc => documentMatchesFilter(doc, filter.value, format, templates));
  const pages = Math.max(1, Math.ceil(matches.length / DOCUMENTS_PER_PAGE));
  documentPage = Math.min(documentPage, pages - 1);
  const start = documentPage * DOCUMENTS_PER_PAGE;
  const count = document.querySelector('#document-count');
  const label = `Your documents (${matches.length} of ${state.documents.length}${unreadable ? ' available' : ''})`;
  if (count.textContent !== label) count.textContent = label;
  const rows = document.createDocumentFragment();
  for (const doc of matches.slice(start, start + DOCUMENTS_PER_PAGE)) rows.append(documentRow(doc, templates));
  docs.replaceChildren(rows);
  if (!empty && !matches.length) docs.append(element('p', 'No documents match these filters.', 'document-empty'));

  const navigation = document.querySelector('#document-pagination');
  const previous = document.querySelector('#document-page-previous');
  const next = document.querySelector('#document-page-next');
  const pageStatus = document.querySelector('#document-page-status');
  const focus = document.activeElement;
  previous.disabled = documentPage === 0;
  next.disabled = documentPage === pages - 1;
  navigation.hidden = pages === 1;
  const pageLabel = `Page ${documentPage + 1} of ${pages}`;
  if (pageStatus.textContent !== pageLabel) pageStatus.textContent = pageLabel;
  if (focus === previous || focus === next) {
    if (navigation.hidden) filter.focus();
    else if (focus.disabled) (focus === next ? previous : next).focus();
  }
}

/**
 * Downloads the exact saved document with its current filename.
 * @param {SavedDocument} doc File to request by ID.
 * @param {HTMLButtonElement} button Download control to keep disabled during the request.
 * @returns {Promise<void>} Restores the control after the browser accepts the file or the request fails.
 */
async function downloadSavedDocument(doc, button) {
  button.disabled = true;
  try {
    const response = await fetch('/api/documents/download', {
      method: 'POST',
      headers: {'X-Workspace-Token': token, 'Content-Type': 'application/json'},
      body: JSON.stringify({id: doc.id}),
    });
    if (!response.ok) {
      const error = await response.json();
      throw new Error(error.error || 'Download failed');
    }
    const url = URL.createObjectURL(await response.blob());
    const link = document.createElement('a');
    link.href = url;
    link.download = doc.name;
    link.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  } catch (error) {
    notify(error.message);
  } finally {
    button.disabled = false;
  }
}

/**
 * Builds a card for a saved file with its format-specific actions.
 * @param {SavedDocument} doc Saved document metadata. Size is in bytes.
 * @param {{cv_template_id?: string, cover_template_id?: string}} templates Current saved template IDs.
 * @returns {HTMLDivElement} Card whose actions use the document ID captured here.
 */
function documentRow(doc, templates) {
  const item = element('div', '', 'document-row');
  const identity = element('div', '', 'document-identity');
  const icon = element('span', '', 'document-icon');
  const name = element('div', '', 'document-name');
  const extension = doc.name.match(/\.([^.]+)$/)?.[1]?.toUpperCase() || 'FILE';
  const pdf = /\.pdf$/i.test(doc.name);

  icon.textContent = extension.slice(0, 4);
  icon.setAttribute('aria-hidden', 'true');
  name.append(
    element('strong', doc.name),
    element('small', `${extension} · ${Math.ceil(doc.size / 1024)} KiB`),
    element('small', documentPreparationStatus(doc), 'document-status'),
  );
  if (templates.cv_template_id === doc.id) name.append(element('small', 'Selected CV template', 'document-template'));
  if (templates.cover_template_id === doc.id) name.append(element('small', 'Selected cover-letter template', 'document-template'));
  identity.append(icon, name);
  item.append(identity);

  function addAction(label, execute) {
    const button = element('button', label);
    button.type = 'button';
    button.addEventListener('click', () => execute(button));
    item.append(button);
  }

  if (/\.(txt|md|docx|pdf)$/i.test(doc.name)) {
    addAction('Review text', button => {
      const mode = pdf ? document.querySelector('#pdf-text-mode').value : 'normal';
      void reviewDocumentText(doc, button, {mode});
    });
  }
  addAction('Download', button => downloadSavedDocument(doc, button));
  if (pdf || /\.docx$/i.test(doc.name)) addAction('Check CV against job', () => showAtsCheck(doc));
  if (pdf) {
    addAction('Check for job', () => showDocumentJobCheck(doc));
    addAction('Review PDF visually', () => showDocumentVisual(doc));
    addAction('Preview PDF', () => previewPdf(doc));
  }
  if (/\.(docx|txt|md|png|jpe?g)$/i.test(doc.name)) {
    addAction('Convert to PDF', button => startDocumentConversion(doc, button));
  }
  return item;
}

/**
 * Reads the full ranked workspace snapshot requesting compressed shared evidence.
 * @returns {Promise<object>} Workspace response, or rejected bounded read.
 */
async function readRankedWorkspace() {
  return readWorkspace('/api/state?encoding=gzip&evidence=shared');
}
/**
 * Reads workspace data with bounded retries only for the server workspace-busy response.
 * @param {string} path - Workspace API path.
 * @param {object|null} body - Optional existing read request body.
 * @returns {Promise<object>} API result; rejects other errors or when the retry window expires.
 */
async function readWorkspace(path, body) {
  const deadline = performance.now() + 2000;
  let delay = 100;
  for (;;) {
    try {
      return await api(path, body);
    } catch (error) {
      if (error.code !== 'workspace_busy' || performance.now() + delay > deadline) throw error;
      await new Promise(resolve => setTimeout(resolve, delay));
      delay = Math.min(delay * 2, 500);
    }
  }
}

/**
 * Expands shared evidence indexes into frozen list references in the workspace response.
 * @param {object} snapshot - Full plain or shared-evidence workspace snapshot.
 * @returns {object} Decoded snapshot; throws on malformed evidence indexes or lists.
 */
function decodeWorkspaceSnapshot(snapshot) {
  // Plain responses are also used by integrations loading the source assets.
  if (!Object.hasOwn(snapshot, 'evidence_lists')) return snapshot;
  const lists = snapshot.evidence_lists;
  const invalid = () => new Error('The saved-job evidence response is incomplete. Refresh the workspace.');
  if (!Array.isArray(lists) || !Array.isArray(snapshot.jobs)) throw invalid();
  for (const list of lists) {
    if (!Array.isArray(list) || !list.every(text => typeof text === 'string')) throw invalid();
    Object.freeze(list);
  }
  function evidence(index) {
    if (!Number.isSafeInteger(index) || index < 0 || index >= lists.length) throw invalid();
    return lists[index];
  }
  for (const row of snapshot.jobs) {
    row.matched = evidence(row.matched);
    row.unknown_constraints = evidence(row.unknown_constraints);
    if (Object.hasOwn(row, 'excluded_reasons')) row.excluded_reasons = evidence(row.excluded_reasons);
  }
  delete snapshot.evidence_lists;
  return snapshot;
}

/**
 * Reads the count of unavailable saved document records.
 * @param {{unreadable_documents?: number}} snapshot Scoped library or dashboard response.
 * @returns {number} Unreadable records, defaulting to zero when omitted.
 * @throws {Error} The count is negative or not a safe integer.
 */
function unreadableDocumentCount(snapshot) {
  const count = snapshot.unreadable_documents ?? 0;
  if (!Number.isSafeInteger(count) || count < 0) throw new Error('Invalid document library count');
  return count;
}

/** @returns {string} Library status text for the unreadable count, or empty text for a complete read. */
function unreadableDocumentMessage(count) {
  return count ? `${count} saved ${count === 1 ? 'document' : 'documents'} could not be read.` : '';
}

/**
 * Reads and applies the newest full workspace snapshot without replacing newer scoped reads.
 * @returns {Promise<void>} Refreshes dependent views or rejects an incomplete or failed read.
 */
async function refresh() {
  const sequence = ++stateRefreshIssued;
  rankedRefreshPending.add(sequence);
  let next;
  try {
    const response = await readRankedWorkspace();
    if (sequence <= stateRefreshApplied) return;
    if (!response || !['jobs', 'facts', 'reviews', 'documents'].every(key => Array.isArray(response[key]))) {
      throw new Error('The saved-job response is incomplete. Refresh the workspace.');
    }
    next = decodeWorkspaceSnapshot(response);
    next.unreadable_documents = unreadableDocumentCount(next);
  } catch (error) {
    if ((stateRefreshApplied === 0 || error.code === 'workspace_snapshot_limit') && sequence === stateRefreshIssued
        && sequence > stateRefreshApplied && !rankedRecovery) {
      showRankedRecovery({sizeLimit: error.code === 'workspace_snapshot_limit'});
    }
    throw error;
  } finally {
    rankedRefreshPending.delete(sequence);
  }
  stateRefreshApplied = sequence;
  if (rankedRecovery) {
    setRankedRecovery(false);
    rememberRankedPagesOnReload(false);
  }
  if (sequence > documentLibrarySequence) {
    documentLibrarySequence = sequence;
    documentLibraryTemplates = null;
  } else {
    next.documents = state.documents;
    next.unreadable_documents = state.unreadable_documents;
  }
  if (sequence <= profileSummarySequence) {
    next.profile = state.profile;
    next.profile_revision = state.profile_revision;
  } else {
    profileSummarySequence = sequence;
  }
  if (sequence <= qualificationSequence) next.facts = state.facts;
  else qualificationSequence = sequence;
  resetReviewedOrder();
  state = next;
  jobObservationSnapshotAt = Date.now();
  renderProfileSummary(state.profile || {});
  reconcileJobSelection(selectedJobs, state.jobs);
  selectionReconciled = true;
  const reviewEligible = new Set(selectedReviewJobIds(reviewSelectedJobs, state.jobs));
  for (const id of reviewSelectedJobs) {
    if (!reviewEligible.has(id)) reviewSelectedJobs.delete(id);
  }
  updateReviewSelection();

  renderProfileEditor();
  renderJobs();
  renderReviewQueue(true);
  renderQualifications();
  renderDocuments();
  document.querySelector('#sealing').textContent = state.sealing;
  scheduleAutomaticFit();
}

/**
 * Refreshes both template choices without overwriting an open profile edit.
 * @param {HTMLFormElement} form Candidate profile form with CV and letter selectors.
 */
function renderProfileTemplates(form) {
  const templates = state.documents.filter(doc => /\.(pdf|docx)$/i.test(doc.name));
  for (const key of ['cv_template_id', 'cover_template_id']) {
    const select = form.elements[key];
    const selected = profileLoaded ? select.value : state.profile[key] || '';
    setTemplateOptions(select, selected, templates);
  }
}

/**
 * Initializes the saved personal-details editor once and refreshes its template choices.
 * @returns {void} Preserves an existing unsaved profile edit.
 */
function renderProfileEditor() {
  const form = document.querySelector('#profile-form');
  renderProfileTemplates(form);
  if (profileLoaded) return;
  for (const [key, value] of Object.entries(state.profile)) {
    if (key === 'cv_template_id' || key === 'cover_template_id') continue;
    if (form.elements[key]) form.elements[key].value = value;
  }
  profileEditRevision = typeof state.profile_revision === 'string' ? state.profile_revision : null;
  profileEditBaseline = Object.fromEntries(new FormData(form));
  globalThis.CandidateHistory?.load(state.profile.career_history || '');
  profileLoaded = true;
  form.hidden = false;
}

/**
 * Reads and applies current personal details independently of the full ranked workspace.
 * @returns {Promise<void>} Renders a newer profile revision or rejects an invalid response.
 */
async function refreshSavedProfile() {
  const sequence = ++stateRefreshIssued;
  const { profile, profile_revision: revision } = await readWorkspace('/api/profile');
  if (sequence <= profileSummarySequence) return;
  if (!profile || typeof profile !== 'object' || Array.isArray(profile)
    || typeof revision !== 'string' || !/^[0-9a-f]{64}$/.test(revision)) {
    throw new Error('Current personal details are unavailable');
  }
  profileSummarySequence = sequence;
  state.profile = profile;
  state.profile_revision = revision;
  renderProfileSummary(profile);
  renderProfileEditor();
  if (documentLibraryInitialized) renderDocuments();
  if (rankedRecovery) scheduleAutomaticFit();
}

/**
 * Displays an initial personal-details read failure and a scoped retry.
 * @param {Error} error - Current read failure.
 * @returns {void} Leaves an already loaded profile editor intact.
 */
function showProfileReadFailure(error) {
  if (profileLoaded) return;
  const retry = element('button', 'Retry personal details', 'button-secondary');
  retry.type = 'button';
  retry.addEventListener('click', async () => {
    retry.disabled = true;
    try { await refreshSavedProfile(); }
    catch (error) { showProfileReadFailure(error); }
  });
  document.querySelector('#profile-summary').replaceChildren(element('p', error.message, 'review-label'), retry);
}

/**
 * Renders saved qualifications and the applicable correction or split controls.
 * @returns {void} Replaces the current qualification collection.
 */
function renderQualifications() {
  const container = document.querySelector('#facts');
  const entries = document.createDocumentFragment();
  for (const fact of state.facts) {
    entries.append(element('p', fact.text));
    if (fact.requires_review) entries.append(element('p', 'Review required before use', 'review-label'));
    entries.append(qualificationCorrectionControl(fact));
    const split = qualificationSplitControl(fact);
    if (split) entries.append(split);
  }
  container.replaceChildren(entries);
}

/**
 * Reads and applies a newer independently loaded qualification collection.
 * @returns {Promise<void>} Renders validated saved facts or rejects invalid results.
 */
async function refreshSavedQualifications() {
  const sequence = ++stateRefreshIssued;
  const facts = await readWorkspace('/api/facts');
  if (sequence <= qualificationSequence) return;
  if (!Array.isArray(facts) || facts.some(fact => typeof fact?.id !== 'string'
    || typeof fact.text !== 'string' || typeof fact.requires_review !== 'boolean')) {
    throw new Error('Current qualifications are unavailable');
  }
  qualificationSequence = sequence;
  state.facts = facts;
  renderQualifications();
  if (rankedRecovery) scheduleAutomaticFit();
}

/**
 * Refreshes the appropriate workspace scope after a qualification change.
 * @returns {Promise<void>} Scoped qualification read in recovery mode, otherwise full workspace refresh.
 */
function refreshAfterQualificationChange() {
  return rankedRecovery || !stateRefreshApplied ? refreshSavedQualifications() : refresh();
}

/**
 * Displays the initial qualification read failure with an explicit retry.
 * @param {Error} error - Current qualification read failure.
 * @returns {void} Leaves previously loaded qualifications intact.
 */
function showQualificationReadFailure(error) {
  if (qualificationSequence) return;
  const retry = element('button', 'Retry qualifications', 'button-secondary');
  retry.type = 'button';
  retry.addEventListener('click', async () => {
    retry.disabled = true;
    try { await refreshSavedQualifications(); }
    catch (error) { showQualificationReadFailure(error); }
  });
  document.querySelector('#facts').replaceChildren(element('p', error.message, 'review-label'), retry);
}

/**
 * Reads and applies the newest scoped document library and template bindings.
 * @returns {Promise<void>} Renders validated library results; rejects an unavailable or malformed response.
 */
async function refreshDocumentLibrary() {
  const sequence = ++stateRefreshIssued;
  const result = await readWorkspace('/api/documents/library');
  if (sequence <= documentLibrarySequence) return;
  if (!Array.isArray(result.documents) || !result.templates) throw new Error('Invalid document library response');
  const unreadable = unreadableDocumentCount(result);
  documentLibrarySequence = sequence;
  documentLibraryTemplates = result.templates;
  state.documents = result.documents;
  state.unreadable_documents = unreadable;
  renderProfileTemplates(document.querySelector('#profile-form'));
  renderDocuments();
}
document.querySelector('#document-filter').addEventListener('input', () => changeDocumentPage(0));
document.querySelector('#document-format-filter').addEventListener('change', () => changeDocumentPage(0));
document.querySelector('#document-page-previous').addEventListener('click', () => changeDocumentPage(documentPage - 1));
document.querySelector('#document-page-next').addEventListener('click', () => changeDocumentPage(documentPage + 1));

/**
 * Applies a document page request after navigation or a filter change.
 * @param {number} page Zero-based page index. Rendering clamps it to the current matches.
 */
function changeDocumentPage(page) {
  documentPage = Math.max(0, page);
  renderDocuments();
}

/** Selects selectable jobs on the visible page up to the shared limit and saves the result. */
function selectVisibleJobs() {
  const boxes = document.querySelectorAll('#jobs .job-select input:enabled');
  if (!boxes.length) return;
  for (const box of boxes) {
    if (selectedJobs.size >= JOB_SELECTION_LIMIT) break;
    box.checked = true;
    selectedJobs.add(box.dataset.jobId);
  }
  updateSelection();
}
document.querySelector('#select-visible').addEventListener('click', selectVisibleJobs);
document.querySelector('#clear-selection').addEventListener('click',()=>{selectedJobs.clear();renderJobs();});
document.querySelector('#job-page-previous').addEventListener('click',()=>{if(jobPage>0){jobPage--;renderJobs();}});
document.querySelector('#job-page-next').addEventListener('click',()=>{jobPage++;renderJobs();});
/**
 * Persists or clears the currently retained assessment batch in session storage.
 * @returns {void} Stores current batch or removes its receipt.
 */
function saveFitBatch(){if(fitBatch)sessionStorage.setItem('waypoint-fit-batch',JSON.stringify(fitBatch));else sessionStorage.removeItem('waypoint-fit-batch');}

/**
 * Checks whether the user can start or resume an assessment batch.
 * @returns {boolean} Whether the current view, selection and worker state permit the action.
 */
function canRunFitBatch() {
  if (shortlisting || fitBatchRunning || autoFitRunning || (!selectionReconciled && !rankedRecovery)) return false;
  if (fitBatch) return true;
  const visibility = document.querySelector('#job-visibility-filter')?.value;
  const browseOnly = !rankedRecovery && ['archived', 'availability'].includes(visibility);
  return !browseOnly && selectedJobs.size > 0 && selectedJobs.size <= FIT_BATCH_LIMIT;
}

/**
 * Synchronizes assessment batch controls and progress counts with current execution state.
 * @returns {void} Updates resume, stop, selection and progress UI.
 */
function renderFitBatch() {
 const assess = document.querySelector('#assess-selected');
 const stop = document.querySelector('#stop-fit-batch');
 assess.textContent = fitBatch ? 'Resume assessments' : 'Assess selected with local AI';
 stop.hidden = !fitBatch;
 if (fitBatch) {
  stop.disabled = fitBatch.stop && fitBatchRunning;
  const progress = [`${fitBatch.index} of ${fitBatch.ids.length} processed`];
  if (fitBatch.skipped) progress.push(`${fitBatch.skipped} archived or unavailable`);
  if (fitBatch.failed) progress.push(`${fitBatch.failed} could not be assessed`);
  if (fitBatch.stop) progress.push('stopping after the current job');
  document.querySelector('#fit-batch-status').textContent = `AI assessments: ${progress.join(' · ')}.`;
 }
 updateSelection();
}

/**
 * Returns all temporarily relocated batch controls to their original owners.
 * @returns {void} Consumes the retained restoration callbacks.
 */
function restoreRankedBatchControls() {
  for (const restore of rankedBatchRestorers.splice(0)) restore();
}

/**
 * Moves a saved batch's controls into the ranked view and remembers their original positions.
 * @param {string} statusSelector Status element to move into the panel.
 * @param {string[]} buttonSelectors Batch actions to move in display order.
 * @param {?string} logSelector Optional batch output to show below the actions.
 * @param {Function} render Updates the controls after they return to their toolbar.
 * @returns {HTMLElement} The ranked view panel containing the original controls.
 */
function rankedBatchPanel(statusSelector, buttonSelectors, logSelector, render) {
  const panel = element('section', '', 'ranked-batch-controls');
  const toolbar = element('div', '', 'multi-paging');
  const places = [];
  function move(selector, target) {
    const node = document.querySelector(selector);
    const place = document.createComment('Batch control');
    node.before(place);
    target.append(node);
    places.push([place, node]);
  }
  move(statusSelector, panel);
  for (const selector of buttonSelectors) move(selector, toolbar);
  panel.append(toolbar);
  if (logSelector) move(logSelector, panel);
  rankedBatchRestorers.push(() => {
    for (const [place, node] of places) place.replaceWith(node);
    render();
  });
  return panel;
}

/** @returns {boolean} Whether saved instructions or a reviewed qualification can support an estimate. */
function automaticFitHasEvidence() {
  return Boolean(state.profile?.instructions?.trim() || state.facts?.some(fact => !fact.requires_review));
}

/** Shows the ranked queue control when saved settings and qualifications have loaded. */
function updateRankedAutomaticFitControl() {
  const control = document.querySelector('#auto-fit-ranked-control');
  control.hidden = !rankedRecovery || !profileSummarySequence || !qualificationSequence
    || state.profile?.auto_assess_ai === 'off' || !automaticFitHasEvidence();
  control.textContent = autoFitRankedEnabled ? 'Stop after the current estimate' : 'Start estimates for ranked jobs';
  control.disabled = !autoFitRankedEnabled && Boolean(fitBatch || readSingleFitTask());
}

/**
 * Schedules eligible automatic fit assessment or requests an active pass to rescan.
 * @returns {void} Updates ranked controls and starts no new pass while paused.
 */
function scheduleAutomaticFit() {
  updateRankedAutomaticFitControl();
  if (autoFitRunning) { autoFitRescan = true; return; }
  if (!autoFitPaused) void runAutomaticFit();
}
/**
 * Formats a bounded job-title and fit-assessment error notice.
 * @param {string} id - Saved job ID.
 * @param {object} result - Assessment error result.
 * @param {object[]} jobs - Saved rows used to resolve the title.
 * @returns {string} Display notice with bounded title and reason.
 */
function automaticFitFailureText(id,result,jobs){const title=jobs.find(row=>row?.job?.id===id)?.job?.title || 'Listing',reason=typeof result?.error==='string' && result.error.trim()?result.error:'Assessment could not be saved';return `${Array.from(title).slice(0,100).join('')}: ${Array.from(reason).slice(0,240).join('')}`;}
/**
 * Checks whether a ranked row can receive an automatic assessment.
 * @param {object} row Saved role with current scope, archive and availability fields.
 * @returns {boolean} Whether the role is active, included and in an assessment stage.
 */
function automaticFitEligible(row) {
  return activeWorkspaceJob(row) && !row.excluded_reasons?.length
    && ['discovered', 'shortlisted', 'prepared'].includes(row.job.state);
}

/**
 * Walks the fixed active candidate view one bounded page at a time.
 * @param {Function} read Reads a workspace route with a JSON request body.
 * @param {() => boolean} mayContinue Whether the current view still admits new work.
 * @yields {{rows: object[], checked: number, total: number}} Candidate rows and total coverage.
 * @throws {Error} The view changed twice or the server returned an incomplete page.
 */
async function* rankedAutomaticFitPages(read, mayContinue) {
  let cursor = null;
  let first;
  let total;
  let checked = 0;
  let restarted = false;
  const pageError = () => new Error('The ranked assessment page is incomplete.');
  while (mayContinue()) {
    const data = await read('/api/jobs/ranked-page', {automatic_fit_only: true, cursor});
    if (!mayContinue()) return;
    if (data?.status === 'changed') {
      if (restarted) throw new Error('Saved jobs changed again. Retry automatic estimates.');
      restarted = true;
      cursor = null;
      continue;
    }
    if (data?.status !== 'current' || !Array.isArray(data.jobs) || data.jobs.length > 50
      || data.jobs.some(job => typeof job?.id !== 'string' || !job.id || typeof job.title !== 'string')) {
      throw pageError();
    }
    if (cursor === null) {
      first = data.first;
      total = data.total;
      checked = 0;
      if (!Number.isSafeInteger(total) || total < 0 || first?.after !== 0
        || typeof first.publication !== 'string' || typeof first.view !== 'string') throw pageError();
    } else if (data.first?.after !== 0 || data.first.publication !== first.publication
      || data.first.view !== first.view || data.first.observed_at !== first.observed_at) {
      throw pageError();
    }
    const next = data.next;
    checked += data.jobs.length;
    if (checked > total || (next === null && checked !== total)
      || (next !== null && (!data.jobs.length || checked >= total || next?.publication !== first.publication
        || next.view !== first.view || next.observed_at !== first.observed_at
        || !Number.isSafeInteger(next.after) || next.after <= (cursor?.after ?? 0)))) {
      throw pageError();
    }
    yield {rows: data.jobs.map(job => ({job})), checked, total};
    if (next === null) return;
    cursor = next;
  }
}

/**
 * Collects an existing automatic task, then checks the current ranked jobs in order.
 * @returns {Promise<void>} Resolves after collecting results, reaching a pause or finding no work.
 */
async function runAutomaticFit() {
  if (autoFitRunning || autoFitPaused) return;
  let pending;
  try { pending = JSON.parse(sessionStorage.getItem('waypoint-auto-fit') || 'null'); }
  catch (_) { sessionStorage.removeItem('waypoint-auto-fit'); }
  const hasPending = typeof pending?.task === 'string' && pending.task.length > 0
    && typeof pending?.job === 'string' && pending.job.length > 0;
  if (!hasPending && pending) {
    pending = null;
    sessionStorage.removeItem('waypoint-auto-fit');
  }
  const intent = sessionStorage.getItem('waypoint-auto-fit-intent');
  const failures = document.querySelector('#auto-fit-failures');
  const status = document.querySelector('#auto-fit-status');
  const retry = document.querySelector('#auto-fit-retry');
  if (state.profile?.auto_assess_ai === 'off' && !hasPending && !intent) {
    status.textContent = 'Automatic estimates are off.';
    retry.hidden = true;
    failures.hidden = true;
    return;
  }
  if (!hasPending && !intent && !automaticFitHasEvidence()) return;
  if (fitBatch || readSingleFitTask()) return;
  const ranked = rankedRecovery;
  const rankedIdle = 'Start automatic estimates for ranked jobs when ready.';
  if (ranked && !autoFitRankedEnabled && !hasPending && !intent) {
    status.textContent = rankedIdle;
    return;
  }
  const mayStart = () => rankedRecovery === ranked && (!ranked || autoFitRankedEnabled)
    && state.profile?.auto_assess_ai !== 'off' && automaticFitHasEvidence()
    && !fitBatch && !readSingleFitTask();
  const basis = JSON.stringify([state.facts.filter(fact => !fact.requires_review).map(fact => fact.text), state.profile?.instructions || '']);
  if (basis !== autoFitBasis) {
    autoFitBasis = basis;
    autoFitAttempted.clear();
  }
  failures.hidden = true;
  autoFitRunning = true;
  updateSelection();
  let failed = 0;
  const failureDetails = [];
  let rankedProgress = '';
  let indexedRows, byId;

  /**
   * Reads the current saved row by ID, indexing only when the ranked snapshot changes.
   * @param {string} id Exact saved job ID to recheck after a task response.
   * @returns {boolean} Whether that row is still eligible in the current snapshot.
   */
  function stillEligible(id) {
    if (indexedRows !== state.jobs) {
      indexedRows = state.jobs;
      byId = new Map(indexedRows.map(row => [row.job.id, row]));
    }
    const row = byId.get(id);
    return Boolean(row && automaticFitEligible(row));
  }

  /**
   * Collects the exact task, clears its tab pointer and updates the result or failure details.
   * @param {string} id Saved job receiving the assessment.
   * @param {string} task Worker task ID belonging to the saved job.
   * @param {object[]} [jobs=state.jobs] Rows available for identifying the job in an error.
   * @returns {Promise<void>} Resolves after rendering the definitive task result.
   * @throws {Error} An interrupted or unavailable status read leaves recovery to the caller.
   */
  async function collect(id, task, jobs = state.jobs) {
    let result;
    do {
      await new Promise(resolve => setTimeout(resolve, 1000));
      result = await api('/api/fit/status', {task_id: task, job_id: id});
    } while (result.status === 'running');
    sessionStorage.removeItem('waypoint-auto-fit');
    if (result.status === 'complete' && result.saved) {
      showAutomaticFit(id, result);
      return;
    }
    autoFitAttempted.add(id);
    failed++;
    if (failureDetails.length < 3) failureDetails.push(automaticFitFailureText(id, result, jobs));
  }

  /**
   * Checks up to 20 saved results at a time and collects each started task before continuing.
   * @param {object[]} rows Ordered saved job rows eligible for assessment.
   * @returns {Promise<boolean>} Whether the caller may continue to the end of the queue.
   * @throws {Error} A request or task response could not be applied.
   */
  async function checkCandidates(rows) {
    const ids = rows.map(row => row.job.id);
    const isEligible = id => ranked || stillEligible(id);
    for (let offset = 0; offset < ids.length && mayStart(); offset += 20) {
      const slice = ids.slice(offset, offset + 20).filter(id => !autoFitAttempted.has(id));
      if (!slice.length) continue;
      const {results} = await api('/api/fit/batch', {ids: slice});
      if (!Array.isArray(results) || results.length !== slice.length
        || results.some((item, index) => item?.id !== slice[index])) {
        throw new Error('The assessment status did not match the requested jobs.');
      }
      for (const item of results) {
        if (!mayStart()) return true;
        if (item.status === 'current' || !isEligible(item.id)) continue;
        if (!['missing', 'stale'].includes(item.status)) {
          failed++;
          continue;
        }
        const current = await api('/api/fit/pending', {});
        if (!mayStart()) return true;
        if (!isEligible(item.id)) continue;
        if (current.active) {
          autoFitPaused = true;
          retry.hidden = false;
          status.textContent = 'Automatic estimates are waiting for another assessment. Collect or discard it, then retry.';
          return false;
        }
        status.textContent = 'Estimating job matches locally, one at a time…';
        sessionStorage.setItem('waypoint-auto-fit-intent', item.id);
        const started = await api('/api/fit/start', {id: item.id, automatic: true});
        if (started.status === 'skipped') {
          sessionStorage.removeItem('waypoint-auto-fit-intent');
          if (started.reason === 'disabled') {
            if (ranked) {
              autoFitRankedEnabled = false;
              updateRankedAutomaticFitControl();
            }
            status.textContent = 'Automatic estimates are off in saved settings.';
            retry.hidden = true;
            return false;
          }
          if (started.reason !== 'inactive_job') throw new Error('Unknown automatic assessment outcome');
          continue;
        }
        sessionStorage.setItem('waypoint-auto-fit', JSON.stringify({job: item.id, task: started.task_id}));
        sessionStorage.removeItem('waypoint-auto-fit-intent');
        await collect(item.id, started.task_id, ranked ? rows : state.jobs);
      }
    }
    return true;
  }

  try {
    if (!hasPending && intent) {
      const current = await api('/api/fit/pending', {});
      if (current.active && current.job_id === intent) {
        pending = {job: intent, task: current.task_id};
        sessionStorage.setItem('waypoint-auto-fit', JSON.stringify(pending));
      }
      sessionStorage.removeItem('waypoint-auto-fit-intent');
    }
    if (pending?.task && pending?.job) {
      status.textContent = 'Recovering the earlier automatic match estimate…';
      await collect(pending.job, pending.task);
    }
    if (mayStart() && ranked) {
      for await (const {rows, checked, total} of rankedAutomaticFitPages(readWorkspace, mayStart)) {
        if (!(await checkCandidates(rows))) return;
        if (!mayStart()) break;
        rankedProgress = total ? `Checked ${checked} of ${total} ranked candidates.` : 'No ranked jobs qualify for automatic estimates.';
        status.textContent = rankedProgress;
      }
    } else if (mayStart() && !(await checkCandidates(state.jobs.filter(automaticFitEligible)))) {
      return;
    }
    const off = state.profile?.auto_assess_ai === 'off';
    status.textContent = off ? 'Automatic estimates are off.' : failed
      ? `${failed} ${failed === 1 ? 'job needs' : 'jobs need'} attention after automatic assessment.`
      : ranked ? (autoFitRankedEnabled && rankedProgress ? rankedProgress : rankedIdle)
        : 'Automatic match estimates are up to date for available jobs.';
    if (!off && failed) {
      const list = document.querySelector('#auto-fit-failure-list');
      list.replaceChildren(...failureDetails.map(detail => element('li', detail)));
      if (failed > failureDetails.length) list.append(element('li', 'Additional details are unavailable.'));
      failures.hidden = false;
    }
    retry.hidden = !failed;
    if (failed) autoFitPaused = true;
  } catch (error) {
    if (fitTaskReferenceUnavailable(error)) sessionStorage.removeItem('waypoint-auto-fit');
    autoFitPaused = true;
    status.textContent = `Automatic estimates paused: ${error.message}`;
    retry.hidden = false;
  } finally {
    autoFitRunning = false;
    updateSelection();
    const rescan = autoFitRescan;
    autoFitRescan = false;
    if (rescan) scheduleAutomaticFit();
  }
}
document.querySelector('#auto-fit-retry').addEventListener('click',()=>{autoFitPaused=false;autoFitAttempted.clear();scheduleAutomaticFit();});
document.querySelector('#auto-fit-ranked-control').addEventListener('click', () => {
  if (!rankedRecovery) return;
  autoFitRankedEnabled = !autoFitRankedEnabled;
  autoFitPaused = false;
  if (autoFitRankedEnabled) autoFitAttempted.clear();
  scheduleAutomaticFit();
});
/**
 * Refreshes the full dashboard when available after a batch checkpoint.
 * @returns {Promise<void>} Resolves after refreshing or while ranked recovery is active.
 * @throws {Error} A refresh failed and the workspace could not enter ranked recovery.
 */
async function refreshBatchWorkspace() {
 if (rankedRecovery) return;
 try { await refresh(); }
 catch (error) { if (!rankedRecovery) throw error; }
}

/**
 * Checks eligibility for one saved assessment candidate.
 * @param {string} id Exact saved job ID.
 * @returns {Promise<boolean>} Whether this job is missing, archived, closed, or unverified.
 * @throws {Error} The scoped read failed or returned a different job.
 */
async function inactiveFitBatchJob(id) {
 const [job] = await readShortlistContext([id]);
 return ['archived', 'unavailable', 'missing'].includes(job.status);
}

/**
 * Processes the saved batch in order and persists progress after each job.
 * @param {object} [options] Batch continuation settings.
 * @param {boolean} [options.resumeRanked=false] Allows new assessments from the ranked view.
 * @returns {Promise<void>} Resolves after finishing or showing a pause or failure in the toolbar.
 */
async function runFitBatch({resumeRanked = false} = {}) {
 if (!fitBatch || fitBatchRunning) return;
 fitBatchRunning = true;
 let failure = null;
 let collected = false;
 const resumeMessage = 'Use Resume assessments to continue this saved batch from ranked pages.';
 renderFitBatch();
 try {
  function skipInactiveJob() {
   fitBatch.index++;
   fitBatch.skipped = (fitBatch.skipped || 0) + 1;
   saveFitBatch();
   renderFitBatch();
  }
  while (fitBatch && fitBatch.index < fitBatch.ids.length) {
   if (fitBatch.stop && !fitBatch.task) break;
   const id = fitBatch.ids[fitBatch.index];
   if (!fitBatch.task) {
    const current = await api('/api/fit/pending', {});
    if (current.active && current.job_id === id) {
     fitBatch.task = current.task_id;
    } else {
     if (fitBatch.stop) break;
     if (rankedRecovery && !resumeRanked) {
      failure = resumeMessage;
      return;
     }
     const inactive = await inactiveFitBatchJob(id);
     if (fitBatch.stop) break;
     if (inactive) {
      skipInactiveJob();
      continue;
     }
     if (current.active) {
      const job = state.jobs.find(item => item.job.id === current.job_id)?.job;
      throw new Error(`Resume the pending assessment for ${job?.title || 'the other job'} first.`);
     }
     if (rankedRecovery && !resumeRanked) {
      failure = resumeMessage;
      return;
     }
     const started = await api('/api/fit/start', {id, batch: true});
     if (started.status === 'skipped' && started.reason === 'inactive_job') {
      skipInactiveJob();
      continue;
     }
     if (typeof started.task_id !== 'string' || !started.task_id) {
      throw new Error('The saved assessment did not return a task ID');
     }
     fitBatch.task = started.task_id;
    }
    saveFitBatch();
   }
   let result;
   do {
    await new Promise(resolve => setTimeout(resolve, 1000));
    result = await api('/api/fit/status', {task_id: fitBatch.task, job_id: id});
   } while (result.status === 'running');
   if (result.status !== 'complete' || !result.saved) fitBatch.failed++;
   else {
    if (!rankedRecovery && !collected) reviewedOrderChanged();
    showAutomaticFit(id, result);
    collected = true;
   }
   fitBatch.index++;
   fitBatch.task = null;
   saveFitBatch();
   renderFitBatch();
  }
  if (collected) await refreshBatchWorkspace().catch(error => notify(`Assessments collected. Could not refresh saved jobs: ${error.message}`));
  const {stop, index, ids, failed, skipped = 0} = fitBatch;
  fitBatch = null;
  saveFitBatch();
  document.querySelector('#fit-batch-status').textContent = `AI assessments ${stop ? 'stopped' : 'finished'}: ${index} of ${ids.length}. ${failed} need attention or could not be saved.${skipped ? ` ${skipped} archived or unavailable ${skipped === 1 ? 'job' : 'jobs'} skipped.` : ''}`;
 } catch (error) {
  if (fitBatch?.task && fitTaskReferenceUnavailable(error)) {
   fitBatch.task = null;
   saveFitBatch();
  }
  failure = `Assessment paused: ${error.message}. Use Resume assessments to retry.`;
 } finally {
  fitBatchRunning = false;
  renderFitBatch();
  if (failure) document.querySelector('#fit-batch-status').textContent = failure;
  if (!fitBatch) scheduleAutomaticFit();
 }
}

/**
 * Starts an explicitly requested batch with the saved selection, or continues its saved progress.
 * @returns {void} Persists a new batch and dispatches its asynchronous runner when available.
 */
function assessSelectedJobs() {
  if (!canRunFitBatch()) return;
  if (!fitBatch) {
    fitBatch = {ids: [...selectedJobs], index: 0, failed: 0, task: null, stop: false};
    saveFitBatch();
  }
  void runFitBatch({resumeRanked: rankedRecovery});
}
document.querySelector('#assess-selected').addEventListener('click', assessSelectedJobs);
/**
 * Stops after the current job, or discards a finished result in a paused batch.
 * @returns {Promise<void>} Resolves after recording the stop or showing the reason it is paused.
 */
async function stopFitBatch() {
 if (!fitBatch) return;
 fitBatch.stop = true;
 saveFitBatch();
 if (fitBatchRunning) {
  renderFitBatch();
  return;
 }
 if (fitBatch.task) {
  fitBatchRunning = true;
  renderFitBatch();
  let failure;
  try { await api('/api/fit/discard', {task_id: fitBatch.task, job_id: fitBatch.ids[fitBatch.index]}); }
  catch (error) { if (!fitTaskReferenceUnavailable(error)) failure = error; }
  finally { fitBatchRunning = false; }
  if (failure) {
   renderFitBatch();
   document.querySelector('#fit-batch-status').textContent = `Cannot discard the current assessment. ${failure.message} Use Resume assessments to collect it.`;
   return;
  }
  fitBatch.task = null;
  saveFitBatch();
 }
 void runFitBatch();
}
document.querySelector('#stop-fit-batch').addEventListener('click', stopFitBatch);
/** Restores validated same-tab batch progress and clears unusable saved references. */
function restoreFitBatch() {
 try {
  const pending = JSON.parse(sessionStorage.getItem('waypoint-fit-batch') || 'null');
  if (pending && Array.isArray(pending.ids) && pending.ids.length > 0 && pending.ids.length <= FIT_BATCH_LIMIT
      && pending.ids.every(id => typeof id === 'string' && id.length > 0 && id.length <= 200)
      && Number.isInteger(pending.index) && pending.index >= 0 && pending.index <= pending.ids.length
      && (pending.task == null || (typeof pending.task === 'string' && pending.task.length > 0 && pending.index < pending.ids.length))
      && Number.isInteger(pending.failed)) {
   fitBatch = pending;
   return;
  }
 } catch (_) {
  sessionStorage.removeItem('waypoint-fit-batch');
  return;
 }
 sessionStorage.removeItem('waypoint-fit-batch');
}
restoreFitBatch();
const shortlistSkippedLabels = new Map([
  ['archived', 'archived'], ['unavailable', 'closed or unverified'],
  ['missing', 'no longer saved'], ['other_stage', 'at another application stage'],
]);
const shortlistContextLabels = new Map([
  ['ready', 'Ready to shortlist'], ['already_shortlisted', 'Already shortlisted'], ...shortlistSkippedLabels,
]);

/**
 * Reads shortlist eligibility for one page of exact saved job IDs.
 * @param {string[]} ids Requested job IDs, in the order they appear in the selection.
 * @returns {Promise<object[]>} Verified job rows in the same order.
 * @throws {Error} The read failed or returned mismatched jobs or statuses.
 */
async function readShortlistContext(ids) {
  const {jobs} = await readWorkspace('/api/jobs/shortlist-context', {ids});
  if (!Array.isArray(jobs) || jobs.length !== ids.length
      || jobs.some((job, index) => job?.id !== ids[index] || !shortlistContextLabels.has(job.status)
        || (job.status !== 'missing' && (typeof job.title !== 'string' || typeof job.employer !== 'string')))) {
    throw new Error('The saved jobs did not match the shortlist selection.');
  }
  return jobs;
}

/**
 * Shortlists the selected IDs and clears confirmed outcomes from the tab's selection.
 * @param {string[]} ids Selected jobs in their saved selection order.
 * @param {Function} [refreshAfter=refresh] Refreshes the current job view after the writes.
 * @returns {Promise<void>} Resolves after saving progress and reporting the outcome.
 */
async function shortlistSavedJobs(ids, refreshAfter = refresh) {
  if (shortlisting || !ids.length) return;
  shortlisting = true;
  renderJobs();
  const counts = new Map(['shortlisted', 'already_shortlisted', ...shortlistSkippedLabels.keys()]
    .map(status => [status, 0]));
  let failure = '';
  let selectionSaved = true;
  let attempted = null;
  let recovered = 0;
  function saveRemainingSelection() {
    selectionSaved = selectionReconciled && !rankedRecovery
      ? updateSelection() : saveJobSelection(sessionStorage, selectedJobs);
  }
  try {
    for (let offset = 0; offset < ids.length; offset += 50) {
      const batch = ids.slice(offset, offset + 50);
      attempted = batch;
      const {jobs} = await api('/api/jobs/shortlist-selection', {ids: batch});
      if (!Array.isArray(jobs) || jobs.length !== batch.length
          || jobs.some((job, index) => job?.id !== batch[index] || !counts.has(job.status))) {
        throw new Error('The saved shortlist results did not match the selection.');
      }
      for (const {id, status} of jobs) {
        counts.set(status, counts.get(status) + 1);
        selectedJobs.delete(id);
      }
      attempted = null;
      saveRemainingSelection();
    }
  } catch (error) {
    failure = error.message;
    if (attempted) {
      try {
        const jobs = await readShortlistContext(attempted);
        for (const {id, status} of jobs) {
          if (status === 'already_shortlisted' && selectedJobs.delete(id)) recovered++;
        }
        if (recovered) saveRemainingSelection();
      } catch (checkError) {
        failure += ` Could not check the saved jobs. ${checkError.message}`;
      }
    }
  } finally {
    shortlisting = false;
  }
  const added = counts.get('shortlisted');
  const prior = counts.get('already_shortlisted');
  const details = [
    `Shortlisted ${added} ${added === 1 ? 'job' : 'jobs'}.`,
    prior ? `${prior} already shortlisted.` : '',
    recovered ? `${recovered} confirmed shortlisted after checking saved jobs.` : '',
    ...[...shortlistSkippedLabels].map(([status, label]) => {
      const count = counts.get(status);
      return count ? `${count} ${label}.` : '';
    }),
  ];
  try { await refreshAfter(); }
  catch (error) {
    renderJobs();
    details.push(`Saved jobs could not refresh. ${error.message}`);
  }
  if (failure) details.push(`${selectedJobs.size} still selected. ${failure}`);
  if (!selectionSaved) details.push('The remaining selection may not survive reload.');
  notify(details.filter(Boolean).join(' '));
}

document.querySelector('#shortlist-selected').addEventListener('click', async () => {
  if (!selectionReconciled || shortlisting || !selectedJobs.size || rankedRecovery) return;
  await shortlistSavedJobs([...selectedJobs]);
});

function recoveredShortlistSelection(refreshSelected, selectionChanged) {
  const panel = element('details', '', 'workspace-disclosure');
  const summary = element('summary', 'Review saved shortlist selection');
  const status = element('p', '', 'footnote');
  status.setAttribute('role', 'status');
  const list = element('ol');
  const controls = element('div', '', 'multi-paging');
  const previous = element('button', 'Previous selected jobs', 'button-secondary');
  const next = element('button', 'Next selected jobs', 'button-secondary');
  const submit = element('button', 'Shortlist ready jobs on this page');
  const retry = element('button', 'Refresh selected jobs', 'button-secondary');
  previous.type = next.type = submit.type = retry.type = 'button';
  controls.append(previous, next, submit, retry);
  panel.append(summary, status, list, controls);

  const size = 50;
  let page = 0, request = 0, busy = false, writing = false, ready = [];

  function updateButtons(pages) {
    const disabled = busy || writing;
    previous.disabled = disabled || page === 0;
    next.disabled = disabled || page + 1 >= pages;
    submit.disabled = disabled || !ready.length;
    retry.disabled = disabled || selectedJobs.size === 0;
  }

  async function load(index = page) {
    const current = ++request;
    const selected = [...selectedJobs];
    const pages = Math.ceil(selected.length / size);
    page = Math.max(0, Math.min(index, pages - 1));
    const ids = selected.slice(page * size, (page + 1) * size);
    const focused = document.activeElement;
    list.replaceChildren();
    ready = [];
    busy = ids.length > 0;
    updateButtons(pages);
    if (!ids.length) {
      status.textContent = 'No jobs remain in this selection.';
      return;
    }
    status.textContent = 'Checking the selected jobs…';
    try {
      const jobs = await readShortlistContext(ids);
      if (request !== current || !panel.isConnected) return;
      ready = jobs.filter(job => job.status === 'ready').map(job => job.id);
      for (const job of jobs) {
        const row = element('li', job.status === 'missing' ? 'Saved job unavailable' : `${job.title} · ${job.employer}`);
        const remove = element('button', 'Remove from selection', 'button-secondary');
        remove.type = 'button';
        if (job.title) remove.setAttribute('aria-label', `Remove ${job.title} from selection`);
        remove.addEventListener('click', () => {
          if (busy || writing) return;
          if (document.activeElement === remove) summary.focus({preventScroll: true});
          selectedJobs.delete(job.id);
          const saved = saveJobSelection(sessionStorage, selectedJobs);
          selectionChanged();
          void load();
          if (!saved) notify('The remaining selection may not survive reload.');
        });
        row.append(element('p', shortlistContextLabels.get(job.status), 'footnote'), remove);
        list.append(row);
      }
      const start = page * size + 1;
      status.textContent = `Selected jobs ${start}–${start + jobs.length - 1} of ${selected.length}`;
    } catch (error) {
      if (request === current) status.textContent = error.message;
    } finally {
      if (request === current) {
        busy = false;
        updateButtons(pages);
        if ((focused === previous || focused === next) && focused.disabled
            && (document.activeElement === focused || document.activeElement === document.body)) {
          ([previous, next, retry].find(control => !control.disabled) ?? summary).focus({preventScroll: true});
        }
      }
    }
  }

  previous.addEventListener('click', () => void load(page - 1));
  next.addEventListener('click', () => void load(page + 1));
  retry.addEventListener('click', () => void load());
  submit.addEventListener('click', async () => {
    if (busy || writing || shortlisting || !ready.length) return;
    const batch = ready;
    if (document.activeElement === submit) summary.focus({preventScroll: true});
    writing = true;
    updateButtons(0);
    try {
      const save = shortlistSavedJobs(batch, async () => { await refreshSelected(batch); });
      selectionChanged();
      await save;
    }
    finally {
      writing = false;
      selectionChanged();
      await load();
    }
  });
  panel.addEventListener('toggle', () => { if (panel.open && !writing) void load(); });
  function sync() {
    panel.hidden = !selectedJobs.size && !panel.open;
    if (panel.open && !writing) void load();
  }
  sync();
  return {panel, sync};
}
document.querySelector('#filter').addEventListener('input',()=>{resetReviewedOrder();jobPage=0;renderJobs({ reuseVisiblePage: true });});
document.querySelector('#review-only').addEventListener('change',()=>{resetReviewedOrder();jobPage=0;renderJobs();});
document.querySelector('#observation-filter').addEventListener('change',()=>{resetReviewedOrder();jobPage=0;renderJobs();});
document.querySelector('#job-visibility-filter').addEventListener('change',()=>{resetReviewedOrder();jobPage=0;renderJobs();});
document.querySelector('#sort-reviewed').addEventListener('click',()=>void sortByReviewedFit());
document.querySelector('#sort-attention').addEventListener('click',()=>void sortByFitAttention());
document.querySelector('#sort-default').addEventListener('click',()=>{resetReviewedOrder();jobPage=0;renderJobs();});
document.querySelector('#manual-job-form').addEventListener('submit', async event => {
  event.preventDefault();
  const form = event.currentTarget;
  const submit = form.querySelector('button');
  if (submit.disabled) return;
  const status = document.querySelector('#manual-job-status');
  const actions = document.querySelector('#manual-job-result');
  const entry = Object.fromEntries(new FormData(form));
  submit.disabled = true;
  actions.replaceChildren();
  actions.hidden = true;
  status.textContent = 'Saving the job…';
  try {
    const result = await api('/api/jobs/add', entry);
    if (typeof result?.id !== 'string' || !result.id) throw new Error('The saved job ID could not be verified.');
    const unchanged = Object.entries(entry).every(([name, value]) => form.elements[name].value === value);
    if (!result.existing && unchanged) form.reset();
    const saved = result.requisition_added ? 'Existing job updated with the requisition ID.'
      : result.existing ? 'This job is already saved.' : 'Job saved.';
    status.textContent = saved;
    const refreshed = rankedRecovery ? Promise.resolve() : refresh().catch(error => {
      if (!rankedRecovery) status.textContent = `${saved} Ranked jobs could not refresh. ${error.message}`;
    });
    const open = element('button', 'Open saved job');
    open.type = 'button';
    open.addEventListener('click', async () => {
      open.disabled = true;
      try {
        await refreshed;
        await openConfirmedSavedJob(result.id);
      } catch (error) {
        status.textContent = `${saved} Job details could not open. ${error.message}`;
      } finally { open.disabled = false; }
    });
    actions.append(open);
    actions.hidden = false;
    await refreshed;
  } catch (error) {
    status.textContent = error.message;
  } finally { submit.disabled = false; }
});
let discoveryFollowing=false;
let discoveryRequestPending = false;
let shownDiscoveryId=null;
let discoveryProgressVersion = 0;
function boardCompletionText(result) {
 const counts={postings:0,empty:0,filtered:0,unverified:0};
 for(const board of Array.isArray(result.history) ? result.history : []) {
  if(board.skipped==='rate_limited')continue;
  const sources=board.coverage?.sources;
  const source=Array.isArray(sources) && sources.length===1 ? sources[0] : null;
  if(source?.state==='ok' && Number.isSafeInteger(source.results) && source.results>0)counts.postings++;
  else if(source?.state==='empty' && source.results===0 && board.parsed===0 && board.rejected_urls===0)counts.empty++;
  else if(source?.state==='filtered')counts.filtered++;
  else counts.unverified++;
 }
 const lines=[`${result.cancelled?'Stopped':'Finished'} with ${result.processed ?? 0} of ${result.total ?? '?'} board ${result.total===1?'report':'reports'}.`];
 for(const [key,description] of [['postings','returned postings'],['empty','returned no listed jobs'],
                                  ['filtered','returned postings the app could not import'],
                                  ['unverified','could not be verified']]) {
  const count=counts[key];
  if(count)lines.push(`${count} ${count===1?'board':'boards'} ${description}.`);
 }
 if(Number.isSafeInteger(result.skipped) && result.skipped>0)lines.push(`${result.skipped} skipped after a provider rate limit.`);
 return lines.join(' ');
}
function listingBoardCheckText(check){return {found:'At refresh time, the exact saved listing URL appeared in the board response. Availability and application access are unverified.',not_seen:'At refresh time, the exact saved listing URL was not in this board response. It may have moved or be absent from the response; this does not establish closure.',changed:'The saved listing changed or could not be checked; review it again.',unavailable:'The board response could not be checked for this listing.'}[check?.status]||'';}
function renderDiscoveryHistory(history){const box=document.querySelector('#discovery-results');box.replaceChildren();for(const item of history || []){box.append(element('p',`${item.source}:${item.board} — ${item.summary}${item.source==='jobicy'?(item.has_more===true?' · First 50 only; more matches may exist.':' · First page only; listings are from the last 7 days.'):''}`));const check=listingBoardCheckText(item.listing_check);if(check)box.append(element('p',check,'review-label'));}}
/**
 * Collects board reports while refreshing saved jobs independently of the status loop.
 * @param {string} id Exact discovery run to collect.
 * @returns {Promise<void>} Resolves after completion or showing an explicit collection retry.
 */
async function followDiscovery(id) {
 if (discoveryFollowing || discoveryRequestPending) return;
 discoveryFollowing = true;
 const progressVersion = ++discoveryProgressVersion;
 const progress = document.querySelector('#discovery-progress');
 const cancel = document.querySelector('#discovery-cancel');
 const resume = document.querySelector('#discovery-resume');
 const key = 'waypoint-discovery';
 const clearReference = () => {
  if (sessionStorage.getItem(key) === id) sessionStorage.removeItem(key);
 };
 cancel.hidden = false;
 resume.hidden = true;
 let rendered = -1;
 let progressText = '';
 let refreshError = '';
 let refreshQueued = false;
 let refreshing = false;
 let stopRequested = false;

 /**
  * Requests a stop for this task while its controls still own the board run.
  * @returns {Promise<void>} Resolves after acknowledgement or restoring the retry.
  */
 async function requestStop() {
  if (stopRequested) return;
  stopRequested = true;
  cancel.setAttribute('aria-disabled', 'true');
  try {
   const receipt = await api('/api/discover/cancel', {task_id: id});
   if (receipt?.ok !== true) throw new Error('Board search stop receipt is incomplete');
   if (cancel.onclick === requestStop) notify('Stopping after the current fetch');
  } catch (error) {
   if (cancel.onclick !== requestStop) return;
   stopRequested = false;
   cancel.removeAttribute('aria-disabled');
   notify(error.message);
  }
 }

 cancel.onclick = requestStop;
 function showProgress(text = progressText) {
  progressText = text;
  if (progressVersion === discoveryProgressVersion) progress.textContent = text + refreshError;
 }

 async function refreshJobs() {
  refreshing = true;
  do {
   refreshQueued = false;
   try { await refreshBatchWorkspace(); refreshError = ''; }
   catch (error) { refreshError = ` Saved jobs could not refresh. ${error.message}`; }
   showProgress();
  } while (refreshQueued && progressVersion === discoveryProgressVersion);
  refreshing = false;
 }

 try {
  for (;;) {
   const result = await api('/api/discover/status', {task_id: id});
   const running = result?.status === 'running';
   if ((!running && result?.status !== 'complete' && result?.status !== 'failed') || !Array.isArray(result.history)) {
    throw new Error('Board discovery status is incomplete');
   }
   const hasNewReports = result.history.length !== rendered;
   if (hasNewReports) {
    rendered = result.history.length;
    renderDiscoveryHistory(result.history);
   }
   if (rendered > 0 && (hasNewReports || (!running && refreshError))) {
    refreshQueued = true;
    if (!refreshing) void refreshJobs();
   }
   if (!running) {
    clearReference();
    shownDiscoveryId = id;
    if (result.status === 'failed') {
     const reason = result.error || 'Discovery stopped.';
     showProgress(`Stopped after recording ${result.processed ?? 0} of ${result.total ?? '?'} board reports. ${reason}`);
     notify(reason);
    } else {
     showProgress(boardCompletionText(result));
    }
    return;
   }
   showProgress(`Boards processed: ${result.processed ?? 0} of ${result.total ?? '?'}.`);
   await new Promise(resolve => setTimeout(resolve, 1000));
  }
 } catch (error) {
  notify(error.message);
  if (error.message === 'Discovery run not found') clearReference();
  resume.hidden = !sessionStorage.getItem(key);
 } finally {
  discoveryFollowing = false;
  cancel.hidden = true;
  cancel.onclick = null;
  cancel.removeAttribute('aria-disabled');
 }
}
/**
 * Resumes the tab's saved board task or discovers a run through the local owner.
 * @returns {Promise<void>} Resolves after collecting any available run.
 * @throws {Error} The pending run could not be checked and the tab has no receipt.
 */
async function recoverDiscovery() {
 if (discoveryFollowing || discoveryRequestPending) return;
 const saved = sessionStorage.getItem('waypoint-discovery');
 if (saved) return followDiscovery(saved);

 discoveryRequestPending = true;
 let pending;
 try { pending = await api('/api/discover/pending', {}); }
 finally { discoveryRequestPending = false; }
 if (typeof pending?.active !== 'boolean') throw new Error('Board discovery owner is incomplete');
 const id = pending.active ? pending.task_id : pending.last?.task_id;
 if (pending.active && (typeof id !== 'string' || !id)) throw new Error('Board discovery owner is incomplete');
 if (typeof id !== 'string' || !id || (!pending.active && id === shownDiscoveryId)) return;
 sessionStorage.setItem('waypoint-discovery', id);
 await followDiscovery(id);
}

/**
 * Saves a board-run identity before admission and follows that exact run.
 * A prior saved receipt must be collected before starting another run.
 * @param {Array<{source: string, board: string}>} targets Ordered boards to import.
 * @param {string|null} [planDigest=null] Current phrase plan binding, when supplied.
 * @param {string|null} [listingId=null] Exact saved listing for a source-board check.
 * @returns {Promise<void>} Resolves after collecting the admitted run or reporting a failure.
 */
async function startDiscovery(targets, planDigest = null, listingId = null) {
 if (discoveryFollowing || discoveryRequestPending) {
  notify('A board search is already in progress.');
  return;
 }
 const key = 'waypoint-discovery';
 if (sessionStorage.getItem(key)) {
  notify('Recover the earlier board search before starting another.');
  await recoverDiscovery().catch(error => notify(`Could not recover board search: ${error.message}`));
  return;
 }
 discoveryRequestPending = true;
 let id;
 try {
  const requestId = newDraftRequestId();
  id = `discovery-${requestId}`;
  sessionStorage.setItem(key, id);
  const result = await api('/api/discover/start', {targets, plan_digest: planDigest, listing_id: listingId, request_id: requestId});
  if (result?.task_id !== id) throw new Error('Board search start receipt did not match its request');
 } catch (error) {
  notify(error.message);
  if (!id || (error.httpStatus >= 400 && error.httpStatus < 500 && error.httpStatus !== 408)) {
   if (sessionStorage.getItem(key) === id) sessionStorage.removeItem(key);
   return;
  }
  // Admission may have succeeded. Follow its preallocated ID, not another run.
 } finally { discoveryRequestPending = false; }
 if (sessionStorage.getItem(key) !== id) return;
 renderDiscoveryHistory([]);
 await followDiscovery(id);
}
document.querySelector('#discovery').addEventListener('submit',event=>{event.preventDefault();const form=event.currentTarget;startDiscovery([{source:form.elements.source.value,board:form.elements.board.value}]);});
const pendingSearchPhraseChoices = new WeakMap();

/**
 * Renders suggested phrases and binds each action to the reviewed planner input.
 * @param {string[]} queries Suggested phrases available for review.
 * @param {string} inputDigest Revision of the qualifications and preferences used by the planner.
 * @param {number} omittedPrivate Count of suggestions dropped for detected personal identifiers.
 * @param {number} omittedInvalid Count of unusable suggestions.
 * @param {object} [coverage] Counts of included and omitted planner inputs.
 * @returns {void}
 */
function renderSearchPlan(queries,inputDigest,omittedPrivate,omittedInvalid,coverage){
 const box=document.querySelector('#search-phrases');
 box.replaceChildren(element('p','Review each phrase before searching: the model can invent specialties or seniority, omit work-arrangement preferences, or include personal details. Some phrases may be broad; check each listing against your requirements. Edit or discard unsuitable phrases.'));
 if(coverage){
  const limited=coverage.oversized>0 || coverage.over_limit>0;
  const shortened=coverage.instructions_total_chars>coverage.instructions_used_chars;
  if(limited || shortened || coverage.repeated>0){
   const used=coverage.repeated>0
    ? `The local model received ${coverage.prompt_facts} distinct ${coverage.prompt_facts===1?'qualification':'qualifications'} from ${coverage.included} of ${coverage.reviewed_total} reviewed claims. ${coverage.repeated} ${coverage.repeated===1?'claim repeated':'claims repeated'} text already included.`
    : `Planning used ${coverage.included} of ${coverage.reviewed_total} reviewed qualifications.`;
   const excluded=limited?` ${coverage.oversized} were too long and ${coverage.over_limit} exceeded the inventory limit.`:'';
   const preferences=shortened?' Some search preferences were not included.':'';
   box.append(element('p',`${used}${excluded}${preferences} Review and adjust the phrases.`,'review-label'));
  }
 }
 if (Number.isSafeInteger(omittedPrivate) && omittedPrivate > 0) {
  box.append(element('p', `${omittedPrivate} suggested ${omittedPrivate === 1 ? 'phrase was' : 'phrases were'} omitted due to known personal identifiers. Check every remaining phrase; this check is not exhaustive.`, 'review-label'));
 }
 if (Number.isSafeInteger(omittedInvalid) && omittedInvalid > 0) {
  box.append(element('p', `${omittedInvalid} unusable model ${omittedInvalid === 1 ? 'suggestion was' : 'suggestions were'} omitted.`, 'review-label'));
 }
 const seenTerms = new Set();
 for (const query of queries) {
  const row = element('div', '', 'search-phrase');
  row.append(element('span', query));
  const key = query.trim().toLowerCase().split(/\s+/).sort().join(' ');
  if (seenTerms.has(key)) row.append(element('p', 'Same terms as an earlier phrase; search engines may still treat the order differently.', 'footnote'));
  seenTerms.add(key);
  for (const [label, selector] of [['Use on Jobicy', '#jobicy-search input[name=keyword]'], ['Use on web', '#web-search input[name=query]']]) {
   const choice = element('button', label);
   choice.type = 'button';
   if (label === 'Use on Jobicy' && query.length > 50) {
    choice.disabled = true;
    choice.title = 'Jobicy accepts up to 50 characters; edit this phrase before using it there.';
    row.append(element('p', 'Jobicy accepts up to 50 characters; shorten this phrase to search there.', 'footnote'));
   }
   choice.addEventListener('click', () => applySearchPlanPhrase(query, inputDigest, box, choice, document.querySelector(selector)));
   row.append(choice);
  }
  const add = element('button', 'Add to web batch');
  add.type = 'button';
  add.addEventListener('click', () => appendSearchPlanToWebBatch(query, inputDigest, box, add));
  row.append(add);
  box.append(row);
 }
}

/**
 * Retires the tab's reviewed plan after the owner confirms that its inputs changed.
 * @param {HTMLElement} box Suggestions panel to replace with the renewal message.
 * @returns {void}
 */
function expireSearchPlan(box) {
 sessionStorage.removeItem('waypoint-search-plan');
 box.replaceChildren(element('p', 'Profile, qualifications or search instructions changed; generate new phrases.', 'review-label'));
}

/**
 * Applies a phrase to one search field after verifying that its planner revision is current.
 * @param {string} query Suggested phrase selected by the user.
 * @param {string} digest Planner input revision bound to that phrase.
 * @param {HTMLElement} box Suggestions panel that owns the action.
 * @param {HTMLButtonElement} button Phrase action that stays disabled until verification finishes.
 * @param {HTMLInputElement} field Search input to update if the choice still owns it.
 * @returns {Promise<void>} Resolves after applying the current choice or reporting a verification error.
 */
async function applySearchPlanPhrase(query, digest, box, button, field) {
 const request = {};
 pendingSearchPhraseChoices.set(field, request);
 button.disabled = true;
 const ownsField = () => button.isConnected && pendingSearchPhraseChoices.get(field) === request;
 try {
  const result = await api('/api/search-plan/current', {input_digest: digest});
  if (!ownsField()) return;
  if (!result.current) {
   expireSearchPlan(box);
   return;
  }
  const details = field.closest('details.manual-job');
  if (details) details.open = true;
  field.value = query;
  field.dataset.planDigest = digest;
  field.dataset.planQuery = query;
  field.focus();
 } catch (error) {
  if (ownsField()) notify(`Could not verify search phrases: ${error.message}`);
 } finally {
  if (pendingSearchPhraseChoices.get(field) === request) pendingSearchPhraseChoices.delete(field);
  button.disabled = false;
 }
}

/**
 * Appends an approved phrase to the editable web batch while the suggestion remains visible.
 * @param {string} query Suggested phrase selected by the user.
 * @param {string} digest Planner input revision required by the batch.
 * @param {HTMLElement} box Suggestions panel that owns the action.
 * @param {HTMLButtonElement} button Batch action that stays disabled until verification finishes.
 * @returns {Promise<void>} Resolves after appending the phrase or reporting a verification error.
 */
async function appendSearchPlanToWebBatch(query, digest, box, button) {
 button.disabled = true;
 try {
  const current = await api('/api/search-plan/current', {input_digest: digest});
  if (!button.isConnected) return;
  if (!current.current) {
   expireSearchPlan(box);
   return;
  }
  const field = document.querySelector('#web-search-batch textarea[name=queries]');
  const binding = searchPlanBinding(field);
  if (binding && binding !== digest) throw new Error('Clear the previous suggested batch before adding phrases from a new plan');
  const lines = field.value.split(/\r?\n/).map(line => line.trim()).filter(Boolean);
  if (lines.some(line => line.toLowerCase() === query.toLowerCase())) {
   notify('Phrase is already in the web batch');
   return;
  }
  if (lines.length >= 10) throw new Error('The web batch can contain at most 10 phrases');
  lines.push(query);
  field.value = lines.join('\n');
  field.dataset.planDigest = digest;
  field.dataset.planQuery = field.value;
  const details = field.closest('details');
  if (details) details.open = true;
  field.focus();
  notify('Phrase added; review the batch before searching');
 } catch (error) {
  if (button.isConnected) notify(`Could not add search phrase: ${error.message}`);
 } finally { button.disabled = false; }
}
function modelTaskStopButton(endpoint,taskId){
 const button=element('button','Stop');
 button.type='button';
 button.addEventListener('click',async()=>{
  button.disabled=true;
  button.textContent='Stopping…';
  try{await api(endpoint,{task_id:taskId});}
  catch(error){button.disabled=false;button.textContent='Stop';notify(error.message);}
 });
 return button;
}
let searchPlanFollowing=false;

/**
 * Adds a keyboard-accessible retry for an existing search task.
 * @param {HTMLElement} panel Panel showing the collection error.
 * @param {string} label Retry action label.
 * @param {HTMLButtonElement} submit Start button to hold while collecting.
 * @param {function(): boolean} ownsTask Checks that the tab still owns the same task.
 * @param {function(): Promise<HTMLButtonElement|undefined>} collect Reads the task and returns any replacement retry.
 * @returns {HTMLButtonElement} Mounted retry control.
 */
function appendSearchTaskRetry(panel, label, submit, ownsTask, collect) {
 const retry = element('button', label);
 retry.type = 'button';
 retry.addEventListener('click', async () => {
  if (submit.disabled || retry.disabled || !ownsTask()) return;
  submit.disabled = true;
  retry.disabled = true;
  let nextRetry;
  try { nextRetry = await collect(); }
  finally { submit.disabled = false; }
  (nextRetry || submit).focus();
 });
 panel.append(retry);
 return retry;
}

/**
 * Collects the selected phrase plan and renders its verified input binding.
 * @param {string} id Exact phrase planning task to collect or replay.
 * @returns {Promise<void>} Resolves after showing the plan or a confirmed cancellation.
 * @throws {Error} Collection failed, the plan was superseded, or the receipt was incomplete.
 */
async function followSearchPlan(id) {
 if (searchPlanFollowing) return;
 searchPlanFollowing = true;
 const panel = document.querySelector('#search-phrases');
 const stop = modelTaskStopButton('/api/search-plan/cancel', id);
 panel.append(stop);
 try {
  let result;
  do {
   await new Promise(resolve => setTimeout(resolve, 1500));
   result = await api('/api/search-plan/status', {task_id: id});
  } while (result?.status === 'running');
  if (['cancelled', 'failed', 'stale'].includes(result?.status)) {
   const key = 'waypoint-search-plan';
   if (sessionStorage.getItem(key) === id) sessionStorage.removeItem(key);
   if (result.status === 'cancelled') {
    panel.replaceChildren(element('p', 'Search planning stopped.'));
    return;
   }
   const fallback = result.status === 'stale' ? 'Search inputs changed; generate new phrases.' : 'Search planning failed';
   throw new Error(result.error || fallback);
  }
  if (result?.status !== 'complete' || typeof result.input_digest !== 'string' || !result.input_digest
      || !Array.isArray(result.queries) || result.queries.some(query => typeof query !== 'string')) {
   throw new Error('Search plan result is incomplete');
  }
  renderSearchPlan(result.queries, result.input_digest, result.omitted_private, result.omitted_invalid, result.source_coverage);
 } finally {
  stop.remove();
  searchPlanFollowing = false;
 }
}

/**
 * Collects the tab's phrase plan and offers recovery without starting another plan.
 * @param {string} id Saved planning task ID.
 * @param {HTMLButtonElement} submit Planning button associated with the collection.
 * @returns {Promise<HTMLButtonElement|undefined>} A retry control when the task can still be collected.
 */
async function collectSearchPlan(id, submit) {
 try { await followSearchPlan(id); }
 catch (error) {
  const panel = document.querySelector('#search-phrases');
  const key = 'waypoint-search-plan';
  const ownsTask = () => sessionStorage.getItem(key) === id;
  if (error.message === 'Search plan not found') {
   if (ownsTask()) sessionStorage.removeItem(key);
   panel.replaceChildren(element('p', 'The previous search plan is no longer available.', 'review-label'));
   return;
  }
  panel.replaceChildren(element('p', error.message, 'review-label'));
  if (ownsTask()) return appendSearchTaskRetry(panel, 'Recover search phrases', submit, ownsTask, () => collectSearchPlan(id, submit));
 }
}

/**
 * Finds a phrase plan whose start response may have been lost and collects it.
 * @param {HTMLButtonElement} submit Planning button associated with the collection.
 * @returns {Promise<boolean>} True when the planner reported a task to collect.
 */
async function recoverPendingSearchPlan(submit) {
 const pending = await api('/api/search-plan/pending', {});
 if (typeof pending?.task_id !== 'string' || !pending.task_id) return false;
 sessionStorage.setItem('waypoint-search-plan', pending.task_id);
 document.querySelector('#search-phrases').replaceChildren(element('p', 'Resuming local search planning…'));
 await collectSearchPlan(pending.task_id, submit);
 return true;
}

document.querySelector('#plan-search').addEventListener('click', async event => {
 const button = event.currentTarget;
 if (button.disabled) return;
 const panel = document.querySelector('#search-phrases');
 button.disabled = true;
 panel.replaceChildren(element('p', 'Generating phrases locally…'));
 try {
  const started = await api('/api/search-plan/start', {});
  if (typeof started?.task_id !== 'string' || !started.task_id) throw new Error('Search plan start receipt is incomplete');
  sessionStorage.setItem('waypoint-search-plan', started.task_id);
  await collectSearchPlan(started.task_id, button);
 } catch (error) {
  panel.replaceChildren(element('p', error.message, 'review-label'));
  try { await recoverPendingSearchPlan(button); }
  catch (recoveryError) { notify(`Could not resume search planning: ${recoveryError.message}`); }
 } finally { button.disabled = false; }
});

/**
 * Restores the pending or previously saved planning task after the tab opens.
 * @returns {Promise<void>} Resolves after the planning button is ready again.
 */
async function restoreSearchPlan() {
 const button = document.querySelector('#plan-search');
 button.disabled = true;
 try {
  try { if (await recoverPendingSearchPlan(button)) return; }
  catch (error) { notify(`Could not check for a pending search plan: ${error.message}`); }
  const saved = sessionStorage.getItem('waypoint-search-plan');
  if (saved) await collectSearchPlan(saved, button);
 } finally { button.disabled = false; }
}
void restoreSearchPlan();
function searchPlanBinding(field){if(!field.dataset.planDigest)return null;if(field.value!==field.dataset.planQuery){delete field.dataset.planDigest;delete field.dataset.planQuery;return null;}return field.dataset.planDigest;}
for (const selector of ['#jobicy-search input[name=keyword]', '#web-search input[name=query]', '#web-search-batch textarea[name=queries]']) {
 const field = document.querySelector(selector);
 field.addEventListener('input', () => {
  pendingSearchPhraseChoices.delete(field);
  delete field.dataset.planDigest;
  delete field.dataset.planQuery;
 });
}
document.querySelector('#jobicy-search').addEventListener('submit',event=>{event.preventDefault();const field=event.currentTarget.elements.keyword,keyword=field.value.trim();if([...keyword].length<3 || [...keyword].length>50){notify('Use a keyword of 3 to 50 characters');return;}startDiscovery([{source:'jobicy',board:keyword}],searchPlanBinding(field));});
document.querySelector('#discovery-batch').addEventListener('submit',event=>{event.preventDefault();const lines=event.currentTarget.elements.boards.value.split(/\r?\n/).map(line=>line.trim()).filter(Boolean);const targets=lines.map(line=>{const parts=line.split(':');return {source:(parts[0] || '').trim().toLowerCase(),board:(parts[1] || '').trim(),valid:parts.length===2};});if(!targets.length || targets.length>10 || targets.some(item=>!item.valid || !['greenhouse','lever','lever-eu','ashby'].includes(item.source) || !/^[A-Za-z0-9_-]{1,100}$/.test(item.board))){notify('Use 1–10 lines like greenhouse:board, lever:board, lever-eu:board or ashby:board');return;}startDiscovery(targets.map(({source,board})=>({source,board})));});
document.querySelector('#discovery-resume').addEventListener('click',()=>{const id=sessionStorage.getItem('waypoint-discovery');if(id)followDiscovery(id);});
recoverDiscovery().catch(error=>notify(`Could not recover board search: ${error.message}`));

document.querySelector('#fact-form').addEventListener('submit', async event => {
  event.preventDefault();
  const form = event.currentTarget;
  const button = form.querySelector('button');
  if (button.disabled) return;
  button.disabled = true;
  try {
    await api('/api/facts', Object.fromEntries(new FormData(form)));
    form.reset();
    try {
      await refreshAfterQualificationChange();
      notify('Qualification saved');
    } catch (error) {
      notify(`Qualification saved. The list could not refresh. ${error.message}`);
    }
  } catch (error) {
    notify(error.message);
  } finally {
    button.disabled = false;
  }
});
document.querySelector('#edit-preferences').addEventListener('click',()=>{setWorkspaceView('profile');document.querySelector('#profile-editor').open=true;document.querySelector(profileLoaded?'#profile-form [name=instructions]':'#profile-editor summary').focus();});
function planProfileRebase(baseline,draft,saved){if(!baseline||!draft||!saved||typeof baseline!=='object'||typeof draft!=='object'||typeof saved!=='object'||Array.isArray(baseline)||Array.isArray(draft)||Array.isArray(saved))throw new Error('Profile comparison is unavailable');const merged={},conflicts=[],adopted=[];for(const [key,value] of Object.entries(draft)){const base=baseline[key]??'',latest=saved[key]??'';if(typeof value!=='string'||typeof base!=='string'||typeof latest!=='string')throw new Error('Profile comparison is unavailable');if(value===base){merged[key]=latest;if(latest!==base)adopted.push(key);}else{merged[key]=value;if(latest!==base&&latest!==value)conflicts.push(key);}}return {merged,conflicts,adopted};}
async function offerProfileRebase(form) {
  form.querySelector('[data-profile-rebase]')?.remove();
  const box = element('div', '', 'wide review-label');
  box.setAttribute('data-profile-rebase', '');
  box.setAttribute('role', 'status');
  box.append(element('p', 'Loading the latest saved personal details for comparison…'));
  form.append(box);
  try {
    const {profile, profile_revision: revision} = await api('/api/profile');
    if (typeof revision !== 'string' || !/^[0-9a-f]{64}$/.test(revision)
      || !profile || typeof profile !== 'object' || Array.isArray(profile)) {
      throw new Error('Current details are unavailable');
    }
    box.replaceChildren(element('p', 'Your edits are still here. Rebase to bring in the fields you left unchanged. Review any conflicting fields before saving.'));
    const rebase = element('button', 'Compare and rebase edits');
    rebase.type = 'button';
    rebase.addEventListener('click', () => {
      const restoreFocus = document.activeElement === rebase;
      const save = form.querySelector('button[type=submit]');
      try {
        const draft = Object.fromEntries(new FormData(form));
        const {merged, conflicts} = planProfileRebase(profileEditBaseline, draft, profile);
        for (const [key, value] of Object.entries(merged)) {
          const field = form.elements[key];
          if (!field) throw new Error('A profile field is unavailable');
          if (field.tagName === 'SELECT' && ![...field.options].some(option => option.value === value)) {
            throw new Error('A saved selection is unavailable. Copy your edits and reload');
          }
        }
        for (const [key, value] of Object.entries(merged)) form.elements[key].value = value;
        if (form.elements.career_history) globalThis.CandidateHistory?.load(form.elements.career_history.value);
        profileEditRevision = revision;
        profileEditBaseline = Object.fromEntries(Object.keys(draft).map(key => [key, profile[key] ?? '']));
        const labels = conflicts.map(key => {
          const label = form.elements[key].labels?.[0]?.textContent?.trim();
          return label ? Array.from(label).slice(0, 100).join('') : (key === 'career_history' ? 'Career history' : key);
        });
        box.replaceChildren(element('p', labels.length
          ? `Rebased. Review the conflicting fields before saving (${labels.join(', ')}).`
          : 'Rebased with no conflicting fields. Review the details before saving.'));
        if (restoreFocus) {
          const firstConflict = conflicts.map(key => form.elements[key]).find(field =>
            typeof field?.focus === 'function' && field.type !== 'hidden' && !field.disabled && !field.hidden);
          (firstConflict ?? save)?.focus();
        }
      } catch (error) {
        box.replaceChildren(element('p', `${error.message}. Your edits are still here.`));
        if (restoreFocus) save?.focus();
      }
    });
    box.append(rebase);
  } catch (error) {
    box.replaceChildren(element('p', `${error.message}. Your edits remain here. Copy them before reloading.`));
  }
}
document.querySelector('#profile-form').addEventListener('submit', async event => {
  event.preventDefault();
  const form = event.currentTarget;
  const button = form.querySelector('button[type=submit]');
  const submittedFromForm = form.contains(document.activeElement);
  button.disabled = true;
  try {
    const values = Object.fromEntries(new FormData(form));
    if (typeof profileEditRevision !== 'string' || !/^[0-9a-f]{64}$/.test(profileEditRevision)) {
      throw new Error('Personal details could not be versioned. Copy your edits and reload before saving.');
    }
    const saved = await api('/api/profile', { ...values, _expected_profile_revision: profileEditRevision });
    profileEditRevision = typeof saved.profile_revision === 'string' && /^[0-9a-f]{64}$/.test(saved.profile_revision)
      ? saved.profile_revision : null;
    profileEditBaseline = values;
    form.querySelector('[data-profile-rebase]')?.remove();
    try {
      await (rankedRecovery || !stateRefreshApplied ? refreshSavedProfile() : refresh());
    } catch (error) {
      notify(`Personal details saved. The workspace could not refresh. ${error.message}`);
      return;
    }
    autoFitPaused = false;
    autoFitAttempted.clear();
    scheduleAutomaticFit();
    if ([...new FormData(form)].some(([key, value]) => value !== values[key])) {
      notify('Earlier edits were saved. Your latest changes are still open.');
      return;
    }
    const editor = document.querySelector('#profile-editor');
    const focused = document.activeElement;
    editor.open = false;
    if (form.contains(focused) || (submittedFromForm && focused === document.body)) {
      editor.querySelector('summary')?.focus();
    }
    notify('Personal details saved locally');
  } catch (error) {
    notify(error.message);
    if (error.httpStatus === 409 && error.code === 'profile_changed') await offerProfileRebase(form);
  } finally {
    button.disabled = false;
  }
});
const documentForm = document.querySelector('#document-form');
const documentUploadStatus = document.querySelector('#document-upload-status');
function showDocumentUploadStatus(message, invalid = false) {
  documentUploadStatus.textContent = message;
  documentUploadStatus.classList.toggle('review-label', invalid);
  if (invalid) documentForm.elements.file.setAttribute('aria-invalid', 'true');
  else documentForm.elements.file.removeAttribute('aria-invalid');
}
documentForm.elements.file.addEventListener('change', () => showDocumentUploadStatus(''));
documentForm.addEventListener('submit', async event => {
  event.preventDefault();
  const file = documentForm.elements.file.files[0];
  const button = documentForm.querySelector('button');
  if (!file) return;
  if (file.size > 10 * 1024 * 1024) {
    showDocumentUploadStatus('Choose a file up to 10 MiB.', true);
    documentForm.elements.file.focus();
    return;
  }
  button.disabled = documentForm.elements.file.disabled = true;
  showDocumentUploadStatus('Saving document locally…');
  try {
    const response = await fetch('/api/documents/upload', {
      method: 'POST', headers: { 'X-Workspace-Token': token, 'X-Document-Name': encodeURIComponent(file.name) }, body: file,
    });
    if (!response.ok) {
      const error = await response.json();
      throw new Error(error.error || 'Upload failed');
    }
    documentForm.reset();
    showDocumentUploadStatus(`${file.name} saved locally.`);
    await refreshDocumentLibrary().catch(error => showDocumentUploadStatus(`Document saved locally. The library could not refresh. ${error.message}`));
  } catch (error) {
    showDocumentUploadStatus(error.message, true);
  } finally {
    button.disabled = documentForm.elements.file.disabled = false;
  }
});
async function openSavedWorkspace() {
  let resume = false;
  if (launchToken) rememberRankedPagesOnReload(false);
  else {
    try { resume = sessionStorage.getItem(rankedPagesOnReloadKey) === 'true'; } catch (_) {}
  }
  let rankedError;
  if (resume) {
    await Promise.resolve();
    showRankedRecovery({resume: true});
  } else {
    try {
      await refresh();
      if (fitBatch) void runFitBatch();
      return;
    } catch (error) { rankedError = error; }
  }
  if (fitBatch) void runFitBatch();
  if (!profileLoaded) void refreshSavedProfile().catch(showProfileReadFailure);
  if (!qualificationSequence) void refreshSavedQualifications().catch(showQualificationReadFailure);
  try {
    await refreshDocumentLibrary();
    if (rankedError) notify(`Could not load saved jobs. Your saved documents are available. ${rankedError.message}`);
  } catch (libraryError) {
    const subjects = rankedError ? 'saved jobs or documents' : 'saved documents';
    notify(`Could not load ${subjects}. ${libraryError.message}`);
  }
}
void openSavedWorkspace();

let draftBatch=null,draftBatchRunning=false;
function saveDraftBatch(){if(draftBatch)sessionStorage.setItem('waypoint-draft-batch',JSON.stringify(draftBatch));else sessionStorage.removeItem('waypoint-draft-batch');}
function draftBatchTotal(batch){return batch.ids.length*(batch.kind==='both'?2:1);}
function renderDraftBatch() {
 const button = document.querySelector('#batch-draft');
 const stop = document.querySelector('#batch-draft-stop');
 const skip = document.querySelector('#batch-draft-skip');
 const status = document.querySelector('#batch-draft-status');
 const log = document.querySelector('#batch-draft-log');
 button.textContent = draftBatch ? 'Resume drafting' : 'Draft selected with local AI';
 button.hidden = rankedRecovery && !draftBatch;
 stop.hidden = !draftBatch;
 stop.disabled = !!draftBatch?.stop && draftBatchRunning;
 skip.hidden = !(draftBatch?.starting && !draftBatchRunning);
 skip.disabled = draftBatchRunning;
 if (draftBatch) {
  status.textContent = `Drafting: ${draftBatch.index} of ${draftBatchTotal(draftBatch)} documents processed${draftBatch.stop ? ' · stopping after current draft' : ''}.`;
  log.replaceChildren(...draftBatch.events.map(event => element('p', event, 'footnote')));
 }
 updateReviewSelection();
}

/**
 * Resolves the job and document kind at the batch's current position.
 * @param {object} batch Saved batch with a valid index in its document sequence.
 * @returns {{id:string,kind:string}} The saved job ID and requested document kind.
 */
function draftBatchItem(batch) {
 if (batch.kind !== 'both') return {id: batch.ids[batch.index], kind: batch.kind};
 return {id: batch.ids[Math.floor(batch.index / 2)], kind: batch.index % 2 === 0 ? 'cv' : 'cover_letter'};
}

const draftBatchSkipReasons = new Map([
 ['archived', 'The job is archived.'],
 ['unavailable', 'The posting is closed or unverified.'],
 ['not_shortlisted', 'The job needs to be shortlisted.'],
 ['missing', 'The job is no longer saved.'],
]);

/**
 * Records a definitive outcome and clears the in-flight request before the next item.
 * @param {string} event Outcome for the current job and document kind.
 * @returns {void}
 */
function advanceDraftBatch(event) {
 draftBatch.events.push(event);
 draftBatch.index++;
 draftBatch.task = null;
 draftBatch.starting = false;
 saveDraftBatch();
 renderDraftBatch();
}

/**
 * Continues an explicitly selected batch and persists its position after each result.
 * @returns {Promise<void>} Resolves after finishing or showing a pause or failure in the toolbar.
 */
async function runDraftBatch() {
 if (!draftBatch || draftBatchRunning) return;
 draftBatchRunning = true;
 let message = '';
 renderDraftBatch();
 try {
  while (draftBatch.index < draftBatchTotal(draftBatch)) {
   if (draftBatch.stop && !draftBatch.task) break;
   const {id, kind} = draftBatchItem(draftBatch);
   let job = draftBatch.task ? state.jobs.find(item => item.job.id === id)?.job : undefined;
   if (draftBatch.starting) {
    if (!draftBatch.task) throw new Error('The start response was lost. Check pending and saved drafts before stopping this batch.');
    const pending = await api('/api/draft/pending', {});
    if (pending.task_id === draftBatch.task && pending.job_id === id) {
     draftBatch.starting = false;
     saveDraftBatch();
    } else if (pending.task_id) {
     throw new Error('Another draft is pending. Finish it before resuming this batch.');
    } else {
     try {
      const saved = await api('/api/draft/read', {id, draft_id: draftBatch.task});
      if (saved.result?.kind !== kind) throw new Error('The saved draft type did not match the batch.');
      draftBatch.starting = false;
      saveDraftBatch();
     } catch (_) {
      throw new Error('The draft start could not be confirmed. Check saved drafts before stopping this batch.');
     }
    }
   }
   if (!draftBatch.task) {
    [job] = await readReviewQueueJobs([id]);
    if (draftBatch.stop) break;
    if (job.status !== 'ready') {
     advanceDraftBatch(`${draftBatchLabel(job, kind)}: Skipped. ${draftBatchSkipReasons.get(job.status)}`);
     continue;
    }
    const pending = await api('/api/draft/pending', {});
    if (draftBatch.stop) break;
    if (pending.task_id) throw new Error('Another draft is pending. Finish it before resuming this batch.');
    draftBatch.task = newDraftRequestId();
    draftBatch.starting = true;
    saveDraftBatch();
    let started;
    try {
     started = await api('/api/draft/start', {id, kind, priority_ids: [], request_id: draftBatch.task, batch: true});
    } catch (error) {
     if (error.code !== 'draft_batch_job_unavailable') throw error;
     advanceDraftBatch(`${draftBatchLabel(job, kind)}: Skipped. ${error.message}`);
     continue;
    }
    if (started.task_id !== draftBatch.task) throw new Error('Draft identity did not match the request. Check pending drafts.');
    draftBatch.starting = false;
    saveDraftBatch();
   }
   let result;
   try {
    do {
     await new Promise(resolve => setTimeout(resolve, 1500));
     result = await api('/api/draft/status', {task_id: draftBatch.task, job_id: id, kind});
    } while (result.status === 'running');
   } catch (error) {
    if (error.message !== 'Draft task not found') throw error;
    const saved = await api('/api/draft/read', {id, draft_id: draftBatch.task});
    if (saved.result?.kind !== kind) throw new Error('The saved draft type did not match the batch.');
    result = {...saved.result, status:'complete', saved:true, current:saved.current, job:saved.job};
   }
   if ((result.job_id !== undefined && result.job_id !== id) || (result.kind !== undefined && result.kind !== kind)) {
    throw new Error('The draft response did not match the saved job and document type.');
   }
   if (result.job?.id === id) job = result.job;
   const label = draftBatchLabel(job, kind);
   const outcome = result.status !== 'complete' ? `Could not draft: ${result.error || 'unknown error'}`
    : result.saved !== true ? 'Draft could not be saved securely. Review it before continuing'
     : result.current === false ? 'Saved as historical because inputs changed' : 'Draft saved for review';
   if (result.status === 'complete' && result.saved !== true) {
    draftBatch.events.push(`${label}: ${outcome}.`);
    if (job?.title !== undefined) {
     if (result.current === false) {
      setWorkspaceView('applications');
      showHistoricalDraft(document.querySelector('#packet'), result.draft);
     } else showLetter(job, result.draft, result.digest, draftBatch.task);
    }
    throw new Error('The completed draft was not saved securely. Review it before continuing.');
   }
   advanceDraftBatch(`${label}: ${outcome}.`);
  }
  const {index, stop} = draftBatch;
  const total = draftBatchTotal(draftBatch);
  draftBatch = null;
  saveDraftBatch();
  message = `Drafting ${stop ? 'stopped' : 'finished'}: ${index} of ${total} documents processed. Review saved drafts on each job.`;
 } catch (error) {
  message = `Drafting paused: ${error.message}`;
 } finally {
  draftBatchRunning = false;
  renderDraftBatch();
  document.querySelector('#batch-draft-status').textContent = message;
 }
}

function draftBatchLabel(job, kind) {
 const role = job?.title === undefined ? 'Selected job' : `${job.title} · ${job.employer}`;
 return `${role} · ${kind === 'cv' ? 'CV' : 'Cover letter'}`;
}
document.querySelector('#batch-draft').addEventListener('click',()=>{if(draftBatch){void runDraftBatch();return;}if(!reviewSelectedJobs.size||reviewSelectedJobs.size>10)return;draftBatch={ids:[...reviewSelectedJobs],kind:document.querySelector('#batch-draft-kind').value,index:0,task:null,starting:false,stop:false,events:[]};saveDraftBatch();void runDraftBatch();});
document.querySelector('#batch-draft-skip').addEventListener('click',async()=>{if(!draftBatch?.starting||draftBatchRunning)return;draftBatchRunning=true;let failure='';renderDraftBatch();try{const batch=draftBatch,{id,kind}=draftBatchItem(batch),pending=await api('/api/draft/pending',{});if(pending.task_id)throw new Error('A draft is pending. Resume or finish it before skipping.');if(!batch.task)throw new Error('This older batch has no request identifier to check. Stop the batch and inspect saved drafts.');try{await api('/api/draft/read',{id,draft_id:batch.task});throw new Error('A matching saved draft exists. Resume the batch to collect it.');}catch(error){if(error.message!=='Saved draft not found')throw error;}const job=state.jobs.find(row=>row.job.id===id)?.job,label=job?`${job.title} · ${job.employer}`:'Selected job';batch.events.push(`${label} · ${kind==='cv'?'CV':'Cover letter'}: Skipped after the start could not be confirmed.`);batch.index++;batch.task=null;batch.starting=false;saveDraftBatch();}catch(error){failure=error.message;}finally{draftBatchRunning=false;renderDraftBatch();}if(failure){document.querySelector('#batch-draft-status').textContent=`Cannot skip: ${failure}`;return;}void runDraftBatch();});
document.querySelector('#batch-draft-stop').addEventListener('click',()=>{if(!draftBatch)return;if(draftBatch.starting&&!draftBatchRunning){draftBatch=null;saveDraftBatch();renderDraftBatch();document.querySelector('#batch-draft-status').textContent='Batch stopped. Check pending and saved drafts before starting another.';return;}draftBatch.stop=true;saveDraftBatch();renderDraftBatch();if(!draftBatchRunning)void runDraftBatch();});
try{const saved=JSON.parse(sessionStorage.getItem('waypoint-draft-batch')||'null');if(saved&&Array.isArray(saved.ids)&&saved.ids.length>0&&saved.ids.length<=10&&saved.ids.every(id=>typeof id==='string')&&['cv','cover_letter','both'].includes(saved.kind)&&Number.isInteger(saved.index)&&saved.index>=0&&saved.index<=draftBatchTotal(saved)&&Array.isArray(saved.events)){draftBatch=saved;renderDraftBatch();document.querySelector('#batch-draft-status').textContent='Draft batch paused. Resume when ready.';}else sessionStorage.removeItem('waypoint-draft-batch');}catch(_){sessionStorage.removeItem('waypoint-draft-batch');}
function saveReviewQueue() {
  try {
    sessionStorage.setItem('waypoint-review-queue', JSON.stringify(reviewQueue));
    reviewQueueSaved = true;
  } catch (_) { reviewQueueSaved = false; }
}
function syncReviewQueueJobAction(button) {
  const queued = reviewQueue.includes(button.dataset.queueJob);
  button.textContent = queued ? 'Remove from form review queue' : 'Add to form review queue';
  const full = !queued && reviewQueue.length >= 20;
  button.disabled = reviewQueueBusy || full;
  button.title = full ? 'The form review queue holds up to 20 jobs.' : '';
  return queued;
}

function reviewQueueJobAction(job) {
  const button = element('button', '', 'button-secondary');
  button.type = 'button';
  button.dataset.queueJob = job.id;
  button.dataset.jobFocus = 'queue';
  syncReviewQueueJobAction(button);
  button.addEventListener('click', () => {
    const queued = syncReviewQueueJobAction(button);
    if (button.disabled) return;
    reviewQueue = queued ? reviewQueue.filter(id => id !== job.id) : [...reviewQueue, job.id];
    saveReviewQueue();
    renderReviewQueue();
    notify(queued ? 'Job removed from the form review queue.' : 'Job added to the form review queue.');
  });
  return button;
}

function updateReviewSelection(){const browseOnly=['archived','availability'].includes(document.querySelector('#job-visibility-filter')?.value);document.querySelector('#review-selected-count').textContent=`${reviewSelectedJobs.size} selected for review`;document.querySelector('#queue-reviews').disabled=browseOnly||reviewQueueBusy||reviewSelectedJobs.size===0||reviewSelectedJobs.size>20||reviewQueue.length>0;document.querySelector('#batch-draft').disabled=draftBatchRunning||(!draftBatch&&(browseOnly||reviewSelectedJobs.size===0||reviewSelectedJobs.size>10));document.querySelector('#clear-review-selection').disabled=reviewSelectedJobs.size===0;document.querySelector('#select-visible-review').disabled=!document.querySelector('#jobs .job-review-select input');}
const reviewQueueLabels = new Map([
  ['ready', ''],
  ['archived', 'Archived. Restore it from job details to inspect.'],
  ['unavailable', 'Closed or unverified. Check the listing before inspecting.'],
  ['not_shortlisted', 'Shortlist this job to inspect.'],
  ['missing', 'Job no longer saved.'],
]);

/**
 * Reads current application preparation eligibility without loading the job list.
 * @param {string[]} ids Exact saved job IDs in caller order, up to 20.
 * @returns {Promise<object[]>} Eligibility and labels in the same order, including missing IDs.
 * @throws {Error} The request failed or the response did not match every requested job.
 */
async function readReviewQueueJobs(ids) {
  const {jobs} = await readWorkspace('/api/jobs/review-queue', {ids});
  if (!Array.isArray(jobs) || jobs.length !== ids.length
      || jobs.some((job, index) => job?.id !== ids[index] || !reviewQueueLabels.has(job.status)
        || (job.status !== 'missing' && (typeof job.title !== 'string' || typeof job.employer !== 'string')))) {
    throw new Error('The saved jobs did not match the queue.');
  }
  return jobs;
}

/**
 * Refreshes the current review queue's eligibility and rerenders only if it still owns the panel.
 * @param {object} read Queue read state to update with the response or error.
 * @param {string[]} ids Exact queue IDs in display order.
 * @returns {Promise<void>} Resolves after updating the captured read state.
 */
async function checkReviewQueue(read, ids) {
  try {
    read.jobs = await readReviewQueueJobs(ids);
  } catch (error) {
    read.error = error.message;
  }
  if (reviewQueueRead === read) renderReviewQueue();
}

function renderReviewQueue(recheck = false) {
  const panel = document.querySelector('#review-queue');
  const status = document.querySelector('#review-queue-status');
  const focused = panel.contains(document.activeElement) ? document.activeElement.dataset.queueAction : null;
  panel.replaceChildren();
  updateReviewSelection();
  for (const action of document.querySelectorAll('#application-job [data-queue-job], .ranked-pages [data-queue-job]')) {
    syncReviewQueueJobAction(action);
  }
  if (!reviewQueue.length) {
    if (reviewQueueRead) status.textContent = 'Review queue is empty.';
    reviewQueueRead = null;
    if (focused && !panel.closest('[hidden]')) document.querySelector('#applications-title')?.focus();
    return;
  }
  const key = JSON.stringify(reviewQueue);
  if (recheck || reviewQueueRead?.key !== key) {
    reviewQueueRead = {key};
    void checkReviewQueue(reviewQueueRead, [...reviewQueue]);
  }
  const read = reviewQueueRead;
  const title = `Review queue · ${reviewQueue.length} remaining`;
  const progress = read.error ? `Could not check the queued jobs. ${read.error}` : 'Checking saved jobs…';
  const nextStatus = read.jobs ? [title, reviewQueueLabels.get(read.jobs[0].status)].filter(Boolean).join('. ') : progress;
  if (status.textContent !== nextStatus) status.textContent = nextStatus;
  panel.append(element('h3', title),
    element('p', reviewQueueSaved
      ? 'Close the current review before opening the next one. This queue is saved for this browser tab.'
      : 'Close the current review before opening the next one. Reloading may lose this queue.', 'footnote'));
  if (read.jobs) {
    const list = document.createElement('ol');
    for (const job of read.jobs) {
      const label = reviewQueueLabels.get(job.status);
      const item = element('li', job.status === 'missing' ? label : `${job.title} · ${job.employer}`);
      if (label && job.status !== 'missing') item.append(element('p', label, 'footnote'));
      list.append(item);
    }
    panel.append(list);
  } else {
    panel.append(element('p', progress, 'review-label'));
  }
  const canInspect = () => read === reviewQueueRead && read.jobs?.[0]?.status === 'ready'
    && read.jobs[0].id === reviewQueue[0] && reviewSessionChecked && !activeReviewSession
    && !reviewQueueBusy && !pendingFormInspection() && !pendingFormNavigation();
  const actions = [
    ['inspect', 'Inspect next queued job', !canInspect(), async () => {
      if (!canInspect()) return;
      const id = reviewQueue[0];
      reviewQueueBusy = true;
      renderReviewQueue();
      try {
        const task = await startFormReview('/api/form/inspect-start', {id, visible: manualBrowser.checked, queued_review: true}, id);
        await followFormInspection(task, id);
      } catch (error) {
        notify(error.message);
        renderReviewQueue(true);
        await recoverReviewSession();
      } finally {
        reviewQueueBusy = false;
        renderReviewQueue();
      }
    }],
    ['refresh', 'Refresh queue', reviewQueueBusy, () => renderReviewQueue(true)],
    ['skip', 'Skip next job', reviewQueueBusy, () => {
      reviewQueue.shift();
      saveReviewQueue();
      renderReviewQueue();
    }],
    ['clear', 'Clear review queue', reviewQueueBusy, () => {
      reviewQueue = [];
      saveReviewQueue();
      renderReviewQueue();
    }],
  ];
  for (const [action, label, disabled, activate] of actions) {
    const button = element('button', label);
    button.type = 'button';
    button.disabled = disabled;
    button.dataset.queueAction = action;
    button.addEventListener('click', activate);
    panel.append(button);
    if (focused === action && !disabled) button.focus({preventScroll: true});
  }
}
document.querySelector('#select-visible-review').addEventListener('click',()=>{let omitted=0;for(const box of document.querySelectorAll('#jobs .job-review-select input')){if(box.checked)continue;if(reviewSelectedJobs.size>=20){omitted++;continue;}box.checked=true;box.dispatchEvent(new Event('change'));}if(omitted)notify(`Selected up to 20 jobs; ${omitted} visible ${omitted===1?"job was":"jobs were"} not selected.`);});
document.querySelector('#clear-review-selection').addEventListener('click',()=>{reviewSelectedJobs.clear();renderJobs();});
document.querySelector('#queue-reviews').addEventListener('click', () => {
  if (reviewQueue.length || reviewQueueBusy || !reviewSelectedJobs.size || reviewSelectedJobs.size > 20) return;
  reviewQueue = selectedReviewJobIds(reviewSelectedJobs, state.jobs);
  reviewSelectedJobs.clear();
  saveReviewQueue();
  renderJobs();
  renderReviewQueue();
  setWorkspaceView('applications');
  document.querySelector('#review-queue').scrollIntoView({behavior: 'smooth', block: 'start'});
});
let formInspectionFollowing=false;
function pendingFormInspection() {
  try {
    const pending = JSON.parse(sessionStorage.getItem('waypoint-form-inspection') || 'null');
    return typeof pending?.task === 'string' && pending.task.trim()
      && typeof pending.job === 'string' && pending.job.trim()
      && (pending.queued === undefined || typeof pending.queued === 'boolean') ? pending : null;
  } catch (_) {
    return null;
  }
}
/**
 * Restores a task pointer from the current owner after a lost start response.
 * @param {object} result Current form session and pending worker state.
 * @returns {void} Stores the exact job, task and queue origin if no work is already tracked.
 */
function recoverInspectionPointer(result) {
  const inspection = result?.inspection;
  if (result?.active || pendingFormNavigation() || pendingFormInspection()
      || typeof inspection?.task !== 'string' || !inspection.task.trim()
      || typeof inspection.job !== 'string' || !inspection.job.trim()) return;
  sessionStorage.setItem('waypoint-form-inspection', JSON.stringify({
    task: inspection.task, job: inspection.job, queued: inspection.queued === true,
  }));
}

/** @returns {Promise<void>} Collects the saved inspection or rechecks its owner before releasing the queue. */
async function restorePendingFormInspection() {
  const pending = pendingFormInspection();
  if (!pending) {
    sessionStorage.removeItem('waypoint-form-inspection');
    return;
  }
  try {
    await followFormInspection(pending.task, pending.job);
  } catch (error) {
    const saved = pendingFormInspection();
    if (error.message === 'Form inspection not found' && saved?.task === pending.task && saved.job === pending.job) {
      sessionStorage.removeItem('waypoint-form-inspection');
    }
    notify(error.message);
    await recoverReviewSession();
  } finally {
    reviewQueueBusy = false;
    renderReviewQueue();
  }
}

/**
 * Clears pending work bound to a review that opened or was explicitly closed.
 * @param {string} jobId Saved role reviewed by the current session.
 * @param {object} binding Inspection and navigation task IDs owned by that session.
 * @param {boolean} opened Whether the exact review rendered. Only rendering advances its queue entry.
 */
function settleFormReviewPointers(jobId, binding, opened) {
  const inspection = pendingFormInspection();
  if (inspection && inspection.job === jobId && inspection.task === binding.inspection_task_id) {
    sessionStorage.removeItem('waypoint-form-inspection');
    if (opened && inspection.queued && reviewQueue[0] === jobId) {
      reviewQueue.shift();
      saveReviewQueue();
    }
  }
  const navigation = pendingFormNavigation();
  if (navigation && navigation.job === jobId && navigation.task === binding.navigation_task_id) {
    sessionStorage.removeItem('waypoint-form-navigation');
  }
}

let formReviewRenderRequest = 0;

/**
 * Opens a completed preview against the exact task and current workspace context.
 * @param {string} jobId Saved role expected in the returned review.
 * @param {object} result Completed preview with its session ID and page observations.
 * @param {{task: string, navigation?: boolean, previous?: object}} options Originating task and optional earlier preview.
 * @returns {Promise<void>} Resolves after mounting the exact review and settling its pending pointers.
 */
async function renderCompletedFormReview(jobId, result, {task, navigation = false, previous = null}) {
  const request = ++formReviewRenderRequest;
  const context = await readWorkspace('/api/form/review-context', {session_id: result.session_id, job_id: jobId});
  if (context.session_id !== result.session_id || context.job?.id !== jobId
      || !context.profile || !Array.isArray(context.documents)) {
    throw new Error('The saved form review did not match this session and job.');
  }
  const currentTask = navigation ? context.navigation_task_id
    : (context.navigation_task_id == null ? context.inspection_task_id : null);
  if (currentTask !== task || request !== formReviewRenderRequest) {
    throw new Error('The form review changed while opening. Resume the current review.');
  }
  unreadableDocumentCount(context);
  const preview = context.review_only_reason
    ? {...result, suggestions: [], manual_review: [...new Set([...(result.manual_review || []), context.review_only_reason])]}
    : result;
  showFormPreview(context.job, preview, previous, context);
  settleFormReviewPointers(jobId, context, true);
  renderReviewQueue();
  if (stateRefreshApplied > 0 && result.manual_review?.length) void refresh().catch(() => {});
}

/**
 * Validates the owner's progress or terminal response before collecting a review.
 * @param {unknown} result Reply from the inspection or navigation status route.
 * @param {'inspection'|'navigation'} work Review operation named in the error.
 * @returns {object} The progress, recorded failure or completed review.
 * @throws {Error} The reply cannot establish the state of the pending task.
 */
function checkedFormReviewStatus(result, work) {
  if (result?.status === 'running' || result?.status === 'failed') return result;
  if (result?.status === 'complete' && typeof result.session_id === 'string' && result.session_id.trim()
      && typeof result.origin === 'string' && result.origin.trim()
      && Array.isArray(result.fields) && Array.isArray(result.suggestions) && Array.isArray(result.manual_review)) {
    return result;
  }
  throw new Error(`The form ${work} status reply was incomplete. Resume the pending ${work} to check again.`);
}

async function followFormInspection(task,jobId){
 if(formInspectionFollowing)throw new Error('Form inspection is already being checked');
 formInspectionFollowing=true;
 const panel=document.querySelector('#form-inspection-progress');
 const message=element('p','Checking the local model…','footnote'),stop=element('button','Stop inspection','button-secondary');
 stop.type='button';panel.replaceChildren(message,stop);
 let active=true,stopping=false;
 stop.addEventListener('click',async()=>{
  if(!active || stopping)return;
  stopping=true;stop.disabled=true;message.textContent='Stopping inspection…';
  try{
   const result=await api('/api/form/inspect-cancel',{task_id:task});
   if(active)message.textContent=result.status==='finished'?'Collecting inspection result…':'Stopping inspection…';
  }catch(error){if(active){stopping=false;stop.disabled=false;notify(error.message);}}
 });
 try{
  let result;
  do{
   await new Promise(resolve=>setTimeout(resolve,1000));
   result=checkedFormReviewStatus(await api('/api/form/inspect-status',{task_id:task}), 'inspection');
   if(result.status==='running'){
    if(result.phase==='stopping'){stopping=true;stop.disabled=true;}
    message.textContent=stopping?'Stopping inspection…':({checking_model:'Checking the local model…',opening:'Opening the application page…',assessing:'Reviewing form questions…',checking_form:'Checking the current form…'}[result.phase] || 'Inspecting the application page…');
   }
  }while(result.status==='running');
  active=false;
  if (result.status !== 'complete') {
   const pending = pendingFormInspection();
   if (pending?.task === task && pending.job === jobId) sessionStorage.removeItem('waypoint-form-inspection');
   await refresh().catch(()=>{});
   throw new Error(result.error || 'Form inspection failed');
  }
  await renderCompletedFormReview(jobId, result, {task});
 }finally{active=false;formInspectionFollowing=false;panel.replaceChildren();}
}
let formNavigationFollowing=false;

/** @returns {{task: string, job: string}|null} The tab's saved navigation task and job. */
function pendingFormNavigation() {
  try {
    const pending = JSON.parse(sessionStorage.getItem('waypoint-form-navigation') || 'null');
    return typeof pending?.task === 'string' && pending.task.trim()
      && typeof pending.job === 'string' && pending.job.trim() ? pending : null;
  } catch (_) {
    return null;
  }
}

/**
 * Recovers a navigation task from the active workspace owner.
 * @param {object} result Current review and pending navigation state.
 * @returns {boolean} Whether the owner supplied a new task for this tab to follow.
 */
function recoverNavigationPointer(result) {
  const navigation = result?.navigation;
  if (result?.active || typeof navigation?.task !== 'string' || !navigation.task.trim()
      || typeof navigation.job !== 'string' || !navigation.job.trim()) return false;
  const previous = pendingFormNavigation();
  if (previous?.task === navigation.task && previous.job === navigation.job) return false;
  sessionStorage.setItem('waypoint-form-navigation', JSON.stringify(navigation));
  return true;
}

/**
 * Starts a requested form review operation and records its accepted task.
 * @param {string} route Form inspection, reviewed link or rescan start route.
 * @param {object} body Review identifiers, destination and queue origin where applicable.
 * @param {string} jobId Saved role associated with the operation.
 * @returns {Promise<string>} The task ID acknowledged by the owner.
 */
async function startFormReview(route, body, jobId) {
  const work = route === '/api/form/inspect-start' ? 'inspection' : 'navigation';
  const started = await api(route, body);
  const task = started?.task_id;
  if (typeof task !== 'string' || !task.trim()) {
    throw new Error(`The form ${work} start reply was incomplete.`);
  }
  const pointer = {task, job: jobId};
  if (work === 'inspection' && body.queued_review === true) pointer.queued = true;
  sessionStorage.setItem(`waypoint-form-${work}`, JSON.stringify(pointer));
  return task;
}

function formRescanDifference(before, after) {
  if (!Array.isArray(before?.fields) || !Array.isArray(after?.fields)
      || before.fields.length > 500 || after.fields.length > 500) return null;
  function describe(field) {
    const text = typeof field?.label === 'string' ? field.label.trim() : '';
    const label = text && text.length <= 200 ? text : 'Unidentified field';
    const selector = typeof field?.selector === 'string' && field.selector ? field.selector : null;
    const identity = selector ? [selector, label, field.field_type, field.required === true, field.sensitive === true,
      field.editing_mode, field.min_length_utf16, field.max_length_utf16, field.pattern] : [label];
    return {label, key: JSON.stringify(identity)};
  }
  const remaining = new Map(), added = [];
  for (const field of before.fields) {
    const {key} = describe(field);
    remaining.set(key, (remaining.get(key) || 0) + 1);
  }
  for (const field of after.fields) {
    const {label, key} = describe(field), count = remaining.get(key) || 0;
    if (count) remaining.set(key, count - 1);
    else added.push(label);
  }
  const removed = Array.from(remaining.values()).reduce((total, count) => total + count, 0);
  const shown = added.slice(0, 10);
  const changes = shown.length ? ` Review ${shown.join(' · ')}${added.length > shown.length ? ' · more omitted' : ''}.` : '';
  const fieldCount = count => `${count} ${count === 1 ? 'field' : 'fields'}`;
  return `The previous inspection found ${fieldCount(before.fields.length)}. The current inspection found ${fieldCount(after.fields.length)}. `
    + `It found ${added.length} new or changed ${added.length === 1 ? 'field' : 'fields'}. `
    + `${removed} earlier ${removed === 1 ? 'field no longer matches' : 'fields no longer match'}.${changes} `
    + 'The page may still have other fields. Review the current form.';
}
/**
 * Collects the exact navigation task and opens its verified review.
 * @param {string} task Navigation task acknowledged by the owner.
 * @param {string} jobId Saved role associated with the task.
 * @param {object|null} previous Earlier preview used to compare a rescan.
 * @returns {Promise<void>} Resolves after rendering and settling the task pointer.
 */
async function followFormNavigation(task, jobId, previous = null) {
  if (formNavigationFollowing) throw new Error('Navigation is already being checked');
  formNavigationFollowing = true;
  try {
    let result;
    do {
      await new Promise(resolve => setTimeout(resolve, 1000));
      result = checkedFormReviewStatus(await api('/api/form/open-link-status', {task_id: task}), 'navigation');
    } while (result.status === 'running');
    if (result.status === 'failed') {
      const pending = pendingFormNavigation();
      if (pending?.task === task && pending.job === jobId) sessionStorage.removeItem('waypoint-form-navigation');
      throw new Error(result.error || 'Navigation failed');
    }
    await renderCompletedFormReview(jobId, result, {task, navigation: true, previous});
  } finally { formNavigationFollowing = false; }
}
function attachmentNameNotice(doc){if(!doc || typeof doc.attachment_name!=='string' || !doc.attachment_name)return 'Attachment filename unavailable; refresh before attaching.';return doc.name===doc.attachment_name?`Website filename: ${doc.attachment_name}`:`Website filename: ${doc.attachment_name} (adjusted for Windows; the saved document name is unchanged).`;}
/**
 * Creates a saved document selector for one reviewed file field.
 * @param {string} label Visible field label used to name the controls.
 * @param {Map<string, {id: string, name: string}>} pdfs Available PDFs in library order.
 * @returns {{select: HTMLSelectElement, searchControls: HTMLElement[]}} The selector and its optional search controls.
 */
function formAttachmentDocumentPicker(label, pdfs) {
  const select = document.createElement('select');
  select.setAttribute('aria-label', `Document for ${label}`);
  const option = doc => new Option(doc.name, doc.id);
  const prompt = () => new Option('Choose a saved PDF', '');
  const pageSize = 50;
  if (pdfs.size <= pageSize) {
    select.append(prompt(), ...Array.from(pdfs.values(), option));
    return {select, searchControls: []};
  }

  const searchLabel = element('label', `Find a PDF for ${label}`);
  const search = document.createElement('input');
  search.type = 'search';
  const pages = element('nav', '', 'multi-paging');
  pages.setAttribute('aria-label', `PDF pages for ${label}`);
  const previous = element('button', 'Previous PDFs');
  const next = element('button', 'Next PDFs');
  const status = element('span');
  status.setAttribute('role', 'status');
  previous.type = next.type = 'button';
  searchLabel.append(search);
  pages.append(previous, status, next);
  const ordered = Array.from(pdfs.values());
  let page = 0;

  function render() {
    const selected = pdfs.get(select.value);
    const query = search.value.trim().toLowerCase();
    const matching = query ? ordered.filter(doc => doc.name.toLowerCase().includes(query)) : ordered;
    const pageCount = Math.max(1, Math.ceil(matching.length / pageSize));
    page = Math.min(page, pageCount - 1);
    const visible = matching.slice(page * pageSize, (page + 1) * pageSize);
    if (selected && !visible.includes(selected)) visible.unshift(selected);
    select.replaceChildren(prompt(), ...visible.map(option));
    select.value = selected?.id || '';
    previous.disabled = page === 0;
    next.disabled = page === pageCount - 1;
    previous.hidden = next.hidden = pageCount === 1;
    pages.hidden = pageCount === 1 && matching.length > 0;
    status.textContent = matching.length ? `Page ${page + 1} of ${pageCount}` : 'No PDFs match this search.';
  }

  search.addEventListener('input', () => { page = 0; render(); });
  previous.addEventListener('click', () => { page--; render(); if (previous.disabled) next.focus(); });
  next.addEventListener('click', () => { page++; render(); if (next.disabled) previous.focus(); });
  render();
  return {select, searchControls: [searchLabel, pages]};
}

/**
 * Adds the review, preview and attachment controls for one inspected file field.
 * @param {HTMLElement} panel Container for the field and its operation receipts.
 * @param {string} jobId Saved role that owns the selected PDF's reviews.
 * @param {string} sessionId Active inspection session for this field.
 * @param {{label: string, selector: string}} field The inspected file field.
 * @param {Map<string, {id: string, name: string, attachment_name: string}>} pdfs Shared PDF choices by saved ID.
 */
function appendFormAttachment(panel, jobId, sessionId, field, pdfs) {
  const row = element('div', '', 'document-row');
  const {select, searchControls} = formAttachmentDocumentPicker(field.label, pdfs);
  const nameNotice = element('p', 'Select a PDF to see the website filename.', 'footnote attachment-name');
  const preview = element('button', 'Preview selected PDF'), attach = element('button', 'Attach selected document');
  let saving = false;
  preview.type = attach.type = 'button';
  const {reviews, detail, ack, ackLabel, load} = linkedPdfReviews(row, select, jobId, field.label);
  const selectedFile = () => pdfs.get(select.value);
  const canAttach = doc => typeof doc?.attachment_name === 'string' && doc.attachment_name.length > 0;
  const syncAttach = () => { attach.disabled = saving || !canAttach(selectedFile()); };
  syncAttach();

  select.addEventListener('change', () => {
    const doc = selectedFile();
    nameNotice.textContent = doc ? attachmentNameNotice(doc) : 'Select a PDF to see the website filename.';
    syncAttach();
    return load(doc?.id);
  });
  preview.addEventListener('click', () => {
    const doc = selectedFile();
    if (!doc) {
      notify('Choose a PDF first');
      return;
    }
    previewPdf(doc);
    document.querySelector('#pdf-preview').scrollIntoView({behavior: 'smooth', block: 'start'});
  });
  attach.addEventListener('click', async () => {
    if (saving || !row.isConnected) return;
    const doc = selectedFile(), attempt = reviews.value || null;
    if (!canAttach(doc)) {
      notify('Refresh to review the attachment filename');
      return;
    }
    if (attempt && !ack.checked) {
      notify('Review and acknowledge the visual findings first');
      return;
    }
    saving = true;
    syncAttach();
    try {
      const outcome = await api('/api/form/attach', {
        session_id: sessionId, selector: field.selector, document_id: doc.id, reviewed: true,
        expected_attachment_name: doc.attachment_name, visual_review_attempt: attempt,
        reviewed_visual_findings: ack.checked,
      });
      if (!row.isConnected) return;
      const name = outcome.attachment_name || outcome.name;
      const renamed = outcome.attachment_name && outcome.attachment_name !== outcome.name ? ' (the saved document name is unchanged)' : '';
      const count = outcome.attachment_count > 1 ? ` · ${outcome.attachment_count} files in this field` : '';
      panel.append(element('p', `Attached ${name} to ${field.label}${renamed}${count}. Review the application before continuing.`, 'attachment-name'));
      const evidence = attachmentDraftEvidenceMessage(outcome.draft_provenance, outcome.provenance_lookup_incomplete);
      if (evidence) panel.append(element('p', evidence, 'review-label'));
      for (const reason of outcome.manual_review || []) panel.append(element('p', reason, 'review-label'));
    } catch (error) {
      if (row.isConnected) notify(error.message);
    } finally {
      saving = false;
      syncAttach();
    }
  });
  row.append(element('span', field.label), ...searchControls, select, nameNotice, preview, reviews, detail, ackLabel, attach);
  panel.append(row);
}

function replacementReviewKind(field) {
  if (field.sensitive) return null;
  if (Array.isArray(field.field_type?.select?.options)) return 'select';
  if (Array.isArray(field.field_type?.multi_select?.options)) return 'multi';
  if (Array.isArray(field.field_type?.radio?.options)) return 'radio';
  if (field.field_type === 'checkbox') return 'checkbox';
  if (isNumberField(field) || ['text', 'email', 'text_area', 'date', 'month', 'time', 'date_time_local'].includes(field.field_type)) return 'text';
  return null;
}

function readReplacementSnapshot(found, kind, desired) {
  if (typeof found?.digest !== 'string' || !/^[0-9a-f]{64}$/.test(found.digest)) throw new Error('Invalid answer snapshot');
  const labelValue = item => `${item.label} (value: ${item.value || '(empty)'})`;
  const hasLabelAndValue = item => typeof item?.label === 'string' && typeof item.value === 'string';
  if (kind === 'select') {
    if (!hasLabelAndValue(found.selection)) throw new Error('Invalid selection snapshot');
    return [labelValue(found.selection), desired];
  }
  if (kind === 'text') {
    if (typeof found.text?.value !== 'string') throw new Error('Invalid text snapshot');
    return [found.text.value || '(empty)', desired];
  }
  const choice = found.choice;
  if (choice?.kind !== kind || !Array.isArray(choice.selections) ||
      choice.selections.length > 100 || !choice.selections.every(hasLabelAndValue)) throw new Error('Invalid choice snapshot');
  if (kind === 'checkbox') {
    if (typeof choice.checked !== 'boolean') throw new Error('Invalid choice snapshot');
    const label = checked => checked ? 'Checked' : 'Unchecked';
    return [label(choice.checked), label(desired === 'true')];
  }
  return [choice.selections.map(labelValue).join('\n') || '(no selection)',
    kind === 'multi' ? JSON.parse(desired).join('\n') : desired];
}

function appendReplacementReview(panel, result, desiredSelection, approvals) {
  const fields = new Map();
  for (const field of result.fields) {
    const kind = replacementReviewKind(field);
    if (kind) fields.set(field.selector, {label: field.label, kind});
  }
  if (!fields.size) return;

  const details = document.createElement('details'), pick = document.createElement('select');
  const inspect = element('button', 'Inspect current answer');
  const message = element('p', 'Choose a field and inspect its current answer before approving a replacement.', 'footnote');
  const values = element('pre', '', 'review-label');
  const ack = document.createElement('input'), ackLabel = element('label', '', 'replacement-ack');
  const clear = element('button', 'Clear replacement approvals');
  const approvalStatus = element('p', 'No replacements approved.', 'footnote');
  message.setAttribute('role', 'status');
  approvalStatus.setAttribute('role', 'status');
  values.style.whiteSpace = 'pre-wrap';
  pick.setAttribute('aria-label', 'Field to review');
  pick.append(new Option('Choose a field', ''));
  for (const [selector, field] of fields) pick.append(new Option(field.label, selector));
  inspect.type = clear.type = 'button';
  ack.type = 'checkbox';
  ack.disabled = true;
  ackLabel.append(ack, document.createTextNode(' I reviewed the current value and approve replacing it with my reviewed answer.'));
  let generation = 0, snapshot = null, reading = null;

  function updateApprovalStatus() {
    const labels = Array.from(approvals.keys(), selector => fields.get(selector)?.label || selector);
    approvalStatus.textContent = labels.length ? `Approved replacements: ${labels.join(', ')}.` : 'No replacements approved.';
  }

  function resetReview() {
    generation++;
    snapshot = reading = null;
    inspect.disabled = false;
    ack.checked = false;
    ack.disabled = true;
    values.textContent = '';
  }

  function answerChanged() {
    const active = reading || snapshot;
    if (active && desiredSelection(active.selector) !== active.expected) {
      resetReview();
      message.textContent = 'The replacement answer changed. Inspect it again.';
    }
    const previousCount = approvals.size;
    for (const [selector, approval] of approvals) {
      if (desiredSelection(selector) !== approval.expected) approvals.delete(selector);
    }
    if (approvals.size !== previousCount) updateApprovalStatus();
  }
  panel.addEventListener('input', answerChanged);
  panel.addEventListener('change', answerChanged);

  pick.addEventListener('change', () => {
    resetReview();
    message.textContent = 'Inspect the current answer for this field.';
  });
  inspect.addEventListener('click', async () => {
    const selector = pick.value, expected = desiredSelection(selector), field = fields.get(selector);
    if (!field || !expected) {
      message.textContent = 'Select a field and choose the replacement answer above first.';
      return;
    }
    resetReview();
    const request = generation;
    reading = {selector, expected};
    approvals.delete(selector);
    updateApprovalStatus();
    inspect.disabled = true;
    message.textContent = 'Inspecting the current answer…';
    const endpoint = field.kind === 'select' ? 'selection' : field.kind === 'text' ? 'text' : 'choice';
    try {
      const found = await api(`/api/form/${endpoint}-snapshot`, {session_id: result.session_id, selector});
      if (request !== generation || !details.isConnected) return;
      if (pick.value !== selector || desiredSelection(selector) !== expected) throw new Error('The field or answer changed. Inspect it again.');
      const [current, replacement] = readReplacementSnapshot(found, field.kind, expected);
      snapshot = {selector, digest: found.digest, expected};
      message.textContent = `${field.label}: review the current value and replacement.`;
      values.textContent = `Current value:\n${current}\n\nReviewed replacement:\n${replacement}`;
      ack.disabled = false;
    } catch (error) {
      if (request === generation && details.isConnected) message.textContent = `Could not inspect the answer. ${error.message}`;
    } finally {
      if (request === generation) {
        reading = null;
        inspect.disabled = false;
      }
    }
  });
  ack.addEventListener('change', () => {
    if (!snapshot) return;
    const {selector, expected} = snapshot;
    if (pick.value !== selector || desiredSelection(selector) !== expected) {
      approvals.delete(selector);
      resetReview();
      updateApprovalStatus();
      message.textContent = 'The field or answer changed. Inspect it again.';
      return;
    }
    if (ack.checked && approvals.size >= 20 && !approvals.has(selector)) {
      ack.checked = false;
      notify('Review at most 20 replacements per fill');
      return;
    }
    if (ack.checked) approvals.set(selector, snapshot);
    else approvals.delete(selector);
    updateApprovalStatus();
  });
  clear.addEventListener('click', () => {
    approvals.clear();
    resetReview();
    updateApprovalStatus();
    message.textContent = 'Replacement approvals cleared.';
  });
  details.append(element('summary', 'Review an existing answer'), pick, inspect, message, values, ackLabel, approvalStatus, clear);
  panel.append(details);
}

function savedCoverLetterControl(job,input){
 const details=element('details','','answer-draft saved-letter-control'),select=document.createElement('select'),preview=document.createElement('textarea'),status=element('p','','footnote'),load=element('button','Load saved draft'),use=element('button','Use reviewed text'),unlink=element('button','Remove draft link');
 details.append(element('summary','Use a saved cover-letter draft'),element('p','Choose a draft for this job, then review and edit it before using it. This is the original generated text, not edits made when exporting a PDF. The application record links the answer to this draft and marks edits; its evidence applies to the original text.','footnote'),select,load,preview,status,use,unlink);
 select.setAttribute('aria-label','Saved cover-letter draft');preview.setAttribute('aria-label','Review cover-letter text');preview.rows=8;load.type=use.type=unlink.type='button';use.disabled=true;
 let chosen=null,linkVersion=0;
 input._updateLetterLink=()=>{linkVersion++;unlink.hidden=!input._letterDraftId;};input._updateLetterLink();
 unlink.addEventListener('click',()=>{linkVersion++;delete input._letterDraftId;input._updateLetterLink();status.textContent='Draft link removed. Your answer text is unchanged and will be recorded without that draft evidence.';});
 details.addEventListener('toggle',async()=>{if(!details.open || select.options.length)return;try{const list=await api('/api/draft/list',{id:job.id});select.append(new Option('Select a saved draft',''));for(const item of list.drafts.filter(d=>d.kind==='cover_letter'))select.append(new Option(new Date(item.created_at*1000).toLocaleString(),item.id));status.textContent=list.truncated?'Only the first 50 saved drafts are listed.':'';}catch(error){status.textContent=error.message;}});
 select.addEventListener('change',()=>{chosen=null;use.disabled=true;preview.value='';});
 load.addEventListener('click',async()=>{chosen=null;use.disabled=true;if(!select.value){status.textContent='Select a draft first.';return;}load.disabled=true;const requested=select.value;try{const read=await api('/api/draft/read',{id:job.id,draft_id:requested});if(select.value!==requested)throw new Error('The selection changed. Load the chosen draft again.');const draft=read.result?.draft;if(read.current!==true)throw new Error('This draft is out of date. Create a new draft before using it.');if(draft?.kind!=='cover_letter'||!Array.isArray(draft.paragraphs))throw new Error('This cover-letter draft cannot be read.');const parts=typeof draft.text==='string'?[draft.text]:[draft.framing?.opening,...draft.paragraphs.map(p=>p.text),draft.framing?.closing].filter(Boolean);if(parts.some(p=>typeof p!=='string'))throw new Error('This cover-letter draft is invalid.');preview.value=parts.join('\n\n');if(!preview.value.trim())throw new Error('This draft is empty.');chosen=select.value;status.textContent='Review every claim and edit the text before using it.';use.disabled=false;}catch(error){status.textContent=error.message;}finally{load.disabled=false;}});
 use.addEventListener('click',async()=>{if(!chosen || chosen!==select.value)return;use.disabled=true;const requested=chosen,existing=input.value,reviewed=preview.value,version=linkVersion;try{const read=await api('/api/draft/read',{id:job.id,draft_id:requested});if(chosen!==requested || select.value!==requested || input.value!==existing || preview.value!==reviewed || version!==linkVersion)throw new Error('The selection or text changed. Review it and try again.');if(read.current!==true)throw new Error('This draft is out of date. Create a new draft before using it.');if(!preview.value.trim() || preview.value.length>4000)throw new Error('Enter up to 4,000 UTF-16 units before using this text.');input.value=preview.value;delete input._draftId;input._updateLength?.();input.dispatchEvent(new Event('input',{bubbles:true}));input._letterDraftId=requested;input._updateLetterLink();input.focus();status.textContent='Text copied into the answer for review; no fields were filled.';}catch(error){status.textContent=error.message;}finally{use.disabled=false;}});
 return details;
}
function showFormPreview(job,result,previous,context){setWorkspaceView('applications');
 const root=document.querySelector('#form-preview'),panel=element('fieldset','','form-session-content');root.replaceChildren(panel);
 activeReviewSession=result.session_id;reviewSessionChecked=true;document.querySelector('#session-recovery').replaceChildren();
 const heading = element('h3', `Form review: ${job.title} · ${job.employer}`);
 heading.tabIndex = -1;
 panel.append(heading);
 const change = formRescanDifference(previous, result);
 if (change) {
  const notice = element('p', change, 'review-label');
  notice.id = 'form-rescan-difference';
  heading.setAttribute('aria-describedby', notice.id);
  panel.append(notice);
 }
 panel.append(element('p',`${result.visible ? 'Visible browser open. You can handle sign-in, CAPTCHA and other sections yourself.' : 'Headless browser open.'} Review actions do not intentionally submit an application. A website can still transmit or submit information as you type or interact; review mode cannot guarantee prevention.`));
 const choicesButton=element('button','Inspect custom comboboxes'),choicesPanel=element('div','','application-link');choicesButton.type='button';choicesPanel.setAttribute('aria-live','polite');
 function addSelectedReview(selector, option, target) {
   const label = 'Check selected value with local vision';
   const verify = element('button', label);
   verify.type = 'button';
   target.append(verify);
   verify.addEventListener('click', async () => {
     verify.disabled = true;
     try {
       const checked = await collectSelectedChoiceReview(result.session_id, selector, option,
         () => target.isConnected && activeReviewSession === result.session_id);
       if (checked) target.append(element('p', 'The selected value was visually checked.', 'review-label'));
     } catch (error) {
       if (target.isConnected) target.append(element('p', `Selected value needs manual review: ${error.message}`, 'review-label'));
     } finally {
       verify.disabled = false;
       const pending = savedChoiceReview(selectedChoiceReviewKey);
       verify.textContent = pending?.session === result.session_id && pending.selector === selector
         ? 'Retry selected value status' : label;
     }
   });
  }
  /**
   * Attaches confirmation and status recovery to a reviewed choice action.
   * @param {HTMLButtonElement} button Action or status-retry button.
   * @param {HTMLInputElement} confirm User confirmation of the choice and destination.
   * @param {{session: string, selector: string, option?: string, direction?: string}} binding Reviewed operation.
   * @param {string} visualTask Task containing the reviewed evidence.
   * @param {HTMLElement} destination Region receiving the result.
   * @param {(value: object) => void} onComplete Renders the verified outcome.
   * @returns {void}
   */
  function bindChoiceAction(button, confirm, binding, visualTask, destination, onComplete) {
   button.addEventListener('click', async () => {
    if (button.disabled || choiceActionFollowing) return;
    if (!confirm.checked) {
     destination.append(element('p', 'Confirm the destination and choice first.', 'review-label'));
     return;
    }
    button.disabled = true;
    try {
     const outcome = await collectReviewedChoiceAction(binding, visualTask,
       () => button.isConnected && activeReviewSession === result.session_id);
     if (!outcome) return;
     if (outcome.status !== 'complete' || outcome.record_saved !== true || outcome.previous_fields_verified !== true) {
      throw new Error(outcome.attachments_verified === false
        ? 'Previously attached files changed or could not be verified. Close this review, inspect the form again and reattach the documents. Unsaved site changes may be lost.'
        : (outcome.error || 'The result needs manual review.'));
     }
     onComplete(outcome);
    } catch (error) {
     if (!button.isConnected) return;
     destination.append(element('p', `Choice action needs review: ${error.message}`, 'review-label'));
     if (sameChoiceReview(savedChoiceReview(choiceActionKey(binding)), binding)) {
      button.disabled = false;
      button.textContent = binding.option === undefined ? 'Retry choice action status' : 'Retry selection status';
     }
    }
   });
  }
  let choicePage=0;
 choicesButton.addEventListener('click',async()=>{
  choicesButton.disabled=true;choicesPanel.replaceChildren(element('p','Inspecting visible custom comboboxes…','footnote'));
  try{
   const inventory=await api('/api/form/custom-choices',{session_id:result.session_id});
   if(!Array.isArray(inventory.choices)||typeof inventory.snapshot_digest!=='string')throw new Error('Invalid choice inventory');
   choicesPanel.replaceChildren();
   if(inventory.pending_selected){const pending=inventory.pending_selected,review=element('section','','choice-review-item');review.append(element('p',`A selected value needs visual review: ${pending.option}`,'review-label'));addSelectedReview(pending.selector,pending.option,review);choicesPanel.append(review);}
   if(!inventory.choices.length)choicesPanel.append(element('p','No visible custom comboboxes were detected by this check. Other choice controls may still need manual review.','footnote'));
   choicePage=Math.min(choicePage,Math.max(0,Math.ceil(inventory.choices.length/15)-1));
   for(const choice of inventory.choices.slice(choicePage*15,choicePage*15+15)){
    const section=element('section','','choice-review-item'),optionChecks=new Map();section.append(element('strong',choice.label || 'Unlabelled choice'));
    if(!choice.expanded)section.append(element('p','Options are not currently available. Use the visual check below to review opening this control when available, or open it in a visible browser and inspect again.','review-label'));
    else if(!Array.isArray(choice.options)||!choice.options.length)section.append(element('p','No rendered options could be read.','review-label'));
    else{const list=element('ul','');for(const option of choice.options.slice(0,30)){
     const row=element('li',option),check=element('button','Check option with local vision'),feedback=element('span','','review-label'),actions=element('div','');check.type='button';
     feedback.setAttribute('role', 'status');
     const optionBinding = {session: result.session_id, selector: choice.selector, option};
     const checkOption = async () => {
      if (check.disabled) return;
      check.disabled = true;
      actions.replaceChildren();
      feedback.textContent = 'Checking option…';
      try {
       const checked = await collectChoiceReview(optionChoiceReviewKey, optionBinding, inventory.snapshot_digest,
         () => row.isConnected && activeReviewSession === result.session_id);
       if (!checked) return;
       const {receipt: pending, outcome} = checked;
       if (outcome.status !== 'complete') throw new Error(outcome.error || 'The option could not be checked.');
       feedback.textContent = outcome.comparison === 'label_observed'
         ? 'The local model observed this option. Review it before selecting.'
         : 'The option could not be reliably verified. Review it manually.';
       if(outcome.capture_saved!==true || outcome.result_saved!==true)feedback.textContent+=' Visual evidence was not saved.';
       if(outcome.screenshot){const image=document.createElement('img');image.alt='Captured choice option';image.src=`data:image/png;base64,${outcome.screenshot}`;feedback.append(image);}
       actions.replaceChildren();
       if(outcome.comparison==='label_observed' && outcome.capture_saved===true && outcome.result_saved===true && outcome.pending_finished===true && inventory.can_open===true){
        const review=element('label',''),confirm=document.createElement('input'),select=element('button','Select reviewed option');confirm.type='checkbox';select.type='button';review.append(confirm,document.createTextNode(' I reviewed this option and destination. The site may transmit data.'));actions.append(review,select);
        bindChoiceAction(select, confirm, optionBinding, pending.task, actions, () => {
         actions.append(element('p', 'Option selected. A visual check of the displayed value is required before continuing.', 'review-label'));
         addSelectedReview(choice.selector, option, actions);
        });
       }
      } catch (error) {
       if (row.isConnected) feedback.textContent = `Option check unavailable: ${error.message}`;
      } finally {
       check.disabled = false;
       check.textContent = sameChoiceReview(savedChoiceReview(optionChoiceReviewKey), optionBinding)
         ? 'Retry option check status' : 'Check option with local vision';
      }
     };check.addEventListener('click',checkOption);optionChecks.set(option,optionChecks.has(option)?null:checkOption);row.append(check,feedback,actions);list.append(row);
    }section.append(list);}
    section.append(element('p','Only currently rendered options can be shown; additional options may exist.','footnote'));
    const visual = element('button', 'Check choice with local vision');
    const visualResult = element('div', '', 'answer-draft');
    const fieldBinding = {session: result.session_id, selector: choice.selector};
    visual.type = 'button';
    visual.addEventListener('click', async () => {
     if (visual.disabled) return;
     visual.disabled = true;
     visualResult.replaceChildren(element('p', 'Checking the visible label locally…', 'footnote'));
     try {
      const checked = await collectChoiceReview(fieldChoiceReviewKey, fieldBinding, inventory.snapshot_digest,
        () => visual.isConnected && activeReviewSession === result.session_id);
      if (!checked) return;
      const {receipt, outcome} = checked;
      if (outcome.status !== 'complete' || outcome.choice !== true || outcome.label !== choice.label) {
       throw new Error(outcome.error || 'The choice check does not match this control. Inspect it again.');
      }
      if (outcome.post_choice_review_finished === true) {
       const current = await api('/api/form/custom-choices', {session_id: result.session_id});
       if (current.snapshot_digest !== inventory.snapshot_digest) throw new Error('The page changed. Inspect choices again.');
       inventory.can_open = current.can_open;
      }
      visualResult.replaceChildren(element('p', outcome.comparison === 'label_observed'
       ? 'The local model observed the label. Review the live control before acting.'
       : 'The label could not be reliably verified. Review the live control manually.', 'review-label'));
      if (outcome.screenshot) {
       const image = document.createElement('img');
       image.alt = 'Captured choice control';
       image.src = `data:image/png;base64,${outcome.screenshot}`;
       visualResult.append(image);
      }
      if (outcome.capture_saved === false || outcome.result_saved === false) {
       visualResult.append(element('p', 'The visual evidence could not be saved to the application record.', 'review-label'));
      }
      if (outcome.comparison !== 'label_observed' || outcome.capture_saved !== true
        || outcome.result_saved !== true || outcome.pending_finished !== true || inventory.can_open !== true) return;

      const review = element('label', '');
      const confirm = document.createElement('input');
      confirm.type = 'checkbox';
      review.append(confirm, document.createTextNode(choice.expanded
       ? ' I reviewed this choice and destination. Scrolling may trigger site activity.'
       : ' I reviewed the destination and this control. Opening it may cause the site to transmit data.'));
      visualResult.append(review);
      const appendActionResult = (outcome, moved) => {
       visualResult.append(element('p', moved
        ? 'List moved. Inspect choices again and visually review the control before further action.'
        : 'Choice opened. Inspect the options and run a new visual check before any further action.', 'review-label'));
       if (!outcome.screenshot) return;
       const image = document.createElement('img');
       image.alt = moved ? 'Choice after scrolling' : 'Choice after opening';
       image.src = `data:image/png;base64,${outcome.screenshot}`;
       visualResult.append(image);
      };
      if (choice.expanded) {
       for (const direction of ['up', 'down']) {
        const move = element('button', direction === 'up' ? 'Show earlier options' : 'Show later options');
        move.type = 'button';
        visualResult.append(move);
        bindChoiceAction(move, confirm, {...fieldBinding, direction}, receipt.task, visualResult,
          result => appendActionResult(result, true));
       }
      } else {
       const open = element('button', 'Open reviewed choice');
       open.type = 'button';
       visualResult.append(open);
       bindChoiceAction(open, confirm, fieldBinding, receipt.task, visualResult,
        result => appendActionResult(result, false));
      }
     } catch (error) {
      if (visualResult.isConnected) visualResult.replaceChildren(element('p', `Choice visual check unavailable: ${error.message}`, 'review-label'));
     } finally {
      visual.disabled = false;
      visual.textContent = sameChoiceReview(savedChoiceReview(fieldChoiceReviewKey), fieldBinding)
       ? 'Retry choice check status' : 'Check choice with local vision';
     }
    });
    section.append(visual, visualResult);
    if(choice.expanded && Array.isArray(choice.options) && choice.options.length){
     const label=element('label','Your answer for this question (state your fact or preference, not instructions to the AI)'),answer=document.createElement('input'),suggest=element('button','Suggest a visible option'),advice=element('div','','review-label');answer.type='text';answer.maxLength=600;answer.autocomplete='off';suggest.type='button';label.append(answer);section.append(label,suggest,advice);
     answer.addEventListener('input',()=>advice.replaceChildren());
     suggest.addEventListener('click',async()=>{
      const requested=answer.value || '';if(!requested.trim()){advice.replaceChildren(element('p','Enter your answer first.'));return;}suggest.disabled=true;advice.replaceChildren(element('p','Checking the visible options locally…'));
      try{
       const response = await collectChoiceAdvice({
        session: result.session_id, selector: choice.selector, radio: false,
        answer: requested, snapshot: inventory.snapshot_digest
       }, () => suggest.isConnected && activeReviewSession === result.session_id && answer.value === requested);
       if (!response) return;
       if(response?.status!=='complete' || response.session_id!==result.session_id || response.radio!==false)throw new Error(response?.error || 'Choice advice is unavailable');
       const option=response.advice?.option;if(option===null){advice.replaceChildren(element('p',choiceAdviceAbstentionMessage(response.advice?.abstention_reason)));return;}
       if(typeof option!=='string' || !choice.options.includes(option) || typeof response.advice?.evidence!=='string' || !response.advice.evidence.trim() || !requested.includes(response.advice.evidence))throw new Error('Invalid option advice');
       advice.replaceChildren(element('p',`Suggested visible option: ${option}`),element('p',`Based on your answer: ${requested}`),element('p','The suggestion may misinterpret your answer, and other options may exist. A visual check identifies the option; it does not verify your answer. Review both before selecting.'));
       const checkSuggested=optionChecks.get(option);if(checkSuggested){const checkButton=element('button','Visually check suggested option');checkButton.type='button';checkButton.addEventListener('click',checkSuggested);advice.append(checkButton);}
      }catch(error){advice.replaceChildren(element('p',`Choice advice unavailable: ${error.message}`));}finally{suggest.disabled=false;}
     });
    }
    choicesPanel.append(section);
   }
   if(inventory.choices.length>15){const nav=element('div','','multi-paging'),previous=element('button','Previous choices'),next=element('button','Next choices');previous.type=next.type='button';previous.disabled=choicePage===0;next.disabled=(choicePage+1)*15>=inventory.choices.length;previous.addEventListener('click',()=>{if(previous.disabled)return;choicePage--;choicesButton.click();});next.addEventListener('click',()=>{if(next.disabled)return;choicePage++;choicesButton.click();});nav.append(previous,element('span',`Choices ${choicePage*15+1}–${Math.min((choicePage+1)*15,inventory.choices.length)} of ${inventory.choices.length}`),next);choicesPanel.append(nav);}
   if(inventory.incomplete)choicesPanel.append(element('p','Some page scopes or controls could not be inspected.','review-label'));
  }catch(error){choicesPanel.replaceChildren(element('p',`Custom choices could not be inspected: ${error.message}`,'review-label'));}finally{choicesButton.disabled=false;}
 });panel.append(choicesButton,choicesPanel);
 const radioButton=element('button','Inspect custom radio groups'),radioPanel=element('div','','application-link');radioButton.type='button';radioPanel.setAttribute('aria-live','polite');panel.append(radioButton,radioPanel);
 radioButton.addEventListener('click',async()=>{
  radioButton.disabled=true;radioPanel.replaceChildren(element('p','Inspecting custom radio groups…','footnote'));
  try{
   const inventory=await api('/api/form/custom-radio-groups',{session_id:result.session_id});
   if(!Array.isArray(inventory.groups)||typeof inventory.snapshot_digest!=='string')throw new Error('Invalid radio inventory');
   radioPanel.replaceChildren();
   if(!inventory.groups.length)radioPanel.append(element('p','No visible custom radio groups were detected by this check.','footnote'));
   for(const group of inventory.groups){
    const section=element('section','','choice-review-item');section.append(element('strong',group.label));
    const addVisualCheck=(container,option)=>{
     const groupReview = option === null;
     const key = groupReview ? radioGroupReviewKey : radioOptionReviewKey;
     const label = groupReview ? group.label : option.label;
     const check=element('button',groupReview?'Check question with local vision':'Check option with local vision'),feedback=element('span','','review-label');check.type='button';
     check.disabled=inventory.incomplete||group.incomplete||(!groupReview&&(option.disabled||!group.options.every(item=>item.checked===false)));
     check.addEventListener('click',async()=>{
      if(check.disabled)return;check.disabled=true;feedback.textContent='Checking with local vision…';
      try{
       const review = await collectChoiceReview(key, {
        session: result.session_id, selector: group.selector, ...(groupReview ? {} : {option: label})
       }, inventory.snapshot_digest, () => check.isConnected && activeReviewSession === result.session_id);
       if (!review) return;
       const {outcome: visual} = review;
       if (visual.status !== 'complete' || visual.label !== label) {
        throw new Error(visual.error || 'The visual result does not match this control');
       }
       feedback.textContent=visual.comparison==='label_observed'&&visual.capture_saved===true&&visual.result_saved===true?`Local vision observed this ${groupReview?'question':'option'}; selection still requires manual review.`:'Visual review was uncertain or could not be recorded; inspect manually.';
      }catch(error){feedback.textContent=`Visual check needs review: ${error.message}`;}finally{check.disabled=false;}
     });container.append(check,feedback);
    };
    const questionReview=element('div','');addVisualCheck(questionReview,null);section.append(questionReview);
    const list=element('ul','');for(const option of group.options || []){const row=element('li',`${option.label} — ${option.checked===true?'reported selected':option.checked===false?'reported not selected':'selection unknown'}${option.disabled?' (disabled)':''}`);addVisualCheck(row,option);list.append(row);}
    section.append(list);if(group.incomplete)section.append(element('p','Some options or states could not be inspected.','review-label'));
    const answerLabel=element('label','Your answer for this question (state your fact or preference, not instructions to the AI)'),answer=element('input',''),suggest=element('button','Suggest an option with local AI'),advice=element('div','','review-label');answer.type='text';answer.maxLength=600;answer.autocomplete='off';suggest.type='button';suggest.disabled=inventory.incomplete||group.incomplete;answerLabel.append(answer);section.append(answerLabel,suggest,advice);
    answer.addEventListener('input',()=>advice.replaceChildren());
    suggest.addEventListener('click',async()=>{
     const requested=answer.value || '';if(!requested.trim()){advice.replaceChildren(element('p','Enter your answer first.'));return;}suggest.disabled=true;advice.replaceChildren(element('p','Checking the available options locally…'));
     try{
      const response = await collectChoiceAdvice({
       session: result.session_id, selector: group.selector, radio: true,
       answer: requested, snapshot: inventory.snapshot_digest
      }, () => suggest.isConnected && activeReviewSession === result.session_id && answer.value === requested);
      if (!response) return;
      if(response?.status!=='complete'||response.session_id!==result.session_id||response.radio!==true)throw new Error(response?.error||'Radio advice is unavailable');
      const option=response.advice?.option;if(option===null){advice.replaceChildren(element('p',choiceAdviceAbstentionMessage(response.advice?.abstention_reason)));return;}
      if(typeof option!=='string'||!group.options.some(item=>item.label===option&&!item.disabled)||typeof response.advice?.evidence!=='string'||!response.advice.evidence.trim()||!requested.includes(response.advice.evidence))throw new Error('Invalid option advice');
      advice.replaceChildren(element('p',`Suggested option: ${option}`),element('p',`Based on your answer: ${requested}`),element('p','The suggestion may misinterpret your answer. A visual check identifies the question and option; it does not verify your answer. Review both before selecting manually.'));
     }catch(error){advice.replaceChildren(element('p',`Suggestion needs review: ${error.message}`));}finally{suggest.disabled=inventory.incomplete||group.incomplete;}
    });radioPanel.append(section);
   }
   if(inventory.incomplete)radioPanel.append(element('p','Some page scopes or groups could not be inspected.','review-label'));
   radioPanel.append(element('p','These are page-reported states. Review and change them in the visible browser.','footnote'));
  }catch(error){radioPanel.replaceChildren(element('p',`Radio group inspection failed: ${error.message}`,'review-label'));}finally{radioButton.disabled=false;}
 });
 const sessionEstimate=element('p','','session-estimate'),sessionAlert=element('p','','review-label');sessionAlert.setAttribute('role','status');panel.append(sessionEstimate,sessionAlert);let sessionTimer=null;
 function updateSessionEstimate(seconds){clearInterval(sessionTimer);sessionAlert.textContent='';if(!Number.isFinite(seconds)||seconds<0||seconds>3600){sessionEstimate.textContent='Session time is unavailable. The browser session may expire.';return;}const deadline=Date.now()+seconds*1000;const tick=()=>{if(!panel.isConnected||panel.disabled){clearInterval(sessionTimer);return;}const remaining=Math.max(0,Math.ceil((deadline-Date.now())/1000));if(remaining===0){sessionEstimate.textContent='Estimated session time has elapsed.';sessionAlert.textContent='The review session may have expired. Inspect the application again before continuing.';clearInterval(sessionTimer);}else sessionEstimate.textContent=`Estimated session time remaining: ${remaining} seconds. The server determines whether the session is still active.`;};tick();if(Date.now()<deadline)sessionTimer=setInterval(tick,1000);}
 updateSessionEstimate(result.expires_in_seconds);
 for(const target of (result.links || [])){const row=element('div','','application-link');row.append(element('p',`Application link: ${target}`));const open=element('button','Open this application page');open.type='button';open.addEventListener('click',async()=>{open.disabled=true;try{const task=await startFormReview('/api/form/open-link-start',{session_id:result.session_id,target,reviewed:true},job.id);notify('Opening the selected application page');await followFormNavigation(task,job.id);}catch(e){notify(e.message);open.disabled=false;await recoverReviewSession();}});row.append(open);panel.append(row);}
 if(result.other_links_available===false)panel.append(element('p','Other page links could not be inspected; use the visible browser for manual navigation.','review-label'));
 const otherLinks=(result.other_links || []).filter(link=>link && typeof link.url==='string' && !(result.links || []).includes(link.url));
 if (otherLinks.length) {
   panel.append(formLinkSuggestions(otherLinks, result.session_id, job.id));
 }
 const controlsBox=element('details','','application-link'),controlsButton=element('button','Suggest navigation or overlay controls with local AI'),controlsStatus=element('div','','review-label');controlsButton.type='button';const controlsFocus=element('div','','answer-draft');controlsBox.append(element('summary','Navigation and overlays'),element('p','Suggestions are advisory. Each pass selects up to five controls; obscured pages may have two passes. Other controls may be missed. Choose any cookie preference yourself. Locating a control scrolls the site but does not click it. Scrolling can change the page; a label does not prove what a button does. Hidden content, frames and controls beyond the inspection limit may be missed.','footnote'),controlsButton,controlsStatus,controlsFocus);panel.append(controlsBox);
 controlsFocus.setAttribute('aria-live', 'polite');
 const controlAdviceLabel = controlsButton.textContent;
 controlsButton.addEventListener('click',async()=>{
   controlsButton.disabled = true;
   controlsStatus.replaceChildren(element('p', 'Checking control advice. Obscured pages or long lists may require additional passes.'));
   try {
     const collected = await collectControlAdvice(result.session_id,
       () => controlsStatus.isConnected && activeReviewSession === result.session_id,
       () => controlsStatus.replaceChildren(element('p', 'The review session ended. Waiting for the local control advice to finish.')));
     if (!collected) return;
     const {receipt: pending, advice} = collected;
     controlsStatus.replaceChildren(element('p',advice.indices.length?'Suggestions are advisory; inspect the site before acting.':'No navigation or overlay controls suggested; inspect the site manually.'));if(advice.controls.incomplete)controlsStatus.append(element('p','The control inventory was incomplete.','review-label'));if(advice.navigation_incomplete===true)controlsStatus.append(element('p','The additional navigation checks could not finish. These suggestions are incomplete; inspect the page manually.','review-label'));if(advice.response_at_limit===true)controlsStatus.append(element('p','The model returned its maximum number of suggestions. Other controls may be relevant; inspect the page manually.','review-label'));if(advice.omitted_submission_labels===true)controlsStatus.append(element('p','A model suggestion had an explicit submission label and was omitted. Other suggestions are still unverified; inspect the page manually.','review-label'));const nominated=new Set(advice.indices),labels=advice.controls.controls.map(control=>String(control.label || '').trim().toLowerCase());for(const [index,control] of advice.controls.controls.entries()){const row=element('div','','web-candidate'),locate=element('button','Locate on page'),inspect=element('button','Inspect control visually');locate.type=inspect.type='button';row.append(element('p',`${nominated.has(index)?'Suggested · ':''}${control.label}${control.disabled?' · disabled':''}${labels.filter(label=>label===labels[index]).length>1?' · label repeated':''}`),locate,inspect);const focusedBinding = {session: result.session_id, rank: pending.task, index};
     inspect.addEventListener('click', async () => {
       if (fillInProgress || controlsButton.disabled || visualButton.disabled) return;
       inspect.disabled = controlsButton.disabled = visualButton.disabled = true;
       if (fillButton) fillButton.disabled = true;
       controlsFocus.replaceChildren(element('p', 'Checking the captured control area locally…'));
       try {
         const outcome = await collectFocusedControlReview(focusedBinding,
           () => controlsFocus.isConnected && activeReviewSession === focusedBinding.session,
           () => controlsFocus.replaceChildren(element('p', 'The review session ended. Waiting for the control check to finish.')));
         if (!outcome) return;
         const messages = {
           label_observed: 'The model transcribed the same label. Confirm the control and its effect on the live page.',
           ambiguous: 'The label is repeated or ambiguous. Inspect the control manually.',
           not_observed: 'The model did not transcribe the expected label. Inspect the control manually.',
           stale: 'The page or capture changed. Inspect the current page again.'
         };
         const capture = document.createElement('img');
         capture.alt = 'Control area sent to the local vision model';
         capture.className = 'form-screenshot';
         capture.src = `data:image/png;base64,${outcome.screenshot}`;
         controlsFocus.replaceChildren(
           element('p', messages[outcome.comparison], 'review-label'),
           element('p', `Model transcription: ${outcome.buttons.join(' · ') || '(no button text)'}`),
           element('p', 'Inspect the live page before acting on this observation.', 'footnote'), capture);
         if (outcome.capture_saved === false || outcome.result_saved === false) {
           controlsFocus.append(element('p', 'The capture or result was not saved to an application record.', 'review-label'));
         }
         if (outcome.comparison !== 'label_observed') await refresh().catch(() => {});
       } catch (error) {
         if (!controlsFocus.isConnected) return;
         controlsFocus.replaceChildren(element('p', error.message, 'review-label'),
           element('p', 'Inspect the live page manually.', 'footnote'));
         await refresh().catch(() => {});
       } finally {
         inspect.disabled = controlsButton.disabled = visualButton.disabled = false;
         inspect.textContent = sameFocusedControl(savedFocusedControlReview(), focusedBinding)
           ? 'Retry control visual status' : 'Inspect control visually';
         if (fillButton && !fillCompleted) fillButton.disabled = false;
       }
     });
     locate.addEventListener('click',async()=>{if(fillInProgress || controlsButton.disabled || visualButton.disabled)return;locate.disabled=controlsButton.disabled=visualButton.disabled=true;if(fillButton)fillButton.disabled=true;controlsFocus.replaceChildren(element('p','Locating control; this scrolls the page…'));visualPanel.replaceChildren(element('p','Locating a control may scroll the page; earlier visual review is no longer current.','review-label'));try{const focused=await api('/api/form/control-focus',{task_id:pending.task,index});const image=document.createElement('img');image.alt=`Page after scrolling toward ${control.label}`;image.className='form-screenshot';image.src=`data:image/png;base64,${focused.screenshot}`;controlsFocus.replaceChildren(element('p',focused.page_unchanged?'The browser scrolled toward this control. No click was made; check the live page and the button’s effect before acting.':'The page changed during location. Inspect it manually; earlier advice is no longer current.','review-label'),image);visualPanel.replaceChildren(element('p','The page was scrolled; earlier visual review is no longer current.','review-label'));if(focused.record_saved===false)controlsFocus.append(element('p','The capture was not saved to an application record.','review-label'));if(focused.failed_fields?.length || focused.unverified_count || focused.failed_attachments || focused.unverified_attachments || focused.page_unchanged!==true){controlsFocus.append(element('p',`${focused.verified_count} filled fields checked; ${focused.unverified_count} not checked, ${focused.failed_fields?.length || 0} need review, ${focused.failed_attachments || 0} attachments unconfirmed, ${focused.unverified_attachments || 0} not checked.`,'review-label'));if(Array.isArray(focused.failed_details))for(const detail of focused.failed_details)controlsFocus.append(element('p',detail,'review-label'));await refresh().catch(()=>{});}}catch(error){controlsFocus.replaceChildren(element('p',`${error.message}. Inspect the live page manually.`, 'review-label'));await refresh().catch(()=>{});}finally{locate.disabled=controlsButton.disabled=visualButton.disabled=false;if(fillButton && !fillCompleted)fillButton.disabled=false;}});controlsStatus.append(row);}
   } catch (error) {
     if (!controlsStatus.isConnected) return;
     controlsStatus.replaceChildren(element('p', error.message, 'review-label'),
       element('p', 'Inspect the live page manually.', 'footnote'));
     await refresh().catch(() => {});
   } finally {
     controlsButton.disabled = false;
     controlsButton.textContent = savedControlAdvice()?.session === result.session_id
       ? 'Retry control advice status' : controlAdviceLabel;
   }
 });

 const visualPanel=element('div','','answer-draft'),visualButton=element('button','Inspect visible fields with local vision');visualButton.type='button';panel.append(recaptureControl(result.session_id));
 const fieldFocus=element('div','','application-link'),fieldFocusLabel=element('label','Filled field to bring into view'),fieldFocusSelect=document.createElement('select'),fieldFocusButton=element('button','Show field in browser');fieldFocus.hidden=true;fieldFocusButton.type='button';fieldFocusSelect.setAttribute('aria-label','Filled field to bring into view');fieldFocusLabel.append(fieldFocusSelect);fieldFocus.append(fieldFocusLabel,fieldFocusButton,element('p','Scroll to a filled field before running visual review again. The site may react to scrolling, and the screenshot may omit clipped or obscured content.','footnote'));
 const fieldVisionButton=element('button','Inspect selected field with local vision');fieldVisionButton.type='button';fieldFocus.append(fieldVisionButton);
 const captureFieldsButton=element('button','Save views of filled fields');captureFieldsButton.type='button';fieldFocus.append(captureFieldsButton,element('p','Starting with the selected field, saves up to 12 focused views per batch. Stops if the page or a filled value cannot be verified. Scrolling may change the site; screenshots may not show the entire field.','footnote'));
 captureFieldsButton.addEventListener('click',async()=>{if(fillInProgress||visualButton.disabled)return;const start=fieldFocusSelect.selectedIndex,selectors=Array.from(fieldFocusSelect.options,option=>option.value).slice(start);if(start<0||!selectors.length)return;captureFieldsButton.disabled=fieldFocusButton.disabled=fieldVisionButton.disabled=fieldFocusSelect.disabled=visualButton.disabled=true;visualPanel.replaceChildren(element('p','Saving focused views; earlier visual observations are no longer current.','review-label'));try{const outcome=await captureFilledFieldViews(api,result.session_id,selectors,(saved,total)=>{visualPanel.textContent=`Saving focused views: ${saved} of ${total} remaining fields saved…`;},()=>panel.isConnected);if(outcome.more===true&&panel.isConnected)fieldFocusSelect.selectedIndex=start+outcome.saved;visualPanel.replaceChildren(element('p',`${outcome.saved} of ${outcome.total} remaining focused views saved. ${outcome.reason||'Review each saved image and the live form.'}`,'review-label'),element('p','These historical captures do not prove that every field is visible, correct, or unchanged now.','footnote'));await refresh().catch(()=>{});}finally{captureFieldsButton.disabled=fieldFocusButton.disabled=fieldVisionButton.disabled=fieldFocusSelect.disabled=visualButton.disabled=false;}});
 async function focusFieldVision(selector,output=visualPanel){
 if(fillInProgress||visualButton.disabled||!selector)return {status:'unavailable'};
 fieldVisionButton.disabled=true;visualButton.disabled=true;
 try{
  const focused=await api('/api/form/visual-focus',{session_id:result.session_id,selector});
  if(focused.value_retained!==true||focused.unverified_count!==0||!Array.isArray(focused.failed_fields)||focused.failed_fields.length||focused.failed_attachments!==0||focused.unverified_attachments!==0){
   output.replaceChildren(element('p','Fields or attachments could not all be verified after scrolling. Inspect the live form manually.','review-label'));
   if(Array.isArray(focused.failed_details))for(const detail of focused.failed_details)output.append(element('p',detail,'review-label'));
   await refresh().catch(()=>{});return {status:'unavailable'};
  }
  if(focused.record_saved!==true){output.replaceChildren(element('p','The focus capture could not be saved to the application record. Inspect the field manually.','review-label'));return {status:'unavailable'};}
  visualButton.disabled=false;return await inspectVisual(selector,output);
 }catch(e){output.replaceChildren(element('p',`Field inspection could not start: ${e.message}. Inspect the live form manually.`, 'review-label'));return {status:'failed'};}
 finally{visualButton.disabled=false;fieldVisionButton.disabled=false;}
}
 fieldVisionButton.addEventListener('click',()=>focusFieldVision(fieldFocusSelect.value));
 fieldFocusButton.addEventListener('click',async()=>{if(fillInProgress||visualButton.disabled||!fieldFocusSelect.value)return;fieldFocusButton.disabled=true;visualButton.disabled=true;try{const focused=await api('/api/form/visual-focus',{session_id:result.session_id,selector:fieldFocusSelect.value});image.src=`data:image/png;base64,${focused.screenshot}`;if(!image.isConnected)panel.append(image);visualPanel.replaceChildren(element('p',focused.value_retained===true?'The browser scrolled toward the selected field, and its live value matches the reviewed answer. Inspect the screenshot and run visual review again; earlier visual results are no longer current.':'The field could not be verified after scrolling. Inspect it manually; earlier visual results are no longer current.','review-label'));if(focused.visual_freshness==='changed')visualPanel.append(element('p','The visible page changed during verification; animation can also cause this warning. Inspect it manually.','review-label'));const failed=Array.isArray(focused.failed_fields)?focused.failed_fields:[],verified=focused.verified_count,unverified=focused.unverified_count;if(Number.isSafeInteger(verified)&&Number.isSafeInteger(unverified)&&verified>=0&&unverified>=0){visualPanel.append(element('p',`${verified} filled fields verified, ${failed.length} need review, ${unverified} not checked after scrolling.`,'footnote'));for(const label of failed)visualPanel.append(element('p',`${label}: could not confirm the reviewed value.`,'review-label'));if(Array.isArray(focused.failed_details))for(const detail of focused.failed_details)visualPanel.append(element('p',detail,'review-label'));}else visualPanel.append(element('p','The remaining filled fields could not be accounted for; inspect them manually.','review-label'));if(focused.failed_attachments!==0||focused.unverified_attachments!==0)visualPanel.append(element('p','Attachments could not all be verified after scrolling. Inspect them manually.','review-label'));if(focused.value_retained!==true||failed.length||unverified>0||focused.failed_attachments!==0||focused.unverified_attachments!==0||!Number.isSafeInteger(verified)||!Number.isSafeInteger(unverified))await refresh().catch(()=>{});if(focused.record_saved===false)visualPanel.append(element('p','This screenshot could not be saved in the application record.','review-label'));}catch(e){visualPanel.replaceChildren(element('p',`Could not show this field: ${e.message}. Inspect the live form manually.`, 'review-label'));}finally{fieldFocusButton.disabled=false;visualButton.disabled=false;}});
 let fillButton=null,fillInProgress=false,fillCompleted=false,fillAttempted=formMayHavePriorFill(result);
 async function inspectVisual(targetSelector=null,destination=null){
  const reviewPanel=destination || visualPanel;let automaticRetry=null,outcome={status:'incomplete'};
  const targeted=typeof targetSelector==='string' && targetSelector.length>0;
  if(savedFormVisualReceipt()){void recoverFormVision();return;}
  if(fillInProgress || visualButton.disabled)return;
  visualButton.disabled=true;if(fillButton)fillButton.disabled=true;reviewPanel.replaceChildren(element('p',targeted?'Inspecting the selected field with the local vision model…':'Inspecting bounded page segments with the local vision model…'));
  let pendingReceipt=null;
  try{
   let total=null,signature=null,coverage=true,allFresh=true,retryCoverage=true,expected=[];const observations=[],segmentComparisons=[],completedTasks=[],queue=[{segment:0,half:null}];
   for(let cursor=0;cursor<queue.length;cursor++){
    const {segment,half}=queue[cursor];
    const requestId = newDraftRequestId();
    pendingReceipt={task:`form-visual-review-${requestId}`,session:result.session_id,segment,half,target_selector:targeted?targetSelector:null,capture_metadata_known:false};
    sessionStorage.setItem(formVisualReceiptKey,JSON.stringify(pendingReceipt));
    let started;
    try {
      started=await api('/api/form/visual-review-start',{session_id:result.session_id,segment,half,target_selector:pendingReceipt.target_selector,request_id:requestId});
    } catch(error) {
      if(error.httpStatus>=400 && error.httpStatus<500 && error.httpStatus!==408) clearFormVisualReceipt(pendingReceipt);
      throw error;
    }
    if(started?.task_id!==pendingReceipt.task)throw new Error('The visual capture start reply did not match its request.');
    if(!Number.isSafeInteger(started.segments) || started.segments<1 || started.segments>6 || started.segment!==segment || started.half!==half || typeof started.page_signature!=='string' || started.target_selector!==pendingReceipt.target_selector || typeof started.screenshot!=='string')throw new Error('Invalid visual capture metadata');
    pendingReceipt={...pendingReceipt,capture_metadata_known:true,comparisons_truncated:started.comparisons_truncated===true,omitted_labels:Array.isArray(started.omitted_labels)?started.omitted_labels.slice(0,200).filter(label=>typeof label==='string' && label.length<=200):[]};
    sessionStorage.setItem(formVisualReceiptKey,JSON.stringify(pendingReceipt));
    if(started.record_saved!==true || started.comparisons_truncated===true || (Array.isArray(started.omitted_labels)&&started.omitted_labels.length))retryCoverage=false;
    if(total===null){total=started.segments;signature=started.page_signature;coverage=started.coverage_complete;for(let next=1;next<total;next++)queue.push({segment:next,half:null});reviewPanel.replaceChildren(element('p',targeted?'Reading this field from its close-up. Only this field is compared.':`The model inspects these captured page segments sequentially. Hidden content, nested scrollers and cross-origin frames may be missed. Up to 200 supported filled fields are compared; inspect all fields manually.${started.comparisons_truncated?' Some filled fields exceed comparison limits or cannot be compared; inspect them manually.':''}`,'footnote'));if(Array.isArray(started.omitted_labels))for(const label of started.omitted_labels.slice(0,200))if(typeof label==='string' && label.length<=200)reviewPanel.append(element('p',`Not compared: ${label}`,'review-label'));}
    else if(started.segments!==total || started.page_signature!==signature)throw new Error('The page URL or dimensions changed between captures; inspect again');
    if(started.record_saved===false)reviewPanel.append(element('p','This visual capture could not be saved to the application record.','review-label'));
    const captured=document.createElement('img');captured.alt=`${targeted?'Selected field crop, ':'Page segment '}${segment+1}${half===null?'':`, half ${half+1}`} sent to the local vision model`;captured.src=`data:image/png;base64,${started.screenshot}`;reviewPanel.append(element('h4',targeted?'Field close-up':`Page segment ${segment+1} of ${total}${half===null?'':`, half ${half+1}`}`),captured);
    const observation=await collectFormVisualStatus(pendingReceipt,()=>reviewPanel.isConnected);
    if(!observation)return;
    clearFormVisualReceipt(pendingReceipt);
    if(observation.record_saved!==true || !(observation.freshness_record_saved===true||observation.freshness_record_status==='already_saved'))retryCoverage=false;
    if(observation.record_saved===false)reviewPanel.append(element('p','This visual result could not be saved to the application record.','review-label'));
    if(observation.status!=='complete')throw new Error(observation.error || 'Visual review failed');
    completedTasks.push(pendingReceipt);
    if(observation.visual_freshness!=='same')allFresh=false;if(observation.freshness_record_saved===false&&observation.freshness_record_status!=='already_saved')reviewPanel.append(element('p','This fresh-capture check was not saved to the application record.','review-label'));if(['changed','unavailable'].includes(observation.visual_freshness))await refresh().catch(()=>{});if(observation.visual_freshness==='changed')reviewPanel.append(element('p','This page segment changed after the captured image. Inspect the live form and review again; animations can also cause this warning.','review-label'));else if(observation.visual_freshness==='unavailable')reviewPanel.append(element('p','A fresh page capture was unavailable. Inspect the live form manually.','review-label'));
    const review=observation.visual_review;if(!review || !Array.isArray(review.observations) || !Array.isArray(review.comparisons))throw new Error('Invalid visual review result');
    if(observation.target_unobserved===true){reviewPanel.append(element('p','The selected field could not be identified in the capture. Check for an overlay or scrolling, then inspect it again; it may still need manual review.','review-label'));await refresh().catch(()=>{});}else if(visualReviewNeedsQueueRefresh(review))await refresh().catch(()=>{});
    if(segment===0 && half===null)expected=review.comparisons;
    if(review.observation_limit_reached===true)retryCoverage=false;
    if(review.observation_limit_reached===true && !targeted){reviewPanel.append(element('p',half===null?'This segment reached the observation limit; inspecting its two halves. Fields at the split may be missed, so inspect the live page manually.':'This half reached the observation limit; additional fields may have been missed. Inspect the live page manually.','review-label'));await refresh().catch(()=>{});if(half===null){queue.push({segment,half:0},{segment,half:1});continue;}}
    segmentComparisons.push(...review.comparisons);observations.push(...review.observations);
    if(!review.observations.length)reviewPanel.append(element('p','No fields transcribed from this segment.','review-label'));
    if(targeted&&review.observations.length){const details=element('details'),summary=element('summary','Model transcription');details.append(summary,element('p','Read from the image. Nearby fields may be cut off or misread.','footnote'));for(const item of review.observations)details.append(element('p',`${item.label}: ${item.visible_value}`));reviewPanel.append(details);}
    else {if(review.observations.length)reviewPanel.append(element('p','Unverified model transcriptions; these can include placeholder text or unrelated page content.','review-label'));for(const item of review.observations)reviewPanel.append(element('p',`${item.label}: ${item.visible_value}`));}
   }
   if(completedTasks.length>1){
    reviewPanel.append(element('p','Rechecking earlier captures and live values before combining results…','footnote'));
    for(const receipt of completedTasks){
     if(!reviewPanel.isConnected)return;
     const check=await formVisualStatus(receipt);
     if(check.status!=='complete' || !check.visual_review || !Array.isArray(check.visual_review.comparisons))throw new Error('A final segment recheck was unavailable');
     if(check.visual_freshness!=='same')allFresh=false;
     if(!(check.freshness_record_saved===true||check.freshness_record_status==='already_saved'))retryCoverage=false;
     if(check.freshness_record_saved===false&&check.freshness_record_status!=='already_saved')reviewPanel.append(element('p','A final capture check could not be saved to the application record.','review-label'));
     segmentComparisons.push(...check.visual_review.comparisons);
     if(check.visual_freshness!=='same' || visualReviewNeedsQueueRefresh(check.visual_review))await refresh().catch(()=>{});
    }
   }
   if(!coverage&&!targeted)reviewPanel.append(element('p','Full capture coverage is not established. Embedded frames, nested scrollers or page size can hide content.','review-label'));
   if(!targeted)reviewPanel.append(element('p','Comparison with reviewed answers (model transcription may be wrong; screenshots cannot reliably distinguish placeholders from entered values):','review-label'));
   for(const item of expected){const status=visualComparisonStatus(item,expected,observations,allFresh,segmentComparisons);reviewPanel.append(element('p',targeted&&status==='transcription and live value match reviewed answer'?`Matched the reviewed answer at inspection: ${item.expected}`:`${item.label}: ${status} (reviewed: ${item.expected})`,targeted&&status==='transcription and live value match reviewed answer'?'visual-field-match':'review-label'));if(!targeted&&status!=='transcription and live value match reviewed answer'){const selector=visualRetrySelector(result.fields,fieldFocusSelect.options,item.label);if(selector){const retry=element('button',`Inspect ${item.label} more closely`);retry.type='button';retry.addEventListener('click',()=>{fieldFocusSelect.value=selector;fieldVisionButton.click();});reviewPanel.append(retry);}}}
   if(!targeted)reviewPanel.append(element('p','The final rechecks are sequential, so the page can still change afterward or between checks. This is not proof of correctness or submission approval; review the live form yourself.','footnote'));
   const comparisons=expected.map(item=>({selector:visualRetrySelector(result.fields,fieldFocusSelect.options,item.label),label:item.label,status:visualComparisonStatus(item,expected,observations,allFresh,segmentComparisons)}));
   outcome={status:'complete',fresh:allFresh,evidence_ready:retryCoverage,coverage_complete:coverage,comparisons,page_signature:signature,task_ids:completedTasks.map(receipt=>receipt.task)};
   if(!targeted&&retryCoverage)automaticRetry=visualAutoRetryCandidates(expected,observations,allFresh,coverage,segmentComparisons,result.fields,fieldFocusSelect.options);
  }catch(e){
   if(pendingReceipt&&formVisualReceiptEnded(e))clearFormVisualReceipt(pendingReceipt);
   if(reviewPanel.isConnected) {
    reviewPanel.append(element('p',`Visual review incomplete: ${e.message}. Inspect the live form manually.`, 'review-label'));
    if(pendingReceipt && savedFormVisualReceipt()?.task===pendingReceipt.task) {
     const retry=element('button','Recover the original visual result');
     retry.type='button';
     retry.addEventListener('click',()=>{if(!visualButton.disabled)void recoverFormVision();});
     reviewPanel.append(retry);
    }
   }
   await refresh().catch(()=>{});
  }finally{visualButton.disabled=false;if(fillButton && !fillCompleted)fillButton.disabled=false;}
  if(automaticRetry?.selectors.length&&reviewPanel.isConnected){
   const original=element('details','','visual-initial-review');original.append(element('summary',`Initial page review · ${automaticRetry.total} field${automaticRetry.total===1?'':'s'} to check`),...Array.from(reviewPanel.children));reviewPanel.replaceChildren(original);
   const followup=element('section','','visual-followups'),heading=element('h4','Closer field checks'),progress=element('p','','footnote'),stop=element('button','Stop remaining close-ups');
   stop.type='button';stop.className='secondary-button';progress.setAttribute('aria-live','polite');let stopped=false;stop.addEventListener('click',()=>{stopped=true;stop.disabled=true;progress.textContent='Stopping after the current field check…';});
   followup.append(heading,element('p','Scrolling makes the earlier page captures historical. Each close-up is a separate observation; it does not establish that the whole form is correct.','review-label'),progress,stop);reviewPanel.append(followup);
   const checks=[],followupStarted=Date.now();
   for(const selector of automaticRetry.selectors){
    if(stopped||!reviewPanel.isConnected||fillInProgress||Date.now()-followupStarted>120000)break;
    const field=result.fields.find(field=>field.selector===selector),card=element('section','','visual-followup-field'),closeup=element('div');
    card.append(element('h5',field?.label||'Selected field'),closeup);followup.append(card);
    progress.textContent=`Checking field ${checks.length+1} of ${automaticRetry.selectors.length}…`;
    const check=await focusFieldVision(selector,closeup);
    checks.push({selector,result:check});
    const current=check?.status==='complete'&&check.fresh===true&&check.evidence_ready===true&&check.comparisons?.length===1&&check.comparisons[0].selector===selector&&['transcription and live value match reviewed answer','transcription differs from reviewed answer'].includes(check.comparisons[0].status);
    if(!current){stopped=true;break;}
    // A fresh mismatch is still a review result. Never alter the saved answer.
   }
   stop.disabled=true;
   const observed=checks.filter(check=>check.result?.status==='complete'&&check.result?.fresh===true&&check.result?.evidence_ready===true&&check.result?.comparisons?.length===1&&check.result.comparisons[0].selector===check.selector&&['transcription and live value match reviewed answer','transcription differs from reviewed answer'].includes(check.result.comparisons[0].status));
   const resolved=observed.filter(check=>check.result.comparisons[0].status==='transcription and live value match reviewed answer').length;
   const remaining=automaticRetry.total-checks.length,unchecked=automaticRetry.total-observed.length;
   progress.textContent=`${observed.length} of ${automaticRetry.total} close-ups checked · ${resolved} matched at inspection${unchecked?` · ${unchecked} not checked`:''}.`;
   if(stopped||remaining)followup.append(element('p',stopped?'Follow-up stopped. Remaining fields need manual review.':'The close-up or time limit was reached. Review the remaining fields individually.','review-label'));
   outcome.followup={attempted:checks.length,checked:observed.length,resolved,remaining,unchecked,unresolved:automaticRetry.total-resolved,stopped,checks};
  }
  return outcome;
 }
 async function reviewAfterFillFailure(error,fill){
  notify(error.message);
  const noFieldsFilled=/^No fields were filled because (?:the attempt record could not be (?:created|written)|an existing value needs review|a replacement answer changed|network observation was unavailable):/.test(error.message) || error.message.startsWith('No fields were filled: the phone-country control needs manual review.');
  const lessonsChanged=/^(?:The lessons used for these suggestions changed(?:; inspect| or expired\. Inspect) the current page again|Form lessons could not be checked; inspect the current page again)(?:;|$)/.test(error.message);
  if(noFieldsFilled||lessonsChanged){visualPanel.replaceChildren(element('p',`${lessonsChanged?'No fields were filled in this attempt. ':''}${error.message} The review session remains open.`, 'review-label'));await refresh().catch(()=>{});fill.disabled=lessonsChanged||error.message.startsWith('No fields were filled because network observation was unavailable:');return;}
  panel.append(element('p','Fill did not complete. Fields may have changed; inspect the browser before continuing.','review-label'));
  if(error.message.includes('The form changed after filling; inspect the new fields and review it again')){const lesson=element('button','Review a lesson from this change');lesson.type='button';lesson.addEventListener('click',prepareChangedFormLesson);panel.append(lesson);}
  fillCompleted=true;fillInProgress=false;visualButton.disabled=false;
  try{const status=await api('/api/form/session-status',{session_id:result.session_id});if(status.active!==true||status.session_id!==result.session_id||!Array.isArray(status.completed_selectors)||status.completed_selectors.length>500||status.completed_selectors.some(selector=>typeof selector!=='string'))throw new Error('Completed fields could not be recovered');const completed=new Set(status.completed_selectors),matched=new Set();fieldFocusSelect.replaceChildren();for(const [index,field] of (result.fields||[]).entries())if(completed.has(field.selector)){fieldFocusSelect.append(new Option(`${field.label} · field ${index+1}`,field.selector));matched.add(field.selector);}fieldFocus.hidden=fieldFocusSelect.options.length===0;if(fieldFocusSelect.options.length)panel.append(element('p','Completed field commands are available for focused review; their current values still need checking.','review-label'));const unmatched=completed.size-matched.size;if(unmatched)panel.append(element('p',`${unmatched} completed ${unmatched===1?'field is':'fields are'} absent from this review. Inspect the live form manually.`, 'review-label'));}catch(e){panel.append(element('p','Completed fields could not be recovered for focused review. Inspect the live form manually.','review-label'));}
  if((error.message.toLowerCase().includes('non-get/head request was observed') || error.message.toLowerCase().includes('network observation was unavailable')))visualPanel.append(element('p','Automatic visual review paused because a request was observed or network observation was unavailable. Check the employer site before continuing.','review-label'));else try{await inspectVisual();}catch(e){visualPanel.append(element('p',`Visual review could not start: ${e.message}. Inspect the live form manually.`,'review-label'));}
  await refresh().catch(()=>{});
 }
 visualButton.addEventListener('click',()=>inspectVisual());
 const selections=[],manualAnswers=[],replacementApprovals=new Map();function desiredSelection(selector){const suggested=selections.find(item=>item.box.value===selector && item.box.checked);if(suggested)return suggested.input.value;const manual=manualAnswers.find(item=>item.selector===selector);if(manual?.kind==='multi_select')return manual.input._selected.size?JSON.stringify(Array.from(manual.input._selected).sort()):'';return manual && typeof manual.input.value==='string' ? manual.input.value : ''; }for(const field of result.fields){const patternNotice=formPatternNotice(field);if(patternNotice)panel.append(element('p',patternNotice,'footnote'));const editorNotice=formEditorNotice(field);if(editorNotice)panel.append(element('p',editorNotice,'review-label'));if(Number.isInteger(field.min_length_utf16)||Number.isInteger(field.max_length_utf16))panel.append(element('p',`${field.label}: ${Number.isInteger(field.min_length_utf16)?`minimum ${field.min_length_utf16} for nonempty values`:''}${Number.isInteger(field.min_length_utf16)&&Number.isInteger(field.max_length_utf16)?'; ':''}${Number.isInteger(field.max_length_utf16)?`maximum ${field.max_length_utf16}`:''} UTF-16 code units. Emoji may use two units; review the full answer before filling.`,'footnote'));const mapping=result.suggestions.find(item=>item.field_selector===field.selector);if(mapping){const row=element('div','','field-selection'),label=element('label'),box=document.createElement('input'),choices=field.field_type && typeof field.field_type==='object'?(field.field_type.select?.options || field.field_type.radio?.options):null;box.type='checkbox';box.checked=preselectFormSuggestion(field.selector,result.repeated_label_selectors);box.value=field.selector;label.append(box,document.createTextNode(` Fill ${field.label}`));if(!box.checked)row.append(element('p','Repeated label: select or edit this answer only after checking which field it belongs to.','review-label'));let input;if(Array.isArray(choices)){input=document.createElement('select');for(const option of choices)input.append(new Option(option,option));}else{input=document.createElement(field.field_type==='text_area'?'textarea':'input');if(field.field_type==='email')input.type='email';if(isNumberField(field)){input.type='number';input.step='any';}if(['date','month','time'].includes(field.field_type))input.type=field.field_type;if(field.field_type==='date_time_local')input.type='datetime-local';input.maxLength=4000;}const originalValue=mapping.value.text ?? mapping.value.date ?? '';input.value=originalValue;input.setAttribute('aria-label',`Reviewed answer for ${field.label}`);input.addEventListener('input',()=>{box.checked=true;});selections.push({box,input,original:originalValue});row.append(label,input);attachFormLengthCounter(row,input,field);panel.append(row);const picker=profileValuePicker(context.profile,input,field,result.session_id);if(picker)panel.append(picker);}else {const multiOptions=field.field_type && typeof field.field_type==='object' ? field.field_type.multi_select?.options : null;const selectOptions=field.field_type && typeof field.field_type==='object' ? (field.field_type.select?.options || field.field_type.radio?.options) : null;const editable=!field.sensitive && ((isNumberField(field)||['text','email','text_area','date','month','time','date_time_local','checkbox'].includes(field.field_type)) || (Array.isArray(selectOptions) && selectOptions.length>0) || (Array.isArray(multiOptions) && multiOptions.length>0));if(editable){const isMulti=Array.isArray(multiOptions),label=isMulti?element('fieldset','','manual-answer multi-answer'):element('label',`${field.label}${field.required?' (required)':''}`,'manual-answer');if(isMulti)label.append(element('legend',`${field.label}${field.required?' (required)':''}`),element('p','Select all that apply. Filling replaces the current selection on the application page.','footnote'));let input;if(isMulti){input=element('div','','multi-options');input._selected=new Set();const list=element('div','','multi-choice-list'),count=element('p','','multi-choice-count'),summary=element('p','','multi-choice-count'),filter=document.createElement('input');const updateSummary=()=>{summary.textContent=input._selected.size?`Selected: ${Array.from(input._selected).join(', ')}`:'No choices selected';};filter.type='search';filter.placeholder='Filter choices';filter.setAttribute('aria-label',`Filter ${field.label} choices`);filter.hidden=multiOptions.length<=40;const paging=element('div','','multi-paging'),previous=element('button','Previous choices'),next=element('button','Next choices');previous.type=next.type='button';paging.append(previous,next);let offset=0;const renderChoices=()=>{const query=filter.value.trim().toLocaleLowerCase(),matching=multiOptions.filter(option=>option.toLocaleLowerCase().includes(query));if(offset>=matching.length)offset=Math.max(0,Math.floor((matching.length-1)/40)*40);previous.disabled=offset===0;next.disabled=offset+40>=matching.length;paging.hidden=matching.length<=40;const updateCount=()=>{count.textContent=`Showing ${matching.length?offset+1:0}–${Math.min(offset+40,matching.length)} of ${matching.length} choices · ${input._selected.size} selected`;};list.replaceChildren();for(const option of matching.slice(offset,offset+40)){const choice=element('label','','multi-choice'),box=document.createElement('input');box.type='checkbox';box.value=option;box.checked=input._selected.has(option);box.addEventListener('change',()=>{if(box.checked && input._selected.size>=100){box.checked=false;notify('Select at most 100 options for one field');}else if(box.checked)input._selected.add(option);else input._selected.delete(option);updateSummary();updateCount();});choice.append(box,document.createTextNode(` ${option}`));list.append(choice);}updateCount();};filter.addEventListener('input',()=>{offset=0;renderChoices();});previous.addEventListener('click',()=>{offset=Math.max(0,offset-40);renderChoices();});next.addEventListener('click',()=>{offset+=40;renderChoices();});input.append(filter,count,summary,list,paging);updateSummary();renderChoices();}else if(field.field_type==='checkbox'){input=document.createElement('select');input.append(new Option('Leave unchanged',''),new Option('Checked','true'),new Option('Unchecked','false'));}else if(Array.isArray(selectOptions)){input=document.createElement('select');input.append(new Option('Leave for manual review',''));for(const option of selectOptions)input.append(new Option(option,option));}else{input=document.createElement(field.field_type==='text_area'?'textarea':'input');if(field.field_type==='email')input.type='email';if(isNumberField(field)){input.type='number';input.step='any';}if(field.field_type==='date')input.type='date';if(field.field_type==='month')input.type='month';if(field.field_type==='time')input.type='time';if(field.field_type==='date_time_local')input.type='datetime-local';input.maxLength=4000;input.placeholder='Leave blank to handle manually';}input.setAttribute('aria-label',field.label);if((isNumberField(field)||['text','text_area'].includes(field.field_type)))input.addEventListener('input',()=>{delete input._draftId;});manualAnswers.push({selector:field.selector,input,kind:Array.isArray(multiOptions)?'multi_select':field.field_type});label.append(input);attachFormLengthCounter(label,input,field);attachNumberConstraints(label,field);panel.append(label);if(field.field_type==='checkbox' && !(result.model_review_selectors||[]).includes(field.selector))panel.append(checkboxEvidenceControl(result.session_id,field));const picker=profileValuePicker(context.profile,input,field,result.session_id);if(picker)panel.append(picker);if((isNumberField(field)||['text','text_area'].includes(field.field_type))){const suggest=element('button','Draft answer with local AI'),draft=element('div','','answer-draft');suggest.type='button';suggest.addEventListener('click',async()=>{suggest.disabled=true;draft.replaceChildren(element('p','Drafting locally…'));try{const collected=await collectFormAnswer(result.session_id,field,()=>draft.isConnected);if(!collected)return;const {receipt,outcome}=collected,answer=outcome.answer;draft.replaceChildren(element('p',answer.text),element('p','Review every claim; cited qualifications do not prove the answer is accurate.','footnote'));if(Number.isInteger(answer.length?.used_utf16)&&Number.isInteger(answer.length?.limit_utf16))draft.append(element('p',`Draft length: ${answer.length.used_utf16} of ${answer.length.limit_utf16} UTF-16 code units. Editing can change the length; review it before filling.`,'footnote'));for(const source of answer.sources)draft.append(element('p',`Source: ${source}`,'footnote'));showAnswerEvidence(draft,answer);const evidenceState=element('p','Evidence applies to the original generated text only.','footnote');evidenceState.setAttribute('aria-live','polite');draft.append(evidenceState);const use=element('button','Use this draft');use.type='button';use.addEventListener('click',()=>{useFormDraft(input,answer,receipt.task,outcome.provenance_available);bindDraftEvidence(input,evidenceState);});if(outcome.provenance_available!==true)draft.append(element('p','The draft can be used, but its sources cannot be linked to the application record in this session.','review-label'));draft.append(use);}catch(e){draft.replaceChildren(element('p',e.message,'review-label'));}finally{suggest.disabled=false;}});panel.append(suggest,draft);if(field.field_type==='text_area')panel.append(savedCoverLetterControl(job,input));}}else panel.append(element('p',formFieldManualNotice(field,result),field.sensitive?'review-label':''));}}

 const attachmentFields = result.fields.filter(field => field.field_type === 'file' && !field.sensitive);
 if (attachmentFields.length) {
  panel.append(element('p','Attach reviewed PDFs only. Convert DOCX, PNG or JPEG files in Documents first. Attaching may send a file to the site immediately, before any application is submitted.'));
  const notice = unreadableDocumentMessage(context.unreadable_documents);
  if (notice) {
   const warning = element('p', notice, 'review-label');
   warning.setAttribute('role', 'status');
   panel.append(warning);
  }
  const pdfs = new Map(context.documents.filter(doc => /\.pdf$/i.test(doc.name)).map(doc => [doc.id, doc]));
  for (const field of attachmentFields) appendFormAttachment(panel, job.id, result.session_id, field, pdfs);
 }

 appendReplacementReview(panel, result, desiredSelection, replacementApprovals);

 appendFormReviewReasons(panel,visibleFormReviewReasons(result));
 if(formAllowsFill(result)){const history=globalThis.HistoryMapping?.control(result,manualAnswers,context.profile,{onExpiry:updateSessionEstimate});if(history)panel.append(history);}
 if(!result.fields.length)panel.append(element('p','No fields were detected. Manual review may be needed.'));
 if(formRequiresVisibleBrowser(result)){panel.append(element('p','Manual review may require a visible browser. Reopening closes this session and starts from the selected starting page; unsaved site changes and unsent answers in this panel may be lost.','review-label'));const reopen=element('button','Close session and reopen visibly');reopen.type='button';reopen.addEventListener('click',async()=>{if(fillInProgress || visualButton.disabled){notify('Finish the current action before reopening the browser.');return;}const warning=(fillCompleted || fillAttempted?'Fields may have been filled. ':'')+'Reopening closes this session and starts at the selected starting page; unsaved site changes and unsent answers in this panel may be lost. Continue?';if(!window.confirm(warning))return;reopen.disabled=true;let closed=false,restartStatus=null;try{await reopenVisibleFormReview(job.id,result.session_id,()=>{closed=true;if(activeReviewSession===result.session_id)activeReviewSession=null;renderReviewQueue();clearInterval(sessionTimer);panel.disabled=true;restartStatus=element('p','Session closed; starting a visible inspection.','review-label');restartStatus.setAttribute('role','status');root.append(restartStatus);},result.source_route===true);}catch(error){notify(error.message);if(!closed)reopen.disabled=false;else if(restartStatus)restartStatus.textContent='Session closed. Visible inspection did not complete; use session recovery or start again.';await recoverReviewSession().catch(()=>{});}});panel.append(reopen);}
 const image=document.createElement('img');image.alt='Application form screenshot';image.className='form-screenshot';if(result.screenshot){image.src=`data:image/png;base64,${result.screenshot}`;panel.append(image);}
 if(formAllowsFill(result) && (result.suggestions.length || manualAnswers.length)){panel.append(element('p',`Destination: ${result.origin}. Review every suggested value before filling. The current page is checked again before filling. Rich text editors receive plain text and may lose formatting.`));const fill=element('button','Fill reviewed fields');fillButton=fill;fill.type='button';fill.addEventListener('click',async()=>{if(fillInProgress || visualButton.disabled)return;fillInProgress=true;fill.disabled=true;visualButton.disabled=true;visualPanel.replaceChildren(element('p','Filling fields; earlier visual observations are no longer current.','review-label'));try{const reviewed_replacements=[];for(const approval of replacementApprovals.values()){const desired=desiredSelection(approval.selector);if(!desired)continue;if(desired!==approval.expected)throw new Error('No fields were filled because a replacement answer changed: inspect and approve that selection again');reviewed_replacements.push({selector:approval.selector,digest:approval.digest,reviewed:true});}fillAttempted=true;const outcome=await api('/api/form/fill',{session_id:result.session_id,reviewed:true,reviewed_replacements,selectors:selections.filter(item=>item.box.checked && !formSuggestionUsesAnswerPayload(item)).map(item=>item.box.value),answers:[...selections.filter(item=>item.box.checked && item.input.value.trim() && formSuggestionUsesAnswerPayload(item)).map(item=>formAnswerPayload({selector:item.box.value,input:item.input,kind:'text'})),...manualAnswers.filter(item=>item.kind==='multi_select'?item.input._selected.size>0:item.input.value.trim()).map(formAnswerPayload)]});updateSessionEstimate(outcome.expires_in_seconds);panel.append(element('p',`${prefillOutcomeSummary(outcome)} The browser remains open for up to ${outcome.expires_in_seconds} seconds for review. Smart Jobseeker did not press submit.`));if(outcome.filled_fields?.length)panel.append(element('p',`Reviewed fields: ${outcome.filled_fields.join(', ')}.`));if(outcome.required_not_filled?.length)panel.append(element('p',`Required fields needing review: ${outcome.required_not_filled.join(', ')}. They may have been entered or attached separately; check the browser.`,'review-label'));for(const reason of outcome.manual_review || [])panel.append(element('p',reason,'review-label'));if(formRequiresVisibleBrowser({visible:result.visible,fields:result.fields,manual_review:outcome.manual_review}))panel.append(element('p','Manual review may require the visible browser. Closing this headless session may discard unsaved site changes; inspect them before closing.','review-label'));panel.append(element('p','The site may change or clear fields after filling. Review the current page and any later steps.','footnote'));image.src=`data:image/png;base64,${outcome.screenshot}`;if(!image.isConnected)panel.append(image);const completed=new Set(outcome.completed_selectors || []);fieldFocusSelect.replaceChildren();for(const [index,field] of (result.fields || []).entries())if(completed.has(field.selector))fieldFocusSelect.append(new Option(`${field.label} · field ${index+1}`,field.selector));fieldFocus.hidden=fieldFocusSelect.options.length===0;fillCompleted=true;fillInProgress=false;visualButton.disabled=false;if(outcome.non_read_request_observed===true || outcome.network_observation_unavailable===true)visualPanel.append(element('p','Automatic visual review paused because a request was observed or network observation was unavailable. Check the employer site before continuing.','review-label'));else try{await inspectVisual();}catch(e){visualPanel.append(element('p',`Visual review could not start: ${e.message}. Inspect the live form manually.`,'review-label'));}await refresh().catch(e=>notify(`Fields were filled, but the workspace could not refresh: ${e.message}`));}catch(e){await reviewAfterFillFailure(e,fill);}finally{fillInProgress=false;visualButton.disabled=false;}});panel.append(fill);}
 panel.append(fieldFocus,visualButton,element('p','The model can mistake placeholder text for an entered value. A visual match is only confirmed when the live field value also matches; inspect uncertain fields yourself.','footnote'),visualPanel);
 const rescan = element('button', 'Inspect current page');
 rescan.type = 'button';
 rescan.addEventListener('click', async () => {
  const ownedFocus = document.activeElement === rescan;
  rescan.disabled = true;
  try {
   const task = await startFormReview('/api/form/rescan-start', {session_id: result.session_id}, job.id);
   notify('Inspecting the current page');
   await followFormNavigation(task, job.id, result);
   if (ownedFocus && !panel.isConnected && document.activeElement === document.body) {
    root.querySelector('h3[aria-describedby="form-rescan-difference"]')?.focus();
   }
  } catch (error) {
   notify(error.message);
   rescan.disabled = false;
   if (ownedFocus && rescan.isConnected && document.activeElement === document.body) rescan.focus();
   await recoverReviewSession();
  }
 });
 const navigationHelp = element('p', result.visible ? 'After moving to another section in the visible browser, inspect the current page again.' : 'Inspect the current page again to refresh its fields.', 'footnote');
 panel.insertBefore(navigationHelp, sessionAlert.nextSibling);
 panel.insertBefore(rescan, navigationHelp.nextSibling);
 const close = element('button', 'Close review session');
 close.type = 'button';
 close.addEventListener('click', async () => {
   if (fillInProgress || visualButton.disabled) {
     notify('Finish the current action before closing the browser.');
     return;
   }
   if (!window.confirm('Closing this review may discard unsaved site changes and unsent answers in this panel. Continue?')) return;
   close.disabled = true;
   try {
     await closeFormReviewSession(result.session_id);
     if (activeReviewSession === result.session_id) activeReviewSession = null;
     renderReviewQueue();
     if (panel.isConnected) {
       panel.disabled = true;
       clearInterval(sessionTimer);
       const status = element('p', 'Review session closed. The displayed answers are retained for reference; start a new inspection to continue.', 'review-label');
       status.setAttribute('role', 'status');
       root.append(status);
     }
   } catch (error) {
     notify(error.message);
     if (activeReviewSession === result.session_id) await recoverReviewSession();
     close.disabled = false;
   }
 });
 panel.append(close);
 panel.dataset.sessionId = result.session_id;
}
let officePathRevision=0;
document.querySelector('#office-path-form').elements.path.addEventListener('input',()=>{officePathRevision++;});
async function loadOfficeSetting(){const revision=officePathRevision;try{const result=await api('/api/tool-status');if(revision!==officePathRevision)return;const setting=result.office_setting;if(!setting || typeof setting!=='object')return;const form=document.querySelector('#office-path-form'),info=document.querySelector('#office-path-info');if(typeof setting.path==='string')form.elements.path.value=setting.path;if(setting.error)info.textContent=`Could not read the saved LibreOffice location: ${setting.error}. Clear or replace it.`;else if(setting.available===false)info.textContent='The saved LibreOffice location is unavailable. Clear or replace it.';else if(typeof setting.path==='string')info.textContent='Saved location loaded. Run a conversion to verify it works.';}catch(_){}}
void loadOfficeSetting();
document.querySelector('#office-path-form').addEventListener('submit',async event=>{event.preventDefault();officePathRevision++;const form=event.currentTarget,button=form.querySelector('button'),info=document.querySelector('#office-path-info');button.disabled=true;try{const result=await api('/api/office-path',{path:form.elements.path.value.trim()});info.textContent=result.active?`Saved. Active LibreOffice candidate: ${result.active}. Run a conversion to verify it works.`:'Saved. No LibreOffice candidate was found.';}catch(error){info.textContent=error.message;}finally{button.disabled=false;}});
document.querySelector('#tool-status').addEventListener('click',async()=>{try{const result=await api('/api/tool-status');document.querySelector('#tool-info').textContent=`Browser: ${result.browser || 'not found'} · LibreOffice: ${result.libreoffice || 'not found'} · PDF Python candidate: ${result.pdf_python || 'not found'} (automatic operations may use another PATH runtime if needed).`;}catch(e){notify(e.message);}});
let runtimeStartFollowing=false;
let runtimeStartRequesting=false;
function setRuntimeStartDisabled(disabled){
  for(const button of document.querySelectorAll('[data-runtime-start]'))button.disabled=disabled;
  nativeSelectionPanel?.setBusy(disabled);
}
function runtimeStartMessage(message){document.querySelector('#runtime-start-info').textContent=message;}
function nativeRuntimeStatusText(status) {
  if (status.checking) return 'A native model check is in progress.';
  if (status.selection_required) return 'Choose a local GGUF pair or select reviewed Qwen to use native inference.';
  if (typeof status.display_name !== 'string' || !Number.isSafeInteger(status.requested_context_tokens)) return 'Native model status is unavailable.';
  const requested = status.requested_context_tokens.toLocaleString();
  if (!status.last_check) return `${status.display_name} · ${requested} tokens requested. Run a check to verify text, vision and runtime setup.`;
  const {checked_at, result} = status.last_check;
  const date = new Date(checked_at * 1000).toLocaleString();
  const device = result.device_name ? `${result.device_name} (${result.device})` : result.device;
  let summary = `${status.display_name} · Last check ${date} · ${result.context_tokens.toLocaleString()} effective tokens · Selected device ${device} · ${result.reasoning_effort} · Text and vision verified · Runtime closed`;
  const timing = result.decode_timing;
  if (Number.isSafeInteger(timing?.completions) && timing.completions > 0
      && timing.completions <= result.verified_completions
      && Number.isSafeInteger(timing.tokens) && timing.tokens >= timing.completions
      && Number.isFinite(timing.elapsed_ms) && timing.elapsed_ms > 0) {
    const rate = timing.tokens * 1000 / timing.elapsed_ms;
    if (Number.isFinite(rate)) summary += ` · llama.cpp decode ${rate.toFixed(1)} tok/s (${timing.tokens.toLocaleString()} tokens)`;
  }
  const memory = result.memory;
  if (Number.isSafeInteger(memory?.host_sample_count) && memory.host_sample_count > 0
      && Number.isSafeInteger(memory.minimum_sampled_host_free_bytes) && memory.minimum_sampled_host_free_bytes >= 0) {
    summary += ` · Lowest sampled free RAM ${(memory.minimum_sampled_host_free_bytes / 1073741824).toFixed(2)} GiB`;
  }
  if (Number.isSafeInteger(memory?.peak_job_commit_bytes) && memory.peak_job_commit_bytes > 0
      && Number.isSafeInteger(memory.job_commit_limit_bytes) && memory.job_commit_limit_bytes > 0) {
    summary += ` · Peak runtime commit ${(memory.peak_job_commit_bytes / 1073741824).toFixed(2)} GiB (${(memory.job_commit_limit_bytes / 1073741824).toFixed(2)} GiB limit)`;
  }
  const gpuMemory = [];
  for (const [metric, label] of [['dedicated_bytes', 'dedicated'], ['shared_bytes', 'shared']]) {
    const bytes = memory?.gpu_process_sample?.[metric];
    if (Number.isSafeInteger(bytes) && bytes >= 0) gpuMemory.push(`${(bytes / 1073741824).toFixed(2)} GiB ${label}`);
  }
  if (gpuMemory.length) summary += ` · Sampled runtime GPU memory ${gpuMemory.join(', ')}`;
  else if (memory) summary += ' · Windows GPU memory sample unavailable';
  return summary;
}
let nativeStatusRequest = 0;
async function refreshNativeRuntimeStatus() {
  const info = document.querySelector('#native-runtime-info');
  const request = ++nativeStatusRequest;
  let message;
  try { message = nativeRuntimeStatusText(await api('/api/model-status')); }
  catch (error) { message = error.message; }
  if (request === nativeStatusRequest) info.textContent = message;
}
async function followRuntimeStart(task){
  if(runtimeStartFollowing)return;
  runtimeStartFollowing=true;
  const info=document.querySelector('#runtime-start-info');
  setRuntimeStartDisabled(true);
  try{
    let result;
    do{
      await new Promise(resolve=>setTimeout(resolve,1000));
      result=await api('/api/runtime-start/status',{task_id:task});
      nativeSelectionPanel?.setStop(result.status==='running' && result.can_cancel===true ? task : null);
    }while(result.status==='running');
    sessionStorage.removeItem('waypoint-runtime-start');
    if(result.status!=='complete')throw new Error(result.error || 'Runtime startup failed');
    const runtime=result.result;
    if(runtime?.engine!=='llama.cpp' || runtime.stopped!==true ||
      ![32768,65536].includes(runtime.context_tokens) || runtime.vision_verified!==true ||
      !Number.isSafeInteger(runtime.verified_completions) || runtime.verified_completions<2){
      throw new Error('The native runtime check is incomplete');
    }
    if(Number.isSafeInteger(runtime.native_choice_revision)){
      info.textContent=`${runtime.model} passed the check and is selected.`;
    }else{
      info.textContent='The model passed both checks and the runtime has closed.';
    }
  }catch(error){
    if(error.message==='Runtime startup not found')sessionStorage.removeItem('waypoint-runtime-start');
    info.textContent=error.message;
  }finally{
    await nativeSelectionPanel?.refresh();
    await refreshNativeRuntimeStatus();
    nativeSelectionPanel?.setStop(null);
    runtimeStartFollowing=false;
    setRuntimeStartDisabled(runtimeStartRequesting);
  }
}
async function recoverRuntimeStart(){let task=sessionStorage.getItem('waypoint-runtime-start');if(!task){try{const active=await api('/api/runtime-start/active');task=active.task_id;if(task)sessionStorage.setItem('waypoint-runtime-start',task);}catch(_){return;}}if(task)await followRuntimeStart(task);}
async function startRuntimeTask(request, working){
  const info=document.querySelector('#runtime-start-info');
  if(runtimeStartFollowing || runtimeStartRequesting)return;
  runtimeStartRequesting=true;
  setRuntimeStartDisabled(true);
  try{
    let task=sessionStorage.getItem('waypoint-runtime-start');
    if(!task){
      info.textContent=working;
      const started=await api('/api/runtime-start/start',request);
      task=started.task_id;
      if(!task)throw new Error('Runtime startup did not return a task identity');
      sessionStorage.setItem('waypoint-runtime-start',task);
    }
    await followRuntimeStart(task);
  }catch(error){
    info.textContent=error.message;
    if(request.selection)await nativeSelectionPanel?.refresh();
  }
  finally{runtimeStartRequesting=false;setRuntimeStartDisabled(runtimeStartFollowing);}
}
function startRuntime(){
  return startRuntimeTask({engine:'llama.cpp'},'Checking the selected local model…');
}
for(const button of document.querySelectorAll('[data-runtime-start]'))button.addEventListener('click',startRuntime);
const nativeSelectionPanel=window.WaypointModelPreferences?.mountNative?.(document.querySelector('#native-model-form'),{
  api,activate:startRuntimeTask,message:runtimeStartMessage,
  stop:document.querySelector('[data-native-model-stop]'), refreshStatus:refreshNativeRuntimeStatus,
});
void refreshNativeRuntimeStatus();
void recoverRuntimeStart();
let modelInstallFollowing=false;
let followedModelInstall=null;
const modelInstallKey='waypoint-model-install';
const modelInstallChoice=document.querySelector('#model-install-choice');
const modelInstallSource=document.querySelector('#model-install-source');
function showModelInstallSource(){
  modelInstallSource.hidden=modelInstallChoice.value!=='native-qwen-import';
}
modelInstallChoice.addEventListener('change',showModelInstallSource);
showModelInstallSource();
async function followModelInstall(task){
  if(modelInstallFollowing)return;
  modelInstallFollowing=true;
  followedModelInstall=task;
  const button=document.querySelector('#model-install'),pause=document.querySelector('#model-install-pause'),info=document.querySelector('#model-install-info');
  button.disabled=true;
  try{
    let result;
    do{
      await new Promise(resolve=>setTimeout(resolve,1500));
      result=await api('/api/model-install/status',{task_id:task});
      if(result.status==='running'){
        pause.hidden=result.can_pause!==true;
        const total=result.total,done=result.completed;
        const part=Number.isSafeInteger(total)&&total>0&&Number.isSafeInteger(done)&&done>=0?' · '+Math.min(100,Math.floor(done*100/total))+'%':'';
        info.textContent=(result.phase || 'Installing model')+part;
      }
    }while(result.status==='running');
    sessionStorage.removeItem(modelInstallKey);
    if(result.status!=='complete')throw new Error(result.error || 'Model installation failed');
    const value=result.result;
    if(value?.engine!=='llama.cpp' || value.verified!==true){
      throw new Error('The model installation could not be verified');
    }
    info.textContent='Qwen 3.8 27B is verified in the private model cache.';
  }catch(error){
    if(error.message==='Model installation not found')sessionStorage.removeItem(modelInstallKey);
    info.textContent=error.message;
  }finally{
    followedModelInstall=null;
    modelInstallFollowing=false;
    button.disabled=false;
    pause.hidden=true;
    pause.disabled=false;
  }
}
async function recoverModelInstall(){
  let task=sessionStorage.getItem(modelInstallKey);
  if(!task){
    try{
      task=(await api('/api/model-install/active')).task_id;
      if(task)sessionStorage.setItem(modelInstallKey,task);
    }catch(_){return;}
  }
  if(task)await followModelInstall(task);
}
document.querySelector('#model-install').addEventListener('click',async()=>{
  const button=document.querySelector('#model-install'),info=document.querySelector('#model-install-info');
  if(modelInstallFollowing)return;
  button.disabled=true;
  try{
    let task=sessionStorage.getItem(modelInstallKey);
    if(!task){
      const request={model:modelInstallChoice.value};
      if(request.model==='native-qwen-import'){
        const weights=document.querySelector('#model-install-weights').value.trim();
        const projector=document.querySelector('#model-install-projector').value.trim();
        if(!weights || !projector)throw new Error('Enter paths for the weights and vision projector.');
        request.source={weights,projector};
      }
      info.textContent='Preparing model setup…';
      task=(await api('/api/model-install/start',request)).task_id;
      if(!task)throw new Error('Model setup did not return a task identity');
      sessionStorage.setItem(modelInstallKey,task);
    }
    await followModelInstall(task);
  }catch(error){info.textContent=error.message;}
  finally{button.disabled=false;}
});
document.querySelector('#model-install-pause').addEventListener('click',async event=>{
  const button=event.currentTarget,task=followedModelInstall;
  if(!task || button.disabled || button.hidden)return;
  button.disabled=true;
  try{
    await api('/api/model-install/cancel',{task_id:task});
    if(followedModelInstall===task)button.hidden=true;
  }catch(error){
    if(followedModelInstall===task){
      document.querySelector('#model-install-info').textContent=error.message;
      button.disabled=false;
    }
  }
});
void recoverModelInstall();
function gpuStatusText(result) {
  if (result.state === 'unsupported') return 'GPU memory sampling is unavailable on this operating system.';
  if (result.state === 'unavailable' || !Array.isArray(result.adapters) || !result.adapters.length) {
    return 'GPU memory could not be sampled. Check the model runtime for its selected device.';
  }
  const gib = value => Number.isSafeInteger(value) && value >= 0
    ? `${(value / 1073741824).toFixed(2)} GiB` : 'unavailable';
  const lines = result.adapters.map((adapter, index) => {
    const name = typeof adapter.name === 'string' && adapter.name ? adapter.name : `GPU ${index + 1}`;
    return `${name} · ${gib(adapter.used_bytes)} used / ${gib(adapter.total_bytes)} dedicated`;
  });
  const detail = result.state === 'sampled' ? '' : ' Some GPU data is incomplete.';
  return `${lines.join(' · ')}.${detail} Dedicated memory usage can change before model load.`;
}
document.querySelector('#gpu-status').addEventListener('click',async()=>{const button=document.querySelector('#gpu-status'),info=document.querySelector('#gpu-info');button.disabled=true;try{info.textContent=gpuStatusText(await api('/api/gpu-status'));}catch(e){info.textContent=`GPU memory could not be checked: ${e.message}`;}finally{button.disabled=false;}});
const templateArchiveKey='waypoint-template-archive',templateEditKey='waypoint-template-edit';
const templateEditRuntime=new Map();
let templateEditFollowing=false,templateEditAdmission=false;

/** @param {object|string} value Stable receipt or legacy task ID. @returns {object|null} Exact retained edit reference. */
function templateEditReference(value){
 if(typeof value==='string')return value.trim()&&!value.startsWith('template-edit-')?{task:value}:null;
 if(typeof value?.task!=='string'||!value.task.trim())return null;
 if(!value.task.startsWith('template-edit-'))return {task:value.task};
 if(!/^template-edit-b-[0-9a-f]{32}$/.test(value.task)||!/^[0-9a-f]{64}$/.test(value.digest||'')
  ||typeof value.document!=='string'||!value.document||value.job!==null&&(typeof value.job!=='string'||!value.job))return null;
 return {task:value.task,digest:value.digest,document:value.document,job:value.job};
}
function storedTemplateEdit(key){
 if(templateEditRuntime.has(key))return templateEditRuntime.get(key);
 let value=null;
 try{
  const raw=sessionStorage.getItem(key);
  if(raw){try{value=templateEditReference(JSON.parse(raw))||templateEditReference(raw);}catch(_){value=templateEditReference(raw);}}
 }catch(_){}
 return value;
}
/** @param {string} key Edit or archive pointer. @param {object|null} receipt Exact reference. @returns {void} Saves only compact identity. */
function storeTemplateEdit(key,receipt){
 templateEditRuntime.set(key,receipt);
 try{
  if(!receipt)sessionStorage.removeItem(key);
  else sessionStorage.setItem(key,receipt.digest===undefined?receipt.task:JSON.stringify(receipt));
 }catch(_){}
}
function pendingTemplateEdit(){return storedTemplateEdit(templateEditKey);}
function pendingTemplateArchive(){return storedTemplateEdit(templateArchiveKey);}
function sameTemplateEdit(a,b){return Boolean(a&&b&&a.task===b.task&&a.digest===b.digest&&a.document===b.document&&a.job===b.job);}
function clearTemplateEdit(receipt){if(sameTemplateEdit(receipt,pendingTemplateEdit()))storeTemplateEdit(templateEditKey,null);}
function templateEditScope(receipt){return {task_id:receipt.task,...(receipt.digest===undefined?{}:{request_digest:receipt.digest})};}
/** @param {object} pending Current task discovery. @param {boolean} archive Choose the published archive task.
 * @returns {object|null} Exact scoped or legacy reference, without collection.
 */
function templateEditDiscovery(pending,archive=false){
 const id=pending?.[archive?'archive_task_id':'task_id'],scope=pending?.[archive?'archive_scope':'task_scope'];
 if(id===null)return null;
 if(typeof id!=='string'||!id)throw new Error('Invalid pending template edit');
 const receipt=templateEditReference({task:id,digest:scope?.request_digest,document:scope?.document_id,job:scope?.job_id});
 if(!receipt||receipt.digest!==undefined&&scope?.task_id!==id)throw new Error('Invalid pending template edit scope');
 return receipt;
}
/** @param {object} request Exact reviewed edit request. @returns {Promise<string>} Ordered request digest matching the server. */
async function templateEditDigest(request){
 const ordered=request.edits.map(edit=>[edit.before,edit.after,edit.suggestion_digest??null,edit.suggestion_job_id??null,
  edit.job_evidence===undefined?null:templateAdviceExcerpt(edit.job_evidence)]);
 const bytes=await crypto.subtle.digest('SHA-256',new TextEncoder().encode(JSON.stringify([
  'waypoint-template-edit-v1',request.id,request.job_id||null,true,ordered
 ])));
 return Array.from(new Uint8Array(bytes),value=>value.toString(16).padStart(2,'0')).join('');
}
/** Reserves the exact reviewed queue before the first POST.
 * @param {object} request Frozen reviewed document, job and changes.
 * @returns {Promise<object>} Compact original task/digest reference.
 */
async function reserveTemplateEdit(request){
 if(pendingTemplateEdit()||templateEditFollowing||templateEditAdmission||templateEditRecovering)
  throw new Error('Resume the original pending template edit first');
 templateEditAdmission=true;
 try{
  const digest=await templateEditDigest(request);
  if(pendingTemplateEdit())throw new Error('Resume the original pending template edit first');
  const receipt={task:'template-edit-'+newDraftRequestId(),digest,document:request.id,job:request.job_id||null};
  storeTemplateEdit(templateEditKey,receipt);return receipt;
 }finally{templateEditAdmission=false;updateTemplateEditControl();}
}
/** @param {Error} error Admission error. @returns {boolean} Whether a client refusal establishes that no edit was admitted. */
function templateEditAdmissionRefused(error){
 return error.httpStatus>=400&&error.httpStatus<500&&error.httpStatus!==408;
}
/** @param {object} receipt Original edit. @param {object} request Frozen reviewed queue. @returns {Promise<void>} Validates the original start reply. */
async function admitTemplateEdit(receipt,request){
 templateEditAdmission=true;updateTemplateEditControl();
 try{
  const result=await api('/api/documents/edit-template-start',{...request,request_id:receipt.task.slice('template-edit-'.length),request_digest:receipt.digest});
  checkTemplateEditScope(receipt,result);
 }finally{templateEditAdmission=false;updateTemplateEditControl();}
}
/** @param {object} receipt Original edit. @param {object} result Scoped reply. @returns {void} Refuses a different reviewed queue or job. */
function checkTemplateEditScope(receipt,result){
 if(receipt.digest!==undefined&&(result?.task_id!==receipt.task||result.request_digest!==receipt.digest
  ||result.document_id!==receipt.document||result.job_id!==receipt.job))throw new Error('Template edit reply did not match the original reviewed queue');
}
/** @param {object} receipt Original edit. @param {object} result Status reply. @returns {void} Checks saved-file and archive receipt shape. */
function validateTemplateEditResult(receipt,result){
 checkTemplateEditScope(receipt,result);
 if(!['running','complete','failed'].includes(result?.status))throw new Error('Template edit status is incomplete');
 if(receipt.digest===undefined||result.status!=='complete')return;
 const fileId=value=>typeof value==='string'&&/^[0-9a-f]{32}$/.test(value);
 if(!fileId(result.pdf_id)||typeof result.pdf_name!=='string'||!result.pdf_name.toLowerCase().endsWith('.pdf')
  ||result.pdf_id===receipt.document||((result.docx_id!==null||result.docx_name!==null)&&(!fileId(result.docx_id)
   ||typeof result.docx_name!=='string'||!result.docx_name.toLowerCase().endsWith('.docx')||result.docx_id===receipt.document||result.docx_id===result.pdf_id))
  ||(receipt.job===null?result.record_saved!==null:typeof result.record_saved!=='boolean')
  ||result.record_retryable!==undefined&&(result.record_retryable!==true||result.record_saved!==false)
  ||!['matches','differs','unavailable','not_checked'].includes(result.text_check?.status))throw new Error('Template edit saved-file receipt is incomplete');
}
function updateTemplateEditControl(message){
 const pending=pendingTemplateEdit(),button=document.querySelector('#resume-template-edit');
 button.hidden=!pending;button.disabled=templateEditFollowing||templateEditRecovering||templateEditAdmission;
 const status=document.querySelector('#template-edit-status');status.textContent=message??(pending?'An original reviewed template edit is available to resume.':'');status.hidden=!status.textContent;
}

/** Updates the Documents job-record retry control for the exact saved receipt. */
function updateTemplateArchiveControl(message){
 const pending=pendingTemplateArchive();
 document.querySelector('#resume-template-archive').hidden=!pending;
 document.querySelector('#template-archive-status').textContent=message??(pending?'Edited files are saved. The job record still needs to be saved.':'');
}
/** @param {object|string|null} value Exact archive reference, or null. @param {string} [message] Status announcement. @returns {void} Updates the saved retry pointer. */
function setTemplateArchiveReference(value,message){
 const receipt=value===null?null:templateEditReference(value);
 if(value!==null&&!receipt)throw new Error('Invalid template archive reference');
 storeTemplateEdit(templateArchiveKey,receipt);updateTemplateArchiveControl(message);
}
/** @param {object} receipt Original archive reference. @param {string} message Result announcement.
 * @returns {Promise<void>} Offers the next pending record without replacing a newer pointer.
 */
async function advanceTemplateArchive(receipt,message){
 let next;
 try{next=templateEditDiscovery(await api('/api/documents/edit-template-pending',{}),true);}
 catch(_){
  if(sameTemplateEdit(receipt,pendingTemplateArchive()))updateTemplateArchiveControl(`${message} Pending records could not be checked. Try again.`);
  return;
 }
 if(!sameTemplateEdit(receipt,pendingTemplateArchive()))return;
 if(sameTemplateEdit(next,receipt)){updateTemplateArchiveControl(`${message} Retry to confirm its saved status.`);return;}
 setTemplateArchiveReference(next,next?`${message} Another template job record still needs to be saved.`:message);
}
function templateArchiveOutcome(result){
 return result.record_saved===true?'Job record saved for the edited template.':`Edited files are saved. ${result.record_error||'The job record could not be completed.'}`;
}
/** Collects the exact reviewed edit, retaining a separately retryable job record.
 * @param {object|string} value Original stable or legacy receipt.
 * @returns {Promise<object|null>} Checked terminal result, or null while deferred/running.
 */
async function followTemplateEdit(value){
 const receipt=templateEditReference(value);
 if(!receipt||!sameTemplateEdit(receipt,pendingTemplateEdit())||templateEditFollowing||templateEditAdmission)return null;
 templateEditFollowing=true;updateTemplateEditControl('Preparing the original edited files…');
 let message;
 try{
  const deadline=performance.now()+240000;
  for(let reads=0;reads<240&&performance.now()<deadline;reads++){
   if(!sameTemplateEdit(receipt,pendingTemplateEdit()))return null;
   await new Promise(resolve=>setTimeout(resolve,1000));
   if(!sameTemplateEdit(receipt,pendingTemplateEdit()))return null;
   const result=await api('/api/documents/edit-template-status',templateEditScope(receipt));
   if(!sameTemplateEdit(receipt,pendingTemplateEdit()))return null;
   validateTemplateEditResult(receipt,result);
   if(result.status==='running')continue;
   clearTemplateEdit(receipt);
   if(result.status!=='complete'){
    const error=new Error(result.error||'Template edit failed');error.terminal=true;throw error;
   }
   const archive=pendingTemplateArchive();
   if(result.record_retryable===true){
    if(!archive||sameTemplateEdit(archive,receipt))setTemplateArchiveReference(receipt);
   }else if(sameTemplateEdit(archive,receipt))void advanceTemplateArchive(receipt,templateArchiveOutcome(result));
   return result;
  }
  message='The original edit is still running. Use Resume pending template edit.';
  return null;
 }finally{templateEditFollowing=false;updateTemplateEditControl(message);}
}
/** Retries the exact retained job record from Documents without editing files again. */
async function retryTemplateArchive(){
 const receipt=pendingTemplateArchive();if(!receipt)return;
 const button=document.querySelector('#resume-template-archive'),restoreFocus=document.activeElement===button;
 button.disabled=true;
 try{
  const result=await api('/api/documents/edit-template-status',templateEditScope(receipt));
  if(!sameTemplateEdit(receipt,pendingTemplateArchive()))return;
  validateTemplateEditResult(receipt,result);
  if(result.status!=='complete')throw new Error('The saved template edit is incomplete');
  if(result.record_retryable===true){updateTemplateArchiveControl('Edited files are saved. Restore access to the application archive and try again.');return;}
  await advanceTemplateArchive(receipt,templateArchiveOutcome(result));
 }catch(error){
  if(!sameTemplateEdit(receipt,pendingTemplateArchive()))return;
  if(error.httpStatus===400&&error.message==='Template edit not found')await advanceTemplateArchive(receipt,'This retry is no longer available. The edited files are still saved.');
  else updateTemplateArchiveControl('Could not check the original job record. Try again.');
 }finally{
  button.disabled=false;
  if(restoreFocus&&!button.hidden&&document.activeElement===document.body)button.focus({preventScroll:true});
 }
}
function templateTextCheck(result){if(!result.docx_name)return '';const status=result.text_check?.status,notice=result.text_check?.accepted_revision_view===true?' The PDF uses a temporary accepted view of removed revisions; the saved DOCX keeps its revision history.':'',coverage=pdfExtractionCoverageNotice(result.text_check?.pdf_coverage),setup=result.text_check?.reason_code==='missing_pdf_tools'?' Set up PDF tools in Settings > Local tools and setup, or check the configured Python override, then export again to check its text.':'';return (status==='matches'?'Selectable PDF text matches extracted DOCX text after whitespace normalization. This does not verify layout or all content.':status==='differs'?'Selectable PDF text differs from extracted DOCX text; inspect both documents carefully.':'Selectable PDF text could not be compared with the DOCX; inspect both documents carefully.')+(coverage?` ${coverage}`:'')+notice+setup;}
/**
 * Collects an exact advisory template task with bounded foreground retries.
 * @param {object} receipt Original task, digest, document, job and kind.
 * @param {Function} owns Whether the originating view still owns this response.
 * @param {string} [expectedBefore] Original passage when still in memory.
 * @param {boolean} [expectedEvidence] Whether the reviewed plan supplied a job excerpt.
 * @returns {Promise<object>} Validated terminal advice; uncertain work retains its receipt.
 */
async function followTemplateSuggestion(receipt,owns=()=>true,expectedBefore,expectedEvidence=false){
 const route=receipt.kind==='plan'?'/api/documents/template-plan-status':'/api/documents/template-suggest-status';
 const current=()=>owns()&&sameTemplateAdvice(receipt,currentTemplateAdvice());
 let failures=0;const deadline=performance.now()+240000;
 for(let attempts=0;attempts<240;attempts++){
  const remaining=deadline-performance.now();if(remaining<=0)break;
  if(!current())throw new Error('The template review changed; recover the original advice when you reopen it');
  await new Promise(resolve=>setTimeout(resolve,Math.min(1000,remaining)));
  if(!current())throw new Error('The template review changed; recover the original advice when you reopen it');
  if(performance.now()>=deadline)break;
  let result;
  try{result=await api(route,{task_id:receipt.task,request_digest:receipt.digest});failures=0;}
  catch(error){
   if(!current())throw new Error('The template review changed; recover the original advice when you reopen it');
   if(error.httpStatus===400&&['Template suggestion not found','Template plan not found; start again','Template plan expired; start again'].includes(error.message)){clearTemplateAdvice(receipt);throw error;}
   if(++failures>=3)throw error;
   continue;
  }
  if(!current())throw new Error('The template review changed; recover the original advice when you reopen it');
  validateTemplateAdviceResult(receipt,result,expectedBefore,expectedEvidence||receipt.planned===true);
  if(result.status!=='running'){clearTemplateAdvice(receipt);return result;}
 }
 throw new Error('Template advice is still running; resume the original request');
}

const templateAdviceKey='waypoint-template-advice';
let templateAdviceRuntime=null;

/** @param {object} value Original small advisory receipt. @returns {object|null} Normalized valid receipt. */
function templateAdviceReference(value){
 if(!value||!['plan','suggestion'].includes(value.kind)||!['single','batch'].includes(value.owner)
  ||typeof value.document!=='string'||!value.document||typeof value.job!=='string'||!value.job||!/^[0-9a-f]{64}$/.test(value.digest||''))return null;
 const prefix=value.kind==='plan'?'template-plan-b-':'template-suggest-b-';
 if(typeof value.task!=='string'||!value.task.startsWith(prefix)||!(/^[0-9a-f]{32}$/.test(value.task.slice(prefix.length))))return null;
 return {task:value.task,digest:value.digest,document:value.document,job:value.job,kind:value.kind,owner:value.owner,planned:value.planned===true};
}

/** @returns {object|null} Original advisory receipt, without document or passage content. */
function currentTemplateAdvice(){
 try{return templateAdviceReference(JSON.parse(sessionStorage.getItem(templateAdviceKey)||'null'))||templateAdviceRuntime;}
 catch(_){return templateAdviceRuntime;}
}

/** @param {object} a Original receipt. @param {object} b Current receipt. @returns {boolean} Exact task and scope match. */
function sameTemplateAdvice(a,b){
 return Boolean(a&&b&&a.task===b.task&&a.digest===b.digest&&a.document===b.document&&a.job===b.job&&a.kind===b.kind&&a.owner===b.owner&&Boolean(a.planned)===Boolean(b.planned));
}

/** @param {object} receipt Original request. @returns {void} Retains its reference before admission. */
function rememberTemplateAdvice(receipt){
 templateAdviceRuntime=receipt;try{sessionStorage.setItem(templateAdviceKey,JSON.stringify(receipt));}catch(_){}
}

/** @param {object} receipt Original request. @returns {void} Retires only the matching reference. */
function clearTemplateAdvice(receipt){
 if(sameTemplateAdvice(templateAdviceRuntime,receipt))templateAdviceRuntime=null;
 try{if(sameTemplateAdvice(templateAdviceReference(JSON.parse(sessionStorage.getItem(templateAdviceKey)||'null')),receipt))sessionStorage.removeItem(templateAdviceKey);}catch(_){}
}

/** @param {object} evidence Bound job excerpt. @returns {Array} Canonical verified-excerpt fields. */
function templateAdviceExcerpt(evidence){
 if(!evidence||typeof evidence.excerpt?.text!=='string'||!evidence.excerpt.text||!Number.isSafeInteger(evidence.excerpt.start_byte)||evidence.excerpt.start_byte<0
  ||!['listing_sha256','request_sha256','binding_sha256'].every((key,index)=>/^[0-9a-f]{64}$/.test((index===0?evidence.excerpt[key]:evidence[key])||'')))throw new Error('The verified job excerpt is incomplete');
 return [evidence.excerpt.text,evidence.excerpt.start_byte,evidence.excerpt.listing_sha256,evidence.request_sha256,evidence.binding_sha256];
}
/** @param {string} kind Plan or passage suggestion. @param {object} request Original reviewed input. @returns {Promise<string>} Original admission digest. */
async function templateAdviceDigest(kind,request){
 const excerpt=request.plan_evidence===undefined?null:templateAdviceExcerpt(request.plan_evidence);
 const bytes=await crypto.subtle.digest('SHA-256',new TextEncoder().encode(JSON.stringify([
  'waypoint-template-advice-v1',kind,request.id,request.job_id,kind==='plan'?null:request.before,excerpt
 ])));
 return Array.from(new Uint8Array(bytes),value=>value.toString(16).padStart(2,'0')).join('');
}

/** @param {object} receipt Original request. @param {object} result Status reply. @param {string} [expectedBefore] Original passage. @returns {void} Rejects incomplete or mismatched advice. */
function validateTemplateAdviceResult(receipt,result,expectedBefore,expectedEvidence){
 if(result?.task_id!==receipt.task||result.request_digest!==receipt.digest)throw new Error('Template advice reply did not match the original request');
 if(!['running','complete','failed'].includes(result.status))throw new Error('Template advice status is incomplete');
 if(result.status!=='complete')return;
 if(result.document_id!==receipt.document||result.job_id!==receipt.job||!/^[0-9a-f]{64}$/.test(result.digest||''))throw new Error('Template advice context is unavailable');
 if(receipt.kind==='plan'){
  const plan=result.plan,coverage=plan?.coverage;
  if(!Array.isArray(plan?.passages)||plan.passages.length>5||!coverage||!['nonempty_lines','unique_lines','presented','repeated','unsupported','omitted'].every(key=>Number.isSafeInteger(coverage[key])&&coverage[key]>=0)
   ||plan.passages.some(item=>typeof item.before!=='string'||!item.before||typeof item.reason!=='string'||typeof item.job_evidence?.excerpt?.text!=='string'))throw new Error('Template plan context is incomplete');
  for(const item of plan.passages)templateAdviceExcerpt(item.job_evidence);
 }else if(typeof result.before!=='string'||!result.before||(expectedBefore!==undefined&&result.before!==expectedBefore)||typeof result.suggestion?.text!=='string'||!Array.isArray(result.suggestion.sources)){
  throw new Error('Template suggestion context is incomplete');
 }else if(expectedEvidence||result.suggestion.job_evidence){
  templateAdviceExcerpt(result.suggestion.job_evidence);
 }
}

/** @param {string} kind Plan or passage suggestion. @param {object} request Original request. @param {string} owner Single or batch view. @param {Function} owns Current view predicate. @returns {Promise<object>} Exact terminal advice. */
async function admitTemplateAdvice(kind,request,owner,owns){
 const digest=await templateAdviceDigest(kind,request);
 if(!owns())throw new Error('The template review changed; reopen it');
 const previous=currentTemplateAdvice();
 if(previous){
  if(previous.kind!==kind||previous.owner!==owner||previous.document!==request.id||previous.job!==request.job_id||previous.digest!==digest)throw new Error('Recover the original template advice before starting another request');
  return followTemplateSuggestion(previous,owns,request.before,request.plan_evidence!==undefined);
 }
 const requestId=newDraftRequestId(),receipt={task:(kind==='plan'?'template-plan-':'template-suggest-')+requestId,digest,document:request.id,job:request.job_id,kind,owner,planned:request.plan_evidence!==undefined};
 rememberTemplateAdvice(receipt);
 try{await api(kind==='plan'?'/api/documents/template-plan-start':'/api/documents/template-suggest-start',{...request,request_id:requestId,request_digest:digest});}
 catch(error){
  if(error.httpStatus>=400&&error.httpStatus<500&&error.httpStatus!==408){clearTemplateAdvice(receipt);throw error;}
 }
 return followTemplateSuggestion(receipt,owns,request.before,request.plan_evidence!==undefined);
}

function showTemplateSuggestionReview(container,suggestion,original){if(suggestion.cosmetic_retry==='revised')container.append(element('p','A second drafting attempt produced this alternative; review its wording and evidence.','review-label'));else if(['failed','needs_review','unchanged'].includes(suggestion.cosmetic_retry))container.append(element('p','A second drafting attempt did not produce an accepted alternative; the first suggestion is shown.','review-label'));if(suggestion.text===original)container.append(element('p','The model returned the original passage unchanged. You can edit it manually or try different writing instructions.','review-label'));else if(typeof suggestion.text==='string'&&typeof original==='string'&&suggestion.text.replaceAll('’',"'").replace(/\s+/gu,' ').trim()===original.replaceAll('’',"'").replace(/\s+/gu,' ').trim())container.append(element('p','Only spacing or apostrophe style changed. Review the passage or try different writing instructions.','review-label'));if(suggestion.first_person_opening_changed)container.append(element('p','The suggestion changed whether the passage begins with “I” or “we”. Check its voice and tense; this change may be intentional.','review-label'));if(suggestion.additional_sources_cited){container.append(element('p','The initial or final draft cites qualifications beyond the selected passage. Check whether the suggestion adds information you intended to include.','review-label'));if(Array.isArray(suggestion.initial_draft_sources))for(const source of suggestion.initial_draft_sources)container.append(element('p',`Initial draft source: ${source}`,'footnote'));}container.append(element('p','A supported claim may rely on the selected template passage, which has not been independently verified. Check the original evidence.','footnote'));showAnswerEvidence(container,suggestion);}
function templateSuggestionDetails(container,suggestion,original){const check=suggestion.evidence_check,critical=check?.status!=='completed'||check.claims?.some(claim=>claim.status==='unsupported'),uncertain=check?.claims?.some(claim=>claim.status!=='supported');const details=element('details','','template-review-details');details.open=Boolean(critical);details.append(element('summary',critical?'Sources and checks — unresolved issues':uncertain?'Sources and checks — source claims need review':'Sources and checks'));for(const source of suggestion.sources||[])details.append(element('p',`Source: ${source}`,'footnote'));showTemplateSuggestionReview(details,suggestion,original);container.append(details);}
/**
 * Builds a single-passage advisory controller bound to its document review.
 * @param {object} input Extracted text, original/replacement editors, job and view identity.
 * @returns {object} Controls and the currently reviewed suggestion binding.
 */
function templateReplacementControl({text,before,after,documentResult,jobSelect,isVisible=()=>true}){
 const suggestReplacement=element('button','Suggest replacement with local AI'),resumeReplacement=element('button','Resume replacement suggestion'),suggestion=element('div','','template-suggestion');
 suggestReplacement.type=resumeReplacement.type='button';let suggestionBinding=null;
 const replacementVisible=()=>isVisible()&&suggestion.isConnected!==false;
 const matchingReplacement=receipt=>receipt?.owner==='single'&&receipt.document===documentResult.id;
 const refreshReplacement=()=>{resumeReplacement.hidden=!matchingReplacement(currentTemplateAdvice());};
 async function runReplacement(){
  const prior=currentTemplateAdvice(),selected=before.value,jobId=jobSelect.value,afterBaseline=after.value;
  if(prior&&(!matchingReplacement(prior)||prior.job!==jobId)){notify('Recover the original template advice in its document and job before starting another request');refreshReplacement();return;}
  if(!jobId||(!prior&&!selected)){notify('Choose a passage and a job');return;}
  suggestReplacement.disabled=resumeReplacement.disabled=true;
  suggestion.replaceChildren(element('p',prior?'Recovering the original suggestion…':'Drafting locally…'));
  const owns=()=>replacementVisible()&&before.value===selected&&jobSelect.value===jobId;
  try{
   const result=prior?await followTemplateSuggestion(prior,owns,selected||undefined):await admitTemplateAdvice('suggestion',{id:documentResult.id,job_id:jobId,before:selected},'single',owns);
   if(!owns())return;
   if(result.status!=='complete')throw new Error(result.error||'Suggestion failed');
   const original=result.before,proposed=result.suggestion;
   if(text.value.split(original).length!==2)throw new Error('The original passage changed; inspect the recovered suggestion again');
   if(!selected)before.value=original;
   suggestion.replaceChildren(element('p',proposed.text),element('p','Review every claim; citations do not establish factual accuracy.','footnote'));
   templateSuggestionDetails(suggestion,proposed,original);
   const apply=element('button','Use suggested replacement');apply.type='button';
   apply.addEventListener('click',()=>{
    if(!replacementVisible()||before.value!==original||jobSelect.value!==jobId||after.value!==afterBaseline){notify('Passage, job or replacement changed; your edits were kept. Request another suggestion');return;}
    after.value=proposed.text;suggestionBinding={before:original,job:jobId,digest:result.digest};after.focus();
   });
   suggestion.append(apply);
  }catch(error){if(replacementVisible())suggestion.replaceChildren(element('p',error.message,'review-label'));}
  finally{suggestReplacement.disabled=resumeReplacement.disabled=false;refreshReplacement();}
 }
 suggestReplacement.addEventListener('click',runReplacement);resumeReplacement.addEventListener('click',runReplacement);jobSelect.addEventListener('change',refreshReplacement);refreshReplacement();
 return {button:suggestReplacement,resume:resumeReplacement,panel:suggestion,get binding(){return suggestionBinding;},clearBinding(){suggestionBinding=null;}};
}

/**
 * Builds the ordered advisory template batch and its exact recovery control.
 * @param {object} input Document, job, reviewed edit queue and view controls.
 * @returns {HTMLElement} Batch controls; no document is modified.
 */
function batchTemplateSuggestions({text, documentResult, jobSelect, changes, renderQueue, isBusy, setBusy, isVisible=()=>true}) {
 const section=element('section','','template-batch-suggestions');
 const button=element('button','Suggest selected lines with local AI');button.type='button';
 const status=element('p','Choose a job and let the local model propose passages, or select up to five complete, unique lines yourself. Review and add each suggestion individually.','footnote');status.setAttribute('role','status');
 const automatic=element('button','Suggest template changes'),resume=element('button','Resume template advice');automatic.type=resume.type='button';
 const actions=element('div','','template-batch-actions');actions.append(automatic,button,resume);
 const results=element('div');section.append(actions,status,results);
 let batch=null;
 const visible=()=>isVisible()&&section.isConnected!==false;
 const queueIdentity=()=>JSON.stringify(changes.map(change=>[change.before,change.after]));
 const matching=receipt=>receipt?.owner==='batch'&&receipt.document===documentResult.id;
 function refreshResume(){resume.hidden=!matching(currentTemplateAdvice());}
 function validLines(lines){
  const bytes=new TextEncoder();
  return lines.length<=5&&lines.length+changes.length<=5&&!lines.some((line,index)=>bytes.encode(line).length>1000||/[\x00-\x1f\x7f]/.test(line)
   ||text.value.split(line).length!==2||lines.some((other,i)=>i!==index&&(other.includes(line)||line.includes(other)))
   ||changes.some(change=>change.before.includes(line)||line.includes(change.before)));
 }
 /** @param {object} planned Verified plan reply. @param {object} state Original batch. @returns {void} Retains and presents selected passages. */
 function showPlan(planned,state){
  const coverage=planned.plan.coverage,proposed=planned.plan.passages;
  results.append(element('p',`${coverage.presented} of ${coverage.unique_lines} unique passages considered. ${coverage.repeated} repeated and ${coverage.unsupported} unsupported passages were excluded.`,'footnote'));
  if(Number.isSafeInteger(coverage.listing_windows)&&coverage.listing_windows_completed<coverage.listing_windows)results.append(element('p',`${coverage.listing_windows_completed} of ${coverage.listing_windows} job excerpts were fully compared before planning stopped. ${coverage.omitted} eligible passages were never reached.`,'review-label'));
  state.planEvidence=new Map(proposed.map(item=>[item.before,item.job_evidence]));
  state.lines=proposed.slice(0,Math.max(0,5-changes.length)).map(item=>item.before);
  if(proposed.length>state.lines.length)results.append(element('p',`${proposed.length-state.lines.length} proposed passages exceed the remaining queue slots and were not drafted.`,'review-label'));
  if(planned.plan.rejected?.length)results.append(element('p',`${planned.plan.rejected.length} selected passages could not be prepared. Inspect them manually.`,'review-label'));
  if(coverage.unverified_job_quotes>0)results.append(element('p',`${coverage.unverified_job_quotes} nominations lacked a verified excerpt from the job ad.`,'review-label'));
  for(const item of proposed.slice(0,state.lines.length))results.append(element('p',`Selected: ${item.before} — ${item.reason}`,'footnote'));
 }
 /** @param {object} result Verified suggestion. @param {object} state Original document and job. @returns {void} Adds a review-only suggestion card. */
 function showPassage(result,state){
  const before=result.before,job=state.job,jobEvidence=result.suggestion.job_evidence;
  if((state.planEvidence||jobEvidence)&&(typeof jobEvidence?.excerpt?.text!=='string'||!/^[0-9a-f]{64}$/.test(jobEvidence.binding_sha256||'')))throw new Error('The verified job excerpt is unavailable');
  if(text.value.split(before).length!==2)throw new Error('The original passage changed; inspect the recovered suggestion again');
  const card=element('article','','template-batch-item');card.append(element('p',`Original: ${before}`),element('p',`Suggestion: ${result.suggestion.text}`));
  if(jobEvidence)card.append(element('p','From the job ad','review-label'),element('p',jobEvidence.excerpt.text,'footnote'));
  templateSuggestionDetails(card,result.suggestion,before);
  const add=element('button','Add reviewed suggestion');add.type='button';add.disabled=true;
  add.addEventListener('click',()=>{
   if(!visible()||isBusy()||jobSelect.value!==job||text.value!==state.text||changes.length>=5||changes.some(change=>change.before.includes(before)||before.includes(change.before))){notify('The job or queue changed; review the selection again');return;}
   changes.push({before,after:result.suggestion.text,suggestion_digest:jobEvidence?.binding_sha256??result.digest,suggestion_job_id:job,...(jobEvidence?{job_evidence:jobEvidence}:{})});add.disabled=true;add.textContent='Added to queue';renderQueue();
  });
  card.append(add);results.append(card);state.completed++;
 }
 /** @param {boolean} planAutomatically Whether to plan from the document. @returns {Promise<void>} Advances or resumes the original batch only. */
 async function run(planAutomatically){
  if(isBusy()){notify('Finish the current document operation first');return;}
  const prior=currentTemplateAdvice(),job=jobSelect.value;
  if(prior&&(!matching(prior)||prior.job!==job)){notify('Recover the original template advice in its document and job before starting another request');refreshResume();return;}
  if(!prior){
   const selection=text.value.slice(text.selectionStart,text.selectionEnd),lines=selection.split(/\r?\n/).map(line=>line.trim()).filter(Boolean);
   if(!job||changes.length>=5||(!planAutomatically&&(!lines.length||lines.length>5||lines.length+changes.length>5))){notify('Choose a job and select up to five lines within the available queue slots');return;}
   results.replaceChildren();batch={job,text:text.value,queue:queueIdentity(),lines,planEvidence:null,stage:planAutomatically?'plan':'suggestion',index:0,completed:0,recoveredOnly:false};
  }else if(!batch||batch.job!==job||batch.stage!==prior.kind){
   results.replaceChildren();batch={job,text:text.value,queue:queueIdentity(),lines:[],planEvidence:null,stage:prior.kind,index:0,completed:0,recoveredOnly:prior.kind==='suggestion'};
  }
  const state=batch,owns=()=>visible()&&jobSelect.value===state.job&&text.value===state.text;
  const queueChanged=()=>queueIdentity()!==state.queue;
  setBusy(true);button.disabled=automatic.disabled=resume.disabled=true;
  try{
   if(state.stage==='plan'){
    status.textContent='Finding useful passages to tailor locally…';
    const request={id:documentResult.id,job_id:job};
    const planned=await admitTemplateAdvice('plan',request,'batch',owns);
    if(planned.status!=='complete')throw new Error(planned.error||'Template planning failed');
    showPlan(planned,state);state.stage='suggestion';
    if(!state.lines.length){status.textContent='No passages were selected for rewriting. Inspect the original document; this does not establish that it needs no changes.';batch=null;return;}
    if(queueChanged())throw new Error('The reviewed queue changed while planning; inspect the proposed passages before starting another request');
   }
   if(state.recoveredOnly){
    status.textContent='Recovering the original passage suggestion…';
    const result=await followTemplateSuggestion(prior,owns);
    if(result.status!=='complete')throw new Error(result.error||'Suggestion failed');
    state.lines=[result.before];showPassage(result,state);state.index=1;
    status.textContent='Recovered one original suggestion. Review it; no additional passage was started.';
    batch=null;return;
   }
   // A pending passage must be collected before deciding whether the changed
   // queue permits the next passage. Never start new work on changed inputs.
   if(!prior&&!validLines(state.lines)){notify('Each selected line must be unique, non-overlapping, and within the size limit');throw new Error('Choose unique, non-overlapping passages within the size limit');}
   for(;state.index<state.lines.length;state.index++){
    const before=state.lines[state.index],pending=currentTemplateAdvice();
    if(!pending&&(queueChanged()||!validLines(state.lines.slice(state.index))))throw new Error('The reviewed queue changed; inspect the remaining passages again');
    status.textContent=`Drafting passage ${state.index+1} of ${state.lines.length} locally…`;
    const request={id:documentResult.id,job_id:job,before};
    if(state.planEvidence)request.plan_evidence=state.planEvidence.get(before);
    const result=await admitTemplateAdvice('suggestion',request,'batch',owns);
    if(result.status!=='complete')throw new Error(result.error||'Suggestion failed');
    showPassage(result,state);
    if(queueChanged()){status.textContent='Recovered the original suggestion; the reviewed queue changed, so no additional passage was started.';batch=null;return;}
   }
   status.textContent=`${state.completed} suggestions ready. Review each claim and add only the changes you want.`;batch=null;
  }catch(error){
   status.textContent=`Stopped after ${state.completed} of ${state.lines.length} passages: ${error.message}. Existing suggestions remain available for review.`;
   if(!matching(currentTemplateAdvice()))batch=null;
  }finally{
   setBusy(false);button.disabled=automatic.disabled=resume.disabled=false;refreshResume();
   for(const add of results.querySelectorAll('button'))if(add.textContent==='Add reviewed suggestion')add.disabled=false;
  }
 }
 button.addEventListener('click',()=>run(false));automatic.addEventListener('click',()=>run(true));
 resume.addEventListener('click',()=>run(false));jobSelect.addEventListener?.('change',refreshResume);refreshResume();
 return section;
}

function documentExtractionCoverageNotice(coverage){if(coverage?.kind==='docx'){const f=coverage.footnote_references,e=coverage.endnote_references,u=coverage.unresolved_note_references,h=coverage.header_footer_parts,messages=[];if(!Number.isSafeInteger(f)||f<0||!Number.isSafeInteger(e)||e<0||!Number.isSafeInteger(u)||u<0||u>f+e)messages.push('DOCX note coverage is unavailable. Review the original document.');else if(f+e>0)messages.push(`DOCX contains ${f} footnote and ${e} endnote reference(s). ${u?`${u} note reference(s) could not be resolved. `:''}Resolved note text is appended once after the main text; verify reading order and review the original document.`);if(!Number.isSafeInteger(h)||h<0||typeof coverage.header_footer_usage_verified!=='boolean')messages.push('DOCX header and footer extraction coverage is unavailable; review the original document.');else if(h>0&&!coverage.header_footer_usage_verified)messages.push(`Text was extracted from ${h} header or footer part(s), which may include unused template content. Check each excerpt against the visible document before accepting it.`);return messages.length?messages.join(' '):null;}return pdfExtractionCoverageNotice(coverage);}
function pdfExtractionCoverageNotice(coverage) {
 if (!coverage || !Array.isArray(coverage.pages_without_selectable_text)) return null;
 const blank = Array.isArray(coverage.structurally_blank_pages) ? coverage.structurally_blank_pages : [];
 const formPages = Array.isArray(coverage.pages_with_form_fields) ? coverage.pages_with_form_fields : [];
 const unknown = coverage.pages_without_selectable_text.filter(page => !blank.includes(page) && !formPages.includes(page));
 const messages = [];
 if (unknown.length) {
  messages.push(`No selectable text was found on PDF ${unknown.length === 1 ? 'page' : 'pages'} ${unknown.join(', ')} of ${coverage.pages}. These pages may be blank or scanned. Inspect them and use OCR or a text-based copy if needed.`);
 }
 if (blank.length) {
  messages.push(`PDF ${blank.length === 1 ? 'page' : 'pages'} ${blank.join(', ')} ${blank.length === 1 ? 'has' : 'have'} no page content or annotations and ${blank.length === 1 ? 'appears' : 'appear'} blank.`);
 }
 const mixed = coverage.pages_with_images_and_text;
 if (Array.isArray(mixed) && mixed.length) {
  messages.push(`PDF ${mixed.length === 1 ? 'page' : 'pages'} ${mixed.join(', ')} also ${mixed.length === 1 ? 'contains' : 'contain'} images. These may contain text missing from the extraction. Inspect the original page.`);
 }
 const unchecked = coverage.pages_with_unknown_image_inventory;
 if (Array.isArray(unchecked) && unchecked.length) {
  messages.push(`Image content could not be checked on PDF ${unchecked.length === 1 ? 'page' : 'pages'} ${unchecked.join(', ')}. Inspect the original.`);
 }
 if (formPages.length) {
  messages.push(`PDF ${formPages.length === 1 ? 'page' : 'pages'} ${formPages.join(', ')} ${formPages.length === 1 ? 'contains' : 'contain'} form fields. Review the rendered PDF for values missing from the text extraction.`);
 }
 const annotations = coverage.pages_with_display_annotations;
 if (Array.isArray(annotations) && annotations.length) {
  messages.push(`PDF ${annotations.length === 1 ? 'page' : 'pages'} ${annotations.join(', ')} ${annotations.length === 1 ? 'has' : 'have'} annotations that may appear on screen. Compare the rendered PDF with the extracted text for annotation wording and markings.`);
 }
 const annotationUnknown = coverage.pages_with_unknown_annotation_inventory;
 if (Array.isArray(annotationUnknown) && annotationUnknown.length) {
  messages.push(`Some annotations or form fields could not be checked on PDF ${annotationUnknown.length === 1 ? 'page' : 'pages'} ${annotationUnknown.join(', ')}. Review the rendered PDF.`);
 }
 return messages.length ? messages.join(' ') : null;
}
function bindDocumentReview(id) {
  let changed = false;
  for (const selector of ['#document-preview', '#pdf-preview', '#document-job-check', '#document-review-task']) {
    const panel = document.querySelector(selector);
    if (panel.dataset.documentId !== id) {
      panel.replaceChildren();
      panel.dataset.documentId = id;
      changed = true;
    }
  }
  if (changed) documentJobCheckGeneration++;
}
function showDocument(documentResult,reveal=true){const generation=beginDocumentReview();bindDocumentReview(documentResult.id);if(reveal)setWorkspaceView('documents');const panel=document.querySelector('#document-preview');panel.replaceChildren(element('h3',`Extracted text: ${documentResult.name}`),element('p','Review this text. Select a qualification, then copy it to the qualification editor; nothing is saved until you add it.'));const coverageNotice=documentExtractionCoverageNotice(documentResult.coverage);if(coverageNotice)panel.append(element('p',coverageNotice,'review-label'));if(documentResult.coverage?.text_mode==='layout')panel.append(element('p','Layout-preserving extraction: compare with the PDF and normal reading order. This alternative can omit or rearrange text.','review-label'));if(/\.pdf$/i.test(documentResult.name)){const compare=element('button','Compare with PDF','document-compare');compare.type='button';compare.addEventListener('click',()=>previewPdf(documentResult));panel.append(compare);}const text=document.createElement('textarea');text.value=documentResult.text;text.readOnly=true;text.rows=10;if(documentResult.coverage?.text_mode==='layout'){text.className='document-layout-text';text.wrap='off';}text.setAttribute('aria-label','Extracted document text');const use=element('button','Use selection as qualification');use.type='button';use.addEventListener('click',()=>{const selected=text.value.slice(text.selectionStart,text.selectionEnd).trim();if(!selected){notify('Select text from the document first');return;}if(selected.length>4000){notify('Selection exceeds the qualification limit');return;}document.querySelector('#fact-form input').value=selected;setWorkspaceView('profile');document.querySelector('#fact-form input').focus();notify('Review and add the qualification');});panel.append(text,use);if(/\.(docx|pdf)$/i.test(documentResult.name)){const isPdf=/\.pdf$/i.test(documentResult.name),editor=element('section','','template-edit'),heading=element('h4',isPdf?'Edit the PDF template':'Edit the DOCX template'),help=element('p',isPdf?'Select a unique single-line passage within one PDF text object and enter a replacement. The original remains unchanged. Some fonts, layouts, signed files and forms need manual editing. Preview every page of the saved PDF.':'Select a unique single-line passage from the body, header, or footer above, enter its replacement, and review both the saved DOCX and PDF. Stored header and footer variants may not appear on every page. Replacement uses the first affected run’s formatting. Layout may change.','footnote'),before=document.createElement('input'),after=document.createElement('textarea'),pick=element('button','Use selected passage'),save=element('button',isPdf?'Save queued PDF changes':'Save queued DOCX and PDF changes');before.setAttribute('aria-label','Original passage');before.maxLength=1000;after.setAttribute('aria-label','Replacement passage');after.maxLength=4000;after.rows=3;pick.type='button';pick.addEventListener('click',()=>{const selected=text.value.slice(text.selectionStart,text.selectionEnd);if(!selected || /[\r\n\t]/.test(selected)){notify('Select a single-line passage from the document');return;}before.value=selected;after.focus();});const jobs=documentJobPicker('Job for template suggestion',documentResult.job_id),jobSelect=jobs.select;
 const replacement=templateReplacementControl({text,before,after,documentResult,jobSelect,isVisible:()=>generation===documentReviewGeneration});
 const suggestReplacement=replacement.button,resumeReplacement=replacement.resume,suggestion=replacement.panel;
 let editTask=null;const changes=[],queue=element('ol','','template-edit-queue'),addChange=element('button','Add change to queue');addChange.type='button';const renderQueue=()=>{queue.replaceChildren();changes.forEach((change,index)=>{const item=element('li'),description=element('span',`${change.before} → ${change.after || '(remove text)'}`),remove=element('button','Remove');remove.type='button';remove.disabled=Boolean(editTask)||save.disabled;remove.addEventListener('click',()=>{changes.splice(index,1);renderQueue();});item.append(description,remove);queue.append(item);});addChange.disabled=Boolean(editTask)||save.disabled||changes.length>=5;};addChange.addEventListener('click',()=>{if(!before.value||/[\x00-\x1f\x7f]/.test(before.value+after.value)){notify('Choose a single-line passage and replacement');return;}if(new TextEncoder().encode(before.value).length>1000||new TextEncoder().encode(after.value).length>4000){notify('Change exceeds the size limit');return;}if(changes.some(change=>change.before===before.value)){notify('This original passage is already queued');return;}const suggestionBinding=replacement.binding;if(suggestionBinding && (suggestionBinding.before!==before.value || suggestionBinding.job!==jobSelect.value)){notify('The passage or job changed after the suggestion; request a new suggestion or reopen the editor');return;}const change={before:before.value,after:after.value};if(suggestionBinding && suggestionBinding.before===before.value && suggestionBinding.job===jobSelect.value){change.suggestion_digest=suggestionBinding.digest;change.suggestion_job_id=suggestionBinding.job;}changes.push(change);replacement.clearBinding();before.value='';after.value='';suggestion.replaceChildren();renderQueue();});const batchControl=batchTemplateSuggestions({text,documentResult,jobSelect,changes,renderQueue,isBusy:()=>Boolean(editTask)||save.disabled||suggestReplacement.disabled,setBusy:busy=>{save.disabled=busy;jobs.field.disabled=busy;suggestReplacement.disabled=resumeReplacement.disabled=busy;addChange.disabled=busy;if(!busy)renderQueue();},isVisible:()=>generation===documentReviewGeneration});const editStatus=element('div','','template-edit-status');editStatus.setAttribute('role','status');save.type='button';save.addEventListener('click',async()=>{
  if(editTask&&!sameTemplateEdit(editTask,pendingTemplateEdit())){
   editTask=null;renderQueue();notify('The original edit may have been recovered. Check Documents before starting again.');return;
  }
  if(!editTask&&!changes.length){notify('Add at least one reviewed change to the queue');return;}
  if(!editTask&&before.value){notify('Add or clear the current passage before saving');return;}
  if(!editTask&&!jobs.selectionReady){notify('Wait for the linked job to load or retry saved job search');return;}
  const request={id:documentResult.id,edits:changes.map(change=>JSON.parse(JSON.stringify(change))),reviewed:true,job_id:jobSelect.value||null};
  const queueBinding=JSON.stringify(request);
  let admissionError;
  save.disabled=true;jobs.field.disabled=true;renderQueue();
  editStatus.replaceChildren(element('p','Preparing the edited document…'));
  try{
   if(!editTask){
    editTask=await reserveTemplateEdit(request);
    try{await admitTemplateEdit(editTask,request);}
    catch(error){
     if(templateEditAdmissionRefused(error)){clearTemplateEdit(editTask);editTask=null;error.terminal=true;throw error;}
     admissionError=error;
    }
   }else if(await templateEditDigest(request)!==editTask.digest){
    throw new Error('The reviewed queue or job changed. Use Resume pending template edit to recover the original files.');
   }
   const original=editTask,result=await followTemplateEdit(original);
   if(!result){
    editStatus.replaceChildren(element('p','The original edit is still pending. Retry saving edited files or use Resume pending template edit.','review-label'));return;
   }
   editTask=null;
   const editingJob=original.job||'';
   const currentRequest={id:documentResult.id,edits:changes,reviewed:true,job_id:jobSelect.value||null};
   if(generation!==documentReviewGeneration||JSON.stringify(currentRequest)!==queueBinding){
    notify(`${result.pdf_name} saved in Documents. New editor choices were retained.`);
    await refreshDocumentLibrary().catch(()=>{});return;
   }
   changes.length=0;
   editStatus.replaceChildren(element('p',`${result.docx_name ? result.docx_name+' and ' : ''}${result.pdf_name} saved. Review every page before using it.`));const checkMessage=templateTextCheck(result);if(checkMessage)editStatus.append(element('p',checkMessage,result.text_check?.status==='matches'?'footnote':'review-label'));if(result.record_saved===true)editStatus.append(element('p','The original template, changes, and edited files were saved in the selected job’s application records.','footnote'));else if(result.record_saved===false)editStatus.append(element('p',`Files were saved in Documents, but the application record could not be completed: ${result.record_error || 'unknown error'}`,'review-label'));if(result.pdf_id){const check=element('button','Check edited PDF against job');check.type='button';check.addEventListener('click',()=>showAtsCheck({id:result.pdf_id,name:result.pdf_name,job_id:editingJob}));editStatus.append(check);const visual=element('button','Review edited PDF visually');visual.type='button';visual.addEventListener('click',()=>showDocumentVisual({id:result.pdf_id,name:result.pdf_name,job_id:editingJob}));editStatus.append(visual);const preview=element('button','Preview edited PDF');preview.type='button';preview.addEventListener('click',()=>previewPdf({id:result.pdf_id,name:result.pdf_name}));editStatus.append(preview);}
   await refreshDocumentLibrary().catch(e=>notify(`Saved, but the document list could not refresh: ${e.message}`));
  }catch(error){
   if(editTask&&error.httpStatus===400&&error.message==='Template edit not found'){
    clearTemplateEdit(editTask);editTask=null;error=admissionError||error;
   }else if(error.terminal){if(editTask)clearTemplateEdit(editTask);editTask=null;}
   if(generation===documentReviewGeneration){
    editStatus.replaceChildren(element('p',error.message,'review-label'));
    if(isPdf)editStatus.append(element('p','The original remains unchanged. Try a DOCX version or edit the PDF manually.','footnote'));
   }
   notify(error.message);
   updateTemplateEditControl();
  }finally{
   save.disabled=false;jobs.field.disabled=false;
   save.textContent=editTask?'Retry saving edited files':isPdf?'Save queued PDF changes':'Save queued DOCX and PDF changes';
   renderQueue();
  }
 });
 editor.append(heading,help,pick,before,jobs.field,suggestReplacement,resumeReplacement,suggestion,batchControl,after,addChange,element('p','Changes are applied in order. Add up to five reviewed changes; if any fails, no edited files are saved. Selecting a job also saves a plaintext preparation record for it.','footnote'),queue,save,editStatus);panel.append(editor);}panel.append(documentReviewControl({document:documentResult,isVisible:()=>generation===documentReviewGeneration}));}

const documentReviewKey='waypoint-document-review';
let documentReviewRuntime=null;

/** @param {object} value Saved document review receipt. @returns {object|null} Exact small reference, including legacy task-only receipts. */
function documentReviewReference(value){
 if(typeof value?.task!=='string'||!value.task.trim())return null;
 if(value.task.startsWith('document-review-')){
  if(!/^document-review-b-[0-9a-f]{32}$/.test(value.task)||typeof value.doc!=='string'||!value.doc)return null;
  if(value.sha256!==undefined&&!/^[0-9a-f]{64}$/.test(value.sha256))return null;
 }
 return {task:value.task,...(typeof value.doc==='string'?{doc:value.doc}:{}),name:typeof value.name==='string'?value.name:'Document',
  ...(typeof value.sha256==='string'?{sha256:value.sha256}:{})};
}
/** @returns {object|null} Original document review reference with no document text. */
function currentDocumentReview(){
 try{return documentReviewReference(JSON.parse(sessionStorage.getItem(documentReviewKey)||'null'))||documentReviewRuntime;}
 catch(_){return documentReviewRuntime;}
}
/** @param {object} a Original receipt. @param {object} b Current receipt. @returns {boolean} Exact task and document match. */
function sameDocumentReview(a,b){return Boolean(a&&b&&a.task===b.task&&a.doc===b.doc);}
/** @param {object} receipt Original task. @returns {void} Retains a small reference before admission. */
function rememberDocumentReview(receipt){
 documentReviewRuntime=receipt;
 try{sessionStorage.setItem(documentReviewKey,JSON.stringify(receipt));}catch(_){}
}
/** @param {object} receipt Original task. @returns {void} Retires only its matching reference. */
function clearDocumentReview(receipt){
 if(sameDocumentReview(documentReviewRuntime,receipt))documentReviewRuntime=null;
 try{if(sameDocumentReview(documentReviewReference(JSON.parse(sessionStorage.getItem(documentReviewKey)||'null')),receipt))sessionStorage.removeItem(documentReviewKey);}catch(_){}
}
/** @param {object} receipt Original task. @returns {object} Exact status or cancellation request. */
function documentReviewScope(receipt){return {task_id:receipt.task,...(receipt.doc===undefined?{}:{document_id:receipt.doc})};}
/** @param {object} receipt Original reference. @param {object} result Reply. @returns {void} Checks exact document and source before updating state. */
function checkDocumentReviewScope(receipt,result){
 if(receipt.doc===undefined)return;
 if(result?.task_id!==receipt.task||result.document_id!==receipt.doc||!/^[0-9a-f]{64}$/.test(result.document_sha256||'')
  ||receipt.sha256!==undefined&&receipt.sha256!==result.document_sha256)throw new Error('Document review reply did not match the original document');
}
/** @param {object} result Progress or completion. @returns {boolean} Valid accounted byte and section counts. */
function validDocumentReviewProgress(result){
 return ['total_bytes','presented_bytes','attempted_sections','failed_sections'].every(key=>Number.isSafeInteger(result?.[key])&&result[key]>=0)
  &&result.presented_bytes<=result.total_bytes&&result.failed_sections<=result.attempted_sections;
}
/** @param {object} receipt Original request. @param {object} result Status reply. @returns {void} Refuses incomplete or mismatched stable results. */
function validateDocumentReviewResult(receipt,result){
 checkDocumentReviewScope(receipt,result);
 if(!['running','complete','cancelled','failed'].includes(result?.status))throw new Error('Document review status is incomplete');
 if(receipt.doc===undefined)return;
 if((result.status==='running'||result.status==='complete')&&!validDocumentReviewProgress(result))throw new Error('Document review progress is incomplete');
 if(result.status==='complete'&&(!Array.isArray(result.excerpts)||result.excerpts.length>128||result.excerpts.some(value=>typeof value!=='string'||!value.trim())
  ||typeof result.truncated!=='boolean'||!['limited_sections','omitted_excerpts','rejected_excerpts'].every(key=>Number.isSafeInteger(result[key])&&result[key]>=0)
  ||result.limited_sections>result.attempted_sections))throw new Error('Document review result is incomplete');
}
/** @param {object} receipt Original request. @param {object} result Verified scoped reply. @returns {void} Remembers the original source hash once learned. */
function rememberDocumentReviewSource(receipt,result){
 if(receipt.doc!==undefined&&receipt.sha256===undefined){
  receipt.sha256=result.document_sha256;rememberDocumentReview(receipt);
 }
}

/**
 * Collects bounded status for one exact document review.
 * @param {object} receipt Original task and document.
 * @param {HTMLElement} progress Advisory status region.
 * @param {Function} visible Whether the original view still owns the reply.
 * @returns {Promise<object>} Verified terminal response.
 */
async function followDocumentReview(receipt,progress,visible=()=>true){
 const owns=()=>visible()&&sameDocumentReview(receipt,currentDocumentReview());
 const stop=element('button','Stop');stop.type='button';
 stop.addEventListener('click',async()=>{
  if(!owns())return;
  stop.disabled=true;stop.textContent='Stopping…';
  try{
   const stopped=await api('/api/documents/suggest-cancel',documentReviewScope(receipt));
   if(!owns())return;
   checkDocumentReviewScope(receipt,stopped);
   if(!['stopping','finished'].includes(stopped.status))throw new Error('Document review cancellation is incomplete');
   rememberDocumentReviewSource(receipt,stopped);
   progress.textContent=stopped.status==='stopping'?'Stopping the document review…':'Collecting the completed document review…';
  }catch(error){if(owns()){stop.disabled=false;stop.textContent='Stop';notify(error.message);}}
 });
 progress.after(stop);
 try{
  const deadline=performance.now()+240000;
  for(let count=0;count<240;count++){
   const remaining=deadline-performance.now();if(remaining<=0)break;
   if(!owns())throw new Error('The document review changed; reopen the original document to recover it');
   await new Promise(resolve=>setTimeout(resolve,Math.min(1500,remaining)));
   if(!owns())throw new Error('The document review changed; reopen the original document to recover it');
   if(performance.now()>=deadline)break;
   let result;
   try{result=await api('/api/documents/suggest-status',documentReviewScope(receipt));}
   catch(error){if(owns()&&error.httpStatus===400&&error.message==='Document review task not found')clearDocumentReview(receipt);throw error;}
   if(!owns())throw new Error('The document review changed; reopen the original document to recover it');
   validateDocumentReviewResult(receipt,result);rememberDocumentReviewSource(receipt,result);
   if(result.status==='running'){
    if(result.total_bytes>0)progress.textContent=`Reviewing locally: attempted through byte ${result.presented_bytes} of ${result.total_bytes} across ${result.attempted_sections} ${result.attempted_sections===1?'section':'sections'}; ${result.failed_sections} failed.`;
    continue;
   }
   clearDocumentReview(receipt);
   if(!['complete','cancelled'].includes(result.status))throw new Error(result.error||'Document review failed');
   return result;
  }
  throw new Error('Document review is still running; retry the original review');
 }finally{stop.remove();}
}

/**
 * Builds a document-specific review or an explicit startup recovery control.
 * @param {object} input Current document, view predicate and optional original recovery task.
 * @returns {HTMLElement} Advisory progress and review controls.
 */
function documentReviewControl({document:doc,isVisible=()=>true,recoveryTask=null}){
 const box=element('section','','document-review-control'),start=element('button','Suggest qualifications with local model'),
  retry=element('button','Retry document review'),progress=element('p','','document-review-progress'),results=element('div');
 start.type=retry.type='button';progress.setAttribute('role','status');progress.setAttribute('aria-atomic','true');
 if(recoveryTask)box.append(element('p',`Pending document review: ${doc.name}`,'footnote'));
 else box.append(start);
 box.append(retry,progress,results);
 let busy=false;
 const visible=()=>isVisible()&&box.isConnected!==false;
 const matches=receipt=>Boolean(receipt&&(recoveryTask?receipt.task===recoveryTask:receipt.doc===doc.id));
 function refreshControls(){retry.hidden=!matches(currentDocumentReview());start.disabled=retry.disabled=busy;}
 async function collect(recover){
  if(busy)return;
  let receipt=currentDocumentReview();
  if(receipt&&!matches(receipt)){notify('Recover the original document review before starting another one');return;}
  if(!receipt&&(recover||recoveryTask)){progress.textContent='The original document review is no longer available.';refreshControls();return;}
  busy=true;refreshControls();results.replaceChildren();
  progress.textContent='Reviewing document locally…';
  try{
   if(!receipt){
    const requestId=newDraftRequestId();receipt={task:'document-review-'+requestId,doc:doc.id,name:doc.name};
    rememberDocumentReview(receipt);
    try{
     const started=await api('/api/documents/suggest',{id:doc.id,request_id:requestId});
     if(visible()&&sameDocumentReview(receipt,currentDocumentReview())){
      try{checkDocumentReviewScope(receipt,started);rememberDocumentReviewSource(receipt,started);}catch(_){}
     }
    }catch(error){
     if(error.httpStatus>=400&&error.httpStatus<500&&error.httpStatus!==408){clearDocumentReview(receipt);throw error;}
    }
   }
   const result=await followDocumentReview(receipt,progress,visible);
   if(!visible())return;
   progress.textContent=result.status==='cancelled'?'Document review stopped.':'Document review ready; review the excerpts before adding qualifications.';
   renderDocumentSuggestions(results,result,visible);
  }catch(error){if(visible())progress.textContent=error.message;}
  finally{busy=false;refreshControls();}
 }
 start.addEventListener('click',()=>collect(false));retry.addEventListener('click',()=>collect(true));refreshControls();
 return box;
}

/** @param {HTMLElement} panel Destination for verified excerpts. @param {object} result Completed review. @param {Function} visible Current view predicate. @returns {void} Renders explicit qualification review only. */
function renderDocumentSuggestions(panel,result,visible=()=>true){
 if(result.status==='cancelled'){panel.append(element('p','Document review stopped.'));return;}
 const coverageNotice=documentExtractionCoverageNotice(result.coverage);if(coverageNotice)panel.append(element('p',coverageNotice,'review-label'));
 if(Number.isSafeInteger(result.total_bytes)&&Number.isSafeInteger(result.presented_bytes)){
  panel.append(element('p',`Attempted through byte ${result.presented_bytes} of ${result.total_bytes} across ${result.attempted_sections} overlapping ${result.attempted_sections===1?'section':'sections'}; ${result.failed_sections} ${result.failed_sections===1?'section':'sections'} failed.`,'footnote'));
  if(result.truncated)panel.append(element('p','Some document text was not attempted. Review the remaining text manually.','review-label'));
  if(result.failed_sections)panel.append(element('p','One or more sections could not be reviewed; inspect the document manually.','review-label'));
  if(result.limited_sections||result.omitted_excerpts)panel.append(element('p',`The model returned at least 12 suggestions in ${result.limited_sections} ${result.limited_sections===1?'section':'sections'}; it may have missed more. ${result.omitted_excerpts} additional distinct excerpts were omitted by the overall limit.`,'review-label'));
  if(result.rejected_excerpts)panel.append(element('p',`${result.rejected_excerpts} model suggestions were discarded because they were not exact document excerpts. Review the document for missed qualifications.`,'review-label'));
  if(result.stopped)panel.append(element('p',result.stopped==='Document review stopped'?'Review stopped. Completed excerpts are available below.':`Review stopped: ${result.stopped}`,'review-label'));
 }else if(result.truncated)panel.append(element('p','Only part of the document was reviewed. Inspect the remainder manually.','review-label'));
 panel.append(element('p','Review each excerpt in context; selecting it attests that it is accurate.'));
 const options=[];
 for(const excerpt of result.excerpts||[]){
  const label=element('label','','field-selection'),choice=document.createElement('input');
  choice.type='checkbox';choice.value=excerpt;label.append(choice,document.createTextNode(` ${excerpt}`));panel.append(label);options.push(choice);
 }
 if(!options.length){panel.append(element('p','No exact excerpts were suggested.'));return;}
 const add=element('button','Add selected qualifications');add.type='button';
 add.addEventListener('click',async()=>{
  if(!visible())return;
  const chosen=options.filter(choice=>choice.checked&&!choice.disabled);if(!chosen.length){notify('Select qualifications to add');return;}
  add.disabled=true;let added=0;const errors=[];
  for(const choice of chosen){
   if(!visible())break;
   try{await api('/api/facts',{text:choice.value});choice.checked=false;choice.disabled=true;added++;}
   catch(error){errors.push(error.message);}
  }
  await refresh().catch(()=>{});
  if(visible())notify(errors.length?`Added ${added}; ${errors.length} failed: ${errors[0]}`:`Added ${added} ${added===1?'qualification':'qualifications'}`);
  add.disabled=false;
 });
 panel.append(add);
}

/** Offers a saved receipt without replacing another document's preview on startup. */
function restoreDocumentReview(){
 const pending=currentDocumentReview();if(!pending)return;
 const generation=documentReviewGeneration,panel=document.querySelector('#document-review-task');
 if(!panel)return;
 panel.append(documentReviewControl({document:{id:pending.doc,name:pending.name},isVisible:()=>generation===documentReviewGeneration,recoveryTask:pending.task}));
}
restoreDocumentReview();


async function gmailStatus(){const state=await api('/api/gmail/status',{});document.querySelector('#gmail-info').textContent=state.connected?'Gmail credentials saved locally. In-app sending is not available yet.':state.secure_storage?'No Gmail account connected.':'Gmail connection requires Windows DPAPI storage.';}
async function followInboxStatus(id){const info=document.querySelector('#gmail-inbox-info');try{let result;do{await new Promise(resolve=>setTimeout(resolve,1000));result=await api('/api/gmail/inbox-status',{task_id:id});}while(result.status==='running');sessionStorage.removeItem('waypoint-gmail-inbox');if(result.status!=='complete')throw new Error(result.error || 'Inbox check failed');info.textContent=`Inbox: ${result.messages} messages · ${result.unseen} unread. No messages were opened.`;}catch(error){if(error.message==='Inbox status task not found')sessionStorage.removeItem('waypoint-gmail-inbox');info.textContent=error.message;}}
document.querySelector('#gmail-inbox-check').addEventListener('click',async event=>{const button=event.currentTarget,info=document.querySelector('#gmail-inbox-info');button.disabled=true;try{const started=await api('/api/gmail/inbox-start',{});sessionStorage.setItem('waypoint-gmail-inbox',started.task_id);info.textContent='Checking inbox counts…';await followInboxStatus(started.task_id);}catch(error){info.textContent=error.message;}finally{button.disabled=false;}});
const pendingInbox=sessionStorage.getItem('waypoint-gmail-inbox');if(pendingInbox)followInboxStatus(pendingInbox);
async function followGmailSelfTest(id){const info=document.querySelector('#gmail-self-test-info'),button=document.querySelector('#gmail-self-test');button.disabled=true;try{let result;do{await new Promise(resolve=>setTimeout(resolve,1000));result=await api('/api/gmail/self-test-status',{task_id:id});}while(result.status==='running');sessionStorage.removeItem('waypoint-gmail-self-test');info.textContent=result.status==='accepted'?'Gmail accepted the self-addressed test message. Check the inbox for delivery.':result.error || 'Test failed; check the mailbox before retrying.';}catch(error){if(error.message.startsWith('Gmail self-test not found'))sessionStorage.removeItem('waypoint-gmail-self-test');info.textContent=`${error.message} Check the mailbox before retrying.`;}finally{button.disabled=false;}}
document.querySelector('#gmail-self-test').addEventListener('click',async event=>{const button=event.currentTarget,info=document.querySelector('#gmail-self-test-info');button.disabled=true;try{const started=await api('/api/gmail/self-test-start',{reviewed:true});sessionStorage.setItem('waypoint-gmail-self-test',started.task_id);info.textContent='Sending the self-addressed test message…';await followGmailSelfTest(started.task_id);}catch(error){info.textContent=`${error.message} Check the mailbox before retrying.`;button.disabled=false;}});
const pendingSelfTest=sessionStorage.getItem('waypoint-gmail-self-test');if(pendingSelfTest)void followGmailSelfTest(pendingSelfTest);
async function followGmailPassword(id){const info=document.querySelector('#gmail-info'),cancel=document.querySelector('#gmail-password-cancel');cancel.hidden=false;try{let result;do{await new Promise(resolve=>setTimeout(resolve,1000));result=await api('/api/gmail/password-status',{task_id:id});if(result.cancel_requested)info.textContent='Cancellation requested; waiting for the current network operation to finish.';}while(result.status==='running');sessionStorage.removeItem('waypoint-gmail-password');if(result.status!=='complete')throw new Error(result.error || 'Gmail connection failed');await gmailStatus();notify('Gmail authentication succeeded; no email was sent.');}catch(error){if(error.message==='Gmail connection not found')sessionStorage.removeItem('waypoint-gmail-password');info.textContent=error.message;}finally{cancel.hidden=true;cancel.disabled=false;}}
document.querySelector('#gmail-password-cancel').addEventListener('click',async event=>{const button=event.currentTarget,id=sessionStorage.getItem('waypoint-gmail-password');if(!id)return;button.disabled=true;try{await api('/api/gmail/password-cancel',{task_id:id});document.querySelector('#gmail-info').textContent='Cancellation requested; waiting for the current network operation to finish.';}catch(error){document.querySelector('#gmail-info').textContent=error.message;button.disabled=false;}});
document.querySelector('#gmail-password-connect').addEventListener('submit',async event=>{event.preventDefault();const form=event.currentTarget,button=form.querySelector('button');button.disabled=true;try{const started=await api('/api/gmail/password-start',{email:form.elements.email.value.trim(),password:form.elements.password.value});form.elements.password.value='';sessionStorage.setItem('waypoint-gmail-password',started.task_id);document.querySelector('#gmail-info').textContent='Checking Gmail authentication; no message will be sent.';await followGmailPassword(started.task_id);}catch(error){document.querySelector('#gmail-info').textContent=error.message;}finally{form.elements.password.value='';button.disabled=false;}});
const pendingGmailPassword=sessionStorage.getItem('waypoint-gmail-password');if(pendingGmailPassword)followGmailPassword(pendingGmailPassword);
async function followGmail(id){const info=document.querySelector('#gmail-info'),cancel=document.querySelector('#gmail-cancel');cancel.hidden=false;try{for(;;){const result=await api('/api/gmail/connect-status',{task_id:id});if(result.status==='complete'){sessionStorage.removeItem('waypoint-gmail-connect');await gmailStatus();break;}if(result.status==='failed'){sessionStorage.removeItem('waypoint-gmail-connect');throw new Error(result.error || 'Connection failed');}await new Promise(resolve=>setTimeout(resolve,1000));}}catch(e){info.textContent=e.message;if(e.message==='Gmail connection not found')sessionStorage.removeItem('waypoint-gmail-connect');}finally{cancel.hidden=true;}}
document.querySelector('#gmail-connect').addEventListener('submit',async event=>{event.preventDefault();const form=event.currentTarget,button=form.querySelector('button'),file=form.elements.client.files[0];if(!file || file.size>32768){notify('Choose an OAuth JSON file no larger than 32 KiB');return;}button.disabled=true;try{const result=await api('/api/gmail/connect-start',{client_json:await file.text()});sessionStorage.setItem('waypoint-gmail-connect',result.task_id);document.querySelector('#gmail-info').textContent='Complete Google consent in your browser.';await followGmail(result.task_id);}catch(e){notify(e.message);}finally{button.disabled=false;form.reset();}});
document.querySelector('#gmail-cancel').addEventListener('click',async()=>{try{await api('/api/gmail/connect-cancel',{task_id:sessionStorage.getItem('waypoint-gmail-connect')});}catch(e){notify(e.message);}});
document.querySelector('#gmail-disconnect').addEventListener('click',async()=>{try{await api('/api/gmail/disconnect',{});await gmailStatus();notify('Saved Gmail credentials removed locally.');}catch(e){notify(e.message);}});
const pendingGmail=sessionStorage.getItem('waypoint-gmail-connect');if(pendingGmail)followGmail(pendingGmail);else gmailStatus().catch(()=>{});

document.querySelector('#job-tracker-export').addEventListener('click', async event => {
  const button = event.currentTarget, status = document.querySelector('#job-tracker-export-status');
  if (button.getAttribute('aria-disabled') === 'true') return;
  button.setAttribute('aria-disabled', 'true');
  status.textContent = 'Preparing saved jobs…';
  try {
    const response = await fetch('/api/jobs/tracker-export', {headers: {'X-Workspace-Token': token}});
    if (!response.ok) {
      const error = await response.json().catch(() => null);
      throw new Error(error?.code === 'workspace_snapshot_limit'
        ? 'The saved job tracker exceeds the download size limit.' : (error?.error || 'The workspace could not prepare the file.'));
    }
    const file = await response.blob();
    if (file.size === 0 || !file.type.startsWith('application/json')) throw new Error('The saved jobs download was incomplete.');
    const url = URL.createObjectURL(file), link = document.createElement('a');
    link.href = url;
    link.download = 'smart-jobseeker-jobs.json';
    link.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    status.textContent = 'Saved jobs download started.';
  } catch (error) {
    status.textContent = error.message;
  } finally {
    button.removeAttribute('aria-disabled');
  }
});
/**
 * Displays the active workspace and saves the folder for the next restart.
 * @param {HTMLFormElement} form Workspace folder input and save button.
 * @param {HTMLElement} info Status showing the active and configured folders.
 * @returns {void} Registers input and save handlers and reads startup status.
 */
function setupStorageFolder(form, info) {
  const path = form.elements.path, button = form.querySelector('button');
  const initialPath = path.value;
  let status = null, savedFolder = null, editRevision = 0, saving = false;

  function updateControls() {
    const temporary = status?.process_override === true;
    path.disabled = temporary;
    button.disabled = temporary || saving;
    if (temporary) {
      info.textContent = `Active temporary workspace: ${status.active || 'unavailable'}. This process uses a workspace override; restart without it to change the saved folder.`;
    } else if (status || savedFolder !== null) {
      info.textContent = `Active: ${status?.active || 'unavailable'} · Configured: ${savedFolder ?? status.configured}`;
    }
  }

  path.addEventListener('input', () => { editRevision++; });
  form.addEventListener('submit', async event => {
    event.preventDefault();
    if (saving || status?.process_override) return;
    const enteredPath = path.value, revision = editRevision;
    saving = true;
    updateControls();
    try {
      const result = await api('/api/storage/configure', {path: enteredPath.trim()});
      if (typeof result?.configured !== 'string' || !result.configured || result.restart_required !== true) {
        throw new Error('The folder save response was incomplete.');
      }
      savedFolder = result.configured;
      if (editRevision === revision && path.value === enteredPath) path.value = savedFolder;
      notify('Folder saved. Restart Smart Jobseeker to use it; existing data stays where it is.');
    } catch (error) {
      notify(error.message);
    } finally {
      saving = false;
      updateControls();
    }
  });

  void api('/api/storage/status', {}).then(result => {
    if (typeof result?.configured !== 'string' || !result.configured || typeof result.process_override !== 'boolean') {
      throw new Error('The storage status response was incomplete.');
    }
    status = result;
    if (status.process_override || (savedFolder === null && editRevision === 0 && path.value === initialPath)) {
      path.value = status.configured;
    }
    updateControls();
  }).catch(error => {
    if (savedFolder === null) info.textContent = error.message;
  });
}

setupStorageFolder(document.querySelector('#storage-form'), document.querySelector('#storage-info'));

updateConversionControl();void recoverPendingConversion().catch(conversionError);

function updateCandidateSelection(){
 document.querySelector('#candidate-selected-count').textContent=`${selectedCandidates.size} ${selectedCandidates.size===1?'listing':'listings'} selected`;
 document.querySelector('#candidate-batch-start').disabled=!candidateSelectionReady || candidateBatchRunning || (!candidateBatch && (selectedCandidates.size===0 || selectedCandidates.size>100));
 const status=document.querySelector('#candidate-selection-save-status'),retry=document.querySelector('#candidate-save-retry');
 const dirty=candidateSelectionSaved<candidateSelectionRevision;
 if(status)status.textContent=!candidateSelectionReady?'Restoring saved selections…':!candidateSelectionCanSave?'Selection storage is unavailable. Changes are not saved; reload to recover storage.':candidateSelectionSaving?'Saving selections…':dirty?'Selections are not saved. Retry, or note your changes before reloading if another window changed them.':'Selections saved locally.';
 if(retry){retry.hidden=!candidateSelectionReady || !candidateSelectionCanSave || candidateSelectionSaving || !dirty;retry.disabled=retry.hidden;}
 const list=document.querySelector('#selected-candidates-list');if(!list || typeof list.replaceChildren!=='function')return;
 const active=document.activeElement;
 const focusedUrl=active?.getAttribute('data-candidate-remove');
 const focusedIndex=focusedUrl && list.contains(active)
  ? Array.from(list.querySelectorAll('[data-candidate-remove]')).indexOf(active)
  : -1;
 const removeButtons=[];
 list.replaceChildren();
 if(!selectedCandidates.size)list.append(element('li','No listings selected.','footnote'));
 for(const item of selectedCandidates.values()){
  const row=element('li','','selected-candidate-row'),info=element('span','','selected-candidate-info');
  info.append(element('strong',item.title),element('span',item.url,'footnote'));
  const remove=element('button','Remove');remove.type='button';remove.disabled=!candidateSelectionReady || Boolean(candidateBatch) || candidateBatchRunning;remove.setAttribute('aria-label',`Remove ${item.title} from selected listings`);
  remove.setAttribute('data-candidate-remove',item.url);
  remove.addEventListener('click',()=>{if(candidateBatch || candidateBatchRunning)return;selectedCandidates.delete(item.url);queueCandidateSelectionSave();updateCandidateSelection();});
  removeButtons.push(remove);
  row.append(info,remove);list.append(row);
 }
 if(focusedIndex>=0){
  const same=removeButtons.find(button=>button.getAttribute('data-candidate-remove')===focusedUrl);
  const next=same || removeButtons[Math.min(focusedIndex,removeButtons.length-1)];
  if(next && !next.disabled)next.focus();
  else document.querySelector('#selected-candidates-review > summary')?.focus();
 }
}
function sameCandidateSelection(left,right){function contextKey(value){if(value==null)return 'null';if(typeof value!=='object'||!Array.isArray(value.engines)||!Array.isArray(value.alternative_published_dates)||typeof value.published_date!=='string'||typeof value.engines_limited!=='boolean'||typeof value.dates_limited!=='boolean'||!value.engines.every(item=>typeof item==='string')||!value.alternative_published_dates.every(item=>typeof item==='string'))return undefined;if(value.coverage_limited!==undefined&&typeof value.coverage_limited!=='boolean')return undefined;if(value.provider_sponsored_marker!==undefined&&typeof value.provider_sponsored_marker!=='boolean')return undefined;if(value.indexed_date!==undefined&&typeof value.indexed_date!=='string')return undefined;if(value.alternative_indexed_dates!==undefined&&(!Array.isArray(value.alternative_indexed_dates)||!value.alternative_indexed_dates.every(item=>typeof item==='string')))return undefined;if(!value.engines.length&&!value.published_date&&!value.indexed_date&&!(value.alternative_indexed_dates||[]).length&&!value.alternative_published_dates.length&&!value.engines_limited&&!value.dates_limited&&!value.coverage_limited&&!value.provider_sponsored_marker)return 'null';return JSON.stringify([value.engines,value.published_date,value.indexed_date||'',value.alternative_indexed_dates||[],value.alternative_published_dates,value.engines_limited,value.dates_limited,value.coverage_limited===true,value.provider_sponsored_marker===true]);}return Array.isArray(left) && Array.isArray(right) && left.length===right.length && left.every((item,index)=>{const a=contextKey(item?.search_context),b=contextKey(right[index]?.search_context);return a!==undefined && b!==undefined && item?.url===right[index]?.url && item?.title===right[index]?.title && a===b;});}
async function persistCandidateSnapshot(expected,items){for(let attempt=0;attempt<2;attempt++){try{const result=await api('/api/web-search/selection',{action:'save',revision:expected,items});if(!Number.isSafeInteger(result.revision) || result.revision!==expected+1)throw Error('Invalid saved selection revision');return result.revision;}catch(error){let current;try{current=await api('/api/web-search/selection',{action:'load'});}catch(_){throw error;}if(current.revision===expected+1 && sameCandidateSelection(current.items,items))return current.revision;if(current.revision!==expected)throw Error('Selection changed in another window; reload before saving');if(attempt===1)throw error;}}throw Error('Selected listings could not be saved');}
async function saveCandidateSelection(){if(!candidateSelectionReady || !candidateSelectionCanSave || candidateSelectionSaving)return;candidateSelectionSaving=true;updateCandidateSelection();try{while(candidateSelectionSaved<candidateSelectionRevision){const revision=candidateSelectionRevision;candidateSelectionVersion=await persistCandidateSnapshot(candidateSelectionVersion,[...selectedCandidates.values()]);candidateSelectionSaved=revision;}}catch(error){notify(`Selected listings could not be saved: ${error.message}`);}finally{candidateSelectionSaving=false;updateCandidateSelection();}}
/** Mirrors a selection edit to every rendered copy of each exact result URL. */
function syncCandidateCheckboxes(){
 for(const checkbox of document.querySelectorAll('[data-waypoint-candidate]')){
  checkbox.checked=selectedCandidates.has(checkbox.getAttribute('data-waypoint-candidate'));
 }
}
/** Marks an edited selection dirty and starts its next revision-bound save. */
function queueCandidateSelectionSave(){
 syncCandidateCheckboxes();
 candidateSelectionRevision++;
 if(candidateSelectionCanSave)void saveCandidateSelection();
 else notify('Selected listings are not saved; reload the page to retry recovery.');
}
async function restoreCandidateSelection(){try{const response=await api('/api/web-search/selection',{action:'load'});if(!Array.isArray(response.items) || response.items.length>100 || !Number.isSafeInteger(response.revision) || response.revision<0)throw Error('Invalid saved selection');for(const item of response.items)selectedCandidates.set(item.url,item);candidateSelectionVersion=response.revision;candidateSelectionCanSave=true;}catch(error){notify(`Saved listings could not be restored: ${error.message}`);}finally{candidateSelectionReady=true;for(const checkbox of document.querySelectorAll('[data-waypoint-candidate]')){checkbox.disabled=false;checkbox.checked=selectedCandidates.has(checkbox.getAttribute('data-waypoint-candidate'));}if(lastRenderedWebBatch)renderWebBatch(lastRenderedWebBatch);updateCandidateSelection();}}
void restoreCandidateSelection();
document.querySelector('#candidate-save-retry').addEventListener('click',()=>{void saveCandidateSelection();});
function searchCoverage(data){const reported=Number.isSafeInteger(data.results_reported)&&data.results_reported>=0?` of ${data.results_reported} ${data.provider==='local_openserp'?'organic ':''}provider results`:'';const unavailable=Number.isSafeInteger(data.unresponsive_engines)&&data.unresponsive_engines>=0?`${data.unresponsive_engines} ${data.unresponsive_engines===1?'engine':'engines'} reported unavailable`:'Provider did not report engine availability';const names=Array.isArray(data.unresponsive_engine_names)?data.unresponsive_engine_names.filter(name=>typeof name==='string'&&name.trim()).slice(0,8):[];const named=names.length?` (${names.join(', ')}${Number.isSafeInteger(data.unresponsive_engines)&&data.unresponsive_engines>names.length?'; some entries not shown':''})`:'';const omitted=Number.isSafeInteger(data.batch_limit_omitted)&&data.batch_limit_omitted>0?`${data.batch_limit_omitted} omitted by the search history limit`:'';const pageOmitted=Number.isSafeInteger(data.result_limit_omitted)&&data.result_limit_omitted>0?`${data.result_limit_omitted} omitted by the page limit`:'';const unexamined=Number.isSafeInteger(data.results_reported)&&Number.isSafeInteger(data.results_examined)&&data.results_examined<data.results_reported?'not all provider results examined':'';const rejected=Number.isSafeInteger(data.results_rejected)&&data.results_rejected>0?`${data.results_rejected} invalid or unsupported results omitted`:'';const duplicates=Number.isSafeInteger(data.within_page_duplicates)&&data.within_page_duplicates>0?`${data.within_page_duplicates} repeated on this page`:'';const variants=Number.isSafeInteger(data.possible_tracking_variants)&&data.possible_tracking_variants>0?`${data.possible_tracking_variants} potentially related links kept for review`:'';const exactRepeated=Number.isSafeInteger(data.exact_repeated_omitted)&&data.exact_repeated_omitted>0?`${data.exact_repeated_omitted} exact repeated links omitted`:'';const legacy=Number.isSafeInteger(data.tracking_equivalent_omitted)&&data.tracking_equivalent_omitted>0?`${data.tracking_equivalent_omitted} links were omitted by an earlier tracking comparison`:'';const nonOrganic=Number.isSafeInteger(data.non_organic_omitted)&&data.non_organic_omitted>0?`${data.non_organic_omitted} non-organic or untyped results omitted`:'';const ads=Number.isSafeInteger(data.advertisements_omitted)&&data.advertisements_omitted>0?String(data.advertisements_omitted)+' explicitly labelled ads omitted':'';const details=[unexamined,pageOmitted,omitted,rejected,nonOrganic,ads,duplicates,variants,exactRepeated,legacy].filter(Boolean).join('; ');return `${data.results_examined} examined${reported}${details?` (${details})`:data.limited?' (results limited)':''} · ${unavailable}${named}${data.provider==='freeserp'?(data.freshness_preferred===true?' · Provider ranked for recency; listing status is unverified':data.freshness_preferred===false?' · Provider default ranking; listing status is unverified':' · Ranking preference not recorded'):''}`;}
function observedRoleTarget(raw,base){try{const source=new URL(base),target=new URL(raw);return source.protocol==='https:' && target.protocol==='https:' && !target.username && !target.password && source.origin===target.origin && source.pathname===target.pathname && source.search===target.search && !!target.hash?target.href:null;}catch(_){return null;}}
function prepareObservedRole(title,target,employer){const form=document.querySelector('#manual-job-form'),fields=form.elements,occupied=['url','title','employer','location','requisition_id','description'].some(name=>fields[name].value.trim());if(occupied && (fields.url.value.trim()!==target || (fields.title.value.trim() && fields.title.value.trim()!==title) || (fields.employer.value.trim() && fields.employer.value.trim()!==employer))){notify('Finish or clear the current manual job before choosing another role.');return;}fields.url.value=target;if(!fields.title.value.trim())fields.title.value=title;if(!fields.employer.value.trim())fields.employer.value=employer;for(let section=form.closest('details');section;section=section.parentElement?.closest('details'))section.open=true;fields.title.focus();form.scrollIntoView();notify('Review the role, employer and current availability before adding this job.');}
function savedListingReinspection(job) {
  const button = element('button', 'Reinspect listing');
  button.type = 'button';
  button.addEventListener('click', async () => {
    button.disabled = true;
    const selectedAtStart = activeJobId;
    const workspace = document.querySelector('#workspace-pane');
    const viewAtStart = workspace.dataset.view;
    try {
      notify('Inspecting the saved listing in the background');
      const result = await runStandaloneListingInspection(job.canonical_url,{purpose:'reinspection',savedJob:job.id});
      if (result.review_only === true) return;
      if (result.saved?.id !== job.id) {
        notify('The inspection returned another listing. Review it before making changes.');
        return;
      }
      const row = state.jobs.find(item => item.job.id === job.id && item.job.canonical_url === job.canonical_url);
      if (!row) {
        notify('The saved listing changed during inspection. Open its current details.');
        return;
      }
      listingComparisons.set(row, result);
      if (activeJobId === job.id) showReinspectionPreview(document.querySelector('#selected-job'), result);
      if (activeJobId === selectedAtStart && workspace.dataset.view === viewAtStart) openJobDetails(job.id);
      else notify(`Inspection finished for ${job.title}.`);
    } catch (error) {
      notify(error.message);
      void offerListingRecovery(error.message);
    } finally {
      button.disabled = false;
    }
  });
  return button;
}
function showReinspectionPreview(container,result){const previous=result?.previous_description,proposed=typeof result?.job?.description==='string'?result.job.description:'',sectionText=typeof result?.job?.observed_section?.text==='string'?result.job.observed_section.text:'';if(result?.saved?.existing!==true || typeof previous?.text!=='string' || (!proposed.trim() && !sectionText.trim()) || (previous.text===proposed && previous.truncated!==true && (!sectionText.trim() || previous.text.trim()===sectionText.trim())))return;const details=element('details','','answer-draft'),summary=element('summary',`Compare inspected description: ${result.job.title||'listing'}`);details.append(summary,element('p','The saved description was not changed. The new text may be partial or belong to a different role; verify both against the original listing. This comparison is temporary and disappears when this view refreshes.','review-label'),element('strong',previous.truncated?'Saved description (first 30,000 bytes)':'Saved description'),element('p',previous.text||'No saved description.','reinspection-text'),element('strong','Newly inspected description'),element('p',proposed,'reinspection-text'));const oldLength=Array.from(previous.text).length,newLength=Array.from(proposed).length,muchShorter=previous.truncated!==true && oldLength>0 && newLength*2<oldLength;if(muchShorter)details.append(element('p',`The newly inspected text is less than half the length of the saved description (${newLength} versus ${oldLength} characters). Replacing it removes the saved text, including any missing duties or requirements.`,'review-label'));for(const warning of Array.isArray(result.job?.extraction_warnings)?result.job.extraction_warnings.slice(0,12):[]){if(typeof warning==='string' && warning.trim())details.append(element('p',warning,'review-label'));}const observed=result.job?.observed_section;if(typeof observed?.text==='string' && observed.text.trim()){const section=element('details','','answer-draft');section.append(element('summary',observed.truncated?'Observed page section (incomplete)':'Observed page section'),element('p','This is source text from the selected page section, not a verified job description. It can include hidden, repeated or unrelated content; compare it with the original page.','review-label'),element('p',observed.text,'reinspection-text'));if(observed.truncated===true)section.append(element('p','The page section was truncated and cannot be used as a replacement.','review-label'));else if(previous.truncated!==true && typeof result.inspection_task_id==='string' && observed.text.trim()!==previous.text.trim()){const useSection=element('button','Replace with observed section');useSection.type='button';useSection.addEventListener('click',async()=>{if(!window.confirm('Have you checked the entire observed section against the original listing? It may include unrelated or hidden text. Replacing the saved description invalidates the prepared packet and its approvals.'))return;useSection.disabled=true;try{await api('/api/listing-inspect/apply-description',{task_id:result.inspection_task_id,reviewed:true,source:'observed_section'});}catch(error){notify(error.message);useSection.disabled=false;return;}details.remove();try{await refresh();notify('Observed section saved. Reprepare affected materials and review duplicate matches.');}catch(error){notify('Observed section was saved, but the view could not refresh. Reload to see the updated listing.');}});section.append(useSection);}details.append(section);}if(previous.truncated===true){details.append(element('p','The saved description is too long to review here; replacement is unavailable.','review-label'));}else if(proposed.trim() && typeof result.inspection_task_id==='string' && previous.text!==proposed){const apply=element('button','Replace saved description');apply.type='button';apply.addEventListener('click',async()=>{if(!window.confirm(`Have you reviewed both descriptions against the original listing? ${muchShorter?'The new text is much shorter and may omit important details. ':''}Replacing the saved description invalidates the prepared packet and its approvals.`))return;apply.disabled=true;try{await api('/api/listing-inspect/apply-description',{task_id:result.inspection_task_id,reviewed:true});}catch(error){notify(error.message);apply.disabled=false;return;}details.remove();try{await refresh();notify('Description replaced. Reprepare affected materials and review duplicate matches.');}catch(error){notify('Description was replaced, but the view could not refresh. Reload to see the updated listing.');}});details.append(apply);}container.append(details);}
function showOtherRoles(card,result){if(result?.review_only===true||result?.job?.extraction!=='local_model')return;const roles=result?.job?.other_open_roles;if(result?.job?.other_roles_status!=='review'){card.append(element('p','Other roles could not be checked; review the original page.','review-label'));return;}if(!Array.isArray(roles)||!roles.length){card.append(element('p','No other roles were suggested; the model can miss vacancies.','footnote'));return;}const panel=element('div','','answer-draft');panel.append(element('p','Other role titles mentioned on this page may be closed, historical, or unrelated. Verify each on the original page; the model can also miss roles.','review-label'));for(const role of roles.slice(0,12)){if(typeof role!=='string'||!role.trim())continue;const button=element('button',`Search for ${role}`);button.type='button';button.addEventListener('click',()=>{const field=document.querySelector('#web-search input[name=query]');field.value=role;delete field.dataset.planDigest;delete field.dataset.planQuery;for(let section=field.closest?.('details');section;section=section.parentElement?.closest('details'))section.open=true;field.focus();notify('Review the search phrase and provider before searching');});panel.append(button);const assessment=Array.isArray(result.job.other_role_assessments)?result.job.other_role_assessments.find(item=>item?.title===role):null;const target=observedRoleTarget(assessment?.target_url,result.job.url);if(target){const inspect=element('button',`Inspect ${role}`);inspect.type='button';inspect.addEventListener('click',async()=>{inspect.disabled=true;try{notify('Inspecting selected role in the background');const inspected=await runStandaloneListingInspection(target);showReinspectionPreview(document.querySelector('#selected-job'),inspected);}catch(error){notify(error.message);void offerListingRecovery(error.message);}finally{inspect.disabled=false;}});panel.append(inspect);const review=element('button',`Review ${role} details`);review.type='button';review.addEventListener('click',()=>prepareObservedRole(role,target,result.job.employer||''));panel.append(review);}if(assessment && ['current','historical'].includes(assessment.status) && typeof assessment.evidence==='string' && assessment.evidence)panel.append(element('p',`Model suggests ${assessment.status}; cited page text: ${assessment.evidence} Verify that it applies to this role.`,'footnote'));}card.append(panel);}
function searchTitleNotice(searchTitle,result){const title=typeof result?.job?.title==='string'?result.job.title.trim():'';if(typeof searchTitle!=='string'||!title||searchTitle.trim().toLocaleLowerCase()===title.toLocaleLowerCase())return '';return ` Inspected page title: ${title.slice(0,200)}. Compare it with the search result; titles may differ or describe different roles.`;}
function showReviewOnlyRecovery(card,item,result){if(result?.review_only!==true)return;if(typeof result.job?.possible_closure_evidence==='string'&&result.job.possible_closure_evidence)card.append(element('p',`Possible closure wording: ${result.job.possible_closure_evidence}. Verify the role and current status on the original page.`,'review-label'));if(result.review_reason==='redirect'){card.append(element('p','The destination may describe a different role. Review both pages before entering the original job details.','review-label'));try{const original=new URL(item.url),destination=new URL(result.review_destination);if(original.protocol==='https:'&&destination.protocol==='https:'&&!original.username&&!original.password&&!destination.username&&!destination.password&&original.origin===destination.origin&&original.pathname!==destination.pathname){const link=element('a','Review redirected page');link.href=destination.href;link.target='_blank';link.rel='noopener noreferrer';card.append(link);}}catch{}const manual=element('button','Enter original job manually');manual.type='button';manual.addEventListener('click',()=>prepareObservedRole('',item.url,''));card.append(manual);return;}for(const warning of (Array.isArray(result.job?.extraction_warnings)?result.job.extraction_warnings:[]).slice(0,10))if(typeof warning==='string')card.append(element('p',warning,'review-label'));const title=result.job?.title,employer=result.job?.employer;if(typeof title!=='string'||!title.trim()||typeof employer!=='string'||!employer.trim())return;const button=element('button','Review extracted title and employer');button.type='button';button.addEventListener('click',()=>prepareObservedRole(title,item.url,employer));card.append(element('p','These extracted details are unverified and may not describe a vacancy. Check the original page before adding them.','review-label'),button);}
function sponsoredMarkerMessage(value){return value===true?'The provider marked this result as sponsored; this may refer to advertising or job sponsorship. Verify the listing.':'';}
/**
 * Renders one unverified search result and its review and selection controls.
 * @param {object} item Result with the exact URL, display text and provider reports.
 * @returns {HTMLElement} Result card bound to the supplied candidate.
 */
function webCandidate(item) {
  const card = element('article', '', 'web-candidate');
  const link = element('a', item.title);
  const label = element('label', '', 'candidate-select');
  const checkbox = document.createElement('input');
  checkbox.type = 'checkbox';
  checkbox.disabled = !candidateSelectionReady;
  checkbox.setAttribute('data-waypoint-candidate', item.url);
  checkbox.checked = selectedCandidates.has(item.url);
  checkbox.setAttribute('aria-label', `Select listing ${item.title}`);
  checkbox.addEventListener('change', () => {
    if (checkbox.checked) {
      if (selectedCandidates.size >= 100 && !selectedCandidates.has(item.url)) {
        checkbox.checked = false;
        notify('Select at most 100 listings per inspection run');
        return;
      }
      selectedCandidates.set(item.url, selectedWebCandidate(item));
    } else {
      selectedCandidates.delete(item.url);
    }
    queueCandidateSelectionSave();
    updateCandidateSelection();
  });
  label.append(checkbox, document.createTextNode(' Select for inspection'));
  link.href = item.url;
  link.target = '_blank';
  link.rel = 'noopener noreferrer';
  card.append(label, link, element('p', item.snippet));
  const sponsoredNotice = sponsoredMarkerMessage(item.provider_sponsored_marker);
  if (sponsoredNotice) card.append(element('p', sponsoredNotice, 'review-label'));
  if (item.possible_tracking_variant === true) {
    card.append(element('p', 'A similar link appeared earlier. Compare both listings before treating them as duplicates.', 'review-label'));
    try {
      const earlier = new URL(item.possible_tracking_variant_of);
      if (earlier.protocol === 'https:' && !earlier.username && !earlier.password) {
        const earlierLink = element('a', 'Open earlier link for comparison');
        earlierLink.href = earlier.href;
        earlierLink.target = '_blank';
        earlierLink.rel = 'noopener noreferrer';
        card.append(earlierLink);
      }
    } catch {}
  }
  if (Array.isArray(item.engines) && item.engines.length) {
    card.append(element('p', `Search engines reported by provider: ${item.engines.join(', ')}`, 'footnote'));
  }
  if (item.published_date) card.append(element('p', `Provider-reported page date: ${item.published_date}`, 'footnote'));
  if (item.indexed_date || item.alternative_indexed_dates?.length) {
    const dates = [item.indexed_date, ...(item.alternative_indexed_dates || [])].filter(Boolean).join(', ');
    card.append(element('p', `Provider-reported index captures: ${dates}. These do not confirm the job is still open.`, 'footnote'));
  }
  if (Array.isArray(item.alternative_published_dates) && item.alternative_published_dates.length) {
    card.append(element('p', `Other provider-reported dates: ${item.alternative_published_dates.join(', ')}. These dates may conflict; verify the listing.`, 'review-label'));
  }
  if (item.coverage_limited) card.append(element('p', 'Some search coverage or reports may be missing; check the search summary.', 'footnote'));
  if (item.engines_limited || item.dates_limited) {
    card.append(element('p', 'Provider engine or date lists exceeded inspection limits; additional entries may be omitted.', 'footnote'));
  }
  card.append(element('p', 'Unverified link; inspect or open the page and review before applying.', 'footnote'));

  const inspect = element('button', 'Inspect and add');
  const inspectionStatus = element('p', '', 'review-label');
  const inspectionActions = element('div');
  inspectionActions.hidden = true;
  inspectionStatus.setAttribute('role', 'status');
  inspectionStatus.setAttribute('aria-live', 'polite');
  inspect.type = 'button';
  inspect.addEventListener('click', () => inspectWebCandidate(card, item, inspect, inspectionStatus, inspectionActions));
  card.append(inspect, inspectionStatus, inspectionActions);

  const add = element('button', 'Enter details manually');
  add.type = 'button';
  add.addEventListener('click', () => {
    const form = document.querySelector('#manual-job-form');
    form.closest('details').open = true;
    const occupied = ['url', 'title', 'employer', 'location', 'requisition_id', 'description']
      .some(name => form.elements[name].value.trim());
    if (occupied && form.elements.url.value !== item.url) {
      notify('Finish or clear the current manual job before choosing another result.');
      form.scrollIntoView();
      return;
    }
    form.elements.url.value = item.url;
    if (!item.title_missing && !form.elements.title.value.trim()) form.elements.title.value = item.title;
    form.elements.employer.focus();
    form.scrollIntoView();
  });
  card.append(add);
  return card;
}

/**
 * Copies provider-reported context into a selection or inspection request.
 * @param {object} item Result presented to the user when they choose the link.
 * @returns {{url: string, title: string, search_context: object}} Exact candidate and its advisory context.
 */
function selectedWebCandidate(item) {
  return {
    url: item.url,
    title: item.title,
    search_context: {
      engines: Array.isArray(item.engines) ? item.engines : [],
      published_date: typeof item.published_date === 'string' ? item.published_date : '',
      indexed_date: typeof item.indexed_date === 'string' ? item.indexed_date : '',
      ...(Array.isArray(item.alternative_indexed_dates) && item.alternative_indexed_dates.length
        ? {alternative_indexed_dates: item.alternative_indexed_dates} : {}),
      alternative_published_dates: Array.isArray(item.alternative_published_dates) ? item.alternative_published_dates : [],
      engines_limited: item.engines_limited === true,
      dates_limited: item.dates_limited === true,
      coverage_limited: item.coverage_limited === true,
      provider_sponsored_marker: item.provider_sponsored_marker === true,
    },
  };
}

/**
 * Describes an inspection result that requires review before a listing can be saved.
 * @param {object} result Terminal receipt for a review-only inspection.
 * @returns {string} The reason and any warning about the inspected excerpts.
 */
function listingReviewOnlyMessage(result) {
  let message;
  switch (result.review_reason) {
    case 'redirect':
      message = 'The listing redirected to another page; nothing was saved. Verify the original job and destination before entering details manually.';
      break;
    case 'uncertain':
      message = 'Local AI could not confirm this is a vacancy; nothing was saved. Verify the page and use Enter details manually if appropriate.';
      break;
    default:
      message = 'Local AI suggests this may not be a vacancy; nothing was saved. Verify the page and use Enter details manually if appropriate.';
  }
  if (result.job?.classification_sampled === true) message += ' Classification used excerpts; omitted text may change its meaning.';
  return message;
}

/**
 * Starts and collects inspection for the selected result and updates its card.
 * @param {HTMLElement} card Result card that receives review controls.
 * @param {object} item Selected result with its exact URL and provider context.
 * @param {HTMLButtonElement} button Action disabled while inspection runs.
 * @param {HTMLElement} status Live status for that action.
 * @param {HTMLElement} actions Holds the open control for the latest confirmed result.
 * @returns {Promise<void>} Resolves after displaying completion or recovery.
 */
async function inspectWebCandidate(card, item, button, status, actions) {
  button.disabled = true;
  status.textContent = 'Inspecting listing…';
  try {
    const {url, search_context} = selectedWebCandidate(item);
    notify('Inspecting listing in the background');
    const result = await runStandaloneListingInspection(url,{context:search_context});
    let summary = 'Inspection finished; review the saved listing and its application route.';
    if (result.review_only === true) {
      summary = listingReviewOnlyMessage(result);
    } else if (result.saved?.existing) {
      summary = result.saved.observation_refreshed === true
        ? 'Already saved; matching listing observation refreshed. Review the current page.'
        : 'Already saved; observation was not refreshed. Review the existing listing and current page.';
    }
    if (result.review_only !== true && result.job?.classification_sampled === true) summary += ' Classification used excerpts; omitted text may change its meaning.';
    status.textContent = summary + searchTitleNotice(item.title, result);
    actions.replaceChildren();
    actions.hidden = true;
    const id = result.saved?.id;
    if (result.review_only !== true && typeof id === 'string' && id) {
      const open = element('button', 'Open saved job', 'button-secondary');
      open.type = 'button';
      const title = result.job?.title || item.title;
      open.setAttribute('aria-label', `Open saved job for ${title}`);
      open.addEventListener('click', async () => {
        const isCurrent = () => open.isConnected;
        try { await openConfirmedSavedJob(id, isCurrent); }
        catch (error) { if (isCurrent()) notify(error.message); }
      });
      actions.append(open);
      actions.hidden = false;
    }
    showReviewOnlyRecovery(card, item, result);
    showOtherRoles(card, result);
    showReinspectionPreview(card, result);
  } catch (error) {
    status.textContent = `Inspection did not finish: ${error.message}. Review the original link or try again.`;
    notify(error.message);
    void offerListingRecovery(error.message);
  } finally {
    button.disabled = false;
  }
}
let webSearchFollowing=false;
let webSearchSettledTask=null;
const quickSearchKey='waypoint-web-search';

/** @param {object|string} value Exact quick-search receipt or older task ID. @returns {object|null} Normalized receipt. */
function quickSearchReceipt(value){
 if(typeof value==='string'&&value.trim()&&!value.startsWith('web-search-'))return {task:value};
 if(typeof value?.task!=='string'||!value.task.trim())return null;
 if(!value.task.startsWith('web-search-')&&value.provider===undefined)return {task:value.task};
 if(typeof value.provider!=='string'||typeof value.query!=='string'||!value.query.trim()
   ||typeof value.preferFresh!=='boolean'||!(value.planDigest===null||typeof value.planDigest==='string'))return null;
 try{return {...value,provider:new URL(value.provider).href,query:value.query.trim()};}catch(_){return null;}
}

/** @returns {object|null} Exact saved query or legacy task-only pointer. */
function savedQuickSearch(){
 const raw=sessionStorage.getItem(quickSearchKey);if(!raw)return null;
 try{return quickSearchReceipt(JSON.parse(raw));}catch(_){return quickSearchReceipt(raw);}
}

/** @param {object} receipt Original search. @returns {object} Exact status request. */
function quickSearchScope(receipt){
 return {task_id:receipt.task,...(receipt.provider===undefined?{}:{provider:receipt.provider,query:receipt.query,prefer_fresh:receipt.preferFresh,plan_digest:receipt.planDigest})};
}

/** @param {object} a Original receipt. @param {object} b Current receipt. @returns {boolean} Exact query identity. */
function sameQuickSearch(a,b){
 return Boolean(a&&b&&['task','provider','query','preferFresh','planDigest'].every(key=>a[key]===b[key]));
}

/** @param {object} receipt Original receipt. @returns {void} Saves it before sending. */
function rememberQuickSearch(receipt){
 sessionStorage.setItem(quickSearchKey,receipt.provider===undefined?receipt.task:JSON.stringify(receipt));
}

/** @param {object} receipt Original receipt. @param {boolean} restorePrevious Whether admission never fetched. @returns {boolean} Whether it was retired. */
function clearQuickSearch(receipt,restorePrevious=false){
 if(!sameQuickSearch(receipt,savedQuickSearch()))return false;
 const previous=restorePrevious?quickSearchReceipt(receipt.previous):null;
 if(previous){rememberQuickSearch(previous);webSearchSettledTask=previous.task;}
 else sessionStorage.removeItem(quickSearchKey);
 return true;
}

/** @param {object} result Status or admission response. @param {object} receipt Original scope. @returns {boolean} Exact match. */
function quickSearchMatches(result,receipt){
 return receipt.provider===undefined||(result?.task_id===receipt.task&&result.provider===receipt.provider&&result.query===receipt.query
   &&result.prefer_fresh===receipt.preferFresh&&result.plan_digest===receipt.planDigest);
}

/** @param {object} pause Provider pause receipt. @returns {boolean} Whether it supplies the original bounded pause. */
function validQuickSearchPause(pause){
 return [429,503].includes(pause?.http_status)&&Number.isSafeInteger(pause.retry_at)&&typeof pause.from_retry_after==='boolean';
}

function formatWebProviderPause(pause) {
 const reason = pause?.http_status === 503 ? 'The search provider is temporarily unavailable.' : 'The search provider is rate limiting requests.';
 const retry = new Date(Number(pause?.retry_at) * 1000);
 if (!Number.isFinite(retry.getTime())) return reason + ' Choose another provider while it recovers.';
 if (retry.getTime() <= Date.now()) return reason + ' You can retry now.';
 return reason + ' Retry after ' + retry.toLocaleString() + ' or choose another provider.';
}
/**
 * Follows one exact quick search and renders its results or provider pause.
 * @param {object|string} value Original scoped receipt or legacy task ID.
 * @returns {Promise<void>} Resolves after rendering or when the receipt changes.
 * @throws {Error} An incomplete or uncertain status preserves the receipt.
 */
async function followWebSearch(value) {
 if(webSearchFollowing)return;
 const receipt=quickSearchReceipt(value);
 if(!receipt)throw new Error('Search receipt is incomplete');
 webSearchFollowing=true;
 const ownsTask=()=>sameQuickSearch(receipt,savedQuickSearch());
 try{
  const panel=document.querySelector('#web-search-results');
  const deadline=performance.now()+240000;
  let result;
  for(let attempt=0;attempt<240&&ownsTask();attempt++){
   const remaining=deadline-performance.now();if(remaining<=0)break;
   await new Promise(resolve=>setTimeout(resolve,Math.min(1000,remaining)));
   if(!ownsTask())return;
   if(performance.now()>=deadline)break;
   result=await api('/api/web-search/status',quickSearchScope(receipt));
   if(!ownsTask())return;
   if(!quickSearchMatches(result,receipt))throw new Error('Search status did not match the original query and provider');
   if(result?.status!=='running')break;
  }
  if(!ownsTask())return;
  if(!result||result.status==='running')throw new Error('Search is still running; recover the original results');
  if(result.status==='deferred'){
   if(!validQuickSearchPause(result.provider_pause))throw new Error('Search provider pause is incomplete');
   clearQuickSearch(receipt,true);
   panel.replaceChildren(element('p',formatWebProviderPause(result.provider_pause),'review-label'));
   return;
  }
  if (result?.status === 'failed') {
   clearQuickSearch(receipt);
   if (result.provider_stop?.pause) {
    panel.replaceChildren(element('p', formatWebProviderPause(result.provider_stop.pause), 'review-label'));
    if (result.provider_pause_storage_error) {
     panel.append(element('p', result.provider_pause_storage_error, 'review-label'));
    }
    return;
   }
   panel.replaceChildren(element('p',result.error||'Web search failed','review-label'));
   return;
  }
  if (result?.status !== 'complete' || !Array.isArray(result.data?.results)) {
   throw new Error('Search result is incomplete');
  }

  const data = result.data, total = data.results.length, pageSize = 40;
  function renderPage(page) {
   const start = page * pageSize, end = Math.min(start + pageSize, total);
   panel.replaceChildren(element('p', `${total} candidate links · ${searchCoverage(data)}.`));
   if (total === 0) {
    panel.append(element('p', 'The provider returned no candidates for this query. Try fewer terms, remove search operators, or use another provider.', 'review-label'));
   }
   if (total > pageSize) {
    const controls = element('div', '', 'multi-paging');
    const previous = element('button', 'Previous candidates');
    const next = element('button', 'Next candidates');
    previous.type = next.type = 'button';
    previous.disabled = start === 0;
    next.disabled = end === total;
    previous.addEventListener('click', () => renderPage(page - 1));
    next.addEventListener('click', () => renderPage(page + 1));
    controls.append(previous, element('span', `Candidates ${start + 1}–${end} of ${total}`), next);
    panel.append(controls);
   }
   for (const item of data.results.slice(start, end)) panel.append(webCandidate(item));
  }
  renderPage(0);
  webSearchSettledTask=receipt.task;
  if(receipt.provider!==undefined&&ownsTask())rememberQuickSearch({...receipt,previous:undefined,settled:true});
 } finally {
  webSearchFollowing = false;
 }
}

/**
 * Collects the selected search and offers an exact retry after interruption.
 * @param {object|string} value Original search receipt.
 * @param {HTMLButtonElement} submit Search form button.
 * @returns {Promise<HTMLButtonElement|undefined>} Recovery action if still needed.
 */
async function collectWebSearch(value,submit){
 const receipt=quickSearchReceipt(value);
 if(!receipt)return;
 try{await followWebSearch(receipt);}
 catch(error){
  const panel=document.querySelector('#web-search-results');
  const ownsTask=()=>sameQuickSearch(receipt,savedQuickSearch());
  if(!ownsTask())return;
  if(error.httpStatus===400&&error.message==='Web search not found')clearQuickSearch(receipt,true);
  panel.replaceChildren(element('p',error.message,'review-label'));
  if(ownsTask())return appendSearchTaskRetry(panel,'Recover search results',submit,ownsTask,()=>collectWebSearch(receipt,submit));
 }
}

/**
 * Recovers an unread query only when this tab has no earlier receipt.
 * @param {HTMLButtonElement} submit Search form button.
 * @returns {Promise<boolean>} True when an original result was available.
 */
async function recoverPendingWebSearch(submit){
 if(savedQuickSearch())return false;
 const pending=await api('/api/web-search/pending',{});
 if(pending?.task_id===null)return false;
 const receipt=quickSearchReceipt({task:pending?.task_id,...(pending?.task_id?.startsWith?.('web-search-')?{provider:pending.provider,query:pending.query,preferFresh:pending.prefer_fresh,planDigest:pending.plan_digest}:{})});
 if(!receipt)throw new Error('Pending search receipt is incomplete');
 if(savedQuickSearch())return false;
 rememberQuickSearch(receipt);
 document.querySelector('#web-search-results').replaceChildren(element('p','Resuming the pending search…'));
 await collectWebSearch(receipt,submit);
 return true;
}

/** @param {HTMLFormElement} form Search form. @returns {object} The original provider/query/plan choices. */
function quickSearchChoices(form){
 return {provider:new URL(form.elements.provider.value.trim()).href,query:form.elements.query.value.trim(),
  preferFresh:form.elements.prefer_fresh?.checked===true,planDigest:searchPlanBinding(form.elements.query)??null};
}

document.querySelector('#web-search').addEventListener('submit',async event=>{
 event.preventDefault();
 const form=event.currentTarget,button=form.querySelector('button');
 if(button.disabled)return;
 const panel=document.querySelector('#web-search-results');
 button.disabled=true;panel.replaceChildren(element('p','Searching…'));
 try{
  const choices=quickSearchChoices(form);
  let receipt=savedQuickSearch();
  if(receipt&&receipt.settled!==true&&webSearchSettledTask!==receipt.task){
   if(!sameQuickSearch(receipt,{task:receipt.task,...choices})){
    panel.replaceChildren(element('p','Recover the original search before starting a different query.','review-label'));
    const ownsTask=()=>sameQuickSearch(receipt,savedQuickSearch());
    appendSearchTaskRetry(panel,'Recover search results',button,ownsTask,()=>collectWebSearch(receipt,button));
    return;
   }
  }else{
   const previous=receipt?{...receipt,previous:undefined,settled:true}:undefined;
   receipt={task:'web-search-'+newDraftRequestId(),...choices,settled:false,previous};
   rememberQuickSearch(receipt);
   try{
    const result=await api('/api/web-search/start',{provider:receipt.provider,query:receipt.query,prefer_fresh:receipt.preferFresh,
      plan_digest:receipt.planDigest,request_id:receipt.task.slice('web-search-'.length)});
    if(result?.status==='deferred'&&quickSearchMatches(result,receipt)&&validQuickSearchPause(result.provider_pause)){
     clearQuickSearch(receipt,true);
     panel.replaceChildren(element('p',formatWebProviderPause(result.provider_pause),'review-label'));
     return;
    }
    if(result?.task_id!==receipt.task)throw new Error('Search start receipt did not match its request');
   }catch(error){
    if(error.httpStatus>=400&&error.httpStatus<500&&error.httpStatus!==408){clearQuickSearch(receipt,true);throw error;}
   }
  }
  await collectWebSearch(receipt,button);
 }catch(error){panel.replaceChildren(element('p',error.message,'review-label'));}
 finally{button.disabled=false;}
});

/** Restores this tab's exact earlier query before looking for another unread search. */
async function restoreWebSearch(){
 const button=document.querySelector('#web-search button');
 button.disabled=true;
 try{
  const saved=savedQuickSearch();
  if(saved){await collectWebSearch(saved,button);return;}
  try{await recoverPendingWebSearch(button);}
  catch(error){notify(`Could not check for a pending search: ${error.message}`);}
 }finally{button.disabled=false;}
}
void restoreWebSearch();

let webBatchRunning=false,webBatchReceipt=null,webBatchRetryGeneration=0;
let webBatchPage=0;
function repeatedCandidateDetails(data){const items=Array.isArray(data?.repeated_references)?data.repeated_references.slice(0,10):[];if(!items.length)return null;const total=Number.isSafeInteger(data.previously_seen)?data.previously_seen:items.length,box=element('details','','repeated-search-results');box.append(element('summary',`Repeated results: showing ${items.length} of ${total}`),element('p','These are exact URLs already found in an earlier search page. Search-engine labels are provider-reported; the listings remain unverified.','footnote'));for(const item of items){const engines=Array.isArray(item.engines)?item.engines.filter(x=>typeof x==='string').join(', '):'';box.append(element('p',`${item.title || 'Untitled'} · ${item.url || 'URL unavailable'}${engines?` · ${engines}`:''}${item.engines_limited?' · engine list limited':''}${item.published_date?` · ${item.published_date}`:''}${Array.isArray(item.alternative_published_dates)&&item.alternative_published_dates.length?` · other dates: ${item.alternative_published_dates.join(', ')}`:''}${item.dates_limited?' · date list limited':''}`,'footnote'));}return box;}
function renderWebBatch(batch){lastRenderedWebBatch=batch;const displayGroups=[...(Array.isArray(batch.priorGroups)?batch.priorGroups:[]),...batch.groups];if(Array.isArray(batch.priorGroups)&&batch.priorGroups.length){const seen=new Set();for(let i=0;i<displayGroups.length;i++){const group=displayGroups[i],data=group?.data;if(!data||!Array.isArray(data.results))continue;const unique=[],duplicates=[];for(const item of data.results){if(typeof item?.url==='string'&&seen.has(item.url))duplicates.push(item);else{unique.push(item);if(typeof item?.url==='string')seen.add(item.url);}}if(duplicates.length){const references=[...(Array.isArray(data.repeated_references)?data.repeated_references:[]),...duplicates],omitted=Math.max(0,references.length-100);displayGroups[i]={...group,data:{...data,results:unique,previously_seen:(Number.isSafeInteger(data.previously_seen)?data.previously_seen:0)+duplicates.length,repeated_references:references.slice(0,100),repeated_references_omitted:(Number.isSafeInteger(data.repeated_references_omitted)?data.repeated_references_omitted:0)+omitted}};}}}
 const {reportsByUrl,coverageLimited}=indexWebBatchReports(displayGroups,batch);

 /**
  * Adds bounded provider reports for this result's exact URL in search order.
  * @param {object} item Current web candidate returned by the provider.
  * @returns {object} Display candidate with its advisory search context.
  */
 function withReports(item){
  const merged={
   ...item,
   engines:Array.isArray(item.engines)?item.engines.slice(0,8):[],
   alternative_published_dates:Array.isArray(item.alternative_published_dates)?item.alternative_published_dates.slice(0,4):[],
   alternative_indexed_dates:Array.isArray(item.alternative_indexed_dates)?item.alternative_indexed_dates.slice(0,4):[],
   engines_limited:item.engines_limited===true,
   dates_limited:item.dates_limited===true,
   coverage_limited:item.coverage_limited===true || coverageLimited,
  };
  for(const report of reportsByUrl.get(item.url) || []){
   if(report.provider_sponsored_marker===true)merged.provider_sponsored_marker=true;
   mergeCandidateDates(merged,report,'indexed_date','alternative_indexed_dates');
   if(merged.title_missing===true && report.title_missing===false && typeof report.title==='string' && report.title.trim()){
    merged.title=report.title;
    merged.title_missing=false;
   }
   if((typeof merged.snippet!=='string' || !merged.snippet.trim()) && typeof report.snippet==='string' && report.snippet.trim())merged.snippet=report.snippet;
   for(const engine of Array.isArray(report.engines)?report.engines:[]){
    if(merged.engines.includes(engine))continue;
    if(merged.engines.length<8)merged.engines.push(engine);
    else merged.engines_limited=true;
   }
   mergeCandidateDates(merged,report,'published_date','alternative_published_dates');
   merged.engines_limited ||= report.engines_limited===true;
   merged.dates_limited ||= report.dates_limited===true;
  }
  return merged;
 }

 const panel=document.querySelector('#web-search-batch-results'),pageSize=40,total=displayGroups.reduce((n,group)=>n+(Array.isArray(group.data?.results)?group.data.results.length:0),0),pages=Math.max(1,Math.ceil(total/pageSize));
 webBatchPage=Math.min(webBatchPage,pages-1);const start=webBatchPage*pageSize,end=start+pageSize;panel.replaceChildren();
 const controls=element('div','','multi-paging'),previous=element('button','Previous candidates'),next=element('button','Next candidates');previous.type=next.type='button';previous.disabled=webBatchPage===0;next.disabled=webBatchPage+1>=pages;
 previous.addEventListener('click',()=>{webBatchPage--;renderWebBatch(batch);});next.addEventListener('click',()=>{webBatchPage++;renderWebBatch(batch);});controls.append(previous,element('span',`Candidates ${total?start+1:0}–${Math.min(end,total)} of ${total}`),next);panel.append(controls);if(batch.recovery)offerInterruptedSearchRetry(batch.recovery,batch.priorGroups,batch.task);if(Array.isArray(batch.priorGroups)&&batch.priorGroups.length)panel.append(element('p','Earlier results are retained with the search when secure history saving succeeds. Exact repeated links are grouped; similar links can still represent the same or different jobs.','footnote'));
 const pageCandidates=[];let offset=0;for(const group of displayGroups){const items=Array.isArray(group.data?.results)?group.data.results:[],visible=items.slice(Math.max(0,start-offset),Math.max(0,end-offset)).map(withReports);offset+=items.length;pageCandidates.push(...visible);if(!group.error && !visible.length && items.length)continue;panel.append(element('h4',`Search: ${group.query} · page ${group.page || 1}`));if(group.error){panel.append(element('p',group.error,'review-label'));continue;}const data=group.data;panel.append(element('p',`${data.results.length} new candidates · ${searchCoverage(data)}${data.previously_seen?` · ${data.previously_seen} already seen`:''}`,'footnote'));for(const item of visible)panel.append(webCandidate(item));const repeated=repeatedCandidateDetails(data);if(repeated)panel.append(repeated);}const selectPage=element('button','Select this page'),clear=element('button','Clear selected listings');selectPage.type=clear.type='button';selectPage.disabled=!candidateSelectionReady || pageCandidates.length===0;clear.disabled=!candidateSelectionReady || selectedCandidates.size===0;selectPage.addEventListener('click',()=>{let omitted=0;for(const item of pageCandidates){if(selectedCandidates.has(item.url))continue;if(selectedCandidates.size>=100){omitted++;continue;}selectedCandidates.set(item.url,selectedWebCandidate(item));}queueCandidateSelectionSave();renderWebBatch(batch);updateCandidateSelection();if(omitted)notify(`${omitted} listings were not selected; the inspection limit is 100.`);});clear.addEventListener('click',()=>{selectedCandidates.clear();queueCandidateSelectionSave();renderWebBatch(batch);updateCandidateSelection();});controls.append(selectPage,clear);if(selectedCandidates.size)panel.append(element('p','Reports arriving after selection are not added automatically. Clear and reselect a listing to include them.','footnote'));
}
function unfinishedWebSearchQueries(result){
 if(!(result?.recovered_partial || result?.status==='complete' || result?.status==='failed') || !Array.isArray(result.plan) || result.plan.length>50)return [];
 const history=Array.isArray(result.history)?result.history:[],done=new Set(history.filter(item=>item && item.data && !item.error && typeof item.query==='string' && Number.isInteger(item.page)).map(item=>JSON.stringify([item.query,item.page]))),queries=[];
 for(const item of result.plan){if(!item || typeof item.query!=='string' || !item.query.trim() || item.query.length>500 || !Number.isInteger(item.page) || item.page<1 || item.page>5)return [];if(!done.has(JSON.stringify([item.query,item.page])) && !queries.includes(item.query))queries.push(item.query);}
 return queries.length<=10?queries:[];
}
function offerInterruptedSearchRetry(result, priorGroups = [], sourceTask = null) {
 const queries = unfinishedWebSearchQueries(result);
 if (!queries.length) return;
 const panel = document.querySelector('#web-search-batch-results');
 const button = element('button', 'Prepare unfinished searches');
 const savedProvider = typeof result.provider === 'string' && result.provider.length <= 2048 &&
  !/[\x00-\x1f\x7f]/.test(result.provider) ? result.provider : null;
 button.type = 'button';
 button.addEventListener('click', () => {
  const form = document.querySelector('#web-search-batch');
  const entered = form.elements.queries.value.split(/\r?\n/).map(q => q.trim()).filter(Boolean);
  const original = [...new Set(result.plan.map(item => item.query))];
  if (entered.length && JSON.stringify(entered) !== JSON.stringify(original)) {
   notify('Clear or save the current search phrases before preparing the unfinished searches.');
   return;
  }
  const successful = (Array.isArray(result.history) ? result.history : [])
   .filter(item => item && item.data && !item.error);
  const done = new Set(successful.map(item => JSON.stringify([item.query, item.page])));
  const plan = result.plan.filter(item => !done.has(JSON.stringify([item.query, item.page])))
   .map(item => ({query: item.query, page: item.page}));
  const previous = [...priorGroups, ...successful];
  form.elements.queries.value = queries.join('\n');
  form.elements.pages.value = String(Math.max(...plan.map(item => item.page)));
  form._waypointRetry = {
   queries: form.elements.queries.value, pages: form.elements.pages.value,
   plan, priorGroups: previous, sourceTask,
  };
  const provider = document.querySelector('#web-search').elements;
  if (savedProvider) provider.provider.value = savedProvider;
  if (provider.prefer_fresh && typeof result.prefer_fresh === 'boolean') {
   provider.prefer_fresh.checked = result.prefer_fresh;
  }
  form.elements.queries.focus();
  notify('Review the provider and unfinished pages before searching. Editing the phrases or page count starts a new search.');
 });
 panel.append(
  element('p', savedProvider ? `Previous provider: ${savedProvider}` : 'The previous provider was not saved.', 'footnote'),
  element('p', 'Retry failed or unfinished pages and keep the earlier results.', 'footnote'),
  button
 );
}

/**
 * Indexes repeated reports once for the current batch's visible page.
 * @param {object[]} groups Current and retained search pages in display order.
 * @param {object} batch Current search and its optional recovery result.
 * @returns {{reportsByUrl: Map<string, object[]>, coverageLimited: boolean}} Provider reports and shared coverage.
 */
function indexWebBatchReports(groups,batch){
 const reportsByUrl=new Map();
 const recovery=batch.recovery;
 let coverageLimited=batch.inProgress===true || recovery?.recovered_partial===true
  || recovery?.cancelled===true || recovery?.status==='failed'
  || recovery?.limit_reached===true || recovery?.coverage?.unattempted_pages>0;
 for(const {data,error} of groups){
  coverageLimited ||= Boolean(error || data?.limited===true || data?.repeated_references_omitted>0
   || !Number.isSafeInteger(data?.unresponsive_engines) || data.unresponsive_engines!==0);
  for(const report of Array.isArray(data?.repeated_references)?data.repeated_references:[]){
   const url=report?.url;
   if(typeof url!=='string')continue;
   const previous=reportsByUrl.get(url);
   if(previous)previous.push(report);
   else reportsByUrl.set(url,[report]);
  }
 }
 return {reportsByUrl,coverageLimited};
}

/**
 * Adds distinct dates in report order within the candidate's visible limit.
 * @param {object} candidate Candidate whose date evidence is being assembled.
 * @param {object} report Provider's repeated report for that candidate.
 * @param {string} primary Field holding the primary date.
 * @param {string} alternatives Field holding up to four other dates.
 * @returns {void} Updates the candidate fields and date-limit indicator.
 */
function mergeCandidateDates(candidate,report,primary,alternatives){
 const dates=Array.isArray(report[alternatives])?report[alternatives]:[];
 for(const date of [report[primary],...dates]){
  if(!date || date===candidate[primary] || candidate[alternatives].includes(date))continue;
  if(!candidate[primary])candidate[primary]=date;
  else if(candidate[alternatives].length<4)candidate[alternatives].push(date);
  else candidate.dates_limited=true;
 }
}

function webBatchSummary(result,prefix=''){if(result.recovered_partial)return `${prefix}Search was interrupted: ${result.processed} of ${result.total} requested pages were saved. Another request may have been in progress. Links remain unverified.`;const c=result.coverage;const outcome=result.status==='failed'?'stopped unexpectedly':result.cancelled?'stopped':c?.unattempted_pages>0?'stopped early':'finished';const pages=n=>n===1?'page':'pages';let text=`${prefix}Search ${outcome}: ${Number.isSafeInteger(c?.attempted_pages)?c.attempted_pages:result.processed} of ${result.total} pages attempted.`;if(c){text+=` ${c.succeeded_pages} succeeded, ${c.failed_pages} failed, ${c.unattempted_pages} not attempted.`;if(c.fetched_unreported_pages)text+=` ${c.fetched_unreported_pages} fetched ${pages(c.fetched_unreported_pages)} could not be delivered.`;if(c.limited_pages)text+=` ${c.limited_pages} ${pages(c.limited_pages)} had limited results.`;if(c.pages_with_unresponsive_engines)text+=` ${c.pages_with_unresponsive_engines} ${pages(c.pages_with_unresponsive_engines)} reported unavailable engines.`;if(c.pages_with_unknown_engine_availability)text+=` ${c.pages_with_unknown_engine_availability} ${pages(c.pages_with_unknown_engine_availability)} did not report engine availability.`;}if(result.limit_reached)text+=' Reached the search history limit.';if(result.history_saved===false)text+=' Search history could not be saved for restart recovery.';if(result.error)text+=` ${result.error}.`;if(result.provider_stop?.pause)text+=' '+formatWebProviderPause(result.provider_stop.pause);return text+' Links remain unverified.';}
let webBatchStorageWarning=false;
const webBatchKey='waypoint-web-search-batch';

/** @param {object|string} value Stored batch receipt or legacy task. @returns {object|null} Exact task and optional digest. */
function webBatchReference(value){
 if(typeof value==='string')value={task:value};
 if(typeof value?.task!=='string'||!value.task.trim())return null;
 if(value.task.startsWith('web-batch-')&&!/^[0-9a-f]{64}$/.test(value.digest||''))return null;
 return {task:value.task,...(typeof value.digest==='string'?{digest:value.digest}:{})};
}

/** @returns {object|null} Original locally saved batch reference. */
function savedWebBatchReference(){
 try{return webBatchReference(JSON.parse(sessionStorage.getItem(webBatchKey)||'null'));}
 catch(error){if(!webBatchStorageWarning){webBatchStorageWarning=true;notify('Browser session recovery is unavailable; checking the backend for search progress.');}return null;}
}

/** @param {object} a Original batch. @param {object} b Current batch. @returns {boolean} Exact reference match. */
function sameWebBatchReference(a,b){
 return Boolean(a&&b&&a.task===b.task&&a.digest===b.digest);
}

/** @param {object|string} value Original batch reference. @returns {boolean} Whether the tab receipt was saved. */
function rememberWebBatch(value){
 const receipt=webBatchReference(value);if(!receipt)return false;
 try{sessionStorage.setItem(webBatchKey,JSON.stringify({...receipt,groups:[]}));return true;}
 catch(error){if(!webBatchStorageWarning){webBatchStorageWarning=true;notify('Browser session recovery is unavailable; search can continue and backend recovery may still be available.');}return false;}
}

/** @param {object} receipt Original batch. @returns {boolean} Whether its exact stored reference was retired. */
function clearWebBatchCursor(receipt){
 if(!sameWebBatchReference(receipt,savedWebBatchReference()))return false;
 try{sessionStorage.removeItem(webBatchKey);return true;}catch(_){return false;}
}

/** @param {object} receipt Original batch. @returns {object} Scoped status or cancellation parameters. */
function webBatchScope(receipt){
 return {task_id:receipt.task,...(receipt.digest===undefined?{}:{request_digest:receipt.digest})};
}

/**
 * Computes the exact versioned batch digest without transmitting the full
 * ordered plan again on every status read.
 * @param {object} input Normalized provider, ordered query/page pairs and preferences.
 * @returns {Promise<string>} SHA-256 of the canonical ordered array.
 */
async function webBatchRequestDigest(input){
 const bytes=await crypto.subtle.digest('SHA-256',new TextEncoder().encode(JSON.stringify([
  'waypoint-web-batch-v1',input.provider,input.pairs,input.preferFresh,input.retrySource??null,input.planDigest??null
 ])));
 return Array.from(new Uint8Array(bytes),byte=>byte.toString(16).padStart(2,'0')).join('');
}

/** @param {object} page Delivered batch page. @returns {boolean} Whether its result or failure is accounted for. */
function validWebBatchPage(page){
 return typeof page?.query==='string'&&Boolean(page.query.trim())&&Number.isSafeInteger(page.page)&&page.page>=1&&page.page<=5
  &&(typeof page.error==='string')!==Array.isArray(page.data?.results);
}

/** @param {object} pending Exact pending response. @returns {object[]} Initial delivered pages, or an empty cursor. */
function webBatchPendingGroups(pending){
 return Array.isArray(pending?.history)&&pending.history.length<=50&&pending.history.every(validWebBatchPage)
  ?pending.history.map(item=>({query:item.query,page:item.page,data:item.data,error:item.error})):[];
}

/** @param {object} pending Exact pending reply. @returns {object[]} Validated earlier page summaries. */
function webBatchPriorGroups(pending){
 return Array.isArray(pending?.prior_history)&&pending.prior_history.every(validWebBatchPage)?pending.prior_history:[];
}

/** @param {object} result Status reply. @param {object} batch Original batch and delivered groups. @returns {void} Rejects incomplete or mismatched status. */
function validateScopedWebBatchResult(result,batch){
 if(batch.digest===undefined)return;
 if(result?.task_id!==batch.task||result.request_digest!==batch.digest)throw new Error('Batch search status did not match the original request plan');
 if(result.status==='deferred'){
  if(!validQuickSearchPause(result.provider_pause))throw new Error('Search provider pause is incomplete');
  return;
 }
 if(!['running','complete','failed'].includes(result.status)||!Number.isSafeInteger(result.processed)||!Number.isSafeInteger(result.total)
  ||result.total<1||result.total>50||result.processed<batch.groups.length||result.processed>result.total)throw new Error('Batch search status is incomplete');
 if(result.prior_history!==undefined&&(!Array.isArray(result.prior_history)||!result.prior_history.every(validWebBatchPage)))throw new Error('Earlier batch search history is incomplete');
 if(Array.isArray(result.history)){
  if(result.history.length!==result.processed||!result.history.every(validWebBatchPage))throw new Error('Batch search history is incomplete');
  if(batch.groups.some((group,index)=>group.query!==result.history[index]?.query||group.page!==result.history[index]?.page))throw new Error('Batch search history changed its delivered page order');
 }else if(result.status!=='running')throw new Error('Batch search terminal history is incomplete');
 else if(result.query!==undefined){
  if(result.processed!==batch.groups.length+1||!validWebBatchPage(result))throw new Error('Batch search page acknowledgement is incomplete');
 }else if(result.processed!==batch.groups.length)throw new Error('Batch search progress is incomplete');
}

/**
 * Follows one batch with bounded status reads and exact page acknowledgement.
 * @param {object} batch Original reference and received groups.
 * @returns {Promise<void>} Resolves after terminal settlement or view replacement.
 */
async function followWebBatch(batch){
 if(webBatchRunning)return;
 const receipt=webBatchReference(batch);
 if(!receipt)throw new Error('Batch search receipt is incomplete');
 const previous=savedWebBatchReference();
 if(previous&&!sameWebBatchReference(previous,receipt))throw new Error('Recover the original search batch first');
 const stored=previous?true:rememberWebBatch(receipt);
 webBatchRunning=true;webBatchReceipt=receipt;batch.inProgress=true;
 const owns=()=>sameWebBatchReference(receipt,webBatchReceipt)&&(!stored||sameWebBatchReference(receipt,savedWebBatchReference()));
 const stop=document.querySelector('#web-search-batch-cancel'),status=document.querySelector('#web-search-batch-status');
 stop.hidden=false;
 const asGroup=item=>({query:item.query,page:item.page,data:item.data,error:item.error});
 try{
  let rendered=Boolean(batch.groups.length||batch.priorGroups?.length);
  if(rendered)renderWebBatch(batch);
  const deadline=performance.now()+240000;
  for(let attempt=0;attempt<240&&owns();attempt++){
   const remaining=deadline-performance.now();if(remaining<=0)break;
   await new Promise(resolve=>setTimeout(resolve,Math.min(1000,remaining)));
   if(!owns())return;
   if(performance.now()>=deadline)break;
   const result=await api('/api/web-search/batch-status',{...webBatchScope(receipt),acknowledged:batch.groups.length});
   if(!owns())return;
   validateScopedWebBatchResult(result,batch);
   if(result.status==='deferred'){
    batch.inProgress=false;clearWebBatchCursor(receipt);
    status.textContent=formatWebProviderPause(result.provider_pause);return;
   }
   const hasPrior=Array.isArray(result.prior_history);
   if(hasPrior)batch.priorGroups=result.prior_history;
   const hasHistory=Array.isArray(result.history);
   if(hasHistory)batch.groups=result.history.map(asGroup);
   else if(result.query)batch.groups.push(asGroup(result));
   if(result.status==='complete'||result.status==='failed'){
    batch.inProgress=false;clearWebBatchCursor(receipt);
    status.textContent=webBatchSummary(result);renderWebBatch({...batch,recovery:result});
    return;
   }
   status.textContent=`${result.processed} of ${result.total} search pages attempted.`;
   if(!rendered||hasPrior||hasHistory||result.query){renderWebBatch(batch);rendered=true;}
  }
  if(owns())throw new Error('Batch search is still running; resume its original progress');
 }finally{webBatchRunning=false;webBatchReceipt=null;stop.hidden=true;}
}

/** @param {object} batch Original batch. @param {HTMLElement} submit Associated submit control. @returns {Promise<boolean>} True when collected. */
async function collectWebBatch(batch,submit){
 const generation=++webBatchRetryGeneration,receipt=webBatchReference(batch);
 try{await followWebBatch(batch);return true;}
 catch(error){
  const saved=savedWebBatchReference();
  if(generation!==webBatchRetryGeneration||saved&&!sameWebBatchReference(saved,receipt))return false;
  if(error.httpStatus===400&&error.message==='Batch web search not found'){
   clearWebBatchCursor(receipt);document.querySelector('#web-search-batch-status').textContent=error.message;notify(error.message);return false;
  }
  const status=document.querySelector('#web-search-batch-status');
  status.replaceChildren(element('p',error.message,'review-label'));
  const owns=()=>{const current=savedWebBatchReference();return generation===webBatchRetryGeneration&&(!current||sameWebBatchReference(receipt,current));};
  appendSearchTaskRetry(status,'Resume search progress',submit,owns,async()=>{await collectWebBatch(batch,submit);return status.querySelector('button');});
  return false;
 }
}

document.querySelector('#web-search-batch').addEventListener('submit',async event=>{
 event.preventDefault();if(webBatchRunning)return;
 const form=event.currentTarget,button=form.querySelector('button[type=submit]');
 if(button.disabled)return;
 button.disabled=true;webBatchRetryGeneration++;
 try{
  const old=savedWebBatchReference();
  if(old){await collectWebBatch({...old,groups:[]},button);return;}
  const queries=form.elements.queries.value.split(/\r?\n/).map(query=>query.trim()).filter(Boolean);
  if(!queries.length||queries.length>10)throw new Error('Enter 1 to 10 search phrases');
  const providerForm=document.querySelector('#web-search'),provider=new URL(providerForm.elements.provider.value.trim()).href;
  const preferFresh=providerForm.elements.prefer_fresh?.checked===true,pages=Number(form.elements.pages.value);
  if(!Number.isInteger(pages)||pages<1||pages>5)throw new Error('Choose 1 to 5 pages per phrase');
  const retry=form._waypointRetry,page_plan=retry&&retry.queries===form.elements.queries.value&&retry.pages===form.elements.pages.value?retry.plan:undefined;
  const retrySource=page_plan&&typeof retry.sourceTask==='string'?retry.sourceTask:null,planDigest=searchPlanBinding(form.elements.queries)??null;
  const pairs=page_plan?page_plan.map(item=>[item.query,item.page]):Array.from({length:pages},(_,index)=>queries.map(query=>[query,index+1])).flat();
  const digest=await webBatchRequestDigest({provider,pairs,preferFresh,retrySource,planDigest});
  const requestId=newDraftRequestId(),receipt={task:'web-batch-'+requestId,digest};
  rememberWebBatch(receipt);
  try{
   const started=await api('/api/web-search/batch-start',{provider,queries,pages,prefer_fresh:preferFresh,plan_digest:planDigest,
    ...(page_plan?{page_plan,...(retrySource?{retry_source_task:retrySource}:{})}:{}),request_id:requestId,request_digest:digest});
   if(started?.task_id!==receipt.task||started.request_digest!==digest)throw new Error('Batch search start reply did not match its request');
   if(started.status==='deferred'){
    if(!validQuickSearchPause(started.provider_pause))throw new Error('Search provider pause is incomplete');
    clearWebBatchCursor(receipt);document.querySelector('#web-search-batch-status').textContent=formatWebProviderPause(started.provider_pause);return;
   }
   if(started.checkpoint_saved===false)notify('Search started. Restart recovery is unavailable for this workspace.');
  }catch(error){
   if(error.httpStatus>=400&&error.httpStatus<500&&error.httpStatus!==408){clearWebBatchCursor(receipt);throw error;}
  }
  form._waypointRetry=null;webBatchPage=0;
  await collectWebBatch({...receipt,groups:[],priorGroups:page_plan?retry.priorGroups:[]},button);
 }catch(error){notify(error.message);}finally{button.disabled=false;}
});
document.querySelector('#web-search-batch-cancel').addEventListener('click',async()=>{try{if(webBatchReceipt)await api('/api/web-search/batch-cancel',webBatchScope(webBatchReceipt));}catch(error){notify(error.message);}});

/** Restores the exact saved batch, or the current backend receipt when none is saved. */
async function recoverWebBatch(retry=true){
 const button=document.querySelector('#web-search-batch button[type=submit]');
 if(button)button.disabled=true;
 try{
  let pending=savedWebBatchReference();
  if(pending){
   const batch={...pending,groups:[]};
   // Read only matching pending metadata for prior pages; never substitute an unrelated task.
   try{
    const current=await api('/api/web-search/batch-pending',{});
    if(current?.active&&sameWebBatchReference(pending,webBatchReference({task:current.task_id,digest:current.request_digest}))){
     batch.priorGroups=webBatchPriorGroups(current);
     batch.groups=webBatchPendingGroups(current);
    }
    else if(current?.last&&sameWebBatchReference(pending,webBatchReference({task:current.last.task_id,digest:current.last.result?.request_digest})))batch.priorGroups=webBatchPriorGroups(current.last.result);
   }catch(error){notify('Earlier search results could not be loaded yet; reconnecting to the search.');}
   const collected=await collectWebBatch(batch,button);
   if(!collected&&retry&&!savedWebBatchReference())return recoverWebBatch(false);
  }else{
   const current=await api('/api/web-search/batch-pending',{});
   if(current?.active){
    pending=webBatchReference({task:current.task_id,digest:current.request_digest});
    if(!pending)throw new Error('Pending batch search receipt is incomplete');
    await collectWebBatch({...pending,groups:webBatchPendingGroups(current),priorGroups:webBatchPriorGroups(current)},button);
   }else if(current?.last){
    const result=current.last.result,receipt=webBatchReference({task:current.last.task_id,digest:result?.request_digest});
    if(!receipt)throw new Error('Saved batch search receipt is incomplete');
    validateScopedWebBatchResult(result,{...receipt,groups:[]});
    renderWebBatch({...receipt,groups:result.history||[],priorGroups:webBatchPriorGroups(result),recovery:result});
    document.querySelector('#web-search-batch-status').textContent=webBatchSummary(result,'Previous ');
   }
  }
 }catch(error){notify(error.message);}finally{if(button)button.disabled=false;}
}
void recoverWebBatch();

function saveCandidateBatch(){if(candidateBatch)sessionStorage.setItem('waypoint-candidate-batch',JSON.stringify(candidateBatch));else sessionStorage.removeItem('waypoint-candidate-batch');}
function renderCandidateBatch() {
  const stop = document.querySelector('#candidate-batch-stop');
  const status = document.querySelector('#candidate-batch-status');
  stop.hidden = !candidateBatch;
  stop.disabled = Boolean(candidateBatch?.stop);
  if (candidateBatch) {
    const {index, items, stop: stopping, events} = candidateBatch;
    status.textContent = index + ' of ' + items.length + ' listings processed'
      + (stopping ? ' · stopping after the current page' : '') + '.';
    renderCandidateBatchEvents(events, !candidateBatchRunning);
  }
  updateCandidateSelection();
}

const listingInspectionKey='waypoint-listing-inspection';
let listingInspectionFollowing=false;

/** @param {object|string} value Saved inspection receipt or older task ID. @returns {object|null} Its normalized receipt. */
function listingInspectionReceipt(value) {
  if(typeof value==='string'&&value.trim()&&!value.startsWith('listing-inspection-'))return {task:value};
  if(typeof value?.task!=='string'||!value.task.trim())return null;
  if(!value.task.startsWith('listing-inspection-')&&value.url===undefined)return {task:value.task};
  if(typeof value.url!=='string'||!['standalone','reinspection','queue'].includes(value.purpose)
    ||(value.purpose==='reinspection'?(typeof value.savedJob!=='string'||!value.savedJob.trim()):value.savedJob!==null))return null;
  try{return {...value,url:new URL(value.url).href};}catch(_){return null;}
}

/** @returns {object|null} Original standalone inspection or legacy task-only pointer. */
function savedListingInspectionReceipt() {
  const raw=sessionStorage.getItem(listingInspectionKey);
  if(!raw)return null;
  try{return listingInspectionReceipt(JSON.parse(raw));}catch(_){return listingInspectionReceipt(raw);}
}

/** @param {object} receipt Original inspection. @returns {object} Its scoped status or discard request. */
function listingInspectionStatusScope(receipt) {
  return {task_id:receipt.task,...(receipt.url===undefined?{}:{requested_url:receipt.url,purpose:receipt.purpose,saved_job_id:receipt.savedJob})};
}

/** @param {object} pending Server pending reply. @returns {object|null} Its original task and caller. */
function pendingListingInspectionReceipt(pending) {
  if(pending?.task_id===null)return null;
  const receipt=listingInspectionReceipt({task:pending?.task_id,...(pending?.task_id?.startsWith?.('listing-inspection-')?{url:pending.requested_url||pending.url,purpose:pending.purpose,savedJob:pending.saved_job_id}:{})});
  if(!receipt)throw new Error('Pending listing inspection receipt is incomplete');
  return receipt;
}

/** @param {object} first Original receipt. @param {object} second Current receipt. @returns {boolean} Exact receipt identity. */
function sameListingInspectionReceipt(first,second) {
  return Boolean(first&&second&&['task','url','purpose','savedJob'].every(key=>first[key]===second[key]));
}

/** @param {object} receipt Original scope. @returns {void} Saves it before admission. */
function rememberListingInspection(receipt) {
  sessionStorage.setItem(listingInspectionKey,receipt.url===undefined?receipt.task:JSON.stringify(receipt));
}

/** @param {string} url Original selected URL. @param {object} choices Original purpose, saved job and attribution. @returns {object} Stable receipt. */
function newListingInspectionReceipt(url,{purpose='standalone',savedJob=null,context=null}={}) {
  return {task:'listing-inspection-'+newDraftRequestId(),url:new URL(url).href,purpose,savedJob,context:context??null};
}

/** @param {object} receipt Preallocated request. @returns {Promise<void>} Checks the exact admission acknowledgement. */
async function admitListingInspection(receipt) {
  const started=await api('/api/listing-inspect/start',{url:receipt.url,purpose:receipt.purpose,saved_job_id:receipt.savedJob,
    search_context:receipt.context,request_id:receipt.task.slice('listing-inspection-'.length)});
  if(started?.task_id!==receipt.task)throw new Error('Listing inspection start reply did not match its request');
}

/**
 * Collects one exact inspection without changing either caller's storage.
 * @param {object} receipt Original task and scope.
 * @param {() => boolean} stillActive Whether the caller still owns this view.
 * @returns {Promise<object|null>} Terminal validated result or null after closure.
 * @throws {Error} Uncertain, mismatched or incomplete status preserves the receipt.
 */
async function collectListingInspection(receipt,stillActive=()=>true) {
  const deadline=performance.now()+240000;
  for(let attempt=0;attempt<240&&stillActive();attempt++){
    const remaining=deadline-performance.now();if(remaining<=0)break;
    await new Promise(resolve=>setTimeout(resolve,Math.min(1000,remaining)));
    if(!stillActive())return null;
    if(performance.now()>=deadline)break;
    const result=await api('/api/listing-inspect/status',listingInspectionStatusScope(receipt));
    if(!stillActive())return null;
    if(receipt.url!==undefined&&(result?.task_id!==receipt.task||result.requested_url!==receipt.url||result.purpose!==receipt.purpose||result.saved_job_id!==receipt.savedJob))throw new Error('Listing inspection status did not match the original URL and caller');
    if(result?.status==='running')continue;
    if(!['complete','failed'].includes(result?.status))throw new Error('Listing inspection status is incomplete');
    if(result.status==='complete'&&result.review_only!==true&&(typeof result.saved?.id!=='string'||!result.saved.id))throw new Error('Saved listing result is incomplete');
    return result;
  }
  if(stillActive())throw new Error('Listing inspection is still running; resume to check the original status');
  return null;
}

/**
 * Starts or resumes a standalone listing inspection without replacing a prior receipt.
 * @param {string} url Selected listing URL.
 * @param {object} choices Original caller and optional search attribution.
 * @returns {Promise<object>} Validated terminal inspection.
 */
async function runStandaloneListingInspection(url,choices={}) {
  if(listingInspectionFollowing)throw new Error('A listing inspection is already being followed');
  listingInspectionFollowing=true;
  try{
    const desired=new URL(url).href;
    let receipt=savedListingInspectionReceipt();
    if(receipt&&(receipt.url!==desired||receipt.purpose!==(choices.purpose||'standalone')
      ||receipt.savedJob!==(choices.savedJob??null)||JSON.stringify(receipt.context??null)!==JSON.stringify(choices.context??null)))throw new Error('Recover the original listing inspection first');
    if(!receipt){
      receipt=newListingInspectionReceipt(desired,choices);
      rememberListingInspection(receipt);
      try{await admitListingInspection(receipt);}
      catch(error){
        if(error.httpStatus>=400&&error.httpStatus<500&&error.httpStatus!==408){clearListingInspectionReference(receipt);throw error;}
      }
    }
    const result=await followListingInspection(receipt,()=>sameListingInspectionReceipt(receipt,savedListingInspectionReceipt()));
    if(!result)throw new Error('Listing inspection destination changed');
    return result;
  }finally{listingInspectionFollowing=false;}
}

/**
 * Inspects selected search results in saved order and collects the exact pending task for each.
 * @returns {Promise<void>} Resolves after finishing, stopping or displaying a recoverable pause.
 */
async function runCandidateBatch() {
  if (!candidateBatch || candidateBatchRunning) return;
  const batch = candidateBatch;
  candidateBatchRunning = true;
  let dashboardChanged = false;
  let summary;
  renderCandidateBatch();

  /** Saves progress after one listing and any requested application check are complete. */
  function advance() {
    batch.task = null;
    batch.checkReceipt = null;
    batch.listingReceipt = null;
    batch.index++;
    batch.phase = 'listing';
    batch.job = null;
    saveCandidateBatch();
    renderCandidateBatch();
  }

  try {
    while (batch.index < batch.items.length) {
      if (batch.stop && !batch.task) break;
      const item = batch.items[batch.index];
      const checking = batch.phase === 'check';
      if (!batch.task) {
        if(checking){
          const receipt=newApplicationCheckReceipt(batch.job,{allowExternal:batch.allow_external===true,queued:true});
          batch.task=receipt.task;batch.checkReceipt=receipt;saveCandidateBatch();
          try{await admitApplicationCheck(receipt);}
          catch(error){
            if(error.httpStatus>=400&&error.httpStatus<500&&error.httpStatus!==408){
              batch.task=null;batch.checkReceipt=null;saveCandidateBatch();
              if(/active|finish the current|close or finish/i.test(error.message))throw error;
              batch.events.push({title:item.title,message:'Manual review: '+error.message});
              advance();continue;
            }
          }
        }else{
          const receipt=newListingInspectionReceipt(item.url,{purpose:'queue',context:item.search_context});
          batch.task=receipt.task;batch.listingReceipt=receipt;saveCandidateBatch();
          try{await admitListingInspection(receipt);}
          catch(error){
            if(error.httpStatus>=400&&error.httpStatus<500&&error.httpStatus!==408){
              batch.task=null;batch.listingReceipt=null;saveCandidateBatch();
              if(/active|running|awaiting|finish the current|close or finish/i.test(error.message))throw error;
              batch.events.push({title:item.title,message:'Manual review: '+error.message});
              advance();continue;
            }
          }
        }
      }

      let result;
      if(checking){
        const receipt=batch.checkReceipt||{task:batch.task,job:batch.job};
        if(receipt.task!==batch.task||receipt.job!==batch.job||receipt.task.startsWith('application-check-')&&(!applicationCheckHasScope(receipt)||receipt.queued!==true))throw new Error('Saved application check scope is incomplete');
        result=await collectApplicationCheck(receipt,()=>candidateBatch===batch&&batch.task===receipt.task);
        if(!result)throw new Error('Application check destination changed');
      }else{
        const receipt=listingInspectionReceipt(batch.listingReceipt||batch.task);
        if(!receipt||receipt.task!==batch.task||(receipt.url!==undefined&&(receipt.url!==new URL(item.url).href||receipt.purpose!=='queue')))throw new Error('Saved listing inspection scope is incomplete');
        result=await collectListingInspection(receipt,()=>candidateBatch===batch&&batch.task===receipt.task);
        if(!result)throw new Error('Listing inspection destination changed');
      }

      if (checking) {
        applicationChecks.set(batch.job, applicationCheckState(result, batch.job));
        dashboardChanged = true;
        batch.events.push({title: item.title, message: result.result});
      } else if (result?.status === 'failed') {
        batch.events.push({title: item.title, message: 'Manual review: ' + (result.error || 'Inspection failed')});
      } else if (result?.status !== 'complete') {
        throw new Error('Listing inspection status is incomplete');
      } else if (result.review_only === true) {
        batch.events.push({title: item.title, message: listingReviewOnlyMessage(result)});
      } else {
        if (typeof result.saved?.id !== 'string' || !result.saved.id) throw new Error('Saved listing result is incomplete');
        batch.job = result.saved.id;
        dashboardChanged = true;
        let message = 'Listing saved; review extracted details.';
        if (result.saved.existing) {
          message = result.saved.observation_refreshed === true
            ? 'Matching listing observation refreshed; review details.'
            : 'Listing already saved; observation not refreshed. Review details.';
        }
        const capture = result.capture;
        if (capture && (!capture.saved || capture.complete === false)) {
          message += ' Original page capture is incomplete or unavailable.';
          if (capture.detail) message += ' ' + capture.detail;
        }
        if (capture?.preserved_existing && capture.complete === false && capture.new_capture_complete === true) {
          message += capture.followup_saved === true
            ? ' A complete follow-up was saved alongside the original.'
            : ' The new capture was not saved; the earlier capture was preserved.';
        }
        if (capture?.structured_source && capture.structured_source !== 'captured') {
          message += ' Structured source was unavailable or exceeded the capture limit.';
        }
        if (result.search_context_saved === false) message += ' Search attribution was not retained.';
        message += inspectedListingDeadlineNotice(result) + searchTitleNotice(item.title, result);
        if (result.job?.possible_non_job === true) message += ' Local AI suspects this is not a vacancy; verify the original page.';
        batch.events.push({title: item.title, message, job: batch.job});

        if (batch.verify && !batch.stop) {
          batch.task = null;
          batch.checkReceipt = null;
          batch.listingReceipt = null;
          batch.phase = 'check';
          saveCandidateBatch();
          renderCandidateBatch();
          continue;
        }
      }
      advance();
    }
    candidateBatch = null;
    saveCandidateBatch();
    const disposition = batch.stop ? 'Stopped' : 'Finished';
    summary = `${disposition}: ${batch.index} of ${batch.items.length} listings processed. Review the inspection results and any saved listings.`;
  } catch (error) {
    summary = `Inspection paused: ${error.message}. Use Resume inspections to retry.`;
    const missingTask = batch.phase === 'check' ? 'Application check not found' : 'Listing inspection not found';
    if(batch.task&&error.message===missingTask&&error.httpStatus===400){
      batch.task=null;batch.checkReceipt=null;batch.listingReceipt=null;
      saveCandidateBatch();
    }
  } finally {
    if (dashboardChanged) {
      try {
        await refreshBatchWorkspace();
      } catch (error) {
        summary += ` Could not refresh saved jobs. ${error.message}`;
      }
    }
    candidateBatchRunning = false;
    renderCandidateBatch();
    if (!candidateBatch) renderCandidateBatchEvents(batch.events, true);
    document.querySelector('#candidate-batch-status').textContent = summary;
    document.querySelector('#candidate-batch-start').textContent = candidateBatch ? 'Resume inspections' : 'Inspect selected listings';
    updateCandidateSelection();
  }
}

/**
 * Renders inspection outcomes and provides an exact open action for accepted saves.
 * @param {object[]} events Ordered inspection and application-check outcomes.
 * @param {boolean} allowOpen Whether the queue has finished or reached a pause.
 * @returns {void}
 */
function renderCandidateBatchEvents(events, allowOpen) {
  const log = document.querySelector('#candidate-batch-log');
  let latestOpen = 0;
  const entries = events.map(({title, message, job}) => {
    const entry = element('p', title + ': ' + message, 'footnote');
    if (allowOpen && typeof job === 'string' && job) {
      const open = element('button', 'Open saved job', 'button-secondary');
      open.type = 'button';
      open.setAttribute('aria-label', 'Open saved job for ' + title);
      open.addEventListener('click', async () => {
        const selection = ++latestOpen;
        const isCurrent = () => open.isConnected && selection === latestOpen;
        try { await openConfirmedSavedJob(job, isCurrent); }
        catch (error) { if (isCurrent()) notify(error.message); }
      });
      entry.append(' ', open);
    }
    return entry;
  });
  log.replaceChildren(...entries);
}
document.querySelector('#candidate-batch-start').addEventListener('click',()=>{if(!candidateSelectionReady)return;if(candidateBatch){void runCandidateBatch();return;}if(!selectedCandidates.size || selectedCandidates.size>100)return;candidateBatch={items:[...selectedCandidates.values()],index:0,phase:'listing',task:null,job:null,events:[],stop:false,verify:document.querySelector('#candidate-check-application').checked,allow_external:document.querySelector('#candidate-check-external').checked};saveCandidateBatch();void runCandidateBatch();});
document.querySelector('#candidate-batch-stop').addEventListener('click',()=>{if(!candidateBatch)return;candidateBatch.stop=true;saveCandidateBatch();renderCandidateBatch();if(!candidateBatchRunning)void runCandidateBatch();});
try{const pending=JSON.parse(sessionStorage.getItem('waypoint-candidate-batch') || 'null');if(pending && Array.isArray(pending.items) && pending.items.length>0 && pending.items.length<=100 && Number.isInteger(pending.index) && pending.index>=0 && pending.index<=pending.items.length && Array.isArray(pending.events)){candidateBatch=pending;for(let node=document.querySelector('#candidate-batch-status').parentElement;node;node=node.parentElement)if(node.tagName==='DETAILS')node.open=true;void runCandidateBatch();}else sessionStorage.removeItem('waypoint-candidate-batch');}catch(_){sessionStorage.removeItem('waypoint-candidate-batch');}
void recoverPendingApplicationCheck().catch(error => {
  notify(`Could not recover application check: ${error.message}`);
  renderJobs();
});

/**
 * Clears the original standalone receipt only when it still matches.
 * @param {object|string} value Exact scoped receipt or legacy task ID.
 * @returns {boolean} Whether that receipt was retired.
 */
function clearListingInspectionReference(value) {
  const receipt=listingInspectionReceipt(value);
  if(!sameListingInspectionReceipt(receipt,savedListingInspectionReceipt()))return false;
  sessionStorage.removeItem(listingInspectionKey);return true;
}

/**
 * Collects the original listing inspection and reports its terminal outcome.
 * @param {object|string} value Scoped receipt or legacy task ID.
 * @param {() => boolean} stillActive Whether the caller still owns the destination.
 * @returns {Promise<object|null>} Saved or review-only result.
 */
async function followListingInspection(value,stillActive=()=>true) {
  const receipt=listingInspectionReceipt(value);
  if(!receipt)throw new Error('Listing inspection receipt is incomplete');
  let result;
  try{result=await collectListingInspection(receipt,stillActive);}
  catch(error){
    if(error.httpStatus===400&&error.message==='Listing inspection not found')clearListingInspectionReference(receipt);
    throw error;
  }
  if(!result)return null;
  clearListingInspectionReference(receipt);
  if (result.status !== 'complete') throw new Error(result.error || 'Listing needs manual review');
  if (result.review_only === true) {
    notify(listingReviewOnlyMessage(result));
    return result;
  }

  result.inspection_task_id = receipt.task;
  let refreshNotice = '';
  try { await refreshBatchWorkspace(); }
  catch (error) { refreshNotice = ' Could not refresh saved jobs. ' + error.message; }
  const capture = result.capture;
  let summary = 'Structured listing added; review it and its application route.';
  if (result.saved.existing) summary = 'This listing is already saved; the saved description was not changed.';
  else if (capture && (!capture.saved || capture.complete === false)) {
    summary = 'Listing saved; original page capture is incomplete or unavailable.';
  } else if (result.job?.extraction === 'local_model') {
    summary = 'Listing extracted locally; review the details and application route.';
  }
  if (result.job?.possible_non_job === true) summary += ' Local AI suspects this page is not a vacancy; verify before proceeding.';
  if (result.job?.classification_sampled === true) summary += ' Classification used excerpts; omitted text may change its meaning.';
  if (result.role_suggestions_saved === false) summary += ' Other role suggestions were not saved and will disappear when this card is closed.';
  if (result.search_context_saved === false) summary += ' Search attribution was not retained.';
  if (capture?.source_saved) summary += ' Listing source metadata was retained without screenshots.';
  if (capture?.structured_source && capture.structured_source !== 'captured') summary += ' Structured source was unavailable or exceeded the capture limit.';
  if (Array.isArray(result.job?.extraction_warnings) && result.job.extraction_warnings.length) {
    summary += ' Some listing details are missing or could not be verified; review the original page.';
  }
  notify(summary + inspectedListingDeadlineNotice(result) + refreshNotice);
  return result;
}
let listingRecoveryRequest = 0;

/**
 * Offers recovery for the live inspection and a separately retained receipt in this tab.
 * @param {string} [message] Current inspection or collection error to show above the actions.
 * @returns {Promise<void>} Resolves after updating the current recovery panel.
 */
async function offerListingRecovery(message = '') {
  const request = ++listingRecoveryRequest;
  const isCurrent = () => listingRecoveryRequest === request;
  const panel = document.querySelector('#listing-inspection-recovery');
  let active,pendingError;
  try {active=pendingListingInspectionReceipt(await api('/api/listing-inspect/pending',{}));}
  catch(error){pendingError=error.message;}
  if(!isCurrent())return;

  const retained=savedListingInspectionReceipt();
  panel.replaceChildren();
  if(message)panel.append(element('p',message,'review-label'));
  if(pendingError)panel.append(element('p',`Could not check pending listing inspection: ${pendingError}`,'review-label'));

  function appendRecovery(receipt,live){
    const controls=element('div');
    const queued=receipt.purpose==='queue';
    const retry=element('button',queued?'Recover earlier queued inspection':live?'Resume listing inspection':'Recover previous inspection result');
    const discard=live&&!queued?element('button','Discard finished inspection'):null;
    retry.type='button';controls.append(retry);
    if(discard){discard.type='button';controls.append(discard);}
    function setBusy(busy){retry.disabled=busy;if(discard)discard.disabled=busy;}
    retry.addEventListener('click',async()=>{
      if(!isCurrent()||retry.disabled||listingInspectionFollowing)return;
      setBusy(true);listingInspectionFollowing=true;
      try{
        // An explicit live recovery cannot overwrite a different standalone
        // receipt, and a queued result never becomes a standalone pointer.
        if(live&&!queued&&!savedListingInspectionReceipt())rememberListingInspection(receipt);
        const result=await followListingInspection(receipt,isCurrent);
        if(!result||!isCurrent())return;
        controls.replaceChildren();
        if(result.review_only===true)controls.append(element('p',listingReviewOnlyMessage(result),'review-label'));
        else{
          const open=element('button','Open saved job','button-secondary');open.type='button';
          open.addEventListener('click',async()=>{
            const stillSelected=()=>isCurrent()&&open.isConnected;
            try{await openConfirmedSavedJob(result.saved.id,stillSelected);}
            catch(error){if(stillSelected())notify(error.message);}
          });
          controls.append(open);
        }
      }catch(error){
        if(isCurrent())await offerListingRecovery(error.message);
      }finally{listingInspectionFollowing=false;setBusy(false);}
    });
    if(discard)discard.addEventListener('click',async()=>{
      if(!isCurrent()||discard.disabled||listingInspectionFollowing)return;
      setBusy(true);listingInspectionFollowing=true;
      try{
        await api('/api/listing-inspect/discard',listingInspectionStatusScope(receipt));
        clearListingInspectionReference(receipt);
        if(isCurrent()){controls.replaceChildren();notify('Finished listing inspection discarded.');}
      }catch(error){if(isCurrent())await offerListingRecovery(error.message);}
      finally{listingInspectionFollowing=false;setBusy(false);}
    });
    panel.append(controls);
  }
  if(retained&&!sameListingInspectionReceipt(retained,active))appendRecovery(retained,false);
  if(!active)return;
  if(candidateBatch?.phase==='listing'&&candidateBatch.task===active.task){
    panel.append(element('p','This inspection belongs to the selected-listings queue. Use Resume inspections in that queue.','footnote'));
    return;
  }
  if(!message)panel.append(element('p',active.purpose==='queue'?'An earlier queued inspection is pending. Recover its result without advancing that queue.':'A listing inspection is still pending. Resume it or discard the finished result.','review-label'));
  appendRecovery(active,true);
}

/** Restores the exact standalone listing pointer without adopting a queued task. */
async function recoverSavedListingInspection(){
  const receipt=savedListingInspectionReceipt();
  if(!receipt){await offerListingRecovery();return;}
  if(listingInspectionFollowing)return;
  listingInspectionFollowing=true;
  try{await followListingInspection(receipt,()=>sameListingInspectionReceipt(receipt,savedListingInspectionReceipt()));}
  catch(error){await offerListingRecovery(error.message);}
  finally{listingInspectionFollowing=false;}
}
void recoverSavedListingInspection().catch(error=>notify(error.message));

updateTemplateArchiveControl();
document.querySelector('#resume-template-archive').addEventListener('click', retryTemplateArchive);
let templateEditRecovering=false;
/** Discovers an edit and archive for explicit recovery, preferring the tab's original scope.
 * @returns {Promise<boolean>} Whether a pending edit is available.
 */
async function recoverPendingTemplateEdit(){
 if(templateEditRecovering||templateEditFollowing||templateEditAdmission)return false;
 templateEditRecovering=true;
 try{
  const priorEdit=pendingTemplateEdit(),priorArchive=pendingTemplateArchive();
  const active=await api('/api/documents/edit-template-pending',{});
  const edit=templateEditDiscovery(active),archive=templateEditDiscovery(active,true);
  if(!priorEdit&&!pendingTemplateEdit()&&edit)storeTemplateEdit(templateEditKey,edit);
  if(!priorArchive&&!pendingTemplateArchive()&&archive)setTemplateArchiveReference(archive);
  return Boolean(pendingTemplateEdit());
 }finally{templateEditRecovering=false;updateTemplateEditControl();updateTemplateArchiveControl();}
}
/** Collects the saved original edit from the global explicit recovery control. */
async function resumeTemplateEdit(){
 const receipt=pendingTemplateEdit();if(!receipt||templateEditAdmission||templateEditFollowing)return;
 try{
  const result=await followTemplateEdit(receipt);if(!result)return;
  await refreshDocumentLibrary().catch(error=>notify(`Saved, but the document list could not refresh: ${error.message}`));
  const message=`${result.docx_name?result.docx_name+' and ':''}${result.pdf_name} saved; inspect the PDF layout.${templateTextCheck(result)?' '+templateTextCheck(result):''}${result.record_saved===false?' The job record could not be completed.':''}`;
  updateTemplateEditControl(message);notify(message);
 }catch(error){
  if(error.httpStatus===400&&error.message==='Template edit not found')clearTemplateEdit(receipt);
  updateTemplateEditControl(`${error.message}. Check Documents for saved files before starting again.`);notify(error.message);
 }
}
document.querySelector('#resume-template-edit').addEventListener('click',()=>void resumeTemplateEdit());
updateTemplateEditControl();
void recoverPendingTemplateEdit().catch(error=>{updateTemplateEditControl(`Could not discover original edit: ${error.message}`);notify(error.message);});

void recoverEmailAnswer().catch(error => notify(`Could not recover email draft: ${error.message}`));

void recoverPendingDraft().catch(error => notify(`Could not recover draft: ${error.message}`));

let reviewRecoveryRequest = 0;

/**
 * Checks whether an owner reply establishes the current review session state.
 * @param {unknown} result Reply from the form session status route.
 * @returns {boolean} Whether the reply establishes an open review, a recapture or an idle session.
 */
function hasReviewSessionStatus(result) {
  if (typeof result?.active !== 'boolean') return false;
  const hasId = value => typeof value === 'string' && value.trim().length > 0;
  if (result.active) return hasId(result.session_id) && hasId(result.job_id);
  const {inspection, navigation, recapture} = result;
  const hasTask = pending => hasId(pending.task) && hasId(pending.job);
  if (inspection != null && (!hasTask(inspection) || typeof inspection.queued !== 'boolean')) return false;
  if (navigation != null && !hasTask(navigation)) return false;
  return recapture == null || (typeof recapture.active === 'boolean'
    && (!recapture.active || hasId(recapture.session_id)));
}

/**
 * Restores controls from the latest review owner response.
 * @param {object|null} [closing=null] Exact review whose close acknowledgement was interrupted.
 * @returns {Promise<void>} Resolves after applying a current response or offering a retry.
 */
async function recoverReviewSession(closing = null) {
  const request = ++reviewRecoveryRequest;
  const latest = () => request === reviewRecoveryRequest;
  const previousSession = activeReviewSession;
  const current = () => latest() && activeReviewSession === previousSession;
  const panel = document.querySelector('#session-recovery');
  panel.replaceChildren(element('p', 'Checking the current review session…'));
  let statusApplied = false;
  try {
    const result = await api('/api/form/session-status', {});
    if (!current()) return;
    if (!hasReviewSessionStatus(result)) throw new Error('The form session reply was incomplete.');
    statusApplied = true;
    reviewSessionChecked = true;
    if (closing?.session_id === previousSession && result.active === false && result.inspection === null
        && result.navigation === null && result.recapture?.active === false) {
      settleFormReviewPointers(closing.job_id, closing, false);
    }
    const recoveredNavigation = recoverNavigationPointer(result);
    recoverInspectionPointer(result);
    const preview = document.querySelector('#form-preview .form-session-content');
    const alreadyVisible = result.active && activeReviewSession === result.session_id
      && preview?.dataset.sessionId === result.session_id && !preview.disabled;
    activeReviewSession = result.active ? result.session_id : result.recapture?.active ? result.recapture.session_id : null;
    if (preview?.dataset.sessionId && preview.dataset.sessionId !== activeReviewSession && !preview.disabled) {
      preview.disabled = true;
      const notice = element('p', 'This review is no longer open. The displayed answers are retained for reference.', 'review-label');
      notice.setAttribute('role', 'status');
      preview.after(notice);
    }
    panel.replaceChildren();
    if (result.active) {
      if (alreadyVisible) {
        settleFormReviewPointers(result.job_id, result, true);
      } else {
        setWorkspaceView('applications');
        panel.append(element('p', 'An application review is still open. Resume or close it before opening the next queued job.', 'review-label'));
        const resume = element('button', 'Resume current review');
        const close = element('button', 'Close current review');
        resume.type = close.type = 'button';
        resume.addEventListener('click', async () => {
          resume.disabled = close.disabled = true;
          try {
            const task = await startFormReview('/api/form/rescan-start', {session_id: result.session_id}, result.job_id);
            await followFormNavigation(task, result.job_id);
          } catch (error) {
            if (!latest()) return;
            panel.append(element('p', error.message, 'review-label'));
            resume.disabled = close.disabled = false;
            await recoverReviewSession();
          }
        });
        close.addEventListener('click', async () => {
          resume.disabled = close.disabled = true;
          try {
            await closeFormReviewSession(result.session_id);
            if (activeReviewSession !== result.session_id) return;
            settleFormReviewPointers(result.job_id, result, false);
            activeReviewSession = null;
            if (latest()) panel.replaceChildren();
            renderReviewQueue();
          } catch (error) {
            resume.disabled = close.disabled = false;
            if (!latest() || activeReviewSession !== result.session_id) return;
            notify(error.message);
            await recoverReviewSession(result);
          }
        });
        panel.append(resume, close);
      }
    } else if (result.recapture?.active) {
      panel.append(element('p', 'A page capture is in progress. Its result will be recovered.', 'review-label'));
    } else {
      const navigation = pendingFormNavigation();
      const inspection = pendingFormInspection();
      if (navigation || inspection) {
        const pending = navigation || inspection;
        const work = navigation ? 'navigation' : 'inspection';
        const storageKey = navigation ? 'waypoint-form-navigation' : 'waypoint-form-inspection';
        const follow = navigation ? followFormNavigation : followFormInspection;
        const following = () => navigation ? formNavigationFollowing : formInspectionFollowing;
        setWorkspaceView('applications');
        panel.append(element('p', `A form ${work} is pending. Resume its status check.`, 'review-label'));
        const retry = element('button', navigation ? 'Resume pending navigation' : 'Resume pending form inspection');
        retry.type = 'button';
        retry.addEventListener('click', async () => {
          if (following()) {
            notify(navigation ? 'Navigation is already being checked' : 'The form inspection is already being checked');
            return;
          }
          retry.disabled = true;
          try {
            await follow(pending.task, pending.job);
            if (latest()) panel.replaceChildren();
          } catch (error) {
            if (error.message === (navigation ? 'Navigation task not found' : 'Form inspection not found')) {
              const saved = navigation ? pendingFormNavigation() : pendingFormInspection();
              if (saved?.task === pending.task && saved.job === pending.job) sessionStorage.removeItem(storageKey);
            }
            notify(error.message);
            if (latest()) await recoverReviewSession();
          } finally {
            retry.disabled = false;
          }
        });
        panel.append(retry);
        if (navigation && recoveredNavigation && !following()) retry.click();
      }
    }
    renderReviewQueue();
  } catch (error) {
    if (!latest() || (!statusApplied && !current())) return;
    reviewSessionChecked = false;
    panel.replaceChildren(element('p', `Could not check the current review session. ${error.message}`, 'review-label'));
    const retry = element('button', 'Retry session check');
    retry.type = 'button';
    retry.addEventListener('click', () => recoverReviewSession(closing));
    panel.append(retry);
    renderReviewQueue();
  }
}
/** Restores this tab's saved work after checking which task or review the app owns. */
async function restorePendingReviewWork() {
  const startedWithPendingInspection = Boolean(pendingFormInspection());
  await recoverReviewSession();
  if (reviewSessionChecked && !activeReviewSession) {
    const navigation = pendingFormNavigation();
    if (!navigation) return restorePendingFormInspection();
    if (!formNavigationFollowing) {
      try {
        await followFormNavigation(navigation.task, navigation.job);
      } catch (error) {
        const saved = pendingFormNavigation();
        if (error.message === 'Navigation task not found' && saved?.task === navigation.task && saved.job === navigation.job) {
          sessionStorage.removeItem('waypoint-form-navigation');
        }
        notify(error.message);
        await recoverReviewSession();
      }
    }
  }
  if (startedWithPendingInspection) {
    reviewQueueBusy = false;
    renderReviewQueue();
  }
}
void restorePendingReviewWork();

/** @returns {Promise<void>} Restores a saved answer for reference and offers a status retry. */
async function recoverFormAnswer() {
  if (!savedFormAnswer()) return;
  setWorkspaceView('applications');
  const panel = element('div');
  panel.setAttribute('aria-live', 'polite');
  document.querySelector('#session-recovery').before(panel);

  const recover = async () => {
    panel.replaceChildren(element('p', 'Recovering the pending answer draft…'));
    try {
      const collected = await collectFormAnswer();
      if (!collected) {
        panel.replaceChildren(element('p', 'No answer draft is available to recover.', 'review-label'));
        return;
      }
      const {receipt, outcome} = collected;
      panel.replaceChildren(element('h3', `Recovered answer: ${receipt.label || 'Application question'}`),
        element('p', outcome.answer.text),
        element('p', 'Review this draft and its sources. Inspect the current page again before using it; it has not been filled.', 'footnote'));
      for (const source of outcome.answer.sources) panel.append(element('p', `Source: ${source}`, 'footnote'));
      showAnswerEvidence(panel,outcome.answer);
    } catch (error) {
      panel.replaceChildren(element('p', `Could not recover answer: ${error.message}`, 'review-label'));
      if (!savedFormAnswer()) return;
      const retry = element('button', 'Retry answer status');
      retry.type = 'button';
      retry.addEventListener('click', recover);
      panel.append(retry);
    }
  };

  await recover();
}
void recoverFormAnswer();
void recoverFormRecapture();

const controlAdviceKey = 'waypoint-control-rank';
let controlAdviceFollowing = false;

/** @returns {{task: string, session: string}|null} The saved control ranking and its review. */
function savedControlAdvice() {
  try {
    const saved = JSON.parse(sessionStorage.getItem(controlAdviceKey) || 'null');
    if (typeof saved?.task === 'string' && saved.task.trim()
      && typeof saved.session === 'string' && saved.session.trim()) return saved;
  } catch (_) {}
  sessionStorage.removeItem(controlAdviceKey);
  return null;
}

/**
 * Retires the saved receipt only if it still belongs to the task being checked.
 * @param {{task: string, session: string}} receipt Expected control task and review.
 * @returns {void}
 */
function clearControlAdvice(receipt) {
  const saved = savedControlAdvice();
  if (saved?.task === receipt.task && saved.session === receipt.session) sessionStorage.removeItem(controlAdviceKey);
}

/** @returns {Promise<{task: string, session: string}|null>} The active control advice owner, or confirmed idle. */
async function pendingControlAdvice() {
  const owner = await api('/api/form/control-rank-pending', {});
  if (owner?.active === false) return null;
  const task = owner?.task_id;
  const session = owner?.session_id;
  if (owner?.active !== true || typeof task !== 'string' || !task.trim()
    || typeof session !== 'string' || !session.trim()) {
    throw new Error('The app could not confirm who owns control advice. Retry the status check.');
  }
  return {task, session};
}

/**
 * Checks the exact control ranking before showing actions for its controls.
 * @param {string} session Live review session requesting advice.
 * @param {() => boolean} stillVisible Whether the live destination still exists.
 * @param {() => void} onEnded Reports a review that ended while its worker stops.
 * @returns {Promise<{receipt: object, advice: object}|null>} Matching control advice or null if the view closes.
 * @throws {Error} The receipt remains available if the rank is still running after polling.
 */
async function collectControlAdvice(session, stillVisible, onEnded) {
  if (controlAdviceFollowing) throw new Error('Control advice is already being checked.');
  controlAdviceFollowing = true;
  let startError;
  try {
    let receipt = savedControlAdvice();
    if (!receipt) {
      receipt = await pendingControlAdvice();
      if (!receipt) {
        const focused = await pendingFocusedControlReview();
        if (focused) receipt = {task: focused.rank, session: focused.session};
      }
      if (!stillVisible()) return null;
      if (!receipt) {
        const requestId = newDraftRequestId();
        receipt = {task: `form-control-rank-${requestId}`, session};
        sessionStorage.setItem(controlAdviceKey, JSON.stringify(receipt));
        try {
          const started = await api('/api/form/control-rank-start', {session_id: session, request_id: requestId});
          if (started?.task_id !== receipt.task) {
            throw new Error('The control advice start reply did not match its request.');
          }
        } catch (error) {
          if (error.httpStatus >= 400 && error.httpStatus < 500 && error.httpStatus !== 408) {
            clearControlAdvice(receipt);
            throw error;
          }
          // The original request may already own this task despite the lost reply.
          startError = error;
        }
      } else {
        sessionStorage.setItem(controlAdviceKey, JSON.stringify(receipt));
      }
    }

    for (let attempt = 0; attempt < formReviewPollLimit && stillVisible(); attempt++) {
      await new Promise(resolve => setTimeout(resolve, 1000));
      if (!stillVisible()) return null;
      let advice;
      try {
        advice = await api('/api/form/control-rank-status', {task_id: receipt.task, session_id: receipt.session});
      } catch (error) {
        if (error.httpStatus === 400 && error.message === 'Control advice not found') {
          clearControlAdvice(receipt);
          throw startError || error;
        }
        if (error.httpStatus === 400 && error.message === 'The control advice task does not match this review') clearControlAdvice(receipt);
        throw error;
      }
      if (!stillVisible()) return null;
      if (advice?.session_id !== receipt.session) {
        throw new Error('The control advice status did not match its review session.');
      }
      if (advice.status === 'running') {
        if (receipt.session !== session) throw new Error('Another review has control advice pending.');
        if (advice.session_unavailable === true) onEnded();
        continue;
      }
      if (advice.status === 'failed' && typeof advice.error === 'string' && advice.error.trim()) {
        clearControlAdvice(receipt);
        throw new Error(advice.error);
      }
      const inventory = advice.controls;
      if (advice.status !== 'complete' || !Array.isArray(inventory?.controls) || typeof inventory.incomplete !== 'boolean'
        || inventory.controls.some(control => typeof control?.label !== 'string' || typeof control.disabled !== 'boolean')
        || !Array.isArray(advice.indices) || advice.indices.some(index => !Number.isSafeInteger(index)
          || index < 0 || index >= inventory.controls.length || inventory.controls[index].disabled)) {
        throw new Error('The control advice status reply was incomplete.');
      }
      clearControlAdvice(receipt);
      if (receipt.session !== session) throw new Error('The earlier control advice belongs to another review. Start a check for this page.');
      return {receipt, advice};
    }
    if (stillVisible()) throw new Error('Control advice is still running. Retry to check the same request.');
    return null;
  } finally {
    controlAdviceFollowing = false;
  }
}

const selectedChoiceReviewKey = 'waypoint-choice-selected-vision';
const optionChoiceReviewKey = 'waypoint-choice-option-vision';
const fieldChoiceReviewKey = 'waypoint-choice-vision';
const radioGroupReviewKey = 'waypoint-radio-group-vision';
const radioOptionReviewKey = 'waypoint-radio-option-vision';
const selectedChoiceKind = 'custom-choice-selected';
const optionChoiceKind = 'custom-choice-option';
const formReviewPollLimit = 126;
const formReviewFastPollLimit = 180;
let choiceReviewFollowing = false;

const choiceReviewKinds = {
  [selectedChoiceReviewKey]: selectedChoiceKind,
  [optionChoiceReviewKey]: optionChoiceKind,
  [fieldChoiceReviewKey]: 'custom-choice',
  [radioGroupReviewKey]: 'custom-radio-group',
  [radioOptionReviewKey]: 'custom-radio-option'
};

/**
 * Checks whether a saved task belongs to the intended field and optional rendered option.
 * @param {{session: string, selector: string, option?: string, direction?: string}|null} receipt Saved review binding.
 * @param {{session: string, selector: string, option?: string, direction?: string}} binding Expected field and option.
 * @returns {boolean} Whether both refer to the same choice review.
 */
function sameChoiceReview(receipt, binding) {
  return receipt?.session === binding.session && receipt.selector === binding.selector && receipt.option === binding.option
    && receipt.direction === binding.direction;
}

/**
 * Reads the stored field or option review receipt.
 * @param {string} key Storage key for the applicable kind of choice review.
 * @returns {{task: string, session: string, selector: string, option?: string, direction?: string}|null} The saved task and binding.
 */
function savedChoiceReview(key) {
  try {
    const saved = JSON.parse(sessionStorage.getItem(key) || 'null');
    if ([saved?.task, saved?.session, saved?.selector].every(value => typeof value === 'string' && value.trim())
      && ([optionChoiceReviewKey, radioOptionReviewKey, choiceSelectActionKey].includes(key)
        ? typeof saved.option === 'string' && saved.option.trim() : saved.option === undefined)
      && (saved.direction === undefined || (key === choiceFieldActionKey && ['up', 'down'].includes(saved.direction)))) {
      return saved;
    }
  } catch (_) {}
  sessionStorage.removeItem(key);
  return null;
}

/**
 * Clears a receipt while it still belongs to the expected task and binding.
 * @param {string} key Storage key for the applicable review.
 * @param {{task: string, session: string, selector: string, option?: string, direction?: string}} receipt Expected receipt.
 * @returns {void}
 */
function clearChoiceReview(key, receipt) {
  const saved = savedChoiceReview(key);
  if (saved?.task === receipt.task && sameChoiceReview(saved, receipt)) sessionStorage.removeItem(key);
}

/**
 * Checks the task binding before collecting a choice review.
 * @param {string} key Storage key for the applicable review.
 * @param {{task: string, session: string, selector: string, option?: string, direction?: string}} receipt Expected receipt.
 * @returns {Promise<object>} The validated status bound to that field or option.
 */
async function choiceReviewStatus(key, receipt) {
  let scope;
  switch (key) {
    case radioGroupReviewKey: scope = {radio_selector: receipt.selector}; break;
    case radioOptionReviewKey: scope = {radio_selector: receipt.selector, radio_option: receipt.option}; break;
    case optionChoiceReviewKey: scope = {option_selector: receipt.selector, option_label: receipt.option}; break;
    case fieldChoiceReviewKey: scope = {field_selector: receipt.selector}; break;
    default: scope = {selected_selector: receipt.selector};
  }
  try {
    const result = await api('/api/form/control-vision-status', {
      task_id: receipt.task, session_id: receipt.session, ...scope
    });
    if (result?.session_id !== receipt.session || !['running', 'complete', 'failed'].includes(result.status)
      || (result.status === 'complete' && (result.rank_task_id !== choiceReviewKinds[key]
        || typeof result.label !== 'string' || (receipt.option !== undefined && result.label !== receipt.option)))) {
      throw new Error('The choice review status reply was incomplete or did not match its field and option.');
    }
    return result;
  } catch (error) {
    if (error.httpStatus === 400 && ['Control visual review not found',
      'The selected value check belongs to a different field or review',
      'The choice check belongs to a different field or review',
      'The option check belongs to a different option, field or review',
      'The radio check belongs to a different group, option or review'].includes(error.message)) {
      clearChoiceReview(key, receipt);
    }
    throw error;
  }
}

/**
 * Starts or recovers a choice review where the review, field and value have the same scope.
 * Saves its task identity before the first request.
 * @param {string} key Storage key for the applicable kind of review.
 * @param {{session: string, selector: string, option?: string}} binding Expected field and optional rendered option.
 * @param {string|null} snapshot Review snapshot, or null to obtain the current selected-value snapshot.
 * @param {() => boolean} stillVisible Whether the result has a live destination.
 * @returns {Promise<{receipt: object, outcome: object}|null>} The matching terminal result, or null when the view closes.
 * @throws {Error} If the task cannot be collected. A still-running task keeps its receipt for retry.
 */
async function collectChoiceReview(key, binding, snapshot, stillVisible) {
  if (choiceReviewFollowing) throw new Error('A choice visual check is already being followed.');
  const {session, selector, option} = binding;
  const kind = choiceReviewKinds[key];
  choiceReviewFollowing = true;
  let startError;
  try {
    let receipt = savedChoiceReview(key);
    if (receipt && receipt.session !== session) {
      try {
        if ((await choiceReviewStatus(key, receipt)).status === 'running') {
          throw new Error('A previous choice visual check is still finishing.');
        }
      } catch (error) {
        if (error.httpStatus !== 400 || error.message !== 'Control visual review not found') throw error;
      }
      clearChoiceReview(key, receipt);
      receipt = null;
    }
    if (receipt && !sameChoiceReview(receipt, binding)) throw new Error('Another choice visual check is pending.');
    const existingTask = async () => {
      const active = await api('/api/form/control-vision-pending', {});
      if (active?.active === false) return null;
      if (active?.active !== true || typeof active.task_id !== 'string' || !active.task_id.trim()) {
        throw new Error('The app could not confirm who owns the choice review.');
      }
      if (active.session_id !== session || active.rank_task_id !== kind) {
        throw new Error('Another control visual check is pending.');
      }
      return {task: active.task_id, ...binding};
    };
    if (!receipt) receipt = await existingTask();
    if (!stillVisible()) return null;
    if (!receipt) {
      if (key === selectedChoiceReviewKey) {
        const current = await api('/api/form/custom-choices', {session_id: session});
        snapshot = current?.snapshot_digest;
        if (!stillVisible()) return null;
      }
      if (typeof snapshot !== 'string' || !snapshot.trim()) throw new Error('The current choice snapshot was unavailable.');
      const requestId = newDraftRequestId();
      receipt = {task: `form-control-vision-${requestId}`, ...binding};
      sessionStorage.setItem(key, JSON.stringify(receipt));
      try {
        const route = `/api/form/${kind}-vision-start`;
        const started = await api(route, {
          session_id: session, selector, ...(option === undefined ? {} : {option}), snapshot_digest: snapshot,
          request_id: requestId
        });
        if (started?.task_id !== receipt.task) throw new Error('The choice review start reply did not match its request.');
      } catch (error) {
        if (error.httpStatus >= 400 && error.httpStatus < 500 && error.httpStatus !== 408) {
          clearChoiceReview(key, receipt);
          throw error;
        }
        startError = error;
      }
    } else {
      sessionStorage.setItem(key, JSON.stringify(receipt));
    }

    for (let attempt = 0; attempt < formReviewPollLimit && stillVisible(); attempt++) {
      await new Promise(resolve => setTimeout(resolve, 1000));
      if (!stillVisible()) return null;
      let outcome;
      try {
        outcome = await choiceReviewStatus(key, receipt);
      } catch (error) {
        if (error.httpStatus === 400 && error.message === 'Control visual review not found') throw startError || error;
        throw error;
      }
      if (!stillVisible()) return null;
      if (outcome.status === 'running') continue;
      clearChoiceReview(key, receipt);
      return {receipt, outcome};
    }
    if (stillVisible()) throw new Error('The visual check is still running. Retry to check the same request.');
    return null;
  } finally {
    choiceReviewFollowing = false;
  }
}

/**
 * Verifies the expected selected value using the current observation for the field.
 * @param {string} session Current review.
 * @param {string} selector Selected field.
 * @param {string} option Expected selected value.
 * @param {() => boolean} stillVisible Whether the field still has a review destination.
 * @returns {Promise<boolean>} Whether the expected value was proved, or false if the view closes.
 */
async function collectSelectedChoiceReview(session, selector, option, stillVisible) {
  const checked = await collectChoiceReview(selectedChoiceReviewKey, {session, selector}, null, stillVisible);
  if (!checked) return false;
  const {outcome} = checked;
  if (outcome.status !== 'complete' || outcome.comparison !== 'label_observed'
    || outcome.post_choice_review_finished !== true || outcome.label !== option) {
    throw new Error(outcome.error || 'The displayed value could not be verified.');
  }
  return true;
}

const choiceSelectActionKey = 'waypoint-choice-select-action';
const choiceFieldActionKey = 'waypoint-choice-field-action';
let choiceActionFollowing = false;

/**
 * Selects the receipt key for a confirmed field action.
 * @param {{option?: string}} binding The reviewed action's optional rendered option.
 * @returns {string} Storage key for a selection or field action.
 */
function choiceActionKey(binding) {
  return binding.option === undefined ? choiceFieldActionKey : choiceSelectActionKey;
}

/**
 * Starts a confirmed choice action once and collects the outcome for that binding.
 * @param {{session: string, selector: string, option?: string, direction?: string}} binding Reviewed field and operation.
 * @param {string} visualTask Task that supplied the one-use observation.
 * @param {() => boolean} stillVisible Whether the result has a live destination.
 * @returns {Promise<object|null>} Terminal status for the matching action, or null if the view closes.
 * @throws {Error} The receipt remains available if the action is still running after polling.
 */
async function collectReviewedChoiceAction(binding, visualTask, stillVisible) {
  if (choiceActionFollowing) throw new Error('A choice action is already being followed.');
  const {session, selector, option, direction} = binding;
  const key = choiceActionKey(binding);
  const selecting = option !== undefined;
  const scope = {session_id: session, selector, ...(selecting ? {option} : direction ? {direction} : {})};
  const resultKey = selecting ? 'selected' : direction ? 'scrolled' : 'opened';
  choiceActionFollowing = true;
  try {
    let receipt = savedChoiceReview(key);
    if (receipt && !sameChoiceReview(receipt, binding)) {
      throw new Error('Another choice action is pending. Return to the original action.');
    }
    const existingTask = async () => {
      const active = await api('/api/form/custom-choice-action-pending', {});
      if (active?.active === false) return null;
      if (active?.active !== true || typeof active.task_id !== 'string' || !active.task_id.trim()) {
        throw new Error('The app could not confirm who owns the choice action.');
      }
      if (active.session_id !== session) throw new Error('Another review has a choice action pending.');
      return {task: active.task_id, ...binding};
    };
    if (!receipt) receipt = await existingTask();
    if (!stillVisible()) return null;
    let startError;
    if (!receipt) {
      const route = selecting ? '/api/form/custom-choice-select'
        : direction ? '/api/form/custom-choice-scroll' : '/api/form/custom-choice-open';
      const requestId = newDraftRequestId();
      receipt = {task: `form-choice-action-${requestId}`, ...binding};
      sessionStorage.setItem(key, JSON.stringify(receipt));
      try {
        const started = await api(route, {
          ...scope, visual_task_id: visualTask, reviewed: true, source_reviewed: true, request_id: requestId
        });
        if (started?.task_id !== receipt.task) throw new Error('The choice action start reply did not match its request.');
      } catch (error) {
        if (error.httpStatus >= 400 && error.httpStatus < 500 && error.httpStatus !== 408) {
          clearChoiceReview(key, receipt);
          throw error;
        }
        startError = error;
      }
    } else {
      sessionStorage.setItem(key, JSON.stringify(receipt));
    }
    for (let attempt = 0; attempt < formReviewFastPollLimit && stillVisible(); attempt++) {
      await new Promise(resolve => setTimeout(resolve, 700));
      if (!stillVisible()) return null;
      let outcome;
      try {
        outcome = await api('/api/form/custom-choice-action-status', {task_id: receipt.task, ...scope});
      } catch (error) {
        if (error.httpStatus === 400 && ['Choice action not found',
          'The choice action belongs to a different option, field or review',
          'The choice action belongs to a different field, review or direction'].includes(error.message)) {
          clearChoiceReview(key, receipt);
          if (error.message === 'Choice action not found') {
            throw new Error('The original action could not be recovered. Inspect the live form and review new visual evidence before any further interaction.', {cause: startError || error});
          }
        }
        throw error;
      }
      if (!stillVisible()) return null;
      if (outcome?.status === 'running') continue;
      if (!['complete', 'uncertain'].includes(outcome?.status)
        || (outcome.status === 'complete' && (outcome[resultKey] !== true || (selecting && outcome.option !== option)
          || typeof outcome.record_saved !== 'boolean' || typeof outcome.previous_fields_verified !== 'boolean'))) {
        throw new Error('The choice action status reply was incomplete. Check the original action again.');
      }
      clearChoiceReview(key, receipt);
      return outcome;
    }
    if (stillVisible()) throw new Error('The choice action is still running. Retry to check the same action.');
    return null;
  } finally {
    choiceActionFollowing = false;
  }
}

const choiceAdviceKey = 'waypoint-choice-advice';
let choiceAdviceFollowing = false;

/** @returns {{task: string, session: string, selector: string, radio: boolean, answerDigest: string}|null} A scoped advice receipt. */
function savedChoiceAdvice() {
  try {
    const saved = JSON.parse(sessionStorage.getItem(choiceAdviceKey) || 'null');
    if ([saved?.task, saved?.session, saved?.selector].every(value => typeof value === 'string' && value.trim())
      && typeof saved.radio === 'boolean' && typeof saved.answerDigest === 'string'
      && /^[a-f0-9]{64}$/.test(saved.answerDigest)) return saved;
  } catch (_) {}
  sessionStorage.removeItem(choiceAdviceKey);
  return null;
}

/**
 * Compares the user input and field referenced by two advice receipts.
 * @param {object|null} receipt Saved receipt.
 * @param {object} binding Expected review, field, control kind and answer digest.
 * @returns {boolean} Whether the same answer was requested for the same field.
 */
function sameChoiceAdvice(receipt, binding) {
  return receipt?.session === binding.session && receipt.selector === binding.selector
    && receipt.radio === binding.radio && receipt.answerDigest === binding.answerDigest;
}

/**
 * Retires the saved receipt while it belongs to the completed or missing task.
 * @param {object} receipt Exact task and bound answer.
 * @returns {void}
 */
function clearChoiceAdvice(receipt) {
  const saved = savedChoiceAdvice();
  if (saved?.task === receipt.task && sameChoiceAdvice(saved, receipt)) {
    sessionStorage.removeItem(choiceAdviceKey);
  }
}

/**
 * Checks the task against the review, field and answer before retrieving advice.
 * @param {object} receipt Exact task and bound answer.
 * @returns {Promise<object>} Scoped status response.
 */
async function choiceAdviceStatus(receipt) {
  try {
    const outcome = await api('/api/form/custom-choice-advice-status', {
      task_id: receipt.task, session_id: receipt.session, selector: receipt.selector,
      radio: receipt.radio, answer_sha256: receipt.answerDigest
    });
    if (outcome?.session_id !== receipt.session || !['running', 'complete', 'failed'].includes(outcome.status)
      || (outcome.status === 'complete' && outcome.radio !== receipt.radio)) {
      throw new Error('The advice status reply was incomplete or did not match this request.');
    }
    return outcome;
  } catch (error) {
    if (error.httpStatus === 400 && ['Choice advice not found',
      'The advice belongs to a different field, answer or review'].includes(error.message)) clearChoiceAdvice(receipt);
    throw error;
  }
}

/**
 * Starts or recovers option advice for the exact answer on the current field.
 * Saves an identity before the first request, including direct exact advice.
 * @param {{session: string, selector: string, radio: boolean, answer: string, snapshot: string}} input Reviewed request.
 * @param {() => boolean} stillVisible Whether the same answer still has a live review destination.
 * @returns {Promise<object|null>} Matching advice or null if the view closes.
 */
async function collectChoiceAdvice(input, stillVisible) {
  if (choiceAdviceFollowing) throw new Error('Choice advice is already being followed.');
  const {session, selector, radio, answer, snapshot} = input;
  choiceAdviceFollowing = true;
  let startError;
  try {
    const bytes = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(answer));
    const answerDigest = Array.from(new Uint8Array(bytes), byte => byte.toString(16).padStart(2, '0')).join('');
    const binding = {session, selector, radio, answerDigest};
    if (!stillVisible()) return null;
    let receipt = savedChoiceAdvice();
    if (receipt && !sameChoiceAdvice(receipt, binding)) {
      try {
        if ((await choiceAdviceStatus(receipt)).status === 'running') {
          throw new Error('An earlier advice request is still finishing.');
        }
      } catch (error) {
        if (error.httpStatus !== 400 || error.message !== 'Choice advice not found') throw error;
      }
      clearChoiceAdvice(receipt);
      receipt = null;
    }
    const existingTask = async () => {
      const active = await api('/api/form/custom-choice-advice-pending', {});
      if (active?.active === false) return null;
      if (active?.active !== true || typeof active.task_id !== 'string' || !active.task_id.trim()) {
        throw new Error('The app could not confirm who owns the advice request.');
      }
      if (active.session_id !== session) throw new Error('Another review has advice pending.');
      return {task: active.task_id, ...binding};
    };
    if (!receipt) receipt = await existingTask();
    if (!stillVisible()) return null;
    if (!receipt) {
      const route = radio ? '/api/form/custom-radio-advice-start' : '/api/form/custom-choice-advice-start';
      const requestId = newDraftRequestId();
      receipt = {task: `form-choice-advice-${requestId}`, ...binding};
      sessionStorage.setItem(choiceAdviceKey, JSON.stringify(receipt));
      try {
        const started = await api(route, {session_id: session, selector, snapshot_digest: snapshot, answer, request_id: requestId});
        if (started?.status === 'complete') {
          if (started.session_id !== session || started.radio !== radio || started.method !== 'exact') {
            throw new Error('The exact choice result did not match this request.');
          }
          if (!stillVisible()) return null;
          clearChoiceAdvice(receipt);
          return started;
        }
        if (started?.task_id !== receipt.task) {
          throw new Error('The advice start reply did not match its request.');
        }
      } catch (error) {
        if (error.httpStatus >= 400 && error.httpStatus < 500 && error.httpStatus !== 408) {
          clearChoiceAdvice(receipt);
          throw error;
        }
        // Both model-backed and exact advice may have been admitted.
        startError = error;
      }
    } else {
      sessionStorage.setItem(choiceAdviceKey, JSON.stringify(receipt));
    }
    for (let attempt = 0; attempt < formReviewFastPollLimit && stillVisible(); attempt++) {
      let outcome;
      try {
        outcome = await choiceAdviceStatus(receipt);
      } catch (error) {
        if (error.httpStatus === 400 && error.message === 'Choice advice not found') throw startError || error;
        throw error;
      }
      if (!stillVisible()) return null;
      if (outcome.status !== 'running') {
        clearChoiceAdvice(receipt);
        return outcome;
      }
      await new Promise(resolve => setTimeout(resolve, 700));
    }
    if (!stillVisible()) return null;
    throw new Error('The suggestion is still running. Retry to check its status.');
  } finally {
    choiceAdviceFollowing = false;
  }
}

const focusedControlReviewKey = 'waypoint-control-vision';
let focusedControlFollowing = false;

/**
 * Compares two focused control bindings.
 * @param {{session: string, rank: string, index: number}|null} receipt Saved binding to check.
 * @param {{session: string, rank: string, index: number}} binding Expected binding.
 * @returns {boolean} Whether both identify the same review and ranked control.
 */
function sameFocusedControl(receipt, binding) {
  return receipt?.session === binding.session && receipt.rank === binding.rank && receipt.index === binding.index;
}

/** @returns {{task: string, session: string, rank: string, index: number}|null} The saved focused control task. */
function savedFocusedControlReview() {
  try {
    const saved = JSON.parse(sessionStorage.getItem(focusedControlReviewKey) || 'null');
    if ([saved?.task, saved?.session, saved?.rank].every(value => typeof value === 'string' && value.trim())
      && Number.isSafeInteger(saved.index) && saved.index >= 0 && saved.index < 30) return saved;
  } catch (_) {}
  sessionStorage.removeItem(focusedControlReviewKey);
  return null;
}

/**
 * Removes the receipt only while it still refers to the exact task.
 * @param {{task: string, session: string, rank: string, index: number}} receipt Expected task and control.
 * @returns {void}
 */
function clearFocusedControlReview(receipt) {
  const saved = savedFocusedControlReview();
  if (saved?.task === receipt.task && sameFocusedControl(saved, receipt)) {
    sessionStorage.removeItem(focusedControlReviewKey);
  }
}

/** @returns {Promise<{task: string, session: string, rank: string, index: number}|null>} The pending focused control or confirmed idle. */
async function pendingFocusedControlReview() {
  const owner = await api('/api/form/control-vision-pending', {});
  if (owner?.active === false) return null;
  if (owner?.active === true && owner.choice === true) throw new Error('Another form choice check is pending.');
  const {task_id: task, session_id: session, rank_task_id: rank, control_index: index} = owner || {};
  if (owner?.active !== true || owner.choice !== false
    || ![task, session, rank].every(value => typeof value === 'string' && value.trim())
    || !Number.isSafeInteger(index) || index < 0 || index >= 30) {
    throw new Error('The app could not confirm who owns the control check. Retry the status check.');
  }
  return {task, session, rank, index};
}

/**
 * Collects visual advice for the selected control without repeating uncertain admission.
 * Persists the exact task ID before sending the capture request.
 * @param {{session: string, rank: string, index: number}} binding Selected review, ranking and control.
 * @param {() => boolean} stillVisible Whether the result still has a live destination.
 * @param {() => void} onEnded Reports a review that ended while its worker stops.
 * @returns {Promise<object|null>} Validated visual result or null if the view closes.
 * @throws {Error} The receipt remains available if the visual check is still running after polling.
 */
async function collectFocusedControlReview(binding, stillVisible, onEnded) {
  if (focusedControlFollowing) throw new Error('A control check is already being followed.');
  focusedControlFollowing = true;
  let startError;
  try {
    let receipt = savedFocusedControlReview();
    if (!receipt) receipt = await pendingFocusedControlReview();
    if (!stillVisible()) return null;
    if (!receipt) {
      const requestId = newDraftRequestId();
      receipt = {task: `form-control-vision-${requestId}`, ...binding};
      sessionStorage.setItem(focusedControlReviewKey, JSON.stringify(receipt));
      try {
        const started = await api('/api/form/control-vision-start', {task_id: binding.rank, index: binding.index, request_id: requestId});
        if (started?.task_id !== receipt.task) {
          throw new Error('The control check start reply did not match its request.');
        }
      } catch (error) {
        if (error.httpStatus >= 400 && error.httpStatus < 500 && error.httpStatus !== 408) {
          clearFocusedControlReview(receipt);
          throw error;
        }
        startError = error;
      }
    }
    if (!sameFocusedControl(receipt, binding)) {
      throw new Error('Another control has a visual review pending. Return to that control.');
    }
    sessionStorage.setItem(focusedControlReviewKey, JSON.stringify(receipt));

    for (let attempt = 0; attempt < formReviewPollLimit && stillVisible(); attempt++) {
      await new Promise(resolve => setTimeout(resolve, 1000));
      if (!stillVisible()) return null;
      let result;
      try {
        result = await api('/api/form/control-vision-status', {
          task_id: receipt.task, session_id: receipt.session,
          rank_task_id: receipt.rank, control_index: receipt.index
        });
      } catch (error) {
        if (error.httpStatus === 400 && ['Control visual review not found',
          'The control check belongs to a different control or review'].includes(error.message)) {
          clearFocusedControlReview(receipt);
        }
        if (error.httpStatus === 400 && error.message === 'Control visual review not found') throw startError || error;
        throw error;
      }
      if (!stillVisible()) return null;
      if (result?.session_id !== receipt.session) {
        throw new Error('The control check did not match this review session.');
      }
      if (result.status === 'running') {
        if (result.session_unavailable === true) onEnded();
        continue;
      }
      if (result.status === 'failed' && typeof result.error === 'string' && result.error.trim()) {
        clearFocusedControlReview(receipt);
        throw new Error(result.error);
      }
      if (result.status !== 'complete' || result.choice !== false
        || result.rank_task_id !== receipt.rank || result.control_index !== receipt.index
        || !['label_observed', 'ambiguous', 'not_observed', 'stale'].includes(result.comparison)
        || !Array.isArray(result.buttons) || result.buttons.some(label => typeof label !== 'string')
        || typeof result.screenshot !== 'string' || !result.screenshot.trim()) {
        throw new Error('The control check reply was incomplete or did not match this control.');
      }
      clearFocusedControlReview(receipt);
      return result;
    }
    if (stillVisible()) throw new Error('The control check is still running. Retry to check the same request.');
    return null;
  } finally {
    focusedControlFollowing = false;
  }
}

const linkRankKey = 'waypoint-link-rank';
const linkRankPollLimit = 126;
const linkRankLabel = 'Suggest application or next-step links with local AI';
const linkRankEnded = 'The review session ended or changed. Waiting for the local ranking to finish before releasing it.';
let linkRankFollowing = false;
let recoveringLinkRank = false;
let linkRankRecoveryPanel = null;

/** @returns {{task: string, session: string}|null} The pending ranking and its review session. */
function savedLinkRank() {
  try {
    const saved = JSON.parse(sessionStorage.getItem(linkRankKey) || 'null');
    if (typeof saved?.task === 'string' && saved.task.trim()
      && typeof saved.session === 'string' && saved.session.trim()) return saved;
  } catch (_) {}
  sessionStorage.removeItem(linkRankKey);
  return null;
}

/**
 * Clears a receipt if it still represents the task that was followed.
 * @param {{task: string, session: string}} receipt Expected task and review session.
 * @returns {void}
 */
function clearLinkRank(receipt) {
  const saved = savedLinkRank();
  if (saved?.task === receipt.task && saved.session === receipt.session) sessionStorage.removeItem(linkRankKey);
}

/**
 * Collects the pending link ranking or admits one for a live review.
 * @param {string|null} [session=null] Review session for a live ranking.
 * @param {() => boolean} [stillVisible] Whether the result still has a destination.
 * @param {() => void} [onEnded] Reports a review that ended while its worker stops.
 * @returns {Promise<object|null>} Validated ranking or null when collection yields.
 * @throws {Error} The receipt remains available if the ranking is still running after polling.
 */
async function collectLinkRank(session = null, stillVisible = () => true, onEnded = () => {}) {
  if (linkRankFollowing) throw new Error('Link suggestions are already being checked');
  let receipt = savedLinkRank();
  if (!receipt && !session) return null;
  if (session && receipt && receipt.session !== session) throw new Error('Recover the earlier link ranking first');
  linkRankFollowing = true;
  let startError;
  try {
    if (!receipt) {
      const requestId = newDraftRequestId();
      receipt = {task: `form-link-rank-${requestId}`, session};
      sessionStorage.setItem(linkRankKey, JSON.stringify(receipt));
      try {
        await api('/api/form/link-rank-start', {session_id: session, request_id: requestId});
      } catch (error) {
        if (error.httpStatus >= 400 && error.httpStatus < 500 && error.httpStatus !== 408) {
          clearLinkRank(receipt);
          throw error;
        }
        // Admission may have succeeded before the response was interrupted.
        startError = error;
      }
    }

    for (let attempt = 0; attempt < linkRankPollLimit && stillVisible(); attempt++) {
      await new Promise(resolve => setTimeout(resolve, 1000));
      if (!stillVisible()) return null;
      let result;
      try {
        result = await api('/api/form/link-rank-status', {task_id: receipt.task, session_id: receipt.session});
      } catch (error) {
        if (error.httpStatus === 400 && error.message === 'Link ranking not found') {
          clearLinkRank(receipt);
          throw startError || error;
        }
        throw error;
      }
      if (!stillVisible()) return null;
      if (result?.session_id !== receipt.session) {
        throw new Error('The link ranking status did not match this review session.');
      }
      if (result.status === 'running') {
        if (result.session_unavailable === true) onEnded();
        continue;
      }
      if (result.status === 'failed' && typeof result.error === 'string' && result.error.trim()) {
        clearLinkRank(receipt);
        throw new Error(result.error);
      }
      if (result.status !== 'complete' || !Array.isArray(result.links)
        || result.links.some(link => typeof link?.url !== 'string' || !link.url.trim() || typeof link.label !== 'string')) {
        throw new Error('The link ranking status reply was incomplete.');
      }
      clearLinkRank(receipt);
      return result;
    }
    if (stillVisible()) throw new Error('Link ranking is still running. Retry to check the same request.');
    return null;
  } finally {
    linkRankFollowing = false;
  }
}

/**
 * Describes how much of the discovered link set the model considered.
 * @param {object} coverage Counts and limits reported by the ranking worker.
 * @returns {string} Advisory coverage explanation.
 */
function linkRankCoverage(coverage) {
  if (!coverage) return 'Ranking coverage unavailable. Inspect all links manually.';
  const {total, examined, failed_batches, nominated, finalists, global_ranking, query_redacted, details_limited} = coverage;
  if (![total, examined, failed_batches, nominated, finalists].every(value => Number.isSafeInteger(value) && value >= 0)
    || examined > total || finalists > nominated) return 'Ranking coverage unavailable. Inspect all links manually.';
  const details = [`Local model considered ${examined} of ${total} displayed links`];
  if (failed_batches) details.push(`${failed_batches} failed ${failed_batches === 1 ? 'batch' : 'batches'}`);
  if (nominated > finalists) details.push(`${nominated - finalists} nominated links omitted from the final comparison`);
  if (global_ranking === 'unavailable') details.push('final comparison unavailable');
  if (query_redacted) details.push('URL queries and fragments omitted from model input');
  if (details_limited) details.push('some link or page details shortened');
  return `${details.join(' · ')}. Suggestions can be wrong or incomplete. Inspect all links manually.`;
}

/**
 * Builds the live list and annotates suggestions matching both the URL and label.
 * @param {{url: string, label: string}[]} links Links displayed in the review.
 * @param {string} session Live review session ID.
 * @param {string} jobId Job ID used to follow a manually opened link.
 * @returns {HTMLDetailsElement} Expandable list of links and ranking controls.
 */
function formLinkSuggestions(links, session, jobId) {
  const details = document.createElement('details');
  details.className = 'application-link';
  const rank = element('button', linkRankLabel);
  rank.type = 'button';
  const status = element('p', '', 'review-label');
  status.setAttribute('role', 'status');
  details.append(element('summary', 'Other links found on this page'),
    element('p', 'Review labels and destinations before opening a link. Opening a link may cause an action on the site. The list shows up to 30 links from the first 200 distinct page anchors and can miss content.', 'footnote'),
    rank, status);
  const rows = new Map();
  for (const link of links) {
    const url = link.url;
    const label = typeof link.label === 'string' ? link.label : '';
    const row = element('div', '', 'web-candidate');
    const hint = element('span', '', 'review-label');
    const open = element('button', 'Open reviewed link');
    open.type = 'button';
    rows.set(url, {hint, label});
    row.append(element('strong', label || 'Unlabelled link'), hint, element('p', url), open);
    open.addEventListener('click', async () => {
      open.disabled = true;
      try {
        const task = await startFormReview('/api/form/open-link-start', {
          session_id: session, target: url, reviewed: true, allow_other: true, reviewed_label: label
        }, jobId);
        notify('Opening the selected page');
        await followFormNavigation(task, jobId);
      } catch (error) {
        notify(error.message);
        open.disabled = false;
        await recoverReviewSession();
      }
    });
    details.append(row);
  }
  rank.addEventListener('click', async () => {
    const pending = savedLinkRank();
    if (pending && (pending.session !== session || recoveringLinkRank)) {
      status.textContent = 'Check the earlier ranking above the review session.';
      void recoverLinkRank();
      return;
    }
    if (linkRankFollowing) return;
    linkRankRecoveryPanel?.remove();
    rank.disabled = true;
    status.textContent = pending ? 'Checking link suggestion status…' : 'Ranking page links locally…';
    for (const {hint} of rows.values()) hint.textContent = '';
    try {
      const result = await collectLinkRank(session,
        () => status.isConnected && activeReviewSession === session,
        () => {status.textContent = linkRankEnded;});
      if (!result) return;
      let shown = 0;
      for (const [index, link] of result.links.entries()) {
        const item = rows.get(link.url);
        if (item?.label === link.label && !item.hint.textContent) {
          item.hint.textContent = `Local AI suggestion ${index + 1}`;
          shown++;
        }
      }
      const summary = shown ? `${shown} ${shown === 1 ? 'suggestion' : 'suggestions'}. Review the labels and URLs before opening a link.`
        : 'No suggestions match the displayed links.';
      status.textContent = `${summary} ${linkRankCoverage(result.coverage)}`;
    } catch (error) {
      status.textContent = `${error.message} Inspect the page manually.`;
    } finally {
      rank.disabled = false;
      rank.textContent = savedLinkRank()?.session === session ? 'Retry link suggestion status' : linkRankLabel;
    }
  });
  return details;
}

/** @returns {Promise<void>} Recovers a saved ranking for reference and offers a status retry. */
async function recoverLinkRank() {
  if (recoveringLinkRank || linkRankFollowing || !savedLinkRank()) return;
  setWorkspaceView('applications');
  recoveringLinkRank = true;
  linkRankRecoveryPanel?.remove();
  const panel = element('div', '', 'notice');
  linkRankRecoveryPanel = panel;
  panel.setAttribute('aria-live', 'polite');
  panel.append(element('p', 'Recovering local link suggestions…'));
  document.querySelector('#session-recovery').before(panel);
  try {
    const result = await collectLinkRank(null, () => panel.isConnected,
      () => {panel.firstElementChild.textContent = linkRankEnded;});
    if (!result) return;
    panel.replaceChildren(element('h3', 'Recovered link suggestions'),
      element('p', 'These suggestions describe an earlier page snapshot. Resume the review and inspect the current page before choosing a link.', 'footnote'),
      element('p', linkRankCoverage(result.coverage), 'review-label'));
    if (!result.links.length) panel.append(element('p', 'No likely application links were suggested.'));
    for (const link of result.links) panel.append(element('p', `${link.label || 'Unlabelled link'} · ${link.url}`));
  } catch (error) {
    panel.replaceChildren(element('p', `Could not recover link suggestions: ${error.message}`, 'review-label'));
    if (!savedLinkRank()) return;
    const retry = element('button', 'Retry recovering link suggestions');
    retry.type = 'button';
    retry.addEventListener('click', () => {void recoverLinkRank();});
    panel.append(retry);
  } finally {
    recoveringLinkRank = false;
  }
}
void recoverLinkRank();

let recoveringFormVision = false;

/**
 * Restores an interrupted page or field visual-review result without starting work.
 * @returns {Promise<void>} The original capture's status is rendered, or its receipt
 * remains available for a bounded retry.
 */
async function recoverFormVision() {
  if (recoveringFormVision) return;
  const pending = savedFormVisualReceipt();
  if (!pending) return;
  setWorkspaceView('applications');
  const anchor = document.querySelector('#session-recovery');
  if (!anchor) return;
  recoveringFormVision = true;
  const panel = element('div','','notice');
  panel.setAttribute('aria-live','polite');
  const captureLabel = capture => capture.target_selector
    ? 'field close-up' : `segment ${capture.segment+1}${capture.half===null?'':`, half ${capture.half+1}`}`;
  panel.append(element('p',`Recovering visual review for ${captureLabel(pending)}…`));
  anchor.before(panel);
  try {
    const result = await collectFormVisualStatus(pending, () => panel.isConnected);
    if (!result) return;
    clearFormVisualReceipt(pending);
    if (result.status !== 'complete') throw new Error(result.error || 'Visual review failed');
    panel.replaceChildren(element('h3',`Recovered visual review · ${captureLabel(result)}`),
      element('p','This is one earlier screenshot, not a complete review of the current form. Resume the session, inspect the live page, and run a new full visual review. Model observations may be wrong.','review-label'));
    if (result.record_saved === false) panel.append(element('p','The result could not be saved in the application record.','review-label'));
    if (result.freshness_record_saved === false && result.freshness_record_status !== 'already_saved') {
      panel.append(element('p','This fresh-capture check was not saved to the application record.','review-label'));
    }
    if (result.visual_freshness === 'changed') panel.append(element('p','This page segment changed after the captured image; inspect the live form again. Animations can also cause this warning.','review-label'));
    else if (result.visual_freshness === 'unavailable') panel.append(element('p','A fresh page capture was unavailable. Inspect the live form manually.','review-label'));
    const review = result.visual_review;
    if (pending.capture_metadata_known === false) panel.append(element('p','The original capture acknowledgement was unavailable. Coverage and omitted fields are unknown; inspect the live form manually.','review-label'));
    if (pending.comparisons_truncated) {
      panel.append(element('p','Some filled fields exceed comparison limits or cannot be compared; inspect them manually.','review-label'));
      for (const label of pending.omitted_labels) panel.append(element('p',`Not compared: ${label}`,'review-label'));
    }
    if (review.observation_limit_reached === true) {
      panel.append(element('p','This capture reached the 20-observation limit; additional fields may have been missed. Inspect the live page manually.','review-label'));
    }
    if (!review.observations.length) panel.append(element('p','No fields were transcribed from this capture.'));
    for (const item of review.observations) panel.append(element('p',`${item.label}: ${item.visible_value}`));
    panel.append(element('p','Comparison for this capture only; verify every field on the live form.','footnote'));
    for (const item of review.comparisons) panel.append(element('p',`${item.label}: ${recoveredVisualComparisonLabel(item)}`,'review-label'));
    if (['changed','unavailable'].includes(result.visual_freshness) || visualReviewNeedsQueueRefresh(review)
      || review.observation_limit_reached === true) await refresh().catch(()=>{});
  } catch (error) {
    if (formVisualReceiptEnded(error)) clearFormVisualReceipt(pending);
    if (!panel.isConnected) return;
    panel.replaceChildren(element('p',`Could not recover visual review: ${error.message}. Inspect the current form manually.`,'review-label'));
    await refresh().catch(()=>{});
    if (panel.isConnected && savedFormVisualReceipt()?.task === pending.task) {
      const retry = element('button','Retry recovering visual review');
      retry.type = 'button';
      retry.addEventListener('click', () => {panel.remove();void recoverFormVision();});
      panel.append(retry);
    }
  } finally {
    recoveringFormVision = false;
  }
}

void recoverFormVision();

const licenseDialog=document.querySelector('#license-dialog');
document.querySelector('#open-license').addEventListener('click',()=>licenseDialog.showModal());
document.querySelector('#close-license').addEventListener('click',()=>licenseDialog.close());
const noticeText=document.querySelector('#notice-text'),noticeDescription=document.querySelector('#notice-description'),projectLicense=noticeText.textContent;let noticeData=null,noticeRequest=0;
for(const button of document.querySelectorAll('.license-nav button'))button.addEventListener('click',async()=>{const selected=button.dataset.notice,request=++noticeRequest;for(const item of document.querySelectorAll('.license-nav button'))item.setAttribute('aria-pressed',String(item===button));const descriptions={project:'The Smart Jobseeker project license.',sqlcipher:'SQLCipher license text included with this project.',credits:'Attribution and license for incorporated code.',inventory:'A recorded dependency license inventory; it is a snapshot, not a complete set of license texts.'};noticeDescription.textContent=descriptions[selected] || '';if(selected==='project'){noticeText.textContent=projectLicense;return;}noticeText.textContent='Loading notice…';try{noticeData=noticeData || await api('/api/license-notices');if(request!==noticeRequest)return;noticeText.textContent=noticeData[selected] || 'This notice is unavailable.';}catch(error){if(request===noticeRequest)noticeText.textContent=`Notice could not be loaded: ${error.message}`;}});
document.querySelector('#settings-license').addEventListener('click',()=>licenseDialog.showModal());
document.querySelector('.settings-nav a[href="#local-tools"]').addEventListener('click',()=>{document.querySelector('#local-tools').open=true;});

const experiencePanel=document.querySelector('#experience-panel');
const experienceForm=document.querySelector('#experience-form');
const experienceStatus=document.querySelector('#experience-status');
const experienceList=document.querySelector('#experience-list');
const relatedExperienceList=document.querySelector('#experience-related-list');
const relatedExperienceStatus=document.querySelector('#experience-related-status');
let relatedExperienceRequest=0;
let experienceListRequest=0;
function lessonCalendarDate(date){
 const year=String(date.getFullYear()).padStart(4,'0');
 const month=String(date.getMonth()+1).padStart(2,'0');
 const day=String(date.getDate()).padStart(2,'0');
 return `${year}-${month}-${day}`;
}
function lessonExpiryTimestamp(value){
 if(!value)return null;
 const date=new Date(`${value}T00:00:00`);
 if(!Number.isFinite(date.getTime()) || lessonCalendarDate(date)!==value)throw new Error('Choose a valid expiry date');
 return date.getTime()/1000;
}
function clearRelatedExperiences(){relatedExperienceRequest++;relatedExperienceList.replaceChildren();relatedExperienceStatus.textContent='';}
function prepareChangedFormLesson(){experienceForm.elements.stage.value='enter_information';experienceForm.elements.platform.value='';experienceForm.elements.observation.value='form_changed';experienceForm.elements.response.value='inspect_manually';experienceForm.elements.outcome.value='unknown';experienceForm.elements.confirmed.checked=false;experienceForm.elements.use_note_in_model.checked=false;clearRelatedExperiences();experienceStatus.textContent='Review the control type and any existing note. No lesson has been saved.';experiencePanel.open=true;location.hash='#applications-section';syncWorkspaceNavigation();experiencePanel.scrollIntoView();}
experienceForm.addEventListener('change',clearRelatedExperiences);
document.querySelector('#experience-related').addEventListener('click',async()=>{
 const fields=new FormData(experienceForm),request=++relatedExperienceRequest;
 relatedExperienceList.replaceChildren();relatedExperienceStatus.textContent='Looking for related lessons…';
 try{
  const data=await api('/api/form-experiences/related',{stage:fields.get('stage'),control:fields.get('control'),platform:fields.get('platform')||null});
  if(request!==relatedExperienceRequest)return;
  for(const item of data.experiences){
   const e=item.experience,label=x=>String(x||'unknown').replaceAll('_',' ');
   relatedExperienceList.append(element('p',`${label(e.observation)} → ${label(e.response)} · reported outcome: ${label(e.outcome)} (${item.same_platform?'same platform hint':'platform not matched'})`,'review-label'));
   if(e.note)relatedExperienceList.append(element('p',`Context: ${e.note}`));
  }
  relatedExperienceStatus.textContent=data.experiences.length?'Related observations are hints; check the current form. Search again after changing or removing a lesson.':'No related lessons found.';
 }catch(error){if(request===relatedExperienceRequest)relatedExperienceStatus.textContent=`Could not find related lessons: ${error.message}`;}
});
async function loadExperiences(restore=null){
 const request=++experienceListRequest;
 experienceStatus.textContent='Loading lessons…';
 try{
  const data=await api('/api/form-experiences/list',{});
  if(request!==experienceListRequest)return;
  const restoreFocus=restore && experiencePanel.open && document.activeElement===restore.button;
  let replacementButton=null;
  experienceList.replaceChildren();
  for(const item of data.experiences){
   const row=element('div',null,'notice experience-record');
   const e=item.experience;
   const label=x=>String(x||'unknown').replaceAll('_',' ');
   const expiry=Number.isSafeInteger(e.expires_at)?new Date(e.expires_at*1000):null;
   const expired=expiry && e.expires_at<=data.as_of;
   const future=Number.isSafeInteger(e.observed_at) && e.observed_at>data.as_of;
   let state=e.enabled?'Enabled':'Disabled';
   if(e.enabled && expired)state='Expired';
   if(e.enabled && future)state='Waiting for observation time';
   row.append(element('p',`${state} · ${label(e.stage)} · ${label(e.control)} · ${label(e.platform)}: ${label(e.observation)} → ${label(e.response)} · reported outcome: ${label(e.outcome)}`));
   if(future)row.append(element('p',`Observation recorded for ${new Date(e.observed_at*1000).toLocaleString()}`,'footnote'));
   if(expiry)row.append(element('p',`${expired?'Expired on':'Expires on'} ${expiry.toLocaleString()}`,'footnote'));
   if(e.note)row.append(element('p',`Context: ${e.note}`));
   const actions=[];
   let changing=false;
   const action=(text,operation,changes)=>{
    const button=element('button',text);
    button.type='button';
    if(restoreFocus && item.id===restore.id && operation===restore.operation)replacementButton=button;
    actions.push(button);
    button.addEventListener('click',async()=>{
     if(changing)return;
     try{
      const payload=changes();
      if(!payload)return;
      changing=true;
      button.setAttribute('aria-disabled','true');
      for(const other of actions)other.disabled=other!==button;
      await api(`/api/form-experiences/${operation}`,{...payload,id:item.id,revision:item.revision,confirmed:true});
      clearRelatedExperiences();
      await loadExperiences({id:item.id,operation,button});
     }catch(error){experienceStatus.textContent=error.message;}
     finally{
      changing=false;
      button.removeAttribute('aria-disabled');
      for(const action of actions)action.disabled=false;
     }
    });
    row.append(button);
   };
   const editLabel=element('label','Correct reported outcome');
   const edit=document.createElement('select');
   for(const [value,text] of [['unknown','Not established'],['helped','Helped in this case'],['did_not_help','Did not help']]){const option=document.createElement('option');option.value=value;option.textContent=text;edit.append(option);}
   edit.value=e.outcome;editLabel.append(edit);row.append(editLabel);
   action('Save corrected outcome','correct-outcome',()=>({outcome:edit.value}));
   const noteLabel=element('label','Correct context (optional)');
   const noteInput=document.createElement('input');noteInput.maxLength=280;noteInput.value=e.note||'';noteLabel.append(noteInput);row.append(noteLabel);
   const modelNoteLabel=element('label',null,'experience-note-permission');
   const modelNote=document.createElement('input');modelNote.type='checkbox';modelNote.checked=Boolean(e.use_note_in_model);
   modelNoteLabel.append(modelNote,element('span','Allow the local model to consider this note'));row.append(modelNoteLabel);
   action('Save corrected context','correct-note',()=>({note:noteInput.value.trim()||null,use_note_in_model:modelNote.checked}));
   const expiryLabel=element('label','Stop using from (optional)');
   const expiryInput=document.createElement('input');
   const savedDate=expiry?lessonCalendarDate(expiry):'';
   expiryInput.type='date';expiryInput.max='9999-12-31';expiryInput.value=savedDate;
   expiryLabel.append(expiryInput);row.append(expiryLabel);
   action('Save expiry','correct-expiry',()=>{
    if(!expiryInput.reportValidity() || expiryInput.value===savedDate)return null;
    return {expires_at:lessonExpiryTimestamp(expiryInput.value)};
   });
   action(e.enabled?'Disable lesson':'Enable lesson','set-enabled',()=>({enabled:!e.enabled}));
   action('Remove lesson','revoke',()=>window.confirm('Remove this lesson from future use? Old encrypted backups may still contain it.')?{}:null);
   experienceList.append(row);
  }
  experienceStatus.textContent=data.experiences.length?`${data.experiences.length} reviewed lessons. Relevant lessons may be supplied to the local model during form inspection; verify every suggestion.`:'No reviewed lessons yet.';
  if(restoreFocus)(replacementButton || experiencePanel.querySelector('summary'))?.focus();
 }catch(error){if(request===experienceListRequest)experienceStatus.textContent=`Could not load lessons: ${error.message}`;}
}
experiencePanel.addEventListener('toggle',()=>{
 if(experiencePanel.open)void loadExperiences();else experienceListRequest++;
});
experienceForm.addEventListener('submit',async event=>{
 event.preventDefault();const fields=new FormData(experienceForm),button=experienceForm.querySelector('button');
 if(!fields.has('confirmed'))return;
 button.disabled=true;experienceStatus.textContent='Saving lesson…';
 try{
  await api('/api/form-experiences/save',{confirmed:true,experience:{stage:fields.get('stage'),control:fields.get('control'),platform:fields.get('platform')||null,observation:fields.get('observation'),response:fields.get('response'),outcome:fields.get('outcome'),note:String(fields.get('note')||'').trim()||null,use_note_in_model:fields.has('use_note_in_model'),expires_at:lessonExpiryTimestamp(fields.get('expires_on'))}});
  experienceForm.elements.confirmed.checked=false;experienceForm.elements.use_note_in_model.checked=false;experienceForm.elements.note.value='';experienceForm.elements.expires_on.value='';clearRelatedExperiences();await loadExperiences();
 }catch(error){experienceStatus.textContent=`Could not save lesson: ${error.message}`;}
 finally{button.disabled=false;}
});
