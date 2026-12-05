//! HTTP admission and collection for advisory model work on saved documents.
use crate::{
    attempt_record, doc_suggest,
    document_context::{document_visual_context, template_plan_inputs, template_suggestion_inputs},
    document_read_routes, document_visual, form_admission_id, json_reply, model_preferences,
    pdf_extract, pdf_transcribe,
    request_error::RequestError,
    template_admission, template_plan, template_suggest,
};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_domain::JobIdentityId;
use waypoint_workspace::Workspace;

/// Handles a local-model document POST at `path` with `body` in `ws`.
/// Returns None for unrelated routes, otherwise writes the original JSON response.
///
/// # Errors
/// Returns the original validation, workspace or local task error to the dispatcher.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &Workspace,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let result = match path {
        "/api/documents/template-plan-start" => template_plan_start(ws, body),
        "/api/documents/template-plan-status" => template_plan_status(ws, body),
        "/api/documents/template-suggest-start" => template_suggest_start(ws, body),
        "/api/documents/template-suggest-status" => template_suggest_status(ws, body),
        "/api/documents/transcribe-start" => transcribe_start(ws, body),
        "/api/documents/transcribe-pending" => transcribe_pending(),
        "/api/documents/transcribe-status" => transcribe_status(body),
        "/api/documents/visual-review-start" => visual_review_start(ws, body),
        "/api/documents/visual-review-status" => visual_review_status(body),
        "/api/documents/visual-review-cancel" => visual_review_cancel(body),
        "/api/documents/suggest" => suggest(ws, body),
        "/api/documents/suggest-status" => suggest_status(ws, body),
        "/api/documents/suggest-cancel" => suggest_cancel(body),
        _ => return None,
    };
    Some(result.map(|response| json_reply(stream, "200 OK", response)))
}

/// Decodes the exact original document for a stable qualification review.
/// # Errors
/// Refuses absent or malformed document scope for stable tasks.
fn document_review_scope<'a>(body: &'a Value, id: &str) -> Result<Option<&'a str>, String> {
    match body.get("document_id") {
        None if !id.starts_with(doc_suggest::ADMISSION_PREFIX) => Ok(None),
        Some(Value::String(value)) if !value.trim().is_empty() => Ok(Some(value)),
        _ => Err("Document review status requires its original document ID".into()),
    }
}

/// Decodes the exact original PDF page and region for a stable request.
/// # Errors
/// Refuses missing or invalid document, page or region scope.
fn pdf_transcription_scope(
    body: &Value,
    id: &str,
) -> Result<Option<pdf_transcribe::Scope>, String> {
    if !id.starts_with(pdf_transcribe::ADMISSION_PREFIX)
        && !["document_id", "page", "region"]
            .iter()
            .any(|key| body.get(*key).is_some())
    {
        return Ok(None);
    }
    let document = body["document_id"]
        .as_str()
        .filter(|value| !value.is_empty())
        .ok_or("PDF transcription status requires its original document")?;
    let page = body["page"]
        .as_u64()
        .filter(|page| *page < pdf_extract::PDF_MAX_PAGES as u64)
        .ok_or("invalid page number")? as usize;
    let region = pdf_transcribe::requested_region(Some(&body["region"]))?;
    Ok(Some(pdf_transcribe::Scope {
        document: document.to_owned(),
        page,
        region: region.to_owned(),
    }))
}

/// Reads the original saved document and job required by a stable visual task.
/// # Errors
/// Refuses incomplete scope; legacy task-only readers remain supported.
fn document_visual_scope(body: &Value, id: &str) -> Result<Option<document_visual::Scope>, String> {
    if !id.starts_with(document_visual::ADMISSION_PREFIX)
        && body.get("document_id").is_none()
        && body.get("job_id").is_none()
    {
        return Ok(None);
    }
    let document = body["document_id"]
        .as_str()
        .filter(|id| !id.is_empty())
        .ok_or("Document visual review requires its original document ID")?;
    let job = JobIdentityId::new(
        body["job_id"]
            .as_str()
            .ok_or("Document visual review requires its original job ID")?,
    )
    .map_err(|error| error.to_string())?;
    Ok(Some(document_visual::Scope {
        document: document.to_owned(),
        job,
    }))
}

