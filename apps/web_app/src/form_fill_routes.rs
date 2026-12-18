//! Explicit reviewed form fill and its local attempt/readback outcome.
use crate::{
    attempt_record, classify_fill_network_observation, current_attachment_groups,
    experience_selection_current, form_answer_routes::attach_answer_provenance, form_preview,
    json_reply, merge_completed_selectors, now, prepare_reviewed_fill, random_id,
    remaining_session_seconds, request_error::RequestError, require_duplicate_index_ready,
    required_attempt_record, staged_attachments_unchanged, verify_selected_choices,
    FillNetworkObservation, ReviewSession,
};
use serde_json::{json, Value};
use std::{io::Write, time::Instant};
use waypoint_domain::{ApprovalGrant, GrantId, GrantOperation, IntentId, Sha256Digest};
use waypoint_workspace::Workspace;

/// Handles only the explicitly reviewed fill request at `path`.
/// Returns None for other routes; the existing session and attempt retain
/// their original ownership and all local readback/manual-review outcomes.
/// # Errors
/// Returns the original validation, partial completion and persistence failures.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &mut Workspace,
    session: &mut Option<ReviewSession>,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    if path != "/api/form/fill" {
        return None;
    }
    // A later failure (including saving evidence) must never hide uncertainty
    // about an outgoing request from the workspace.
    let mut network_uncertain = false;
    Some(
        fill(stream, ws, session, body, &mut network_uncertain).map_err(|error| {
            if network_uncertain {
                RequestError::FillNetworkUncertain(error.to_string())
            } else {
                error
            }
        }),
    )
}

