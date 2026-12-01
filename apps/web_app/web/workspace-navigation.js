/* Workspace locations are independent of the job currently being inspected. */
(function (root) {
  'use strict';

  const views = {
    job: ['job-details-section'],
    profile: ['profile-section', 'qualifications-section', 'preferences-section'],
    documents: ['documents-section'],
    applications: ['applications-section'],
    settings: ['settings-section'],
  };

  function viewForHash(hash) {
    if (/^#(?:settings-|local-tools$)/.test(hash)) return 'settings';
    const section = hash.slice(1);
    return Object.keys(views).find(view => views[view].includes(section)) ?? 'job';
  }

  function install(window) {
    const { document, history, location } = window;
    const pane = document.getElementById('workspace-pane');
    const links = [...pane.querySelectorAll('.workspace-nav a')];

    function show(view, mode = 'replace') {
      if (!Object.hasOwn(views, view)) return;
      if (mode && viewForHash(location.hash) !== view) {
        const method = mode === 'push' ? 'pushState' : 'replaceState';
        history[method](null, '', `#${views[view][0]}`);
      }
      if (pane.dataset.view === view) return;

      for (const [name, sections] of Object.entries(views)) {
        for (const id of sections) document.getElementById(id).hidden = name !== view;
      }
      for (const link of links) {
        if (link.hash === `#${views[view][0]}`) link.setAttribute('aria-current', 'location');
        else link.removeAttribute('aria-current');
      }
      pane.dataset.view = view;
      pane.scrollTop = 0;
    }

    function focusRegion(id) {
      if (id !== 'jobs-pane' && id !== 'workspace-pane') return;
      const region = document.getElementById(id);
      region.scrollIntoView({ behavior: 'instant', block: 'start' });
      region.focus({ preventScroll: true });
    }

    function syncLocation() {
      show(viewForHash(location.hash), null);
    }

    function openSection(event) {
      if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
      event.preventDefault();
      const link = event.currentTarget;
      show(viewForHash(link.hash), 'push');
      if (!links.includes(link)) {
        focusRegion('workspace-pane');
      } else {
        link.scrollIntoView({ behavior: 'instant', block: 'nearest' });
      }
    }

    for (const link of links) link.addEventListener('click', openSection);
    for (const link of pane.querySelectorAll('.settings-nav [data-workspace-link]')) {
      link.addEventListener('click', openSection);
    }
    document.getElementById('jump-to-jobs').addEventListener('click', () => focusRegion('jobs-pane'));
    document.getElementById('jump-to-workspace').addEventListener('click', () => focusRegion('workspace-pane'));
    window.addEventListener('hashchange', syncLocation);
    syncLocation();
    return { show, focusRegion };
  }

  const navigation = { install, viewForHash };
  if (typeof module !== 'undefined' && module.exports) module.exports = navigation;
  else root.WaypointWorkspaceNavigation = navigation;
})(globalThis);
