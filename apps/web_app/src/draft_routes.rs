//! HTTP routes for generated drafts and their saved review history.

use crate::{draft_review, draft_start, draft_task, json_reply, request_error::RequestError};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_workspace::Workspace;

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
        "/api/draft/start" => draft_start::start(ws, body),
        "/api/draft/pending" => draft_task::pending()
            .map(|task| match task {
                Some((task_id, job_id)) => json!({"task_id":task_id,"job_id":job_id}),
                None => json!({"task_id":null}),
            })
            .map_err(RequestError::from),
        "/api/draft/status" => draft_review::status(ws, body),
        "/api/draft/list" => draft_review::list(ws, body),
        "/api/draft/read" => draft_review::read(ws, body),
        _ => return None,
    };
    Some(response.map(|payload| json_reply(stream, "200 OK", payload)))
}
