//! Admission and collection of reviewed, local PDF and DOCX edits.

use crate::{
    docx_edit_task, form_admission_id, json_reply, random_id, request_error::RequestError,
    template_edit_admission,
};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_domain::JobIdentityId;
use waypoint_workspace::Workspace;

/// Handles a reviewed template edit POST at `path`.
/// Writes its JSON response to `stream` and returns `None` for unrelated paths.
///
/// # Errors
/// Returns input, workspace or task errors for the caller to send as HTTP responses.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &Workspace,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let result = match path {
        "/api/documents/edit-template-start" => start(ws, body),
        "/api/documents/edit-template-pending" => pending(ws),
        "/api/documents/edit-template-status" => status(ws, body),
        _ => return None,
    };
    Some(result.map(|response| json_reply(stream, "200 OK", response)))
}

/// Starts the reviewed edit in `body` using a consistent workspace read.
/// Returns the task ID for collecting the resulting files.
fn start(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    if body["reviewed"].as_bool() != Some(true) {
        return Err("Review the replacement before exporting".into());
    }
    let id = body["id"].as_str().ok_or("missing document id")?;
    let stable = if body.get("request_id").is_some() {
        Some(form_admission_id(
            body,
            template_edit_admission::PREFIX,
            "Invalid template edit request ID",
        )?)
    } else {
        None
    };
    let scope = template_edit_admission::admission_scope(body, id)?;
    if let Some((task, scope)) = stable.as_ref().zip(scope.as_ref()) {
        if let Some(replayed) = docx_edit_task::replay_admission(task, scope, ws)? {
            return Ok(replayed);
        }
    }
    let batch = ws.read_snapshot(|ws| read_batch(ws, id, body))?;
    let task_id = match stable {
        Some(id) => id,
        None => random_id()?,
    };
    docx_edit_task::start_scoped_batch(task_id, batch, scope).map_err(RequestError::from)
}

/// Reports current edit and pending archive identities without collecting either.
/// The stable scope is included only for a scoped task; legacy shapes remain.
fn pending(ws: &Workspace) -> Result<Value, RequestError> {
    let active = docx_edit_task::pending_details()?;
    let archive_task_id = ws.pending_template_edit_archive()?;
    let mut response =
        json!({"task_id":active.as_ref().map(|(id,_)|id),"archive_task_id":archive_task_id});
    if let Some((id, Some(scope))) = active {
        response["task_scope"] =
            template_edit_admission::receipt(&id, Some(&scope), json!({"task_id":id}));
    }
    if let Some(id) = archive_task_id {
        if let Some(scope) = docx_edit_task::published_scope(ws, &id)? {
            response["archive_scope"] =
                template_edit_admission::receipt(&id, Some(&scope), json!({"task_id":id}));
        }
    }
    Ok(response)
}

/// Collects the exact reviewed edit or its durable pending job record.
/// Stable requests supply the original digest, not the full reviewed text.
fn status(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    let scope = template_edit_admission::status_scope(body, id)?;
    docx_edit_task::poll_scoped(id, scope, ws).map_err(RequestError::from)
}

/// Captures the selected template, reviewed changes and optional job binding.
/// The caller holds the workspace snapshot for the duration of this read.
fn read_batch(
    ws: &Workspace,
    id: &str,
    body: &Value,
) -> Result<docx_edit_task::PreparedBatch, RequestError> {
    let info = ws
        .document_info(id)
        .map_err(|error| error.to_string())?
        .ok_or("Document not found")?;
    let name = info.name.to_ascii_lowercase();
    if !name.ends_with(".docx") && !name.ends_with(".pdf") {
        return Err("Choose a PDF or DOCX template".into());
    }
    let source = ws
        .document_content(id)
        .map_err(|error| error.to_string())?
        .ok_or("Document not found")?;
    let edits = match body.get("edits") {
        Some(items) => items.as_array().ok_or("Invalid changes")?.as_slice(),
        None => std::slice::from_ref(body),
    };
    let job_id = body["job_id"].as_str().filter(|value| !value.is_empty());
    if let Some(value) = job_id {
        let job = JobIdentityId::new(value).map_err(|error| error.to_string())?;
        if ws.job(&job).map_err(|error| error.to_string())?.is_none() {
            return Err("Selected job not found".into());
        }
    }
    let reviewed = crate::document_context::validate_template_edit_bindings_in_snapshot(
        ws, id, &source, job_id, edits,
    )?;
    Ok(docx_edit_task::prepare_batch(
        ws,
        id.to_owned(),
        info.name,
        source,
        job_id.map(str::to_owned),
        reviewed.edits,
        reviewed.job_binding,
    )?)
}
