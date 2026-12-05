//! Advisory link ranking HTTP admission and collection for the current review.
use crate::{
    form_admission_id, json_reply, link_rank, model_preferences, now, request_error::RequestError,
    ReviewSession,
};
use serde_json::{json, Value};
use std::{io::Write, time::Instant};
use waypoint_workspace::Workspace;

/// Handles link ranking start/status requests scoped to the current `session`.
/// Returns `None` for unrelated routes; does not navigate or submit.
/// # Errors
/// Reports stale sessions, mismatched ranking receipts and unavailable evidence.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let value = match path {
        "/api/form/link-rank-start" => start(ws, session, body),
        "/api/form/link-rank-status" => status(ws, session, body),
        _ => return None,
    };
    Some(value.map(|value| json_reply(stream, "200 OK", value)))
}

/// Admits a ranking of links already discovered in the exact live page.
/// Returns a task ID bound to the observed link/context digest.
/// # Errors
/// Refuses stale review or failed snapshot/task admission.
fn start(
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let id = body["session_id"].as_str().ok_or("missing session")?;
    let task_id = form_admission_id(
        body,
        link_rank::ADMISSION_PREFIX,
        "Invalid link ranking request ID",
    )?;
    let current = session
        .as_mut()
        .filter(|s| s.id == id && s.created.elapsed() <= s.ttl)
        .ok_or("Form session expired")?;
    let (context, links, snapshot_digest) = link_rank::snapshot(&mut current.driver)?;
    link_rank::start(
        task_id.clone(),
        current.id.clone(),
        links,
        context,
        snapshot_digest,
        || model_preferences::ModelSelection::configured(ws),
    )?;
    current.created = Instant::now();
    Ok(json!({"task_id":task_id}))
}

/// Returns the current or retained ranking result without choosing a link.
/// Rechecks the observed page before allowing a complete result and records
/// manual review when its evidence has changed.
/// # Errors
/// Rejects missing or mismatched task/session scope and recording failures.
fn status(
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    let review = body["session_id"]
        .as_str()
        .filter(|id| !id.trim().is_empty());
    if id.starts_with(link_rank::ADMISSION_PREFIX) && review.is_none() {
        return Err("The link ranking task needs its review session".into());
    }
    let mut result = link_rank::poll(id, review)?;
    if matches!(result["status"].as_str(), Some("running" | "complete")) {
        let current = session.as_mut().filter(|s| {
            Some(s.id.as_str()) == result["session_id"].as_str() && s.created.elapsed() <= s.ttl
        });
        if let Some(current) = current {
            current.created = Instant::now();
            if result["status"] == "complete" {
                let fresh = link_rank::snapshot(&mut current.driver);
                if fresh.as_ref().ok().map(|(_, _, digest)| digest.as_str())
                    != result["snapshot_digest"].as_str()
                {
                    ws.mark_manual_review(
                        &current.job_id,
                        "Application page changed during link ranking",
                        now(),
                    )
                    .map_err(|e| e.to_string())?;
                    let note =
                        "The application page changed or could not be rechecked; inspect it again.";
                    current.preview.manual_review.push(note.into());
                    if let Some(record) = &mut current.record {
                        let _ = record
                            .event(json!({"type":"link_ranking_stale","time":now(),"note":note}));
                    }
                    result = json!({"status":"failed","session_id":current.id,"error":note});
                }
            }
        } else if result["status"] == "complete" {
            result = json!({"status":"failed","session_id":result["session_id"],"error":"The review session ended or changed; inspect the page again"});
        } else {
            // Keep the task recoverable until its worker finishes. The
            // final result is discarded because this session is gone.
            result["session_unavailable"] = json!(true);
        }
    }
    if result["status"] != "running" {
        link_rank::complete(id, result.clone())?;
    }
    if let Some(object) = result.as_object_mut() {
        object.remove("snapshot_digest");
    }
    Ok(result)
}
