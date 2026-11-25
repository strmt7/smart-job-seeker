const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('let modelInstallFollowing=false;');
const end = source.indexOf('function gpuStatusText(', start);
assert.ok(start >= 0 && end > start);

function button(hidden) {
  return {disabled: false, hidden, addEventListener(_event, handler) {
    this.click = () => handler({currentTarget: this});
  }};
}

const install = button(false);
const pause = button(true);
const choice = Object.assign(button(false), {value: 'native-qwen'});
const info = {textContent: ''};
const local = {hidden: false};
const weights = {value: 'C:/Models/reviewed weights'};
const projector = {value: ''};
const elements = new Map([
  ['#model-install', install], ['#model-install-pause', pause],
  ['#model-install-choice', choice], ['#model-install-info', info],
  ['#model-install-source', local], ['#model-install-weights', weights],
  ['#model-install-projector', projector],
]);
const store = new Map([['waypoint-model-install', 'fixture-task']]);
const calls = [];
const context = {
  document: {querySelector: selector => elements.get(selector)},
  sessionStorage: {
    getItem: key => store.get(key) || null,
    setItem: (key, value) => store.set(key, value),
    removeItem: key => store.delete(key),
  },
  setTimeout: handler => handler(),
  api: async (path, body) => {
    calls.push([path, body]);
    return {status: 'complete', result: {engine: 'llama.cpp', verified: false}};
  },
};

(async () => {
  const follow = vm.runInNewContext(source.slice(start, end).replace('void recoverModelInstall();', '')+'; followModelInstall', context);
  await follow('fixture-task');
  assert.equal(local.hidden, true);
  assert.equal(calls[0][0], '/api/model-install/status');
  assert.equal(store.size, 0);
  assert.equal(install.disabled, false);
  assert.match(info.textContent, /could not be verified/);

  let terminal;
  let pollCount = 0;
  let waiting;
  const atSecondPoll = new Promise(resolve => { waiting = resolve; });
  context.api = async (path, body) => {
    calls.push([path, body]);
    if(path.endsWith('/start')) return {task_id: 'native-task'};
    if(path.endsWith('/cancel')) {
      terminal({status: 'failed', error: 'Native model installation paused. Start it again to resume.'});
      return {cancel_requested: true};
    }
    if(++pollCount === 1) return {status: 'running', can_pause: true, phase: 'Downloading native model files', completed: 1, total: 4};
    return new Promise(resolve => { terminal = resolve; waiting(); });
  };
  const active = install.click();
  await atSecondPoll;
  assert.equal(install.disabled, true);
  assert.equal(pause.hidden, false);
  assert.match(info.textContent, /25%/);
  await pause.click();
  await active;
  assert.equal(calls.at(-1)[0], '/api/model-install/cancel');
  assert.equal(calls.at(-1)[1].task_id, 'native-task');
  assert.match(info.textContent, /resume/);
  assert.equal(store.size, 0);
  assert.equal(pause.hidden, true);

  context.api = async (path, body) => {
    calls.push([path, body]);
    return path.endsWith('/start') ? {task_id: 'resumed'} :
      {status: 'complete', result: {engine: 'llama.cpp', verified: true}};
  };
  await install.click();
  assert.equal(calls.at(-2)[1].model, 'native-qwen');
  assert.equal(calls.at(-2)[1].source, undefined);
  assert.match(info.textContent, /Qwen 3\.8 27B is verified/);
  assert.equal(store.size, 0);
  assert.equal(install.disabled, false);
  choice.value = 'native-qwen-import';
  choice.click();
  assert.equal(local.hidden, false);
  const countBeforeMissingPath = calls.length;
  await install.click();
  assert.equal(calls.length, countBeforeMissingPath);
  assert.match(info.textContent, /Enter paths/);
  projector.value = 'D:/Vision/projector.gguf';
  await install.click();
  assert.equal(calls.at(-2)[1].model, 'native-qwen-import');
  assert.equal(calls.at(-2)[1].source.weights, weights.value);
  assert.equal(calls.at(-2)[1].source.projector, projector.value);
  assert.match(info.textContent, /Qwen 3\.8 27B is verified/);
  assert.equal(pause.hidden, true);
  console.log('Model installation UI checks passed.');
})().catch(error => {console.error(error); process.exitCode = 1;});

const html = fs.readFileSync('apps/web_app/web/index.html', 'utf8');
assert.match(html, /<select id="model-install-choice"><option value="native-qwen">/);
assert.match(html, /<option value="native-qwen-import">Copy local Qwen files<\/option>/);
const installChoices = html.match(/<select id="model-install-choice">([^<]*(?:<option[^>]+>[^<]*<\/option>)*)<\/select>/);
assert.equal(installChoices?.[1].match(/<option /g).length, 2);
