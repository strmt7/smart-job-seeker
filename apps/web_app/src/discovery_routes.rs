//! HTTP owner for employer-board discovery and its saved progress.

use crate::request_error::RequestError;
use crate::{discovery_task, form_admission_id, json_reply, now, search_plan_routes};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_domain::JobIdentityId;
use waypoint_workspace::{DiscoveryTarget, LiveFetcher, Workspace};

/// Handles a discovery POST to `path` with its decoded JSON `body` and workspace `ws`.
/// Returns `None` for another route. Writes a task identity, saved progress,
/// cancellation acknowledgement or synchronous import summary to `stream`.
/// Depending on the route, the owner may fetch a board and save its listings.
///
/// # Errors
/// Returns an error for invalid request inputs, a stale search plan, an
/// unavailable task or a workspace error.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &mut Workspace,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let outcome = match path {
        "/api/discover/start" => start(ws, body),
        "/api/discover/pending" => discovery_task::pending(ws).map_err(Into::into),
        "/api/discover/status" => status(ws, body),
        "/api/discover/cancel" => cancel(body),
        "/api/discover" => discover_single(ws, body),
        _ => return None,
    };
    Some(outcome.map(|value| json_reply(stream, "200 OK", value)))
}

/// Begins discovery of the boards in `body` and returns the owned task ID.
/// An optional plan binding must be current. A saved `listing_id` requires
/// one board, whose source and board identity must match the stored listing.
fn start(ws: &mut Workspace, body: &Value) -> Result<Value, RequestError> {
    search_plan_routes::check_binding(ws, body)?;
    let mut targets = body["targets"]
        .as_array()
        .ok_or("missing boards")?
        .iter()
        .map(|entry| {
            Ok(DiscoveryTarget::new(
                entry["source"].as_str().ok_or("missing source")?,
                entry["board"].as_str().ok_or("missing board")?,
            ))
        })
        .collect::<Result<Vec<_>, &str>>()?;
    let listing = if let Some(id) = body["listing_id"].as_str() {
        let [requested] = targets.as_mut_slice() else {
            return Err("Choose one supported source board to check a listing".into());
        };
        let id = JobIdentityId::new(id).map_err(|error| error.to_string())?;
        let job = ws
            .job(&id)
            .map_err(|error| error.to_string())?
            .ok_or("Job not found")?;
        let target = DiscoveryTarget::for_listing(&job)
            .ok_or("The saved listing has no supported source board")?;
        // Older clients labeled both Lever regions as "lever".
        let same_source = requested.source == target.source
            || (requested.source == "lever" && target.source == "lever-eu");
        if !same_source || requested.board != target.board {
            return Err("Listing source board changed. Refresh the job list".into());
        }
        *requested = target;
        Some((
            id.as_str().to_owned(),
            job.canonical_url.ok_or("Job has no URL")?,
        ))
    } else {
        None
    };
    let id = form_admission_id(
        body,
        discovery_task::ADMISSION_PREFIX,
        "Invalid board discovery request ID",
    )?;
    let binding = id.starts_with(discovery_task::ADMISSION_PREFIX).then(|| {
        discovery_task::request_binding(&targets, body["plan_digest"].as_str(), listing.as_ref())
    });
    discovery_task::start(id.clone(), targets, ws, listing, binding)?;
    Ok(json!({"task_id":id}))
}

/// Reads the task in `body`. Processing completed board messages can save
/// their verified results and update the discovery checkpoint in `ws`.
fn status(ws: &mut Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    Ok(discovery_task::poll(id, ws)?)
}

/// Requests cancellation of the task in `body` and acknowledges that request.
fn cancel(body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    discovery_task::cancel(id)?;
    Ok(json!({"ok":true}))
}

/// Imports the single supported employer board named in `body` into `ws` and
/// returns an import summary for callers of the synchronous discovery endpoint.
fn discover_single(ws: &mut Workspace, body: &Value) -> Result<Value, RequestError> {
    let source = body["source"].as_str().ok_or("missing source")?;
    let board = body["board"].as_str().ok_or("missing board")?;
    if !waypoint_connectors::is_employer_board(source, board) {
        return Err("invalid source or board".into());
    }
    let outcome = ws.discover(
        &[DiscoveryTarget::new(source, board)],
        &LiveFetcher::default(),
        now(),
    );
    Ok(json!({"summary":outcome.summary()}))
}
