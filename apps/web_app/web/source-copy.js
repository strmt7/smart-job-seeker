/* Shared page-copy state survives job-list rerenders without duplicate polling. */
(() => {
  const views = new Map();
  const savedReads = new Map();
  // Every new monitor owns its cancellation state, including reconnects to the same task.
  function activity(task, job, preview) {
    return { task, job, preview, active: true, phase: 'starting', cancelling: false,
      stopRequest: null, preparation: null, result: null, error: null };
  }
  const state = { ...activity(null, null, false), active: false, cleanup: false };
  let client, monitor = null, recovering = null, recoveryError = null, finished;
  let savedReadTail = Promise.resolve();
  const phases = {
    preparing: 'Getting the page and your selections ready…', starting: 'Starting the page copy…',
    tools: 'Getting the browser ready…', reading: 'Reading the original page…',
    resources: 'Saving images and other page files…', preview: 'Opening the saved page…',
    checking_fields: 'Checking the fields on the saved form…', rehearsal: 'Checking autofill in the saved copy…',
    saved: 'Finishing up…', publishing: 'Saving the report…',
  };
  const pageTasks = {
    copy: { stop: 'Stop current copy', stopping: 'Stopping the page copy…',
      other: 'Another job’s page copy is running. You can stop it here.', otherStop: 'Stopping the page copy for another job…' },
    preview: { stop: 'Stop preview', stopping: 'Stopping the preview…',
      other: 'A preview is open for another job. You can stop it here.', otherStop: 'Stopping the preview for another job…' },
    preparation: { stop: 'Stop preparation', stopping: 'Stopping preparation…',
      other: 'An application is being prepared for another job. You can stop it here.', otherStop: 'Stopping preparation for another job…' },
  };
  /**
   * Renders all connected source-copy panels and removes detached views.
   * @returns {void}
   */
  function publish() {
    for (const [node, view] of views) {
      if (node.isConnected) view.render(); else views.delete(node);
    }
    // History cards can outlive the job panel that started the active task.
    for (const button of document.querySelectorAll('.source-copy-start')) {
      button.disabled = state.active || state.cleanup;
    }
  }
  /**
   * Normalizes an observation count without interpreting missing data as zero.
   * @param {unknown} value Observed count.
   * @returns {number|null} Nonnegative safe integer or null.
   */
  function count(value) { return Number.isSafeInteger(value) && value >= 0 ? value : null; }
  /** Format a field name with the section path from the saved review. */
  function scopedLabel(key) {
    const sections = Array.isArray(key.sections) ? key.sections.filter(s => typeof s === 'string') : [];
    return [...sections, key.label].join(' · ').slice(0, 500);
  }
  /** Name unexpected fields only when both saved readings agree on their full paths.
   * This is display text only. Never infer verification or expose answer values here.
   */
  function extraFieldNotice(summary) {
    const extra = count(summary.extra_native_count);
    if (!extra) return 'Some fields in the screenshot don’t match the prepared answers. Check the saved page.';
    const fallback = extra === 1 ? 'Check the extra field in the saved summary.'
      : `Check the ${extra} extra fields in the saved summary.`;
    const visual = summary.visual?.observations;
    if (summary.native_revalidated !== true || summary.native_incomplete !== false
        || summary.visual?.phase !== 'final_review' || extra !== summary.extra_visual_count
        || !Array.isArray(summary.native_rows) || !Array.isArray(visual)
        || !Array.isArray(summary.comparisons) || !summary.comparisons.length
        || summary.comparisons.length !== summary.expected_count
        || summary.comparisons.some(item => item?.status !== 'matched')) return fallback;
    // Require exact spelling here. Leave any normalization to the authoritative comparison.
    const path = key => typeof key?.label === 'string' && key.label.trim()
      && Array.isArray(key.sections) && key.sections.every(s => typeof s === 'string')
      ? JSON.stringify([...key.sections, key.label]) : null;
    const expected = new Set(summary.comparisons.map(item => path(item.key)));
    if (expected.has(null) || expected.size !== summary.comparisons.length) return fallback;
    const rows = summary.native_rows.map(row => row?.answer?.key);
    const coversExpected = keys => {
      const observed = new Set(keys.map(path));
      return keys.length === expected.size + extra && !observed.has(null)
        && [...expected].every(key => observed.has(key));
    };
    if (!coversExpected(rows) || !coversExpected(visual)) return fallback;
    const other = rows.filter(key => !expected.has(path(key)));
    const printed = visual.filter(key => !expected.has(path(key)));
    if (other.length !== extra || printed.length !== extra || extra > 4
        || other.some((key, index) => path(key) !== path(printed[index]))) return fallback;
    return extra === 1 ? `Check the extra field in the saved summary (${scopedLabel(other[0])}).`
      : `Check these extra fields in the saved summary (${other.map(scopedLabel).join(', ')}).`;
  }
  /** Resolve the entry flagged by the saved-image reader, without displaying the answer. */
  function missingEntryImage(preview) {
    if (preview?.final_review_image_verified !== false) return null;
    const index = count(preview.final_review_entry_issue);
    const fields = preview.rehearsal?.fields;
    const field = index !== null && Array.isArray(fields) && fields[index];
    const view = count(field?.view);
    if (!view || !Array.isArray(preview.views) || view >= preview.views.length
        || !supportedView(preview.views[view - 1]) || preview.views[view - 1].review_observation
        || field.sensitive || field.native_verified !== true || field.status !== 'visually_matched'
        || typeof field.label !== 'string' || !field.label.trim()) return null;
    return field;
  }
  /**
   * Checks the retained preparation and candidate-input manifest references represented by a preview.
   * @param {object} preview Saved preview and preparation receipts.
   * @returns {string|null} Review notice for incomplete/unverified evidence, or null when no archive issue is found.
   */
  function preparationArchiveIssue(preview) {
    const archive = preview?.preparation_archive;
    if (preview?.final_review_image_verified === false) {
      const field = missingEntryImage(preview);
      if (field) return `${handoffLabel(field)} · A saved image is missing or has changed. Review this answer again.`;
      const index = count(preview.final_review_detail_issue);
      const details = Array.isArray(preview.views) && preview.views.at(-1)?.final_summary?.detail_reads;
      const key = index !== null && Array.isArray(details) && details[index]?.key;
      if (typeof key?.label === 'string' && key.label.trim()) {
        return `${scopedLabel(key)} · A saved image is missing or has changed. Review this answer again.`;
      }
      return 'The final review image could not be verified. Check the saved evidence.';
    }
    if (archive?.status === 'incomplete') {
      return typeof archive.error === 'string' && archive.error.trim()
        ? archive.error.slice(0, 400) : 'The file inventory could not be saved. Check the available files in the application record.';
    }
    const source = preview?.rehearsal?.candidate_source;
    const candidateScopes = ['saved_candidate_materials', 'saved_candidate_contacts'];
    if (!candidateScopes.includes(preview?.rehearsal?.scope) && !candidateScopes.includes(source?.scope)) return null;
    const readback = preview?.verified_candidate_inputs;
    const fingerprint = value => typeof value === 'string' && /^[a-f0-9]{64}$/.test(value);
    if (archive?.status === 'saved' && archive.name === 'preparation-manifest.json'
        && fingerprint(archive.sha256) && count(archive.bytes) > 0 && archive.bytes <= 512 * 1024
        && count(archive.files) > 0 && archive.files <= 2000
        && fingerprint(source?.snapshot_sha256) && source.snapshot_sha256 === readback?.snapshot_sha256
        && source.scope === readback?.scope) return null;
    return 'We couldn’t verify the saved details or file list. Check the application record before using these answers.';
  }
  // Older saved runs left halted false while searching for other frames.
  // Only the last transition describes the handoff for the whole run.
  function needsManualReview(rehearsal) {
    const last = Array.isArray(rehearsal?.sections) ? rehearsal.sections.at(-1) : null;
    return rehearsal?.halted === true
      || (last?.status === 'stopped' && last.reason === 'no_forward_control');
  }
  const supportedView = view => view?.kind === 'page' || view?.kind === 'frame';
  /** Keep the field and the nearest section visible when a saved label is long. */
  function handoffLabel(field) {
    const clean = part => typeof part === 'string'
      ? part.replace(/[\u202a-\u202e\u2066-\u2069]/gu, '').replace(/[\s\p{Cc}]+/gu, ' ').trim() : '';
    const key = field.summary_key;
    const leaf = clean(key?.label);
    const sections = Array.isArray(key?.sections) ? key.sections.map(clean) : null;
    const valid = leaf && sections?.every(Boolean);
    const scope = valid ? sections.join(' · ') : '';
    const caption = valid ? leaf : clean(field.label) || 'Field';
    // Match the saved field label budget. Preserve both ends for numbered groups.
    const limit = 160;
    const shorten = (text, budget) => {
      if (text.length <= budget) return text;
      const chars = Array.from(text);
      if (chars.length <= budget) return text;
      const middle = Math.floor(budget / 2);
      return chars.slice(0, middle).join('') + '…' + chars.slice(middle + 1 - budget).join('');
    };
    if (!scope) return shorten(caption, limit);
    const available = limit - ' · '.length;
    const prefix = Math.min(scope.length, Math.max(Math.floor(available / 2), available - caption.length));
    return shorten(scope, prefix) + ' · ' + shorten(caption, available - prefix);
  }
  /** Follow an explicit one-based entry reference only within one saved section. */
  function changedEntryHandoff(preview, stop) {
    const { rehearsal, views } = preview;
    const end = count(stop.view), position = count(stop.changed_entry);
    if (!position || end !== views.length || !end || preview.truncated || preview.uninspected_images) return null;
    const field = rehearsal.fields[position - 1], from = count(field?.view);
    const terminal = views[end - 1];
    if (!from || from > end || field.sensitive || field.status !== 'changed_after_entry'
        || field.native_verified !== false || !supportedView(terminal) || !count(terminal.section)
        || !count(terminal.scope_view) || terminal.scope_view > from) return null;
    for (let view = end, i = rehearsal.sections.length - 2; view >= from; --view, --i) {
      const current = views[view - 1];
      if (current?.kind !== terminal.kind || current.scope_view !== terminal.scope_view
          || current.section !== terminal.section || current.review_observation
          || current.independent_entry?.blocked !== false) return null;
      if (view === from) break;
      const step = rehearsal.sections[i];
      if (step?.status !== 'conditional_reinspection' || step.view !== view - 1 || step.next_view !== view) return null;
    }
    return { field, label: handoffLabel(field), stoppedView: end };
  }
  /** Locate a terminal field check when entry stopped before the section handoff. */
  function fieldHandoff(preview) {
    const { rehearsal, views, model_admission: admission } = preview;
    if (rehearsal?.halted !== true || !Array.isArray(rehearsal.fields) || !Array.isArray(views)
        || admission?.memory?.stop_reason === 'host_memory' || admission?.mode === 'unavailable') return null;
    const last = Array.isArray(rehearsal.sections) ? rehearsal.sections.at(-1) : null;
    if (last?.status === 'stopped' && last.reason === 'field_changed') return changedEntryHandoff(preview, last);
    const final = rehearsal.fields.at(-1);
    const view = count(final?.view);
    if (!view || !supportedView(views[view - 1]) || views[view - 1].review_observation === true) return null;
    // Preserve explicit section stops, except an earlier frame without a forward control.
    if (last && !(last.status === 'advanced' && last.to === view)
        && !(last.status === 'conditional_reinspection' && last.next_view === view)
        && !(last.status === 'stopped' && last.reason === 'no_forward_control'
            && count(last.view) > 0 && last.view < view)) return null;
    const imageCheck = final.native_verified === true
      && ['visual_unobserved', 'visual_difference', 'visual_review_failed', 'visual_unavailable'].includes(final.status);
    const entryCheck = final.native_verified === false
      && ['changed_after_entry', 'entry_unverified'].includes(final.status);
    const beforeEntry = final.status === 'before_entry_review_required' && final.native_verified === undefined;
    if (!imageCheck && !entryCheck && !beforeEntry) return null;
    // A failed entry can invalidate a previously checked answer in this same view.
    const field = entryCheck ? rehearsal.fields.find(item => item?.view === view
      && item.status === 'changed_after_entry' && item.native_verified === false) || final : final;
    return { field, label: handoffLabel(field) };
  }
  /** Name required questions only when the last stop identifies each one in its own saved view. */
  function requiredHandoff(preview, options) {
    const run = preview?.rehearsal, admission = preview?.model_admission;
    const stop = Array.isArray(run?.sections) && run.sections.at(-1);
    if (run?.halted !== true || stop?.status !== 'stopped' || stop.reason !== 'required_fields_unverified'
        || !count(stop.view) || !Array.isArray(preview.views) || options.recordComplete === false
        || preview.truncated || preview.uninspected_frames || preview.replay?.blocked
        || admission?.memory?.stop_reason === 'host_memory' || admission?.mode === 'unavailable'
        || (run.visual_gate?.required && run.visual_gate.available !== true)
        || reviewInputIssues(preview, options).length || preparationArchiveIssue(preview)) return null;
    const view = preview.views[stop.view - 1], labels = stop.unverified_required_fields;
    if (!supportedView(view) || view.review_observation || view.independent_entry?.blocked
        || !Array.isArray(view.fields) || view.field_count !== view.fields.length
        || !Array.isArray(labels) || !labels.length || labels.length > view.fields.length) return null;
    const required = new Set(labels);
    if (required.size !== labels.length) return null;
    const seen = new Set();
    for (const field of view.fields) {
      if (!required.has(field?.label)) continue;
      if (field?.required !== true || field.label_truncated !== false || seen.has(field.label)
          || typeof field.label !== 'string' || !field.label.trim() || handoffLabel(field) !== field.label) return null;
      seen.add(field.label);
    }
    if (seen.size !== required.size) return null;
    const message = labels.length === 1 ? `Check the required field “${labels[0]}”.`
      : `Check ${labels.length} required fields in the saved copy.`;
    return {index:stop.view - 1, labels:required, message};
  }
  /** A saved page without controls can stop before the model is ever needed. */
  function stoppedWithoutFields(preview) {
    const run = preview?.rehearsal;
    const stop = Array.isArray(run?.sections) && run.sections.at(-1);
    const empty = list => Array.isArray(list) && list.length === 0;
    const view = preview?.views?.[0];
    return preview?.model_admission?.mode === 'unused' && preview.model_admission.memory?.stop_reason !== 'host_memory'
      && run?.halted === true && run.sections?.length === 1
      && stop?.status === 'stopped' && stop.reason === 'no_editable_fields' && stop.view === 1
      && preview.views?.length === 1 && supportedView(view) && view.field_count === 0 && empty(view.fields)
      && empty(run.fields) && empty(run.visual_gate?.targets) && !view.review_observation
      && !preview.truncated && !preview.uninspected_frames && !preview.replay?.blocked;
  }
  /** Collapse older plan notes only when this complete view accounts for their exact labels. */
  function coveredPlanNotes(view, needs, checks) {
    const covered = new Set();
    if (!needs) return covered;
    const counts = new Map(), checked = new Map();
    for (const field of view.fields) counts.set(field?.label, (counts.get(field?.label) || 0) + 1);
    for (const check of checks) checked.set(check.label, checked.has(check.label) ? null : check);
    let other = 0, complete = true;
    for (const field of view.fields) {
      if (field?.required !== true) {
        if (field?.required !== false) complete = false;
        continue;
      }
      const {label, kind} = field;
      if (!kind) complete = false;
      if (needs.has(label)) {
        covered.add(`Model flagged a field for manual review: ${label}`);
      } else {
        const check = checked.get(label);
        if (counts.get(label) !== 1 || field.label_truncated !== false || !label || handoffLabel(field) !== label
            || !kind || check?.kind !== kind || !field.control?.logical?.selector
            || JSON.stringify(field.control) !== JSON.stringify(check.control)
            || check.status !== 'visually_matched' || check.native_verified !== true) {
          complete = false;
          continue;
        }
      }
      covered.add(`Required field needs review: ${label}`);
      if (!['text', 'email', 'textarea', 'select', 'radio'].includes(kind)) other++;
    }
    if (complete && other) covered.add(`${other} required field(s), such as attachments, dates or checkboxes, are not covered by these profile suggestions. Review them separately.`);
    return covered;
  }
  /** Present equivalent saved diagnostics once, leaving the original record intact. */
  function reviewNote(text) {
    if (text === 'a required hidden control needs manual review'
        || text === 'A required control is hidden. It may belong to another step or to a custom widget; inspect the visible browser and review all steps before proceeding.') {
      return 'A required field isn’t visible. Check the other steps in the form.';
    }
    return text;
  }
  /** Apply the same input checks to live status responses and reopened records. */
  function reviewInputIssues(preview, options = {}) {
    const source = preview?.rehearsal?.candidate_source;
    const profile = options.currentCandidateProfile !== undefined
      ? options.currentCandidateProfile : preview?.candidate_profile_current;
    const facts = options.currentCandidateFacts !== undefined
      ? options.currentCandidateFacts : preview?.candidate_facts_current;
    const issues = [];
    if (source?.facts_selected === true && facts !== true) {
      issues.push(facts === false
        ? 'Reviewed qualifications have changed since this rehearsal. Review these saved answers before using them.'
        : 'The current qualifications could not be verified. Review this saved snapshot.');
    }
    if ((source?.scope === 'saved_candidate_contacts' || source?.contacts_selected === true
        || source?.history_selected === true || source?.facts_selected === true) && profile !== true) {
      issues.push(profile === false
        ? 'Your profile has changed. Check the saved answers against your current details.'
        : 'We couldn’t check your current profile. Review the saved answers before using them.');
    }
    const documents = preview?.verified_candidate_inputs?.documents;
    const linked = Array.isArray(documents) && documents.some(doc => doc?.visual_review);
    const context = preview?.linked_visual_context_current;
    if (context === false || context === null || (linked && context !== true)) {
      issues.push(context === false ? 'At least one linked visual check is from an earlier context.'
        : 'The current context for linked visual checks could not be verified.');
    }
    return issues;
  }
  /** Translate a latest-result response into the same options used by the preview. */
  function reviewOptions(saved) {
    return {currentCandidateProfile:saved.current_candidate_profile, currentCandidateFacts:saved.current_candidate_facts};
  }
  /**
   * Checks whether the saved preview reports a complete isolated final review with matching native answer evidence.
   * @param {object} preview Saved preview, replay isolation and review observations.
   * @param {string[]} issues Unverified or stale inputs.
   * @returns {number} Last view index when the recorded checks agree; -1 otherwise.
   */
  function verifiedReviewIndex(preview, issues) {
    const replay = preview?.replay;
    if (issues.length || preparationArchiveIssue(preview)
        || !Array.isArray(preview?.views) || preview.truncated !== false || preview.uninspected_frames !== 0
        || replay?.external_delivery !== 'not_performed_by_replay' || replay.blocked !== 0
        || replay.cached_non_read_replies !== 0 || replay.unmanaged_child_sessions !== 0
        || replay.unreplayed_transports !== 0 || replay.network_isolation?.loopback_exempt !== false
        || !preview.manifest_sha256 || replay.isolation_recheck?.manifest_sha256 !== preview.manifest_sha256) return -1;
    const index = preview.views.length - 1;
    const view = preview.views[index];
    const summary = view?.final_summary;
    if (summary?.reading_image !== undefined || summary?.document_phase !== undefined) {
      if (preview.final_review_image_verified !== true || view.kind !== 'page'
          || summary.document_image?.scope !== 'scrolling_root' || summary.overview_image !== undefined
          || summary.document_phase?.phase !== 'final_review' || summary.visual?.phase !== 'final_review'
          || summary.reading_image?.layout !== 'white_gap_v1'
          || summary.reading_image.source_sha256 !== view.sha256) return -1;
    }
    const host = preview.views[0];
    if (view?.kind === 'frame' && host?.field_count > 0) {
      const fields = preview.rehearsal?.fields;
      const stop = preview.rehearsal?.sections?.at(-1);
      if (host.kind !== 'page' || host.verified_frame_view !== 2 || view.scope_view !== 2
          || stop?.rechecked_parent_view !== 1 || stop.review_view !== index + 1
          || summary?.verified_parent_view !== 1 || !Array.isArray(fields)
          || fields.length !== summary.expected_count
          || !fields.some(field => field?.view === 1) || !fields.some(field => field?.view === 2)
          || fields.some(field => field?.native_verified !== true || field.status !== 'visually_matched')) return -1;
    }
    if (!['page','frame'].includes(view?.kind) || view.review_observation !== true || view.final_review !== true
        || summary?.scope !== 'offline_saved_summary' || summary.status !== 'answers_verified'
        || summary.native_revalidated !== true || summary.native_incomplete !== false
        || !(count(summary.expected_count) > 0) || summary.matched_count !== summary.expected_count
        || preview.views.findIndex(view => view?.final_review === true) !== index) return -1;
    return index;
  }
  /**
   * Builds the saved-question answer preparation panel with scoped context and finite status collection.
   * @param {object} control Saved control identity and label evidence.
   * @param {Function} el Element factory.
   * @param {object} options Workspace API and saved job/attempt scope, optional evidence renderer.
   * @returns {HTMLElement} Answer preparation region; no live form action.
   */
  function questionPreparation(control, el, options) {
    const root=el('div','','source-question-preparation'), open=el('button','Prepare answer','button-secondary');
    open.type='button';root.append(open);
    const identity={id:options.jobId,attempt_id:options.attemptId,number:control.number};
    open.addEventListener('click',async()=>{
      if(open.disabled)return;open.disabled=true;
      const panel=el('section','','source-question-review'), status=el('p','Loading saved question…','footnote');
      status.setAttribute('role','status');root.replaceChildren(open,panel);panel.append(status);
      try {
        const context=await options.api('/api/job-source/question',identity);
        if(typeof context.question!=='string'||typeof context.digest!=='string')throw Error('The saved question could not be verified.');
        panel.replaceChildren(el('h4','Answer preparation'),el('p',context.question,'source-question-text'),el('p',context.notice,'footnote'));
        /**
         * Renders a retained answer as read-only text with its source evidence.
         * @param {object} answer Prepared answer and citations.
         * @param {string} caption Current or historical draft description.
         * @param {HTMLElement} container Destination; defaults to the review panel.
         * @returns {void}
         */
        function showDraft(answer,caption,container=panel){
          const value=el('textarea');value.value=typeof answer?.text==='string'?answer.text:'';
          value.readOnly=true;value.rows=5;value.setAttribute('aria-label','Prepared answer');
          container.append(el('p',caption,'footnote'),value);
          if(typeof options.renderEvidence==='function')options.renderEvidence(container,answer);
          else container.append(el('p','Review every claim against the supporting qualifications.','review-label'));
          const sources=Array.isArray(answer?.sources)?answer.sources.filter(source=>typeof source==='string').slice(0,10):[];
          if(sources.length){const facts=el('details'),summary=el('summary',`Cited qualifications (${sources.length})`);facts.append(summary);for(const source of sources)facts.append(el('p',source,'footnote'));container.append(facts);}
          container.append(el('p','Evidence checks are advisory. Confirm the facts and wording before using this answer.','footnote'));
        }
        for(const draft of Array.isArray(context.drafts)?context.drafts.slice(0,8):[])showDraft(draft.answer,draft.current?'Saved draft · supporting information unchanged':'Historical draft · supporting information changed');
        if(context.drafts_partial)panel.append(el('p','More saved files may be present in this application record.','footnote'));
        const start=el('button','Draft answer','button-secondary'), latest=el('div');start.type='button';panel.append(start,status,latest);
        status.textContent='Review the question above. The draft uses your reviewed qualifications and writing preferences.';
        start.addEventListener('click',async()=>{
          if(start.disabled)return;start.disabled=true;status.textContent='Preparing answer with your local model…';
          try {
            const started=await options.api('/api/job-source/answer-start',{...identity,digest:context.digest});
            if(typeof started.task_id!=='string')throw Error('The answer task could not be verified.');
            // Keep exactly this finite task observed even if its view is
            // rerendered. Completion archives the draft; no global timer/cache.
            const deadline=Date.now()+600000;
            while(Date.now()<deadline){
              const result=await options.api('/api/job-source/answer-status',{...identity,task_id:started.task_id});
              if(result.status==='complete'){
                latest.replaceChildren();showDraft(result.answer,`Saved in this application record: ${result.saved_file}`,latest);
                status.textContent='Draft saved. Review its accuracy and the current question before use.';return;
              }
              if(result.status!=='running')throw Error(result.error||'The answer could not be prepared.');
              await new Promise(resolve=>setTimeout(resolve,1000));
            }
            throw Error('Answer preparation timed out. Check the application record before trying again.');
          } catch(error){status.textContent=error.message;}
          finally {start.disabled=false;}
        });
      } catch(error){status.textContent=error.message;open.disabled=false;}
    });
    return root;
  }
  /**
   * Renders a bounded saved-page control outline and eligible question preparation controls.
   * @param {object|null} outline Saved structural control observations.
   * @param {Function} el Element factory.
   * @param {object} options Optional API and saved record scope.
   * @returns {HTMLElement} Disclosure or status explaining missing or unreadable controls.
   */
  function outlineView(outline, el, options={}) {
    if (!outline) return el('p', 'Controls were not assessed for this copy.', 'footnote');
    if (!['observed','partial'].includes(outline.status) || !Array.isArray(outline.controls) || outline.controls.length>256 || outline.controls.some(c=>!c||typeof c!=='object'))
      return el('p', 'Page controls could not be inspected. Review the saved copy manually.', 'footnote');
    const root=el('details','','source-form-outline'), summary=el('summary',`Page controls (${outline.controls.length} observed)`), list=el('ol','','source-form-controls');
    root.append(summary,el('p','Controls exposed by the saved page. Later steps, embedded forms and unsupported controls may be missing.','footnote'));
    if (!outline.controls.length) root.append(el('p','No supported controls were observed. Check the original page for an application link.','footnote'));
    const roles={textbox:'Text field',searchbox:'Search field',combobox:'Choice',listbox:'Choice list',checkbox:'Checkbox',radio:'Single choice',switch:'Toggle',spinbutton:'Number',slider:'Range',button:'Button',link:'Link'};
    let expanded=false;
    /**
     * Rebuilds the outline list using the current expansion limit and retained control observations.
     * @returns {void}
     */
    function render() {
      list.replaceChildren();
      for (const control of outline.controls.slice(0,expanded?256:12)) {
        const row=el('li');
        if(Array.isArray(control.context)&&control.context.length)row.append(el('p',control.context.join(' · '),'footnote'));
        row.append(el('strong',typeof control.label==='string'&&control.label?control.label:'Unlabelled control'));
        const requirement=control.required===true?'Required':control.required===false?'Optional':'Requirement not exposed';
        const state=control.disabled===true?'Disabled':control.disabled===false?'Enabled':'State not exposed';
        const metadata=[typeof roles[control.role]==='string'?roles[control.role]:'Control'];
        const action=control.role==='link'||control.role==='button';
        if(!action)metadata.push(requirement);
        if(!action||typeof control.disabled==='boolean')metadata.push(state);
        row.append(el('p',metadata.join(' · '),'footnote'));
        if(typeof control.description==='string'&&control.description)row.append(el('p',control.description,'footnote'));
        if(control.context_incomplete)row.append(el('p','The surrounding question context is incomplete.','footnote'));
        if(options.api&&options.jobId&&options.attemptId&&control.role==='textbox'&&control.label&&control.disabled!==true&&!control.context_incomplete)
          row.append(questionPreparation(control,el,options));
        list.append(row);
      }
    }
    render();root.append(list);
    if(outline.controls.length>12){const more=el('button',`Show all ${outline.controls.length} controls`,'button-secondary');more.type='button';more.setAttribute('aria-expanded','false');more.addEventListener('click',()=>{expanded=!expanded;render();more.textContent=expanded?'Show fewer controls':`Show all ${outline.controls.length} controls`;more.setAttribute('aria-expanded',String(expanded));});root.append(more);}
    if(outline.status==='partial')root.append(el('p','Some controls, labels or question context could not be retained. Review the original page.','footnote'));
    return root;
  }
  /**
   * Renders retained technical research, its status and original source links.
   * @param {HTMLElement} section Saved preview region.
   * @param {object|null} rehearsal Admitted saved rehearsal, if present.
   * @param {Function} el Element factory.
   * @returns {void} Appends historical advice and evidence without starting research.
   */
  function appendSavedResearch(section, rehearsal, el) {
    if (rehearsal) {
      for (const note of (Array.isArray(rehearsal.public_research) ? rehearsal.public_research : []).slice(0, 1)) {
        const research = el('details', '', 'source-copy-details source-research');
        research.append(el('summary', 'Technical research'));
        const result = note?.result;
        if (note?.source_status?.degraded === true) research.append(el('p', 'Some search services were unavailable. Results may be incomplete.', 'footnote'));
        research.append(el('p', result?.status === 'advice_available' ? result.advice : 'Technical research needs review.', 'footnote'));
        const reason = result?.reason || note?.reason;
        if (result?.status !== 'advice_available' && typeof reason === 'string') {
          const reasons = {
            no_progress: 'The model could not make further progress with the available sources.',
            research_deadline: 'The investigation reached its time limit.',
            research_budget: 'The investigation reached its request limit.',
            model_action_unavailable: 'The local model could not choose a supported research action.',
            unsupported_conclusion: 'The retrieved text did not support the model’s quotations.',
            research_context_budget: 'The investigation reached its context limit.',
            cancelled: 'The investigation was stopped.'
          };
          research.append(el('p', reasons[reason] || (reason.includes('_') ? 'Details are saved in the application record.' : reason), 'footnote'));
        }
        research.append(el('p', 'These notes do not approve or retry any application action.', 'footnote'));
        for (const source of (Array.isArray(result?.evidence) ? result.evidence : []).slice(0, 8)) {
          try {
            const url = new URL(source.url);
            if (url.protocol !== 'https:' || url.username || url.password) continue;
            const link = el('a', url.hostname, 'footnote');
            link.href = url.href; link.target = '_blank'; link.rel = 'noopener noreferrer';
            research.append(link);
          } catch (_) { /* An invalid archive reference is not a navigation target. */ }
        }
        section.append(research);
      }
    }
  }
  /**
   * Renders the saved candidate document inventory and linked visual context.
   * @param {HTMLElement} section Saved preview region.
   * @param {object} preview Retained preview and input verification evidence.
   * @param {object|null} rehearsal Admitted saved rehearsal, if present.
   * @param {Function} el Element factory.
   * @returns {void} Appends document labels and their recorded review states.
   */
  function appendSavedDocumentInventory(section, preview, rehearsal, el) {
    const verifiedDocuments = preview?.verified_candidate_inputs?.documents;
    const documents = verifiedDocuments || rehearsal?.candidate_source?.documents;
    if (Array.isArray(documents)) {
      for (const doc of documents.slice(0, 16)) {
        if (typeof doc?.filename !== 'string') continue;
        const role = doc.selection?.role === 'cv' ? 'CV' : doc.selection?.role === 'cover_letter' ? 'Cover letter' : 'Supporting document';
        section.append(el('p', `${role} · ${doc.filename}`, 'footnote'));
        if (verifiedDocuments && doc.visual_review) {
          if (doc.visual_review.needs_followup === true) {
            section.append(el('p', 'Linked visual check has findings or incomplete checks.', 'review-label'));
          } else if (preview.linked_visual_context_current === true) {
            section.append(el('p', 'Saved PDF and linked visual check verified.', 'footnote'));
          }
        }
      }
    }
  }
  /**
   * Show optional record identifiers. Keep any warning outside the disclosure.
   * @param {Function} el Workspace element factory.
   * @param {string} attempt Saved page ID, or empty when only the file list is known.
   * @param {boolean} inventory Whether the checked record includes the preparation file list.
   * @returns {HTMLDetailsElement} Closed disclosure without links or file access.
   */
  function recordDetails(el, attempt, inventory = false) {
    const details = el('details', '', 'page-record-details');
    details.append(el('summary', 'Record details'));
    if (attempt) details.append(el('span', 'Saved page ID'), el('code', attempt));
    if (inventory) details.append(el('span', 'File list'), el('code', 'preparation-manifest.json'));
    return details;
  }
  /**
   * Builds the static preview header and retains the status state used by its view selector.
   * @param {HTMLElement} section Saved preview region.
   * @param {object} preview Saved archive and review evidence.
   * @param {Function} el Element factory.
   * @param {object} options Display mode and optional current-candidate flags.
   * @returns {{rehearsal: object|null, verifiedReview: number, modelRefusal: string, memoryStopped: boolean, emptyPage: boolean, stopMessage: string, stopNotice: HTMLElement|null}} Retained review state for rendering individual views.
   */
  function appendPreviewHeader(section, preview, el, options) {
    const rehearsal = ['fictional_text_only', 'fictional_saved_form', 'saved_candidate_contacts', 'saved_candidate_materials'].includes(preview?.rehearsal?.scope) ? preview.rehearsal : null;
    const issues = reviewInputIssues(preview, options);
    const verifiedReview = verifiedReviewIndex(preview, issues);
    const modelRefusal = preview?.model_admission?.mode === 'unavailable' && typeof preview.model_admission.reason === 'string'
      ? preview.model_admission.reason.slice(0, 500) : '';
    const memoryStopped = preview?.model_admission?.memory?.stop_reason === 'host_memory';
    const emptyPage = stoppedWithoutFields(preview);
    const stopMessage = memoryStopped
      ? 'Preparation stopped because system memory ran low. Check the saved form before retrying.'
      : modelRefusal ? `Model startup stopped. ${modelRefusal}`
      : emptyPage ? 'No editable fields were found. Check whether this position still accepts applications.'
      : 'Autofill stopped. Check the saved form.';
    const stopNotice = needsManualReview(rehearsal) && verifiedReview < 0 ? el('p', stopMessage, 'review-label') : null;
    if (!options.inline) section.append(el('summary', rehearsal ? 'Offline autofill check' : 'Page preview'));
    const source = preview?.source_page?.attempt_id;
    const attempt = typeof source === 'string' ? source : '';
    const archiveIssue = preparationArchiveIssue(preview);
    const inventory = !archiveIssue && preview?.preparation_archive?.status === 'saved'
      && preview.preparation_archive.name === 'preparation-manifest.json';
    if (archiveIssue) section.append(el('p', archiveIssue, 'review-label'));
    for (const issue of issues) section.append(el('p', issue, 'review-label'));
    if (attempt || inventory) section.append(recordDetails(el, attempt, inventory));
    appendSavedResearch(section, rehearsal, el);
    if (rehearsal) {
      if (stopNotice) section.append(stopNotice);
      const inputs=[];
      if(rehearsal.candidate_source?.contacts_selected===true)inputs.push('your saved contact details');
      if(rehearsal.candidate_source?.history_selected===true)inputs.push('your checked career history');
      if(rehearsal.candidate_source?.facts_selected===true)inputs.push('your reviewed qualifications');
      const hasPdfs=Array.isArray(rehearsal.candidate_source?.documents)&&rehearsal.candidate_source.documents.length>0;
      if(hasPdfs)inputs.push('your PDFs');
      const pendingReview = verifiedReview < 0
        ? ` Check the ${hasPdfs ? 'PDF contents, layout' : 'answers'} and remaining steps. The employer’s site may run additional checks.` : '';
      section.append(el('p', rehearsal.scope === 'saved_candidate_materials'
        ? `You selected ${inputs.length ? new Intl.ListFormat('en').format(inputs) : 'your saved details'} for autofill.${pendingReview}`
        : rehearsal.scope === 'saved_candidate_contacts'
        ? 'You selected your saved contact details for autofill. No documents were selected. Check the remaining steps and any requirements on the employer’s site.'
        : 'This was a test with sample details. Check all answers and remaining steps on the employer’s site.', 'footnote'));
      if (rehearsal.visual_gate?.required && !rehearsal.visual_gate.available && !modelRefusal && !memoryStopped
          && !emptyPage) {
        section.append(el('p', 'A loaded local vision model is required before autofill. Check the model settings.', 'review-label'));
      }
    }
    appendSavedDocumentInventory(section, preview, rehearsal, el);
    return {rehearsal, verifiedReview, modelRefusal, memoryStopped, emptyPage, stopMessage, stopNotice};
  }
  /**
   * Renders recorded preview and offline rehearsal evidence with scoped saved-image inspection.
   * @param {object} preview Saved preview and review evidence.
   * @param {Function} el Element factory.
   * @param {object} options Workspace API, job/attempt IDs, display mode and optional current-candidate flags.
   * @returns {HTMLElement} Preview region preserving historical, unavailable and incomplete evidence states.
   */
  function previewView(preview, el, options) {
    const section = el(options.inline ? 'div' : 'details', '', 'source-copy-result');
    const {rehearsal, verifiedReview, modelRefusal, memoryStopped, emptyPage, stopMessage, stopNotice} =
      appendPreviewHeader(section, preview, el, options);
    const captures = Array.isArray(preview?.views) ? preview.views : [];
    const transitions = Array.isArray(rehearsal?.sections) ? rehearsal.sections : [];
    const lastStop = stopNotice && !memoryStopped && !modelRefusal
      ? transitions.findLast(item => item?.status === 'stopped') : null;
    const blockedView = lastStop?.reason === 'page_needs_review' ? (count(lastStop.view) ?? 0) - 1 : -1;
    const imagesIntact = preview.final_review_image_verified !== false;
    const missingEntry = missingEntryImage(preview);
    const affected = stopNotice ? fieldHandoff(preview) : null;
    const required = stopNotice ? requiredHandoff(preview, options) : null;
    const firstView = captures.findIndex(supportedView);
    if (firstView === -1) {
      section.append(el('p', 'No preview is available. Check the screenshots and status in the application record.', 'review-label'));
      return section;
    }
    const label = el('label', 'Saved page view', 'source-copy-view'), select = el('select');
    select.setAttribute('aria-label', 'Saved page view');
    const frames = new Map();
    const formFrames = new Map();
    const revisions = new Map();
    for (const step of transitions) {
      if (step?.status === 'conditional_reinspection' && count(step.next_view) > 0) {
        revisions.set(step.next_view, revisions.size + 1);
      }
    }
    for (const [index, view] of captures.entries()) {
      if (!supportedView(view)) continue;
      const scope = count(view.scope_view) || index + 1;
      if (view.kind === 'frame' && !frames.has(scope)) frames.set(scope, frames.size + 1);
      const fieldCount = count(view.field_count);
      if (view.kind === 'frame' && !formFrames.has(scope) && fieldCount > 0 && !view.review_observation) {
        formFrames.set(scope, index);
      }
      const origin = typeof view.origin === 'string' ? view.origin.slice(0, 256) : '';
      const captionSource = origin && view.label && origin !== view.label ? `${view.label} · ${origin}` : view.label || origin || 'Embedded page';
      const heading = view.kind === 'page' ? 'Page' : `Frame ${frames.get(scope)} · ${captionSource}`;
      const stage = count(view.section);
      const caption = stage > 1 ? `${heading} · Section ${stage}` : heading;
      const title = view.review_observation === true ? `${caption} · Review` : caption;
      const revision = revisions.get(index + 1);
      const option = el('option', revision ? `${title} · Update ${revision}`
        : view.after_dialog === true ? `${title} · Updated` : title);
      option.value = String(index);
      select.append(option);
    }
    label.append(select);
    const details = el('div'), imageActions = el('div'), imageArea = el('div');
    const show = el('button', 'View image', 'button-secondary');
    show.type = 'button';
    const unsupported = preview.replay?.unsupported_targets;
    const hasUnsupported = unsupported && typeof unsupported === 'object' && Object.values(unsupported).some(value => count(value) > 0);
    const missing = count(preview.uninspected_frames);
    if (missing > 0) {
      section.append(el('p', missing === 1 ? 'One embedded page could not be inspected.'
        : `${missing} embedded pages could not be inspected.`, 'review-label'));
    }
    const partial = preview.truncated || (!missing && preview.uninspected_frames) || preview.replay?.blocked || hasUnsupported;
    if (partial) {
      section.append(el('p', 'Some frames or resources were unavailable in this copy.', 'review-label'));
    }
    for (const notice of (Array.isArray(preview.notices) ? preview.notices.slice(0, 5) : [])) {
      if (typeof notice === 'string') section.append(el('p', notice, 'footnote'));
    }
    section.append(label, details, imageActions, imageArea);
    let revision = 0;
    let displayedImage = imageArea;
    let currentScreenshot;
    /** Match the numbered PNG and digest format used by the saved screenshot route. */
    function savedImageReference(view) {
      if (typeof view?.image !== 'string' || typeof view.sha256 !== 'string') return false;
      const number = Number(view.image.slice(0, -4));
      return /^(?:\d{4}|[1-9]\d{4,9})\.png$/.test(view.image) && number > 0 && number <= 0xffffffff
        && /^[0-9a-f]{64}$/.test(view.sha256);
    }
    /** Pair an invalidated answer with the last observed field, never an inferred answer. */
    function stoppedFieldImage(original) {
      if (options.recordComplete === false || missing || partial || missingEntry
          || preparationArchiveIssue(preview) || reviewInputIssues(preview, options).length
          || modelRefusal || memoryStopped || affected.stoppedView !== captures.length) return null;
      const last = rehearsal.fields.at(-1), observation = last?.failure_observation;
      const view = captures.at(-1), control = last?.control;
      if (last?.view !== affected.stoppedView || last.status !== 'entry_unverified'
          || last.native_verified !== false || last.sensitive || !savedImageReference(last)
          || last.image === original.image || observation?.status !== 'observed'
          || observation.scope !== 'current_same_document_and_schema' || observation.entry_verified !== false
          || control?.logical?.schema !== 1 || !control.logical.selector
          || !control.logical.document_url || !Array.isArray(control.logical.scopes)
          || !Array.isArray(control.sections) || !control.origin || !control.selector || control.logical_error
          || !Array.isArray(view.fields)
          || view.field_count !== view.fields.length) return null;
      // These records all come from the same serializer. Drop the shortcut on
      // any identity discrepancy. Never print the unverified value as text.
      const key = JSON.stringify(control);
      if (key !== JSON.stringify(observation.control)) return null;
      const matches = view.fields.filter(item => JSON.stringify(item?.control) === key);
      if (matches.length !== 1 || matches[0].sensitive || !['text','select'].includes(matches[0].kind)
          || (typeof observation.native_value !== 'string'
            && !(matches[0].kind === 'select' && observation.native_value === null))
          || matches[0].label_truncated !== false || typeof last.label !== 'string'
          || !last.label || last.label !== matches[0].label) return null;
      return {image:last.image, sha256:last.sha256, label:handoffLabel(last)};
    }
    /** Walk only connected sections of this same page or frame to its last field checks. */
    function previousChecks() {
      if (!lastStop || options.recordComplete === false || missing > 0 || partial) return -1;
      const to = count(lastStop.view), wall = captures[to - 1];
      if (!supportedView(wall) || wall.review_observation || !count(wall.scope_view)
          || captures[wall.scope_view - 1]?.kind !== wall.kind
          || rehearsal?.halted !== true || lastStop !== transitions.at(-1)
          || !['page_needs_review','required_fields_unverified'].includes(lastStop.reason)
          || (rehearsal.visual_gate?.required && rehearsal.visual_gate.available !== true)
          || preview.model_admission?.mode === 'unavailable' || !Array.isArray(rehearsal.fields)
          || preparationArchiveIssue(preview) || reviewInputIssues(preview, options).length) return -1;
      // A read-only list or a dropdown inspection can advance without a new field check.
      const from = rehearsal.fields.findLast(item => count(item?.view) && item.view < to)?.view;
      if (!from || from < wall.scope_view) return -1;
      for (let view = to - 1, i = transitions.length - 2; view >= from; --view, --i) {
        const step = transitions[i], prior = captures[view - 1], next = captures[view];
        if (step?.view !== view || prior?.kind !== wall.kind || prior.scope_view !== wall.scope_view
            || prior.review_observation || prior.independent_entry?.blocked !== false || !count(prior.section)
            || !(step.status === 'advanced' && step.to === view + 1 && prior.section + 1 === next.section
              || step.status === 'conditional_reinspection' && step.next_view === view + 1
                && prior.section === next.section)) return -1;
      }
      const checks = rehearsal.fields.filter(item => item?.view === from);
      return checks.every(item => item.status === 'visually_matched' && item.native_verified === true
        && !item.sensitive && !item.attachment && ['text','number','month','select','radio'].includes(item.kind)
        && savedImageReference(item)) ? from - 1 : -1;
    }
    /** Offer the saved combined image only for a grouped post-entry read. */
    function appendRecheckedField(field) {
      const check = field.transcription?.coverage_recheck;
      if (check?.image_layout !== 'matched_text_pixels_1x' || check.scope !== 'same_native_field_detail'
          || check.attempts !== 2) return;
      const focused = field.focused_image;
      if (typeof focused?.image !== 'string' || typeof focused.sha256 !== 'string'
          || [field.image, field.detail_image].includes(focused.image)
          || [field.sha256, field.detail_sha256].includes(focused.sha256)) {
        details.append(el('p', 'The rechecked field image is unavailable.', 'review-label'));
        return;
      }
      const row = el('div', '', 'source-copy-actions'), output = el('div');
      const button = el('button', 'View rechecked field', 'button-secondary');
      button.type = 'button';
      const image = {image:focused.image, sha256:focused.sha256, label:handoffLabel(field)};
      button.addEventListener('click', () => showImage(image, button, output));
      row.append(button);
      if (imagesIntact) row.append(el('span', 'The section, label and value came from one screenshot.', 'footnote'));
      details.append(row, output);
    }
    /**
     * Appends the referenced detail-image control and independent image-check status when present.
     * @param {object} evidence Saved detail image and visual comparison evidence.
     * @returns {void}
     */
    function appendDetailEvidence(evidence) {
      if (typeof evidence.detail_image === 'string') {
        const detail = el('button', 'View detail image', 'button-secondary');
        detail.type = 'button';
        detail.addEventListener('click', () => showImage({image:evidence.detail_image,sha256:evidence.detail_sha256}, detail));
        details.append(detail);
      }
      const recheck = evidence.transcription?.coverage_recheck;
      if (['same_immutable_image','same_native_target_detail','same_native_field_detail'].includes(recheck?.scope) && recheck.attempts === 2) {
        const accepted = imagesIntact && evidence.status === 'visually_matched' && recheck.status === 'complete' && recheck.overlap_conflict === false;
        details.append(el('p', accepted ? 'A second image check was used.' : 'The image checks need review.', 'footnote'));
      }
    }
    /**
     * Creates a button navigating to a particular retained view in the current preview.
     * @param {string} label Visible button text.
     * @param {number} index Index in the retained view list.
     * @returns {HTMLButtonElement} Button selecting and describing that view.
     */
    function savedViewButton(label, index) {
      const button = el('button', label, 'button-secondary');
      button.type = 'button';
      button.addEventListener('click', () => {
        select.value = String(index);
        describeSelection();
        select.focus();
      });
      return button;
    }
    /**
     * Re-renders the currently selected saved view and invalidates earlier image requests.
     * @returns {void} Unsupported view records do not render evidence details.
     */
    function describeSelection() {
      ++revision;
      currentScreenshot?.setAttribute('aria-current', 'false');
      currentScreenshot = null;
      const selectedView = Number(select.value);
      const view = captures[selectedView];
      const needs = selectedView === required?.index ? required.labels : null;
      displayedImage.replaceChildren();
      displayedImage = imageArea;
      imageActions.className = '';
      imageActions.replaceChildren(show);
      show.disabled = false;
      details.replaceChildren();
      if (!supportedView(view)) return;
      const reviewOnly = view.review_observation === true;
      const summary = reviewOnly && view.final_summary?.scope === 'offline_saved_summary' ? view.final_summary : null;
      const page = summary?.document_image;
      const fullPage = view.kind === 'page' && page?.scope === 'scrolling_root'
        && [page.width,page.height].every(size => Number.isSafeInteger(size) && size > 0)
        && imagesIntact && savedImageReference(view) && !summary.overview_image;
      show.textContent = fullPage ? 'View full page' : summary ? 'View overview image' : 'View image';
      const verifiedSummary = Number(select.value) === verifiedReview;
      const summaryLabel = verifiedSummary ? 'Summary answers verified' : 'Summary needs review';
      if (stopNotice) {
        stopNotice.hidden = Boolean(needs || (missingEntry && !summary));
        stopNotice.textContent = memoryStopped ? stopMessage : summary ? summaryLabel
          : reviewOnly ? 'Autofill stopped here. Check this part of the form before continuing.' : stopMessage;
        stopNotice.className = verifiedSummary ? 'footnote' : 'review-label';
      }
      if (affected?.field.view === selectedView + 1) appendRecheckedField(affected.field);
      if (view.origin) details.append(el('p', view.origin, 'footnote'));
      const previous = previousChecks();
      const returnView = selectedView === previous ? lastStop.view - 1 : required?.index ?? blockedView;
      const original = affected?.stoppedView && selectedView === affected.field.view - 1
        && imagesIntact && savedImageReference(affected.field) ? affected.field : null;
      if (missingEntry && selectedView !== missingEntry.view - 1) {
        details.append(savedViewButton('Back to field', missingEntry.view - 1));
      } else if (affected?.stoppedView && selectedView !== affected.field.view - 1) {
        details.append(savedViewButton('Back to field', affected.field.view - 1));
      } else if (affected?.stoppedView && (original || selectedView !== affected.stoppedView - 1)) {
        const row = el('div', '', 'source-copy-actions'), output = el('div', '', 'source-copy-comparison');
        output.setAttribute('aria-live', 'polite');
        if (original) {
          const button = el('button', 'Original screenshot', 'button-secondary');
          button.type = 'button';
          const image = {image:original.image, sha256:original.sha256, label:affected.label};
          button.addEventListener('click', () => showImage(image, button, output, 'Original answer'));
          row.append(button);
          const stopped = stoppedFieldImage(original);
          if (stopped) {
            row.classList.add('source-copy-switch');
            row.setAttribute('role','group');
            row.setAttribute('aria-label','Compare saved screenshots');
            const after = el('button', 'Last screenshot', 'button-secondary');
            after.type = 'button';
            after.addEventListener('click', () => showImage(stopped, after, output, 'When autofill stopped'));
            row.append(after);
          }
        }
        if (selectedView !== affected.stoppedView - 1) {
          row.append(savedViewButton('Where autofill stopped', affected.stoppedView - 1));
        }
        details.append(row, output);
      } else if (previous >= 0 && selectedView === lastStop.view - 1) {
        details.append(savedViewButton('Review previous field checks', previous));
      } else if (supportedView(captures[returnView]) && selectedView !== returnView) {
        details.append(savedViewButton('Where autofill stopped', returnView));
      } else if (view.kind === 'page' && !reviewOnly && count(view.field_count) === 0
          && !view.fields?.length && verifiedReview < 0 && !stopNotice && formFrames.size) {
        if (formFrames.size === 1) {
          details.append(savedViewButton('View embedded form', formFrames.values().next().value));
        } else {
          details.append(el('p', `Fields were found on ${formFrames.size} embedded pages. Choose a page from the view list.`, 'footnote'));
        }
      }
      if (summary) {
        const expected = count(summary.expected_count);
        const matched = count(summary.matched_count);
        if (!stopNotice) details.append(el('p', summaryLabel, verifiedSummary ? 'footnote' : 'review-label'));
        if (imagesIntact && expected !== null && matched !== null
            && (verifiedSummary || matched < expected)) {
          const progress = expected === 1
            ? matched === 1 ? 'The answer matches the saved summary.' : 'We couldn’t verify the answer in the saved summary.'
            : `${matched} of ${expected} prepared answers verified in the saved summary.`;
          details.append(el('p', progress, 'footnote'));
        }
        const checkedFiles = count(summary.attachment_matched_count);
        if (imagesIntact && checkedFiles > 0 && matched !== null && checkedFiles <= matched) {
          details.append(el('p', `${checkedFiles} ${checkedFiles === 1 ? 'attachment matches its' : 'attachments match their'} prepared PDF${checkedFiles === 1 ? '' : 's'}.`, 'footnote'));
        }
        if (typeof summary.reason === 'string') {
          let reason = summary.reason.slice(0, 500);
          if (reason === 'The image did not establish a final application review screen') {
            reason = 'We couldn’t confirm this was the final step. Check the page for more instructions.';
          } else if (reason === 'The summary and the prepared answers cover different fields') {
            reason = imagesIntact && (count(summary.extra_native_count) || count(summary.extra_visual_count))
              ? extraFieldNotice(summary) : 'Check which fields differ from the prepared answers.';
          }
          details.append(el('p', reason, 'footnote'));
        }
        if (!verifiedSummary && Array.isArray(summary.comparisons)) {
          const reasons = {
            prepared_label_ambiguous: 'Repeated prepared label',
            missing_from_summary: 'Missing from the summary',
            native_label_ambiguous: 'This field appears more than once in the saved summary. Check each answer.',
            native_value_differs: 'Summary value differs',
            outside_review_image: 'Outside the saved image',
            missing_from_image_read: 'Unreadable in the saved image',
            visual_label_ambiguous: 'More than one match in the screenshot. Check this answer.',
            visual_value_differs: 'Visible value differs',
            attachment_content_unverified: 'Attachment contents need review',
          };
          const fileReasons = {
            not_retained: 'Original file selection was lost',
            different: 'Current file differs from the prepared PDF',
            source_mismatch: 'File record differs from the prepared PDF',
          };
          const affected = summary.comparisons.filter(item => item?.key && typeof item.key.label === 'string' && reasons[item.status]);
          if (affected.length) {
            const list = el('ul');
            for (const item of affected.slice(0, 40)) {
              const reason = item.status === 'attachment_content_unverified'
                ? fileReasons[item.attachment?.status] || reasons[item.status] : reasons[item.status];
              list.append(el('li', `${scopedLabel(item.key)} · ${reason}`));
            }
            details.append(list);
            if (affected.length > 40) details.append(el('p', 'More summary checks are saved in the application record.', 'footnote'));
          }
        }
        const extra = Array.isArray(summary.detail_reads) ? summary.detail_reads.filter(detail =>
          typeof detail?.key?.label === 'string' && Array.isArray(detail.images) && detail.images.length) : [];
        if (extra.length) {
          const images = el('details', '', 'source-copy-result');
          images.append(el('summary', 'Summary detail images'));
          for (const detail of extra) {
            const label = scopedLabel(detail.key);
            images.append(el('p', label, 'footnote'));
            const actions = el('div', '', 'source-copy-actions');
            let heading = 0;
            for (const image of detail.images) {
              if (!['heading', 'answer'].includes(image?.part)) continue;
              const part = image.part === 'heading' ? `Heading ${++heading}` : 'Answer';
              const button = el('button', `View ${part.toLowerCase()} image`, 'button-secondary');
              button.type = 'button';
              button.addEventListener('click', () => showImage({ ...image, label: `${label} · ${part}` }, button));
              actions.append(button);
            }
            images.append(actions);
          }
          details.append(images);
        }
        const compact = summary.reading_image !== undefined;
        const copy = compact ? summary.reading_image : summary.overview_image;
        if (copy !== undefined) {
          const validLayout = compact
            ? fullPage && summary.document_phase?.phase === 'final_review' && copy?.layout === 'white_gap_v1'
            : !page && copy?.layout === 'white_margin_2x';
          if (imagesIntact && validLayout && savedImageReference(view) && savedImageReference(copy)
              && copy.source_sha256 === view.sha256 && copy.image !== view.image) {
            const button = el('button', compact ? 'View compact copy' : 'View enlarged overview', 'button-secondary');
            button.type = 'button';
            const image = {image:copy.image, sha256:copy.sha256, label:compact ? 'compact copy' : 'enlarged overview'};
            button.addEventListener('click', () => showImage(image, button));
            imageActions.className = 'source-copy-actions source-copy-switch';
            imageActions.append(button);
          } else {
            details.append(el('p', compact ? 'The compact copy could not be verified.'
              : 'The enlarged overview could not be verified.', 'review-label'));
          }
        }
      }
      if (needs && !(options.requiredInStatus && needs.size === 1)) {
        const notice = el('div', '', 'review-label');
        notice.append(el('strong', needs.size === 1 ? 'Check this required field' : 'Check these required fields'));
        const list = el('ul');
        for (const label of needs) list.append(el('li', label));
        notice.append(list);
        details.append(notice);
      }
      const fields = Array.isArray(view.fields) ? view.fields.filter(field => field && typeof field.label === 'string'
        && !needs?.has(field.label)).slice(0, 40) : [];
      const total = count(view.field_count);
      const displayed = fields.length + (needs?.size || 0);
      if (total > displayed) details.append(el('p', `Showing ${displayed} of ${total} fields.`, 'footnote'));
      else if (!displayed && !reviewOnly && !emptyPage) details.append(el('p', 'No form fields were detected in this view.', 'footnote'));
      if (fields.length) {
        const list = el('ul');
        for (const field of fields) list.append(el('li', `${field.label || 'Unlabelled field'}${field.label_truncated === true ? '…' : ''}${field.required ? ' · Required' : ''}`));
        details.append(list);
        if (fields.some(field => field.label_truncated === true)) details.append(el('p', 'Some field labels are shortened. Review the saved image for the full question.', 'footnote'));
      }
      const walls = Array.isArray(view.walls)
        ? [...new Set(view.walls.slice(0, 8).filter(wall => typeof wall === 'string').map(reviewNote))] : [];
      const omitted = count(view.omitted_walls);
      const showReviewNotes = selectedView === blockedView;
      if (walls.length || omitted) {
        const notes = el('details', '', 'source-copy-result');
        notes.open = showReviewNotes;
        notes.append(el('summary', 'What needs checking'));
        const list = el('ul');
        for (const wall of walls) list.append(el('li', wall.slice(0, 500)));
        notes.append(list);
        if (omitted) notes.append(el('p', `${omitted} additional review ${omitted === 1 ? 'note is' : 'notes are'} recorded for this view.`, 'footnote'));
        details.append(notes);
      }
      if (view.independent_entry?.blocked === true) {
        details.append(el('p', 'Entry stopped before filling fields in this view.', 'review-label'));
        for (const barrier of (Array.isArray(view.independent_entry.barriers) ? view.independent_entry.barriers.slice(0, 8) : [])) {
          if (typeof barrier === 'string') details.append(el('p', barrier.slice(0, 500), 'footnote'));
        }
      } else if (view.independent_entry?.blocked === false && (count(view.wall_count) || 0) > 0) {
        details.append(el('p', 'Other answers can still be checked, but this section needs your review.', 'footnote'));
      }
      if (rehearsal) {
        const viewNumber = selectedView + 1;
        const dialogs = Array.isArray(rehearsal.dialogs) ? rehearsal.dialogs.filter(action=>action?.view===viewNumber) : [];
        const dialogReasons = {form_changed:'The form changed during dialog review.',interaction_unverified:'The dialog interaction could not be verified.',dialog_changed:'The dialog changed during review.',replay_gap:'The saved page requested an unrecorded response.',document_changed:'The page changed during review.',dialog_remains:'A dialog still needs review.',field_changed:'Page values changed during the dialog check.'};
        for(const action of dialogs){
          const closed = ['fictional_saved_copy_only','offline_saved_copy_only'].includes(action.scope) && action.status==='closed_in_saved_copy' && action.native_closed===true && action.closure_reverified===true
            && action.post_visual?.inspection==='complete' && Array.isArray(action.post_visual.blocking_dialogs) && action.post_visual.blocking_dialogs.length===0;
          details.append(el('p',closed?'Dialog closed in saved copy.':'Dialog needs review.',closed?'footnote':'review-label'));
          if(typeof action.proposal?.reason==='string')details.append(el('p',`Suggested action: ${action.proposal.reason.slice(0,500)}`,'footnote'));
          if(typeof action.reason==='string')details.append(el('p',dialogReasons[action.reason]||action.reason.slice(0,500),'footnote'));
          if(action.followup_capture==='unavailable')details.append(el('p','The updated form could not be saved. Further entry stopped.','review-label'));
          if(action.image){const button=el('button','View dialog image','button-secondary');button.type='button';button.addEventListener('click',()=>showImage(action,button));details.append(button);}
          const next=count(action.to);
          if(closed && action.followup_capture==='saved' && next!==null && next>viewNumber && supportedView(captures[next-1])){
            const button=el('button','View updated form','button-secondary');button.type='button';button.addEventListener('click',()=>{select.value=String(next-1);describeSelection();});details.append(button);
          }
        }
        const checks = Array.isArray(rehearsal.fields) ? rehearsal.fields.filter(field => field?.view === viewNumber) : [];
        const factPlan = rehearsal.candidate_source?.contacts_selected !== false && Array.isArray(rehearsal.fact_plans)
          ? rehearsal.fact_plans.find(plan => plan?.view === viewNumber) : null;
        if (factPlan?.status === 'needs_review') {
          details.append(el('p', 'Check your contact details. Autofill couldn’t match them to the form.', 'review-label'));
          if (typeof factPlan.reason === 'string') details.append(el('p', factPlan.reason.slice(0, 500), 'footnote'));
        } else if (factPlan?.status === 'proposed') {
          const proposed = count(factPlan.proposed_fields);
          if (proposed > 0 && !checks.length) details.append(el('p', `${proposed} suggested answer${proposed === 1 ? '' : 's'} from your contact details.`, 'footnote'));
          const repeated = coveredPlanNotes(view, needs, checks);
          const warnings = Array.isArray(factPlan.warnings) ? [...new Set(factPlan.warnings
            .filter(item => typeof item === 'string' && !repeated.has(item))
            .map(reviewNote).filter(item => !showReviewNotes || !walls.includes(item)))] : [];
          for (const warning of warnings.slice(0, 3)) details.append(el('p', warning.slice(0, 500), 'footnote'));
          if (warnings.length > 3 || count(factPlan.omitted_warnings) > 0) details.append(el('p', 'More matching notes are saved in this record.', 'footnote'));
        }
        for(const plan of (Array.isArray(rehearsal.history_plans)?rehearsal.history_plans:[]).filter(plan=>plan?.view===viewNumber)) {
          if(plan.status==='proposed'){
            const total=Array.isArray(plan.plan?.proposals)?plan.plan.proposals.length:0;
            if (total) details.append(el('p',`${total} career history suggestion${total===1?'':'s'} prepared.`,'footnote'));
            if(plan.archive?.file)details.append(el('p','History questions and answers are saved in this application record.','footnote'));
          }else details.append(el('p','Career history matching needs review.','review-label'));
          if(plan.archive_error)details.append(el('p','Autofill stopped because the work and education answers couldn’t be saved.','review-label'));
          if(plan.omitted_eligible_fields>0||Array.isArray(plan.entry_deferred)&&plan.entry_deferred.length)details.append(el('p','Check the remaining work and education questions.','review-label'));
        }
        const qualificationPlans = (Array.isArray(rehearsal.qualification_plans) ? rehearsal.qualification_plans : [])
          .filter(plan => plan?.view === viewNumber);
        const preparedAnswers = qualificationPlans.reduce((total, plan) => total +
          (plan.status === 'proposed' && Array.isArray(plan.plan?.proposals) ? plan.plan.proposals.length : 0), 0);
        if (preparedAnswers > 0) {
          details.append(el('p', `${preparedAnswers} answer${preparedAnswers === 1 ? '' : 's'} prepared from reviewed qualifications.`, 'footnote'));
        }
        if (qualificationPlans.some(plan => plan.status !== 'proposed' || plan.omitted_eligible_fields > 0 ||
          (Array.isArray(plan.plan?.manual_review) && plan.plan.manual_review.length > 0))) {
          details.append(el('p', 'Some qualification questions need review. See the saved answer plans.', 'review-label'));
        }
        if (qualificationPlans.some(plan => plan.archive_error)) {
          details.append(el('p', 'Qualification evidence could not be saved. Further entry stopped.', 'review-label'));
        }
        if(rehearsal.history_error)details.append(el('p','The saved career history could not be verified.','review-label'));
        const documentPlan = Array.isArray(rehearsal.attachment_plans) ? rehearsal.attachment_plans.find(plan => plan?.view === viewNumber) : null;
        if (documentPlan?.status === 'needs_review') {
          details.append(el('p', 'Check which document to attach. No file was selected automatically.', 'review-label'));
        } else if (documentPlan?.status === 'proposed' && Array.isArray(documentPlan.decisions)) {
          const unresolved = documentPlan.decisions.slice(0, 16).filter(decision => decision?.document_id === null).length;
          if (unresolved) details.append(el('p', `${unresolved} upload control${unresolved === 1 ? ' needs' : 's need'} a document choice.`, 'review-label'));
        }
        if (!checks.length && !needs && !reviewOnly && !emptyPage && view.independent_entry?.blocked !== true) details.append(el('p', 'No fields were tested in this view.', 'footnote'));
        for (const check of checks) {
          const stateLabel = check.kind === 'file' ? 'Attachment' : ['select', 'radio'].includes(check.kind) ? 'Selection' : 'Text';
          const states = {
            visually_matched: imagesIntact ? `${stateLabel} and image match` : 'Image evidence needs review',
            visual_difference: check.kind === 'file' ? 'Selected file needs visual review' : 'The screenshot and the saved answer don’t match',
            visual_unobserved: check.kind === 'file' ? 'Selected file needs visual review' : 'Check the label and value in the image',
            visual_review_failed: `${stateLabel} verified in form · image review failed`,
            visual_unavailable: `${stateLabel} verified in form · visual review unavailable`,
            changed_after_entry: 'Check this answer again. It may have changed.',
            readback_unavailable: 'Field needs manual review',
            before_entry_review_required: 'Autofill stopped before entering an answer here',
            entry_unverified: 'Entry could not be verified',
          };
          const row = el('div', '', 'source-copy-actions');
          if (check === missingEntry) {
            row.append(el('strong', handoffLabel(check)));
          } else if (check === affected?.field) {
            const native = check.status === 'visual_unobserved' ? `${stateLabel} verified in form · ` : '';
            stopNotice.textContent = `${affected.label} · ${native}${states[check.status]}`;
            if (check !== original) row.append(el('span', affected.label, 'footnote'));
          } else {
            row.append(el('span', `${check.label || 'Field'} · ${states[check.status] || 'Needs review'}`, 'footnote'));
          }
          if(typeof check.candidate_history?.proposal?.entry_label==='string')row.append(el('span',`Saved history · ${check.candidate_history.proposal.entry_label.slice(0,200)}`,'footnote'));
          if(check.candidate_facts?.proposal?.sources?.length)row.append(el('span',`${check.candidate_facts.proposal.sources.length} reviewed qualification source${check.candidate_facts.proposal.sources.length===1?'':'s'}`,'footnote'));
          if (check.kind === 'file' && /^[a-zA-Z0-9][a-zA-Z0-9_.-]{0,95}\.pdf$/.test(check.attachment?.name || '')) {
            row.append(el('span', check.attachment.name, 'footnote'));
          }
          if (check.image && check !== original) {
            const button = el('button', 'View field image', 'button-secondary');
            button.type = 'button';
            button.addEventListener('click', () => showImage(check, button));
            row.append(button);
          }
          if (row.children.length) details.append(row);
          appendDetailEvidence(check);
          if (check !== affected?.field) appendRecheckedField(check);
          if (imagesIntact && check.status === 'visually_matched' && check.native_verified === true && check.value_comparison === 'international_telephone_presentation') {
            details.append(el('p', 'The form formats this number differently; the digits match.', 'footnote'));
          }
          if (typeof check.review_reason === 'string' && check.review_reason) details.append(el('p', check.review_reason.slice(0, 500), 'footnote'));
          const activity = check.replay_activity;
          if (activity?.status === 'unavailable') {
            details.append(el('p', 'Request activity was unavailable for this check.', 'footnote'));
          } else if (activity?.status === 'observed' && activity.scope === 'entry_and_review_interval') {
            const blocked = count(activity.delta?.blocked);
            if (blocked) details.append(el('p', `During this check, the saved page blocked ${blocked} request${blocked === 1 ? '' : 's'}. The website response remains unverified.`, 'review-label'));
          }
        }
        const targets = Array.isArray(rehearsal.visual_gate?.targets) ? rehearsal.visual_gate.targets.filter(target => target?.view === viewNumber) : [];
        for (const target of targets) {
          const phase = target.phase === 'before_section' ? 'Before section change' : 'Before entry';
          const state = imagesIntact && target.status === 'visually_matched'
            ? 'Target and image match' : 'Visual inspection needs review';
          const row = el('div', '', 'source-copy-actions');
          row.append(el('span', `${phase} \u00b7 ${target.label || 'Control'} \u00b7 ${state}`, 'footnote'));
          if (target.image) {
            const button = el('button', 'View target image', 'button-secondary');
            button.type = 'button';
            button.addEventListener('click', () => showImage(target, button));
            row.append(button);
          }
          details.append(row);
          appendDetailEvidence(target);
        }
        const transition = transitions.findLast(item => item?.view === viewNumber);
        if (transition?.status === 'advanced' && typeof transition.control === 'string') {
          const index = (count(transition.to) || 0) - 1;
          const target = captures[index];
          if (supportedView(target) && target.section) {
            if (target.independent_entry?.blocked === true) {
              details.append(savedViewButton('Open manual review', index));
            } else {
              details.append(el('p', `${transition.control} opened section ${target.section} in the saved copy.`, 'footnote'));
            }
          }
        } else if (transition?.status === 'stopped') {
          const reasons = {
            no_forward_control: 'No next step was found in this section.',
            incomplete_controls: 'Some fields or buttons couldn’t be checked.',
            ambiguous_control: 'Several buttons could lead to the next step. Check which one to use.',
            navigation_needs_review: 'Check which section the next step belongs to before continuing.',
            unsupported_control: 'Autofill couldn’t open the next step safely on the saved copy.',
            required_fields_unverified: 'Required fields need review before continuing.',
            dropdown_options_unverified: 'Check the choices in the saved list.',
            dropdown_answer_unverified: 'Check which option to choose in the open list.',
            limit_reached: 'The rehearsal reached its section or field limit.',
            time_budget_reached: 'The rehearsal used its available session time.',
            control_changed: 'The forward control changed during inspection.',
            document_changed: 'The saved document changed during navigation.',
            page_needs_review: 'This section needs review before continuing.',
            related_page_needs_review: 'The saved form opened a separate page. Review the application before continuing.',
            worker_needs_review: 'The saved form’s background activity could not be verified. Review the application before continuing.',
            transport_needs_review: 'Connection activity on the saved form needs review before continuing.',
            field_changed: 'An earlier answer may have changed. Check it before continuing.',
            replay_gap: 'The saved copy is missing information needed for the next step.',
            no_new_section: 'No new fields appeared after continuing.',
            no_editable_fields: 'There’s nothing to fill in on the next page. Check what it asks you to do.',
            repeated_item_route: 'This item has already appeared. Check for duplicate entries.',
            section_capture_failed: 'The next section image could not be saved.',
          };
          const reviewIndex = count(transition.review_view) - 1;
          const observed = captures[reviewIndex];
          const reachedReview = verifiedReview >= 0 && reviewIndex === verifiedReview;
          const savedSummary = missingEntry && observed?.final_review === true
            && observed.review_observation === true && observed.observed_after_view === viewNumber;
          if (!needs && !emptyPage && !savedSummary) details.append(el('p', reachedReview ? 'The answers match the final review on the saved form.'
            : reasons[transition.reason] || 'The next section needs review.',
            reachedReview || (transition.reason === 'no_forward_control' && transition !== lastStop) ? 'footnote' : 'review-label'));
          if (!needs && !reachedReview && transition.reason === 'required_fields_unverified'
              && Array.isArray(transition.unverified_required_fields)) {
            const labels = transition.unverified_required_fields.filter(label => typeof label === 'string' && label.length);
            if (labels.length) {
              const list = el('ul');
              for (const label of labels) list.append(el('li', label.slice(0, 160)));
              details.append(list);
            }
          }
          if (typeof transition.capture_reason === 'string') details.append(el('p', transition.capture_reason, 'footnote'));
          if (supportedView(observed) && observed.review_observation === true && observed.observed_after_view === viewNumber) {
            if (savedSummary) {
              imageActions.className = 'source-copy-actions';
              imageActions.append(savedViewButton('View saved summary', reviewIndex));
            } else {
              details.append(savedViewButton(reachedReview ? 'Open final review' : 'Review saved page', reviewIndex));
            }
          }
        }
      }
    }
    select.addEventListener('change', describeSelection);
    show.addEventListener('click', () => showImage(captures[Number(select.value)], show));
    /**
     * Reads the exact saved screenshot reference and displays it only if its name and digest still match.
     * @param {object} view Saved screenshot name, digest and optional label.
     * @param {HTMLButtonElement} button Control initiating the image read.
     * @param {HTMLElement} output Image region next to the relevant evidence.
     * @param {string} caption Optional context for a pair of saved images.
     * @returns {Promise<void>} Settles after current image display or review error; stale replies are ignored.
     */
    async function showImage(view, button, output = imageArea, caption = '') {
      const requested = ++revision;
      currentScreenshot?.setAttribute('aria-current', 'false');
      currentScreenshot = null;
      button.disabled = true;
      if (displayedImage !== output) displayedImage.replaceChildren();
      displayedImage = output;
      output.replaceChildren(el('p', 'Loading saved image…', 'footnote'));
      try {
        if (!savedImageReference(view)) throw new Error('The saved image reference is invalid.');
        const image = await options.api('/api/attempts/screenshot', { id: options.jobId, attempt_id: options.attemptId, name: view.image });
        if (requested !== revision) return;
        if (image.name !== view.image || image.sha256 !== view.sha256 || typeof image.image_base64 !== 'string' || image.image_base64.length > 8388612) throw new Error('The saved image differs from its record.');
        const img = el('img', '', 'attempt-screenshot inspectable-image');
        img.alt = `Saved view of ${view.label || 'page'}`;
        img.tabIndex = 0;
        img.addEventListener('error', () => {
          if (requested !== revision) return;
          currentScreenshot?.setAttribute('aria-current', 'false');
          currentScreenshot = null;
          output.replaceChildren(el('p', 'The image could not be displayed.', 'review-label'));
        });
        img.src = `data:image/png;base64,${image.image_base64}`;
        currentScreenshot = button;
        button.setAttribute('aria-current', 'true');
        if (caption) {
          output.replaceChildren(el('p', `${caption} · ${view.label}`, 'footnote'), img);
        } else output.replaceChildren(img);
      } catch (error) {
        if (requested === revision) output.replaceChildren(el('p', error.message, 'review-label'));
      } finally {
        button.disabled = false;
      }
    }
    // A parent page can finish before its child asks for an answer. Only
    // select the terminal stop, never an earlier scope's navigation gap.
    let initialView = firstView;
    if (verifiedReview >= 0) initialView = verifiedReview;
    else if (missingEntry) initialView = missingEntry.view - 1;
    else if (affected) initialView = affected.field.view - 1;
    else if (lastStop && lastStop === transitions.at(-1) && Number.isSafeInteger(lastStop.view)) {
      const source = captures[lastStop.view - 1];
      const review = captures[lastStop.view];
      if (supportedView(source)) {
        if (['required_fields_unverified', 'no_forward_control', 'ambiguous_control', 'incomplete_controls',
          'navigation_needs_review', 'control_changed', 'field_changed', 'unsupported_control'].includes(lastStop.reason)) {
          initialView = lastStop.view - 1;
        } else if (lastStop.reason === 'no_editable_fields' && lastStop.review_view === lastStop.view + 1
            && supportedView(review) && review.review_observation === true
            && review.final_summary?.scope === 'offline_saved_summary' && review.observed_after_view === lastStop.view
            && Number.isSafeInteger(source.scope_view) && source.scope_view > 0
            && source.scope_view <= lastStop.view && review.scope_view === source.scope_view) {
          initialView = lastStop.view;
        }
      }
    }
    select.value = String(initialView);
    describeSelection();
    return section;
  }
  /**
   * Builds the saved PDF picker for an offline rehearsal.
   * @param {string} jobId Saved role that owns the linked visual reviews.
   * @param {object} dependencies Element factory, current library reader and workspace API.
   * @returns {{panel: HTMLElement, selection: function(): object[]}} Picker and validated selections in row order.
   */
  function documentPicker(jobId, { element: el, documents: getDocuments, api }) {
    const panel=el('details','','source-document-picker'), summary=el('summary','PDFs to attach'),
      searchLabel=el('label','Find a saved PDF'), search=el('input'), list=el('div','','source-document-list'),
      add=el('button','Add PDF','button-secondary'), notice=el('p','','footnote');
    const pages = el('nav', '', 'multi-paging'), previous = el('button', 'Previous PDFs'),
      next = el('button', 'Next PDFs'), pageStatus = el('span');
    pages.setAttribute('aria-label', 'Candidate PDF pages');
    pageStatus.setAttribute('aria-live', 'polite');
    previous.type = next.type = 'button';
    pages.hidden = true;
    pages.append(previous, pageStatus, next);
    search.type='search'; search.placeholder='Search documents'; search.setAttribute('aria-label','Find a saved PDF'); searchLabel.append(search);
    add.type='button'; const rows=[];
    const pageSize = 50;
    let page = 0;
    const catalog=()=>{const values=typeof getDocuments==='function'?getDocuments():[];return Array.isArray(values)?values.filter(doc=>doc&&typeof doc.id==='string'&&typeof doc.name==='string'&&/\.pdf$/i.test(doc.name)):[];};
    /**
     * Refreshes paged PDF choices and keeps an existing selected document pinned when still available.
     * @returns {void} Resets the linked review when its selected PDF disappears.
     */
    function update(){
      const documents=catalog(), query=String(search.value||'').trim().toLocaleLowerCase();
      const byId = new Map(documents.map(doc => [doc.id, doc]));
      const matches = query ? documents.filter(doc => doc.name.toLocaleLowerCase().includes(query)) : documents;
      const pageCount = Math.max(1, Math.ceil(matches.length / pageSize));
      page = Math.min(page, pageCount - 1);
      const visible = matches.slice(page * pageSize, (page + 1) * pageSize);
      pages.hidden = pageCount === 1;
      pageStatus.textContent = `Page ${page + 1} of ${pageCount}`;
      previous.disabled = page === 0;
      next.disabled = page === pageCount - 1;
      notice.textContent = documents.length
        ? `${matches.length} matching ${matches.length === 1 ? 'PDF' : 'PDFs'}.`
        : 'Save or export a PDF in Documents first.';
      for (const row of rows) {
        const selected = row.file.value;
        const pinned = byId.get(selected);
        const options = pinned && !visible.includes(pinned) ? [pinned, ...visible] : visible;
        const empty = el('option', 'Choose a saved PDF');
        empty.value = '';
        row.file.replaceChildren(empty, ...options.map(doc => {
          const option = el('option', doc.name);
          option.value = doc.id;
          return option;
        }));
        row.file.value = pinned?.id || '';
        if (selected && !pinned) row.resetCheck();
      }
      add.disabled=rows.length>=16;summary.textContent=rows.length?`PDFs to attach (${rows.length})`:'PDFs to attach';
    }
    add.addEventListener('click',()=>{
      if(rows.length>=16)return;
      const root=el('div','','source-document-row'), roleLabel=el('label','Purpose'), role=el('select'), fileLabel=el('label','PDF'), file=el('select'),
        purposeLabel=el('label','Supporting document purpose'), purpose=el('input'), remove=el('button','Remove','button-secondary');
      const reviewPanel = el('div', '', 'source-document-review');
      const findReview = el('button', 'Find saved visual check', 'button-secondary');
      const reviewLabel = el('label', 'Saved visual check'), review = el('select');
      const reviewNotice = el('p', '', 'footnote');
      findReview.type = 'button';
      review.setAttribute('aria-label', 'Saved visual check');
      reviewNotice.setAttribute('aria-live', 'polite');
      reviewLabel.append(review);
      reviewPanel.append(findReview, reviewLabel, reviewNotice);
      for(const [value,caption] of [['cv','CV / résumé'],['cover_letter','Cover letter'],['supporting','Supporting document']]){const option=el('option',caption);option.value=value;role.append(option);}
      role.value='cv';role.setAttribute('aria-label','Document purpose');file.setAttribute('aria-label','Selected PDF');
      purpose.type='text';purpose.maxLength=64;purpose.placeholder='For example, professional registration';purposeLabel.hidden=true;
      roleLabel.append(role);fileLabel.append(file);purposeLabel.append(purpose);remove.type='button';root.append(roleLabel,fileLabel,purposeLabel,remove,reviewPanel);
      const row={root,role,file,purpose,purposeLabel,review,resetCheck};rows.push(row);
      let reviewRequest = 0, reviewCoverage = '';
      /**
       * Invalidates pending visual-review reads and clears the current document-review selection.
       * @returns {void}
       */
      function resetCheck() {
        reviewRequest++;
        reviewPanel.hidden = !file.value;
        reviewLabel.hidden = true;
        review.replaceChildren();
        review.value = '';
        reviewCoverage = '';
        reviewNotice.textContent = '';
        findReview.disabled = false;
      }
      resetCheck();
      file.addEventListener('change', resetCheck);
      /**
       * Displays the selected visual-review state and retained coverage notice for this row.
       * @returns {void}
       */
      function describeCheck() {
        const message = review.value ? 'This check will be saved with the PDF.' : 'Choose a check to retain with this PDF.';
        reviewNotice.textContent = message + reviewCoverage;
      }
      review.addEventListener('change', describeCheck);
      findReview.addEventListener('click', async () => {
        const documentId = file.value;
        if (!documentId) return;
        resetCheck();
        const request = reviewRequest;
        const current = () => request === reviewRequest && file.value === documentId && rows.includes(row);
        findReview.disabled = true;
        reviewNotice.textContent = 'Looking for saved checks…';
        try {
          const saved = await api('/api/documents/visual-review-candidates', { job_id: jobId, document_id: documentId });
          if (!current()) return;
          const checks = Array.isArray(saved?.reviews) ? saved.reviews.filter(check =>
            check?.context_current === true && check.status === 'complete' && check.report?.complete === true && /^[a-f0-9]{32}$/i.test(check.attempt_id)
          ) : [];
          const unlinked = el('option', 'Leave check unlinked');
          unlinked.value = '';
          review.append(unlinked);
          for (const check of checks) {
            const date = new Date(check.started_at * 1000).toLocaleString(undefined, {dateStyle:'medium', timeStyle:'short'});
            const option = el('option', `Check from ${date}`);
            option.value = check.attempt_id;
            review.append(option);
          }
          review.value = '';
          reviewLabel.hidden = checks.length === 0;
          reviewCoverage = saved?.truncated || saved?.unreadable ? ' Some saved checks could not be included.' : '';
          if (checks.length) describeCheck();
          else reviewNotice.textContent = 'Run a current visual check in Documents to link it here.' + reviewCoverage;
        } catch (error) {
          if (current()) reviewNotice.textContent = error.message;
        } finally {
          if (current()) findReview.disabled = false;
        }
      });
      role.addEventListener('change',()=>{purposeLabel.hidden=role.value!=='supporting';});
      remove.addEventListener('click', () => {
        const index = rows.indexOf(row);
        rows.splice(index, 1);
        list.replaceChildren(...rows.map(item => item.root));
        update();
        (rows[index]?.file || rows.at(-1)?.file || add).focus();
      });
      list.append(root);
      update();
    });
    search.addEventListener('input', () => { page = 0; update(); });
    previous.addEventListener('click', () => { page--; update(); if (previous.disabled) next.focus(); });
    next.addEventListener('click', () => { page++; update(); if (next.disabled) previous.focus(); });
    panel.addEventListener('toggle', () => { if (panel.open) update(); });
    panel.append(summary, el('p', 'You can include a saved visual check with each PDF.', 'footnote'),
      searchLabel, notice, pages, list, add,
      el('p', 'Up to 16 PDFs, 10 MiB each and 64 MiB in total. The saved form uses the filenames resume.pdf, cover-letter.pdf and supporting-N.pdf.', 'footnote'),
      el('p', 'To fill in your contact details as well, select “Use saved contact details” above.', 'footnote'));
    return {panel,selection(){
      const result=rows.map(row=>({
        document_id:row.file.value,
        role:row.role.value,
        purpose:row.role.value==='supporting'?String(row.purpose.value||'').trim():'',
        ...(row.review.value ? {visual_attempt:row.review.value} : {}),
      }));
      const ids=new Set(), roles=new Set(), documents=new Map(catalog().map(doc=>[doc.id,doc]));let total=0;
      for(const item of result){
        const doc=documents.get(item.document_id);
        if(!doc)throw Error('Choose a saved PDF for every row, or remove the empty row.');
        if(ids.has(item.document_id))throw Error('Choose each PDF only once.');ids.add(item.document_id);
        if(item.role!=='supporting'&&roles.has(item.role))throw Error('Choose only one CV and one cover letter.');roles.add(item.role);
        if(item.role==='supporting'&&(!item.purpose||item.purpose.length>64||/[\u0000-\u001f\u007f]/.test(item.purpose)))throw Error('Describe the supporting document purpose in up to 64 characters.');
        if(!Number.isSafeInteger(doc.size)||doc.size<=0||doc.size>10*1024*1024)throw Error('Each PDF must be no larger than 10 MiB.');total+=doc.size;
      }
      if(total>64*1024*1024)throw Error('Selected PDFs exceed the 64 MiB total limit.');
      return result;
    }};
  }
  /**
   * Builds recorded-preview or offline preparation actions for the selected saved page.
   * @param {string} jobId Saved job ID.
   * @param {string} attemptId Source page attempt ID.
   * @param {object} dependencies Element factory, API, document reader and completion callback; optional preparation mode.
   * @returns {HTMLElement} Controls requiring an explicit action before starting preview/rehearsal.
   */
  function previewAction(jobId, attemptId, dependencies) {
    const root = dependencies.element('div', '', 'source-copy-actions');
    const status = dependencies.element('span', '', 'footnote');
    status.setAttribute('role', 'status');
    const researchLabel = dependencies.element('label', '', 'check-control footnote');
    const researchOption = dependencies.element('input', '', '');
    researchOption.type = 'checkbox';
    researchLabel.append(researchOption, dependencies.element('span', 'Research technical issues online', ''));
    researchLabel.title = 'If a check fails, search the web with anonymous technical details. The saved form stays offline.';
    const historyLabel=dependencies.element('label','','check-control footnote'), historyOption=dependencies.element('input');
    historyOption.type='checkbox';historyLabel.append(historyOption,dependencies.element('span','Use checked career history'));
    historyLabel.title='Use only work and education entries you’ve checked. You’ll still need to review missing dates, unclear details and sensitive questions.';
    const contactLabel = dependencies.element('label', '', 'check-control footnote');
    const contactOption = dependencies.element('input', '', ''); contactOption.type = 'checkbox';
    contactLabel.append(contactOption, dependencies.element('span', 'Use saved contact details', ''));
    contactLabel.title = 'Use the contact details from your profile. Choose any PDFs separately.';
    const factsLabel=dependencies.element('label','','check-control footnote');
    const factsOption=dependencies.element('input','','');factsOption.type='checkbox';
    factsLabel.append(factsOption,dependencies.element('span','Use reviewed qualifications',''));
    factsLabel.title='Use qualifications you’ve reviewed. Each answer includes its sources and still needs to match the question and the saved image.';
    const documents=documentPicker(jobId, dependencies);
    const actions = dependencies.preparation
      ? [['Prepare offline for review', true]]
      : [['Preview saved page', false], ['Try autofill offline', true]];
    for (const [label, rehearse] of actions) {
      const button = dependencies.element('button', label, 'button-secondary source-copy-start');
      button.type = 'button';
      button.disabled = state.active || state.cleanup;
      if (rehearse) {
        const options = dependencies.element('fieldset', '', 'autofill-options');
        options.append(dependencies.element('legend', 'Autofill options'),
          dependencies.element('p', 'Choose your details and PDFs or leave them out to try sample data. Nothing goes to the employer.', 'footnote'),
          contactLabel, historyLabel, factsLabel, documents.panel, researchLabel);
        root.append(options);
        button.title = 'Try your selections on the saved copy. Nothing will be sent to the employer.';
      } else {
        button.title = 'Open the saved copy without filling in the form or using your details.';
      }
      root.append(button);
      button.addEventListener('click', async () => {
        if (state.active || state.cleanup) {
          status.textContent = 'Wait for the current task to finish.';
          return;
        }
        client = dependencies.api;
        finished = dependencies.onFinished;
        button.disabled = true;
        status.textContent = '';
        try {
          const notice = await start(jobId, attemptId, rehearse, rehearse && researchOption.checked, rehearse && contactOption.checked, rehearse && historyOption.checked, rehearse && factsOption.checked, rehearse ? documents.selection() : []);
          if (notice) status.textContent = notice;
          else if (state.job === jobId && state.error) status.textContent = state.error;
        } catch(error) { status.textContent=error.message; }
        finally {
          button.disabled = state.active || state.cleanup;
        }
      });
    }
    root.append(status);
    return root;
  }
  /**
   * Admits or reconnects the shared page-copy task for the selected job and optional saved source.
   * @param {string} job Saved job ID.
   * @param {string|null} attempt Saved source attempt for preview; null for a new page copy.
   * @param {boolean} rehearse Request an offline rehearsal when previewing.
   * @param {boolean} publicResearch Include explicitly selected technical research.
   * @param {boolean} useSavedContacts Use selected saved contact snapshot.
   * @param {boolean} useSavedHistory Use selected checked career history.
   * @param {boolean} useReviewedFacts Use selected reviewed qualifications.
   * @param {object[]} selectedDocuments Explicitly selected saved PDF references.
   * @returns {Promise<string|undefined>} Existing-task notice when applicable; otherwise tracks completion or publishes the error state.
   */
  async function start(job, attempt = null, rehearse = false, publicResearch = false, useSavedContacts = false, useSavedHistory = false, useReviewedFacts = false, selectedDocuments = []) {
    if (state.active) return;
    Object.assign(state, activity(null, job, Boolean(attempt)));
    publish();
    try {
      const pending = await readSourceState('/api/job-source/pending', { include_last: false });
      if (pending.active) {
        void follow(pending.task_id, pending.job_id, pending.preview === true);
        return pending.job_id === job
          ? 'This job already has a page task running. Wait before starting another.'
          : 'Another job already has a page task running. Wait before starting this one.';
      }
      const route = attempt ? '/api/job-source/preview-start' : '/api/job-source/start';
      const bytes = crypto.getRandomValues(new Uint8Array(16));
      const operationKey = Array.from(bytes, byte => byte.toString(16).padStart(2, '0')).join('');
      const options = { id: job, operation_key: operationKey };
      if (attempt) {
        options.attempt_id = attempt;
        if (rehearse) options.rehearse = true;
        if (publicResearch) options.public_research = true;
        if (useSavedContacts) options.use_saved_contacts = true;
        if (useSavedHistory) options.use_saved_history = true;
        if (useReviewedFacts) options.use_reviewed_facts = true;
        if (selectedDocuments.length) options.selected_documents = selectedDocuments;
      }
      const value = await client(route, options).catch(error => {
        if (error.httpStatus) throw error;
        return client(route, options);
      });
      await follow(value.task_id, job, Boolean(attempt));
    } catch (error) {
      state.active = false;
      state.error = error.message;
      publish();
      recover();
    }
  }
  /**
   * Returns the display notice for retained preparation inventory evidence.
   * @param {object} archive Saved recovery or stopped inventory receipt.
   * @returns {string} Inventory notice, unavailable warning or empty text.
   */
  function retainedArchiveNotice(archive) {
    if (archive?.status === 'saved') {
      const name = archive.name === 'stopped-preparation-manifest.json'
        ? archive.name : 'interrupted-preparation-manifest.json';
      return `Retained files are listed in ${name}.`;
    }
    if (archive?.status === 'unavailable') return 'The retained file inventory is unavailable. Check the application record folder.';
    return '';
  }
  /**
   * Projects a page-copy or preview receipt into an evidence-aware status explanation.
   * @param {object} value Current or historical task result.
   * @returns {string} Status including incomplete, changed or unavailable observations.
   */
  function description(value) {
    if (value.status !== 'complete') {
      const notice = retainedArchiveNotice(value.retained_preparation);
      const error = value.status === 'cancelled'
        ? (value.candidate_input_invalidated
          ? 'Your saved details changed or are unavailable. Check your profile and try autofill again. Any saved files are in the application record.'
          : 'Stopped. Available files remain in application records.')
        : value.error || 'The page copy could not finish. Available files remain in application records.';
      return notice ? `${error} ${notice}` : error;
    }
    if (value.kind === 'recorded_preview') {
      if (!value.record_saved) return 'Check the application record folder for available images.';
      const preview = value.result?.preview;
      const rehearsal = preview?.rehearsal;
      const name = rehearsal ? 'Offline autofill check' : 'Page preview';
      let result = value.current_source === false ? `${name} saved for the earlier job link.` : `${name} saved in application records.`;
      const archiveIssue = preparationArchiveIssue(preview);
      const issues = reviewInputIssues(preview, reviewOptions(value));
      if (archiveIssue) {
        result = `Preparation needs review. ${archiveIssue}`;
      } else if (issues.length) {
        result = `Preparation needs review. ${issues[0]}`;
      } else if (verifiedReviewIndex(preview, issues) >= 0) {
        result = value.current_source === false
          ? 'Final review verified for the earlier job link.' : 'Final review verified in the saved copy.';
      } else if (needsManualReview(rehearsal)) {
        const affected = value.current_source === true && fieldHandoff(preview);
        const required = value.current_source === true && requiredHandoff(preview, reviewOptions(value));
        result = value.current_source === false
          ? 'Preparation needs review. This record belongs to the earlier job link.'
          : affected ? `Preparation needs review. Recheck ${affected.label} in the saved copy.`
          : required ? `Preparation needs review. ${required.message}`
          : 'Preparation needs review. Check the saved form below.';
      }
      return result;
    }
    const report = value.result?.report, resources = count(report?.recorded_resources), requests = count(report?.requests);
    const counts = resources === null || requests === null ? 'Check the saved record for capture details.' : `${resources} resource${resources === 1 ? '' : 's'} saved from ${requests} request${requests === 1 ? '' : 's'}.`;
    const review = value.result?.needs_review !== false || value.result?.archive_written !== true;
    const heading=value.result?.archive_written!==true?'Page copy incomplete. ':review?'Page copy saved with gaps. ':'Page copy saved. ';
    return `${heading}${counts} ${value.current_source === false ? 'The job URL changed; this copy belongs to the earlier source. ' : value.current_source!==true?'The current job URL could not be verified. ':''}${value.record_saved === false ? 'The record could not be finalized; check its folder. ' : ''}${value.review_flag_saved===false?'The job’s review flag could not be saved. ':''}Unopened sections and server checks are not verified.`;
  }
  /**
   * Reads one scoped source state, retrying workspace-busy replies only within its bounded deadline.
   * @param {string} route Local source-state API route.
   * @param {object} selection Exact job, attempt or task scope.
   * @returns {Promise<object|null>} API response; rejects nonbusy or exhausted failures.
   */
  async function readSourceState(route, selection) {
    // Recovery may hold the database, and another report can own the file worker.
    const deadline = performance.now() + 10_000;
    for (;;) {
      try {
        return await client(route, selection);
      } catch (error) {
        if (error.httpStatus !== 503 || performance.now() >= deadline) throw error;
        await new Promise(resolve => setTimeout(resolve, 1000));
      }
    }
  }
  /**
   * Collects the exact active page-copy task through the shared monitor and publishes its progress.
   * @param {string} task Task ID.
   * @param {string} job Owning saved job ID.
   * @param {boolean} preview Whether the task is a recorded preview.
   * @returns {Promise<void>} Settles the observed result or publishes recoverable status failure; concurrent observers share the monitor.
   */
  async function follow(task, job, preview = false) {
    if (monitor) return monitor;
    Object.assign(state, activity(task, job, preview)); publish();
    monitor = (async () => {
      try {
        for (;;) {
          const result = await readSourceState('/api/job-source/status', { task_id: task });
          if (result.job_id !== job || result.task_id !== task) throw new Error('Page-copy result does not match this job.');
          if (result.status !== 'running') {
            Object.assign(state, { result, phase: 'saved', cancelling: false, stopRequest: null, preparation: null, error: null }); publish();
            if (finished) await finished();
            state.active = false; publish();
            break;
          }
          state.phase = result.phase;
          state.preparation = result.preparation || null;
          // Cancellation is irreversible for this task. A poll can predate our request.
          state.cancelling ||= result.cancelling === true;
          state.error = result.progress_warning || null;
          publish();
          await new Promise(resolve => setTimeout(resolve, 1000));
        }
      } catch (error) {
        state.active = false; state.error = `${error.message} Reopen this panel to recover the current task.`; publish();
      } finally { state.result = null; monitor = null; }
    })();
    return monitor;
  }
  /**
   * Reconnects pending source-copy work or observes bounded archive recovery while a panel remains open.
   * @returns {Promise<void>} Shared recovery promise, retaining errors for the view.
   */
  function recover() {
    if (recovering) return recovering;
    if (monitor) return Promise.resolve();
    recoveryError = null;
    recovering = (async () => {
      const deadline = performance.now() + 45_000;
      for (;;) {
        const value = await readSourceState('/api/job-source/pending', { include_last: false });
        if (state.active || monitor) return;
        if (value.active) {
          void follow(value.task_id, value.job_id, value.preview === true);
          return;
        }
        if (value.cleanup?.status === 'unverified') {
          throw new Error(value.cleanup.error || 'Previous attempt recovery needs review.');
        }
        if (value.cleanup?.status !== 'recovering') return;
        state.cleanup = true;
        publish();
        if (!views.size) return;
        if (performance.now() >= deadline) throw new Error('Recovery is still running. Reopen this panel to refresh the record.');
        await new Promise(resolve => setTimeout(resolve, 1000));
        if (!views.size) return;
      }
    })().catch(error => { recoveryError = error.message; }).finally(() => {
      state.cleanup = false;
      recovering = null;
      publish();
    });
    return recovering;
  }
  /**
   * Queues a deduplicated read of the latest saved result for the connected job view.
   * @param {string} job Saved job ID.
   * @returns {Promise<object|null>} Shared result read, or null if no matching view remains connected.
   */
  function latestForJob(job) {
    if (!savedReads.has(job)) {
      const read = savedReadTail.then(() => {
        for (const [node, view] of views) {
          if (node.isConnected && view.job === job) return readSourceState('/api/job-source/status', { job_id: job });
        }
        return null;
      })
        .finally(() => savedReads.delete(job));
      savedReads.set(job, read);
      savedReadTail = read.then(() => {}, () => {});
    }
    return savedReads.get(job);
  }
  /**
   * Builds the lazy preparation disclosure for the current saved application page.
   * @param {string} jobId Saved job ID.
   * @param {object} dependencies Element factory, API and document/action dependencies.
   * @returns {HTMLDetailsElement} Preparation region loading only when opened.
   */
  function preparationView(jobId, dependencies) {
    const { element: el } = dependencies;
    const details = el('details', '', 'source-copy-result');
    const body = el('div');
    details.append(el('summary', 'Prepare application'), body);
    let generation = 0;
    /**
     * Loads the current saved source page for this preparation disclosure and renders actions only for matching complete evidence.
     * @returns {Promise<void>} Stale or closed-disclosure replies do not update the region.
     */
    async function load() {
      const request = ++generation;
      const current = () => request === generation && details.isConnected && details.open;
      const notice = el('p', 'Checking for a saved application page…', 'footnote');
      notice.setAttribute('aria-live', 'polite');
      body.replaceChildren(notice);
      try {
        const saved = await readSourceState('/api/job-source/status', { job_id: jobId, completed_copy: true });
        if (!current()) return;
        if (saved && saved.job_id !== jobId) throw new Error('The saved page belongs to a different job.');
        if (!saved) {
          notice.textContent = 'Save the application page above to prepare this job.';
          return;
        }
        if (saved.status !== 'complete' || saved.record_saved !== true || saved.kind === 'recorded_preview' ||
            saved.current_source !== true || saved.result?.archive_written !== true ||
            typeof saved.attempt_id !== 'string' || saved.task_id !== saved.attempt_id) {
          notice.textContent = 'Save a new page copy to use the current application link.';
          return;
        }
        notice.textContent = 'Autofill will use the saved copy of this page.';
        body.append(recordDetails(el, saved.attempt_id));
        if (saved.result.needs_review === true) {
          body.append(el('p', 'The saved page has gaps that need review.', 'review-label'));
        }
        body.append(previewAction(jobId, saved.attempt_id, { ...dependencies, preparation: true }));
      } catch (error) {
        if (current()) notice.textContent = error.message;
      }
    }
    details.addEventListener('toggle', () => {
      if (details.open) return load();
      generation++;
      body.replaceChildren();
    });
    return details;
  }
  /**
   * Creates a job-scoped page-copy panel attached to the shared capture and recovery state.
   * @param {object} job Saved job containing its exact ID.
   * @param {object} dependencies API, element factory, optional outer disclosure, copy target, progress callback, document reader and completion callback.
   * @returns {HTMLElement} Page-copy controls and saved-result status.
   */
  function create(job, dependencies) {
    client = dependencies.api; finished = dependencies.onFinished;
    const disclosure = dependencies.disclosure;
    const el = dependencies.element;
    const root = el('section', '', 'source-copy'); root.setAttribute('aria-label', 'Saved source page');
    const hint = el('p', dependencies.copyApplication
      ? 'Save the linked application page with this job.'
      : 'Save a snapshot of this listing with the job.', 'footnote');
    const actions = el('div', '', 'source-copy-actions'), save = el('button', 'Save page copy'), stop = el('button', 'Stop current copy');
    save.type = stop.type = 'button'; stop.className = 'button-secondary';
    const progress = document.createElement('progress'); progress.setAttribute('aria-label', 'Page-copy stages'); progress.max=4;progress.value=0;
    const status = el('p', '', 'source-copy-status'); status.setAttribute('role', 'status'); status.setAttribute('aria-live', 'polite');
    const details = el('details', '', 'source-copy-result'), summary = el('summary', 'Capture details'), findings = el('div');
    const preparation = preparationView(job.id, dependencies);
    const runDetails = el('div');
    details.append(summary, findings); actions.append(save, stop); root.append(hint, actions, progress, status, runDetails, preparation, details);
    let activeCopy = null;
    let saved = null, renderedResult = null, lookupError = null, watching = false;
    let lookup = 0;
    /**
     * Renders the current shared activity and this job's saved result, including active input selection and review notices.
     * @returns {void}
     */
    function render() {
      const own = state.job === job.id;
      if (own && state.result && saved !== state.result) {
        saved = state.result;
        lookupError = null;
      }
      save.disabled = state.active || state.cleanup;
      const stopping = state.cancelling || Boolean(state.stopRequest);
      stop.hidden = !state.active; stop.disabled = stopping || !state.task || Boolean(state.result) || state.phase === 'publishing';
      const task = state.preparation ? pageTasks.preparation : state.preview ? pageTasks.preview : pageTasks.copy;
      stop.textContent = task.stop;
      progress.hidden = !state.active || !own;
      progress.value=({preparing:0,starting:0,tools:0,reading:1,resources:2,preview:2,checking_fields:2,rehearsal:2,saved:3,publishing:3})[state.phase]??0;
      save.textContent = saved && saved.kind !== 'recorded_preview' ? 'Save another copy' : 'Save page copy';
      status.className = 'source-copy-status';
      const showResult = !(own && state.active) && saved?.status === 'complete';
      details.hidden = !showResult;
      const messages = [];
      const selection = own && state.active ? state.preparation : null;
      const selectedCopy = selection?.source_attempt_id || null;
      if (activeCopy !== selectedCopy) {
        activeCopy = selectedCopy;
        if (activeCopy) runDetails.replaceChildren(recordDetails(el, activeCopy));
        else runDetails.replaceChildren();
      }
      if (state.cleanup) messages.push('Recovering the previous attempt…');
      if (state.active) {
        const phaseMessage = state.preview && state.phase === 'starting' ? 'Opening the saved page…' : phases[state.phase] || 'Saving page copy…';
        const activity = own ? phaseMessage : task.other;
        messages.push(stopping ? (own ? task.stopping : task.otherStop) : activity);
        if (selection?.source_attempt_id) {
          const inputs = [
            [selection.saved_contacts, 'saved contacts'],
            [selection.saved_history, 'checked career history'],
            [selection.reviewed_facts, 'reviewed qualifications'],
          ].filter(([selected]) => selected === true).map(([, label]) => label);
          const documents = selection.documents || [];
          if (documents.length) {
            const catalog = dependencies.documents?.() || [];
            const names = documents.map(doc => catalog.find(item => item.id === doc.document_id)?.name);
            if (names.some(name => !name)) {
              messages.push(`${names.length} ${names.length === 1 ? 'PDF' : 'PDFs'} selected. File names unavailable.`);
            } else if (names.length === 1) inputs.push(names[0]);
            else messages.push(`Selected PDFs include ${new Intl.ListFormat('en').format(names)}.`);
          }
          if (inputs.length) messages.push(`Using ${new Intl.ListFormat('en').format(inputs)}.`);
        }
      }
      if (state.error && (state.active || own || state.job === null)) messages.push(state.error);
      if (recoveryError) messages.push(recoveryError);
      let needsReview = false;
      if (saved && !(own && state.active)) {
        messages.push(description(saved));
        const preview = saved.result?.preview;
        const issues = reviewInputIssues(preview, reviewOptions(saved));
        const pending = issues.length > 0 || Boolean(preparationArchiveIssue(preview))
          || needsManualReview(preview?.rehearsal) && verifiedReviewIndex(preview, issues) < 0;
        needsReview = saved.status !== 'complete' || saved.result?.needs_review || pending || saved.record_saved === false;
        if (needsReview) status.classList.add('review-label');
      }
      if (lookupError) {
        messages.push(lookupError, 'Close and reopen More options to try again.');
      }
      const message = [...new Set(messages)].join(' ');
      if ((own && (state.active || state.error)) || recoveryError || lookupError || needsReview) {
        dependencies.showProgress?.();
      }
      if (status.textContent !== message) status.textContent = message;
      if (showResult && renderedResult !== saved) {
        renderedResult = saved;
        findings.replaceChildren();
        if (saved.kind === 'recorded_preview') {
          summary.textContent = saved.result?.preview?.rehearsal ? 'Offline autofill check' : 'Page preview';
          findings.append(previewView(saved.result?.preview, el, { api: client, jobId: job.id, attemptId: saved.attempt_id,
            inline:true, requiredInStatus:saved.status === 'complete' && saved.record_saved === true && saved.current_source === true,
            ...reviewOptions(saved) }));
          details.open = true;
          return;
        }
        summary.textContent = 'Capture details';
        const report = saved.result?.report;
        const labels = { origin_not_declared: 'Some linked domains were outside this copy.', source_not_allowed: 'A source needs permission review.', robots_denied: 'A resource does not allow automated reading.', robots_unavailable: 'A resource’s reading rules could not be verified.', network: 'A resource could not be downloaded.', budget_exceeded: 'A capture limit was reached.', archive_rejected: 'A response could not be preserved reliably.', asset_unavailable: 'A supporting file could not be verified for this copy.', representation_unsupported: 'A response variant could not be verified for this copy.', invalid_redirect: 'A redirect needs review.', redirect_limit: 'A redirect chain exceeded its limit.', redirect_loop: 'A redirect loop was found.' };
        const reasons = new Set((report?.records || []).filter(row => row.outcome?.state === 'needs_review').map(row => row.outcome.reason));
        for (const reason of reasons) findings.append(el('p', labels[reason] || 'A resource needs review.', 'footnote'));
        if (Array.isArray(report?.unavailable_robots_asset_origins) && report.unavailable_robots_asset_origins.length) findings.append(el('p', 'Reading rules were unavailable for some supporting files. Review this copy.', 'review-label'));
        const rounds = report?.discovery?.rounds;
        if (Array.isArray(rounds) && rounds.some(round => round.preload_projection_failures > 0)) findings.append(el('p', 'Some supporting-file declarations could not be inspected. Review this copy.', 'review-label'));
        if (Array.isArray(rounds) && rounds.some(round => round.stylesheet_inspection_pending === true)) findings.append(el('p', 'Some styling could not be inspected. Review this copy.', 'review-label'));
        if (Array.isArray(rounds)) findings.append(el('p', `${rounds.length} resource-discovery pass${rounds.length === 1 ? '' : 'es'} recorded.`, 'footnote'));
        findings.append(outlineView(report?.discovery?.form_outline, el, {api:client, jobId:job.id, attemptId:saved.attempt_id, renderEvidence:dependencies.renderEvidence}));
        findings.append(el('p', `Saved under application record ${saved.attempt_id}.`, 'footnote'));
      }
    }
    /**
     * Reads this connected job's saved result and accepts it only for its current lookup generation and identity.
     * @returns {Promise<void>} Updates the current panel or retains a recoverable lookup error.
     */
    async function restore() {
      const request = ++lookup;
      const previous = saved;
      const current = () => request === lookup && watching && root.isConnected && saved === previous;
      try {
        const latest = await latestForJob(job.id);
        if (!current()) return;
        if (latest !== null && latest.job_id !== job.id) {
          throw new Error('Saved page result does not match this job.');
        }
        saved = latest;
        lookupError = null;
      } catch (error) {
        if (!current()) return;
        lookupError = error.message || 'Couldn’t load the saved page.';
      }
      render();
    }
    /**
     * Registers an open job panel for shared state and recovery, or discards its detached view state when closed.
     * @returns {void}
     */
    function watch() {
      const open = !disclosure || disclosure.open;
      if (watching === open) return;
      watching = open;
      if (open) {
        views.set(root, { job: job.id, render });
        render();
        const generation = lookup;
        void recover().then(() => {
          if (generation === lookup && watching && root.isConnected) void restore();
        });
      } else {
        views.delete(root);
        lookup++;
        saved = renderedResult = lookupError = null;
        findings.replaceChildren();
        details.hidden = true;
        details.open = false;
        preparation.open = false;
      }
    }
    save.addEventListener('click', () => start(job.id));
    stop.addEventListener('click', async () => {
      if (!watching || !root.isConnected || !state.active || stop.disabled || !state.task) return;
      const request = { task_id: state.task };
      state.stopRequest = request;
      state.error = null;
      publish();
      try {
        await client('/api/job-source/cancel', request);
        if (state.stopRequest === request) state.cancelling = true;
      } catch (error) {
        if (state.stopRequest === request && state.active && !state.cancelling) state.error = error.message;
      } finally {
        if (state.stopRequest === request) {
          state.stopRequest = null;
          publish();
        }
      }
    });
    disclosure?.addEventListener('toggle', watch);
    watch();
    return root;
  }
  /**
   * Creates a lazy review panel for one archived page-copy or recorded-preview attempt.
   * @param {string} jobId Saved job ID.
   * @param {string} attemptId Archive attempt ID.
   * @param {object} dependencies Workspace API, element factory and optional evidence rendering.
   * @returns {HTMLDetailsElement} Disclosure loading the exact saved attempt on demand.
   */
  function savedPageDetails(jobId, attemptId, dependencies) {
    const { api, element: el } = dependencies;
    const details = el('details', '', 'source-copy-result');
    const body = el('div');
    details.append(el('summary', 'Saved page details'), body);
    let generation = 0;
    /**
     * Reads and renders the exact archived attempt details for this open disclosure, offering a retry on failure.
     * @returns {Promise<void>} Ignores results for a superseded or closed disclosure.
     */
    async function load() {
      const request = ++generation;
      const status = el('p', 'Loading saved page details…', 'footnote');
      status.setAttribute('role', 'status');
      body.replaceChildren(status);
      const current = () => request === generation && details.isConnected && details.open;
      try {
        const record = await api('/api/attempts/source-page-details', {
          id: jobId, attempt_id: attemptId,
        });
        if (!current()) return;
        if (record.job_id !== jobId || record.attempt_id !== attemptId || !record.details) {
          throw new Error('Saved page details did not match this attempt.');
        }
        const saved = record.details;
        const options = { api, jobId, attemptId, inline: true, renderEvidence: dependencies.renderEvidence };
        if (['interrupted', 'failed', 'cancelled'].includes(saved.status) && saved.retained_preparation) {
          body.replaceChildren(el('p', description(saved), 'review-label'));
        } else if (saved.kind === 'recorded_preview' && saved.preview) {
          body.replaceChildren(previewView(saved.preview, el, {...options, recordComplete:saved.status === 'complete'}));
        } else if (saved.archive_written === true) {
          body.replaceChildren(
            outlineView(saved.form_outline, el, options),
            previewAction(jobId, attemptId, dependencies),
          );
        } else {
          body.replaceChildren(el('p', 'Review the saved application folder for this page copy.', 'review-label'));
        }
      } catch (error) {
        if (!current()) return;
        const retry = el('button', 'Retry saved page details', 'button-secondary');
        retry.type = 'button';
        retry.addEventListener('click', load);
        body.replaceChildren(el('p', error.message, 'review-label'), retry);
      }
    }
    details.addEventListener('toggle', () => {
      if (details.open) return load();
      generation++;
      body.replaceChildren();
    });
    return details;
  }
  window.WaypointSourceCopies = { create, outlineView, previewAction, previewView, savedPageDetails };
})();
