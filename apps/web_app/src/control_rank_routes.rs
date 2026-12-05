//! HTTP owner for read-only form control ranking and location.

use crate::{
    control_rank, current_attachment_groups, form_admission_id, form_preview, json_reply,
    model_preferences, now, request_error::RequestError, staged_attachments_unchanged,
    ReviewSession,
};
use serde_json::{json, Value};
use std::{
    io::Write,
    time::{Duration, Instant},
};
use waypoint_workspace::Workspace;

/// Dispatches control-ranking and location POST requests for `path`.
/// Uses `ws` and the current `session` to qualify their results.
/// Returns None when the path belongs to another owner.
/// # Errors
/// Reports unavailable or stale reviews, invalid scopes, location and evidence failures.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let result = match path {
        "/api/form/control-rank-pending" => control_rank::pending().map_err(RequestError::from),
        "/api/form/control-rank-start" => start(ws, session, body),
        "/api/form/control-rank-status" => status(ws, session, body),
        "/api/form/control-focus" => focus(ws, session, body),
        _ => return None,
    };
    Some(result.map(|value| json_reply(stream, "200 OK", value)))
}

/// Starts ranking the buttons in the current review selected by `body`.
/// Returns the task ID after its owner accepts the captured page snapshot.
/// # Errors
/// Rejects unavailable reviews, inspection failure or an occupied worker.
fn start(
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let id = body["session_id"].as_str().ok_or("missing session")?;
    let task_id = form_admission_id(
        body,
        control_rank::ADMISSION_PREFIX,
        "Invalid control ranking request ID",
    )?;
    let current = session
        .as_mut()
        .filter(|s| s.id == id && s.created.elapsed() <= s.ttl)
        .ok_or("Form session expired")?;
    let (controls, digest, context) = control_rank::snapshot_with_context(&mut current.driver)?;
    control_rank::start(
        task_id.clone(),
        current.id.clone(),
        controls,
        digest,
        context,
        || model_preferences::ModelSelection::configured(ws),
    )?;
    current.created = Instant::now();
    Ok(json!({"task_id":task_id}))
}

/// Collects the task ID and optional review ID from `body`, rechecks the
/// page before returning completed advice and records stale evidence in `ws`.
/// The internal snapshot digest is retained for subsequent location, not returned.
/// # Errors
/// Rejects unavailable, malformed or mismatched tasks and failed workspace updates.
fn status(
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    let mut result = if let Some(scope) = body.get("session_id") {
        let scope = scope
            .as_str()
            .filter(|value| !value.trim().is_empty())
            .ok_or("The control advice needs its review session")?;
        control_rank::poll_for_session(id, scope)?
    } else {
        if id.starts_with(control_rank::ADMISSION_PREFIX) {
            return Err("The control advice needs its review session".into());
        }
        control_rank::poll(id)?
    };
    if matches!(result["status"].as_str(), Some("running" | "complete")) {
        let current = session.as_mut().filter(|s| {
            Some(s.id.as_str()) == result["session_id"].as_str() && s.created.elapsed() <= s.ttl
        });
        if let Some(current) = current {
            current.created = Instant::now();
            if result["status"] == "complete" {
                let fresh = control_rank::snapshot(&mut current.driver);
                if fresh.as_ref().ok().map(|(_, digest)| digest.as_str())
                    != result["snapshot_digest"].as_str()
                {
                    let reason = "Application page changed during control advice";
                    ws.mark_manual_review(&current.job_id, reason, now())
                        .map_err(|e| e.to_string())?;
                    if !current
                        .preview
                        .manual_review
                        .iter()
                        .any(|item| item == reason)
                    {
                        current.preview.manual_review.push(reason.into());
                    }
                    let record_failed = current.record.as_mut().is_some_and(|record| record.event(json!({"type":"control_advice_stale","time":now(),"task_id":id,"note":"The page changed or could not be rechecked; no advice was returned."})).is_err());
                    let error = if record_failed {
                        "The page changed or could not be rechecked; the attempt record could not be updated"
                    } else {
                        "The page changed or could not be rechecked; inspect it again"
                    };
                    result = json!({"status":"failed","session_id":current.id,"error":error});
                }
            }
        } else if result["status"] == "complete" {
            result = json!({"status":"failed","session_id":result["session_id"],"error":"The review session ended or changed; inspect the page again"});
        } else {
            result["session_unavailable"] = json!(true);
        }
    }
    if result["status"] != "running" {
        control_rank::complete(id, result.clone())?;
    }
    if let Some(object) = result.as_object_mut() {
        object.remove("snapshot_digest");
    }
    Ok(result)
}

