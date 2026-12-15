//! Explicit reviewed attachment and exact document/readback evidence.
use crate::{
    attempt_record, capture_field_label, classify_fill_network_observation,
    current_attachment_groups, document_context::verified_visual_review, document_read_routes,
    document_visual, draft_review::draft_context_digest, email_draft, form_destination_current,
    form_links, form_preview, json_reply, now, random_id, record_generated_evidence,
    request_error::RequestError, require_duplicate_index_ready, required_attempt_record,
    staged_attachments_unchanged, staged_file_matches, verify_selected_choices,
    FillNetworkObservation, GeneratedEvidenceLink, ReviewSession, MAX_DOCUMENT,
};
use serde_json::{json, Value};
use std::{io::Write, time::Instant};
use waypoint_applications::driver::BrowserDriver;
use waypoint_domain::{ApplicationState, Sha256Digest};
use waypoint_workspace::Workspace;

/// Handles the original explicit attachment request at `path`.
/// Returns None for unrelated routes; preserves document, session and attempt ownership.
/// # Errors
/// Returns the existing confirmation, evidence, readback and recording failures.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &mut Workspace,
    session: &mut Option<ReviewSession>,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    match path {
        "/api/form/attach" => Some(attach(stream, ws, session, body)),
        _ => None,
    }
}

