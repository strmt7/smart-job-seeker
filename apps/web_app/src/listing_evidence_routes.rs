//! HTTP routes for saved listing evidence and its user-initiated checks.

use crate::{
    contact_advice, greenhouse_pay_task, jobicy_status_task, json_reply, model_preferences,
    public_check, random_id, request_error::RequestError, saved_listing_evidence,
};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_domain::JobIdentityId;
use waypoint_workspace::Workspace;

/// Writes the saved listing evidence, task admission or task state for `path`.
/// `body` contains the job, displayed listing revision or task ID for the route.
/// The workspace `ws` owns evidence and reservations. Returns `None` for other routes.
///
/// # Errors
/// Returns a request error for invalid inputs, changed listings, unavailable tasks
/// or workspace errors. The caller writes the error response to `stream`.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &mut Workspace,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let response = match path {
        "/api/listing-salary-evidence" => saved_listing_evidence::read(ws, body),
        "/api/listing-contacts/pending" => contact_advice::pending().map_err(Into::into),
        "/api/listing-contacts/start" => start_contacts(ws, body),
        "/api/listing-contacts/status" => contact_status(ws, body),
        "/api/jobicy-status/start" => start_jobicy(ws, body),
        "/api/jobicy-status/poll" => {
            check_task_id(body).and_then(|id| jobicy_status_task::poll(ws, id))
        }
        "/api/greenhouse-pay/check" => greenhouse_pay_task::start(ws, body),
        "/api/greenhouse-pay/poll" => {
            check_task_id(body).and_then(|id| greenhouse_pay_task::poll(ws, id))
        }
        _ => return None,
    };
    Some(response.map(|value| json_reply(stream, "200 OK", value)))
}

fn start_contacts(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let job = JobIdentityId::new(body["id"].as_str().ok_or("missing job id")?)
        .map_err(|error| error.to_string())?;
    let (contacts, digest) = contact_advice::inputs(ws, &job)?;
    let model = model_preferences::ModelSelection::configured(ws)?;
    let task = random_id()?;
    contact_advice::start(task.clone(), job.as_str().into(), digest, model, contacts)?;
    Ok(json!({"task_id":task}))
}

fn contact_status(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    contact_advice::poll(id, ws).map_err(Into::into)
}

fn start_jobicy(ws: &mut Workspace, body: &Value) -> Result<Value, RequestError> {
    let job = JobIdentityId::new(body["id"].as_str().ok_or("Missing job ID")?)
        .map_err(|error| error.to_string())?;
    jobicy_status_task::start(ws, &job, public_check::request_id(body)?)
}

fn check_task_id(body: &Value) -> Result<&str, RequestError> {
    body["task_id"]
        .as_str()
        .ok_or_else(|| "Missing task ID".into())
}