/// Scrolls the ranked control selected by `body` into view without clicking it.
/// Returns a screenshot and verification summary for filled fields and attachments.
/// The live `session` and `ws` retain manual-review reasons and attempt evidence.
/// # Errors
/// Rejects missing or stale advice and reports location or capture failures.
fn focus(
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let task_id = body["task_id"].as_str().ok_or("missing task id")?;
    let index = body["index"]
        .as_u64()
        .and_then(|value| usize::try_from(value).ok())
        .filter(|value| *value < 30)
        .ok_or("Invalid control index")?;
    let advice = control_rank::poll(task_id)?;
    if advice["status"] != "complete" {
        return Err("Control advice is not available; inspect the page again".into());
    }
    let current = session
        .as_mut()
        .filter(|s| {
            Some(s.id.as_str()) == advice["session_id"].as_str() && s.created.elapsed() <= s.ttl
        })
        .ok_or("Form session expired")?;
    let selector = advice["controls"]["controls"][index]["selector"]
        .as_str()
        .filter(|selector| !selector.is_empty() && selector.len() <= 4096)
        .ok_or("Control is unavailable; inspect again")?
        .to_owned();
    let digest = advice["snapshot_digest"]
        .as_str()
        .ok_or("Control snapshot is unavailable")?;
    let current_snapshot = control_rank::snapshot(&mut current.driver);
    if current_snapshot
        .as_ref()
        .ok()
        .map(|(_, value)| value.as_str())
        != Some(digest)
    {
        ws.mark_manual_review(
            &current.job_id,
            "Application page changed before locating a control",
            now(),
        )
        .map_err(|e| e.to_string())?;
        current
            .preview
            .manual_review
            .push("Application page changed before locating a control".into());
        return Err("The page changed or could not be rechecked; inspect it again".into());
    }
    if let Err(error) = current.driver.scroll_field_into_view(&selector) {
        ws.mark_manual_review(
            &current.job_id,
            "Control location failed; inspect the form manually",
            now(),
        )
        .map_err(|e| e.to_string())?;
        current
            .preview
            .manual_review
            .push("Control location failed; inspect the form manually".into());
        return Err(format!("Could not locate the control; inspect the live form: {error}").into());
    }
    let check = current.completed_selectors.first().map(|first| {
        current.driver.with_review_timeout(|driver| {
            form_preview::verify_completed_fields(
                driver,
                &current.preview,
                &current.completed_selectors,
                first,
            )
        })
    });
    let relevant = current_attachment_groups(&current.attachments, &current.id);
    let total_attachments: usize = relevant.iter().map(|(_, paths)| paths.len()).sum();
    let (mut checked_attachments, mut failed_attachments) = (0usize, 0usize);
    let started = Instant::now();
    for (selector, paths) in relevant.iter().take(8) {
        if started.elapsed() >= Duration::from_secs(4) {
            break;
        }
        checked_attachments += paths.len();
        if !staged_attachments_unchanged(&current.attachments, &current.id, selector)
            || current
                .driver
                .with_review_timeout(|driver| driver.verify_local_files(selector, paths))
                .is_err()
        {
            failed_attachments += paths.len();
        }
    }
    let unverified_attachments = total_attachments.saturating_sub(checked_attachments);
    let screenshot = match current
        .driver
        .with_review_timeout(|driver| driver.screenshot_base64())
    {
        Ok(image) => image,
        Err(error) => {
            ws.mark_manual_review(
                &current.job_id,
                "Control location screenshot unavailable",
                now(),
            )
            .map_err(|e| e.to_string())?;
            current
                .preview
                .manual_review
                .push("Control location screenshot unavailable".into());
            return Err(format!("The control was scrolled, but the screenshot failed; inspect the live form: {error}").into());
        }
    };
    let after = control_rank::snapshot(&mut current.driver);
    let same = after.as_ref().ok().map(|(_, value)| value.as_str()) == Some(digest);
    let needs_review = !same
        || failed_attachments > 0
        || unverified_attachments > 0
        || check
            .as_ref()
            .is_some_and(|value| !value.failed_labels.is_empty() || value.unverified > 0);
    if needs_review {
        let reason =
            "Application changed or filled fields could not be verified after locating a control";
        ws.mark_manual_review(&current.job_id, reason, now())
            .map_err(|e| e.to_string())?;
        if !current
            .preview
            .manual_review
            .iter()
            .any(|item| item == reason)
        {
            current.preview.manual_review.push(reason.into());
        }
    }
    let saved = current.record.as_mut().is_some_and(|record| record.screenshot_with_name(&screenshot).and_then(|name| record.event(json!({"type":"control_focus_capture","time":now(),"task_id":task_id,"index":index,"page_unchanged":same,"filled_verified":check.as_ref().map(|value| value.verified),"filled_unverified":check.as_ref().map(|value| value.unverified),"failed_fields":check.as_ref().map(|value| &value.failed_labels),"failed_details":check.as_ref().map(|value| &value.failed_details),"failed_attachments":failed_attachments,"unverified_attachments":unverified_attachments,"screenshot":format!("screenshots/{name}"),"note":"Scrolled only; no control was clicked."}))).is_ok());
    current.created = Instant::now();
    Ok(
        json!({"screenshot":screenshot,"record_saved":saved,"page_unchanged":same,"verified_count":check.as_ref().map_or(0, |value| value.verified),"unverified_count":check.as_ref().map_or(0, |value| value.unverified),"failed_fields":check.as_ref().map_or_else(Vec::new, |value| value.failed_labels.clone()),"failed_details":check.as_ref().map_or_else(Vec::new, |value| value.failed_details.clone()),"failed_attachments":failed_attachments,"unverified_attachments":unverified_attachments}),
    )
}
