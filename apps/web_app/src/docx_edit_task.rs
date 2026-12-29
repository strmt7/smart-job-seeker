//! Save a reviewed DOCX replacement only after its PDF is generated.
use crate::{
    document_context::{job_context_digest, CapturedTemplateJobBinding},
    template_edit_admission::{self, Scope},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{path::Path, sync::Mutex};
use waypoint_domain::{sha256_hex, JobIdentityId};
use waypoint_workspace::Workspace;
type EditedFiles = (Option<Vec<u8>>, Vec<u8>, Value);
#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct Edit {
    pub before: String,
    pub after: String,
    pub job_evidence: Option<crate::template_plan::BoundJobExcerpt>,
}

/// Inputs captured before a reviewed edit leaves the workspace owner.
pub(crate) struct PreparedBatch {
    document_id: String,
    name: String,
    source: Vec<u8>,
    source_digest: String,
    job_id: Option<String>,
    context_digest: Option<String>,
    edits: Vec<Edit>,
    is_pdf: bool,
}

struct Task {
    id: String,
    scope: Option<Scope>,
    document_id: String,
    digest: String,
    name: String,
    job_id: Option<String>,
    context_digest: Option<String>,
    edits: Vec<Edit>,
    result: Option<Result<EditedFiles, String>>,
}
static TASK: Mutex<Option<Task>> = Mutex::new(None);
struct FailedEdit {
    id: String,
    scope: Option<Scope>,
    response: Value,
}
static FAILED: Mutex<Option<FailedEdit>> = Mutex::new(None);

#[derive(Deserialize, Serialize)]
struct CompletedEdit {
    id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scope: Option<Scope>,
    response: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pending_archive: Option<PendingArchive>,
}

#[derive(Deserialize, Serialize)]
struct ArchiveFile {
    id: String,
    digest: String,
}

struct ArchiveMaterials<'a> {
    original: &'a [u8],
    docx: Option<&'a [u8]>,
    pdf: &'a [u8],
}

impl ArchiveFile {
    /// Reads the committed document from `ws` when its content still matches this digest.
    fn read(&self, ws: &Workspace) -> Result<Option<Vec<u8>>, crate::request_error::RequestError> {
        Ok(ws
            .document_content(&self.id)?
            .filter(|bytes| sha256_hex(bytes) == self.digest))
    }

    /// Confirms the archived material at a single `name` matches the published digest.
    fn confirm_material(&self, directory: &Path, name: &Value) -> Result<(), String> {
        let name = name
            .as_str()
            .filter(|name| {
                !name.contains(['/', '\\', ':'])
                    && Path::new(name)
                        .file_name()
                        .is_some_and(|part| part == *name)
            })
            .ok_or("Invalid template edit material name")?;
        let (digest, _) =
            crate::recorded_preview::fingerprint_file(&directory.join(name), crate::MAX_DOCUMENT)?;
        if digest != self.digest {
            return Err("Archived template edit material changed".into());
        }
        Ok(())
    }
}

#[derive(Deserialize, Serialize)]
struct PendingArchive {
    job: JobIdentityId,
    context_digest: String,
    original_name: String,
    original: ArchiveFile,
    docx: Option<ArchiveFile>,
    pdf: ArchiveFile,
    edits: Vec<Edit>,
}

enum ArchiveRecovery {
    Recorded,
    Refused(&'static str),
}

impl PendingArchive {
    /// Restores only the missing job record for `attempt`, using a snapshot of
    /// the original job context and exact published files. Confirms a finalized
    /// record if the filesystem write finished before its receipt was updated.
    fn recover(
        &self,
        ws: &Workspace,
        attempt: &str,
        text_check: &Value,
    ) -> Result<ArchiveRecovery, String> {
        if !crate::attempt_record::application_archive_absent(ws, &self.job, attempt)? {
            return Ok(if self.confirm(ws, attempt, text_check).is_ok() {
                ArchiveRecovery::Recorded
            } else {
                ArchiveRecovery::Refused("The existing edit record is incomplete and needs review")
            });
        }
        ws.read_snapshot(|ws| -> Result<_, crate::request_error::RequestError> {
            if job_context_digest(ws, self.job.as_str())? != self.context_digest {
                return Ok(ArchiveRecovery::Refused("The job, qualifications or instructions changed after the edited files were saved"));
            }
            let Some(original) = self.original.read(ws)? else {
                return Ok(ArchiveRecovery::Refused("The original template changed after the edited files were saved"));
            };
            let Some(pdf) = self.pdf.read(ws)? else {
                return Ok(ArchiveRecovery::Refused("The published PDF changed before archive recovery"));
            };
            let docx = match &self.docx {
                Some(file) => match file.read(ws)? {
                    Some(bytes) => Some(bytes),
                    None => return Ok(ArchiveRecovery::Refused("The published DOCX changed before archive recovery")),
                },
                None => None,
            };
            self.record(
                ws, attempt,
                ArchiveMaterials { original: &original, docx: docx.as_deref(), pdf: &pdf },
                text_check,
            )?;
            Ok(ArchiveRecovery::Recorded)
        }).map_err(|error| error.to_string())
    }

    /// Hashes the durable inputs and returned text comparison for the attempt event.
    fn binding(&self, text_check: &Value) -> Result<String, String> {
        let bytes = serde_json::to_vec(&("template_edit_archive_v1", self, text_check))
            .map_err(|error| error.to_string())?;
        Ok(sha256_hex(&bytes))
    }

