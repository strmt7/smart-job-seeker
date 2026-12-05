//! HTTP ownership of page-copy admission, collection and saved evidence reads.
#[cfg(any(test, not(windows)))]
use crate::{attempt_record, source_answer};
use crate::{
    candidate_task, custom_choice_action, form_capture_task, form_links, form_task, job_capture,
    json_reply, request_error::RequestError, ReviewSession,
};
use serde_json::{json, Value};
use std::io::Write;
#[cfg(any(test, not(windows)))]
use waypoint_domain::JobIdentityId;
use waypoint_workspace::Workspace;

/// Routes the existing page-copy operations. Windows worker-owned reads continue
/// to be collected by the original outer dispatcher; this owner preserves those cfgs.
/// Consumes the decoded body so capture admission can deserialize without cloning it.
/// # Errors
/// Reports invalid source identity, unavailable/admission-blocked tasks or read failures.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &Workspace,
    session: &Option<ReviewSession>,
    path: &str,
    body: Value,
) -> Option<Result<(), RequestError>> {
    let response = match path {
        #[cfg(any(test, not(windows)))]
        "/api/job-source/question"
        | "/api/job-source/answer-start"
        | "/api/job-source/answer-status" => question(ws, path, &body),
        "/api/job-source/start" | "/api/job-source/preview-start" => start(ws, session, path, body),
        #[cfg(not(windows))]
        "/api/job-source/pending" | "/api/job-source/status" => status(ws, path, &body),
        "/api/job-source/cancel" => cancel(ws, &body),
        #[cfg(any(test, not(windows)))]
        "/api/attempts/source-page-details" => details(ws, &body),
        _ => return None,
    };
    Some(response.map(|value| json_reply(stream, "200 OK", value)))
}

/// Returns the saved question context, existing advisory answer task admission or collection.
/// # Errors
/// Rejects missing/mismatched saved question identity or unavailable evidence.
#[cfg(any(test, not(windows)))]
fn question(ws: &Workspace, path: &str, body: &Value) -> Result<Value, RequestError> {
    let job = JobIdentityId::new(body["id"].as_str().ok_or("Missing job identity")?)
        .map_err(|e| e.to_string())?;
    let attempt = body["attempt_id"]
        .as_str()
        .ok_or("Missing page-copy identity")?;
    let number = body["number"]
        .as_u64()
        .filter(|n| (1..=256).contains(n))
        .ok_or("Choose an observed question")? as usize;
    let value = if path == "/api/job-source/answer-status" {
        source_answer::finish(
            ws,
            &job,
            attempt,
            number,
            body["task_id"].as_str().ok_or("Missing answer task")?,
        )?
    } else {
        let input = source_answer::inputs(ws, &job, attempt, number)?;
        if path == "/api/job-source/question" {
            source_answer::context(ws, &job, attempt, number, &input)?
        } else {
            source_answer::start(ws, &job, input, body["digest"].as_str())?
        }
    };
    Ok(value)
}

/// Admits the existing capture or preview command, reusing an existing task when found.
/// # Errors
/// Refuses invalid command, conflicting form review or failed capture admission.
fn start(
    ws: &Workspace,
    session: &Option<ReviewSession>,
    path: &str,
    body: Value,
) -> Result<Value, RequestError> {
    let command = job_capture::StartCommand::parse(body, path == "/api/job-source/preview-start")?;
    let id = match command.existing(ws)? {
        Some(id) => id,
        None => {
            if session.is_some()
                || form_task::busy()
                || candidate_task::busy()
                || form_links::busy()
                || custom_choice_action::busy()
                || form_capture_task::busy()
            {
                return Err("Finish the current form review before saving a page copy".into());
            }
            job_capture::start(ws, &command)?
        }
    };
    Ok(json!({"task_id":id,"job_id":command.job.as_str()}))
}

/// Collects the existing disk-backed status request on the non-Windows path.
/// # Errors
/// Reports malformed query or unavailable status evidence.
#[cfg(not(windows))]
fn status(ws: &Workspace, path: &str, body: &Value) -> Result<Value, RequestError> {
    let query = job_capture::StatusQuery::parse(path, body)?;
    job_capture::status_from_disk(ws, query)
}

/// Requests cancellation of the exact saved-copy task supplied in `body`.
/// # Errors
/// Reports missing task identity or cancellation failure.
fn cancel(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"]
        .as_str()
        .ok_or("Missing page-copy identity")?;
    Ok(job_capture::cancel(ws, id)?)
}

/// Returns the original saved page details for the exact job and attempt.
/// # Errors
/// Rejects missing job/attempt identity or unreadable archived evidence.
#[cfg(any(test, not(windows)))]
fn details(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let job = JobIdentityId::new(body["id"].as_str().ok_or("missing job id")?)
        .map_err(|e| e.to_string())?;
    ws.job(&job)
        .map_err(|e| e.to_string())?
        .ok_or("Job not found")?;
    let attempt = body["attempt_id"].as_str().ok_or("missing attempt id")?;
    Ok(attempt_record::source_page_details(ws, &job, attempt)?)
}
