//! Admission and recovery for the local CV readability check.

use crate::{ats_check, json_reply, random_id, request_error::RequestError};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_domain::JobIdentityId;
use waypoint_workspace::Workspace;

/// Handles a CV check POST using the saved workspace and exact task IDs.
/// Writes the JSON response and returns `None` for unrelated paths.
///
/// # Errors
/// Invalid input, unavailable saved evidence or a busy worker can refuse a request.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &Workspace,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let result = match path {
        "/api/documents/ats-check-start" => start(ws, body),
        "/api/documents/ats-check-active" => ats_check::active()
            .map(|active| json!({"active":active}))
            .map_err(RequestError::from),
        "/api/documents/ats-check-status" => body["task_id"]
            .as_str()
            .ok_or_else(|| RequestError::from("missing task id"))
            .and_then(|id| ats_check::poll(id).map_err(RequestError::from)),
        _ => return None,
    };
    Some(result.map(|response| json_reply(stream, "200 OK", response)))
}

/// Starts one local text comparison for `id` and `job_id` in `body`.
/// The saved description can contain up to 200,000 UTF-8 bytes. The returned
/// task ID can be used to recover or replay the check.
fn start(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = body["id"].as_str().ok_or("missing document id")?;
    let job_id = JobIdentityId::new(body["job_id"].as_str().ok_or("missing job id")?)
        .map_err(|error| error.to_string())?;
    let (job, description, remote, name, bytes, reviewed_facts) =
        ws.read_snapshot(|ws| -> Result<_, RequestError> {
            let job = ws
                .job(&job_id)
                .map_err(|error| error.to_string())?
                .ok_or("Job not found")?;
            let description = ws
                .job_description(&job_id)
                .map_err(|error| error.to_string())?
                .filter(|description| !description.trim().is_empty())
                .ok_or("This job has no saved description to compare")?;
            if description.len() > 200_000 {
                return Err("Job description exceeds the CV check limit".into());
            }
            let info = ws
                .document_info(id)
                .map_err(|error| error.to_string())?
                .ok_or("Document not found")?;
            if !info.name.to_ascii_lowercase().ends_with(".pdf")
                && !info.name.to_ascii_lowercase().ends_with(".docx")
            {
                return Err("Choose a PDF or DOCX CV".into());
            }
            let bytes = ws
                .document_content(id)
                .map_err(|error| error.to_string())?
                .ok_or("Document not found")?;
            let (facts, _) = crate::fit_input::fit_candidate_context(ws)?;
            let remote = ws
                .job_remote_status(&job_id)
                .map_err(|error| error.to_string())?;
            Ok((job, description, remote, info.name, bytes, facts))
        })?;
    let selection_source = crate::fit_input::fit_listing_text(&job, &description, remote);
    let (excerpt, _) = crate::fit_input::fit_listing_excerpt(&selection_source);
    let facts = crate::fit_input::select_fit_facts(&reviewed_facts, &excerpt);
    let task_id = random_id()?;
    ats_check::start(
        task_id.clone(),
        id.to_owned(),
        job_id.as_str().to_owned(),
        name,
        bytes,
        format!("{}\n{description}", job.title),
        facts,
    )?;
    Ok(json!({"task_id":task_id}))
}