/// Executes the original explicitly reviewed fill on the exact active session.
/// Retains review state and reports partial or uncertain outcomes when needed.
/// # Errors
/// Rejects missing confirmation, stale context, unverified inputs or failed recording/readback.
fn fill(
    stream: &mut impl Write,
    ws: &mut Workspace,
    session: &mut Option<ReviewSession>,
    body: &Value,
    network_uncertain: &mut bool,
) -> Result<(), RequestError> {
    if body["reviewed"].as_bool() != Some(true) {
        return Err("Explicit review is required".into());
    }
    let requested = body["session_id"].as_str().ok_or("missing session")?;
    let current = session
        .as_mut()
        .ok_or("Form session expired; inspect it again")?;
    if current.id != requested || body["job_id"].as_str() != Some(current.job_id.as_str()) {
        return Err("Form session does not match the selected job".into());
    }
    // Reject stale plans before recording answers, staging files or consuming a grant.
    // The browser entry path independently rechecks the destination after preparation.
    ws.read_snapshot(|ws| -> Result<(), RequestError> {
        let job = ws
            .job(&current.job_id)?
            .ok_or(RequestError::ListingChanged)?;
        if !crate::form_review_current(ws, &job, &current.url, current.listing_binding.as_ref())? {
            return Err(RequestError::ListingChanged);
        }
        Ok(())
    })?;
    if ws
        .has_duplicate_hold(&current.job_id)
        .map_err(|e| e.to_string())?
    {
        return Err("Review possible duplicate jobs before filling this application".into());
    }
    require_duplicate_index_ready(ws)?;
    if current.filled {
        return Err("This session has already been filled; inspect again to start over".into());
    }
    let profile: Value = match ws.candidate_profile().map_err(|e| e.to_string())? {
        Some(profile) => serde_json::from_str(&profile).map_err(|_| "stored profile is invalid")?,
        None => json!({}),
    };
    if Sha256Digest::of(&profile.to_string()) != current.profile_digest {
        return Err("Profile changed; inspect the current page again".into());
    }
    if !current.experience_revisions.is_empty() {
        let stale_reason = match ws.form_experiences() {
            Ok(lessons) if experience_selection_current(&current.experience_revisions, &current.preview.schema, &lessons) => None,
            Ok(_) => Some("The lessons used for these suggestions changed or expired. Inspect the current page again"),
            Err(_) => Some("Form lessons could not be checked; inspect the current page again"),
        };
        if let Some(reason) = stale_reason {
            let mut error = reason.to_owned();
            if let Err(problem) = ws.mark_manual_review(&current.job_id, reason, now()) {
                error.push_str(&format!(
                    "; manual-review status could not be saved: {problem}"
                ));
            }
            if let Some(record) = &mut current.record {
                if let Err(problem) = record.event(
                    json!({"type":"lesson_mapping_invalidated","time":now(),"reason":reason}),
                ) {
                    error.push_str(&format!("; attempt event could not be saved: {problem}"));
                }
            }
            return Err(error.into());
        }
    }
    if current.preview.review_mode() == form_preview::ReviewMode::InspectAgain {
        return Err(RequestError::FormChanged(
            form_preview::CHANGED_INFORMATIONAL_PREVIEW.into(),
        ));
    }
    // A framework can replace controls without changing the URL, labels or pixels.
    // Check native identity before the attempt journal, even on the first page.
    if (current.rescan.is_some()
        || current.preview.review_mode() == form_preview::ReviewMode::Active)
        && !crate::form_links::controls_are_current(current)
    {
        // This review cannot become actionable again if the page reverts.
        current.preview.invalidate_changed_page();
        let (event, message) = if current.rescan.is_some() {
            (
                "rescan_invalidated",
                "The updated form or an earlier answer changed.",
            )
        } else {
            (
                "form_invalidated",
                "The original form changed or could not be verified.",
            )
        };
        let mut reason =
            format!("{message} No fields were filled in this attempt. Inspect the page again.");
        if let Some(record) = &mut current.record {
            if let Err(error) = record
                .event(json!({"type":event,"time":now(),"task_id":current.navigation_task_id}))
            {
                reason.push_str(&format!(" Review evidence could not be saved: {error}"));
            }
        }
        if let Err(error) =
            ws.mark_manual_review(&current.job_id, "Application needs manual review", now())
        {
            reason.push_str(&format!(" Manual review could not be saved: {error}"));
        }
        return Err(RequestError::FormChanged(reason));
    }
    verify_selected_choices(current)?;
    if current.requires_field_selection() && !body["selectors"].is_array() {
        return Err("Select the fields to fill after inspecting the page again.".into());
    }
    let (prepared, omitted) = prepare_reviewed_fill(&current.preview, body)?;
    let mut phone_check = prepared.clone();
    if form_preview::has_phone_mapping(&phone_check) {
        let before = current.driver.current_url().map_err(|e| e.to_string())?;
        let controls = current.driver.page_controls();
        if current.driver.current_url().map_err(|e| e.to_string())? != before {
            return Err(
                "The application changed while checking its phone controls; inspect again".into(),
            );
        }
        if form_preview::guard_phone_country_picker(&mut phone_check, controls) {
            return Err("No fields were filled: the phone-country control needs manual review. Clear the phone answer and retry other fields, then enter the phone number in the visible browser after checking the selected country.".into());
        }
    }
    let mut replacements = form_preview::ReviewedReplacements::new();
    if let Some(items) = body.get("reviewed_replacements") {
        let items = items
            .as_array()
            .filter(|v| v.len() <= 20)
            .ok_or("Invalid replacement approvals")?;
        for item in items {
            let selector = item["selector"]
                .as_str()
                .ok_or("Invalid replacement field")?;
            let digest = item["digest"]
                .as_str()
                .filter(|v| {
                    v.len() == 64
                        && v.bytes()
                            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                })
                .ok_or("Invalid replacement digest")?;
            let field = prepared
                .schema
                .fields
                .iter()
                .find(|f| f.selector == selector)
                .ok_or("Unknown replacement field")?;
            if item["reviewed"].as_bool() != Some(true)
                || field.sensitive
                || prepared.model_review_selectors.contains(selector)
                || !matches!(
                    field.field_type,
                    waypoint_applications::form_mapping::FormFieldType::Select { .. }
                        | waypoint_applications::form_mapping::FormFieldType::Number { .. }
                        | waypoint_applications::form_mapping::FormFieldType::Text
                        | waypoint_applications::form_mapping::FormFieldType::Email
                        | waypoint_applications::form_mapping::FormFieldType::TextArea
                        | waypoint_applications::form_mapping::FormFieldType::Date
                        | waypoint_applications::form_mapping::FormFieldType::Month
                        | waypoint_applications::form_mapping::FormFieldType::Time
                        | waypoint_applications::form_mapping::FormFieldType::DateTimeLocal
                        | waypoint_applications::form_mapping::FormFieldType::MultiSelect { .. }
                        | waypoint_applications::form_mapping::FormFieldType::Radio { .. }
                        | waypoint_applications::form_mapping::FormFieldType::Checkbox
                )
                || !prepared
                    .suggestions
                    .iter()
                    .any(|m| m.field_selector == selector)
                || replacements
                    .insert(selector.to_owned(), digest.to_owned())
                    .is_some()
            {
                return Err("Replacement approval must identify a reviewed, selected field".into());
            }
        }
    }
    let mut requested_fields = form_preview::requested_field_records(&prepared)?;
    attach_answer_provenance(ws, current, body, &mut requested_fields)?;
    let intent = IntentId::new(format!("prefill-{}", current.id)).map_err(|e| e.to_string())?;
    let grant_id = GrantId::new(random_id()?).map_err(|e| e.to_string())?;
    let mut grant = ApprovalGrant {
        id: grant_id,
        intent_id: IntentId::new(intent.as_str()).map_err(|e| e.to_string())?,
        bound_payload_sha256: form_preview::fill_payload_digest(&prepared, &replacements)?,
        profile_revision: 0,
        packet_sha256: Sha256Digest::of(&profile.to_string()),
        form_schema_sha256: Sha256Digest::of(&current.preview.schema.schema_hash_input()),
        destination_origin: current.preview.schema.origin.clone(),
        operation: GrantOperation::Prefill,
        nonce: current.id.clone(),
        explicit_user_gesture: true,
        consumed: false,
        expired: false,
    };
    let mut current = session.take().ok_or("Form session expired")?;
    if current.created.elapsed() > current.ttl {
        return Err("Form session expired; inspect it again".into());
    }
    let original_preview = current.preview.clone();
    if omitted {
        if let Err(error) =
            ws.mark_manual_review(&current.job_id, "Application needs manual review", now())
        {
            *session = Some(current);
            return Err(error.to_string().into());
        }
        current
            .preview
            .manual_review
            .push("Some suggested fields were left for manual review".into());
    }
    current.preview.suggestions = prepared.suggestions;
    form_preview::refresh_required_review(&mut current.preview);
    if let Err(error) = form_preview::preflight_existing_values(
        &mut current.driver,
        &current.preview,
        intent.as_str(),
        &replacements,
    ) {
        let review_error = ws
            .mark_manual_review(
                &current.job_id,
                "Existing form value needs manual review",
                now(),
            )
            .err();
        current.preview = original_preview;
        current.created = Instant::now();
        *session = Some(current);
        let note = review_error
            .map(|e| format!(" The manual-review flag could not be saved: {e}."))
            .unwrap_or_default();
        return Err(format!("No fields were filled because an existing value needs review: {error}. Unselect that field or inspect the browser. For supported fields, you can review a replacement in this panel, then retry.{note}").into());
    }
    if current.record.is_none() {
        match required_attempt_record(ws, &current.job_id) {
            Ok(record) => current.record = Some(record),
            Err(error) => {
                let review_error = ws
                    .mark_manual_review(
                        &current.job_id,
                        "Application record could not be created; no fields were filled",
                        now(),
                    )
                    .err();
                current.preview = original_preview;
                *session = Some(current);
                let note = review_error
                    .map(|e| format!(" The manual-review flag could not be saved: {e}."))
                    .unwrap_or_default();
                return Err(format!("No fields were filled because the attempt record could not be created: {error}. The review session remains open.{note}").into());
            }
        }
    }
    let mut requested_answer_file = None;
    if let Some(record) = &mut current.record {
        let requested = json!({"type":"fields_requested","time":now(),"origin":current.preview.schema.origin,"answers":current.preview.suggestions,"reviewed_replacements":replacements,"fields":requested_fields,"note":"These are requested answers, not proof that the fields were filled or submitted."});
        let saved = record.requested_answers(&requested).and_then(|path| {
            let mut event = requested;
            event["answer_file"] = json!(path);
            record.event(event)?;
            requested_answer_file = Some(path);
            Ok(())
        });
        if let Err(error) = saved {
            let review_error = ws
                .mark_manual_review(
                    &current.job_id,
                    "Application record could not be written; no fields were filled",
                    now(),
                )
                .err();
            current.preview = original_preview;
            *session = Some(current);
            let note = review_error
                .map(|e| format!(" The manual-review flag could not be saved: {e}."))
                .unwrap_or_default();
            return Err(format!("No fields were filled because the attempt record could not be written: {error}. The review session remains open.{note}").into());
        }
    }
    let entry_url = current
        .driver
        .with_review_timeout(|driver| driver.current_url())
        .ok();
    let network_before = match current
        .driver
        .with_review_timeout(|driver| driver.observed_non_read_requests())
    {
        Ok(count) => Some(count),
        Err(_) => {
            let reason = "Network observation was unavailable before filling. Smart Jobseeker did not fill fields; the site may have sent requests. Check the employer site before retrying.";
            let record_error = current.record.as_mut().and_then(|record| {
                record.event(json!({"type":"fill_network_preflight_unavailable","time":now(),"note":reason})).err()
            });
            let review_error = ws.mark_manual_review(&current.job_id, reason, now()).err();
            current.preview = original_preview;
            current.created = Instant::now();
            *session = Some(current);
            let mut note = String::new();
            if let Some(error) = record_error {
                note.push_str(&format!(" The attempt event could not be saved: {error}."));
            }
            if let Some(error) = review_error {
                note.push_str(&format!(
                    " The manual-review flag could not be saved: {error}."
                ));
            }
            return Err(format!(
                "No fields were filled because network observation was unavailable: {reason}{note}"
            )
            .into());
        }
    };
    current.filled = true;
    current.fill_attempted = true;
    let mut completed = Vec::new();
    let result = form_preview::apply_reviewed_text_fields_with_replacements(
        ws,
        &current.job_id,
        &mut current.driver,
        &current.url,
        (
            &current.preview,
            &replacements,
            current.listing_binding.as_ref(),
        ),
        &mut grant,
        form_preview::FillContext {
            intent: &intent,
            packet_digest: &current.profile_digest,
            source_reviewed: true,
            timestamp: now(),
            completed: &mut completed,
        },
    );
    merge_completed_selectors(&mut current.completed_selectors, &completed);
    let network_after = current
        .driver
        .with_review_timeout(|driver| driver.observed_non_read_requests())
        .ok();
    let network_observation = match (
        &result,
        classify_fill_network_observation(network_before, network_after),
    ) {
        (Err(form_preview::FillError::Network { observed: true }), _) => {
            FillNetworkObservation::Observed
        }
        (Err(form_preview::FillError::Network { .. }), FillNetworkObservation::NoneObserved) => {
            FillNetworkObservation::Unavailable
        }
        (_, observation) => observation,
    };
    *network_uncertain = network_observation != FillNetworkObservation::NoneObserved;
    let observed_request = network_observation == FillNetworkObservation::Observed;
    let network_unavailable = network_observation == FillNetworkObservation::Unavailable;
    let mut network_record_error = None;
    let network_warning = match network_observation {
        FillNetworkObservation::Observed => Some(("non_read_request_observed_during_fill", "The browser observed a non-GET/HEAD request or outgoing WebSocket frame during filling. It may be unrelated; its purpose and delivery are unknown. Check the employer site before retrying. Other requests or transports may not have been observed.")),
        FillNetworkObservation::Unavailable => Some(("fill_network_observation_unavailable", "Network observation was unavailable during filling. Requests may have occurred; check the employer site before retrying.")),
        FillNetworkObservation::NoneObserved => None,
    };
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
    let mut attachment_changed = false;
    for (selector, paths) in current_attachment_groups(&current.attachments, &current.id) {
        if !staged_attachments_unchanged(&current.attachments, &current.id, &selector)
            || current
                .driver
                .verify_local_files(&selector, &paths)
                .is_err()
        {
            attachment_changed = true;
            current.preview.manual_review.push(format!(
                "Attachment at {selector} could not be verified after filling; inspect it manually"
            ));
            if let Some(record) = &mut current.record {
                let _ = record.event(json!({"type":"attachment_verification_failed","time":now(),"selector":selector}));
            }
        }
    }
    let filled = match result {
        Ok(count) => count,
        Err(error) => {
            let changed = matches!(
                error,
                form_preview::FillError::FormChanged { .. }
                    | form_preview::FillError::QuestionsAdded(..)
            );
            let invalidated = matches!(error, form_preview::FillError::ReviewInvalidated(_));
            let message = error.to_string();
            // The grant is already spent. This candidate only permits a new
            // inspection. Any uncertainty leaves the ordinary manual path.
            let added = if let (
                form_preview::FillError::QuestionsAdded(live, hidden_required),
                Some(url),
                Some(count),
            ) = (error, entry_url, network_before)
            {
                !*network_uncertain
                    && current.record.is_some()
                    && current.attachments.is_empty()
                    && current.selected_choices.is_empty()
                    && current.pending_choice_visual.is_none()
                    && completed.iter().all(|row| row["verified"] == true)
                    && completed.iter().any(|row| row["already_matching"] != true)
                    && current.driver.with_review_timeout(|driver| {
                        driver.offer_review_extension(*live, hidden_required, url, count)
                    })
            } else {
                false
            };
            let error = message;
            let mut outcome_error = None;
            let mut capture_incomplete = false;
            if let Some(record) = &mut current.record {
                let outcome = json!({"type":"fill_incomplete","time":now(),"answer_file":requested_answer_file,"error":error,"completed_commands":completed,"note":"These are attempted field actions or values that already matched. The verified flag records immediate readback only; values may have changed later. This does not prove submission."});
                if let Err(problem) = record.incomplete_fill(outcome, now()) {
                    outcome_error = Some(problem);
                }
                let viewport = current
                    .driver
                    .screenshot_base64()
                    .map_err(|error| error.to_string());
                match record.failure_viewport(viewport, now()) {
                    Ok(incomplete) => capture_incomplete = incomplete,
                    Err(problem) => {
                        capture_incomplete = true;
                        outcome_error.get_or_insert(problem);
                    }
                }
                if let Err(capture_error) =
                    attempt_record::capture_page(&mut current.driver, record, now())
                {
                    capture_incomplete = true;
                    if let Err(problem) = record.event(
                        json!({"type":"capture_incomplete","time":now(),"error":capture_error}),
                    ) {
                        outcome_error.get_or_insert(problem);
                    }
                }
            }
            let review_error = ws
                .mark_manual_review(&current.job_id, "Application needs manual review", now())
                .err();
            let offer = added
                && review_error.is_none()
                && outcome_error.is_none()
                && !capture_incomplete
                && crate::form_links::retained_answers_match(
                    &mut current.driver,
                    &current.preview,
                    &current.completed_selectors,
                );
            if !offer {
                current.driver.take_review_extension();
            }
            current.created = Instant::now();
            *session = Some(current);
            let flag_note = review_error
                .map(|e| format!(" The manual-review flag could not be saved: {e}."))
                .unwrap_or_default();
            let attachment_note = if attachment_changed {
                " An attachment could not be verified; check it manually."
            } else {
                ""
            };
            let network_note = if observed_request {
                " A non-GET/HEAD request or outgoing WebSocket frame was observed during filling; its purpose and delivery are unknown. Check the employer site before retrying."
            } else if network_unavailable {
                " Network observation was unavailable during filling; requests may have occurred. Check the employer site before retrying."
            } else {
                ""
            };
            let network_record_note = network_record_error
                .as_ref()
                .map(|error| {
                    format!(" The network observation could not be fully recorded: {error}.")
                })
                .unwrap_or_default();
            let outcome_note = outcome_error
                .map(|e| format!(" The attempt record could not be fully updated: {e}."))
                .unwrap_or_default();
            let capture_note = if capture_incomplete {
                " Screenshots could not all be captured or saved; inspect the form manually."
            } else {
                ""
            };
            let progress = match completed.len() {
                0 => "Autofill stopped before any field was verified.".to_owned(),
                1 => "Autofill stopped after checking one field.".to_owned(),
                count => format!("Autofill stopped after checking {count} fields."),
            };
            let message = format!(
                "{progress} {error}. Check the current values before continuing.{attachment_note}{network_note}{network_record_note}{flag_note}{outcome_note}{capture_note}"
            );
            return Err(if invalidated {
                RequestError::FillReviewInvalidated(message)
            } else if offer {
                RequestError::QuestionsAdded(message)
            } else if changed {
                RequestError::FormChanged(message)
            } else {
                message.into()
            });
        }
    };
    let already_matching = completed
        .iter()
        .filter(|item| item["already_matching"] == true)
        .count();
    let entered = filled.saturating_sub(already_matching);
    if let Some(error) = network_record_error {
        current.created = Instant::now();
        *session = Some(current);
        return Err(format!("Fields may have been filled; {} The review status or record could not be saved: {error}. Check the employer site before retrying.", if observed_request { "A non-GET/HEAD request or outgoing WebSocket frame was observed." } else { "Network observation was unavailable during filling; requests may have occurred." }).into());
    }
    if verify_selected_choices(&mut current).is_err() {
        let reason =
            "A previously selected choice changed after filling; inspect the form manually";
        current.preview.manual_review.push(reason.into());
        let recorded = current.record.as_mut().is_some_and(|record| {
            record
                .event(
                    json!({"type":"custom_choice_verification_failed","time":now(),"note":reason}),
                )
                .is_ok()
        });
        let review = ws.mark_manual_review(&current.job_id, reason, now());
        current.created = Instant::now();
        *session = Some(current);
        if !recorded || review.is_err() {
            return Err(
                format!("{reason}. The review status or record could not be saved.").into(),
            );
        }
        return Err(reason.into());
    }
    if let Some(record) = &mut current.record {
        if let Err(error) = record.answer_outcome(json!({"type":"fill_commands_verified","time":now(),"answer_file":requested_answer_file,"completed_commands":completed,"note":"All requested fields matched when checked after prefill. Some may already have matched; the site may change values later. This does not prove submission."})) {
            let status_error = record.status("manual_review", now()).err();
            let review_error = ws.mark_manual_review(&current.job_id, "Application record could not be written after filling", now()).err();
            current.created = Instant::now();
            *session = Some(current);
            let detail = status_error.or_else(|| review_error.map(|e| e.to_string())).map(|e| format!(" The review status could not be saved: {e}.")).unwrap_or_default();
            return Err(format!("Fields were filled, but their completion could not be recorded: {error}. Inspect the open browser manually.{detail}").into());
        }
    }
    let screenshot = match current.driver.screenshot_base64() {
        Ok(image) => image,
        Err(error) => {
            let record_error = current.record.as_mut().and_then(|record| {
                let event_error = record.event(json!({"type":"fill_screenshot_failed","time":now(),"note":"The review screenshot was unavailable; inspect the live form manually."})).err();
                let status_error = record.status("manual_review", now()).err();
                event_error.or(status_error)
            });
            let review_error = ws
                .mark_manual_review(&current.job_id, "Application needs manual review", now())
                .err();
            current.created = Instant::now();
            *session = Some(current);
            let flag_note = review_error
                .map(|e| format!(" The manual-review flag could not be saved: {e}."))
                .unwrap_or_default();
            let record_note = record_error
                .map(|e| format!(" The screenshot failure could not be recorded: {e}."))
                .unwrap_or_default();
            return Err(format!(
                "Fields were filled, but the review screenshot failed: {error}.{flag_note}{record_note} Inspect the open browser manually."
            ).into());
        }
    };
    if let Some(record) = &mut current.record {
        if let Err(error) = record
            .screenshot_with_name(&screenshot)
            .and_then(|name| {
                record.event(json!({"type":"fields_filled","time":now(),"count":filled,"entered_count":entered,"already_matching_count":already_matching,"screenshot":format!("screenshots/{name}")}))
            })
            .and_then(|_| attempt_record::capture_page(&mut current.driver, record, now()))
        {
            let guidance = attempt_record::capture_failure_guidance(&error);
            let _ = record
                .event(json!({"type":"capture_incomplete","time":now(),"error":error}));
            current
                .preview
                .manual_review
                .push("Attempt screenshot capture was incomplete".into());
            if let Some(guidance) = guidance {
                current.preview.manual_review.push(guidance.into());
            }
        }
    }
    if let Err(error) = ws.mark_manual_review(
        &current.job_id,
        "Visual inspection and user review required",
        now(),
    ) {
        current.created = Instant::now();
        *session = Some(current);
        return Err(format!("Fields were filled, but the review flag could not be saved: {error}. Inspect the form manually.").into());
    }
    if let Some(record) = &mut current.record {
        if let Err(error) = record.status("manual_review", now()) {
            current.created = Instant::now();
            *session = Some(current);
            return Err(format!("Fields were filled, but the attempt status could not be saved: {error}. Inspect the form manually.").into());
        }
    }
    current.preview.manual_review.push("Visual verification and user review are required; model observations may be incomplete or wrong".into());
    current.created = Instant::now();
    let (filled_fields, required_not_filled) = form_preview::fill_coverage(&current.preview);
    json_reply(
        stream,
        "200 OK",
        json!({"filled":filled,"entered":entered,"already_matching":already_matching,"filled_fields":filled_fields,"completed_selectors":current.completed_selectors,"required_not_filled":required_not_filled,"screenshot":screenshot,"manual_review":current.preview.manual_review,"non_read_request_observed":observed_request,"network_observation_unavailable":network_unavailable,"expires_in_seconds":remaining_session_seconds(current.ttl,current.created.elapsed())}),
    );
    *session = Some(current);

    Ok(())
}
