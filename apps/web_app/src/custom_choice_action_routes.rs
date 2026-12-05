//! HTTP admission and collection of explicitly reviewed custom choice actions.

use crate::{
    check_choice_page, choice_attachments_verified, choice_field_scope, choice_option_scope,
    choice_scroll_down, control_vision, custom_choice_action, custom_choice_snapshot,
    form_admission_id, form_destination_current, form_links, form_preview, json_reply, now,
    random_id, request_error::RequestError, require_duplicate_index_ready, ReviewSession,
};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_applications::driver::BrowserDriver;
use waypoint_domain::{ApplicationState, Sha256Digest};
use waypoint_workspace::Workspace;

/// Dispatches a custom choice action or status request using the decoded
/// `body`, `path`, workspace `ws` and active `session`. Returns `None` for
/// other routes, otherwise writes the endpoint response.
///
/// # Errors
/// Rejects incomplete review evidence, stale page state and mismatched tasks.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &mut Workspace,
    session: &mut Option<ReviewSession>,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let result = match path {
        "/api/form/custom-choice-open"
        | "/api/form/custom-choice-select"
        | "/api/form/custom-choice-scroll" => start(ws, session, path, body),
        "/api/form/custom-choice-action-pending" => {
            custom_choice_action::pending().map_err(RequestError::from)
        }
        "/api/form/custom-choice-action-status" => status(ws, session, body),
        _ => return None,
    };
    Some(result.map(|value| json_reply(stream, "200 OK", value)))
}

