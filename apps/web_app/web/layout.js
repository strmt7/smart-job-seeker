/* Pane sizing and display preferences for this tab. No job or profile data. */
(function (root) {
  'use strict';
  const defaults = Object.freeze({ jobs: 0.32, library: 0.44, review: 0.5 });
  const storageKey = 'smart-jobseeker-layout-v1';

  /**
   * Reads bounded pane-size proportions from the supplied storage adapter.
   * @param {Storage} storage Adapter exposing getItem.
   * @returns {object} Valid saved ratios over the default jobs, library and review proportions.
   */
  function readSizes(storage) {
    const result = { ...defaults };
    try {
      const raw = storage.getItem(storageKey);
      if (!raw || raw.length > 256) return result;
      const saved = JSON.parse(raw);
      for (const key of Object.keys(defaults)) {
        if (
          typeof saved?.[key] === 'number' &&
          Number.isFinite(saved[key]) &&
          saved[key] >= 0.15 &&
          saved[key] <= 0.85
        )
          result[key] = saved[key];
      }
    } catch (_) {
      /* A denied browser store must not disable resizing. */
    }
    return result;
  }

  /**
   * Calculates the first pane width within its permitted split bounds.
   * @param {number} width Container width in CSS pixels.
   * @param {number} ratio Requested first-pane fraction.
   * @param {number} minimumFirst Minimum first-pane width in CSS pixels.
   * @param {number} minimumSecond Minimum second-pane width in CSS pixels.
   * @returns {number|null} Clamped integer pixel width, or null when the split is unavailable.
   */
  function splitSize(width, ratio, minimumFirst, minimumSecond) {
    const limits = splitLimits(width, minimumFirst, minimumSecond);
    if (!limits || !Number.isFinite(ratio)) return null;
    return Math.min(limits.upper, Math.max(limits.lower, Math.round(limits.available * ratio)));
  }

  /**
   * Returns the feasible split range after reserving divider width and both minimums.
   * @param {number} width Container width in CSS pixels.
   * @param {number} minimumFirst First-pane minimum in CSS pixels.
   * @param {number} minimumSecond Second-pane minimum in CSS pixels.
   * @returns {object|null} Available width and lower/upper pixel bounds, or null when infeasible.
   */
  function splitLimits(width, minimumFirst, minimumSecond) {
    const available = width - 10;
    if (!Number.isFinite(width) || available < minimumFirst + minimumSecond) return null;
    const lower = Math.max(minimumFirst, Math.ceil(available * 0.15));
    const upper = Math.min(available - minimumSecond, Math.floor(available * 0.85));
    return lower > upper ? null : {available, lower, upper};
  }

  const displayKey = 'smart-jobseeker-display-v1';
  const appearance = {
    tabs: ['raised', 'underlined'],
    density: ['standard', 'compact', 'relaxed'],
    motion: ['system', 'reduced', 'smooth'],
    accent: ['forest', 'blue', 'plum', 'slate'],
    text: ['default', 'large', 'larger'],
  };
  const reading = {
    typeface: ['system', 'serif', 'mono'],
    leading: ['regular', 'open', 'wide'],
    measure: ['full', 'medium', 'narrow'],
    tracking: ['regular', 'open', 'wide'],
    printsize: ['inherit', 'large', 'larger'],
    weight: ['regular', 'medium', 'bold'],
    words: ['regular', 'open', 'wide'],
    paper: ['plain', 'warm', 'cool'],
  };
  const panels = {
    columns: ['auto', 'stack'],
    height: ['regular', 'short', 'tall'],
    marks: ['tint', 'line', 'bold'],
  };
  const choices = { ...appearance, ...reading, ...panels };
  const menuDefaults = Object.freeze({ rail: false, fade: false, icons: true, contrast: false, hints: true, reveals: true, press: true });
  // Views affect only the visible facts. Layout, filters and tool choices are independent.
  const listViews = {
    standard: ['scores', 'availability', 'stages', 'remote'],
    overview: ['stages', 'remote'],
    compare: ['scores', 'availability', 'stages', 'remote', 'source'],
    dates: ['availability', 'posted', 'seen', 'lastseen'],
  };
  const facts = Object.freeze({
    scores: true, availability: true, stages: true,
    source: false, posted: false, seen: false, lastseen: false, remote: true,
  });
  const listDefaults = Object.freeze({
    ...facts, cards: true, toolicons: true, pinlist: false, titles: false, stripes: false, outline: false,
    boldcompany: false, stacked: false, dividers: true,
    stackchecks: false, checkutc: false, clock24: false, markchecks: true,
    listingtools: false, formtools: false, copytools: false, duplicatetools: false,
  });
  const comparisonDefaults = Object.freeze({
    highlight: true, foldsame: false, foldempty: false, sites: true,
  });
  const indicators = [...Object.keys(menuDefaults), ...Object.keys(listDefaults), ...Object.keys(comparisonDefaults)];
  /** Return only visibility switches, never candidate data or job state. */
  function listView(key) {
    if (!Object.hasOwn(listViews, key)) return null;
    return Object.fromEntries(Object.keys(facts).map(name => [name, listViews[key].includes(name)]));
  }
  const displayDefaults = () => ({
    ...Object.fromEntries(Object.entries(choices).map(([key, values]) => [key, values[0]])),
    ...menuDefaults, ...listDefaults, ...comparisonDefaults,
  });
  // The writer uses compact JSON. Budget for every switch off and each longest label.
  const maxDisplayLength = JSON.stringify(Object.fromEntries([
    ...Object.entries(choices).map(([key, values]) => [key, values.reduce((a, b) => a.length > b.length ? a : b)]),
    ...indicators.map(key => [key, false]),
  ])).length;
  /**
   * Reads supported display preferences from the supplied storage adapter.
   * @param {Storage} storage Adapter exposing getItem.
   * @returns {object} Valid display preferences with defaults for missing or obsolete fields.
   */
  function readDisplay(storage) {
    const result = displayDefaults();
    try {
      const raw = storage.getItem(displayKey);
      if (!raw || raw.length > maxDisplayLength) return result;
      const saved = JSON.parse(raw);
      for (const [key, values] of Object.entries(choices)) {
        if (values.includes(saved?.[key])) result[key] = saved[key];
      }
      for (const key of indicators) {
        if (typeof saved?.[key] === 'boolean') result[key] = saved[key];
      }
    } catch (_) {}
    return result;
  }

  /** Wire job shortcuts, provider choices and the collapsed filter count once. */
  function setupJobTools(document) {
    /** Reveal the requested form without discarding other searches or pending work. */
    function showJobForm(selector) {
      const field = document.querySelector(selector);
      if (!field) return;
      for (let parent = field.parentElement; parent; parent = parent.parentElement) {
        if (parent.tagName === 'DETAILS') parent.open = true;
      }
      const panel = field.closest('details');
      (panel || field).scrollIntoView({ behavior: 'instant', block: 'start' });
      field.focus({ preventScroll: true });
    }
    document.querySelector('#open-job-search')?.addEventListener('click',
      () => showJobForm('#web-search input[name="query"]'));
    document.querySelector('#open-add-job')?.addEventListener('click',
      () => showJobForm('#manual-job-form input[name="url"]'));

    for (const back of document.querySelectorAll('.jobs-return')) {
      back.addEventListener('click', () => {
        const tools = back.closest('.job-tools');
        const trigger = document.getElementById(back.dataset.returnTo);
        if (!tools || !trigger) return;
        tools.open = false;
        trigger.scrollIntoView({ behavior: 'instant', block: 'center' });
        trigger.focus({ preventScroll: true });
      });
    }

    const provider = document.querySelector('#provider-url');
    const choices = document.querySelectorAll('#provider-options button');
    const freshness = document.querySelector('#freshness-option');
    const batchProvider = document.querySelector('#batch-provider');
    const markProvider = () => {
      // Use the same URL normalization as the request. Partial edits and
      // alternate hosts must not inherit the previous provider's options.
      let address;
      try { address = new URL(provider.value.trim()).href; } catch { address = ''; }
      let supportsFreshness = false;
      for (const choice of choices) {
        const selected = address === choice.dataset.provider;
        choice.setAttribute('aria-pressed', String(selected));
        if (selected) supportsFreshness = choice.dataset.freshness !== undefined;
      }
      if (batchProvider) {
        const host = address && new URL(address).host;
        batchProvider.textContent = host ? `Search with ${host}.` : 'Choose a provider above.';
      }
      if (freshness) {
        freshness.hidden = !supportsFreshness;
        if (!supportsFreshness) freshness.querySelector('input').checked = false;
      }
    };
    if (provider) {
      provider.addEventListener('input', markProvider);
      markProvider();
    }
    for (const choice of choices) {
      choice.addEventListener('click', () => {
        if (!provider || provider.disabled || provider.readOnly) return;
        provider.value = choice.dataset.provider;
        provider.dispatchEvent(new Event('input', { bubbles: true }));
      });
    }

    const filters = document.querySelector('.filters-panel');
    if (filters) {
      // Keep active restrictions discoverable when the panel is closed.
      const count = document.querySelector('#active-filter-count');
      const update = () => {
        const active = filters.querySelectorAll('input:checked').length;
        count.textContent = active ? `${active} active` : '';
      };
      filters.addEventListener('change', update);
      update();
    }
  }

  /** Match all words against public menu terms only. Never inspect account or form values. */
  function matchesSetting(topics, query) {
    const normalize = value => value.toLowerCase().replace(/[-_]+/g, ' ').trim();
    const words = normalize(topics);
    return normalize(query).split(/\s+/).every(term => words.includes(term));
  }

  /** Focus an existing control without firing its click or change handler. */
  function focusSetting(row) {
    const control = row.querySelector('input:checked, input[role="switch"]');
    if (!control || !control.getClientRects().length) return;
    control.focus({ preventScroll: true });
    row.scrollIntoView({ block: 'center', behavior: 'instant' });
  }

  /** Filter menu terms and static display headings. Never index form values. */
  function setupSettingsSearch(document) {
    const search = document.getElementById('settings-filter');
    const message = document.getElementById('settings-matches');
    const groups = [...document.querySelectorAll('.settings-group')];
    if (!search || !message) return () => {};
    const menu = document.getElementById('settings-links');
    const picker = document.getElementById('settings-picker');
    const expanded = () => picker.getAttribute('aria-expanded') === 'true';
    const expand = open => picker.setAttribute('aria-expanded', String(open));
    // If a resize moves the focused link into the compact menu, keep it reachable.
    menu.addEventListener('focusin', () => expand(true));
    const entries = new Map();
    for (const link of menu.querySelectorAll('a[data-topics]')) {
      const section = document.getElementById(link.hash.slice(1));
      if (!section) continue;
      const headings = [...section.querySelectorAll('.display-row strong[id^="list-"], .display-row strong[id^="display-"]')];
      if (!headings.length) continue;
      const caption = document.createElement('small');
      caption.hidden = true;
      link.append(caption);
      // Only index static display labels. Do not read drafts, input values or account text.
      const options = headings.map(heading => {
        const row = heading.closest('.display-row');
        const labels = [...row.querySelectorAll('.display-choice span')].map(span => span.textContent);
        return { row, title: heading.textContent, terms: [heading.textContent, ...labels].join(' ') };
      });
      entries.set(link, { options, caption });
    }
    const update = () => {
      const query = search.value.trim();
      expand(Boolean(query));
      let total = 0;
      for (const group of groups) {
        let visible = 0;
        for (const item of group.querySelectorAll('[data-topics]')) {
          const entry = entries.get(item);
          const matches = entry && query ? entry.options.filter(option => matchesSetting(option.terms, query)) : [];
          if (entry) {
            entry.target = matches.length === 1 ? matches[0].row : null;
            entry.caption.textContent = entry.target ? matches[0].title : '';
            entry.caption.hidden = !entry.target;
          }
          item.hidden = !matches.length && !matchesSetting(item.dataset.topics, query);
          if (!item.hidden) visible++;
        }
        group.hidden = !visible;
        total += visible;
      }
      message.hidden = !query;
      message.textContent = !query ? '' : total === 0 ? 'No matches. Try “font” or “email”.'
        : total === 1 ? '1 match' : total + ' matches';
    };
    const clear = () => {
      search.value = '';
      update();
    };
    picker.addEventListener('click', () => {
      if (expanded()) clear();
      else expand(true);
    });
    const close = event => {
      if (event.key !== 'Escape' || !expanded() || !picker.getClientRects().length) return;
      event.preventDefault();
      clear();
      picker.focus();
    };
    search.addEventListener('keydown', close);
    menu.addEventListener('keydown', close);
    picker.addEventListener('keydown', close);
    search.addEventListener('input', update);
    menu.addEventListener('click', event => {
      const link = event.target.closest('[data-topics]');
      if (!link || event.defaultPrevented || event.ctrlKey || event.shiftKey || event.metaKey || event.altKey) return;
      const row = entries.get(link)?.target;
      const compact = picker.getClientRects().length > 0;
      // Keep the license trigger visible while the dialog owns focus.
      if (!link.hash) return;
      clear();
      if (!row && !compact) return;
      const focus = () => {
        if (row) return focusSetting(row);
        const heading = document.getElementById(link.hash.slice(1))?.querySelector('h2');
        if (heading) {
          heading.tabIndex = -1;
          heading.focus({ preventScroll: true });
        }
      };
      // Hash navigation first reveals the destination. Already there? No hashchange will fire.
      if (root.location.hash === link.hash) {
        event.preventDefault();
        focus();
      } else {
        root.addEventListener('hashchange', () => {
          root.requestAnimationFrame(() => {
            if (root.location.hash === link.hash) focus();
          });
        }, { once: true });
      }
    });
    update();
    return clear;
  }

  if (typeof module !== 'undefined' && module.exports)
    module.exports = { readSizes, splitSize, readDisplay, setupJobTools, matchesSetting, listView };
  if (!root.document) return;
  const document = root.document;
  const notices = [...document.querySelectorAll('#layout-preferences-status, #list-preferences-status, #reading-preferences-status, #comparison-preferences-status')]
    .map(node => [node, node.textContent]);
  const storageUnavailable = () => {
    for (const [node] of notices)
      node.textContent =
        'This browser blocked saving preferences. Changes apply until this page is refreshed.';
  };
  let storage;
  try {
    storage = root.sessionStorage;
  } catch (_) {
    storage = null;
    storageUnavailable();
  }
  const reader = {
    getItem(key) {
      try {
        return storage?.getItem(key);
      } catch (error) {
        storageUnavailable();
        throw error;
      }
    },
  };
  const writePreference = (key, value) => {
    try {
      if (!storage) throw Error('Browser storage unavailable');
      storage.setItem(key, value);
      for (const [node, message] of notices) {
        if (node.textContent !== message) node.textContent = message;
      }
    } catch (_) {
      storageUnavailable();
    }
  };
  const sizes = readSizes(reader);
  const splits = [];
  const refreshSplits = () => {
    const widths = splits.map(split => split.measure());
    splits.forEach((split, index) => split.refresh(widths[index]));
  };
  let frame = null;
  const schedule = () => {
    if (frame !== null) return;
    frame = root.requestAnimationFrame(() => {
      frame = null;
      refreshSplits();
    });
  };
  const save = () => {
    writePreference(storageKey, JSON.stringify(sizes));
  };

  /**
   * Registers a keyboard- and pointer-operable split for the supplied panes.
   * @param {HTMLElement|null} container Split container.
   * @param {HTMLElement|null} first First pane.
   * @param {HTMLElement|null} second Second pane.
   * @param {string} key Saved proportion key.
   * @param {number} minimumFirst Minimum first-pane width in CSS pixels.
   * @param {number} minimumSecond Minimum second-pane width in CSS pixels.
   * @param {Function} enabled Predicate receiving measured container width.
   * @param {string} label Accessible divider label.
   * @returns {void} No registration when a required pane is missing.
   */
  function register(container, first, second, key, minimumFirst, minimumSecond, enabled, label) {
    if (!container || !first || !second) return;
    const divider = document.createElement('div');
    divider.className = 'resize-divider';
    divider.setAttribute('role', 'separator');
    divider.setAttribute('aria-orientation', 'vertical');
    divider.setAttribute('aria-label', label);
    if (!first.id) first.id = `waypoint-layout-${key}-primary`;
    divider.setAttribute('aria-controls', first.id);
    divider.tabIndex = 0;
    divider.title = 'Drag or use the arrow keys to resize. Double-click to restore the default size.';
    const grip = document.createElement('span');
    grip.textContent = '⋮';
    grip.setAttribute('aria-hidden', 'true');
    divider.append(grip);
    first.after(divider);
    first.classList.add('split-first');
    second.classList.add('split-second');
    let drag = null;
    let previous, previousWidth;
    const cancel = () => {
      if (!drag) return;
      const id = drag.pointer;
      drag = null;
      document.documentElement.removeAttribute('data-pane-drag');
      divider.classList.remove('dragging');
      if (divider.hasPointerCapture(id)) divider.releasePointerCapture(id);
    };
    const refresh = (width) => {
      const pixels = enabled(width)
        ? splitSize(width, sizes[key], minimumFirst, minimumSecond)
        : null;
      if (pixels === null) cancel();
      if (pixels === previous && (pixels === null || width === previousWidth)) return;
      previous = pixels;
      previousWidth = width;
      divider.hidden = pixels === null;
      container.classList.toggle('resizable-split', pixels !== null);
      if (pixels === null) container.style.removeProperty('--split-columns');
      else {
        container.style.setProperty('--split-columns', `${pixels}px 10px minmax(0, 1fr)`);
        const {available, lower, upper} = splitLimits(width, minimumFirst, minimumSecond);
        const percent = size => (100 * size / available).toFixed(1);
        divider.setAttribute('aria-valuemin', percent(lower));
        divider.setAttribute('aria-valuemax', percent(upper));
        divider.setAttribute('aria-valuenow', percent(pixels));
      }
    };
    divider.addEventListener('keydown', event => {
      if (drag || divider.hidden || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
      if (!['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(event.key)) return;
      const width = container.getBoundingClientRect().width;
      const limits = enabled(width) ? splitLimits(width, minimumFirst, minimumSecond) : null;
      if (!limits) return;
      event.preventDefault();
      const {available, lower, upper} = limits;
      const current = splitSize(width, sizes[key], minimumFirst, minimumSecond);
      const target = {Home: lower, End: upper, ArrowLeft: current - 24, ArrowRight: current + 24}[event.key];
      const pixels = Math.min(upper, Math.max(lower, target));
      if (pixels === current) return;
      sizes[key] = pixels / available;
      save();
      schedule();
    });
    divider.addEventListener('pointerdown', (event) => {
      if (event.button !== 0 || drag || divider.hidden) return;
      event.preventDefault();
      drag = { pointer: event.pointerId, original: sizes[key] };
      divider.setPointerCapture(event.pointerId);
      divider.classList.add('dragging');
      document.documentElement.dataset.paneDrag = 'columns';
    });
    divider.addEventListener('pointermove', (event) => {
      if (!drag || drag.pointer !== event.pointerId) return;
      const box = container.getBoundingClientRect();
      const pixels = splitSize(
        box.width,
        (event.clientX - box.left) / (box.width - 10),
        minimumFirst,
        minimumSecond,
      );
      if (pixels === null) return;
      sizes[key] = pixels / (box.width - 10);
      schedule();
    });
    divider.addEventListener('pointerup', (event) => {
      if (!drag || drag.pointer !== event.pointerId) return;
      cancel();
      save();
      schedule();
    });
    divider.addEventListener('pointercancel', () => {
      if (drag) sizes[key] = drag.original;
      cancel();
      schedule();
    });
    divider.addEventListener('lostpointercapture', () => {
      if (drag) {
        cancel();
        save();
        schedule();
      }
    });
    divider.addEventListener('dblclick', () => {
      cancel();
      sizes[key] = defaults[key];
      save();
      schedule();
    });
    splits.push({ measure: () => container.getBoundingClientRect().width, refresh, cancel });
    let observedWidth;
    new root.ResizeObserver(([entry]) => {
      const width = entry.borderBoxSize?.[0]?.inlineSize ?? entry.contentRect.width;
      // List and document content can grow vertically without changing the split.
      if (width === observedWidth) return;
      observedWidth = width;
      schedule();
    }).observe(container, { box: 'border-box' });
  }

  const pdf = document.querySelector('#pdf-preview');
  const text = document.querySelector('#document-preview');
  const pairedReview = () => Boolean(pdf?.childElementCount && text?.childElementCount);
  register(
    document.querySelector('main'),
    document.querySelector('#jobs-pane'),
    document.querySelector('#workspace-pane'),
    'jobs',
    280,
    420,
    () => root.innerWidth > 850,
    'Resize jobs and workspace',
  );
  register(
    document.querySelector('.document-layout'),
    document.querySelector('.document-library'),
    document.querySelector('.document-preview-pane'),
    'library',
    300,
    320,
    (width) => width >= 740 && !pairedReview(),
    'Resize document library and preview',
  );
  register(
    document.querySelector('.document-review-panes'),
    pdf,
    text,
    'review',
    260,
    280,
    (width) => width >= 640 && pairedReview(),
    'Resize PDF and extracted text',
  );
  let reviewing = pairedReview();
  const documentPanes = new root.MutationObserver(() => {
    const active = pairedReview();
    if (active === reviewing) return;
    reviewing = active;
    schedule();
  });
  if (pdf) documentPanes.observe(pdf, { childList: true });
  if (text) documentPanes.observe(text, { childList: true });
  refreshSplits();
  root.addEventListener('resize', schedule);
  root.addEventListener('blur', () => {
    for (const split of splits) split.cancel();
    save();
  });

  const display = readDisplay(reader);
  const radios = [...document.querySelectorAll('.display-choice input[type=radio]')]
    .map(control => [control.name.replace(/^display-/, ''), control]);
  const switches = indicators.map(key => [key, document.getElementById('display-' + key)]);
  const views = [...document.querySelectorAll('[data-list-view]')];
  const undo = document.getElementById('undo-view');
  const quick = document.getElementById('quick-view');
  const quickUndo = document.getElementById('quick-undo');
  const pinned = document.getElementById('pinned-list-options');
  const shortcut = document.getElementById('job-list-options');
  function closeQuick(focus = false) {
    if (!quick.open) return;
    quick.open = false;
    if (focus) quick.querySelector('summary').focus({ preventScroll: true });
  }
  document.addEventListener('pointerdown', event => {
    if (!quick.contains(event.target)) closeQuick();
  });
  document.addEventListener('focusin', event => {
    if (!quick.contains(event.target)) closeQuick();
  });
  quick.addEventListener('keydown', event => {
    if (event.key === 'Escape' && quick.open) {
      event.preventDefault();
      closeQuick(true);
    }
  });
  const feedback = document.getElementById('view-feedback');
  let previousFacts;
  function showView() {
    for (const button of views) {
      const values = listView(button.dataset.listView);
      const selected = values && Object.entries(values).every(([key, value]) => display[key] === value);
      button.setAttribute('aria-pressed', String(Boolean(selected)));
    }
    undo.hidden = quickUndo.hidden = !previousFacts;
    pinned.hidden = !display.pinlist;
    shortcut.hidden = display.pinlist;
  }
  const groups = { display: { ...appearance, ...menuDefaults }, reading, list: listDefaults, comparison: { ...panels, ...comparisonDefaults } };
  const initial = displayDefaults();
  const sections = Object.entries(groups).map(([id, group]) => ({
    id, keys: Object.keys(group), beforeReset: null,
    reset: document.getElementById('reset-' + id),
    undo: document.getElementById('undo-reset-' + id),
    count: document.getElementById('changes-' + id),
  }));
  const rows = new Map([...radios, ...switches].map(([key, control]) => [key, control?.closest('.display-row')]));
  // The snapshot belongs to one section. Changing another section keeps its undo available.
  function showChanges() {
    for (const section of sections) {
      let count = 0;
      for (const key of section.keys) {
        const changed = display[key] !== initial[key];
        rows.get(key)?.toggleAttribute('data-changed', changed);
        if (changed) count++;
      }
      if (count) section.beforeReset = null;
      section.count.textContent = count ? count + ' changed' : '';
      section.reset.disabled = !count;
      section.undo.hidden = !section.beforeReset;
    }
  }
  const applyDisplay = (save = false) => {
    for (const [key, value] of Object.entries(display)) {
      document.documentElement.dataset[key] = String(value);
    }
    for (const [key, radio] of radios) radio.checked = display[key] === radio.value;
    for (const [key, control] of switches) if (control) control.checked = display[key];
    showView();
    showChanges();
    if (save) writePreference(displayKey, JSON.stringify(display));
    schedule();
  };
  for (const button of views) {
    button.addEventListener('click', () => {
      if (quick.contains(button)) closeQuick(true);
      const values = listView(button.dataset.listView);
      if (!values || button.getAttribute('aria-pressed') === 'true') return;
      previousFacts = Object.fromEntries(Object.keys(facts).map(key => [key, display[key]]));
      Object.assign(display, values);
      applyDisplay(true);
      const label = button.querySelector('strong')?.textContent ?? button.textContent;
      feedback.textContent = 'View changed to ' + label.trim() + '.';
    });
  }
  for (const trigger of [undo, quickUndo]) trigger.addEventListener('click', () => {
    if (!previousFacts) return;
    const active = views.find(button => !quick.contains(button) && button.getAttribute('aria-pressed') === 'true');
    Object.assign(display, previousFacts);
    previousFacts = null;
    applyDisplay(true);
    feedback.textContent = 'Previous view restored.';
    if (trigger === quickUndo) closeQuick(true);
    else active?.focus({ preventScroll: true });
  });
  for (const shortcut of document.querySelectorAll('.list-jumps [data-jump]')) {
    shortcut.addEventListener('click', () => {
      const heading = document.getElementById(shortcut.dataset.jump);
      heading.focus({ preventScroll: true });
      heading.scrollIntoView({ block: 'start', behavior: 'instant' });
    });
  }
  for (const [key, radio] of radios) {
    radio.addEventListener('change', () => {
      if (!radio.checked || !choices[key]?.includes(radio.value)) return;
      display[key] = radio.value;
      applyDisplay(true);
    });
  }
  for (const [key, control] of switches) {
    control?.addEventListener('change', () => {
      if (Object.hasOwn(facts, key)) {
        previousFacts = null;
        if (feedback) feedback.textContent = '';
      }
      display[key] = control.checked;
      applyDisplay(true);
    });
  }
  for (const section of sections) {
    section.reset.addEventListener('click', () => {
      if (section.id === 'list') {
        previousFacts = null;
        if (feedback) feedback.textContent = '';
      }
      section.beforeReset = Object.fromEntries(section.keys.map(key => [key, display[key]]));
      for (const key of section.keys) display[key] = initial[key];
      applyDisplay(true);
      section.undo.focus();
    });
    section.undo.addEventListener('click', () => {
      if (!section.beforeReset) return;
      Object.assign(display, section.beforeReset);
      section.beforeReset = null;
      applyDisplay(true);
      section.reset.focus();
    });
  }
  document.querySelector('#reset-panel-sizes')?.addEventListener('click', () => {
    Object.assign(sizes, defaults);
    for (const split of splits) split.cancel();
    for (const element of document.querySelectorAll('textarea,.pdf-page-frame,#license-dialog')) {
      element.style.removeProperty('height');
      element.style.removeProperty('width');
    }
    save();
    schedule();
  });
  applyDisplay();

  const settingsLinks = [...document.querySelectorAll('.settings-nav a')];
  const clearSettingsSearch = setupSettingsSearch(document);
  const settingsPane = document.getElementById('workspace-pane');
  /** Follow the settings link without replacing forms, in-progress edits or running checks. */
  function showSettingsPage() {
    clearSettingsSearch();
    if (settingsPane.dataset.view !== 'settings') return;
    const active = settingsLinks.find(link => link.hash === root.location.hash) ?? settingsLinks[0];
    for (const link of settingsLinks) {
      document.getElementById(link.hash.slice(1)).hidden = link !== active;
      if (link === active) link.setAttribute('aria-current', 'location');
      else link.removeAttribute('aria-current');
    }
    settingsPane.scrollTop = 0;
  }
  // The target may still be hidden when the browser follows the fragment.
  // Wait for both navigation and settings to reveal it before moving focus.
  const listPage = document.getElementById('settings-list');
  const focusListPage = () => {
    if (!listPage || listPage.hidden || settingsPane.dataset.view !== 'settings') return;
    listPage.focus({ preventScroll: true });
    listPage.scrollIntoView({ block: 'nearest', behavior: 'instant' });
  };
  for (const link of [pinned, shortcut]) link.addEventListener('click', event => {
    if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
    closeQuick();
    if (root.location.hash === link.hash) {
      event.preventDefault();
      focusListPage();
    }
  });
  showSettingsPage();
  root.addEventListener('hashchange', () => {
    showSettingsPage();
    if (root.location.hash === shortcut.hash) focusListPage();
  });
  new root.MutationObserver(showSettingsPage).observe(settingsPane, {
    attributes: true,
    attributeFilter: ['data-view'],
  });
  setupJobTools(document);
})(typeof window !== 'undefined' ? window : globalThis);
