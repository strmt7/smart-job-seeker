'use strict';

// The workspace runs the batch. Polls only read progress. Reopening a tab
// must never act as a request to create, resume or retry a document.
function createPreparationPanel({
  api, element, newDraftRequestId, setWorkspaceView, updateReviewSelection, notify,
  openConfirmedSavedJob, showStoredDrafts,
}) {
  const root = document.querySelector('#preparation');
  const summary = document.querySelector('#preparation-summary');
  const actions = document.querySelector('#preparation-actions');
  const list = document.querySelector('#preparation-items');
  const phases = new Map([
    ['running', 'Preparing drafts'], ['pausing', 'Pausing after this draft'],
    ['paused', 'Drafting paused'], ['stopping', 'Stopping after this draft'],
    ['stopped', 'Drafting stopped'], ['finished', 'Drafting finished'],
  ]);
  const labels = new Map([
    ['waiting', 'Waiting'], ['drafting', 'Drafting'], ['saved', 'Saved for review'],
    ['duplicate', 'Same opening. Use the preferred listing.'],
    ['check_duplicates', 'Check possible duplicates and application history.'],
    ['unavailable', 'Check that the job is available and shortlisted.'],
    ['changed', 'The job, application link or your details changed. Review before drafting again.'],
    ['failed', 'Could not draft. Check your qualifications, template and local model.'],
    ['interrupted', 'Interrupted. Check saved drafts before starting again.'],
    ['historical', 'Earlier version. Review the changed inputs.'], ['cancelled', 'Cancelled'],
  ]);
  let batch = null, writing = false, timer, request = 0, away = false;
  const active = () => writing || Boolean(batch && !['finished', 'stopped'].includes(batch.phase));
  function open() {
    setWorkspaceView('applications');
    root.hidden = false;
    document.querySelector('#preparation-title').focus({preventScroll: true});
    root.scrollIntoView({block: 'start'});
  }
  function button(label, fn, primary = false) {
    const node = element('button', label, primary ? '' : 'button-secondary');
    node.type = 'button';
    node.addEventListener('click', fn);
    return node;
  }
  function parse(reply) {
    const next = reply?.batch;
    if (next === null) return null;
    if (!phases.has(next?.phase) || !/^b-[a-f0-9]{32}$/.test(next.request_id)
        || typeof next.revision !== 'string' || !/^[1-9]\d*$/.test(next.revision)
        || !Array.isArray(next.documents) || !next.documents.length || next.documents.length > 20
        || next.documents.some(d => !labels.has(d?.outcome) || !['cv', 'cover_letter'].includes(d.kind)
          || (['saved', 'historical'].includes(d.outcome)
            ? !/^b-[a-f0-9]{32}$/.test(d.draft_id) : d.draft_id != null)
          || typeof d.id !== 'string' || !d.id.trim() || (d.preferred != null && typeof d.preferred !== 'string'))) {
      throw new Error('Could not verify the draft progress.');
    }
    return next;
  }
  function render(next) {
    if (next && next.request_id === batch?.request_id && next.revision === batch.revision && list.childElementCount) return;
    batch = next;
    root.hidden = !batch;
    actions.replaceChildren();
    list.replaceChildren();
    if (!batch) return;
    const saved = batch.documents.filter(d => d.outcome === 'saved').length;
    summary.textContent = phases.get(batch.phase) + ' · ' + saved + ' of ' + batch.documents.length + ' saved for review';
    const command = (label, action, primary) => button(label, () => {
      if (next === batch) return send('control', {action, request_id:next.request_id, revision:next.revision});
    }, primary);
    if (batch.phase === 'running') actions.append(command('Pause', 'pause'));
    if (batch.phase === 'paused') actions.append(command('Resume drafting', 'resume', true));
    if (['paused', 'running', 'pausing'].includes(batch.phase)) actions.append(command('Stop batch', 'stop'));
    for (const doc of batch.documents) {
      const item = element('li', '');
      const name = [doc.title, doc.employer].filter(Boolean).join(' · ') || 'Unavailable job';
      const kind = doc.kind === 'cv' ? 'CV' : 'Cover letter';
      const text = element('div', '');
      text.append(element('strong', name + ' · ' + kind), element('p', labels.get(doc.outcome), 'footnote'));
      item.append(text);
      if (doc.draft_id) {
        item.append(button('Review draft', () => showStoredDrafts(
          {id:doc.id, title:doc.title, employer:doc.employer},
          {id:doc.draft_id, kind:doc.kind, batch_id:next.request_id},
        )));
      } else if (doc.title && !['waiting', 'drafting', 'cancelled'].includes(doc.outcome)) {
        const preferred = doc.outcome === 'duplicate' && doc.preferred;
        item.append(button(preferred ? 'Preferred listing' : 'Job details',
          () => openConfirmedSavedJob(preferred || doc.id).catch(error => notify(error.message))));
      }
      list.append(item);
    }
  }
  function schedule() {
    clearTimeout(timer);
    if (!away && !writing && ['running', 'stopping', 'pausing'].includes(batch?.phase)) {
      timer = setTimeout(refresh, 2000);
    }
  }
  function failed(error) {
    root.hidden = false;
    batch = null;
    summary.textContent = 'Could not check the latest draft progress. ' + error.message;
    list.replaceChildren();
    actions.replaceChildren(button('Refresh progress', refresh));
  }
  async function refresh() {
    if (writing || away) return;
    const owner = ++request;
    clearTimeout(timer);
    try {
      const response = await api('/api/preparation/status', {});
      if (owner === request) render(parse(response));
    } catch (error) {
      if (owner === request) failed(error);
    } finally {
      if (owner === request) {
        updateReviewSelection();
        schedule();
      }
    }
  }
  async function send(operation, body) {
    if (writing) return;
    ++request;
    clearTimeout(timer);
    writing = true;
    actions.inert = true;
    updateReviewSelection();
    if (operation === 'start') {
      summary.textContent = 'Checking the selected jobs…';
      actions.replaceChildren();
      list.replaceChildren();
      open();
    }
    try {
      const next = parse(await api('/api/preparation/' + operation, body));
      if (next?.request_id !== body.request_id) throw new Error('Unexpected batch receipt.');
      render(next);
    } catch (error) {
      // Check the authoritative receipt after a conflict or lost response.
      // Never replay the operation on a timer.
      notify(error.message);
      try { render(parse(await api('/api/preparation/status', {}))); }
      catch (readError) { failed(readError); }
    } finally {
      writing = false;
      actions.inert = false;
      updateReviewSelection();
      schedule();
    }
  }
  window.addEventListener('pagehide', () => { away = true; ++request; clearTimeout(timer); });
  window.addEventListener('pageshow', event => { if (event.persisted) { away = false; void refresh(); } });
  window.addEventListener('focus', () => { if (!away) void refresh(); });
  return {
    open, active, refresh,
    begin: (ids, kind) => active() ? open() : send('start', {ids, kind, request_id:newDraftRequestId()}),
  };
}
if (typeof module !== 'undefined') module.exports = {createPreparationPanel};
