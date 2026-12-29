const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('let runtimeStartFollowing=false;');
const end = source.indexOf('let modelInstallFollowing=false;', start);
assert.ok(start >= 0 && end > start);

const store = new Map();
const calls = [];
const info = {textContent: ''};
const nativeInfo = {textContent: ''};
const buttons = [{
  disabled: false,
  addEventListener(_event, handler) { this.click = () => handler({currentTarget: this}); },
}];
let reply = {already_running: false};
const fileControls = [{tagName:'DETAILS',hidden:true},{tagName:'OPTION',hidden:true,disabled:true}];
const nativeStatus = {engine:'llama.cpp',display_name:'Reviewed Qwen', requested_context_tokens:65536, last_check:null};
let statusUnavailable = false;
const context = {
  window: {},
  document: {querySelector: selector => selector==='#native-runtime-info'?nativeInfo:info,
    querySelectorAll: selector => selector==='[data-file-model-only]' ? fileControls : buttons},
  sessionStorage: {
    getItem: key => store.get(key) || null,
    setItem: (key, value) => store.set(key, value),
    removeItem: key => store.delete(key),
  },
  setTimeout: handler => handler(),
  api: async (path, body) => {
    if (path==='/api/model-status') {
      if (statusUnavailable) throw Error('Settings unavailable');
      return {...nativeStatus};
    }
    assert.ok(buttons.every(button => button.disabled));
    calls.push([path, body]);
    return path.endsWith('/start') ? {task_id: 'fixture'} : {status: 'complete', result: reply};
  },
};

(async () => {
  vm.runInNewContext(source.slice(start, end).replace('void recoverRuntimeStart();', ''), context);
  await buttons[0].click();
  assert.deepEqual(calls.map(call => call[0]), ['/api/runtime-start/start', '/api/runtime-start/status']);
  assert.equal(calls[0][1].engine,'llama.cpp');
  assert.ok(fileControls.every(control => !control.hidden));
  assert.equal(fileControls[1].disabled, false);
  assert.match(nativeInfo.textContent,/65,536 tokens requested/);
  assert.equal(store.size, 0);
  assert.match(info.textContent, /incomplete/);
  reply = {engine:'llama.cpp',context_tokens:65536,stopped:true,vision_verified:true,verified_completions:2,device:'Vulkan0',reasoning_effort:'xhigh'};
  nativeStatus.last_check = {checked_at:1700000000,result:reply};
  await buttons[0].click();
  assert.equal(calls.at(-2)[1].engine, 'llama.cpp');
  assert.match(info.textContent, /passed both checks and the runtime has closed/);
  assert.match(nativeInfo.textContent,/Last check .*65,536 effective tokens.*Vulkan0.*xhigh.*Text and vision verified.*Runtime closed/);
  assert.doesNotMatch(nativeInfo.textContent, /sampled free RAM|runtime commit|runtime GPU memory/);
  const gib = 1024 ** 3;
  reply.memory = {host_sample_count:40, minimum_sampled_host_free_bytes:11.25*gib,
    peak_job_commit_bytes:16.5*gib, job_commit_limit_bytes:20*gib,
    gpu_process_sample:{sampled_at_unix_ms:1700000000000, dedicated_bytes:12.75*gib, shared_bytes:0}};
  await context.refreshNativeRuntimeStatus();
  assert.match(nativeInfo.textContent, /Lowest sampled free RAM 11\.25 GiB/);
  assert.match(nativeInfo.textContent, /Peak runtime commit 16\.50 GiB \(20\.00 GiB limit\)/);
  assert.match(nativeInfo.textContent, /Sampled runtime GPU memory 12\.75 GiB dedicated, 0\.00 GiB shared/);
  reply.memory.peak_job_commit_bytes = null;
  reply.memory.gpu_process_sample.shared_bytes = null;
  await context.refreshNativeRuntimeStatus();
  assert.match(nativeInfo.textContent, /Lowest sampled free RAM 11\.25 GiB/);
  assert.doesNotMatch(nativeInfo.textContent, /Peak runtime commit/);
  assert.doesNotMatch(nativeInfo.textContent, /GiB shared/);
  reply = {...reply, stopped: false};
  await buttons[0].click();
  assert.match(info.textContent, /incomplete/);
  assert.ok(buttons.every(button => !button.disabled));
  assert.equal(store.size, 0);
  Object.assign(nativeStatus,{engine:'Strata',model:'Muse-Glimmer',display_name:'Muse Glimmer 1.5 30B',requested_context_tokens:262144});
  await context.refreshNativeRuntimeStatus();
  assert.match(nativeInfo.textContent, /Muse Glimmer.*shared Strata.*maximum.*262,144.*xhigh/);
  assert.ok(fileControls.every(control => control.hidden));
  assert.equal(fileControls[1].disabled, true);
  assert.doesNotMatch(nativeInfo.textContent, /Last check/);
  reply = {engine:'Strata',model:'Muse-Glimmer',backend:'HIP',connection:'owned',listener_closed:true,admission_limit:3,context_tokens:262144,stopped:true,vision_verified:true,
    settings_source:'strata',draft_k:15,verified_completions:2,reasoning_effort:'xhigh',reasoning_present:true,image_tokens:38};
  await buttons[0].click();
  assert.equal(calls.at(-2)[1].engine, 'Strata');
  assert.match(info.textContent, /incomplete/);
  Object.assign(reply, {connection:'shared', listener_closed:false});
  await buttons[0].click();
  assert.match(info.textContent, /Text and vision passed.*saved in Strata/);
  reply.admission_limit = 4;
  await buttons[0].click();
  assert.match(info.textContent, /incomplete/);
  reply.admission_limit = 3;
  reply.image_tokens = 0;
  await buttons[0].click();
  assert.match(info.textContent, /incomplete/);
  reply.image_tokens = 38;
  for (const change of [{model:'previous-model'}, {engine:'llama.cpp',context_tokens:65536},
    {context_tokens:65536}, {verified_completions:3}, {image_tokens:'38'}, {draft_k:7}, {settings_source:'client'}]) {
    const saved = reply;
    reply = {...saved,...change};
    await buttons[0].click();
    assert.match(info.textContent, /incomplete/);
    reply = saved;
  }
  statusUnavailable = true;
  await context.refreshNativeRuntimeStatus();
  const count = calls.length;
  await buttons[0].click();
  assert.equal(calls.length, count);
  assert.ok(fileControls.every(control => control.hidden));
  assert.match(nativeInfo.textContent, /Settings unavailable/);
  statusUnavailable = false;
  await buttons[0].click();
  assert.equal(calls.at(-2)[1].engine, 'Strata');
  console.log('Runtime startup UI checks passed.');
})().catch(error => {console.error(error); process.exitCode = 1;});
