const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js','utf8');
const start = source.indexOf('function gpuStatusText(');
const end = source.indexOf("document.querySelector('#gpu-status')",start);
assert.ok(start >= 0 && end > start);
const format = vm.runInNewContext(`${source.slice(start,end)}; gpuStatusText`);
assert.match(format({state:'unavailable',adapters:[]}), /could not be sampled/);
assert.match(format({state:'unsupported'}), /unavailable/);
assert.match(format({state:'incomplete',adapters:[{name:'fixture',total_bytes:1024,used_bytes:null}]}), /incomplete/);
assert.match(format({state:'sampled',adapters:[{name:'fixture',total_bytes:1073741824,used_bytes:0}]}), /0.00 GiB used \/ 1.00 GiB dedicated/);
const nativeStart = source.indexOf('function nativeRuntimeStatusText(');
const nativeEnd = source.indexOf('let nativeStatusRequest', nativeStart);
assert.ok(nativeStart >= 0 && nativeEnd > nativeStart);
const formatNative = vm.runInNewContext(`${source.slice(nativeStart, nativeEnd)}; nativeRuntimeStatusText`);
const strata = formatNative({engine:'Strata', model:'Fixture', requested_context_tokens:262144});
assert.match(strata, /Fixture.*shared Strata.*maximum.*262,144 tokens.*xhigh/);
assert.doesNotMatch(strata, /verified|connected|is loaded|private session/);
const nativeCheck = {display_name:'Fixture', requested_context_tokens:65536, last_check:{
  checked_at:1, result:{context_tokens:65536, device:'Vulkan0', reasoning_effort:'xhigh', verified_completions:2}
}};
assert.match(formatNative(nativeCheck), /Selected device Vulkan0/);
assert.doesNotMatch(formatNative(nativeCheck), /decode/);
nativeCheck.last_check.result.memory = {};
assert.match(formatNative(nativeCheck), /Selected device Vulkan0.*Windows GPU memory sample unavailable/);
Object.assign(nativeCheck.last_check.result, {
  device_name:'Fixture GPU',
  decode_timing:{completions:2, tokens:40, elapsed_ms:2000},
  memory:{gpu_process_sample:{dedicated_bytes:3 * 1073741824, shared_bytes:11 * 1073741824}}
});
assert.match(formatNative(nativeCheck), /Selected device Fixture GPU \(Vulkan0\)/);
assert.match(formatNative(nativeCheck), /llama\.cpp decode 20\.0 tok\/s \(40 tokens\)/);
assert.match(formatNative(nativeCheck), /3\.00 GiB dedicated, 11\.00 GiB shared/);
nativeCheck.last_check.result.decode_timing.completions = 3;
assert.doesNotMatch(formatNative(nativeCheck), /decode/);
console.log('GPU status UI checks passed.');
