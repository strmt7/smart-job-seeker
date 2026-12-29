//! Explicit user-reviewed cover letter export. The original template is not modified.
use crate::request_error::RequestError;
use serde_json::{json, Value};
use std::{
    io::{Cursor, Write},
    sync::Mutex,
};
use waypoint_domain::{sha256_hex, JobIdentityId};
use waypoint_workspace::Workspace;

use crate::attempt_record::MAX_REVIEWED_EXPORT_EVIDENCE_BYTES;

struct Task {
    id: String,
    request_hash: Option<String>,
    job_id: String,
    kind: String,
    digest: String,
    reviewed_text: String,
    draft_provenance: Option<Value>,
    result: Option<Result<(Vec<u8>, Value), String>>,
}
static TASK: Mutex<Option<Task>> = Mutex::new(None);
struct CompletedExport {
    id: String,
    job_id: String,
    request_hash: Option<String>,
    provenance_available: bool,
    outcome: Value,
}
static COMPLETED: Mutex<Option<CompletedExport>> = Mutex::new(None);
const UNCONFIRMED_ARCHIVE: &str =
    "Confirmation of the application record is unavailable. The PDF is saved.";

struct RecheckTask {
    id: String,
    job: String,
    document: String,
    attempt: String,
    pdf_hash: String,
    text_hash: String,
    outcome: Option<Value>,
}
static RECHECK: Mutex<Option<RecheckTask>> = Mutex::new(None);
static RECHECK_COMPLETED: Mutex<Option<(String, Value)>> = Mutex::new(None);

/// Starts a selectable-text check for the exact saved job, document and
/// attempt. The PDF and reviewed text bytes identify the comparison. Returns
/// the task ID, including for a repeat request before collection.
///
/// # Errors
/// Reports an unavailable task owner or an unrelated running recheck.
/// Reports unavailable admission or OS thread startup failure without replacing retained work.
pub(crate) fn start_recheck(
    job: &JobIdentityId,
    document: &str,
    attempt: String,
    pdf: Vec<u8>,
    text: Vec<u8>,
) -> Result<String, String> {
    let pdf_hash = waypoint_domain::sha256_hex(&pdf);
    let text_hash = waypoint_domain::sha256_hex(&text);
    let mut task = RECHECK.lock().map_err(|_| "PDF text recheck unavailable")?;
    if let Some(active) = task.as_ref() {
        if active.job == job.as_str()
            && active.document == document
            && active.attempt == attempt
            && active.pdf_hash == pdf_hash
            && active.text_hash == text_hash
        {
            return Ok(active.id.clone());
        }
        if active.outcome.is_none() {
            return Err("A PDF text recheck is running".into());
        }
    }
    let id = crate::random_id()?;
    let worker_id = id.clone();
    crate::task_slot::spawn(
        &mut task,
        RecheckTask {
            id: id.clone(),
            job: job.as_str().to_owned(),
            document: document.to_owned(),
            attempt,
            pdf_hash,
            text_hash,
            outcome: None,
        },
        "pdf-text-recheck",
        move || {
            let result = std::panic::catch_unwind(|| {
            crate::convert_task::compare_pdf_text(
                &text,
                crate::pdf_extract::extract_checked_with_coverage(&pdf),
            )
        })
        .unwrap_or_else(
            |_| json!({"status":"unavailable","reason":"PDF text recheck stopped unexpectedly"}),
        );
            if let Ok(mut tasks) = RECHECK.lock() {
                if let Some(task) = tasks.as_mut().filter(|task| task.id == worker_id) {
                    task.outcome = Some(result);
                }
            }
        },
    )
    .map_err(|_| "PDF text recheck could not start")?;
    Ok(id)
}

/// Returns running or terminal PDF text recheck evidence for the exact task, including the saved
/// job, document, attempt and digests when complete.
///
/// # Errors
/// Reports unavailable task state or unknown recheck.
pub fn poll_recheck(id: &str) -> Result<Value, String> {
    let tasks = RECHECK.lock().map_err(|_| "PDF text recheck unavailable")?;
    let Some(task) = tasks.as_ref().filter(|task| task.id == id) else {
        return RECHECK_COMPLETED
            .lock()
            .map_err(|_| "PDF text recheck unavailable")?
            .as_ref()
            .filter(|(task_id, _)| task_id == id)
            .map(|(_, value)| value.clone())
            .ok_or_else(|| "PDF text recheck not found".into());
    };
    Ok(match &task.outcome {
        None => json!({"status":"running"}),
        Some(check) => {
            json!({"status":"complete","job_id":task.job,"document_id":task.document,"attempt_id":task.attempt,"pdf_sha256":task.pdf_hash,"text_sha256":task.text_hash,"text_check":check})
        }
    })
}

/// Moves the matching finished PDF text recheck into its completed cache with the supplied result
/// and returns that result, or replays existing completion.
///
/// # Errors
/// Reports unavailable state or missing finished recheck.
pub fn complete_recheck(id: &str, result: Value) -> Result<Value, String> {
    let mut tasks = RECHECK.lock().map_err(|_| "PDF text recheck unavailable")?;
    let mut completed = RECHECK_COMPLETED
        .lock()
        .map_err(|_| "PDF text recheck unavailable")?;
    if tasks
        .as_ref()
        .is_some_and(|task| task.id == id && task.outcome.is_some())
    {
        *completed = Some((id.to_owned(), result.clone()));
        *tasks = None;
        Ok(result)
    } else {
        completed
            .as_ref()
            .filter(|(task_id, _)| task_id == id)
            .map(|(_, value)| value.clone())
            .ok_or_else(|| "PDF text recheck not found".into())
    }
}
/// Returns the retained export task ID and its job ID, if present.
///
/// # Errors
/// Reports unavailable export state.
pub fn pending() -> Result<Option<(String, String)>, String> {
    Ok(TASK
        .lock()
        .map_err(|_| "Export state unavailable")?
        .as_ref()
        .map(|task| (task.id.clone(), task.job_id.clone())))
}
/// Recovers the provenance flag for a keyed export `id` and `request_hash`.
/// A different input using the same ID is refused. Reads a saved receipt when
/// the process no longer holds the request.
pub(crate) fn admission(
    ws: &Workspace,
    id: &str,
    request_hash: &str,
) -> Result<Option<bool>, RequestError> {
    let task = TASK.lock().map_err(|_| "Export state unavailable")?;
    let active = retained_admission(task.as_ref(), id, request_hash)?;
    drop(task);
    if active.is_some() {
        return Ok(active);
    }
    match ws.reviewed_export_receipt(id)? {
        Some(saved) if saved.request_hash == request_hash => Ok(Some(saved.provenance_available)),
        Some(_) => Err("This export request ID belongs to a different reviewed draft".into()),
        None => Ok(None),
    }
}

fn retained_admission(
    task: Option<&Task>,
    id: &str,
    request_hash: &str,
) -> Result<Option<bool>, String> {
    let completed = COMPLETED.lock().map_err(|_| "Export state unavailable")?;
    let binding = task
        .filter(|task| task.id == id)
        .map(|task| {
            (
                task.request_hash.as_deref(),
                task.draft_provenance.is_some(),
            )
        })
        .or_else(|| {
            let completed = completed.as_ref().filter(|completed| completed.id == id)?;
            Some((
                completed.request_hash.as_deref(),
                completed.provenance_available,
            ))
        });
    match binding {
        Some((Some(saved), provenance)) if saved == request_hash => Ok(Some(provenance)),
        Some(_) => Err("This export request ID belongs to a different reviewed draft".into()),
        None => Ok(None),
    }
}

pub(crate) struct ExportRequest {
    pub id: String,
    pub request_hash: Option<String>,
    pub job_id: String,
    pub kind: String,
    pub text: String,
    pub digest: String,
    pub draft_provenance: Option<Value>,
}

/// Starts a conversion for the reviewed `request` or reuses its keyed admission.
/// Returns whether generation provenance was retained. While a different task
/// owns the worker, a new conversion waits for explicit collection.
///
/// # Errors
/// Reports unavailable admission or OS thread startup failure without replacing retained work.
pub(crate) fn start(request: ExportRequest) -> Result<bool, String> {
    let ExportRequest {
        id,
        request_hash,
        job_id,
        kind,
        text,
        digest,
        draft_provenance,
    } = request;
    if !matches!(kind.as_str(), "cv" | "cover_letter") {
        return Err("Unknown document type".into());
    }
    if text.trim().is_empty() || text.len() > 16000 {
        return Err("Letter must contain up to 16000 bytes of text".into());
    }
    if text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err("Letter contains unsupported control characters".into());
    }
    let mut task = TASK.lock().map_err(|_| "Export state unavailable")?;
    if let Some(request_hash) = request_hash.as_deref() {
        if let Some(provenance) = retained_admission(task.as_ref(), &id, request_hash)? {
            return Ok(provenance);
        }
    }
    if task.is_some() {
        return Err("An export is running or awaiting its result".into());
    }
    let provenance_available = draft_provenance.is_some();
    crate::task_slot::spawn(
        &mut task,
        Task {
            id: id.clone(),
            request_hash,
            job_id,
            kind: kind.clone(),
            digest,
            reviewed_text: text.clone(),
            draft_provenance,
            result: None,
        },
        "letter-export",
        move || {
            let result = std::panic::catch_unwind(|| {
                let docx = build_docx(&text, &kind)?;
                let pdf = crate::document_convert::docx_to_pdf(&docx)?;
                let check = crate::convert_task::compare_docx_to_pdf(&docx, &pdf);
                Ok((pdf, check))
            })
            .unwrap_or_else(|_| Err("Letter export stopped unexpectedly".into()));
            if let Ok(mut task) = TASK.lock() {
                if let Some(task) = task.as_mut() {
                    if task.id == id {
                        task.result = Some(result)
                    }
                }
            }
        },
    )
    .map_err(|_| "Letter export could not start")?;
    Ok(provenance_available)
}
struct PublishedExport {
    document_id: String,
    pdf_digest: String,
    template: Result<Option<crate::draft_review::ExportTemplate>, String>,
    outcome: Value,
}

