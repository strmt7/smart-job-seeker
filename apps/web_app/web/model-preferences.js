(() => {
  'use strict';
  let client, el, root, selected, folder, refreshButton, clearButton, refreshNativeStatus;
  let revision = null, choice = null, busy = false, dirty = false;
  function valid(value) {
    return value && Number.isSafeInteger(value.revision) && value.revision >= 0
      && (value.choice === null || (typeof value.choice?.name === 'string'
        && /^[0-9a-f]{64}$/i.test(value.choice.digest)
        && Number.isSafeInteger(value.choice.size_bytes)
        && (value.choice.directory === null || typeof value.choice.directory === 'string')));
  }
  function apply(value) {
    if (!valid(value)) throw Error('Model settings could not be verified.');
    revision = value.revision;
    choice = value.choice;
    if (!dirty) folder.value = choice?.directory || '';
    selected.textContent = choice ? `Saved Ollama choice: ${choice.name}.` : 'Select an installed Ollama model to save a comparison.';
  }
  function controls() {
    if (!root) return;
    refreshButton.disabled = busy;
    clearButton.disabled = busy || revision === null || choice === null;
    folder.disabled = busy;
    for (const button of document.querySelectorAll('[data-rehearsal-model]')) {
      button.disabled = busy || button.getAttribute('data-supported') !== 'true';
    }
  }
  async function refresh() {
    if (busy) return;
    busy = true; controls();
    try { apply(await client('/api/model-preferences')); }
    catch (error) { selected.textContent = error.message; }
    finally { busy = false; controls(); }
  }
  async function save(model) {
    if (busy || !client) return;
    busy = true; controls();
    try {
      if (revision === null) apply(await client('/api/model-preferences'));
      const result = await client('/api/model-preferences', {revision, model, directory: model ? folder.value.trim() || null : null});
      dirty = false; apply(result);
      await refreshNativeStatus?.();
    } catch (error) { selected.textContent = `${error.message} Refresh the selection before retrying.`; }
    finally { busy = false; controls(); }
  }
  function mount(container, dependencies) {
    if (root) return;
    client = dependencies.api; el = dependencies.element; root = container;
    refreshNativeStatus = dependencies.refreshStatus;
    const heading = el('h4', 'Ollama comparison model');
    const hint = el('p', 'Save an installed local vision model for comparison. Set the active native model in the GGUF controls above.', 'footnote');
    selected = el('p', 'Reading model selection...', 'footnote'); selected.setAttribute('role', 'status');
    const label = el('label', 'Model storage folder (optional)');
    folder = el('input'); folder.type = 'text'; folder.maxLength = 1024;
    folder.placeholder = 'Detect existing Ollama storage';
    folder.addEventListener('input', () => { dirty = true; }); label.append(folder);
    const pathHint = el('p', 'For a custom installation, choose the local folder containing Ollama manifests and blobs.', 'footnote');
    const actions = el('div', '', 'source-copy-actions');
    refreshButton = el('button', 'Refresh selection', 'button-secondary'); refreshButton.type = 'button';
    clearButton = el('button', 'Clear saved comparison', 'button-secondary'); clearButton.type = 'button';
    refreshButton.addEventListener('click', refresh); clearButton.addEventListener('click', () => save(null));
    actions.append(refreshButton, clearButton); root.append(heading, hint, selected, label, pathHint, actions);
    void refresh();
  }
  function forModel(model, supported, element) {
    const button = element('button', 'Save for comparison', 'button-secondary'); button.type = 'button';
    button.setAttribute('data-rehearsal-model', 'true'); button.setAttribute('data-supported', String(supported));
    button.disabled = busy || !supported;
    button.title = 'Save this installed Ollama model version for comparison';
    button.addEventListener('click', () => save(model.name));
    return button;
  }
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
  window.WaypointModelPreferences = {mount, forModel, mountNative};
})();
