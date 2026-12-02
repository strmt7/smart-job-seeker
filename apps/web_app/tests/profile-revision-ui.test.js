const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js','utf8');
const line = source.split('\n').find(value=>value.startsWith("document.querySelector('#profile-form').addEventListener('submit'"));
const api = source.match(/^async function api\([^]*?^}/m)?.[0];
assert.ok(line);
assert.ok(api);
async function run(status, response){
  let handler, sent, notice, offered=false;
  const button={disabled:false},form={querySelector:selector=>selector==='button[type=submit]'?button:null},editor={open:true};
  const context={token:'fixture',profileEditRevision:'a'.repeat(64),state:{profile:{}},autoFitPaused:true,autoFitAttempted:new Set(),
    FormData:function(){return [['first_name','Fictional draft']];},
    document:{querySelector(selector){return selector==='#profile-form'?{addEventListener(_name,fn){handler=fn;}}:editor;}},
    fetch:async(path,options)=>{
      assert.equal(path,'/api/profile');
      assert.equal(options.method,'POST');
      sent=JSON.parse(options.body);
      return {ok:status===200,status,json:async()=>response};
    },
    offerProfileRebase:async()=>{offered=true;},refresh:async()=>{},renderProfileSummary(){},scheduleAutomaticFit(){},notify(value){notice=value;}};
  vm.createContext(context);vm.runInContext(`${api}\n${line}`,context);
  await handler({preventDefault(){},currentTarget:form});
  return {context,sent,notice,button,editor,offered};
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
  assert.equal(saved.context.state.profile.first_name,'Fictional draft');
  assert.equal(saved.editor.open,false);
  console.log('Profile revision UI checks passed.');
})().catch(error=>{console.error(error);process.exitCode=1});
