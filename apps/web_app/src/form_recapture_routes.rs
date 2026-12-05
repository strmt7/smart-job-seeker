//! HTTP admission and settlement of existing application review recaptures.
use crate::{
    answer_task, application_check, candidate_task, choice_advice, control_rank, control_vision,
    custom_choice_action, form_capture_task, form_destination_current, form_links, form_task,
    job_capture, json_reply, link_rank, now, random_id, request_error::RequestError, visual_review,
    ReviewSession,
};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_domain::{ApplicationState, Sha256Digest};
use waypoint_workspace::Workspace;

/// Handles the recapture pending, start and status requests against `ws` and
/// the active `session`. Returns `None` for unrelated paths.
/// # Errors
/// Reports inadmissible starts or unavailable task/record evidence.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let value = match path {
        "/api/form/recapture-pending" => form_capture_task::pending().map_err(Into::into),
        "/api/form/recapture-start" => start(ws, session, body),
        "/api/form/recapture-status" => status(ws, session, body),
        _ => return None,
    };
    Some(value.map(|value| json_reply(stream, "200 OK", value)))
}

/// Admits a recapture of the requested active session only when its original
/// record, destination and task ownership still permit recapture.
/// Returns the task identity and restores the session if admission fails.
/// # Errors
/// Refuses missing, stale or busy sessions and reports record/task errors.
fn start(
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    if application_check::busy()
        || form_task::busy()
        || candidate_task::busy()
        || form_links::busy()
        || custom_choice_action::busy()
        || form_capture_task::busy()
        || job_capture::busy()
    {
        return Err("Finish the active browser operation before recapturing".into());
    }
    let requested = body["session_id"].as_str().ok_or("missing session")?;
    let current = session
        .as_ref()
        .filter(|current| current.id == requested && current.created.elapsed() <= current.ttl)
        .ok_or("Form session expired")?;
    if current.record.is_none() {
        return Err("There is no application record to capture yet".into());
    }
    let saved_job = ws
        .job(&current.job_id)
        .map_err(|e| e.to_string())?
        .ok_or("Job not found")?;
    if !matches!(
        saved_job.state,
        ApplicationState::Shortlisted | ApplicationState::Prepared
    ) || !form_destination_current(
        ws,
        &saved_job,
        &current.url,
        current.listing_binding.as_ref(),
    )? {
        return Err("Job or destination changed; inspect the application again".into());
    }
    if answer_task::pending_for_session(&current.id)
        || visual_review::pending_for_session(&current.id)
        || link_rank::pending_for_session(&current.id)?
        || current.pending_choice_visual.is_some()
        || [
            control_rank::pending()?,
            control_vision::pending()?,
            choice_advice::pending()?,
        ]
        .iter()
        .any(|pending| {
            pending["active"] == true && pending["session_id"].as_str() == Some(current.id.as_str())
        })
    {
        return Err("Finish or recover the pending form review before recapturing".into());
    }
    let job = current.job_id.clone();
    let id = random_id()?;
    let revision = form_capture_task::begin_pending(ws, &job, &id)?;
    let current = session.take().ok_or("Form session expired")?;
    if let Err((returned, error)) = form_capture_task::start(id.clone(), current, revision) {
        *session = Some(*returned);
        form_capture_task::finish_pending(ws, &job, &id, revision)?;
        return Err(error.into());
    }
    Ok(json!({"task_id":id}))
}

/// Collects the exact recapture task identified by `body`.
/// # Errors
/// Rejects missing task identity or unavailable settlement evidence.
fn status(
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    Ok(settle(ws, session, id)?)
}

/// Returns the current or retained outcome for recapture task `id`.
/// Restores its review session only if no different session took ownership,
/// and records uncertainty when live context or the durable receipt changed.
/// # Errors
/// Reports recapture worker/receipt access and required persistence failures.
pub(crate) fn settle(
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    id: &str,
) -> Result<Value, String> {
    let pending = form_capture_task::pending()?;
    let session_id = pending["session_id"].as_str().unwrap_or("").to_owned();
    let value = match form_capture_task::poll(id)? {
        form_capture_task::Poll::Running => json!({"status":"running"}),
        form_capture_task::Poll::Cached(value) => value,
        form_capture_task::Poll::Lost(job, revision) => {
            let saved = ws
                .mark_manual_review(&job, "Application recapture outcome is uncertain", now())
                .is_ok()
                && form_capture_task::finish_pending(ws, &job, id, revision).is_ok();
            let error = if saved {
                "The review session ended; inspect the application manually"
            } else {
                "The review session ended and the review status could not be fully saved; inspect the application manually"
            };
            let value = json!({"status":"uncertain","session_id":session_id,"job_id":job.as_str(),"error":error});
            form_capture_task::remember(id, value.clone())?;
            value
        }
        form_capture_task::Poll::Complete(mut returned, mut value, revision) => {
            let job = returned.job_id.clone();
            let context_current = ws.job(&job).ok().flatten().is_some_and(|current_job| {
                matches!(
                    current_job.state,
                    ApplicationState::Shortlisted | ApplicationState::Prepared
                ) && form_destination_current(
                    ws,
                    &current_job,
                    &returned.url,
                    returned.listing_binding.as_ref(),
                )
                .unwrap_or(false)
            }) && ws
                .candidate_profile()
                .ok()
                .and_then(|value| match value {
                    Some(profile) => serde_json::from_str::<Value>(&profile).ok(),
                    None => Some(json!({})),
                })
                .is_some_and(|profile| {
                    Sha256Digest::of(&profile.to_string()) == returned.profile_digest
                });
            let context_record_saved = returned.record.as_mut().is_some_and(|record| record.event(json!({"type":"user_recapture_context_checked","time":now(),"context_current":context_current,"note":"Context matching does not prove page correctness or submission."})).is_ok());
            value["context_current"] = json!(context_current);
            value["event_saved"] = json!(value["event_saved"] == true && context_record_saved);
            if !context_current {
                returned.preview.manual_review.push("Job, destination or profile changed during recapture; inspect the application again".into());
            }
            if session.is_some() {
                value = json!({"status":"uncertain","session_id":session_id,"job_id":job.as_str(),"error":"The review session changed; inspect the application manually"});
            } else {
                *session = Some(*returned);
            }
            if ws
                .mark_manual_review(&job, "Application needs manual review", now())
                .is_err()
                || form_capture_task::finish_pending(ws, &job, id, revision).is_err()
            {
                value = json!({"status":"uncertain","session_id":session_id,"job_id":job.as_str(),"error":"The capture finished but its review status could not be fully saved; inspect the application manually"});
            }
            form_capture_task::remember(id, value.clone())?;
            value
        }
    };
    Ok(value)
}
