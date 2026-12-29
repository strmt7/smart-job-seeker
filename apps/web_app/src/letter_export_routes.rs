//! HTTP ownership for reviewed PDF export and saved export text rechecks.

use crate::{
    attempt_record, draft_review, draft_task, json_reply, letter_export, load_draft_result, now,
    random_id, request_error::RequestError,
};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_domain::{ApplicationState, JobIdentityId};
use waypoint_workspace::Workspace;

/// Handles export or recheck POST requests and writes the JSON response.
/// The workspace stores the job and export evidence, and the task owner holds
/// pending and terminal results. Returns None for unrelated routes.
///
/// # Errors
/// Invalid or stale input, missing evidence and task failures can prevent a
/// request from succeeding.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &Workspace,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let result = match path {
        "/api/letter/export-start" => start(ws, body),
        "/api/letter/export-pending" => pending(),
        "/api/letter/export-status" => status(ws, body),
        "/api/documents/export-text-recheck-start" => start_recheck(ws, body),
        "/api/documents/export-text-recheck-status" => recheck_status(ws, body),
        _ => return None,
    };
    Some(result.map(|value| json_reply(stream, "200 OK", value)))
}

/// Admits a reviewed CV or cover letter for the saved role and current draft
/// context. An optional draft ID supplies generation evidence to the export.
/// A client request ID recovers the admission only for the same reviewed inputs.
fn start(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    if body["reviewed"].as_bool() != Some(true) {
        return Err("Review the letter before exporting".into());
    }
    let id = JobIdentityId::new(body["id"].as_str().ok_or("missing job id")?)
        .map_err(|e| e.to_string())?;
    let inputs = || -> Result<_, RequestError> {
        let kind = body["kind"].as_str().unwrap_or("cover_letter");
        if !matches!(kind, "cv" | "cover_letter") {
            return Err("Unknown document type".into());
        }
        let text = body["text"].as_str().ok_or("missing document text")?;
        let digest = body["context_digest"]
            .as_str()
            .ok_or("Draft context is missing; draft again")?;
        Ok((kind, text, digest))
    };
    let draft_identifier = || -> Result<_, RequestError> {
        match body.get("draft_id") {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(draft_id)) if !draft_id.is_empty() && draft_id.len() <= 128 => {
                Ok(Some(draft_id.as_str()))
            }
            _ => Err("Invalid draft identifier".into()),
        }
    };
    let admission = match body.get("request_id") {
        None => None,
        Some(Value::String(key))
            if key.len() == 32
                && key
                    .bytes()
                    .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')) =>
        {
            let (kind, text, digest) = inputs()?;
            let draft_id = draft_identifier()?;
            let task_id = format!("reviewed-{key}");
            let bytes = serde_json::to_vec(&(id.as_str(), kind, text, digest, draft_id))
                .map_err(|error| error.to_string())?;
            let request_hash = waypoint_domain::sha256_hex(&bytes);
            if let Some(provenance_available) =
                letter_export::admission(ws, &task_id, &request_hash)?
            {
                return Ok(json!({"task_id":task_id,"provenance_available":provenance_available}));
            }
            Some((task_id, request_hash))
        }
        _ => return Err("Invalid export request ID".into()),
    };
    let (kind, text, digest, parent) = ws.read_snapshot(|ws| -> Result<_, RequestError> {
        let job = ws
            .job(&id)
            .map_err(|e| e.to_string())?
            .ok_or("Job not found")?;
        if !matches!(
            job.state,
            ApplicationState::Shortlisted | ApplicationState::Prepared
        ) {
            return Err("Shortlist the job before exporting".into());
        }
        let (kind, text, digest) = inputs()?;
        let (current, _) = draft_review::context_for_job(ws, &job, kind)?;
        if current != digest {
            return Err(
                "The job, qualifications, profile or template changed; draft and review again"
                    .into(),
            );
        }
        let parent = if let Some(task) = draft_identifier()? {
            let parent = ws.preparation_for_draft(task)?;
            if let Some(batch) = &parent {
                if admission.is_none() {
                    return Err("A batch PDF requires an export request ID.".into());
                }
                if !crate::preparation::current_result(ws, &json!(batch), &id, task, kind)? {
                    return Err(
                        "The job or its duplicate listings changed. Review the batch again.".into(),
                    );
                }
            }
            parent
        } else {
            None
        };
        Ok((kind, text, digest, parent))
    })?;
    let mut draft_provenance = match draft_identifier()? {
        None => None,
        Some(draft_id) => match load_draft_result(ws, &id, draft_id) {
            Ok(cached) if cached["status"] == "complete" => Some(draft_task::export_provenance(
                &cached,
                draft_id,
                id.as_str(),
                kind,
                digest,
                text,
            )?),
            Ok(_) => None,
            Err(error) if error == "Draft task not found" => None,
            Err(error) => return Err(error.into()),
        },
    };
    if let Some(batch) = parent {
        let provenance = draft_provenance
            .as_mut()
            .ok_or("The saved batch draft is missing.")?;
        provenance["batch_id"] = json!(batch);
    }
    let (task_id, request_hash) = match admission {
        Some((task_id, hash)) => (task_id, Some(hash)),
        None => (random_id()?, None),
    };
    let provenance_available = letter_export::start(letter_export::ExportRequest {
        id: task_id.clone(),
        request_hash,
        job_id: id.as_str().to_owned(),
        kind: kind.to_owned(),
        text: text.to_owned(),
        digest: digest.to_owned(),
        draft_provenance,
    })?;
    Ok(json!({"task_id":task_id,"provenance_available":provenance_available}))
}