enum ExportPublication {
    Saved(PublishedExport),
    Rejected(&'static str),
}

/// Rechecks the saved context of `task` and publishes `pdf` and its keyed
/// receipt in the same writer transaction. The archive uses the captured template.
fn publish_export(
    ws: &Workspace,
    task: &Task,
    job_id: &JobIdentityId,
    pdf: &[u8],
    text_check: &Value,
) -> Result<ExportPublication, RequestError> {
    let pdf_digest = (pdf.len() <= 10 * 1024 * 1024).then(|| sha256_hex(pdf));
    ws.write_transaction(|ws| {
        let source = match crate::draft_review::read_export_source(ws, job_id, &task.kind) {
            Ok(source) if source.digest == task.digest => source,
            Err(RequestError::WorkspaceBusy) => return Err(RequestError::WorkspaceBusy),
            _ => return Ok(ExportPublication::Rejected(
                "The job, qualifications, profile or template changed during export; draft and review again",
            )),
        };
        let parent = task.draft_provenance.as_ref()
            .and_then(|e| e.get("batch_id").map(|batch| (batch, &e["draft_id"])));
        let binding = if let Some((batch, draft)) = parent {
            let request = batch.as_str().ok_or("Invalid preparation identity")?;
            let draft = draft.as_str().ok_or("Invalid prepared draft identity")?;
            if !crate::preparation::current_result(ws, batch, job_id, draft, &task.kind)? {
                return Ok(ExportPublication::Rejected(
                    "The selection or duplicate listings changed during export. Review the job again.",
                ));
            }
            Some((request, draft))
        } else {
            None
        };
        let Some(pdf_digest) = pdf_digest else {
            return Ok(ExportPublication::Rejected("Exported PDF exceeds 10 MiB"));
        };
        let job = source.job;
        let safe = |value: &str| -> String {
            let value: String = value
                .chars()
                .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
                .take(40)
                .collect();
            if value.trim().is_empty() {
                "position".into()
            } else {
                value.trim().to_owned()
            }
        };
        let prefix = if task.kind == "cv" { "cv" } else { "cover-letter" };
        let name = format!("{prefix}-{}-{}.pdf", safe(&job.employer), safe(&job.title));
        let document_id = crate::random_id()?;
        ws.add_document(&document_id, &name, pdf, crate::now())?;
        let outcome = json!({
            "status": "complete", "id": document_id, "name": name,
            "job_id": task.job_id, "kind": task.kind,
            "record_saved": false, "draft_provenance_saved": false,
            "record_error": UNCONFIRMED_ARCHIVE,
            "text_check": text_check,
        });
        if let Some(request_hash) = task.request_hash.as_deref() {
            let mut receipt = outcome.clone();
            receipt["archive_pending"] = json!({
                "context_sha256": task.digest,
                "pdf_sha256": pdf_digest.as_str(),
                "reviewed_text_sha256": waypoint_domain::sha256_hex(task.reviewed_text.as_bytes()),
                "reviewed_text": task.reviewed_text,
                "draft_provenance": task.draft_provenance,
                "template_name": source.template.as_ref().ok().and_then(Option::as_ref)
                    .map(|template| &template.name),
            });
            let bytes = serde_json::to_vec(&receipt).map_err(|error| error.to_string())?;
            ws.add_reviewed_export_receipt(
                &task.id, request_hash, job_id, &document_id, task.draft_provenance.is_some(), &bytes,
            )?;
        } else if binding.is_some() {
            return Err("A prepared PDF needs a saved export request.".into());
        }
        ws.record_job_pdf(waypoint_store::preparation::PublishedPdf {
            document: &document_id,
            job: job_id,
            kind: &task.kind,
            context: &task.digest,
            digest: &pdf_digest,
            text_matches: text_check["status"] == "matches",
        }, binding.map(|(batch, draft)| (batch, draft, task.id.as_str())))?;
        Ok(ExportPublication::Saved(PublishedExport {
            document_id,
            pdf_digest,
            template: source.template,
            outcome,
        }))
    })
}

fn saved_export_outcome(
    ws: &Workspace,
    id: &str,
    expected_job: Option<&JobIdentityId>,
) -> Result<Value, String> {
    let saved = ws
        .reviewed_export_receipt(id)
        .map_err(|error| error.to_string())?
        .ok_or("Letter export not found")?;
    check_export_job(expected_job, &saved.job_id)?;
    let mut outcome: Value = serde_json::from_slice(&saved.outcome)
        .map_err(|_| "The saved export receipt is unreadable")?;
    if outcome["status"] != "complete"
        || outcome["job_id"].as_str() != Some(saved.job_id.as_str())
        || outcome["id"].as_str() != Some(saved.document_id.as_str())
    {
        return Err("The saved export receipt does not match the published PDF".into());
    }
    let pending = outcome
        .as_object_mut()
        .and_then(|object| object.remove("archive_pending"));
    if let Some(pending) = pending {
        let job = JobIdentityId::new(saved.job_id.as_str()).map_err(|error| error.to_string())?;
        let confirmed = crate::attempt_record::finalized_reviewed_export(
            ws,
            &job,
            &saved.document_id,
            pending["pdf_sha256"].as_str(),
        )
        .is_ok_and(|archive| {
            pending["context_sha256"].as_str() == Some(archive.context_sha256.as_str())
                && outcome["kind"].as_str() == Some(archive.kind.as_str())
                && archive.evidence.is_some() == saved.provenance_available
                && archive.reviewed_text.as_deref().is_some_and(|text| {
                    pending["reviewed_text_sha256"].as_str()
                        == Some(waypoint_domain::sha256_hex(text).as_str())
                })
        });
        if confirmed || resume_export_archive(ws, &job, &saved, &outcome, &pending).is_ok() {
            outcome["record_saved"] = json!(true);
            outcome["record_error"] = Value::Null;
            outcome["draft_provenance_saved"] = json!(saved.provenance_available);
            finish_receipt(ws, id, &saved.request_hash, &outcome);
        }
    }
    Ok(outcome)
}

/// Creates the original archive after a restart if its attempt folder is
/// absent and the workspace still contains the exact reviewed inputs.
fn resume_export_archive(
    ws: &Workspace,
    job: &JobIdentityId,
    saved: &waypoint_store::reviewed_export_receipts::ReviewedExportReceipt,
    outcome: &Value,
    pending: &Value,
) -> Result<(), String> {
    let document_id = &saved.document_id;
    if !crate::attempt_record::application_archive_absent(ws, job, document_id)? {
        return Err("The existing reviewed export archive is incomplete".into());
    }
    let kind = outcome["kind"]
        .as_str()
        .ok_or("The saved export kind is missing")?;
    let text = pending["reviewed_text"]
        .as_str()
        .ok_or("The reviewed export text is unavailable")?;
    let provenance = pending
        .get("draft_provenance")
        .filter(|value| !value.is_null());
    if pending["reviewed_text_sha256"].as_str()
        != Some(waypoint_domain::sha256_hex(text.as_bytes()).as_str())
        || provenance.is_some() != saved.provenance_available
    {
        return Err("The saved review inputs are incomplete".into());
    }
    let source = ws
        .read_snapshot(|ws| crate::draft_review::read_export_source(ws, job, kind))
        .map_err(|error| error.to_string())?;
    let template = source.template?;
    if pending["context_sha256"].as_str() != Some(source.digest.as_str())
        || pending["template_name"].as_str()
            != template.as_ref().map(|template| template.name.as_str())
    {
        return Err("The workspace changed after the PDF was saved".into());
    }
    let pdf = ws
        .document_content(document_id)
        .map_err(|error| error.to_string())?
        .ok_or("The saved PDF is unavailable")?;
    let pdf_digest = sha256_hex(&pdf);
    if pending["pdf_sha256"].as_str() != Some(pdf_digest.as_str()) {
        return Err("The published PDF changed before archive recovery".into());
    }
    write_generated_record(
        ws,
        job,
        template.as_ref(),
        Some(document_id),
        ExportRecord {
            document_id,
            kind,
            text,
            pdf: &pdf,
            pdf_digest: &pdf_digest,
            context_digest: &source.digest,
            draft_provenance: provenance,
            text_check: &outcome["text_check"],
        },
    )
}

fn check_export_job(expected_job: Option<&JobIdentityId>, actual_job: &str) -> Result<(), String> {
    if expected_job.is_some_and(|job| job.as_str() != actual_job) {
        return Err("Letter export not found".into());
    }
    Ok(())
}

fn finish_receipt(ws: &Workspace, id: &str, request_hash: &str, outcome: &Value) {
    // The initial receipt already identifies the PDF. An archive confirmation
    // failure must leave the published PDF replayable.
    let updated = serde_json::to_vec(outcome)
        .map_err(|error| error.to_string())
        .and_then(|bytes| {
            ws.finish_reviewed_export_receipt(id, request_hash, &bytes)
                .map_err(|error| error.to_string())
        });
    if let Err(error) = updated {
        eprintln!("Could not update the reviewed export receipt: {error}");
    }
}

/// Collect a finished keyed batch export even if its browser tab has closed.
/// Keep the original poll path for archival recovery and never start another conversion.
pub(crate) fn collect_prepared(ws: &Workspace) -> Result<(), String> {
    let ready = TASK
        .lock()
        .map_err(|_| "Export state unavailable")?
        .as_ref()
        .filter(|t| {
            t.result.is_some()
                && t.request_hash.is_some()
                && t.draft_provenance
                    .as_ref()
                    .is_some_and(|p| p["batch_id"].is_string())
        })
        .map(|t| (t.id.clone(), t.job_id.clone()));
    if let Some((id, job)) = ready {
        let job = JobIdentityId::new(job).map_err(|e| e.to_string())?;
        poll(&id, ws, Some(&job))?;
    }
    Ok(())
}

/// Returns the running state, cached outcome or saved receipt for export `id`.
/// A supplied `expected_job` must match before collection or replay.
/// A database write failure keeps the converted PDF available for retry. An
/// archive failure keeps the published PDF and its pending receipt available.
pub(crate) fn poll(
    id: &str,
    ws: &Workspace,
    expected_job: Option<&JobIdentityId>,
) -> Result<Value, String> {
    let mut tasks = TASK.lock().map_err(|_| "Export state unavailable")?;
    let Some(task) = tasks.as_mut().filter(|task| task.id == id) else {
        let recent = COMPLETED
            .lock()
            .map_err(|_| "Export state unavailable")?
            .as_ref()
            .filter(|completed| completed.id == id)
            .map(|completed| {
                check_export_job(expected_job, &completed.job_id)
                    .map(|()| completed.outcome.clone())
            });
        drop(tasks);
        return match recent {
            Some(outcome) => outcome,
            None if id.len() == 41 && id.starts_with("reviewed-") => {
                saved_export_outcome(ws, id, expected_job)
            }
            None => Err("Letter export not found".into()),
        };
    };
    check_export_job(expected_job, &task.job_id)?;
    let Some(result) = task.result.take() else {
        return Ok(json!({"status":"running"}));
    };
    let job_id = JobIdentityId::new(&task.job_id).map_err(|error| error.to_string())?;
    let mut use_completed_cache = true;
    let output = match result {
        Err(error) => json!({"status":"failed","error":error}),
        Ok((pdf, text_check)) => match publish_export(ws, task, &job_id, &pdf, &text_check) {
            Ok(ExportPublication::Rejected(error)) => json!({"status":"failed","error":error}),
            Ok(ExportPublication::Saved(export)) => {
                let record = export.template.and_then(|template| {
                    write_generated_record(
                        ws,
                        &job_id,
                        template.as_ref(),
                        Some(&export.document_id),
                        ExportRecord {
                            document_id: &export.document_id,
                            kind: &task.kind,
                            text: &task.reviewed_text,
                            pdf: &pdf,
                            pdf_digest: &export.pdf_digest,
                            context_digest: &task.digest,
                            draft_provenance: task.draft_provenance.as_ref(),
                            text_check: &text_check,
                        },
                    )
                });
                let record_saved = record.is_ok();
                let mut outcome = export.outcome;
                outcome["record_saved"] = json!(record_saved);
                outcome["record_error"] = json!(record.err());
                outcome["draft_provenance_saved"] =
                    json!(record_saved && task.draft_provenance.is_some());
                if let Some(request_hash) = task.request_hash.as_deref() {
                    if record_saved {
                        finish_receipt(ws, id, request_hash, &outcome);
                    } else {
                        // The sealed receipt still has the exact inputs. The
                        // next status read can retry without a new conversion.
                        use_completed_cache = false;
                    }
                }
                outcome
            }
            Err(error) => {
                task.result = Some(Ok((pdf, text_check)));
                return Err(format!(
                    "PDF was created but could not be saved; retry the export status: {error}"
                ));
            }
        },
    };
    *COMPLETED.lock().map_err(|_| "Export state unavailable")? =
        use_completed_cache.then(|| CompletedExport {
            id: id.to_owned(),
            job_id: task.job_id.clone(),
            request_hash: task.request_hash.take(),
            provenance_available: task.draft_provenance.is_some(),
            outcome: output.clone(),
        });
    *tasks = None;
    Ok(output)
}
struct ExportRecord<'a> {
    document_id: &'a str,
    kind: &'a str,
    text: &'a str,
    pdf: &'a [u8],
    pdf_digest: &'a str,
    context_digest: &'a str,
    draft_provenance: Option<&'a Value>,
    text_check: &'a Value,
}

