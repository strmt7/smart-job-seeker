const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js','utf8');
const binding = source.match(/^document\.querySelector\('#profile-form'\)\.addEventListener\('submit',[\s\S]*?^}\);/m)?.[0];
const api = source.match(/^async function api\([^]*?^}/m)?.[0];
assert.ok(binding);
assert.ok(api);
async function run(status, response, { laterEdit = false, refreshFailure = false, rankedRecovery = false } = {}){
  let handler, sent, notice, offered=false;
  const reads=[];
  let firstName = 'Fictional draft';
  const button={disabled:false};
  const form={contains:focused=>focused===button,querySelector:selector=>selector==='button[type=submit]'?button:null};
  const summary={focus(){document.activeElement=this;}};
  const editor={open:true,querySelector:()=>summary};
  const document={activeElement:button,querySelector(selector){return selector==='#profile-form'?{addEventListener(_name,fn){handler=fn;}}:editor;}};
  const context={token:'fixture',profileEditRevision:'a'.repeat(64),state:{profile:{}},autoFitPaused:true,autoFitAttempted:new Set(),rankedRecovery,stateRefreshApplied:rankedRecovery?0:1,
    FormData:function(){return [['first_name',firstName]];}, document,
    fetch:async(path,options)=>{
      assert.equal(path,'/api/profile');
      assert.equal(options.method,'POST');
      sent=JSON.parse(options.body);
      if (laterEdit) firstName = 'New unsaved edit';
      return {ok:status===200,status,json:async()=>response};
    },
    offerProfileRebase:async()=>{offered=true;},
    refreshSavedProfile:async()=>{reads.push('profile');},
    refresh:async()=>{
      reads.push('ranking');
      if (refreshFailure) throw new Error('Fictional refresh failure');
      context.state.profile={first_name:'A newer saved profile'};
    },scheduleAutomaticFit(){},notify(value){notice=value;}};
  vm.createContext(context);vm.runInContext(`${api}\n${binding}`,context);
  await handler({preventDefault(){},currentTarget:form});
  return {context,sent,notice,button,editor,offered,firstName,summary,document,reads};
}
(async()=>{
  const stale=await run(409,{code:'profile_changed',error:'A different tab saved your details.'});
  assert.equal(stale.sent._expected_profile_revision,'a'.repeat(64));
  assert.equal(stale.context.profileEditRevision,'a'.repeat(64));
  assert.equal(stale.editor.open,true);
  assert.equal(stale.offered,true);
  assert.equal(stale.notice,'A different tab saved your details.');
  assert.equal(stale.button.disabled,false);
  const unrelated=await run(400,{error:'Personal details changed in another session.'});
  assert.equal(unrelated.offered,false);
  assert.equal(unrelated.editor.open,true);
  const saved=await run(200,{ok:true,profile_revision:'b'.repeat(64)});
  assert.equal(saved.context.profileEditRevision,'b'.repeat(64));
  assert.equal(saved.context.state.profile.first_name,'A newer saved profile');
  assert.deepEqual(saved.reads,['ranking']);
  assert.equal(saved.editor.open,false);
  assert.equal(saved.document.activeElement,saved.summary);
  const pending=await run(200,{ok:true,profile_revision:'b'.repeat(64)},{laterEdit:true});
  assert.equal(pending.editor.open,true);
  assert.equal(pending.firstName,'New unsaved edit');
  assert.equal(pending.context.profileEditBaseline.first_name,'Fictional draft');
  assert.match(pending.notice,/latest changes are still open/);
  const failedRefresh=await run(200,{ok:true,profile_revision:'b'.repeat(64)},{refreshFailure:true});
  assert.equal(failedRefresh.editor.open,true);
  assert.equal(failedRefresh.context.profileEditRevision,'b'.repeat(64));
  assert.match(failedRefresh.notice,/Personal details saved\. The workspace could not refresh/);
  const scoped=await run(200,{ok:true,profile_revision:'b'.repeat(64)},{rankedRecovery:true});
  assert.deepEqual(scoped.reads,['profile']);
  assert.equal(scoped.editor.open,false);
  assert.equal(scoped.document.activeElement,scoped.summary);
  console.log('Profile revision UI checks passed.');
})().catch(error=>{console.error(error);process.exitCode=1});