/// Derives and validates the original advisory template request before any
/// current workspace or model lookup. Legacy requests receive a random ID.
/// # Errors
/// Refuses an invalid nonce or mismatched original digest.
fn template_advice_admission<'a>(
    body: &'a Value,
    prefix: &str,
    document: &str,
    job: &str,
    before: Option<&str>,
    evidence: Option<&template_plan::BoundJobExcerpt>,
) -> Result<(String, Option<&'a str>), String> {
    if body.get("request_digest").is_some() && body.get("request_id").is_none() {
        return Err("Missing template request ID".into());
    }
    let id = form_admission_id(body, prefix, "Invalid template request ID")?;
    let scope = template_admission::scope(body, &id)?;
    if let Some(supplied) = scope {
        if supplied != template_admission::digest(document, job, before, evidence) {
            return Err("Template request digest does not match the original request".into());
        }
    }
    Ok((id, scope))
}

/// Admits or replays planning for the template and job identified in `body`.
/// Reads current inputs from `ws` only for a new request; returns the original
/// task and optional request digest. A new admission starts a model worker.
/// # Errors
/// Rejects invalid request identity, missing inputs or unavailable model work.
fn template_plan_start(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let document = body["id"].as_str().ok_or("Missing document")?;
    let job = JobIdentityId::new(body["job_id"].as_str().ok_or("Missing job")?)
        .map_err(|e| e.to_string())?;
    let (task, scope) = template_advice_admission(
        body,
        template_admission::PLAN_PREFIX,
        document,
        job.as_str(),
        None,
        None,
    )?;
    if let Some(digest) = scope {
        if template_plan::replay(&task, digest)? {
            return Ok(template_admission::receipt(
                &task,
                scope,
                json!({"task_id":task}),
            ));
        }
    }
    let input = template_plan_inputs(ws, document, &job)?;
    let model = model_preferences::ModelSelection::configured(ws)?;
    template_plan::start(task.clone(), model, input, scope.map(str::to_owned))?;
    Ok(template_admission::receipt(
        &task,
        scope,
        json!({"task_id":task}),
    ))
}

/// Collects the task and optional request digest in `body`, checking a completed
/// plan against the current inputs in `ws`. Returns progress, the plan or an
/// explicit failed status when supporting information changed.
/// # Errors
/// Rejects missing identity, mismatched scope or unavailable context.
fn template_plan_status(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("Missing task")?;
    let scope = template_admission::scope(body, id)?;
    let mut result = template_plan::poll(id, scope)?;
    if result["status"] == "complete" {
        let document = result["document_id"]
            .as_str()
            .ok_or("Missing template context")?;
        let job = JobIdentityId::new(result["job_id"].as_str().ok_or("Missing job context")?)
            .map_err(|e| e.to_string())?;
        let current = template_plan_inputs(ws, document, &job)?;
        if result["digest"].as_str() != Some(current.digest.as_str()) {
            result = json!({"status":"failed","error":"The template, job or supporting information changed; plan again"});
        }
    }
    Ok(template_admission::receipt(id, scope, result))
}

/// Admits or replays advice for the saved template, job and exact passage in
/// `body`, including any reviewed plan evidence. Reads `ws` and starts a model
/// worker only for a new request. Returns the original admission receipt.
/// # Errors
/// Rejects invalid scope, changed plan evidence or unavailable inputs or model.
fn template_suggest_start(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = body["id"].as_str().ok_or("missing document id")?;
    let job = JobIdentityId::new(body["job_id"].as_str().ok_or("missing job")?)
        .map_err(|e| e.to_string())?;
    let before = body["before"].as_str().ok_or("missing passage")?;
    let evidence = if body.get("request_id").is_some() {
        template_admission::evidence(body)?
    } else {
        None
    };
    let (task_id, scope) = template_advice_admission(
        body,
        template_admission::SUGGEST_PREFIX,
        id,
        job.as_str(),
        Some(before),
        evidence.as_ref(),
    )?;
    if let Some(digest) = scope {
        if template_suggest::replay(&task_id, digest)? {
            return Ok(template_admission::receipt(
                &task_id,
                scope,
                json!({"task_id":task_id}),
            ));
        }
    }
    let mut input = template_suggestion_inputs(ws, id, &job, before)?;
    let evidence = if scope.is_some() {
        evidence
    } else {
        template_admission::evidence(body)?
    };
    if let Some(evidence) = evidence {
        if !evidence.matches(&input.listing, &input.plan_digest, &input.before) {
            return Err("The planned passage or job excerpt changed; plan again".into());
        }
        input.job_excerpt = Some(
            evidence
                .excerpt
                .with_surrounding_sentence(&input.listing, 0),
        );
    }
    let model = model_preferences::ModelSelection::configured(ws)?;
    template_suggest::start(task_id.clone(), model, input, scope.map(str::to_owned))?;
    Ok(template_admission::receipt(
        &task_id,
        scope,
        json!({"task_id":task_id}),
    ))
}