/// Performs the existing reviewed attachment operation for the exact saved file.
/// Retains the prior origin, session, evidence, network and readback checks.
/// # Errors
/// Refuses stale/unsupported review or reports existing incomplete outcomes.
fn attach(
    stream: &mut impl Write,
    ws: &mut Workspace,
    session: &mut Option<ReviewSession>,
    body: &Value,
) -> Result<(), RequestError> {
    if body["reviewed"].as_bool() != Some(true) {
        return Err("Explicit document review is required".into());
    }
    let requested = body["session_id"].as_str().ok_or("missing session")?;
    let selector = body["selector"].as_str().ok_or("missing file field")?;
    let document_id = body["document_id"].as_str().ok_or("missing document")?;
    let current = session
        .as_mut()
        .ok_or("Form session expired; inspect again")?;
    if ws
        .has_duplicate_hold(&current.job_id)
        .map_err(|e| e.to_string())?
    {
        return Err("Review possible duplicate jobs before attaching documents".into());
    }
    require_duplicate_index_ready(ws)?;
    if current.id != requested || current.created.elapsed() > current.ttl {
        return Err("Form session expired or does not match".into());
    }
    if current.staged_files.len() >= 5 {
        return Err("This session has reached its five-document limit".into());
    }
    let job = ws
        .job(&current.job_id)
        .map_err(|e| e.to_string())?
        .ok_or("Job not found")?;
    if !matches!(
        job.state,
        ApplicationState::Shortlisted | ApplicationState::Prepared
    ) || !form_destination_current(ws, &job, &current.url, current.listing_binding.as_ref())?
    {
        return Err("Job or destination changed; inspect again".into());
    }
    let live = current
        .driver
        .inspect_current()
        .map_err(|e| e.to_string())?;
    if current.driver.review_binding_changed()
        || !form_preview::same_reviewable_walls(&current.preview, &live.walls)
        || live.schema != current.preview.schema
        || live.origin != current.preview.schema.origin
    {
        return Err("Form changed or requires manual attention; inspect again".into());
    }
    verify_selected_choices(current)?;
    form_links::check_job_and_destination(
        &job.source,
        &live.origin,
        waypoint_policy::Operation::Upload,
    )?;
    let field = live
        .schema
        .fields
        .iter()
        .find(|field| field.selector == selector)
        .ok_or("Unknown file field")?;
    if !current.preview.is_reviewable_file_field(field) {
        return Err("Selected field cannot receive a document".into());
    }
    let (document_name, bytes, ()) =
        document_read_routes::read_source(ws, document_id, "Document not found", |_| Ok(()))?;
    if bytes.is_empty() || bytes.len() > MAX_DOCUMENT {
        return Err("Document size is outside the permitted range".into());
    }
    if !email_draft::is_pdf_attachment(&document_name, &bytes) {
        return Err(
            "Choose a PDF. Convert DOCX, PNG or JPEG files to PDF and review them before attaching"
                .into(),
        );
    }
    let name = attempt_record::attachment_filename(&document_name);
    if body["expected_attachment_name"]
        .as_str()
        .is_some_and(|expected| expected != name)
    {
        return Err("Attachment filename changed; review it before attaching".into());
    }
    let multiple = current
        .driver
        .file_input_allows_multiple(selector)
        .map_err(|e| e.to_string())?;
    let previous = current_attachment_groups(&current.attachments, &current.id)
        .into_iter()
        .find(|(field, _)| field == selector)
        .map(|(_, paths)| paths)
        .unwrap_or_default();
    let mut files = if multiple {
        previous.clone()
    } else {
        Vec::new()
    };
    if !previous.is_empty() {
        if !staged_attachments_unchanged(&current.attachments, &current.id, selector) {
            return Err("A staged document changed; review the field manually".into());
        }
        current
            .driver
            .verify_local_files(selector, &previous)
            .map_err(|_| "Previously attached files changed; review the field manually")?;
    }
    if files.iter().any(|path| {
        path.file_name()
            .and_then(|value| value.to_str())
            .is_some_and(|value| value.eq_ignore_ascii_case(&name))
    }) {
        return Err("Choose PDFs with distinct attachment names for this field".into());
    }
    let visual_review = match body["visual_review_attempt"]
        .as_str()
        .filter(|s| !s.is_empty())
    {
        Some(attempt) => {
            if body["reviewed_visual_findings"].as_bool() != Some(true) {
                return Err("Review the visual findings before linking them".into());
            }
            let review = verified_visual_review(ws, &current.job_id, attempt, &bytes)?;
            Some((attempt, review))
        }
        None => None,
    };
    let lookup =
        attempt_record::matching_generated_evidence(ws, &current.job_id, document_id, &bytes)
            .unwrap_or(attempt_record::GeneratedEvidenceLookup {
                found: None,
                incomplete: true,
            });
    let provenance_incomplete = lookup.incomplete;
    let generated_evidence = lookup.found;
    let context_current = generated_evidence.as_ref().is_some_and(|evidence| {
        draft_context_digest(ws, &current.job_id, &evidence.kind)
            .ok()
            .as_deref()
            == Some(evidence.context_sha256.as_str())
    });
    let mut draft_provenance_status = if provenance_incomplete {
        "lookup_incomplete"
    } else {
        "not_found"
    };
    if current.record.is_none() {
        current.record = Some(required_attempt_record(ws, &current.job_id)?);
    }
    if visual_review.is_none() {
        ws.mark_manual_review(
            &current.job_id,
            "Attached document needs visual review",
            now(),
        )
        .map_err(|e| e.to_string())?;
        current.preview.manual_review.push(
            "This attachment has no linked current visual review; inspect it manually".into(),
        );
    }
    if visual_review
        .as_ref()
        .is_some_and(|(_, review)| document_visual::needs_followup(review))
    {
        ws.mark_manual_review(
            &current.job_id,
            "Attached document visual review has findings or incomplete checks",
            now(),
        )
        .map_err(|e| e.to_string())?;
        current.preview.manual_review.push(
            "The linked visual review contains findings or unavailable checks; inspect the PDF"
                .into(),
        );
        if let Some(record) = &mut current.record {
            record.status("manual_review", now())?;
            record.event(json!({"type":"document_visual_followup_needed","time":now(),"note":"The linked review contains findings or unavailable checks; inspect the PDF."}))?;
        }
    }
    if provenance_incomplete {
        ws.mark_manual_review(
            &current.job_id,
            "Generated document evidence lookup was incomplete",
            now(),
        )
        .map_err(|e| e.to_string())?;
        current.preview.manual_review.push("Generated document evidence lookup was incomplete; inspect the application record manually".into());
    }
    if generated_evidence.is_some() && !context_current {
        ws.mark_manual_review(
            &current.job_id,
            "Attached generated document is from an older context",
            now(),
        )
        .map_err(|e| e.to_string())?;
    }
    if generated_evidence.is_some() && current.record.is_none() {
        draft_provenance_status = "record_unavailable";
    }
    if let Some(record) = &mut current.record {
        if let Some((attempt, review)) = &visual_review {
            let path = record.document_visual_evidence(attempt, review)?;
            record.event(json!({"type":"document_visual_review_linked","time":now(),"source_attempt":attempt,"file":path,"note":"Advisory review, not proof of correctness."}))?;
        } else {
            record.status("manual_review", now())?;
        }
        if let Some(evidence) = &generated_evidence {
            draft_provenance_status = record_generated_evidence(
                record,
                evidence,
                GeneratedEvidenceLink {
                    document_id,
                    document_name: &document_name,
                    selector: Some(selector),
                    pdf: &bytes,
                    context_current,
                    lookup_incomplete: provenance_incomplete,
                },
            )?;
            if !context_current {
                current.preview.manual_review.push("Attached generated document is from an older context; review the document and qualifications".into());
            }
        }
        let stored = record.material(&document_name, &bytes)?;
        record.event(json!({"type":"document_requested","time":now(),"selector":selector,"name":document_name,"attachment_name":name,"material":stored}))?;
    }
    let dir = tempfile::Builder::new()
        .prefix("waypoint-document-")
        .tempdir()
        .map_err(|e| e.to_string())?;
    let path = dir.path().join(&name);
    std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;
    let document_sha256 = waypoint_domain::sha256_hex(&bytes);
    if !staged_file_matches(&path, &document_sha256) {
        return Err("The staged document changed; review the document before attaching".into());
    }
    files.push(path.clone());
    let grant_id = random_id()?;
    let payload =
        json!({"selector":selector,"document_id":document_id,"document_sha256":document_sha256})
            .to_string();
    ws.record_consumed_prefill_grant(&waypoint_store::prefill_grants::PrefillGrantRecord {
        id: grant_id.clone(),
        job_id: current.job_id.as_str().into(),
        intent_id: format!("document-{grant_id}"),
        payload_hash: Sha256Digest::of(&payload).as_str().into(),
        profile_hash: current.profile_digest.as_str().into(),
        schema_hash: Sha256Digest::of(&live.schema.schema_hash_input())
            .as_str()
            .into(),
        destination: live.origin,
        created_at: now(),
    })
    .map_err(|e| e.to_string())?;
    let network_before = match current
        .driver
        .with_review_timeout(|driver| driver.observed_non_read_requests())
    {
        Ok(count) => count,
        Err(_) => {
            let reason = "Network observation was unavailable before attachment. Smart Jobseeker did not attach this file; the site may have sent requests. Check the employer site before retrying.";
            if let Some(record) = &mut current.record {
                record.event(json!({"type":"attachment_network_preflight_unavailable","time":now(),"note":reason}))?;
            }
            ws.mark_manual_review(&current.job_id, reason, now())
                .map_err(|e| e.to_string())?;
            return Err(reason.into());
        }
    };
    current.staged_files.push(dir);
    let attachment_result = current
        .driver
        .attach_local_files_if_unchanged(selector, &files, &previous);
    let network_after = current
        .driver
        .with_review_timeout(|driver| driver.observed_non_read_requests())
        .ok();
    let network_observation =
        classify_fill_network_observation(Some(network_before), network_after);
    let network_warning = match network_observation {
        FillNetworkObservation::Observed => Some(("attachment_network_request_observed", "A non-GET/HEAD request or outgoing WebSocket frame was observed during attachment. Uploads can cause requests; its purpose and delivery are unknown. Check the employer site before continuing. Other requests or transports may not have been observed.")),
        FillNetworkObservation::Unavailable => Some(("attachment_network_observation_unavailable", "Network observation was unavailable during attachment. Requests may have occurred; check the employer site before continuing.")),
        FillNetworkObservation::NoneObserved => None,
    };
    let mut network_record_error = None;
    if let Some((event_type, reason)) = network_warning {
        current.preview.manual_review.push(reason.into());
        if let Some(record) = &mut current.record {
            if let Err(error) = record.event(json!({"type":event_type,"time":now(),"note":reason}))
            {
                network_record_error = Some(error);
            }
        }
        if let Err(error) = ws.mark_manual_review(&current.job_id, reason, now()) {
            network_record_error = Some(error.to_string());
        }
    }
    if let Err(error) = attachment_result {
        if let Some(record) = &mut current.record {
            let _ = record.event(json!({"type":"attachment_incomplete","time":now(),"selector":selector,"error":error.to_string()}));
        }
        let review_error = ws
            .mark_manual_review(&current.job_id, "Application needs manual review", now())
            .err();
        let network_note = network_warning
            .map(|(_, reason)| format!(" {reason}"))
            .unwrap_or_default();
        let save_note = network_record_error
            .or_else(|| review_error.map(|error| error.to_string()))
            .map(|error| format!(" The review status or event could not be saved: {error}."))
            .unwrap_or_default();
        return Err(format!("Document attachment may be incomplete; review the form: {error}.{network_note}{save_note}").into());
    }
    if !staged_file_matches(&path, &document_sha256)
        || !staged_attachments_unchanged(&current.attachments, &current.id, selector)
    {
        ws.mark_manual_review(&current.job_id, "Application needs manual review", now())
            .map_err(|e| e.to_string())?;
        return Err("A staged document changed while attaching; inspect the form manually".into());
    }
    if !multiple {
        current.attachments.retain(|(previous, _, inspection, _)| {
            previous != selector || inspection != &current.id
        });
    }
    current.attachments.push((
        selector.to_owned(),
        path,
        current.id.clone(),
        document_sha256,
    ));
    if let Some(error) = network_record_error {
        return Err(format!("Document attachment may have occurred, but its network review status or event could not be saved: {error}. Check the employer site before continuing.").into());
    }
    let field_label = capture_field_label(&current.preview.schema, selector);
    if let Some(record) = &mut current.record {
        record.event(json!({"type":"document_attached","time":now(),"selector":selector,"name":document_name,"attachment_name":name}))?;
        let screenshot = current
            .driver
            .screenshot_base64()
            .map_err(|e| e.to_string());
        if let Err(error) = attempt_record::attachment_viewport(
            record,
            selector,
            field_label.as_deref(),
            screenshot,
            now(),
        ) {
            let _ = record.event(json!({"type":"attachment_viewport_unavailable","time":now(),"selector":selector,"error":error}));
            ws.mark_manual_review(
                &current.job_id,
                "Post-attachment screenshot unavailable",
                now(),
            )
            .map_err(|e| e.to_string())?;
            current.preview.manual_review.push(
                "Post-attachment screenshot unavailable; inspect the file field manually".into(),
            );
        }
        if let Err(error) = attempt_record::capture_page(&mut current.driver, record, now()) {
            let guidance = attempt_record::capture_failure_guidance(&error);
            let _ = record.event(json!({"type":"capture_incomplete","time":now(),"error":error}));
            ws.mark_manual_review(&current.job_id, "Application needs manual review", now())
                .map_err(|e| e.to_string())?;
            current
                .preview
                .manual_review
                .push("Attempt screenshot capture was incomplete".into());
            if let Some(guidance) = guidance {
                current.preview.manual_review.push(guidance.into());
            }
        }
    }
    if verify_selected_choices(current).is_err() {
        let reason =
            "A previously selected choice changed after attachment; inspect the form manually";
        current.preview.manual_review.push(reason.into());
        let recorded = current.record.as_mut().is_some_and(|record| {
            record
                .event(
                    json!({"type":"custom_choice_verification_failed","time":now(),"note":reason}),
                )
                .is_ok()
        });
        let review = ws.mark_manual_review(&current.job_id, reason, now());
        if !recorded || review.is_err() {
            return Err(
                format!("{reason}. The review status or record could not be saved.").into(),
            );
        }
        return Err(reason.into());
    }
    current.created = Instant::now();
    json_reply(
        stream,
        "200 OK",
        json!({"ok":true,"name":document_name,"attachment_name":name,"attachment_count":files.len(),"draft_provenance":draft_provenance_status,"provenance_lookup_incomplete":provenance_incomplete,"manual_review":current.preview.manual_review}),
    );

    Ok(())
}
