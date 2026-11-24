(() => {
  'use strict';
  function mountNative(form, dependencies) {
    if (!form) return null;
    const {api, activate, message, stop, refreshStatus} = dependencies;
    const summary = form.querySelector('#native-model-status');
    const reset = form.querySelector('[data-native-model-default]');
    const submit = form.querySelector('[type="submit"]');
    const fields = form.elements;
    let revision = null, busy = false, stopTask = null;

    function controls() {
      for (const field of [fields.model_name, fields.weights, fields.projector, fields.context_tokens]) field.disabled = busy;
      submit.disabled = reset.disabled = busy || revision === null;
    }
    function setBusy(value) {
      busy = value;
      controls();
    }
    function setStop(task) {
      if (task === stopTask) return;
      stopTask = task;
      stop.hidden = !task;
      stop.disabled = false;
    }
    function apply(value, loadFields) {
      const choice = value?.choice;
      if (!Number.isSafeInteger(value?.revision) || value.revision < 0 || (choice !== null &&
        (typeof choice?.name !== 'string' || ![32768, 65536].includes(choice.context_tokens) ||
        typeof choice.weights?.path !== 'string' || typeof choice.projector?.path !== 'string'))) {
        throw Error('Native model settings could not be verified.');
      }
      revision = value.revision;
      summary.textContent = choice ? `Selected model: ${choice.name} · ${choice.context_tokens.toLocaleString()} tokens` :
        value.needs_native_choice ? 'Choose a native GGUF pair or select reviewed Qwen.' : 'Selected model: reviewed Qwen 3.8 27B · 65,536 tokens';
      if (loadFields && choice && !fields.model_name.value && !fields.weights.value && !fields.projector.value) {
        fields.model_name.value = choice.name;
        fields.weights.value = choice.weights.path;
        fields.projector.value = choice.projector.path;
        fields.context_tokens.value = String(choice.context_tokens);
      }
    }
    async function refresh(loadFields = false) {
      try { apply(await api('/api/native-model-preferences'), loadFields); }
      catch (error) { summary.textContent = error.message; revision = null; }
      controls();
    }
    form.addEventListener('submit', async event => {
      event.preventDefault();
      if (busy || revision === null) return;
      const path = field => field.value.trim().replace(/^"(.*)"$/, '$1');
      const candidate = {name: fields.model_name.value.trim(), weights: path(fields.weights),
        projector: path(fields.projector), context_tokens: Number(fields.context_tokens.value)};
      await activate({engine: 'llama.cpp', selection: {revision, candidate}}, 'Checking the files and reading a fictional form…');
    });
    reset.addEventListener('click', async () => {
      if (busy || revision === null) return;
      setBusy(true);
      try {
        apply(await api('/api/native-model-preferences', {revision}), false);
        form.reset();
        message('Reviewed Qwen is selected.');
        await refreshStatus();
      } catch (error) {
        message(error.message);
        await refresh();
      } finally { setBusy(false); }
    });
    stop.addEventListener('click', async () => {
      const task = stopTask;
      if (!task || stop.disabled) return;
      stop.disabled = true;
      try {
        await api('/api/runtime-start/cancel', {task_id: task});
        if (stopTask === task) {
          setStop(null);
          message('Stopping the native model check…');
        }
      } catch (error) {
        if (stopTask === task) { message(error.message); stop.disabled = false; }
      }
    });
    void refresh(true);
    return {refresh, setBusy, setStop};
  }
  window.WaypointModelPreferences = {mountNative};
})();
