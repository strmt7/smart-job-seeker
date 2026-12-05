//! Local conversion, PDF page preview and text extraction from saved documents.

use crate::{
    convert_task::{self, ConversionKind},
    document_extract, extract_task, form_admission_id, json_reply, pdf_extract, pdf_preview_task,
    random_id,
    request_error::RequestError,
};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_workspace::Workspace;

/// Handles a document-tool POST at `path` using `body` and the saved workspace.
/// Writes the JSON response to `stream` and returns `None` for unrelated paths.
///
/// # Errors
/// Invalid input, unavailable saved data or a worker failure is returned for
/// the caller to turn into an HTTP error.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &Workspace,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let result = match path {
        "/api/documents/convert-pdf-start" => convert(ws, body),
        "/api/documents/convert-pdf-pending" => convert_task::pending().map_err(RequestError::from),
        "/api/documents/convert-pdf-status" => conversion_status(ws, body),
        "/api/documents/preview-start" => preview(ws, body),
        "/api/documents/preview-status" => {
            task_id(body).and_then(|id| pdf_preview_task::poll(id).map_err(RequestError::from))
        }
        "/api/documents/extract-start" => extract_start(ws, body),
        "/api/documents/extract-status" => {
            task_id(body).and_then(|id| extract_task::poll(id).map_err(RequestError::from))
        }
        "/api/documents/extract" => extract(ws, body),
        _ => return None,
    };
    Some(result.map(|response| json_reply(stream, "200 OK", response)))
}

/// Reads the task identifier supplied in a status request.
fn task_id(body: &Value) -> Result<&str, RequestError> {
    body["task_id"].as_str().ok_or("missing task id".into())
}

/// Reads the name and bytes for one saved document `id` in a single snapshot.
/// Returns them with the result of `validate_name`, which runs before loading
/// bytes so unsupported documents retain their format error. `missing` is the
/// caller's message for an unavailable document ID or absent content.
///
/// # Errors
/// Returns a store error, the missing-document message, or a validation error.
pub(crate) fn read_source<T>(
    ws: &Workspace,
    id: &str,
    missing: &'static str,
    validate_name: impl FnOnce(&str) -> Result<T, RequestError>,
) -> Result<(String, Vec<u8>, T), RequestError> {
    ws.read_snapshot(|ws| {
        let info = ws
            .document_info(id)
            .map_err(|error| error.to_string())?
            .ok_or(missing)?;
        let validated = validate_name(&info.name)?;
        let bytes = ws
            .document_content(id)
            .map_err(|error| error.to_string())?
            .ok_or(missing)?;
        Ok((info.name, bytes, validated))
    })
}

/// Starts PDF conversion for the saved document `id` in `body`.
/// Returns the task ID for polling or recovering the converted PDF.
fn convert(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = body["id"].as_str().ok_or("missing document id")?;
    let task_id = form_admission_id(
        body,
        convert_task::ADMISSION_PREFIX,
        "Invalid PDF conversion request ID",
    )?;
    if body.get("request_id").is_some() {
        if let Some(replayed) = convert_task::replay_admission(&task_id, id, ws)? {
            return Ok(replayed);
        }
    }
    let (name, bytes, kind) = read_source(ws, id, "document not found", conversion_kind)?;
    let stem = name.rsplit_once('.').map_or("document", |(stem, _)| stem);
    convert_task::start(task_id, id.to_owned(), format!("{stem}.pdf"), bytes, kind)
        .map_err(RequestError::from)
}

/// Collects only the exact original conversion for a stable source receipt.
/// Legacy task-only readers retain the previous response shape.
fn conversion_status(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = task_id(body)?;
    let scope = match body.get("source_document_id") {
        None if !id.starts_with(convert_task::ADMISSION_PREFIX) => None,
        Some(Value::String(source)) if !source.is_empty() => Some(source.as_str()),
        _ => return Err("Conversion status requires its original source document".into()),
    };
    convert_task::poll_scoped(id, scope, ws).map_err(RequestError::from)
}

/// Returns the CPU converter for the saved filename extension.
fn conversion_kind(name: &str) -> Result<ConversionKind, RequestError> {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".docx") {
        Ok(ConversionKind::Docx)
    } else if lower.ends_with(".png") || lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        Ok(ConversionKind::Image)
    } else if lower.ends_with(".txt") || lower.ends_with(".md") {
        Ok(ConversionKind::PlainText)
    } else {
        Err("Only DOCX, UTF-8 text, Markdown, PNG and JPEG conversion is supported".into())
    }
}

/// Starts rendering the zero-based PDF `page` of saved document `id`.
/// Returns the task ID for collecting the image.
fn preview(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = body["id"].as_str().ok_or("missing document id")?;
    let page = body["page"].as_u64().ok_or("missing page number")?;
    if page >= pdf_extract::PDF_MAX_PAGES as u64 {
        return Err("Page number exceeds 50-page limit".into());
    }
    let (_, bytes, ()) = read_source(ws, id, "document not found", |name| {
        if !name.to_ascii_lowercase().ends_with(".pdf") {
            return Err("Choose a PDF".into());
        }
        Ok(())
    })?;
    let task_id = random_id()?;
    pdf_preview_task::start(task_id.clone(), bytes, page as usize)?;
    Ok(json!({"task_id": task_id}))
}

/// Starts text extraction for saved document `id` using the requested mode.
/// Returns the task ID, document ID and saved filename.
fn extract_start(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = body["id"].as_str().ok_or("missing document id")?;
    let (name, bytes, ()) = read_source(ws, id, "document not found", |_| Ok(()))?;
    let task_id = random_id()?;
    let layout = extract_task::layout_mode(body.get("mode"))?;
    extract_task::start(task_id.clone(), name.clone(), bytes, layout)?;
    Ok(json!({"task_id":task_id,"id":id,"name":name}))
}

/// Extracts text from saved document `id` in the current request.
/// Returns the document ID, saved filename, text and available coverage.
fn extract(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = body["id"].as_str().ok_or("missing document id")?;
    let (name, bytes, ()) = read_source(ws, id, "document not found", |_| Ok(()))?;
    let (text, coverage) = document_extract::extract_for_review(&name, &bytes)?;
    Ok(json!({"id":id,"name":name,"text":text,"coverage":coverage}))
}
