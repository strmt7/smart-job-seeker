//! HTTP routes for generated drafts, first packets and saved review evidence.

use crate::{draft_review, draft_start, draft_task, json_reply, now, request_error::RequestError};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_domain::JobIdentityId;
use waypoint_workspace::{work::FirstPacket, Workspace};

/// Writes the JSON result for a draft POST at `path` using `body` and `ws`.
/// Returns `None` when the route belongs to another workspace operation.
///
/// # Errors
/// Invalid or stale input, unavailable tasks and workspace errors can prevent
/// admission, collection or reading saved drafts.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &Workspace,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let response = match path {
        "/api/preparation/start" => crate::preparation::start(ws, body),
        "/api/preparation/pdf" => crate::preparation::pdf(ws, body),
        "/api/preparation/status" => crate::preparation::status(ws, body),
        "/api/preparation/control" => crate::preparation::control(ws, body),
        "/api/draft/start" => draft_start::start(ws, body),
        "/api/draft/pending" => pending(ws),
        "/api/draft/status" => draft_review::status(ws, body),
        "/api/draft/list" => draft_review::list(ws, body),
        "/api/draft/read" => draft_review::read(ws, body),
        _ => return None,
    };
    Some(response.map(|payload| json_reply(stream, "200 OK", payload)))
}

/// Handles deterministic first-packet preparation or readback at `path`.
/// Returns None for unrelated paths, otherwise writes the existing status
/// and JSON response. Unlike generated advice, first preparation owns a
/// workspace write transaction and never replaces an existing packet.
/// # Errors
/// Rejects invalid identity, missing evidence or workspace failure.
pub(crate) fn packet_reply(
    stream: &mut impl Write,
    ws: &mut Workspace,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let response = match path {
        "/api/packet/read" => read_packet(ws, body).map(|value| ("200 OK", value)),
        "/api/packet/prepare" => prepare_packet(ws, body),
        _ => return None,
    };
    Some(response.map(|(status, value)| json_reply(stream, status, value)))
}

/// Parses the existing packet job identity in `body`.
fn packet_job(body: &Value) -> Result<JobIdentityId, RequestError> {
    JobIdentityId::new(body["id"].as_str().ok_or("missing id")?)
        .map_err(|error| error.to_string().into())
}

/// Returns the saved body and current readiness from one workspace snapshot.
/// # Errors
/// Rejects invalid identity, absent draft or unreadable current evidence.
fn read_packet(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = packet_job(body)?;
    let (packet, readiness) = ws
        .packet_with_readiness(&id)
        .map_err(|error| error.to_string())?
        .ok_or("No draft exists for this job")?;
    Ok(
        json!({"body":packet.body,"supported_spans":readiness.supported_spans,
        "unsupported":readiness.unsupported,"invalidated_at":readiness.invalidated_at,
        "profile_revision":packet.profile_revision}),
    )
}

/// Creates only the first deterministic packet for the selected saved role.
/// Returns its original success, existing-draft or inactive-role status.
/// # Errors
/// Rejects invalid job identity, unsupported stage or workspace failure.
fn prepare_packet(ws: &mut Workspace, body: &Value) -> Result<(&'static str, Value), RequestError> {
    let id = packet_job(body)?;
    Ok(match ws.prepare_first_packet(&id, now())? {
        FirstPacket::Prepared(packet) => (
            "200 OK",
            json!({"body":packet.body,"supported_spans":packet.supported_spans,
                "unsupported":packet.unsupported,"profile_revision":packet.profile_revision,
                "invalidated_at":null}),
        ),
        FirstPacket::Existing => (
            "400 Bad Request",
            json!({"code":"packet_exists","error":"A draft already exists for this job"}),
        ),
        result @ (FirstPacket::Archived | FirstPacket::Unavailable) => {
            let error = if matches!(result, FirstPacket::Archived) {
                "Restore the archived job before preparing its draft."
            } else {
                "Check the closed or unverified posting before preparing its draft."
            };
            (
                "409 Conflict",
                json!({"code":"packet_inactive","error":error}),
            )
        }
    })
}

/// Keep a batch child out of single-document recovery. The workspace owns
/// collection even if a different tab is opened while the draft is running.
fn pending(ws: &Workspace) -> Result<Value, RequestError> {
    let Some((task_id, job_id)) = draft_task::pending()? else {
        return Ok(json!({"task_id":null}));
    };
    let managed = ws.preparation_batch(None)?.is_some_and(|(_, batch)| {
        batch.documents.iter().any(|d| {
            d.outcome == waypoint_store::preparation::Outcome::Drafting
                && d.task == task_id
                && d.job.as_str() == job_id
        })
    });
    Ok(json!({"task_id":task_id,"job_id":job_id,"managed":managed}))
}
