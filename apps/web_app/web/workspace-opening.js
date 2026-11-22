(() => {
  const title = document.querySelector('#workspace-opening-title');
  const status = document.querySelector('#workspace-opening-status');
  const retry = document.querySelector('#workspace-opening-retry');
  const fragment = location.hash.slice(1);
  const launchToken = /^[0-9a-f]{64}$/.test(fragment);
  const token = launchToken ? fragment : sessionStorage.getItem('waypoint-token');
  if (launchToken) {
    sessionStorage.setItem('waypoint-token', token);
    history.replaceState(null, '', '/');
  }

  let timer;
  let leaving = false;
  addEventListener('pagehide', () => {
    leaving = true;
    clearTimeout(timer);
  });

  function show(heading, message, canRetry = false) {
    if (title.textContent !== heading) title.textContent = heading;
    if (status.textContent !== message) status.textContent = message;
    retry.hidden = !canRetry;
    retry.disabled = !canRetry;
  }

  async function check(reopen = false) {
    const headers = {'X-Workspace-Token': token};
    const options = {headers, signal: AbortSignal.timeout(5000)};
    if (reopen) {
      options.method = 'POST';
      options.body = '{}';
      headers['Content-Type'] = 'application/json';
    }
    try {
      const response = await fetch(reopen ? '/api/workspace/retry' : '/api/workspace/status', options);
      const result = await response.json();
      if (leaving) return;
      if (result.error === 'unauthorized') {
        show('Workspace connection expired', 'Open Smart Jobseeker from the notification area to reconnect.');
      } else if (!response.ok) {
        throw new Error('Workspace status unavailable');
      } else if (result.status === 'ready') {
        location.replace('/');
      } else if (result.status === 'opening') {
        show('Opening your workspace', 'Loading the saved database…');
        timer = setTimeout(check, 400);
      } else if (result.status === 'failed') {
        show('Workspace unavailable', result.error || 'The saved workspace could not be opened.', true);
      } else {
        throw new Error('Workspace status unavailable');
      }
    } catch (_) {
      if (!leaving) show('Workspace unavailable', 'The local app did not respond.', true);
    }
  }

  retry.addEventListener('click', () => {
    retry.disabled = true;
    void check(true);
  });
  if (token) {
    void check();
  } else {
    show('Open Smart Jobseeker', 'Use the notification area to open your workspace.');
  }
})();
