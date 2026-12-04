const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('async function readRankedWorkspace(');
const end = source.indexOf("document.querySelector('#document-filter').addEventListener", start);
assert.ok(start >= 0 && end > start);
const deferred = [];
function selectControl() {
  return {value: '', options: [], rebuilds: 0, replaceChildren(fragment) {
    this.options = fragment.children;
    this.rebuilds++;
  }};
}
const nodes = new Map();
const remembered = [];
let recoveryEntries = 0;
function node() { return {textContent:'',replaceChildren(){},append(){}}; }
const form = {elements:{cv_template_id:selectControl(),cover_template_id:selectControl(),first_name:{value:''}}};
const context = {
  rankedRecovery:false,
  showRankedRecovery(){ recoveryEntries++; context.rankedRecovery = true; },
  setRankedRecovery(active){ context.rankedRecovery = active; },
  rememberRankedPagesOnReload(value){ remembered.push(value); },
  performance, setTimeout, stateRefreshIssued:0,stateRefreshApplied:0,state:{},jobObservationSnapshotAt:0,profileEditBaseline:{first_name:'old draft base'},profileEditRevision:'a'.repeat(64),
  rankedRefreshPending:new Set(),
  documentLibrarySequence:0,documentLibraryTemplates:null,documentLibraryInitialized:false,profileSummarySequence:0,qualificationSequence:0,
  selectedJobs:new Set(),reviewSelectedJobs:new Set(),selectionReconciled:false,profileLoaded:true,
  api:()=>new Promise((resolve,reject)=>deferred.push({resolve,reject})),
  resetReviewedOrder(){},renderProfileSummary(){},reconcileJobSelection(){},updateReviewSelection(){},renderJobs(){},renderReviewQueue(){},renderDocuments(){},scheduleAutomaticFit(){},
  qualificationCorrectionControl:node,qualificationSplitControl:()=>null,
  element:node,Option:function(label,value){this.textContent=label;this.value=value;},FormData:function(form){return [['first_name',form.elements.first_name.value]];},
  document:{createDocumentFragment(){return {children:[],append(child){this.children.push(child);}};},querySelector(selector){if(selector==='#profile-form')return form;if(!nodes.has(selector))nodes.set(selector,node());return nodes.get(selector);}},
};
vm.createContext(context);
vm.runInContext(source.slice(source.indexOf('function jobNeedsAvailabilityReview('), source.indexOf('function reconcileJobSelection(')), context);
vm.runInContext(source.slice(source.indexOf('function setTemplateOptions('), source.indexOf('function documentJobCheckLines(')),context);
const templatesStart = source.indexOf('function currentDocumentTemplates(');
vm.runInContext(source.slice(templatesStart,source.indexOf('function renderDocuments(',templatesStart)),context);
vm.runInContext(source.slice(start, end),context);
const data = marker => ({jobs:[],facts:[],reviews:[],documents:[],profile:{},sealing:marker});
const staged = (id, state = 'shortlisted', rest = {}) => ({ job: { id, state }, ...rest });
const reviewRows = [
  staged('known-prepared', 'prepared'),
  staged('archived', 'shortlisted', { archived: true }),
  staged('closed', 'shortlisted', { jobicy_status: { status: 'closed' } }),
  staged('unknown', 'shortlisted', { jobicy_status: { status: 'unknown' } }),
  staged('discovered', 'discovered'),
  staged('known-shortlist'),
];
assert.deepEqual(Array.from(context.selectedReviewJobIds(
  new Set(['known-shortlist', 'archived', 'closed', 'unknown', 'known-prepared', 'discovered', 'missing']),
  reviewRows,
)), ['known-prepared', 'known-shortlist']);
function* prefixOnly() {
  yield reviewRows[0];
  yield reviewRows.at(-1);
  throw new Error('Unexpected scan after all selected reviews were found');
}
assert.deepEqual(Array.from(context.selectedReviewJobIds(
  new Set(['known-shortlist', 'known-prepared']), prefixOnly(),
)), ['known-prepared', 'known-shortlist']);
assert.deepEqual(Array.from(context.selectedReviewJobIds(new Set(), prefixOnly())), []);
(async()=>{
  context.reviewSelectedJobs = new Set(['archived', 'known-shortlist', 'missing', 'known-prepared']);
  const first=context.refresh(),second=context.refresh();
  assert.deepEqual([...context.rankedRefreshPending],[1,2]);
  deferred[1].resolve({...data('newer'), jobs: reviewRows});
  await second;
  assert.deepEqual([...context.reviewSelectedJobs], ['known-shortlist', 'known-prepared']);
  deferred[0].resolve(data('older'));
  await first;
  assert.deepEqual([...context.reviewSelectedJobs], ['known-shortlist', 'known-prepared']);
  assert.equal(context.rankedRefreshPending.size,0);
  assert.equal(context.state.sealing,'newer');
  assert.equal(context.stateRefreshApplied,2);
  const third=context.refresh(),fourth=context.refresh();
  deferred[3].reject(new Error('offline'));
  await assert.rejects(fourth,/offline/);
  deferred[2].resolve(data('last successful'));
  await third;
  assert.equal(context.rankedRefreshPending.size,0);
  assert.equal(context.state.sealing,'last successful');
  assert.equal(context.profileEditBaseline.first_name,'old draft base');
  context.profileLoaded=false;
  const fifth=context.refresh();deferred[4].resolve({...data('initial'),profile:{first_name:'Fictional'},profile_revision:'c'.repeat(64)});await fifth;
  assert.equal(context.profileEditBaseline.first_name,'Fictional');assert.equal(context.profileEditRevision,'c'.repeat(64));
  const fenced=context.refresh();
  context.stateRefreshApplied=context.stateRefreshIssued;
  deferred[5].resolve(data('before visibility save'));
  await fenced;
  assert.equal(context.state.sealing,'initial');
  const jobs = context.refresh();
  const library = context.refreshDocumentLibrary();
  deferred[7].resolve({documents:[{id:'current',name:'Current.pdf'}],templates:{cv_template_id:'current'},unreadable_documents:2});
  await library;
  deferred[6].resolve({...data('jobs refreshed'),documents:[{id:'older',name:'Older.pdf'}],unreadable_documents:1});
  await jobs;
  assert.equal(context.state.sealing,'jobs refreshed');
  assert.equal(context.state.documents[0].id,'current');
  assert.equal(context.state.unreadable_documents,2);
  const later = context.refresh();
  deferred[8].resolve({...data('later'),documents:[{id:'later',name:'Later.pdf'}]});
  await later;
  assert.equal(context.state.documents[0].id,'later');
  assert.equal(context.documentLibraryTemplates,null);
  assert.equal(context.state.unreadable_documents,0);
  const rank = context.refresh(), scoped = context.refreshSavedProfile();
  deferred[10].resolve({profile:{first_name:'Current profile',cv_template_id:'current'},profile_revision:'d'.repeat(64)});
  await scoped;
  deferred[9].resolve({...data('older ranking'),profile:{first_name:'Older profile',cv_template_id:'older'},profile_revision:'e'.repeat(64)});
  await rank;
  assert.equal(context.state.sealing,'older ranking');
  assert.equal(context.state.profile.first_name,'Current profile');
  assert.equal(context.state.profile_revision,'d'.repeat(64));
  assert.equal(context.currentDocumentTemplates().cv_template_id,'current');
  assert.equal(context.profileEditBaseline.first_name,'Fictional');
  assert.equal(context.profileEditRevision,'c'.repeat(64));
  const rankWithOldFacts = context.refresh(), qualifications = context.refreshSavedQualifications();
  deferred[12].resolve([{id:'current',text:'Fictional corrected qualification',requires_review:false}]);
  await qualifications;
  deferred[11].resolve({...data('older qualifications'),facts:[{id:'old',text:'Fictional original qualification',requires_review:false}]});
  await rankWithOldFacts;
  assert.equal(context.state.facts[0].id,'current');
  const invalidFacts = context.refreshSavedQualifications();
  deferred[13].resolve([{id:'invalid',text:'Missing review state'}]);
  await assert.rejects(invalidFacts,/Current qualifications are unavailable/);
  assert.equal(context.state.facts[0].id,'current');
  const limit = Object.assign(new Error('Workspace snapshot limit'), {code:'workspace_snapshot_limit'});
  const staleLimit = context.refresh(), good = context.refresh();
  deferred[15].resolve(data('rank current'));
  await good;
  deferred[14].reject(limit);
  await assert.rejects(staleLimit, /snapshot limit/);
  assert.equal(recoveryEntries, 0);
  const recentLimit = context.refresh();
  deferred[16].reject(limit);
  await assert.rejects(recentLimit, /snapshot limit/);
  assert.equal(recoveryEntries, 1);
  assert.equal(context.state.sealing,'rank current');
  const recovered = context.refresh();
  deferred[17].resolve(data('smaller rank'));
  await recovered;
  assert.equal(context.rankedRecovery, false);
  assert.equal(context.state.sealing,'smaller rank');
  assert.deepEqual(remembered, [false]);
  const invalidWarm = context.refresh();
  deferred.at(-1).resolve({...data('invalid'), jobs: null});
  await assert.rejects(invalidWarm, /response is incomplete/);
  assert.equal(context.state.sealing, 'smaller rank');
  assert.equal(context.rankedRecovery, false);
  context.stateRefreshApplied = 0;
  context.state = {};
  const coldTimeout = context.refresh();
  deferred.at(-1).reject(Object.assign(new Error('The read worker timed out'), {httpStatus:503}));
  await assert.rejects(coldTimeout, /timed out/);
  assert.equal(context.rankedRecovery, true);
  assert.equal(recoveryEntries, 2);
  const coldRetry = context.refresh();
  deferred.at(-1).resolve(data('recovered after timeout'));
  await coldRetry;
  assert.equal(context.rankedRecovery, false);
  assert.equal(context.state.sealing, 'recovered after timeout');
  context.stateRefreshApplied = 0;
  context.state = {};
  const invalidCold = context.refresh();
  deferred.at(-1).resolve({...data('invalid'), evidence_lists: null});
  await assert.rejects(invalidCold, /evidence response is incomplete/);
  assert.equal(context.rankedRecovery, true);
  assert.equal(recoveryEntries, 3);
  assert.equal(context.rankedRefreshPending.size, 0);
  const template = selectControl();
  const saved = [{id:'present',name:'CV  draft.pdf'}, {id:'other',name:'Other.PDF'}];
  context.setTemplateOptions(template,'missing-id',saved);
  assert.equal(template.value,'missing-id');
  assert.match(template.options.at(-1).textContent,/Unavailable document/);
  const previousOptions = template.options;
  context.setTemplateOptions(template,'missing-id',saved.map(doc => ({...doc})));
  assert.equal(template.options,previousOptions);
  assert.equal(template.rebuilds,1);
  context.setTemplateOptions(template,'missing-id',[{id:'missing-id',name:'Restored.docx'}]);
  assert.equal(template.options.at(-1).textContent,'Restored.docx');
  assert.equal(template.value,'missing-id');
  assert.equal(template.rebuilds,2);
  context.setTemplateOptions(template,'',saved);
  const ordered = template.options;
  context.setTemplateOptions(template,'other',saved);
  assert.equal(template.options,ordered);
  assert.equal(template.value,'other');
  context.setTemplateOptions(template,'other',saved.slice().reverse());
  assert.deepEqual(template.options.map(option => option.value),['','other','present']);
  assert.equal(template.value,'other');
  context.setTemplateOptions(template,'other',[{id:'other',name:'Other revised.pdf'}, saved[0]]);
  assert.equal(template.options[1].textContent,'Other revised.pdf');
  context.setTemplateOptions(template,'',[]);
  assert.equal(template.value,'');assert.equal(template.options.length,1);
  console.log('State refresh ordering checks passed.');
})().catch(error=>{console.error(error);process.exitCode=1});