/// Returns the pending export task and its owning job, or a null task ID.
fn pending() -> Result<Value, RequestError> {
    let pending = letter_export::pending()?;
    Ok(match pending {
        Some((task_id, job_id)) => json!({"task_id":task_id,"job_id":job_id}),
        None => json!({"task_id":null}),
    })
}

/// Collects or replays an export by its exact task ID and optional saved job.
fn status(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    let job = match body.get("job_id") {
        None | Some(Value::Null) => None,
        Some(Value::String(job)) => {
            Some(JobIdentityId::new(job.as_str()).map_err(|error| error.to_string())?)
        }
        Some(_) => return Err("Invalid export job ID".into()),
    };
    Ok(letter_export::poll(id, ws, job.as_ref())?)
}

/// Returns the task ID for the saved PDF and its original export attempt.
/// Repeating the same request recovers an uncollected check for the same bytes.
fn start_recheck(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let job = JobIdentityId::new(body["job_id"].as_str().ok_or("missing job id")?)
        .map_err(|e| e.to_string())?;
    let document = body["document_id"].as_str().ok_or("missing document id")?;
    let pdf = ws
        .document_content(document)
        .map_err(|e| e.to_string())?
        .ok_or("Document not found")?;
    let lookup = match body.get("attempt_id") {
        Some(value) => attempt_record::matching_generated_evidence_for_attempt(
            ws,
            &job,
            document,
            &pdf,
            value.as_str().ok_or("invalid attempt id")?,
        )?,
        None => attempt_record::matching_generated_evidence(ws, &job, document, &pdf)?,
    };
    if lookup.incomplete {
        return Err(
            "Export records could not be checked completely; review the document manually".into(),
        );
    }
    let evidence = lookup.found.ok_or("Matching export record not found")?;
    let text = evidence
        .reviewed_text
        .ok_or("This older export has no bound reviewed text; export again or review manually")?;
    let task_id = letter_export::start_recheck(&job, document, evidence.attempt_id, pdf, text)?;
    Ok(json!({"task_id":task_id}))
}

/// Collects or replays a text recheck by task ID. The PDF and reviewed text
/// must still match the captured export before the receipt is recorded.
fn recheck_status(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    let mut result = letter_export::poll_recheck(id)?;
    if result["status"] == "complete" && result["validated"] != true {
        let job = JobIdentityId::new(result["job_id"].as_str().ok_or("missing job id")?)
            .map_err(|e| e.to_string())?;
        let document = result["document_id"]
            .as_str()
            .ok_or("missing document id")?;
        let current = ws.document_content(document).map_err(|e| e.to_string())?;
        let current = current.filter(|pdf| {
            waypoint_domain::sha256_hex(pdf) == result["pdf_sha256"].as_str().unwrap_or("")
        });
        let matched = current
            .as_ref()
            .and_then(|pdf| {
                attempt_record::matching_generated_evidence_for_attempt(
                    ws,
                    &job,
                    document,
                    pdf,
                    result["attempt_id"].as_str()?,
                )
                .ok()
            })
            .filter(|lookup| !lookup.incomplete)
            .and_then(|lookup| lookup.found)
            .filter(|found| Some(found.attempt_id.as_str()) == result["attempt_id"].as_str())
            .and_then(|found| found.reviewed_text)
            .is_some_and(|text| {
                waypoint_domain::sha256_hex(&text) == result["text_sha256"].as_str().unwrap_or("")
            });
        if !matched {
            result = json!({"status":"failed","error":"The saved PDF or reviewed text changed during the recheck; review again"});
        } else {
            let saved =
                attempt_record::record_export_text_recheck(ws, &job, &result, now()).is_ok();
            result["record_saved"] = json!(saved);
            result["validated"] = json!(true);
        }
    }
    if result["status"] != "running" {
        result = letter_export::complete_recheck(id, result)?;
    }
    Ok(result)
}
