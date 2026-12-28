/* Workspace locations are independent of the job currently being inspected. */
(function (root) {
  'use strict';

  const views = {
    job: ['job-details-section'],
    profile: ['profile-section', 'profile-heading', 'qualifications-section', 'preferences-section'],
    documents: ['documents-section'],
    applications: ['applications-section'],
    settings: ['settings-section'],
  };

  /**
   * Resolves a workspace location fragment to a known view.
   * @param {string} hash Location hash including its leading separator.
   * @returns {string} The matching view name, defaulting to job.
   */
  function viewForHash(hash) {
    if (/^#(?:settings-|local-tools$)/.test(hash)) return 'settings';
    const section = hash.slice(1);
    return Object.keys(views).find(view => views[view].includes(section)) ?? 'job';
  }

  /**
   * Installs workspace location controls, listeners and initial view on the supplied window.
   * @param {Window} window Window containing the expected workspace regions.
   * @returns {object} View and focus methods for the mounted workspace.
   */
  function install(window) {
    const { document, history, location } = window;
    const pane = document.getElementById('workspace-pane');
    const links = [...pane.querySelectorAll('.workspace-nav a')];

    /**
     * Shows the requested region and synchronizes location when requested.
     * @param {string} view Known workspace view name.
     * @param {string|null} mode Push, replace or no history update.
     * @returns {void} Updates visible sections, current links and pane scroll for a changed view.
     */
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

    /**
     * Scrolls to and focuses one supported workspace pane.
     * @param {string} id Jobs or workspace pane ID.
     * @returns {void} Other IDs are ignored.
     */
    function focusRegion(id) {
      if (id !== 'jobs-pane' && id !== 'workspace-pane') return;
      const region = document.getElementById(id);
      region.scrollIntoView({ behavior: 'instant', block: 'start' });
      region.focus({ preventScroll: true });
    }

    /**
     * Updates the visible view from the current location without rewriting history.
     * @returns {void}
     */
    function syncLocation() {
      show(viewForHash(location.hash), null);
    }

    /**
     * Handles an unmodified navigation link activation without replacing browser defaults for modified clicks.
     * @param {MouseEvent} event Navigation link event.
     * @returns {void} Updates workspace location and view when handled.
     */
    function openSection(event) {
      if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
      event.preventDefault();
      const link = event.currentTarget;
      show(viewForHash(link.hash), 'push');
      // Stacked panes share the page scroll. Keep the chosen section above the fold.
      if (window.matchMedia?.('(max-width: 850px)').matches) {
        pane.scrollIntoView({ behavior: 'instant', block: 'start' });
      } else {
        link.scrollIntoView({ behavior: 'instant', block: 'nearest' });
      }
    }

    for (const link of links) link.addEventListener('click', openSection);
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