/// Admits the reviewed choice action identified by `path` and `body` after
/// qualifying the live `session` against the job and saved evidence in `ws`.
/// Returns a task receipt and moves the active review to the action worker.
///
/// # Errors
/// Reports invalid approvals, stale captures, workspace failures or unavailable actions.
/// If worker admission fails, restores the session and retires the pending reason.
fn start(
    ws: &mut Workspace,
    session: &mut Option<ReviewSession>,
    path: &str,
    body: &Value,
) -> Result<Value, RequestError> {
    let selecting = path == "/api/form/custom-choice-select";
    let scrolling = path == "/api/form/custom-choice-scroll";
    let scroll = scrolling
        .then(|| choice_scroll_down(&body["direction"]))
        .transpose()?;
    if body["reviewed"] != true || body["source_reviewed"] != true {
        return Err("Review the destination and choice before interacting".into());
    }
    let id = body["session_id"].as_str().ok_or("missing session")?;
    let task_id = body["visual_task_id"]
        .as_str()
        .ok_or("missing visual review")?;
    let action_id = form_admission_id(
        body,
        custom_choice_action::ADMISSION_PREFIX,
        "Invalid choice action request ID",
    )?;
    // A stable admission requires the precise field/option, even if a legacy
    // consumer could infer it from the supplied visual review.
    let admission_digest = if action_id.starts_with(custom_choice_action::ADMISSION_PREFIX) {
        let scope = if selecting {
            let (_, selector, option) = choice_option_scope(body, "selector", "option")?;
            json!({"selector":selector,"option":option})
        } else {
            let (_, selector) = choice_field_scope(body, "selector")?;
            json!({"selector":selector,"scroll":scroll})
        };
        let digest = Sha256Digest::of(
            &json!({"path":path,"session":id,"visual_task":task_id,"scope":scope}).to_string(),
        )
        .as_str()
        .to_owned();
        if let Some(receipt) = custom_choice_action::replay_admission(&action_id, &digest)? {
            return Ok(receipt);
        }
        Some(digest)
    } else {
        if custom_choice_action::busy() {
            return Err("A choice action is already running".into());
        }
        None
    };
    let evidence = if selecting && (body.get("selector").is_some() || body.get("option").is_some())
    {
        let (_, selector, option) = choice_option_scope(body, "selector", "option")?;
        control_vision::poll_option(task_id, id, selector, option)?
    } else if !selecting && body.get("selector").is_some() {
        let (_, selector) = choice_field_scope(body, "selector")?;
        control_vision::poll_field(task_id, id, selector)?
    } else {
        control_vision::poll(task_id)?
    };
    if evidence["status"] != "complete"
        || evidence["choice"] != true
        || evidence["rank_task_id"]
            != if selecting {
                "custom-choice-option"
            } else {
                "custom-choice"
            }
        || evidence["comparison"] != "label_observed"
        || evidence["session_id"].as_str() != Some(id)
        || evidence["capture_saved"] != true
        || evidence["result_saved"] != true
        || evidence["pending_finished"] != true
        || evidence["action_consumed"] == true
    {
        return Err("A saved, current choice visual review is required".into());
    }
    let selector = evidence["selector"]
        .as_str()
        .ok_or("Choice selector unavailable")?
        .to_owned();
    let current = session
        .as_mut()
        .filter(|s| s.id == id && s.created.elapsed() <= s.ttl)
        .ok_or("Form session expired")?;
    if ws
        .has_duplicate_hold(&current.job_id)
        .map_err(|error| error.to_string())?
    {
        return Err(
            "Review possible duplicate jobs before interacting with this application".into(),
        );
    }
    require_duplicate_index_ready(ws)?;
    let job = ws
        .job(&current.job_id)
        .map_err(|error| error.to_string())?
        .ok_or("Job not found")?;
    if !matches!(
        job.state,
        ApplicationState::Shortlisted | ApplicationState::Prepared
    ) || !form_destination_current(ws, &job, &current.url, current.listing_binding.as_ref())?
    {
        return Err("Job or destination changed; inspect again".into());
    }
    let profile: Value = match ws.candidate_profile().map_err(|error| error.to_string())? {
        Some(profile) => serde_json::from_str(&profile).map_err(|_| "stored profile is invalid")?,
        None => json!({}),
    };
    if Sha256Digest::of(&profile.to_string()) != current.profile_digest {
        return Err("Profile changed; inspect the current page again".into());
    }
    check_choice_page(current)?;
    if let Some(first) = current.completed_selectors.first().cloned() {
        let check = current.driver.with_review_timeout(|driver| {
            form_preview::verify_completed_fields(
                driver,
                &current.preview,
                &current.completed_selectors,
                &first,
            )
        });
        if !check.selected_retained || !check.failed_labels.is_empty() || check.unverified != 0 {
            if let Some(detail) = check.failed_details.first() {
                return Err(format!("A previously filled field needs review: {detail}").into());
            }
            return Err(
                "Previously filled fields changed or could not be checked; inspect again".into(),
            );
        }
    }
    if !choice_attachments_verified(current) {
        ws.mark_manual_review(
            &current.job_id,
            "Previously attached files changed or could not be verified",
            now(),
        )
        .map_err(|error| error.to_string())?;
        return Err(
            "Previously attached files changed or could not be checked. Close this review, inspect the form again and reattach the documents. Unsaved site changes may be lost."
                .into(),
        );
    }
    let live = current
        .driver
        .inspect_current()
        .map_err(|error| error.to_string())?;
    form_links::check_job_and_destination(
        &job.source,
        &live.origin,
        waypoint_policy::Operation::Prefill,
    )?;
    let (choices, before) = custom_choice_snapshot(&mut current.driver)?;
    let matches: Vec<_> = choices
        .choices
        .iter()
        .filter(|choice| choice.selector == selector)
        .collect();
    if matches.len() != 1 {
        return Err("Choice changed; inspect again".into());
    }
    let option = if selecting {
        let value = evidence["label"]
            .as_str()
            .ok_or("Option evidence missing")?;
        if current.selected_choices.len() >= 30
            && !current
                .selected_choices
                .iter()
                .any(|(previous, _)| previous == &selector)
        {
            return Err("This section has reached the limit for tracked custom choices; inspect it manually".into());
        }
        if !matches[0].expanded
            || matches[0]
                .options
                .iter()
                .filter(|option| option.as_str() == value)
                .count()
                != 1
        {
            return Err("Choice option changed; inspect again".into());
        }
        Some(value.to_owned())
    } else {
        if matches[0].expanded != scrolling
            || evidence["label"].as_str() != Some(matches[0].label.as_str())
        {
            return Err("Choice changed or is already open; inspect again".into());
        }
        None
    };
    let image = current
        .driver
        .with_review_timeout(|driver| {
            if selecting {
                driver.screenshot_custom_choice_option(&selector, option.as_deref().unwrap_or(""))
            } else {
                driver.screenshot_field_context(&selector)
            }
        })
        .map_err(|error| error.to_string())?;
    let after = custom_choice_snapshot(&mut current.driver)?.1;
    if !control_vision::capture_is_current(
        evidence["snapshot_digest"].as_str(),
        Some(&before),
        Some(&after),
        evidence["image_hash"].as_str(),
        Some(&image),
    ) {
        return Err("Choice or visual evidence changed; inspect again".into());
    }
    if let Some(down) = scroll {
        if !current
            .driver
            .with_review_timeout(|driver| driver.custom_choice_scroll_available(&selector, down))
            .map_err(|error| error.to_string())?
        {
            return Err("The choice list is already at that boundary".into());
        }
    }
    let record = current
        .record
        .as_mut()
        .ok_or("A disk-backed application record is required before interacting with a choice")?;
    record.event(json!({"type":"custom_choice_action_requested","time":now(),"selector":selector,"option":option,"scroll_down":scroll,"visual_task_id":task_id,"note":"Explicitly reviewed; no submission authorized."}))?;
    control_vision::consume_choice_evidence(task_id)?;
    let grant_id = random_id()?;
    let payload = json!({"action":if selecting {"select_custom_choice"} else if scrolling {"scroll_custom_choice"} else {"open_custom_choice"},"selector":selector,"option":option,"scroll_down":scroll,"snapshot_digest":before,"visual_task_id":task_id}).to_string();
    ws.record_consumed_prefill_grant(&waypoint_store::prefill_grants::PrefillGrantRecord {
        id: grant_id.clone(),
        job_id: current.job_id.as_str().into(),
        intent_id: format!("choice-{grant_id}"),
        payload_hash: Sha256Digest::of(&payload).as_str().into(),
        profile_hash: current.profile_digest.as_str().into(),
        schema_hash: Sha256Digest::of(&live.schema.schema_hash_input())
            .as_str()
            .into(),
        destination: live.origin,
        created_at: now(),
    })
    .map_err(|error| error.to_string())?;
    let revision = custom_choice_action::begin_pending(ws, &current.job_id, &action_id)?;
    let current = session.take().ok_or("Form session expired")?;
    if let Err((current, error)) = custom_choice_action::start(
        action_id.clone(),
        current,
        selector,
        option,
        scroll,
        revision,
        admission_digest,
    ) {
        let cleanup =
            custom_choice_action::finish_pending(ws, &current.job_id, &action_id, revision);
        *session = Some(*current);
        cleanup?;
        return Err(error.into());
    }
    Ok(json!({"task_id":action_id}))
}

