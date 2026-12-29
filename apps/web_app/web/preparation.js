'use strict';

// The workspace runs the batch. Polls only read progress. Reopening a tab
// must never act as a request to create, resume or retry a document.
function createPreparationPanel({
  api, element, newDraftRequestId, setWorkspaceView, updateReviewSelection, notify,
  openConfirmedSavedJob, showStoredDrafts, showExportedPdf,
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
          || (d.pdf != null && (!d.draft_id || !/^[a-f0-9]{32}$/.test(d.pdf.id)
            || !/^reviewed-[a-f0-9]{32}$/.test(d.pdf.task) || typeof d.pdf.text_matches !== 'boolean'))
          || typeof d.id !== 'string' || !d.id.trim() || (d.preferred != null && typeof d.preferred !== 'string'))) {
      throw new Error('Could not verify the draft progress.');
    }
    return next;
  }
  // The job and title are not unique. Reopen only this batch's exact export.
  function pdfDetails(item, requestId, doc) {
    const panel = element('div', '', 'export-status');
    panel.hidden = true;
    panel.id = 'prepared-' + doc.pdf.id;
    panel.setAttribute('role', 'status');
    let revision = 0;
    const toggle = button('PDF details', async () => {
      const owner = ++revision;
      panel.hidden = !panel.hidden;
      toggle.setAttribute('aria-expanded', String(!panel.hidden));
      if (panel.hidden) {
        panel.replaceChildren();
        return;
      }
      const current = () => owner === revision && !away && item.isConnected && batch?.request_id === requestId;
      panel.replaceChildren(element('p', 'Checking the saved PDF…'));
      try {
        const result = await api('/api/preparation/pdf', {
          request_id:requestId, draft_id:doc.draft_id, id:doc.id, kind:doc.kind,
          task_id:doc.pdf.task, document_id:doc.pdf.id,
        });
        if (!current()) return;
        if (result?.request_id !== requestId || result.draft_id !== doc.draft_id
            || result.job_id !== doc.id || result.kind !== doc.kind
            || result.id !== doc.pdf.id || result.task_id !== doc.pdf.task
            || typeof result.current !== 'boolean' || typeof result.record_saved !== 'boolean'
            || typeof result.name !== 'string' || !result.name
            || (result.text_check?.status === 'matches') !== doc.pdf.text_matches) {
          throw new Error('The saved PDF changed. Refresh the list and try again.');
        }
        if (result.current && doc.outcome === 'saved') {
          showExportedPdf(panel, result, doc.pdf.task);
        } else {
          panel.replaceChildren(element('p', 'This PDF is an earlier version. You can find it in Documents. Review the changes before preparing a new draft.', 'review-label'));
        }
      } catch (error) {
        if (current()) panel.replaceChildren(element('p', error.message, 'review-label'), button('Refresh list', refresh));
      }
    });
    toggle.setAttribute('aria-controls', panel.id);
    toggle.setAttribute('aria-expanded', 'false');
    item.append(toggle, panel);
  }
  function render(next) {
    // Saving a PDF changes its row independently of the drafting revision.
    // Keep an open PDF and its focus while a different draft progresses.
    const previous = batch;
    const reuse = next && next.request_id === previous?.request_id
      && list.childElementCount === next.documents.length;
    if (reuse && JSON.stringify(next) === JSON.stringify(previous)) return;
    batch = next;
    root.hidden = !batch;
    actions.replaceChildren();
    if (!reuse) list.replaceChildren();
    if (!batch) return;
    const saved = batch.documents.filter(d => d.outcome === 'saved').length;
    summary.textContent = phases.get(batch.phase) + ' · ' + saved + ' of ' + batch.documents.length + ' saved for review';
    const command = (label, action, primary) => button(label, () => {
      if (next === batch) return send('control', {action, request_id:next.request_id, revision:next.revision});
    }, primary);
    if (batch.phase === 'running') actions.append(command('Pause', 'pause'));
    if (batch.phase === 'paused') actions.append(command('Resume drafting', 'resume', true));
    if (['paused', 'running', 'pausing'].includes(batch.phase)) actions.append(command('Stop batch', 'stop'));
    for (const [index, doc] of batch.documents.entries()) {
      if (reuse && JSON.stringify(doc) === JSON.stringify(previous.documents[index])) continue;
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
        if (doc.pdf) pdfDetails(item, next.request_id, doc);
      } else if (doc.title && !['waiting', 'drafting', 'cancelled'].includes(doc.outcome)) {
        const preferred = doc.outcome === 'duplicate' && doc.preferred;
        item.append(button(preferred ? 'Preferred listing' : 'Job details',
          () => openConfirmedSavedJob(preferred || doc.id).catch(error => notify(error.message))));
      }
      if (reuse) list.children[index].replaceWith(item);
      else list.append(item);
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
  window.addEventListener('pagehide', () => { away = true; ++request; clearTimeout(timer); list.replaceChildren(); });
  window.addEventListener('pageshow', event => { if (event.persisted) { away = false; void refresh(); } });
  window.addEventListener('focus', () => { if (!away) void refresh(); });
  return {
    open, active, refresh,
    begin: (ids, kind) => active() ? open() : send('start', {ids, kind, request_id:newDraftRequestId()}),
  };
}
if (typeof module !== 'undefined') module.exports = {createPreparationPanel};