/// Writes the reviewed text, PDF and supplied source evidence for `job_id`.
/// The application record links the published document by its exact ID and
/// records the digests of the original bytes written to the archive.
///
/// # Errors
/// Returns an error when the disk workspace or evidence record cannot be written.
/// Evidence that exceeds the archive read limit is rejected before folder creation.
fn write_generated_record(
    ws: &Workspace,
    job_id: &JobIdentityId,
    template: Option<&crate::draft_review::ExportTemplate>,
    archive_attempt_id: Option<&str>,
    export: ExportRecord<'_>,
) -> Result<(), String> {
    let ExportRecord {
        document_id,
        kind,
        text,
        pdf,
        pdf_digest,
        context_digest,
        draft_provenance,
        text_check,
    } = export;
    let evidence_bytes = draft_provenance
        .map(|value| {
            let mut bytes = serde_json::to_vec_pretty(value).map_err(|error| error.to_string())?;
            if bytes.len() > MAX_REVIEWED_EXPORT_EVIDENCE_BYTES {
                bytes = serde_json::to_vec(value).map_err(|error| error.to_string())?;
                if bytes.len() > MAX_REVIEWED_EXPORT_EVIDENCE_BYTES {
                    return Err("Draft provenance exceeds the record limit".into());
                }
            }
            Ok::<_, String>(bytes)
        })
        .transpose()?;
    let attempt_id = match archive_attempt_id {
        Some(attempt_id) => attempt_id.to_owned(),
        None => crate::random_id()?,
    };
    let mut record =
        crate::attempt_record::AttemptRecord::start(ws, job_id, &attempt_id, crate::now())?
            .ok_or("Application record requires a disk workspace")?;
    let template_name = template
        .map(|template| record.material(&format!("original-{}", template.name), &template.bytes))
        .transpose()?;
    let text_name = record.material(&format!("reviewed-{kind}.txt"), text.as_bytes())?;
    let pdf_name = record.material(&format!("reviewed-{kind}.pdf"), pdf)?;
    let (provenance_name, evidence_sha) = evidence_bytes
        .map(|bytes| {
            let name = record.material("generated-draft-evidence.json", &bytes)?;
            Ok::<_, String>((name, sha256_hex(&bytes)))
        })
        .transpose()?
        .unzip();
    let template_hash = template.map(|template| waypoint_domain::sha256_hex(&template.bytes));
    let pdf_hash = pdf_digest;
    record.document_export_receipt(&json!({
        "document_id": document_id,
        "kind": kind,
        "pdf": pdf_name,
        "pdf_sha256": pdf_hash,
        "context_sha256": context_digest,
        "reviewed_text": text_name,
        "reviewed_text_sha256": waypoint_domain::sha256_hex(text.as_bytes()),
        "evidence": provenance_name,
        "evidence_sha256": evidence_sha,
        "template": template_name,
        "template_sha256": template_hash,
        "template_original_name": template.map(|template| &template.name),
    }))?;
    record.event(json!({
        "type": "draft_exported",
        "time": crate::now(),
        "kind": kind,
        "template": template_name,
        "template_sha256": template_hash,
        "reviewed_text": text_name,
        "pdf": pdf_name,
        "pdf_sha256": pdf_hash,
        "context_sha256": context_digest,
        "draft_provenance": provenance_name,
        "draft_edited": draft_provenance.map(|value| value["edited"].clone()),
        "text_check": text_check,
        "note": "Reviewed text exported in a simple layout. Template formatting is not preserved; no application was submitted.",
    }))?;
    record.status("manual_review", crate::now())?;
    Ok(())
}

#[cfg(test)]
fn record_generated(
    ws: &Workspace,
    job: &JobIdentityId,
    export: ExportRecord<'_>,
) -> Result<(), String> {
    let template = crate::draft_review::export_source(ws, job, export.kind)?.template?;
    write_generated_record(ws, job, template.as_ref(), None, export)
}

#[cfg(test)]
pub(crate) fn record_generated_fixture(
    ws: &Workspace,
    job: &JobIdentityId,
    document_id: &str,
    pdf: &[u8],
    context: &str,
) -> Result<(), String> {
    let evidence = json!({"edited":false,"draft":{"facts":["Fictional qualification"],"evidence_check":{"status":"completed"}}});
    record_generated(
        ws,
        job,
        ExportRecord {
            document_id,
            kind: "cv",
            text: "Fictional reviewed CV",
            pdf,
            pdf_digest: &sha256_hex(pdf),
            context_digest: context,
            draft_provenance: Some(&evidence),
            text_check: &json!({"status":"unavailable"}),
        },
    )
}