/// Collects the original task and request digest in `body`. Rechecks completed
/// advice against its template, job and passage in `ws`; returns progress,
/// a suggestion or a failed status requiring fresh advice.
/// # Errors
/// Rejects missing scope, unavailable result or invalid current context.
fn template_suggest_status(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    let scope = template_admission::scope(body, id)?;
    let mut result = template_suggest::poll(id, scope)?;
    if result["status"] == "complete" {
        let ((document, job), before) = result["document_id"]
            .as_str()
            .zip(result["job_id"].as_str())
            .zip(result["before"].as_str())
            .ok_or("Template suggestion context is unavailable")?;
        let job = JobIdentityId::new(job).map_err(|_| "Template suggestion context is invalid")?;
        let current = template_suggestion_inputs(ws, document, &job, before).map_err(|_| {
            "Could not recheck template suggestion context; retry or inspect the document and job"
        })?;
        if Some(current.digest.as_str()) != result["digest"].as_str() {
            result = json!({"status":"failed","error":"The document, job or supporting information changed; suggest again"});
        }
    }
    Ok(template_admission::receipt(id, scope, result))
}

/// Admits or replays transcription for the PDF ID, zero-based page and region
/// in `body`. Omitted region means the full page. Loads `ws` only for new
/// work, starts a local model worker and returns the scoped admission receipt.
/// # Errors
/// Rejects an invalid page or area, missing PDF or unavailable worker.
fn transcribe_start(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = body["id"].as_str().ok_or("missing document id")?;
    let page = body["page"]
        .as_u64()
        .filter(|page| *page < pdf_extract::PDF_MAX_PAGES as u64)
        .ok_or("invalid page number")? as usize;
    let region = pdf_transcribe::requested_region(body.get("region"))?;
    let scope = pdf_transcribe::Scope {
        document: id.to_owned(),
        page,
        region: region.to_owned(),
    };
    let task_id = form_admission_id(
        body,
        pdf_transcribe::ADMISSION_PREFIX,
        "Invalid PDF transcription request ID",
    )?;
    if body.get("request_id").is_some() {
        if let Some(result) = pdf_transcribe::replay_admission(&task_id, &scope)? {
            return Ok(result);
        }
    }
    let (_, bytes, ()) = document_read_routes::read_source(ws, id, "Document not found", |name| {
        if name.to_ascii_lowercase().ends_with(".pdf") {
            Ok(())
        } else {
            Err("Choose a PDF".into())
        }
    })?;
    let model = model_preferences::ModelSelection::configured(ws)?;
    pdf_transcribe::start(task_id, scope, model, bytes).map_err(RequestError::from)
}

/// Returns the active PDF transcription receipt, or an inactive result.
/// # Errors
/// Returns an error if the task state cannot be read.
fn transcribe_pending() -> Result<Value, RequestError> {
    pdf_transcribe::pending().map_err(RequestError::from)
}

/// Collects the transcription task in `body` for its original document, page
/// and region (legacy requests may supply only the task). Returns progress,
/// the exact transcription or a terminal failure.
/// # Errors
/// Rejects invalid or mismatched scope, and unavailable results.
fn transcribe_status(body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    let scope = pdf_transcription_scope(body, id)?;
    pdf_transcribe::poll(id, scope.as_ref()).map_err(RequestError::from)
}