/// Collects the action identified by `body`, updates pending review evidence
/// in `ws` and returns its status. Restores the returned `session` only when no
/// newer session has replaced it.
///
/// # Errors
/// Reports invalid task scope or failures to collect and persist its outcome.
fn status(
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing choice task")?;
    let option = body.get("option").is_some();
    let direction = body.get("direction");
    let scope = if option {
        if direction.is_some() {
            return Err("Choose a single choice action scope".into());
        }
        let (session, selector, option) = choice_option_scope(body, "selector", "option")?;
        Some(custom_choice_action::Scope {
            session,
            selector,
            option: Some(option),
            scroll: None,
        })
    } else if body.get("selector").is_some() || direction.is_some() {
        let (session, selector) = choice_field_scope(body, "selector")?;
        let scroll = direction.map(choice_scroll_down).transpose()?;
        Some(custom_choice_action::Scope {
            session,
            selector,
            option: None,
            scroll,
        })
    } else {
        None
    };
    if id.starts_with(custom_choice_action::ADMISSION_PREFIX) && scope.is_none() {
        return Err("Choice action status requires the original review and field scope".into());
    }
    let result = match custom_choice_action::poll(id, scope)? {
        custom_choice_action::Poll::Running => json!({"status":"running"}),
        custom_choice_action::Poll::Cached(value) => value,
        custom_choice_action::Poll::Lost(job, revision, binding) => {
            ws.mark_manual_review(&job, "Custom choice action outcome is uncertain", now())
                .map_err(|error| error.to_string())?;
            custom_choice_action::finish_pending(ws, &job, id, revision)?;
            let value = json!({"status":"uncertain","error":"The review session ended; inspect the application manually"});
            custom_choice_action::remember(id, binding, value.clone())?;
            value
        }
        custom_choice_action::Poll::Complete(returned, mut value, revision, binding) => {
            let job = returned.job_id.clone();
            if session.is_some() {
                ws.mark_manual_review(
                    &job,
                    "Custom choice session was replaced; inspect manually",
                    now(),
                )
                .map_err(|error| error.to_string())?;
                value = json!({"status":"uncertain","error":"The review session changed; inspect the application manually"});
                custom_choice_action::finish_pending(ws, &job, id, revision)?;
            } else {
                *session = Some(*returned);
                if value["status"] != "complete"
                    || value["record_saved"] != true
                    || value["previous_fields_verified"] != true
                {
                    let reason = if value["attachments_verified"] == false {
                        "Previously attached files changed or could not be verified"
                    } else {
                        "Custom choice action needs manual review"
                    };
                    ws.mark_manual_review(&job, reason, now())
                        .map_err(|error| error.to_string())?;
                }
            }
            custom_choice_action::remember(id, binding, value.clone())?;
            value
        }
    };
    Ok(result)
}