fn build_docx(text: &str, kind: &str) -> Result<Vec<u8>, String> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<_> = normalized.split('\n').collect();
    // Keep a short final closing/signature block on one page. This is layout
    // only: it never identifies a name, changes text or signs a document.
    let ending = lines
        .iter()
        .rposition(|line| !line.trim().is_empty())
        .and_then(|last| {
            let first = lines[..last]
                .iter()
                .rposition(|line| line.trim().is_empty())
                .map_or(0, |index| index + 1);
            (kind == "cover_letter"
                && last + 1 - first <= 3
                && lines[first..=last].iter().all(|line| line.len() <= 200))
            .then_some((first, last))
        });
    let mut body = String::new();
    for (index, line) in lines.iter().enumerate() {
        let escaped = quick_xml::escape::escape(*line);
        let properties = match ending {
            Some((first, last)) if index >= first && index < last => {
                "<w:pPr><w:keepNext/><w:keepLines/></w:pPr>"
            }
            Some((_, last)) if index == last => "<w:pPr><w:keepLines/></w:pPr>",
            _ => "",
        };
        body.push_str(&format!(
            "<w:p>{properties}<w:r><w:t xml:space=\"preserve\">{escaped}</w:t></w:r></w:p>"
        ));
    }
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440"/></w:sectPr></w:body></w:document>"#
    );
    let types = r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#;
    let rels = r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (name, data) in [
        ("[Content_Types].xml", types),
        ("_rels/.rels", rels),
        ("word/document.xml", document.as_str()),
    ] {
        zip.start_file(name, options).map_err(|e| e.to_string())?;
        zip.write_all(data.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(zip.finish().map_err(|e| e.to_string())?.into_inner())
}
#[cfg(test)]
mod tests {
    use serde_json::{json, Value};
    use std::{
        io::{Read, Write},
        net::{TcpListener, TcpStream},
        time::{Duration, Instant},
    };
    use waypoint_workspace::Workspace;

    static TASK_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// Sends one JSON request through the loopback handler for the fixture workspace.
    fn post(ws: &mut Workspace, path: &str, body: &Value) -> Value {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        post_on(&listener, ws, path, body)
    }

    fn post_on(listener: &TcpListener, ws: &mut Workspace, path: &str, body: &Value) -> Value {
        let port = listener.local_addr().unwrap().port();
        let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let body = body.to_string();
        write!(client, "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        crate::serve(&mut server, ws, &mut None, "fixture-token", port).unwrap();
        drop(server);
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        let (headers, content) = response.split_once("\r\n\r\n").unwrap();
        assert!(headers.starts_with("HTTP/1.1 200 OK"), "{response}");
        serde_json::from_str(content).unwrap()
    }

    /// Reads an owned task's terminal response through its status route.
    fn collect(ws: &mut Workspace, path: &str, started: &Value) -> Value {
        let id = started["task_id"].as_str().unwrap();
        let query = json!({"task_id":id});
        // One workspace listener and the browser's polling cadence. The two
        // serial workers (Office, PDF text) each have their own deadline.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let deadline = Instant::now() + crate::document_convert::CONVERSION_TEST_TIMEOUT;
        loop {
            let response = post_on(&listener, ws, path, &query);
            if response["status"] != "running" {
                return response;
            }
            assert!(Instant::now() < deadline, "{path} timed out");
            std::thread::sleep(Duration::from_secs(1));
        }
    }

    #[cfg(all(windows, feature = "sqlcipher"))]
    #[test]
    fn batch_pdf_survives_tab_loss_and_merge_cannot_publish_another_copy() {
        use waypoint_domain::{ApplicationState, JobIdentityId};
        use waypoint_store::preparation::{Outcome, Phase};

        let _draft = crate::draft_task::TEST_LOCK.lock().unwrap();
        let _export = TASK_TEST_LOCK.lock().unwrap();
        let root = tempfile::tempdir().unwrap();
        let mut ws = Workspace::open_encrypted(root.path()).unwrap();
        let add = |ws: &mut Workspace, link: &str| {
            let job = crate::manual_job::add(
                ws,
                &json!({
                    "url":link, "title":"Analyst", "employer":"Fictional Rail",
                    "description":"Review the evidence for service changes."
                }),
                1,
            )
            .unwrap();
            JobIdentityId::new(job["id"].as_str().unwrap()).unwrap()
        };
        let job = add(&mut ws, "https://example.org/first");
        ws.set_state(&job, ApplicationState::Shortlisted).unwrap();
        let batch_id = format!("b-{}", crate::random_id().unwrap());
        crate::preparation::start(
            &ws,
            &json!({"request_id":batch_id, "ids":[job], "kind":"cv"}),
        )
        .unwrap();
        let (version, mut batch) = ws.preparation_batch(None).unwrap().unwrap();
        let draft_id = batch.documents[0].task.clone();
        let digest = crate::draft_review::draft_context_digest(&ws, &job, "cv").unwrap();
        let result = json!({"status":"complete","job_id":job,"kind":"cv","digest":digest,
            "draft":{"kind":"cv","paragraphs":[{"text":"Fictional evidence.","facts":[1]}],"facts":["Fictional evidence."]}});
        ws.save_generated_draft(
            &draft_id,
            &job,
            "cv",
            1,
            &serde_json::to_vec(&result).unwrap(),
        )
        .unwrap();
        batch.phase = Phase::Finished;
        batch.documents[0].outcome = Outcome::Saved;
        assert!(ws.save_preparation(version, &batch).unwrap());

        let converted = |task: &str| {
            let mut evidence = crate::draft_task::export_provenance(
                &result,
                &draft_id,
                job.as_str(),
                "cv",
                &digest,
                "Reviewed text",
            )
            .unwrap();
            evidence["batch_id"] = json!(batch_id);
            *super::TASK.lock().unwrap() = Some(super::Task {
                id: task.into(),
                job_id: job.as_str().into(),
                request_hash: Some("a".repeat(64)),
                kind: "cv".into(),
                digest: digest.clone(),
                reviewed_text: "Reviewed text".into(),
                draft_provenance: Some(evidence),
                result: Some(Ok((
                    b"%PDF-fictional".to_vec(),
                    json!({"status":"matches"}),
                ))),
            });
        };
        let export = format!("reviewed-{}", crate::random_id().unwrap());
        converted(&export);
        super::collect_prepared(&ws).unwrap();
        super::collect_prepared(&ws).unwrap();
        assert!(super::pending().unwrap().is_none());
        let published = super::poll(&export, &ws, Some(&job)).unwrap();
        assert_eq!(published["record_saved"], true, "{published}");
        assert_eq!(ws.documents().unwrap().len(), 1);
        drop(ws);
        *super::COMPLETED.lock().unwrap() = None;

        let mut ws = Workspace::open_encrypted(root.path()).unwrap();
        let status = crate::preparation::status(&ws, &json!({})).unwrap();
        let pdf = &status["batch"]["documents"][0]["pdf"];
        assert_eq!(pdf["id"], published["id"]);
        assert_eq!(pdf["task"], export);
        let scope = json!({"request_id":batch_id,"draft_id":draft_id,"id":job,
            "kind":"cv","document_id":pdf["id"],"task_id":export});
        let read = crate::preparation::pdf(&ws, &scope).unwrap();
        assert_eq!(read["current"], true);
        assert!(read.get("archive_pending").is_none());
        for key in [
            "id",
            "kind",
            "document_id",
            "draft_id",
            "request_id",
            "task_id",
        ] {
            let mut other = scope.clone();
            other[key] = json!(format!("b-{}", crate::random_id().unwrap()));
            assert!(crate::preparation::pdf(&ws, &other).is_err(), "{key}");
        }
        let document = pdf["id"].as_str().unwrap();
        let compose = |id: &str| {
            json!({"id":job, "recipient":"archive@example.invalid",
            "subject":"Fictional analyst role", "message":"Local test only.", "documents":[id]})
        };
        let previous =
            crate::email_prepare::Preparation::admit(&ws, &compose(document), false).unwrap();
        let evidence = crate::attachment_source::Evidence::default();
        assert!(evidence
            .resolve(&ws, &job, document, b"%PDF-altered")
            .is_err());
        let verified = evidence
            .resolve(&ws, &job, document, b"%PDF-fictional")
            .unwrap();
        assert_eq!(verified.found.unwrap().attempt_id, document);
        assert!(!verified.incomplete);

        // Identical bytes and filename still refer to different reviews.
        let replacement = format!("reviewed-{}", crate::random_id().unwrap());
        converted(&replacement);
        super::collect_prepared(&ws).unwrap();
        let latest = ws.prepared_pdf(&draft_id).unwrap().unwrap().document;
        assert_ne!(latest, document);
        assert!(crate::preparation::pdf(&ws, &scope).is_err());
        assert!(previous.save(&ws).is_err_and(|e| e.contains("out of date")));
        assert!(crate::attachment_source::check(&ws, &job, document).is_err());
        let current =
            crate::email_prepare::Preparation::admit(&ws, &compose(&latest), false).unwrap();
        let saved = current.save(&ws).unwrap();
        assert_eq!(saved.receipt.mime_bytes, saved.mime.len());
        assert_eq!(saved.receipt.evidence_status(), "linked");
        let mut scope = scope;
        scope["document_id"] = json!(latest);
        scope["task_id"] = json!(replacement);
        assert_eq!(
            crate::preparation::pdf(&ws, &scope).unwrap()["current"],
            true
        );

        let second = format!("reviewed-{}", crate::random_id().unwrap());
        converted(&second);
        let mirror = add(&mut ws, "https://example.org/second");
        let wrong_job = crate::attachment_source::check(&ws, &mirror, &latest);
        assert!(wrong_job.is_err_and(|e| e.to_string().contains("another job")));
        ws.select_duplicate_pair(&job, &mirror).unwrap().unwrap();
        assert!(ws.decide_duplicate(&job, &mirror, true).unwrap());
        super::collect_prepared(&ws).unwrap();
        assert_eq!(
            super::poll(&second, &ws, Some(&job)).unwrap()["status"],
            "failed"
        );
        assert!(ws.reviewed_export_receipt(&second).unwrap().is_none());
        assert_eq!(ws.documents().unwrap().len(), 2);
        assert_eq!(
            crate::preparation::pdf(&ws, &scope).unwrap()["current"],
            false
        );
        assert!(crate::attachment_source::check(&ws, &job, &latest).is_err());
        assert!(current.acknowledge(&ws, &saved.receipt).is_err());
        let library = json!({"id":job,"draft_id":draft_id});
        assert_eq!(
            crate::draft_review::read(&ws, &library).unwrap()["current"],
            false
        );
        let stale = json!({"id":job, "draft_id":draft_id, "kind":"cv", "text":"Reviewed text",
            "context_digest":digest,"reviewed":true,"request_id":crate::random_id().unwrap()});
        let error = crate::letter_export_routes::reply(
            &mut Vec::new(),
            &ws,
            "/api/letter/export-start",
            &stale,
        )
        .unwrap()
        .unwrap_err();
        assert!(error.to_string().contains("duplicate listings"), "{error}");
        assert!(super::pending().unwrap().is_none());
    }

    #[test]
    fn completed_export_cannot_be_replaced_before_collection() {
        let _guard = TASK_TEST_LOCK.lock().unwrap();
        *super::TASK.lock().unwrap() = Some(super::Task {
            id: "first".into(),
            request_hash: None,
            job_id: "fictional".into(),
            kind: "cv".into(),
            digest: "fixture".into(),
            reviewed_text: "Fictional text".into(),
            draft_provenance: None,
            result: Some(Err("Fictional conversion error".into())),
        });
        let error = super::start(super::ExportRequest {
            id: "second".into(),
            request_hash: None,
            job_id: "fictional".into(),
            kind: "cv".into(),
            text: "Fictional text".into(),
            digest: "fixture".into(),
            draft_provenance: None,
        })
        .unwrap_err();
        assert!(error.contains("awaiting its result"));
        assert_eq!(
            super::pending().unwrap(),
            Some(("first".into(), "fictional".into()))
        );
        let ws = waypoint_workspace::Workspace::in_memory().unwrap();
        assert_eq!(
            super::poll("first", &ws, None).unwrap()["error"],
            "Fictional conversion error"
        );
        assert_eq!(
            super::poll("first", &ws, None).unwrap()["error"],
            "Fictional conversion error"
        );
        let mut ws = ws;
        let job_id = waypoint_domain::JobIdentityId::new("fictional").unwrap();
        ws.import_manual_job(
            waypoint_store::StoredJob {
                id: job_id.clone(),
                title: "Role".into(),
                employer: "Example".into(),
                location: String::new(),
                state: waypoint_domain::ApplicationState::Shortlisted,
                canonical_url: Some("https://example.org/job".into()),
                content_hash: None,
                first_seen: None,
                last_seen: None,
                remote: false,
                source: "user_supplied_url".into(),
                requisition_id: None,
                posted_at: None,
            },
            Some("Fictional role"),
        )
        .unwrap();
        let digest = crate::draft_context_digest(&ws, &job_id, "cv").unwrap();
        *super::TASK.lock().unwrap() = Some(super::Task {
            id: "stale".into(),
            request_hash: None,
            job_id: "fictional".into(),
            kind: "cv".into(),
            digest,
            reviewed_text: "Fictional text".into(),
            draft_provenance: None,
            result: Some(Ok((
                b"%PDF-fictional".to_vec(),
                json!({"status":"unavailable"}),
            ))),
        });
        ws.add_fact(
            "New qualification",
            waypoint_workspace::FactOrigin::UserAttested,
        )
        .unwrap();
        let result = super::poll("stale", &ws, None).unwrap();
        assert_eq!(result["status"], "failed");
        assert!(ws.documents().unwrap().is_empty());
    }
    #[test]
    fn changed_template_rejects_pending_export_and_replays_the_failure() {
        let _guard = TASK_TEST_LOCK.lock().unwrap();
        let mut ws = waypoint_workspace::Workspace::in_memory().unwrap();
        let role = crate::manual_job::add(
            &mut ws,
            &json!({"url":"https://example.org/template-role","title":"Fictional editor","employer":"Fictional press"}),
            1,
        )
        .unwrap();
        let job = waypoint_domain::JobIdentityId::new(role["id"].as_str().unwrap()).unwrap();
        ws.add_document("first-template", "first.docx", b"first template", 1)
            .unwrap();
        ws.add_document("second-template", "second.docx", b"second template", 1)
            .unwrap();
        ws.save_candidate_profile(&json!({"cv_template_id":"first-template"}).to_string())
            .unwrap();
        let digest = crate::draft_context_digest(&ws, &job, "cv").unwrap();
        *super::TASK.lock().unwrap() = Some(super::Task {
            id: "template-export".into(),
            request_hash: None,
            job_id: job.as_str().into(),
            kind: "cv".into(),
            digest,
            reviewed_text: "Fictional reviewed text".into(),
            draft_provenance: None,
            result: Some(Ok((
                b"%PDF-fictional".to_vec(),
                json!({"status":"unavailable"}),
            ))),
        });
        ws.save_candidate_profile(&json!({"cv_template_id":"second-template"}).to_string())
            .unwrap();

        let query = json!({"task_id":"template-export"});
        let first = post(&mut ws, "/api/letter/export-status", &query);
        assert_eq!(first["status"], "failed");
        assert!(first["error"]
            .as_str()
            .unwrap()
            .contains("template changed"));
        assert_eq!(post(&mut ws, "/api/letter/export-status", &query), first);
        assert_eq!(ws.documents().unwrap().len(), 2);
    }
    #[test]
    fn export_retries_after_writer_contention_and_replays_without_duplicate_files() {
        let _guard = TASK_TEST_LOCK.lock().unwrap();
        use waypoint_domain::{ApplicationState, JobIdentityId};
        use waypoint_store::StoredJob;
        let root = tempfile::tempdir().unwrap();
        let mut ws = Workspace::open(root.path()).unwrap();
        ws.set_store_busy_timeout(Duration::ZERO).unwrap();
        let id = JobIdentityId::new("fictional-replay").unwrap();
        ws.import_job(StoredJob {
            id: id.clone(),
            title: "Role".into(),
            employer: "Example".into(),
            location: String::new(),
            state: ApplicationState::Shortlisted,
            canonical_url: None,
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: false,
            source: "user_supplied_url".into(),
            requisition_id: None,
            posted_at: None,
        })
        .unwrap();
        let digest = crate::draft_context_digest(&ws, &id, "cv").unwrap();
        let body = json!({"id":id.as_str(),"kind":"cv","text":"Fictional text",
            "context_digest":digest,"reviewed":true,"request_id":"abababababababababababababababab"});
        let task_id = "reviewed-abababababababababababababababab";
        let request_hash = waypoint_domain::sha256_hex(
            &serde_json::to_vec(&(id.as_str(), "cv", "Fictional text", &digest, None::<&str>))
                .unwrap(),
        );
        *super::TASK.lock().unwrap() = Some(super::Task {
            id: task_id.into(),
            request_hash: Some(request_hash),
            job_id: id.as_str().into(),
            kind: "cv".into(),
            digest,
            reviewed_text: "Fictional text".into(),
            draft_provenance: None,
            result: Some(Ok((
                b"%PDF-fictional".to_vec(),
                json!({"status":"unavailable"}),
            ))),
        });
        let start = || {
            crate::letter_export_routes::reply(
                &mut Vec::new(),
                &ws,
                "/api/letter/export-start",
                &body,
            )
            .unwrap()
        };
        let collect = || super::poll(task_id, &ws, None);
        let unrelated = JobIdentityId::new("unrelated-role").unwrap();
        assert_eq!(
            super::poll(task_id, &ws, Some(&unrelated)).unwrap_err(),
            "Letter export not found"
        );
        assert!(ws.documents().unwrap().is_empty());
        let mut changed = body.clone();
        changed["text"] = json!("A different reviewed draft");
        assert!(crate::letter_export_routes::reply(
            &mut Vec::new(),
            &ws,
            "/api/letter/export-start",
            &changed
        )
        .unwrap()
        .unwrap_err()
        .to_string()
        .contains("different reviewed draft"));
        start().unwrap();
        let mut competing = rusqlite::Connection::open(ws.db_path.as_ref().unwrap()).unwrap();
        let reservation = competing
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .unwrap();
        let error = collect().unwrap_err();
        assert!(error.contains("retry the export status"), "{error}");
        assert_eq!(
            super::pending().unwrap(),
            Some((task_id.into(), id.as_str().into()))
        );
        let count = reservation
            .query_row("SELECT COUNT(*) FROM documents", [], |row| {
                row.get::<_, usize>(0)
            })
            .unwrap();
        assert_eq!(count, 0);
        let receipt_count = reservation
            .query_row("SELECT COUNT(*) FROM reviewed_export_receipts", [], |row| {
                row.get::<_, usize>(0)
            })
            .unwrap();
        assert_eq!(receipt_count, 0);
        reservation.rollback().unwrap();
        let archive_root = root.path().join("application-records");
        std::fs::write(&archive_root, "Fictional unavailable archive directory").unwrap();
        let unavailable = collect().unwrap();
        assert_eq!(unavailable["status"], "complete");
        assert_eq!(unavailable["record_saved"], false);
        assert!(unavailable["record_error"].is_string());
        assert!(unavailable.get("archive_pending").is_none());
        assert_eq!(super::pending().unwrap(), None);
        assert_eq!(ws.documents().unwrap().len(), 1);
        std::fs::remove_file(archive_root).unwrap();
        assert!(super::poll(task_id, &ws, Some(&unrelated)).is_err());
        let first = collect().unwrap();
        assert_eq!(first["status"], "complete");
        assert_eq!(first["record_saved"], true);
        assert_eq!(first["id"], unavailable["id"]);
        assert_eq!(first["text_check"]["status"], "unavailable");
        start().unwrap();
        assert_eq!(collect().unwrap(), first);
        assert_eq!(
            super::poll(task_id, &ws, Some(&unrelated)).unwrap_err(),
            "Letter export not found"
        );
        assert_eq!(ws.documents().unwrap().len(), 1);
        assert!(super::poll("other", &ws, None).is_err());

        // A restart loses the process cache but keeps the request and its PDF.
        *super::COMPLETED.lock().unwrap() = None;
        drop(competing);
        drop(ws);
        let mut reopened = Workspace::open(root.path()).unwrap();
        assert_eq!(super::poll(task_id, &reopened, None).unwrap(), first);
        assert_eq!(
            super::poll(task_id, &reopened, Some(&unrelated)).unwrap_err(),
            "Letter export not found"
        );
        assert_eq!(
            post(
                &mut reopened,
                "/api/letter/export-status",
                &json!({"task_id":task_id, "job_id":id})
            ),
            first
        );
        assert_eq!(
            post(&mut reopened, "/api/letter/export-start", &body)["task_id"],
            task_id
        );
        assert!(super::pending().unwrap().is_none());
        assert_eq!(reopened.documents().unwrap().len(), 1);
        let refusal = crate::letter_export_routes::reply(
            &mut Vec::new(),
            &reopened,
            "/api/letter/export-start",
            &changed,
        )
        .unwrap()
        .unwrap_err();
        assert!(refusal.to_string().contains("different reviewed draft"));
    }

    #[test]
    fn interrupted_archive_keeps_the_published_pdf_and_its_request() {
        let _guard = TASK_TEST_LOCK.lock().unwrap();
        let root = tempfile::tempdir().unwrap();
        let mut ws = Workspace::open(root.path()).unwrap();
        let job = crate::manual_job::add(
            &mut ws,
            &json!({"url":"https://example.invalid/interrupted-export","title":"Fictional editor","employer":"Fictional press"}),
            1,
        ).unwrap();
        let job = waypoint_domain::JobIdentityId::new(job["id"].as_str().unwrap()).unwrap();
        ws.set_state(&job, waypoint_domain::ApplicationState::Shortlisted)
            .unwrap();
        let id = "reviewed-01010101010101010101010101010101";
        let request_hash = "1".repeat(64);
        let task = super::Task {
            id: id.into(),
            request_hash: Some(request_hash.clone()),
            job_id: job.as_str().into(),
            kind: "cv".into(),
            digest: crate::draft_context_digest(&ws, &job, "cv").unwrap(),
            reviewed_text: "Reviewed fictional text".into(),
            draft_provenance: None,
            result: None,
        };
        let pdf = b"%PDF-fictional";
        let published =
            super::publish_export(&ws, &task, &job, pdf, &json!({"status":"unavailable"})).unwrap();
        let super::ExportPublication::Saved(published) = published else {
            panic!("PDF publication failed");
        };
        assert!(
            super::publish_export(&ws, &task, &job, pdf, &json!({"status":"unavailable"})).is_err()
        );
        assert_eq!(ws.documents().unwrap().len(), 1);
        drop(ws);
        let reopened = Workspace::open(root.path()).unwrap();
        reopened
            .save_candidate_profile(r#"{"document_instructions":"A later review"}"#)
            .unwrap();
        let result = super::poll(id, &reopened, None).unwrap();
        assert_eq!(result, published.outcome);
        assert_eq!(result["status"], "complete");
        assert_eq!(result["record_saved"], false);
        assert_eq!(
            reopened
                .document_content(&published.document_id)
                .unwrap()
                .as_deref(),
            Some(&pdf[..])
        );
        assert_eq!(
            super::admission(&reopened, id, &request_hash).unwrap(),
            Some(false)
        );
        assert!(super::admission(&reopened, id, &"0".repeat(64)).is_err());
        assert_eq!(reopened.documents().unwrap().len(), 1);
        assert!(crate::attempt_record::application_archive_absent(
            &reopened,
            &job,
            &published.document_id
        )
        .unwrap());
        reopened.save_candidate_profile("{}").unwrap();

        // The archive may finish before the receipt's final database update.
        super::write_generated_record(
            &reopened,
            &job,
            None,
            Some(&published.document_id),
            super::ExportRecord {
                document_id: &published.document_id,
                kind: "cv",
                text: &task.reviewed_text,
                pdf,
                pdf_digest: &published.pdf_digest,
                context_digest: &task.digest,
                draft_provenance: None,
                text_check: &json!({"status":"unavailable"}),
            },
        )
        .unwrap();
        let archive =
            crate::attempt_record::attempt_directory(&reopened, &job, &published.document_id)
                .unwrap();
        let metadata = archive.join("attempt.json");
        let original = std::fs::read(&metadata).unwrap();
        let mut partial: serde_json::Value = serde_json::from_slice(&original).unwrap();
        partial["status"] = json!("preparation_in_progress");
        std::fs::write(&metadata, serde_json::to_vec(&partial).unwrap()).unwrap();
        assert_eq!(super::poll(id, &reopened, None).unwrap(), result);
        std::fs::write(&metadata, original).unwrap();

        let reconciled = super::poll(id, &reopened, None).unwrap();
        assert_eq!(reconciled["record_saved"], true);
        assert!(reconciled["record_error"].is_null());
        let saved = reopened.reviewed_export_receipt(id).unwrap().unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&saved.outcome).unwrap(),
            reconciled
        );
        assert_eq!(
            crate::attempt_record::list(&reopened, &job).unwrap()["attempts"]
                .as_array()
                .unwrap()
                .len(),
            1
        );

        let next_id = "reviewed-03030303030303030303030303030303";
        let next = super::Task {
            id: next_id.into(),
            request_hash: Some("3".repeat(64)),
            ..task
        };
        let published = super::publish_export(
            &reopened,
            &next,
            &job,
            pdf,
            &json!({"status":"unavailable"}),
        )
        .unwrap();
        let super::ExportPublication::Saved(published) = published else {
            panic!("PDF publication failed");
        };
        drop(reopened);
        let reopened = Workspace::open(root.path()).unwrap();
        let archived = super::poll(next_id, &reopened, Some(&job)).unwrap();
        assert_eq!(archived["record_saved"], true);
        assert_eq!(archived["id"], published.document_id);
        let recovered = crate::attempt_record::finalized_reviewed_export(
            &reopened,
            &job,
            &published.document_id,
            Some(published.pdf_digest.as_str()),
        )
        .unwrap();
        assert_eq!(
            recovered.reviewed_text.as_deref(),
            Some(next.reviewed_text.as_bytes())
        );
        assert_eq!(
            super::poll(next_id, &reopened, Some(&job)).unwrap(),
            archived
        );
        assert_eq!(reopened.documents().unwrap().len(), 2);
        assert_eq!(
            crate::attempt_record::list(&reopened, &job).unwrap()["attempts"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
    }
    #[test]
    fn generated_record_reopens_evidence_that_only_fits_as_compact_json() {
        use waypoint_domain::{ApplicationState, JobIdentityId};
        use waypoint_store::StoredJob;

        const LIMIT: usize = 128 * 1024;
        let root = tempfile::tempdir().unwrap();
        let mut ws = waypoint_workspace::Workspace::open(root.path()).unwrap();
        let job = JobIdentityId::new("fictional-bounded-evidence").unwrap();
        ws.import_manual_job(
            StoredJob {
                id: job.clone(),
                title: "Fictional role".into(),
                employer: "Example".into(),
                location: "".into(),
                state: ApplicationState::Shortlisted,
                canonical_url: None,
                content_hash: None,
                first_seen: None,
                last_seen: None,
                remote: false,
                source: "fixture".into(),
                requisition_id: None,
                posted_at: None,
            },
            Some("Fictional posting"),
        )
        .unwrap();
        let pdf = b"%PDF-bounded-evidence";
        let pdf_digest = waypoint_domain::sha256_hex(pdf);
        let context = "a".repeat(64);
        let evidence = json!({"draft":{"evidence_check":{"items":vec!["x"; 13_000]}}});
        let compact = serde_json::to_vec(&evidence).unwrap();
        assert!(compact.len() < LIMIT);
        assert!(serde_json::to_vec_pretty(&evidence).unwrap().len() > LIMIT);

        let archive = |document_id, evidence| {
            super::write_generated_record(
                &ws,
                &job,
                None,
                Some(document_id),
                super::ExportRecord {
                    document_id,
                    kind: "cv",
                    text: "Reviewed fictional text",
                    pdf,
                    pdf_digest: &pdf_digest,
                    context_digest: &context,
                    draft_provenance: Some(evidence),
                    text_check: &json!({"status":"unavailable"}),
                },
            )
        };
        let saved = "05050505050505050505050505050505";
        archive(saved, &evidence).unwrap();
        let matched = crate::attempt_record::matching_generated_evidence_for_attempt(
            &ws, &job, saved, pdf, saved,
        )
        .unwrap();
        assert!(!matched.incomplete);
        assert_eq!(matched.found.unwrap().evidence, Some(compact));

        let oversized = "06060606060606060606060606060606";
        assert!(archive(oversized, &json!({"draft":"x".repeat(LIMIT)})).is_err());
        assert!(crate::attempt_record::application_archive_absent(&ws, &job, oversized).unwrap());
    }

    #[test]
    fn generated_record_includes_template_reviewed_text_and_pdf() {
        use waypoint_domain::{ApplicationState, JobIdentityId};
        use waypoint_store::StoredJob;
        let root = tempfile::tempdir().unwrap();
        let mut ws = waypoint_workspace::Workspace::open(root.path()).unwrap();
        let id = JobIdentityId::new("fictional-export-record").unwrap();
        ws.import_manual_job(
            StoredJob {
                id: id.clone(),
                title: "Role".into(),
                employer: "Example".into(),
                location: "".into(),
                state: ApplicationState::Shortlisted,
                canonical_url: None,
                content_hash: None,
                first_seen: None,
                last_seen: None,
                remote: false,
                source: "fixture".into(),
                requisition_id: None,
                posted_at: None,
            },
            Some("Fictional posting"),
        )
        .unwrap();
        ws.add_document("template", "template.docx", b"fictional-template", 1)
            .unwrap();
        ws.save_candidate_profile(&serde_json::json!({"cv_template_id":"template"}).to_string())
            .unwrap();
        let provenance = serde_json::json!({"draft_id":"fictional-task","edited":true,"draft":{"facts":["Fictional evidence"],"evidence_check":{"status":"completed"}}});
        let source = crate::draft_review::export_source(&ws, &id, "cv").unwrap();
        let template = source.template.unwrap();
        let context = source.digest;
        // A subsequent profile read would no longer find the qualified template.
        ws.save_candidate_profile("{}").unwrap();
        super::write_generated_record(
            &ws,
            &id,
            template.as_ref(),
            None,
            super::ExportRecord {
                document_id: "fictional-doc",
                kind: "cv",
                text: "Reviewed fictional text",
                pdf: b"%PDF-fictional",
                pdf_digest: &waypoint_domain::sha256_hex(b"%PDF-fictional"),
                context_digest: context.as_str(),
                draft_provenance: Some(&provenance),
                text_check: &json!({"status":"matches"}),
            },
        )
        .unwrap();
        ws.save_candidate_profile(&json!({"cv_template_id":"template"}).to_string())
            .unwrap();
        let dir = std::fs::read_dir(root.path().join("application-records"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let listing = crate::attempt_record::list(&ws, &id).unwrap();
        assert_eq!(
            listing["attempts"][0]["export_document_id"],
            "fictional-doc"
        );
        let event: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("events.jsonl")).unwrap()).unwrap();
        assert_eq!(event["type"], "draft_exported");
        assert_eq!(event["draft_edited"], true);
        assert_eq!(event["text_check"]["status"], "matches");
        assert_eq!(
            event["pdf_sha256"],
            waypoint_domain::sha256_hex(b"%PDF-fictional")
        );
        let evidence: serde_json::Value = serde_json::from_slice(
            &std::fs::read(
                dir.join("materials")
                    .join(event["draft_provenance"].as_str().unwrap()),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(evidence, provenance);
        let matched = crate::attempt_record::matching_generated_evidence(
            &ws,
            &id,
            "fictional-doc",
            b"%PDF-fictional",
        )
        .unwrap();
        let linked = matched.found.unwrap();
        let direct = crate::attempt_record::matching_generated_evidence_for_attempt(
            &ws,
            &id,
            "fictional-doc",
            b"%PDF-fictional",
            &linked.attempt_id,
        )
        .unwrap();
        assert!(!direct.incomplete);
        assert_eq!(direct.found.unwrap().attempt_id, linked.attempt_id);
        assert!(
            crate::attempt_record::matching_generated_evidence_for_attempt(
                &ws,
                &id,
                "fictional-doc",
                b"%PDF-fictional",
                "../invalid",
            )
            .is_err()
        );
        assert!(!matched.incomplete);
        assert_eq!(
            linked.evidence,
            Some(serde_json::to_vec_pretty(&provenance).unwrap())
        );
        assert_eq!(linked.kind, "cv");
        assert_eq!(linked.context_sha256, context.as_str());
        assert_eq!(
            linked.reviewed_text.as_deref(),
            Some(&b"Reviewed fictional text"[..])
        );
        assert_eq!(linked.template.unwrap().1, b"fictional-template");
        assert!(crate::attempt_record::matching_generated_evidence(
            &ws,
            &id,
            "other-doc",
            b"%PDF-fictional"
        )
        .unwrap()
        .found
        .is_none());
        let other_job = waypoint_domain::JobIdentityId::new("other-fictional-job").unwrap();
        assert!(crate::attempt_record::matching_generated_evidence(
            &ws,
            &other_job,
            "fictional-doc",
            b"%PDF-fictional"
        )
        .unwrap()
        .found
        .is_none());
        let saved_pdf = dir.join("materials").join(event["pdf"].as_str().unwrap());
        std::fs::write(&saved_pdf, b"changed saved pdf").unwrap();
        let changed_pdf = crate::attempt_record::matching_generated_evidence(
            &ws,
            &id,
            "fictional-doc",
            b"%PDF-fictional",
        )
        .unwrap();
        assert!(changed_pdf.found.is_none() && changed_pdf.incomplete);
        std::fs::write(&saved_pdf, b"%PDF-fictional").unwrap();
        let saved_text = dir
            .join("materials")
            .join(event["reviewed_text"].as_str().unwrap());
        std::fs::write(&saved_text, b"modified reviewed text").unwrap();
        let changed_text = crate::attempt_record::matching_generated_evidence(
            &ws,
            &id,
            "fictional-doc",
            b"%PDF-fictional",
        )
        .unwrap();
        assert!(changed_text.found.is_none() && changed_text.incomplete);
        std::fs::write(&saved_text, b"Reviewed fictional text").unwrap();
        let saved_template = dir
            .join("materials")
            .join(event["template"].as_str().unwrap());
        std::fs::write(&saved_template, b"changed template").unwrap();
        let changed_template = crate::attempt_record::matching_generated_evidence(
            &ws,
            &id,
            "fictional-doc",
            b"%PDF-fictional",
        )
        .unwrap();
        assert!(changed_template.found.is_none() && changed_template.incomplete);
        std::fs::write(&saved_template, b"fictional-template").unwrap();
        assert!(crate::attempt_record::matching_generated_evidence(
            &ws,
            &id,
            "fictional-doc",
            b"different pdf"
        )
        .unwrap()
        .found
        .is_none());
        std::fs::write(
            dir.join("materials")
                .join(event["draft_provenance"].as_str().unwrap()),
            b"tampered",
        )
        .unwrap();
        let tampered = crate::attempt_record::matching_generated_evidence(
            &ws,
            &id,
            "fictional-doc",
            b"%PDF-fictional",
        )
        .unwrap();
        assert!(tampered.found.is_none() && tampered.incomplete);
        for (key, expected) in [
            ("template", b"fictional-template".as_slice()),
            ("reviewed_text", b"Reviewed fictional text".as_slice()),
            ("pdf", b"%PDF-fictional".as_slice()),
        ] {
            assert_eq!(
                std::fs::read(dir.join("materials").join(event[key].as_str().unwrap())).unwrap(),
                expected
            );
        }
        let metadata: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("attempt.json")).unwrap()).unwrap();
        assert_eq!(metadata["status"], "manual_review");
        assert_eq!(metadata["submitted_by_waypoint"], false);
        super::record_generated(
            &ws,
            &id,
            super::ExportRecord {
                document_id: "template-only",
                kind: "cv",
                text: "Reviewed",
                pdf: b"%PDF-template-only",
                pdf_digest: &waypoint_domain::sha256_hex(b"%PDF-template-only"),
                context_digest: context.as_str(),
                draft_provenance: None,
                text_check: &json!({"status":"unavailable"}),
            },
        )
        .unwrap();
        let template_only = crate::attempt_record::matching_generated_evidence(
            &ws,
            &id,
            "template-only",
            b"%PDF-template-only",
        )
        .unwrap()
        .found
        .unwrap();
        assert!(template_only.evidence.is_none());
        assert_eq!(template_only.template.unwrap().1, b"fictional-template");
        ws.save_candidate_profile("{}").unwrap();
        super::record_generated(
            &ws,
            &id,
            super::ExportRecord {
                document_id: "reviewed-only",
                kind: "cv",
                text: "Reviewed only",
                pdf: b"%PDF-reviewed-only",
                pdf_digest: &waypoint_domain::sha256_hex(b"%PDF-reviewed-only"),
                context_digest: context.as_str(),
                draft_provenance: None,
                text_check: &json!({"status":"unavailable"}),
            },
        )
        .unwrap();
        let reviewed_only = crate::attempt_record::matching_generated_evidence(
            &ws,
            &id,
            "reviewed-only",
            b"%PDF-reviewed-only",
        )
        .unwrap()
        .found
        .unwrap();
        assert!(reviewed_only.evidence.is_none() && reviewed_only.template.is_none());
        assert_eq!(
            reviewed_only.reviewed_text.as_deref(),
            Some(&b"Reviewed only"[..])
        );
        let mut attachment_record = crate::attempt_record::AttemptRecord::start(
            &ws,
            &id,
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            2,
        )
        .unwrap()
        .unwrap();
        let status = crate::record_generated_evidence(
            &mut attachment_record,
            &reviewed_only,
            crate::GeneratedEvidenceLink {
                document_id: "reviewed-only",
                document_name: "cv.pdf",
                selector: None,
                pdf: b"%PDF-reviewed-only",
                context_current: true,
                lookup_incomplete: false,
            },
        )
        .unwrap();
        assert_eq!(status, "reviewed_text_only");
    }

    #[test]
    #[ignore = "uses local LibreOffice and optional PDF extraction to qualify two reviewed exports"]
    fn export_endpoint_records_original_draft_evidence_and_reviewed_edit() {
        use waypoint_domain::{ApplicationState, JobIdentityId};
        use waypoint_store::StoredJob;
        let _guard = TASK_TEST_LOCK.lock().unwrap();
        let root = tempfile::tempdir().unwrap();
        #[cfg(all(windows, feature = "sqlcipher"))]
        let open = Workspace::open_encrypted;
        #[cfg(not(all(windows, feature = "sqlcipher")))]
        let open = Workspace::open;
        let mut ws = open(root.path()).unwrap();
        let job = JobIdentityId::new("fictional-provenance-export").unwrap();
        ws.import_manual_job(
            StoredJob {
                id: job.clone(),
                title: "Engineer".into(),
                employer: "Example".into(),
                location: String::new(),
                state: ApplicationState::Shortlisted,
                canonical_url: None,
                content_hash: None,
                first_seen: None,
                last_seen: None,
                remote: false,
                source: "fixture".into(),
                requisition_id: None,
                posted_at: None,
            },
            Some("Fictional posting"),
        )
        .unwrap();
        let template = super::build_docx("Fictional template", "cv").unwrap();
        ws.add_document("original-template", "original.docx", &template, 1)
            .unwrap();
        ws.save_candidate_profile(&json!({"cv_template_id":"original-template"}).to_string())
            .unwrap();
        let digest = crate::draft_context_digest(&ws, &job, "cv").unwrap();
        let draft = serde_json::json!({"paragraphs":[{"text":"Original fictional experience","facts":[1]}],"facts":["Fictional fact"],"evidence_check":{"status":"completed","items":[{"id":1,"status":"uncertain","explanation":"Review"}]}});
        crate::draft_task::set_completed_fixture(
            "draft-fixture",
            serde_json::json!({"status":"complete","job_id":job.as_str(),"kind":"cv","digest":digest,"draft":draft}),
        );
        let mut body = json!({"id":job.as_str(),"kind":"cv","text":"Reviewed edited text","context_digest":digest,"draft_id":"draft-fixture","reviewed":true,"request_id":"0123456789abcdef0123456789abcdef"});
        let started = post(&mut ws, "/api/letter/export-start", &body);
        assert_eq!(started["provenance_available"], true);
        assert_eq!(post(&mut ws, "/api/letter/export-start", &body), started);
        let result = collect(&mut ws, "/api/letter/export-status", &started);
        assert_eq!(result["status"], "complete", "{result}");
        assert_eq!(post(&mut ws, "/api/letter/export-start", &body), started);
        assert_eq!(post(&mut ws, "/api/letter/export-status", &started), result);
        assert_eq!(result["draft_provenance_saved"], true);
        let record = std::fs::read_dir(root.path().join("application-records"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let event: serde_json::Value =
            serde_json::from_slice(&std::fs::read(record.join("events.jsonl")).unwrap()).unwrap();
        assert_eq!(event["draft_edited"], true);
        let material = record.join("materials");
        assert_eq!(
            std::fs::read(material.join(event["template"].as_str().unwrap())).unwrap(),
            template
        );
        let evidence: serde_json::Value = serde_json::from_slice(
            &std::fs::read(
                record
                    .join("materials")
                    .join(event["draft_provenance"].as_str().unwrap()),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(evidence["draft"]["facts"][0], "Fictional fact");
        assert_eq!(
            evidence["draft"]["evidence_check"]["items"][0]["status"],
            "uncertain"
        );
        assert_eq!(
            std::fs::read_to_string(
                record
                    .join("materials")
                    .join(event["reviewed_text"].as_str().unwrap())
            )
            .unwrap(),
            "Reviewed edited text"
        );

        let attempts = crate::attempt_record::list(&ws, &job).unwrap();
        let recheck_request = json!({"job_id":job.as_str(),"document_id":result["id"],"attempt_id":attempts["attempts"][0]["attempt_id"]});
        let recheck_start = "/api/documents/export-text-recheck-start";
        let recheck_status = "/api/documents/export-text-recheck-status";
        let recheck = post(&mut ws, recheck_start, &recheck_request);
        assert_eq!(post(&mut ws, recheck_start, &recheck_request), recheck);
        let checked = collect(&mut ws, recheck_status, &recheck);
        assert_eq!(checked["status"], "complete");
        assert_eq!(checked["record_saved"], true);
        if std::env::var_os("WAYPOINT_PDF_PYTHON").is_some() {
            assert_eq!(checked["text_check"]["status"], "matches", "{checked}");
        }
        assert_eq!(post(&mut ws, recheck_status, &recheck), checked);

        body["request_id"] = json!("1123456789abcdef0123456789abcdef");
        let next = post(&mut ws, "/api/letter/export-start", &body);
        ws.save_candidate_profile("{}").unwrap();
        assert_eq!(post(&mut ws, "/api/letter/export-start", &body), next);
        let stale = collect(&mut ws, "/api/letter/export-status", &next);
        assert_eq!(stale["status"], "failed");
        assert!(stale["error"]
            .as_str()
            .unwrap()
            .contains("template changed"));
        assert_eq!(post(&mut ws, "/api/letter/export-status", &next), stale);
        assert_eq!(ws.documents().unwrap().len(), 2);
        assert_eq!(crate::attempt_record::list(&ws, &job).unwrap(), attempts);
        let events = std::fs::read_to_string(record.join("events.jsonl")).unwrap();
        assert_eq!(events.matches("export_text_rechecked").count(), 1);

        let document_id = result["id"].as_str().unwrap();
        let pdf = ws.document_content(document_id).unwrap().unwrap();
        drop(ws);
        *super::COMPLETED.lock().unwrap() = None;
        let mut reopened = open(root.path()).unwrap();
        assert_eq!(
            post(&mut reopened, "/api/letter/export-status", &started),
            result
        );
        body["request_id"] = json!("0123456789abcdef0123456789abcdef");
        assert_eq!(
            post(&mut reopened, "/api/letter/export-start", &body),
            started
        );
        assert_eq!(
            reopened.document_content(document_id).unwrap().unwrap(),
            pdf
        );
        assert_eq!(reopened.documents().unwrap().len(), 2);
        assert_eq!(
            crate::attempt_record::list(&reopened, &job).unwrap(),
            attempts
        );
    }
    #[test]
    fn document_preserves_unicode_and_xml_characters() {
        let doc = super::build_docx("Résumé & systems\nSecond paragraph", "cv").unwrap();
        let text = crate::document_extract::extract("letter.docx", &doc).unwrap();
        assert_eq!(text, "Résumé & systems\nSecond paragraph");
    }
    #[test]
    fn closing_block_stays_together_without_changing_reviewed_text_or_cv_layout() {
        use std::io::Read;
        let text = "Reviewed body\n\nCordialement,\nAvery O’Connor\n";
        for kind in ["cover_letter", "cv"] {
            let bytes = super::build_docx(text, kind).unwrap();
            assert_eq!(
                crate::document_extract::extract("fixture.docx", &bytes)
                    .unwrap()
                    .trim_end(),
                text.trim_end()
            );
            let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
            let mut xml = String::new();
            archive
                .by_name("word/document.xml")
                .unwrap()
                .read_to_string(&mut xml)
                .unwrap();
            assert_eq!(
                xml.matches("<w:keepNext/>").count(),
                usize::from(kind == "cover_letter")
            );
            assert_eq!(
                xml.matches("<w:keepLines/>").count(),
                if kind == "cover_letter" { 2 } else { 0 }
            );
        }
    }
    #[cfg(windows)]
    #[test]
    #[ignore = "owned private Office/PDF runtimes; fictional profile signatures, pagination and archived PDF pages; no inference"]
    fn contained_profile_signature_pdf_journey() {
        use base64::Engine;
        use waypoint_domain::{ApplicationState, JobIdentityId};
        use waypoint_store::StoredJob;
        assert_eq!(
            std::env::var("WAYPOINT_DOCUMENT_UI_CONTAINED").as_deref(),
            Ok("1"),
            "Use tools/qualify_document_journey.py --flow signature"
        );
        let _guard = TASK_TEST_LOCK.lock().unwrap();
        let root = tempfile::Builder::new()
            .prefix("letter-signature-native-")
            .tempdir_in(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"))
            .unwrap()
            .keep();
        println!("Document journey evidence: {}", root.display());
        let mut ws = waypoint_workspace::Workspace::open(&root.join("workspace")).unwrap();
        let job = JobIdentityId::new("fictional-profile-signature").unwrap();
        ws.import_job(StoredJob {
            id: job.clone(),
            title: "Measurement engineer".into(),
            employer: "Fictional Research Centre".into(),
            location: String::new(),
            state: ApplicationState::Shortlisted,
            canonical_url: None,
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: false,
            source: "user_supplied_url".into(),
            requisition_id: None,
            posted_at: None,
        })
        .unwrap();
        let mut results = Vec::new();
        let mut saved = Vec::new();
        for (label, profile, opening, closing, body, long) in [
            ("latin", json!({"first_name":"Avery","last_name":"O’Connor"}), "Dear hiring team,", "Kind regards,", "I built measurement tools and documented their operation.".to_owned(), false),
            ("cjk", json!({"full_name":"李明"}), "招聘团队：", "此致，", "我为测量系统编写了测试程序，并整理了操作指南。".to_owned(), false),
            ("long", json!({"full_name":"Sukarno"}), "Dear hiring team,", "Kind regards,", "This fictional layout fixture repeats supplied text to exercise page flow, not writing quality. ".repeat(16), true),
        ] {
            ws.save_candidate_profile(&profile.to_string()).unwrap();
            let digest = crate::draft_context_digest(&ws, &job, "cover_letter").unwrap();
            let signature = crate::draft_identity::Signature::from_profile(&profile);
            let mut draft = json!({"kind":"cover_letter","paragraphs":(0..if long { 6 } else { 1 }).map(|_|json!({"text":body,"facts":[1]})).collect::<Vec<_>>(),"framing":{"opening":opening,"closing":closing},"facts":[body]});
            crate::draft_identity::attach(&mut draft, "cover_letter", &signature).unwrap();
            let text = draft["text"].as_str().unwrap().to_owned();
            let cached = json!({"status":"complete","job_id":job.as_str(),"kind":"cover_letter","digest":digest,"draft":draft});
            let provenance = crate::draft_task::export_provenance(&cached, label, job.as_str(), "cover_letter", &digest, &text).unwrap();
            assert_eq!(provenance["edited"], false);
            super::start(super::ExportRequest {
                id: label.into(),
                request_hash: None,
                job_id: job.as_str().into(),
                kind: "cover_letter".into(),
                text: text.clone(),
                digest: digest.clone(),
                draft_provenance: Some(provenance),
            }).unwrap();
            let deadline = std::time::Instant::now() + crate::document_convert::CONVERSION_TEST_TIMEOUT;
            let result = loop {
                let result = super::poll(label, &ws, None).unwrap();
                if result["status"] != "running" { break result; }
                assert!(std::time::Instant::now() < deadline, "PDF export timed out");
                std::thread::sleep(std::time::Duration::from_millis(50));
            };
            assert_eq!(result["status"], "complete", "{result}");
            assert_eq!(result["text_check"]["status"], "matches");
            assert_eq!(result["record_saved"], true);
            assert_eq!(result["draft_provenance_saved"], true);
            let id = result["id"].as_str().unwrap().to_owned();
            let pdf = ws.document_content(&id).unwrap().unwrap();
            std::fs::write(root.join(format!("{label}.pdf")), &pdf).unwrap();
            let (_, coverage, pages) = crate::pdf_extract::scan_coverage_with_pages(&pdf).unwrap();
            assert!(!long || pages.len() > 1, "Pagination fixture did not span pages");
            let compact = |text:&str| text.chars().filter(|c| !c.is_whitespace()).collect::<String>();
            let name = compact(draft["signature"]["text"].as_str().unwrap());
            let signature_page = pages.iter().position(|text| compact(text).contains(&name)).expect("Signature absent from PDF");
            assert_eq!(pages.iter().map(|text|compact(text).matches(&name).count()).sum::<usize>(), 1);
            assert!(compact(&pages[signature_page]).contains(&compact(closing)), "Closing and signature split across pages");
            let mut captures = Vec::new();
            for page in 0..pages.len() {
                let mut capture = crate::pdf_extract::render_page_for_review(&pdf, page).unwrap();
                assert_eq!(capture["text_geometry"]["status"], "checked");
                assert_eq!(capture["text_geometry"]["clipped_chars"], 0);
                assert_eq!(capture["text_geometry"]["overlapping_pairs"], 0);
                let image = base64::engine::general_purpose::STANDARD.decode(capture["image"].as_str().unwrap()).unwrap();
                capture.as_object_mut().unwrap().remove("image");
                let filename = format!("{label}-page-{}.png", page + 1);
                std::fs::write(root.join(&filename), &image).unwrap();
                captures.push(json!({"file":filename,"sha256":waypoint_domain::sha256_hex(&image),"observation":capture}));
            }
            saved.push((id, pdf.clone()));
            results.push(json!({"case":label,"signature":draft["signature"],"pdf_sha256":waypoint_domain::sha256_hex(&pdf),"pages":pages.len(),"signature_page":signature_page+1,"coverage":coverage,"export":result,"captures":captures}));
            ws.save_candidate_profile(&json!({"full_name":"Corrected Fictional Name"}).to_string()).unwrap();
            assert_ne!(crate::draft_context_digest(&ws, &job, "cover_letter").unwrap(), digest);
            for (id, bytes) in &saved { assert_eq!(ws.document_content(id).unwrap().as_ref(), Some(bytes)); }
        }
        assert_eq!(
            ws.job(&job).unwrap().unwrap().state,
            ApplicationState::Shortlisted
        );
        std::fs::write(root.join("result.private.json"), serde_json::to_vec_pretty(&json!({"complete":true,"scope":"Fictional fixed body, source-bound profile signature, canonical text, production PDF export, saved provenance, pagination and rendered geometry; no inference or form interactions","cases":results})).unwrap()).unwrap();
    }
    #[test]
    #[ignore = "requires LibreOffice, PDF extraction tools and a fictional output path"]
    fn exports_fixture() {
        let _guard = TASK_TEST_LOCK.lock().unwrap();
        use waypoint_domain::{ApplicationState, JobIdentityId};
        use waypoint_store::StoredJob;
        let mut ws = waypoint_workspace::Workspace::in_memory().unwrap();
        let id = JobIdentityId::new("fixture-letter").unwrap();
        ws.import_job(StoredJob {
            id: id.clone(),
            title: "Engineer".into(),
            employer: "Fixture".into(),
            location: String::new(),
            state: ApplicationState::Shortlisted,
            canonical_url: None,
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: false,
            source: "user_supplied_url".into(),
            requisition_id: None,
            posted_at: None,
        })
        .unwrap();
        let digest = crate::draft_context_digest(&ws, &id, "cv").unwrap();
        super::start(super::ExportRequest {
            id: "test-task".into(),
            request_hash: None,
            job_id: id.as_str().into(),
            kind: "cv".into(),
            text: "Fictional Candidate\n\nExperience\nBuilt reliable systems and worked with colleagues to improve software.\n\nSkills\nRust and SQL".into(),
            digest,
            draft_provenance: None,
        }).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(40);
        let result = loop {
            let result = super::poll("test-task", &ws, None).unwrap();
            if result["status"] != "running" {
                break result;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        assert_eq!(result["status"], "complete");
        assert_eq!(result["job_id"], "fixture-letter");
        assert_eq!(result["kind"], "cv");
        println!(
            "Fictional draft PDF text comparison: {}",
            result["text_check"]
        );
        assert_eq!(result["text_check"]["status"], "matches");
        assert!(result["name"].as_str().unwrap().starts_with("cv-"));
        let pdf = ws
            .document_content(result["id"].as_str().unwrap())
            .unwrap()
            .unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        let path = std::env::var("WAYPOINT_LETTER_FIXTURE_OUTPUT").unwrap();
        std::fs::write(path, pdf).unwrap();
    }
}