    /// Checks the finalized attempt and all its exact material bytes against this receipt.
    fn confirm(&self, ws: &Workspace, attempt: &str, text_check: &Value) -> Result<(), String> {
        let (directory, event) =
            crate::attempt_record::finalized_template_edit(ws, &self.job, attempt)?;
        if event["receipt_sha256"].as_str() != Some(self.binding(text_check)?.as_str()) {
            return Err("The job record does not match the template edit receipt".into());
        }
        crate::recorded_preview::directory(&directory)?;
        self.original
            .confirm_material(&directory, &event["original"])?;
        self.pdf.confirm_material(&directory, &event["pdf"])?;
        match &self.docx {
            Some(docx) => docx.confirm_material(&directory, &event["docx"])?,
            None if !event["docx"].is_null() => return Err("Unexpected archived DOCX".into()),
            None => (),
        }
        Ok(())
    }
}

impl CompletedEdit {
    /// Returns the published result after collecting a pending archive, if any.
    fn collect(mut self, ws: &Workspace, rendered: Option<ArchiveMaterials<'_>>) -> Value {
        let Some(archive) = self.pending_archive.take() else {
            return self.response;
        };
        let text_check = &self.response["text_check"];
        let attempt = template_edit_admission::archive_id(&self.id);
        let result = match rendered {
            Some(materials) => archive
                .record(ws, attempt, materials, text_check)
                .map(|()| ArchiveRecovery::Recorded),
            None => archive.recover(ws, attempt, text_check),
        };
        match result {
            Ok(ArchiveRecovery::Recorded) => {
                self.response["record_saved"] = json!(true);
                self.response["record_error"] = Value::Null;
            }
            Ok(ArchiveRecovery::Refused(error)) => self.response["record_error"] = json!(error),
            Err(error) => {
                self.response["record_error"] = json!(error);
                return self.response;
            }
        }
        if let Some(object) = self.response.as_object_mut() {
            object.remove("record_retryable");
        }
        let finalized = serde_json::to_vec(&self)
            .map_err(|error| error.to_string())
            .and_then(|bytes| {
                ws.finish_template_edit_receipt(&self.id, &archive.pdf.id, &bytes)
                    .map_err(|error| error.to_string())
            });
        if let Err(error) = finalized {
            eprintln!("Could not update the template edit receipt: {error}");
        }
        self.response
    }
}

/// Returns the current worker's task ID and optional exact reviewed scope.
pub(crate) fn pending_details() -> Result<Option<(String, Option<Scope>)>, String> {
    Ok(TASK
        .lock()
        .map_err(|_| "Template editing unavailable")?
        .as_ref()
        .map(|task| (task.id.clone(), task.scope.clone())))
}
#[cfg(test)]
fn pending() -> Result<Option<String>, String> {
    Ok(pending_details()?.map(|(id, _)| id))
}

/// A job-specific edit must have a completed archive for its owning job.
/// Never mistake an older job edit missing its binding for an ordinary upload.
pub(crate) fn check_edit_origin(
    ws: &Workspace,
    id: &str,
    pdf: &str,
    job: Option<&JobIdentityId>,
) -> Result<(), String> {
    let saved = published_edit(ws, id)?.ok_or("Missing template edit receipt")?;
    let owner = job.map(JobIdentityId::as_str);
    let status = saved
        .response
        .get("record_saved")
        .ok_or("Missing edit status")?;
    let complete = match owner {
        Some(_) => status.as_bool() == Some(true),
        None => status.is_null(),
    };
    if saved.response["pdf_id"] != pdf
        || saved.pending_archive.is_some()
        || saved
            .scope
            .is_some_and(|scope| scope.job_id.as_deref() != owner)
        || !complete
    {
        return Err("Review the original template and save a new PDF for this job.".into());
    }
    Ok(())
}

/// Reads the saved receipt without collecting its pending job record.
/// Returns None when no published file remains for this task.
fn published_edit(ws: &Workspace, id: &str) -> Result<Option<CompletedEdit>, String> {
    let Some(saved) = ws
        .template_edit_receipt(id)
        .map_err(|error| error.to_string())?
    else {
        return Ok(None);
    };
    let receipt: CompletedEdit = serde_json::from_slice(&saved.outcome)
        .map_err(|_| "The template edit receipt is unreadable")?;
    if receipt.id != id
        || receipt.response["status"] != "complete"
        || receipt.response["pdf_id"].as_str() != Some(saved.pdf_id.as_str())
        || receipt.pending_archive.as_ref().is_some_and(|archive| {
            archive.pdf.id != saved.pdf_id
                || archive.docx.as_ref().map(|docx| docx.id.as_str())
                    != receipt.response["docx_id"].as_str()
        })
        || id.starts_with(template_edit_admission::PREFIX) && receipt.scope.is_none()
        || receipt.scope.as_ref().is_some_and(|scope| {
            receipt.response["task_id"] != id
                || receipt.response["request_digest"] != scope.request_digest
                || receipt.response["document_id"] != scope.document_id
                || receipt.response["job_id"] != json!(scope.job_id)
        })
    {
        return Err("The template edit receipt does not match the published files".into());
    }
    Ok(Some(receipt))
}

/// Returns the published task's scope for an explicit archive retry control.
pub(crate) fn published_scope(ws: &Workspace, id: &str) -> Result<Option<Scope>, String> {
    Ok(published_edit(ws, id)?.and_then(|receipt| receipt.scope))
}

/// Replays an exact admitted, failed or published edit without preparing a
/// source, starting another worker or attempting the archived job record.
pub(crate) fn replay_admission(
    id: &str,
    scope: &Scope,
    ws: &Workspace,
) -> Result<Option<Value>, String> {
    let tasks = TASK.lock().map_err(|_| "Template editing unavailable")?;
    let admitted = || template_edit_admission::receipt(id, Some(scope), json!({"task_id":id}));
    if let Some(task) = tasks.as_ref().filter(|task| task.id == id) {
        template_edit_admission::check(id, task.scope.as_ref(), Some(&scope.request_digest))?;
        return Ok(Some(admitted()));
    }
    if let Some(failed) = FAILED
        .lock()
        .map_err(|_| "Template editing unavailable")?
        .as_ref()
        .filter(|failed| failed.id == id)
    {
        template_edit_admission::check(id, failed.scope.as_ref(), Some(&scope.request_digest))?;
        return Ok(Some(admitted()));
    }
    if let Some(saved) = published_edit(ws, id)? {
        template_edit_admission::check(id, saved.scope.as_ref(), Some(&scope.request_digest))?;
        return Ok(Some(admitted()));
    }
    Ok(None)
}

/// Resolves the job digest from the exact captured binding, or reads the
/// selected job through `load` when no suggestion supplied that binding.
fn prepare_job_context(
    document_id: &str,
    source_digest: &str,
    job_id: Option<&str>,
    captured: Option<CapturedTemplateJobBinding>,
    load: impl FnOnce(&str) -> Result<String, String>,
) -> Result<Option<String>, String> {
    if let Some(binding) = captured {
        return binding
            .into_digest_for(document_id, source_digest, job_id)
            .map(Some);
    }
    job_id.map(load).transpose()
}

/// Validates the reviewed edits and binds the selected job before processing.
/// The caller supplies the existing snapshot and may pass the exact job binding
/// captured during linked suggestion validation in that same snapshot.
///
/// # Errors
/// Returns an error for unsupported formats, invalid passages or unavailable job context.
pub(crate) fn prepare_batch(
    ws: &waypoint_workspace::Workspace,
    document_id: String,
    name: String,
    source: Vec<u8>,
    job_id: Option<String>,
    edits: Vec<Edit>,
    captured: Option<CapturedTemplateJobBinding>,
) -> Result<PreparedBatch, String> {
    if edits.is_empty() || edits.len() > 5 {
        return Err("Queue between one and five changes".into());
    }
    for Edit { before, after, .. } in &edits {
        if before.is_empty()
            || before.len() > 1000
            || after.len() > 4000
            || before.chars().chain(after.chars()).any(char::is_control)
        {
            return Err("Each change needs a single-line passage within the size limits".into());
        }
    }
    let is_pdf = name.to_ascii_lowercase().ends_with(".pdf");
    if !is_pdf && !name.to_ascii_lowercase().ends_with(".docx") {
        return Err("Choose a PDF or DOCX template".into());
    }
    let source_digest = sha256_hex(&source);
    let context_digest = prepare_job_context(
        &document_id,
        &source_digest,
        job_id.as_deref(),
        captured,
        |job| job_context_digest(ws, job),
    )?;
    Ok(PreparedBatch {
        document_id,
        name,
        source,
        source_digest,
        job_id,
        context_digest,
        edits,
        is_pdf,
    })
}

/// Starts the CPU edit and conversion for an admitted `batch` under task `id`.
///
/// # Errors
/// Returns an error if another template edit is awaiting completion or collection.
/// Reports an OS thread startup failure without retaining the new reservation.
pub(crate) fn start_scoped_batch(
    id: String,
    batch: PreparedBatch,
    scope: Option<Scope>,
) -> Result<Value, String> {
    let PreparedBatch {
        document_id,
        name,
        source,
        source_digest,
        job_id,
        context_digest,
        edits,
        is_pdf,
    } = batch;
    if scope
        .as_ref()
        .is_some_and(|scope| scope.document_id != document_id || scope.job_id != job_id)
    {
        return Err("Template edit does not match the original reviewed queue".into());
    }
    let admitted = template_edit_admission::receipt(&id, scope.as_ref(), json!({"task_id":id}));
    let mut task = TASK.lock().map_err(|_| "Template editing unavailable")?;
    if task.is_some() {
        return Err("Finish or recover the previous template edit first".into());
    }
    crate::task_slot::spawn(&mut task, Task {
        id: id.clone(),
        scope,
        document_id,
        digest: source_digest,
        name,
        job_id,
        context_digest,
        edits: edits.clone(),
        result: None,
    }, "template-edit", move || {
        let result = std::panic::catch_unwind(|| {
            let mut edited = source;
            for (index, Edit { before, after, .. }) in edits.iter().enumerate() {
                edited = if is_pdf {
                    crate::pdf_extract::edit(&edited, before, after)
                } else {
                    crate::docx_edit::replace(&edited, before, after)
                }
                .map_err(|error| format!("Change {}: {error}", index + 1))?;
            }
            let (edited, pdf, accepted_view) = if is_pdf {
                (None, edited, false)
            } else {
                let (pdf, accepted_view) = crate::document_convert::docx_to_pdf_with_revision_info(&edited)?;
                (Some(edited), pdf, accepted_view)
            };
            if pdf.len() > 10 * 1024 * 1024 {
                return Err("Exported PDF exceeds 10 MiB".into());
            }
            let mut text_check = edited.as_ref().map_or_else(
                || json!({"status":"not_checked","reason":"Direct PDF edits do not have a converted DOCX to compare"}),
                |docx| crate::convert_task::compare_docx_to_pdf(docx, &pdf),
            );
            if edited.is_some() {
                text_check["accepted_revision_view"] = json!(accepted_view);
            }
            Ok((edited, pdf, text_check))
        })
        .unwrap_or_else(|_| Err("Template editing stopped unexpectedly".into()));
        if let Ok(mut task) = TASK.lock() {
            if let Some(t) = task.as_mut().filter(|t| t.id == id) {
                t.result = Some(result);
            }
        }
    }).map_err(|_| "Template editing could not start")?;
    Ok(admitted)
}

#[cfg(test)]
fn start_prepared_batch(id: String, batch: PreparedBatch) -> Result<(), String> {
    start_scoped_batch(id, batch, None).map(|_| ())
}

#[cfg(test)]
pub(crate) fn start_batch(
    ws: &waypoint_workspace::Workspace,
    id: String,
    document_id: String,
    name: String,
    source: Vec<u8>,
    job_id: Option<String>,
    edits: Vec<Edit>,
) -> Result<(), String> {
    let batch = prepare_batch(ws, document_id, name, source, job_id, edits, None)?;
    start_prepared_batch(id, batch)
}

struct PublishedEdit {
    original: Vec<u8>,
    receipt: CompletedEdit,
}

enum EditPublication {
    Saved(Box<PublishedEdit>),
    Rejected(&'static str),
}

/// Rechecks the saved source for `task` and publishes generated files and their receipt.
/// The writer reservation prevents the context from changing before publication.
fn publish_edit(
    ws: &waypoint_workspace::Workspace,
    task: &Task,
    docx: Option<&[u8]>,
    pdf: &[u8],
    text_check: &Value,
) -> Result<EditPublication, String> {
    use crate::request_error::RequestError;

    ws.write_transaction(|ws| -> Result<_, RequestError> {
        let Some(original) = ws
            .document_content(&task.document_id)
            .map_err(|error| format!("Could not read template; retry status: {error}"))?
        else {
            return Ok(EditPublication::Rejected("Original template no longer exists"));
        };
        if sha256_hex(&original) != task.digest {
            return Ok(EditPublication::Rejected(
                "The template changed; review it again",
            ));
        }
        if let Some(job) = task.job_id.as_deref() {
            let context = job_context_digest(ws, job)
                .map_err(|error| format!("Could not verify job context; retry status: {error}"))?;
            if task.context_digest.as_deref() != Some(context.as_str()) {
                return Ok(EditPublication::Rejected(
                    "The job, qualifications or instructions changed during template editing; review again",
                ));
            }
        }
        let stem = task
            .name
            .rsplit_once('.')
            .map(|(stem, _)| stem)
            .unwrap_or("document");
        let now = crate::now();
        let save = |extension, bytes| -> Result<_, String> {
            let id = crate::random_id()?;
            let name = format!("{stem}-edited.{extension}");
            ws.add_document(&id, &name, bytes, now)
                .map_err(|error| error.to_string())?;
            Ok((id, name))
        };
        let save_error = |error| format!("Could not save edited files; retry status: {error}");
        let saved_docx = docx.map(|bytes| save("docx", bytes)).transpose().map_err(save_error)?;
        let (pdf_id, pdf_name) = save("pdf", pdf).map_err(save_error)?;
        let pdf_digest = sha256_hex(pdf);
        if let Some(job) = task.job_id.as_deref() {
            let job = JobIdentityId::new(job).map_err(|error| error.to_string())?;
            ws.record_job_pdf(waypoint_store::preparation::PublishedPdf {
                document: &pdf_id,
                job: &job,
                kind: "template",
                context: task.context_digest.as_deref().ok_or("Missing template context")?,
                digest: &pdf_digest,
                text_matches: text_check["status"] == "matches",
            }, None)?;
        }
        let pending_archive = task.job_id.as_deref().zip(task.context_digest.as_deref())
            .filter(|_| ws.db_path.is_some())
            .map(|(job, context_digest)| -> Result<_, String> {
                Ok(PendingArchive {
                    job: JobIdentityId::new(job).map_err(|error| error.to_string())?,
                    context_digest: context_digest.to_owned(),
                    original_name: task.name.clone(),
                    original: ArchiveFile { id: task.document_id.clone(), digest: task.digest.clone() },
                    docx: saved_docx.as_ref().zip(docx).map(|((id,_), bytes)| ArchiveFile {
                        id: id.clone(), digest: sha256_hex(bytes),
                    }),
                    pdf: ArchiveFile { id: pdf_id.clone(), digest: pdf_digest },
                    edits: task.edits.clone(),
                })
            }).transpose()?;
        let record_error = pending_archive.as_ref().map(|_| "The edited files are saved and the job record is pending")
            .or_else(|| task.job_id.as_ref().map(|_| "Application record requires a disk workspace"));
        let mut response = json!({
            "status":"complete",
            "docx_id":saved_docx.as_ref().map(|(id,_)| id),
            "docx_name":saved_docx.as_ref().map(|(_,name)| name),
            "pdf_id":pdf_id, "pdf_name":pdf_name,
            "record_saved":task.job_id.as_ref().map(|_| false),
            "record_error":record_error, "text_check":text_check,
        });
        if pending_archive.is_some() {
            response["record_retryable"] = json!(true);
        }
        let response=template_edit_admission::receipt(&task.id,task.scope.as_ref(),response);
        let receipt = CompletedEdit { id: task.id.clone(), scope:task.scope.clone(), response, pending_archive };
        let bytes = serde_json::to_vec(&receipt).map_err(|error| error.to_string())?;
        ws.add_template_edit_receipt(&task.id, &pdf_id, receipt.pending_archive.is_some(), &bytes)
            .map_err(|error| save_error(error.to_string()))?;
        Ok(EditPublication::Saved(Box::new(PublishedEdit { original, receipt })))
    })
    .map_err(|error| match error {
        RequestError::Message(message) => message,
        other => format!("Could not save edited files; retry status: {other}"),
    })
}

/// Returns the running state or the retained collection result for `id`.
/// A storage failure keeps the exact rendered files available for retry. A
/// published result can reopen in `ws` after the app restarts.
pub(crate) fn poll_scoped(id: &str, scope: Option<&str>, ws: &Workspace) -> Result<Value, String> {
    let mut tasks = TASK.lock().map_err(|_| "Template editing unavailable")?;
    let Some(task) = tasks.as_mut().filter(|task| task.id == id) else {
        if let Some(failed) = FAILED
            .lock()
            .map_err(|_| "Template editing unavailable")?
            .as_ref()
            .filter(|failed| failed.id == id)
        {
            template_edit_admission::check(id, failed.scope.as_ref(), scope)?;
            return Ok(failed.response.clone());
        }
        let receipt = published_edit(ws, id)?.ok_or("Template edit not found")?;
        template_edit_admission::check(id, receipt.scope.as_ref(), scope)?;
        return Ok(receipt.collect(ws, None));
    };
    template_edit_admission::check(id, task.scope.as_ref(), scope)?;
    let Some(result) = task.result.take() else {
        return Ok(template_edit_admission::receipt(
            id,
            task.scope.as_ref(),
            json!({"status":"running"}),
        ));
    };
    let response = match result {
        Err(error) => json!({"status":"failed","error":error}),
        Ok((docx, pdf, text_check)) => {
            match publish_edit(ws, task, docx.as_deref(), &pdf, &text_check) {
                Ok(EditPublication::Rejected(error)) => json!({"status":"failed","error":error}),
                Ok(EditPublication::Saved(edited)) => {
                    *tasks = None;
                    return Ok(edited.receipt.collect(
                        ws,
                        Some(ArchiveMaterials {
                            original: &edited.original,
                            docx: docx.as_deref(),
                            pdf: &pdf,
                        }),
                    ));
                }
                Err(error) => {
                    task.result = Some(Ok((docx, pdf, text_check)));
                    return Err(error);
                }
            }
        }
    };
    let response = template_edit_admission::receipt(id, task.scope.as_ref(), response);
    *FAILED.lock().map_err(|_| "Template editing unavailable")? = Some(FailedEdit {
        id: id.to_owned(),
        scope: task.scope.clone(),
        response: response.clone(),
    });
    *tasks = None;
    Ok(response)
}
#[cfg(test)]
pub fn poll(id: &str, ws: &Workspace) -> Result<Value, String> {
    poll_scoped(id, None, ws)
}

impl PendingArchive {
    /// Writes a new `attempt` from the exact published input and output bytes.
    /// A successful call records the receipt binding and marks manual review.
    fn record(
        &self,
        ws: &Workspace,
        attempt: &str,
        materials: ArchiveMaterials<'_>,
        text_check: &Value,
    ) -> Result<(), String> {
        let ArchiveMaterials {
            original,
            docx,
            pdf,
        } = materials;
        if !crate::attempt_record::application_archive_absent(ws, &self.job, attempt)? {
            return Err("The existing edit record is incomplete and needs review".into());
        }
        let binding = self.binding(text_check)?;
        let mut record =
            crate::attempt_record::AttemptRecord::start(ws, &self.job, attempt, crate::now())?
                .ok_or("Application record requires a disk workspace")?;
        let original_name =
            record.material(&format!("original-{}", self.original_name), original)?;
        let docx_name = docx
            .map(|bytes| record.material("edited-template.docx", bytes))
            .transpose()?;
        let pdf_name = record.material("edited-template.pdf", pdf)?;
        let changes: Vec<_> = self
            .edits
            .iter()
            .map(|edit| (&edit.before, &edit.after))
            .collect();
        let job_evidence: Vec<_> = self
            .edits
            .iter()
            .enumerate()
            .filter_map(|(index, edit)| {
                edit.job_evidence
                    .as_ref()
                    .map(|proof| json!({"change":index + 1,"evidence":proof}))
            })
            .collect();
        record.event(json!({
            "type":"template_edited","time":crate::now(),
            "original":original_name,"docx":docx_name,"pdf":pdf_name,
            "original_sha256":self.original.digest,"pdf_sha256":self.pdf.digest,
            "receipt_sha256":binding, "edits":changes, "job_evidence":job_evidence,
            "text_check":text_check, "note":"Reviewed template edit; no application was submitted."
        }))?;
        record.status("manual_review", crate::now())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    static TASK_TEST_LOCK: Mutex<()> = Mutex::new(());

    fn manual_change(before: &str, after: &str) -> Edit {
        Edit {
            before: before.into(),
            after: after.into(),
            job_evidence: None,
        }
    }
    #[test]
    fn preparation_reuses_exact_captured_binding_and_reads_only_unbound_jobs() {
        let mut ws = Workspace::in_memory().unwrap();
        let saved = crate::manual_job::add(
            &mut ws,
            &json!({"url":"https://example.invalid/prepared-binding","title":"Fictional role","employer":"Fictional employer"}),
            1,
        ).unwrap();
        let job = JobIdentityId::new(saved["id"].as_str().unwrap()).unwrap();
        let source = b"fictional template source";
        let source_digest = sha256_hex(source);
        ws.add_document("template", "fixture.docx", source, 1)
            .unwrap();
        let suggested = crate::document_context::template_suggestion_inputs(
            &ws,
            "template",
            &job,
            "Original passage",
        )
        .unwrap();
        let edits = [
            json!({"before":suggested.before,"after":"Reviewed replacement",
            "suggestion_digest":suggested.digest,"suggestion_job_id":job.as_str()}),
        ];
        let capture = || {
            ws.read_snapshot(|ws| {
                crate::document_context::validate_template_edit_bindings_in_snapshot(
                    ws,
                    "template",
                    source,
                    Some(job.as_str()),
                    &edits,
                )
                .map_err(crate::request_error::RequestError::from)
            })
            .unwrap()
        };
        let expected = job_context_digest(&ws, job.as_str()).unwrap();
        assert_eq!(
            prepare_job_context(
                "template",
                &source_digest,
                Some(job.as_str()),
                capture().job_binding,
                |_| panic!("Captured binding must not read the job")
            )
            .unwrap(),
            Some(expected.clone()),
        );
        for (document, digest, selected_job) in [
            ("other", source_digest.as_str(), Some(job.as_str())),
            ("template", "different", Some(job.as_str())),
            ("template", source_digest.as_str(), Some("other-job")),
            ("template", source_digest.as_str(), None),
        ] {
            assert!(prepare_job_context(
                document,
                digest,
                selected_job,
                capture().job_binding,
                |_| panic!("Mismatched binding must not read a different job")
            )
            .is_err());
        }
        let mut reads = 0;
        assert_eq!(
            prepare_job_context(
                "template",
                &source_digest,
                Some(job.as_str()),
                None,
                |selected| {
                    reads += 1;
                    assert_eq!(selected, job.as_str());
                    Ok(expected.clone())
                }
            )
            .unwrap(),
            Some(expected.clone())
        );
        assert_eq!(reads, 1);
        assert_eq!(
            prepare_job_context("template", &source_digest, None, None, |_| panic!(
                "Unlinked manual edit must not read a job"
            ))
            .unwrap(),
            None
        );
        let reviewed = capture();
        let prepared = prepare_batch(
            &ws,
            "template".into(),
            "fixture.docx".into(),
            source.to_vec(),
            Some(job.as_str().to_owned()),
            reviewed.edits,
            reviewed.job_binding,
        )
        .unwrap();
        assert_eq!(prepared.source_digest, source_digest);
        assert_eq!(prepared.context_digest, Some(expected));
    }

    #[test]
    fn stable_reviewed_edit_checks_queue_before_save_and_archived_retry() {
        let _guard = TASK_TEST_LOCK.lock().unwrap();
        use waypoint_domain::ApplicationState;
        use waypoint_store::StoredJob;
        let root = tempfile::tempdir().unwrap();
        let mut ws = Workspace::open(root.path()).unwrap();
        let job = JobIdentityId::new("fictional-scoped-edit-job").unwrap();
        ws.import_manual_job(
            StoredJob {
                id: job.clone(),
                title: "Fictional role".into(),
                employer: "Fixture".into(),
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
            Some("Fictional role"),
        )
        .unwrap();
        let nonce = "b-0123456789abcdef0123456789abcdef";
        let id = format!("{}{}", template_edit_admission::PREFIX, nonce);
        let digest_for = |after: &str| {
            sha256_hex(
                json!([
                    "waypoint-template-edit-v1",
                    "original",
                    job.as_str(),
                    true,
                    [["before", after, null, null, null]]
                ])
                .to_string()
                .as_bytes(),
            )
        };
        let digest = digest_for("after");
        let scope = Scope {
            request_digest: digest.clone(),
            document_id: "original".into(),
            job_id: Some(job.as_str().into()),
        };
        let start = json!({"id":"original","job_id":job.as_str(),"reviewed":true,"edits":[{"before":"before","after":"after"}],"request_id":nonce,"request_digest":digest});
        let status = json!({"task_id":id,"request_digest":digest});
        let wrong = json!({"task_id":id,"request_digest":"f".repeat(64)});
        let call = |ws: &mut Workspace, route: &str, body: &Value| {
            crate::history_answer_source_browser_tests::call_path(ws, &mut None, body, route)
        };
        *TASK.lock().unwrap() = Some(Task {
            id: id.clone(),
            scope: Some(scope.clone()),
            document_id: "original".into(),
            digest: sha256_hex(b"fictional original"),
            name: "fixture.docx".into(),
            job_id: Some(job.as_str().into()),
            context_digest: Some(job_context_digest(&ws, job.as_str()).unwrap()),
            edits: vec![manual_change("before", "after")],
            result: None,
        });
        let (outcome, admitted) = call(&mut ws, "/api/documents/edit-template-start", &start);
        outcome.unwrap();
        assert_eq!(admitted["request_digest"], digest);
        assert_eq!(
            call(&mut ws, "/api/documents/edit-template-pending", &json!({})).1["task_scope"],
            admitted
        );
        let mut changed = start.clone();
        changed["edits"][0]["after"] = json!("different");
        assert!(
            call(&mut ws, "/api/documents/edit-template-start", &changed)
                .0
                .unwrap_err()
                .contains("digest does not match")
        );
        changed["request_digest"] = json!(digest_for("different"));
        assert!(
            call(&mut ws, "/api/documents/edit-template-start", &changed)
                .0
                .unwrap_err()
                .contains("original reviewed queue")
        );
        assert!(call(&mut ws, "/api/documents/edit-template-status", &wrong)
            .0
            .unwrap_err()
            .contains("original reviewed queue"));
        assert!(call(
            &mut ws,
            "/api/documents/edit-template-status",
            &json!({"task_id":id})
        )
        .0
        .is_err());
        ws.add_document("original", "fixture.docx", b"fictional original", 1)
            .unwrap();
        let archive = root.path().join("application-records");
        std::fs::write(&archive, "temporary fictional archive obstacle").unwrap();
        TASK.lock().unwrap().as_mut().unwrap().result = Some(Ok((
            Some(b"edited DOCX".to_vec()),
            b"%PDF-fictional".to_vec(),
            json!({"status":"differs"}),
        )));
        assert!(call(&mut ws, "/api/documents/edit-template-status", &wrong)
            .0
            .is_err());
        assert_eq!(ws.documents().unwrap().len(), 1);
        let (outcome, first) = call(&mut ws, "/api/documents/edit-template-status", &status);
        outcome.unwrap();
        assert_eq!(first["status"], "complete");
        assert_eq!(first["record_retryable"], true);
        assert_eq!(ws.documents().unwrap().len(), 3);
        assert_eq!(
            call(&mut ws, "/api/documents/edit-template-start", &start).1,
            admitted
        );
        assert_eq!(
            call(&mut ws, "/api/documents/edit-template-pending", &json!({})).1["archive_scope"],
            admitted
        );
        std::fs::remove_file(&archive).unwrap();
        drop(ws);
        let mut ws = Workspace::open(root.path()).unwrap();
        assert!(call(&mut ws, "/api/documents/edit-template-status", &wrong)
            .0
            .is_err());
        assert!(!archive.exists());
        assert_eq!(
            call(&mut ws, "/api/documents/edit-template-start", &start).1,
            admitted
        );
        assert!(!archive.exists());
        let (outcome, recovered) = call(&mut ws, "/api/documents/edit-template-status", &status);
        outcome.unwrap();
        assert_eq!(recovered["record_saved"], true);
        assert_eq!(recovered["pdf_id"], first["pdf_id"]);
        assert_eq!(recovered["docx_id"], first["docx_id"]);
        assert_eq!(ws.documents().unwrap().len(), 3);
        let attempts = crate::attempt_record::list(&ws, &job).unwrap();
        let attempts = attempts["attempts"].as_array().unwrap();
        assert_eq!(attempts.len(), 1);
        assert_eq!(attempts[0]["attempt_id"], &nonce[2..]);
        assert_eq!(
            call(&mut ws, "/api/documents/edit-template-status", &status).1,
            recovered
        );
    }

    #[test]
    fn completed_edit_can_be_replayed_without_duplicate_files() {
        let _guard = TASK_TEST_LOCK.lock().unwrap();
        let ws = waypoint_workspace::Workspace::in_memory().unwrap();
        ws.add_document("original", "fixture.docx", b"fictional original", 1)
            .unwrap();
        *TASK.lock().unwrap() = Some(Task {
            id: "replay-edit".into(),
            scope: None,
            document_id: "original".into(),
            digest: sha256_hex(b"fictional original"),
            name: "fixture.docx".into(),
            job_id: None,
            context_digest: None,
            edits: vec![Edit {
                before: "before".into(),
                after: "after".into(),
                job_evidence: None,
            }],
            result: Some(Ok((
                Some(b"fictional docx".to_vec()),
                b"%PDF-fictional".to_vec(),
                json!({"status":"differs"}),
            ))),
        });
        assert_eq!(pending().unwrap().as_deref(), Some("replay-edit"));
        let first = poll("replay-edit", &ws).unwrap();
        assert_eq!(first["status"], "complete");
        assert_eq!(first["text_check"]["status"], "differs");
        assert_eq!(poll("replay-edit", &ws).unwrap(), first);
        assert_eq!(ws.documents().unwrap().len(), 3);
        assert!(poll("other", &ws).is_err());
    }

    /// Publishes a fictional job edit with an unavailable archive directory.
    fn publish_with_missing_archive(root: &std::path::Path) -> (Workspace, JobIdentityId, Value) {
        use waypoint_domain::ApplicationState;
        use waypoint_store::StoredJob;

        let mut ws = Workspace::open(root).unwrap();
        let job = JobIdentityId::new("fictional-retry-job").unwrap();
        ws.import_manual_job(
            StoredJob {
                id: job.clone(),
                title: "Role".into(),
                employer: "Fixture".into(),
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
            Some("Fictional role"),
        )
        .unwrap();
        let archive = root.join("application-records");
        std::fs::write(&archive, "temporary archive obstacle").unwrap();
        ws.add_document("original", "fixture.docx", b"fictional original", 1)
            .unwrap();
        *TASK.lock().unwrap() = Some(Task {
            id: "retry-edit".into(),
            scope: None,
            document_id: "original".into(),
            digest: sha256_hex(b"fictional original"),
            name: "fixture.docx".into(),
            job_id: Some(job.as_str().into()),
            context_digest: Some(job_context_digest(&ws, job.as_str()).unwrap()),
            edits: vec![manual_change("before", "after")],
            result: Some(Ok((
                Some(b"edited DOCX".to_vec()),
                b"%PDF-fictional".to_vec(),
                json!({"status":"differs"}),
            ))),
        });
        let first = poll("retry-edit", &ws).unwrap();
        assert_eq!(first["status"], "complete");
        assert_eq!(first["record_saved"], false);
        assert_eq!(first["record_retryable"], true);
        let id = first["pdf_id"].as_str().unwrap();
        assert!(crate::attachment_source::check(&ws, &job, id).is_err());
        assert_eq!(poll("retry-edit", &ws).unwrap(), first);
        std::fs::remove_file(&archive).unwrap();
        (ws, job, first)
    }

    #[test]
    fn published_edit_retries_a_missing_archive_without_creating_more_documents() {
        let _guard = TASK_TEST_LOCK.lock().unwrap();
        let root = tempfile::tempdir().unwrap();
        let (ws, job, first) = publish_with_missing_archive(root.path());
        let recovered = poll("retry-edit", &ws).unwrap();
        assert_eq!(recovered["record_saved"], true);
        assert!(recovered.get("record_retryable").is_none());
        assert_eq!(recovered["docx_id"], first["docx_id"]);
        assert_eq!(recovered["pdf_id"], first["pdf_id"]);
        assert_eq!(poll("retry-edit", &ws).unwrap(), recovered);
        let pdf = first["pdf_id"].as_str().unwrap();
        assert!(crate::attachment_source::check(&ws, &job, pdf).is_ok());
        let other = JobIdentityId::new("other-job").unwrap();
        assert!(crate::attachment_source::check(&ws, &other, pdf).is_err());
        assert_eq!(ws.documents().unwrap().len(), 3);
        let attempts = crate::attempt_record::list(&ws, &job).unwrap();
        let attempts = attempts["attempts"].as_array().unwrap();
        assert_eq!(attempts.len(), 1);
        assert_eq!(attempts[0]["attempt_id"], "retry-edit");
    }

    #[test]
    fn published_edit_recovers_its_job_record_after_the_app_reopens() {
        let _guard = TASK_TEST_LOCK.lock().unwrap();
        let root = tempfile::tempdir().unwrap();
        let (ws, job, first) = publish_with_missing_archive(root.path());
        drop(ws);
        *FAILED.lock().unwrap() = None;
        let ws = Workspace::open(root.path()).unwrap();

        assert_eq!(
            ws.pending_template_edit_archive().unwrap().as_deref(),
            Some("retry-edit")
        );
        let recovered = poll("retry-edit", &ws).unwrap();
        assert_eq!(recovered["record_saved"], true);
        assert_eq!(recovered["docx_id"], first["docx_id"]);
        assert_eq!(recovered["pdf_id"], first["pdf_id"]);
        assert_eq!(ws.documents().unwrap().len(), 3);
        let attempts = crate::attempt_record::list(&ws, &job).unwrap();
        assert_eq!(attempts["attempts"].as_array().unwrap().len(), 1);
        assert_eq!(attempts["attempts"][0]["attempt_id"], "retry-edit");
        assert!(ws.pending_template_edit_archive().unwrap().is_none());
    }

    #[test]
    fn archive_replay_checks_exact_materials_when_final_receipt_update_was_interrupted() {
        let _guard = TASK_TEST_LOCK.lock().unwrap();
        for material_changed in [false, true] {
            let root = tempfile::tempdir().unwrap();
            let (ws, job, first) = publish_with_missing_archive(root.path());
            let saved = ws.template_edit_receipt("retry-edit").unwrap().unwrap();
            let receipt: CompletedEdit = serde_json::from_slice(&saved.outcome).unwrap();
            let pending = receipt.pending_archive.unwrap();
            assert!(matches!(
                pending
                    .recover(&ws, "retry-edit", &first["text_check"])
                    .unwrap(),
                ArchiveRecovery::Recorded
            ));
            if material_changed {
                let (materials, event) =
                    crate::attempt_record::finalized_template_edit(&ws, &job, "retry-edit")
                        .unwrap();
                std::fs::write(
                    materials.join(event["pdf"].as_str().unwrap()),
                    b"changed archived PDF",
                )
                .unwrap();
            }
            drop(ws);
            let ws = Workspace::open(root.path()).unwrap();
            let result = poll("retry-edit", &ws).unwrap();
            assert_eq!(result["record_saved"], !material_changed);
            assert_eq!(result["docx_id"], first["docx_id"]);
            assert_eq!(result["pdf_id"], first["pdf_id"]);
            assert!(result.get("record_retryable").is_none());
            assert!(ws.pending_template_edit_archive().unwrap().is_none());
            assert_eq!(ws.documents().unwrap().len(), 3);
            assert_eq!(
                std::fs::read_dir(root.path().join("application-records"))
                    .unwrap()
                    .count(),
                1
            );
        }
    }

    #[test]
    fn archive_retry_rejects_revised_job_context_and_preserves_published_files() {
        let _guard = TASK_TEST_LOCK.lock().unwrap();
        let root = tempfile::tempdir().unwrap();
        let (ws, _, first) = publish_with_missing_archive(root.path());
        ws.save_candidate_profile(
            &json!({"document_instructions":"Use a different style"}).to_string(),
        )
        .unwrap();
        let outcome = poll("retry-edit", &ws).unwrap();
        assert_eq!(outcome["record_saved"], false);
        assert!(outcome.get("record_retryable").is_none());
        assert!(outcome["record_error"]
            .as_str()
            .unwrap()
            .contains("instructions changed"));
        assert_eq!(outcome["pdf_id"], first["pdf_id"]);
        assert_eq!(ws.documents().unwrap().len(), 3);
        assert!(!root.path().join("application-records").exists());
    }

    #[test]
    fn archive_retry_preserves_an_existing_partial_record() {
        let _guard = TASK_TEST_LOCK.lock().unwrap();
        let root = tempfile::tempdir().unwrap();
        let (ws, job, first) = publish_with_missing_archive(root.path());
        let record_root = root.path().join("application-records");
        let prefix = sha256_hex(job.as_str().as_bytes());
        let partial = record_root.join(format!("{}-retry-edit", &prefix[..16]));
        std::fs::create_dir_all(&partial).unwrap();
        std::fs::write(
            partial.join("events.jsonl"),
            b"fictional prior archive data",
        )
        .unwrap();
        let outcome = poll("retry-edit", &ws).unwrap();
        assert_eq!(outcome["record_saved"], false);
        assert!(outcome.get("record_retryable").is_none());
        assert!(outcome["record_error"]
            .as_str()
            .unwrap()
            .contains("needs review"));
        assert_eq!(outcome["pdf_id"], first["pdf_id"]);
        assert_eq!(
            std::fs::read(partial.join("events.jsonl")).unwrap(),
            b"fictional prior archive data"
        );
        assert_eq!(std::fs::read_dir(record_root).unwrap().count(), 1);
    }

    #[test]
    fn changed_job_context_prevents_saving_converted_edit() {
        use waypoint_domain::{ApplicationState, JobIdentityId};
        use waypoint_store::StoredJob;
        let _guard = TASK_TEST_LOCK.lock().unwrap();
        let mut ws = waypoint_workspace::Workspace::in_memory().unwrap();
        let job = JobIdentityId::new("fictional-edit-context").unwrap();
        ws.import_manual_job(
            StoredJob {
                id: job.clone(),
                title: "Role".into(),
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
            Some("Fictional role"),
        )
        .unwrap();
        ws.add_document("source", "fixture.pdf", b"fictional original", 1)
            .unwrap();
        let digest = job_context_digest(&ws, job.as_str()).unwrap();
        *TASK.lock().unwrap() = Some(Task {
            id: "context-test".into(),
            scope: None,
            document_id: "source".into(),
            digest: sha256_hex(b"fictional original"),
            name: "fixture.pdf".into(),
            job_id: Some(job.as_str().into()),
            context_digest: Some(digest),
            edits: vec![Edit {
                before: "before".into(),
                after: "after".into(),
                job_evidence: None,
            }],
            result: Some(Ok((
                None,
                b"%PDF-fictional".to_vec(),
                json!({"status":"not_checked"}),
            ))),
        });
        ws.save_candidate_profile(
            &json!({"document_instructions":"Use a different style"}).to_string(),
        )
        .unwrap();
        let outcome = poll("context-test", &ws).unwrap();
        assert_eq!(outcome["status"], "failed");
        assert!(outcome["error"]
            .as_str()
            .unwrap()
            .contains("instructions changed"));
        assert_eq!(ws.documents().unwrap().len(), 1);
    }
    #[test]
    fn context_tracks_corrections_outside_the_selected_fit_facts() {
        use waypoint_domain::{ApplicationState, JobIdentityId};
        use waypoint_store::StoredJob;
        let mut ws = waypoint_workspace::Workspace::in_memory().unwrap();
        let job = JobIdentityId::new("fictional-correction").unwrap();
        ws.import_manual_job(
            StoredJob {
                id: job.clone(),
                title: "Role".into(),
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
            Some("Fictional role"),
        )
        .unwrap();
        let mut facts = Vec::new();
        for index in 0..25 {
            let text = format!("Unrelated qualification {index}");
            let id = ws
                .add_fact(&text, waypoint_workspace::FactOrigin::UserAttested)
                .unwrap();
            facts.push((id, text));
        }
        let selected = crate::fit_input::fit_inputs(&ws, &job).unwrap().0;
        let (outside, _) = facts
            .iter()
            .find(|(_, text)| !selected.contains(text))
            .unwrap();
        let before_revision = ws.profile_revision().unwrap();
        let before = job_context_digest(&ws, job.as_str()).unwrap();
        ws.correct_fact(outside, "Revised unrelated qualification", 1)
            .unwrap();
        assert!(ws.profile_revision().unwrap() > before_revision);
        assert_ne!(before, job_context_digest(&ws, job.as_str()).unwrap());
    }
    #[test]
    fn job_record_preserves_original_edits_and_output() {
        use waypoint_domain::{ApplicationState, JobIdentityId};
        use waypoint_store::StoredJob;
        let root = tempfile::tempdir().unwrap();
        let mut ws = waypoint_workspace::Workspace::open(root.path()).unwrap();
        let job = JobIdentityId::new("fictional-template-job").unwrap();
        ws.import_manual_job(
            StoredJob {
                id: job.clone(),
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
            Some("Fictional job description"),
        )
        .unwrap();
        let listing = crate::fit_input::full_job_listing(&ws, &job).unwrap();
        let text = "Fictional job description";
        let quote = crate::template_plan::JobExcerpt {
            start_byte: listing.find(text).unwrap(),
            text: text.into(),
            listing_sha256: sha256_hex(listing.as_bytes()),
        };
        let evidence = crate::template_plan::BoundJobExcerpt::new(quote, &"a".repeat(64), "after");
        let archive = PendingArchive {
            job: job.clone(),
            context_digest: job_context_digest(&ws, job.as_str()).unwrap(),
            original_name: "template.docx".into(),
            original: ArchiveFile {
                id: "original".into(),
                digest: sha256_hex(b"original"),
            },
            docx: Some(ArchiveFile {
                id: "edited".into(),
                digest: sha256_hex(b"edited"),
            }),
            pdf: ArchiveFile {
                id: "edited-pdf".into(),
                digest: sha256_hex(b"%PDF-example"),
            },
            edits: vec![Edit {
                before: "before".into(),
                after: "after".into(),
                job_evidence: Some(evidence.clone()),
            }],
        };
        let text_check = json!({"status":"differs"});
        archive
            .record(
                &ws,
                "fixture-edit-record",
                ArchiveMaterials {
                    original: b"original",
                    docx: Some(b"edited"),
                    pdf: b"%PDF-example",
                },
                &text_check,
            )
            .unwrap();
        archive
            .confirm(&ws, "fixture-edit-record", &text_check)
            .unwrap();
        let records = crate::attempt_record::list(&ws, &job).unwrap();
        assert_eq!(records["attempts"].as_array().unwrap().len(), 1);
        let entry = std::fs::read_dir(root.path().join("application-records"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let event: Value =
            serde_json::from_slice(&std::fs::read(entry.join("events.jsonl")).unwrap()).unwrap();
        assert_eq!(event["type"], "template_edited");
        assert_eq!(event["edits"][0], json!(["before", "after"]));
        assert_eq!(
            event["job_evidence"],
            json!([{"change":1,"evidence":evidence}])
        );
        assert_eq!(event["pdf_sha256"], sha256_hex(b"%PDF-example"));
        assert_eq!(event["text_check"]["status"], "differs");
        for (key, bytes) in [
            ("original", b"original".as_slice()),
            ("docx", b"edited".as_slice()),
            ("pdf", b"%PDF-example".as_slice()),
        ] {
            assert_eq!(
                std::fs::read(entry.join("materials").join(event[key].as_str().unwrap())).unwrap(),
                bytes
            );
        }
        let attempt: Value =
            serde_json::from_slice(&std::fs::read(entry.join("attempt.json")).unwrap()).unwrap();
        assert_eq!(attempt["status"], "manual_review");
        assert_eq!(attempt["submitted_by_waypoint"], false);
    }
    #[test]
    #[ignore = "edits a fictional DOCX using local LibreOffice"]
    fn job_linked_edit_saves_record_after_conversion() {
        let _guard = TASK_TEST_LOCK.lock().unwrap();
        use waypoint_domain::{ApplicationState, JobIdentityId};
        use waypoint_store::StoredJob;
        let root = tempfile::tempdir().unwrap();
        let mut ws = waypoint_workspace::Workspace::open(root.path()).unwrap();
        let job = JobIdentityId::new("fictional-linked-edit").unwrap();
        ws.import_manual_job(
            StoredJob {
                id: job.clone(),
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
            Some("Fictional listing"),
        )
        .unwrap();
        let source = std::fs::read(std::env::var("WAYPOINT_HEADER_FIXTURE").unwrap()).unwrap();
        ws.add_document("source", "fixture.docx", &source, 1)
            .unwrap();
        start_batch(
            &ws,
            "linked-edit".into(),
            "source".into(),
            "fixture.docx".into(),
            source,
            Some(job.as_str().to_owned()),
            vec![manual_change(
                "Synthetic Header Name",
                "Fictional Header Name",
            )],
        )
        .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(40);
        loop {
            let result = poll("linked-edit", &ws).unwrap();
            if result["status"] == "complete" {
                assert_eq!(result["record_saved"], true);
                break;
            }
            assert_eq!(result["status"], "running", "{result}");
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert_eq!(
            crate::attempt_record::list(&ws, &job).unwrap()["attempts"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
    }
    #[test]
    #[ignore = "uses a fictional DOCX fixture"]
    fn failed_batch_saves_nothing() {
        let _guard = TASK_TEST_LOCK.lock().unwrap();
        let original = std::fs::read(std::env::var("WAYPOINT_EDIT_FIXTURE").unwrap()).unwrap();
        let ws = waypoint_workspace::Workspace::in_memory().unwrap();
        ws.add_document("source", "fictional.docx", &original, 1)
            .unwrap();
        start_batch(
            &ws,
            "failed".into(),
            "source".into(),
            "fictional.docx".into(),
            original.clone(),
            None,
            vec![
                manual_change("Fictional CV", "Example CV"),
                manual_change("missing text", "replacement"),
            ],
        )
        .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let result = poll("failed", &ws).unwrap();
            if result["status"] == "failed" {
                assert!(result["error"].as_str().unwrap().starts_with("Change 2:"));
                assert_eq!(ws.documents().unwrap().len(), 1);
                assert_eq!(ws.document_content("source").unwrap().unwrap(), original);
                break;
            }
            assert_eq!(result["status"], "running");
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    #[test]
    #[ignore = "edits a fictional PDF using local PDFium"]
    fn saves_reviewed_pdf_edit_and_preserves_original() {
        let _guard = TASK_TEST_LOCK.lock().unwrap();
        let path = std::env::var("WAYPOINT_EDIT_PDF_FIXTURE").unwrap();
        let original = std::fs::read(path).unwrap();
        let ws = waypoint_workspace::Workspace::in_memory().unwrap();
        ws.add_document("pdf-source", "fictional.pdf", &original, 1)
            .unwrap();
        assert!(crate::pdf_extract::edit(&original, "research", "testing")
            .unwrap_err()
            .contains("glyph"));
        assert!(
            crate::pdf_extract::edit(&original, "research", "research research research").is_err()
        );
        assert!(crate::pdf_extract::edit(&original, "not present", "anything").is_err());
        start_batch(
            &ws,
            "pdf-edit".into(),
            "pdf-source".into(),
            "fictional.pdf".into(),
            original.clone(),
            None,
            vec![
                manual_change("research", "search"),
                manual_change("qualifications", "qualification"),
            ],
        )
        .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(35);
        loop {
            let result = poll("pdf-edit", &ws).unwrap();
            if result["status"] == "complete" {
                let pdf = ws
                    .document_content(result["pdf_id"].as_str().unwrap())
                    .unwrap()
                    .unwrap();
                assert!(result["docx_id"].is_null());
                assert!(crate::pdf_extract::extract(&pdf)
                    .unwrap()
                    .contains("Fictional search and qualification."));
                assert_eq!(
                    ws.document_content("pdf-source").unwrap().unwrap(),
                    original
                );
                if let Some(path) = std::env::var_os("WAYPOINT_EDIT_PDF_OUTPUT") {
                    std::fs::write(path, pdf).unwrap();
                }
                break;
            }
            assert_eq!(result["status"], "running", "{result}");
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    #[test]
    #[ignore = "converts a fictional DOCX with local LibreOffice"]
    fn edited_docx_and_pdf_are_saved_together() {
        let _guard = TASK_TEST_LOCK.lock().unwrap();
        let path = std::env::var("WAYPOINT_EDIT_FIXTURE").expect("fixture path");
        let original = std::fs::read(path).unwrap();
        let ws = waypoint_workspace::Workspace::in_memory().unwrap();
        ws.add_document("source", "fictional.docx", &original, 1)
            .unwrap();
        start_batch(
            &ws,
            "fixture-edit".into(),
            "source".into(),
            "fictional.docx".into(),
            original.clone(),
            None,
            vec![
                manual_change("Fictional CV", "Example CV"),
                manual_change(
                    "Synthetic experience and qualifications.",
                    "Fictional research and qualifications.",
                ),
            ],
        )
        .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(40);
        loop {
            let result = poll("fixture-edit", &ws).unwrap();
            if result["status"] == "complete" {
                let docx = ws
                    .document_content(result["docx_id"].as_str().unwrap())
                    .unwrap()
                    .unwrap();
                let pdf = ws
                    .document_content(result["pdf_id"].as_str().unwrap())
                    .unwrap()
                    .unwrap();
                let text = crate::document_extract::extract("file.docx", &docx).unwrap();
                assert!(text.contains("Example CV"));
                assert!(text.contains("Fictional research and qualifications."));
                assert!(pdf.starts_with(b"%PDF-"));
                assert!(matches!(
                    result["text_check"]["status"].as_str(),
                    Some("matches" | "differs" | "unavailable")
                ));
                println!("Edited document text comparison: {}", result["text_check"]);
                assert_eq!(ws.document_content("source").unwrap().unwrap(), original);
                break;
            }
            assert_eq!(result["status"], "running", "{result}");
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
}
