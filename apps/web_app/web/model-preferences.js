(() => {
  'use strict';
  /**
   * Mounts native model selection and status controls without starting an inference request on mount.
   * @param {HTMLFormElement|null} form Settings form, when present.
   * @param {object} dependencies API, activation, message, stop button and status-refresh dependencies.
   * @returns {object|null} Refresh, busy and stop-state methods, or null without a form.
   */
  function mountNative(form, dependencies) {
    if (!form) return null;
    const {api, activate, message, stop, refreshStatus} = dependencies;
    const summary = form.querySelector('#native-model-status');
    const reset = form.querySelector('[data-native-model-default]');
    const submit = form.querySelector('[type="submit"]');
    const fields = form.elements;
    let revision = null, busy = false, stopTask = null;
    let enabled = !dependencies.deferred, readVersion = 0;

    /**
     * Synchronizes model input and action availability with the current busy state and saved revision.
     * @returns {void}
     */
    function controls() {
      for (const field of [fields.model_name, fields.weights, fields.projector, fields.context_tokens]) field.disabled = busy || !enabled;
      submit.disabled = reset.disabled = busy || !enabled || revision === null;
    }
    /**
     * Updates busy state and control availability.
     * @param {boolean} value Whether a settings operation is active.
     * @returns {void}
     */
    function setBusy(value) {
      busy = value;
      controls();
    }
    /**
     * Binds the stop control to the current native check task.
     * @param {string|null} task Task ID or null to hide the stop control.
     * @returns {void} A changed binding resets its disabled state.
     */
    function setStop(task) {
      if (task === stopTask) return;
      stopTask = task;
      stop.hidden = !task;
      stop.disabled = false;
    }
    /**
     * Validates and displays a native model settings receipt.
     * @param {object} value Saved settings response containing revision and optional choice.
     * @param {boolean} loadFields Whether to load the returned choice into empty input fields.
     * @returns {void} Updates revision, summary and eligible empty fields.
     * @throws {Error} Invalid revision or native choice shape.
     */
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
    /**
     * Reads and displays current native model preferences, reporting unavailable settings in place.
     * @param {boolean} loadFields Whether to initialize empty inputs from the returned choice.
     * @returns {Promise<void>} Settles after rendering the status or its error and updating controls.
     */
    async function refresh(loadFields = false) {
      if (!enabled) return;
      const version = ++readVersion;
      try {
        const saved = await api('/api/native-model-preferences');
        if (version !== readVersion) return;
        apply(saved, loadFields);
      } catch (error) {
        if (version !== readVersion) return;
        summary.textContent = error.message;
        revision = null;
      }
      controls();
    }
    form.addEventListener('submit', async event => {
      event.preventDefault();
      if (!enabled || busy || revision === null) return;
      const path = field => field.value.trim().replace(/^"(.*)"$/, '$1');
      const candidate = {name: fields.model_name.value.trim(), weights: path(fields.weights),
        projector: path(fields.projector), context_tokens: Number(fields.context_tokens.value)};
      await activate({engine: 'llama.cpp', selection: {revision, candidate}}, 'Checking the files and reading a fictional form…');
    });
    reset.addEventListener('click', async () => {
      if (!enabled || busy || revision === null) return;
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
    /** Enable file settings only for a workspace that manages its own model. */
    function setEnabled(value) {
      if (value === enabled) return;
      enabled = value;
      readVersion++;
      revision = null;
      controls();
      if (enabled) void refresh(true);
    }
    controls();
    if (enabled) void refresh(true);
    return {refresh, setBusy, setStop, setEnabled};
  }
  window.WaypointModelPreferences = {mountNative};
})();