/// Admits or replays advisory visual review for the saved PDF and job in
/// `body`. For new work, reads the inputs from `ws`, marks manual review,
/// initializes the archived attempt and starts the worker. Returns the
/// original task receipt; replay never creates another archive.
/// # Errors
/// Rejects mismatched request identity, existing archive, missing inputs
/// or unavailable model work.
fn visual_review_start(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = body["id"].as_str().ok_or("missing document id")?;
    let job = JobIdentityId::new(body["job_id"].as_str().ok_or("missing job id")?)
        .map_err(|e| e.to_string())?;
    let task_id = form_admission_id(
        body,
        document_visual::ADMISSION_PREFIX,
        "Invalid document visual review request ID",
    )?;
    let scope = document_visual::Scope {
        document: id.to_owned(),
        job,
    };
    if body.get("request_id").is_some() {
        if let Some(result) = document_visual::replay_admission(&task_id, &scope)? {
            return Ok(result);
        }
        if !attempt_record::application_archive_absent(
            ws,
            &scope.job,
            document_visual::archive_id(&task_id),
        )? {
            return Err("This visual review already has an application record; inspect it before starting another review".into());
        }
    }
    let context = document_visual_context(ws, &scope.job)?;
    let (name, bytes, ()) =
        document_read_routes::read_source(ws, id, "Document not found", |name| {
            if name.to_ascii_lowercase().ends_with(".pdf") {
                Ok(())
            } else {
                Err("Convert the final document to PDF first".into())
            }
        })?;
    let model = model_preferences::ModelSelection::configured(ws)?;
    document_visual::start(task_id, model, bytes, context, ws, scope, &name)
        .map_err(RequestError::from)
}

/// Collects the task and original document/job in `body`. Returns progress,
/// complete or partial advisory findings, or a failed result with the
/// archived attempt receipt. Legacy task-only readers remain supported.
/// # Errors
/// Rejects missing, mismatched or unavailable task identity.
fn visual_review_status(body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    let scope = document_visual_scope(body, id)?;
    document_visual::poll(id, scope.as_ref()).map_err(RequestError::from)
}

/// Requests cancellation for the task and original document/job in `body`.
/// Returns whether stop was requested; a completed result remains available.
/// Legacy task-only cancellation remains supported.
/// # Errors
/// Rejects invalid or mismatched scope or an unavailable task.
fn visual_review_cancel(body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    let scope = document_visual_scope(body, id)?;
    document_visual::cancel(id, scope.as_ref()).map_err(RequestError::from)
}

/// Admits or replays qualification review for the saved document in `body`.
/// Reads original bytes from `ws` and starts a model worker only for new work.
/// Returns the original task receipt. No candidate fact is added.
/// # Errors
/// Rejects mismatched identity, missing source or unavailable model work.
fn suggest(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = body["id"].as_str().ok_or("missing document id")?;
    let task_id = form_admission_id(
        body,
        doc_suggest::ADMISSION_PREFIX,
        "Invalid document review request ID",
    )?;
    let stable = body.get("request_id").is_some();
    if stable {
        if id.is_empty() {
            return Err("missing document id".into());
        }
        if let Some(result) = doc_suggest::replay_admission(&task_id, id)? {
            return Ok(result);
        }
    }
    let (name, bytes, ()) =
        document_read_routes::read_source(ws, id, "document not found", |_| Ok(()))?;
    let model = model_preferences::ModelSelection::configured(ws)?;
    doc_suggest::start(task_id, model, name, bytes, stable.then(|| id.to_owned()))
        .map_err(RequestError::from)
}

/// Collects the task and optional original document in `body`. Checks that
/// the scoped saved document still exists in `ws` before returning completed
/// excerpts. Returns progress, excerpts or a terminal status.
/// # Errors
/// Rejects invalid or mismatched scope, unavailable task or workspace error.
fn suggest_status(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    let scope = document_review_scope(body, id)?;
    let mut result = doc_suggest::poll_scoped(id, scope)?;
    if let Some(document) = scope {
        if result["status"] == "complete" && ws.document_info(document)?.is_none() {
            result = json!({"status":"failed","task_id":id,"document_id":document,
                "document_sha256":result["document_sha256"],"error":"The original document is no longer available"});
        }
    }
    Ok(result)
}

/// Requests cancellation for the task and original document in `body`.
/// Returns stopping or finished status; existing legacy readers are supported.
/// # Errors
/// Rejects invalid or mismatched scope or an unavailable task.
fn suggest_cancel(body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    let scope = document_review_scope(body, id)?;
    doc_suggest::cancel_scoped(id, scope).map_err(RequestError::from)
}
