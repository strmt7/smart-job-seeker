(() => {
  const pause = milliseconds => new Promise(resolve => setTimeout(resolve, milliseconds));
  const names = {pdf: 'PDF tools', browser: 'browser', office: 'document converter', 'llama-cpp': 'llama.cpp'};

  const tools = {
    key: 'smart-jobseeker-tool-setup',
    notFound: 'Tool setup not found',
    failed: 'Tool setup failed',
    pending: api => api('/api/tools-setup/pending', {}),
    start: (api, form) => api('/api/tools-setup/start', {component: form.elements.component.value}),
    status: (api, task) => api('/api/tools-setup/status', {task_id: task}),
    complete(result, info) {
      const components = result.result?.components;
      if (!Array.isArray(components) || !components.length || components.some(item => !item || typeof item !== 'object')) {
        throw new Error('The saved tool setup result is incomplete.');
      }
      const warnings = components.map(item => item.cleanup_warning).filter(value => typeof value === 'string' && value);
      const labels = components.map(item => {
        const name = item.tool || item.runtime?.tool;
        return Object.hasOwn(names, name) ? names[name] : 'local tool';
      });
      info.textContent = `Tools ready: ${labels.join(', ')}.${warnings.length ? ` ${warnings.join(' ')}` : ''}`;
    },
  };

  const pdf = {
    key: 'waypoint-pdf-setup',
    notFound: 'PDF setup not found',
    failed: 'PDF setup failed',
    pending: api => api('/api/pdf-setup/pending', {}),
    start(api, form) {
      const python = form.elements.python.value.trim();
      return api('/api/pdf-setup/start', {python, repair: !python && form.elements.repair.checked});
    },
    status: (api, task) => api('/api/pdf-setup/status', {task_id: task}),
    async complete(result, info, api) {
      const path = result.path;
      if (typeof path !== 'string' || !path) throw new Error('The saved PDF setup result is incomplete.');
      info.textContent = `PDF tools ready: ${path}`;
      try {
        const current = await api('/api/tool-status');
        if (typeof current?.pdf_python === 'string' && current.pdf_python
            && current.pdf_python.toLowerCase() !== path.toLowerCase()) {
          info.textContent = `PDF tools ready at ${path}. The active Python setting uses ${current.pdf_python}.`;
        }
      } catch (_) {
        // The setup receipt already verified the interpreter.
      }
    },
  };

  const probe = {
    key: 'waypoint-pdf-probe',
    notFound: 'PDF check not found',
    failed: 'PDF dependency check failed',
    starting: 'Checking local PDF tools…',
    recovering: 'Recovering the previous PDF check…',
    pending: api => api('/api/pdf-probe/pending', {}),
    start: api => api('/api/pdf-probe/start', {}),
    status: (api, task) => api('/api/pdf-probe/status', {task_id: task}),
    complete(result, info) {
      const versions = result.versions;
      if (['python', 'pypdf', 'pypdfium2', 'pillow'].some(key => typeof versions?.[key] !== 'string' || !versions[key])) {
        throw new Error('The saved PDF check result is incomplete.');
      }
      info.textContent = `Available locally: Python ${versions.python}, pypdf ${versions.pypdf}, PDFium ${versions.pypdfium2}, Pillow ${versions.pillow}.`;
    },
  };

  /**
   * Connects a setup form to a private worker and restores uncollected tasks.
   * @param {object} ui Form, live status, authenticated API and tab storage.
   * @param {HTMLFormElement} ui.form Setup form whose submit action can start work.
   * @param {HTMLElement} ui.info Live status that receives a progress or terminal message.
   * @param {Function} ui.api Authenticated workspace request function.
   * @param {Storage} ui.storage Tab storage for the exact task ID.
   * @param {Function} [ui.wait] Delay in milliseconds between status reads.
   * @param {object} resource Route adapters, storage key and terminal renderer for this worker.
   * @returns {{start: Function, recover: Function}} Async actions that settle after displaying status.
   */
  function connect({form, info, api, storage, wait = pause}, resource) {
    const button = form.querySelector('button');
    const {key} = resource;
    let busy = false;

    /**
     * Reads the exact saved or active task without requesting a new setup.
     * @returns {Promise<?string>} Task ID or null after confirming the owner is idle.
     * @throws {Error} Pending status could not be verified.
     */
    async function pendingTask() {
      const saved = storage.getItem(key);
      if (saved) return saved;
      const result = await resource.pending(api);
      if (result?.task_id === null) return null;
      if (typeof result?.task_id !== 'string' || !result.task_id) {
        throw new Error('The existing setup could not be identified. Check again before starting setup.');
      }
      storage.setItem(key, result.task_id);
      return result.task_id;
    }

    /**
     * Polls one task and clears its saved ID only after a definitive result.
     * @param {string} task Task ID registered with this worker.
     * @returns {Promise<void>} Resolves after showing the result or the polling limit.
     * @throws {Error} An incomplete or temporarily unavailable response keeps the task for retry.
     */
    async function follow(task) {
      for (let count = 0; count < 3000; count++) {
        let result;
        try {
          result = await resource.status(api, task);
        } catch (error) {
          if (error.message === resource.notFound) storage.removeItem(key);
          throw error;
        }
        if (result?.status === 'running') {
          info.textContent = result.phase || resource.starting || 'Setting up private tools…';
          await wait(1500);
          continue;
        }
        if (result?.status === 'failed') info.textContent = result.error || resource.failed;
        else if (result?.status === 'complete') await resource.complete(result, info, api);
        else throw new Error('The saved setup result is incomplete. Check the same setup again.');
        storage.removeItem(key);
        return;
      }
      info.textContent = 'Setup may still be running. Check its status again before starting another.';
    }

    /**
     * Collects a pending task or starts a new one when requested by the form.
     * @param {boolean} startRequested Whether to start setup after confirming the worker is idle.
     * @returns {Promise<boolean>} Whether this action found or started a task and read its status.
     */
    async function update(startRequested) {
      if (busy) return false;
      busy = true;
      button.disabled = true;
      try {
        let task = await pendingTask();
        if (!task && startRequested) {
          info.textContent = resource.starting || 'Checking the tools selected for setup…';
          try {
            const result = await resource.start(api, form);
            if (typeof result?.task_id !== 'string' || !result.task_id) throw new Error('Setup did not return a task identity.');
            task = result.task_id;
            storage.setItem(key, task);
          } catch (error) {
            task = await pendingTask();
            if (!task) throw error;
          }
        }
        if (!task) return false;
        info.textContent = resource.recovering || 'Checking the existing setup…';
        await follow(task);
        return true;
      } catch (error) {
        info.textContent = error.message;
        return false;
      } finally {
        busy = false;
        button.disabled = false;
      }
    }

    const start = event => {
      event?.preventDefault();
      return update(true);
    };
    form.addEventListener('submit', start);
    return {start, recover: () => update(false)};
  }

  globalThis.SmartJobseekerToolSetup = {
    connect: ui => connect(ui, tools),
    connectPdf: ui => connect(ui, pdf),
    connectPdfProbe: ui => connect(ui, probe),
  };
  if (typeof document !== 'undefined') {
    for (const [prefix, resource] of [['tools-setup', tools], ['pdf-setup', pdf], ['pdf-probe', probe]]) {
      const form = document.querySelector(`#${prefix}-form`);
      const info = document.querySelector(`#${prefix}-info`);
      if (form && info) void connect({form, info, api, storage: sessionStorage}, resource).recover();
    }
  }
})();
