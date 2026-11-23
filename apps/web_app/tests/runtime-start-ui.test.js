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
const buttons = ['ollama', 'llama.cpp'].map(runtime => ({
  disabled: false,
  dataset: {runtimeStart: runtime},
  addEventListener(_event, handler) { this.click = () => handler({currentTarget: this}); },
}));
let reply = {already_running: false};
const nativeStatus = {display_name:'Reviewed Qwen', requested_context_tokens:65536, last_check:null};
const context = {
  window: {},
  document: {querySelector: selector => selector==='#native-runtime-info'?nativeInfo:info, querySelectorAll: () => buttons},
  sessionStorage: {
    getItem: key => store.get(key) || null,
    setItem: (key, value) => store.set(key, value),
    removeItem: key => store.delete(key),
  },
  setTimeout: handler => handler(),
  api: async (path, body) => {
    if (path==='/api/model-status') return nativeStatus;
    assert.ok(buttons.every(button => button.disabled));
    calls.push([path, body]);
    return path.endsWith('/start') ? {task_id: 'fixture'} : {status: 'complete', result: reply};
  },
};

(async () => {
  vm.runInNewContext(source.slice(start, end).replace('void recoverRuntimeStart();', ''), context);
  await buttons[0].click();
  assert.deepEqual(calls.map(call => call[0]), ['/api/runtime-start/start', '/api/runtime-start/status']);
  assert.equal(calls[0][1].engine,'ollama');
  assert.match(nativeInfo.textContent,/65,536 tokens requested/);
  assert.equal(store.size, 0);
  assert.match(info.textContent, /No model was loaded/);
  reply = {already_running: false, owned_by_app: true};
  await buttons[0].click();
  assert.match(info.textContent, /will close with Smart Jobseeker/);
  reply = {already_running: true};
  await buttons[0].click();
  assert.equal(info.textContent, 'Ollama is already available.');
  reply = {engine:'llama.cpp',context_tokens:65536,stopped:true,vision_verified:true,verified_completions:2,device:'Vulkan0',reasoning_effort:'xhigh'};
  nativeStatus.last_check = {checked_at:1700000000,result:reply};
  await buttons[1].click();
  assert.equal(calls.at(-2)[1].engine, 'llama.cpp');
  assert.match(info.textContent, /passed both checks and the runtime has closed/);
  assert.match(nativeInfo.textContent,/Last check .*65,536 effective tokens.*Vulkan0.*xhigh.*Text and vision verified.*Runtime closed/);
  reply = {...reply, stopped: false};
  await buttons[1].click();
  assert.match(info.textContent, /incomplete/);
  assert.ok(buttons.every(button => !button.disabled));
  assert.equal(store.size, 0);
  console.log('Runtime startup UI checks passed.');
})().catch(error => {console.error(error); process.exitCode = 1;});
