'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

function control(initial = {}) {
  return {
    listeners: {}, value: '', textContent: '', disabled: false, ...initial,
    addEventListener(event, handler) { this.listeners[event] = handler; },
  };
}

(async () => {
  const window = {};
  vm.runInNewContext(fs.readFileSync('apps/web_app/web/model-preferences.js', 'utf8'), {window});
  const summary = control();
  const reset = control();
  const submit = control();
  const stop = control({hidden: true});
  const elements = Object.fromEntries(
    ['model_name', 'weights', 'projector', 'context_tokens'].map(name => [name, control()]),
  );
  const form = control({
    elements,
    querySelector: selector => ({
      '#native-model-status': summary,
      '[data-native-model-default]': reset,
      '[type="submit"]': submit,
    }[selector]),
    reset() { for (const field of Object.values(elements)) field.value = ''; },
  });
  let saved = {revision: 4, choice: {name: 'Fixture model', context_tokens: 65536,
    weights: {path: 'C:/fictional/weights.gguf'}, projector: {path: 'C:/fictional/vision.gguf'}}};
  let conflict = true;
  let selected;
  let stopped;
  const messages = [];
  let reads = 0, pendingRead;
  const panel = window.WaypointModelPreferences.mountNative(form, {
    stop, deferred: true, refreshStatus: async () => {},
    message: text => messages.push(text),
    activate: async request => { selected = request; },
    api: async (path, body) => {
      if (path === '/api/runtime-start/cancel') { stopped = body.task_id; return {}; }
      assert.equal(path, '/api/native-model-preferences');
      if (!body) { reads++; return pendingRead ?? saved; }
      assert.equal(body.revision, saved.revision);
      if (conflict) throw Error('Model settings changed');
      saved = {revision: 5, choice: null};
      return saved;
    },
  });
  await panel.refresh();
  await reset.listeners.click();
  assert.equal(reads, 0);
  assert.ok(reset.disabled && submit.disabled && elements.weights.disabled);
  let resolve;
  pendingRead = new Promise(done => { resolve = done; });
  panel.setEnabled(true);
  panel.setEnabled(false);
  resolve(saved);
  await new Promise(done => setImmediate(done));
  assert.equal(elements.weights.value, '');
  assert.ok(reset.disabled && submit.disabled);
  pendingRead = null;
  panel.setEnabled(true);
  await new Promise(resolve => setImmediate(resolve));
  assert.match(summary.textContent, /Fixture model.*65,536 tokens/);
  assert.equal(elements.weights.value, saved.choice.weights.path);
  elements.weights.value = '  "C:/fictional/new.gguf"  ';
  await form.listeners.submit({preventDefault() {}});
  assert.equal(selected.engine, 'llama.cpp');
  assert.equal(selected.selection.revision, 4);
  assert.equal(selected.selection.candidate.weights, 'C:/fictional/new.gguf');
  assert.equal(selected.selection.candidate.projector, saved.choice.projector.path);
  panel.setBusy(true);
  assert.equal(submit.disabled, true);
  assert.equal(elements.weights.disabled, true);
  panel.setStop('owned-task');
  assert.equal(stop.hidden, false);
  await stop.listeners.click();
  assert.equal(stopped, 'owned-task');
  assert.equal(stop.hidden, true);
  panel.setBusy(false);
  await reset.listeners.click();
  assert.equal(messages.at(-1), 'Model settings changed');
  assert.equal(saved.revision, 4);
  conflict = false;
  await reset.listeners.click();
  assert.equal(saved.revision, 5);
  assert.match(summary.textContent, /reviewed Qwen/i);
  assert.equal(elements.weights.value, '');
  const html = fs.readFileSync('apps/web_app/web/index.html', 'utf8');
  assert.match(html, /<details class="native-model-settings" data-file-model-only hidden>/);
  assert.match(html, /<div data-file-model-only hidden><label>Install a local model/);
  assert.match(html, /<option value="llama-cpp" data-file-model-only hidden disabled>/);
  assert.ok(html.indexOf('/model-preferences.js') < html.indexOf('/app.js'));
  assert.doesNotMatch(html, /id="model-inventory"/i);
  console.log('Native model selection, revision conflict and Stop checks passed.');
})().catch(error => { console.error(error); process.exitCode = 1; });
