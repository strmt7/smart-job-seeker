//! Save a reviewed DOCX replacement only after its PDF is generated.
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Mutex};
use waypoint_domain::{sha256_hex, JobIdentityId};
use waypoint_workspace::Workspace;
type EditedFiles = (Option<Vec<u8>>, Vec<u8>, Value);
#[derive(Clone)]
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
    job_id: Option<String>,
    context_digest: Option<String>,
    edits: Vec<Edit>,
    is_pdf: bool,
}

struct Task {
    id: String,
    document_id: String,
    digest: String,
    name: String,
    job_id: Option<String>,
    context_digest: Option<String>,
    edits: Vec<Edit>,
    result: Option<Result<EditedFiles, String>>,
}
static TASK: Mutex<Option<Task>> = Mutex::new(None);
static COMPLETED: Mutex<Option<CompletedEdit>> = Mutex::new(None);

struct CompletedEdit {
    id: String,
    response: Value,
    pending_archive: Option<PendingArchive>,
}

struct ArchiveFile {
    id: String,
    digest: String,
}

impl ArchiveFile {
    /// Reads the committed document from `ws` when its content still matches this digest.
    fn read(&self, ws: &Workspace) -> Result<Option<Vec<u8>>, crate::request_error::RequestError> {
        Ok(ws
            .document_content(&self.id)?
            .filter(|bytes| sha256_hex(bytes) == self.digest))
    }
}

struct PendingArchive {
    workspace: PathBuf,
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
    /// Retains only the identities and digests needed to reopen committed edit files.
    fn from_publication(
        ws: &Workspace,
        task: &Task,
        job: JobIdentityId,
        edited: &PublishedEdit,
        docx: Option<&[u8]>,
        pdf: &[u8],
    ) -> Option<Self> {
        let workspace = crate::attempt_record::archive_root(ws).ok()?.to_owned();
        if matches!(
            crate::attempt_record::application_archive_absent(ws, &job, &task.id),
            Ok(false)
        ) {
            return None;
        }
        Some(Self {
            workspace,
            job,
            context_digest: task.context_digest.clone()?,
            original_name: task.name.clone(),
            original: ArchiveFile {
                id: task.document_id.clone(),
                digest: task.digest.clone(),
            },
            docx: edited
                .docx
                .as_ref()
                .zip(docx)
                .map(|((id, _), bytes)| ArchiveFile {
                    id: id.clone(),
                    digest: sha256_hex(bytes),
                }),
            pdf: ArchiveFile {
                id: edited.pdf.0.clone(),
                digest: sha256_hex(pdf),
            },
            edits: task.edits.clone(),
        })
    }

    /// Restores only the missing job record for `attempt`, using a snapshot of
    /// the original job context and exact published files. Leaves any existing
    /// attempt directory in place.
    fn recover(
        &self,
        ws: &Workspace,
        attempt: &str,
        text_check: &Value,
    ) -> Result<ArchiveRecovery, String> {
        if crate::attempt_record::archive_root(ws)? != self.workspace.as_path() {
            return Ok(ArchiveRecovery::Refused(
                "This edit belongs to another workspace",
            ));
        }
        if !crate::attempt_record::application_archive_absent(ws, &self.job, attempt)? {
            return Ok(ArchiveRecovery::Refused(
                "The existing edit record is incomplete and needs review",
            ));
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
            record_edit(ws, &self.job, attempt, &self.original_name, &original,
                (docx.as_deref(), &pdf, text_check), &self.edits)?;
            Ok(ArchiveRecovery::Recorded)
        }).map_err(|error| error.to_string())
    }
}

impl CompletedEdit {
    /// Returns the same collection result after trying any pending archive write in `ws`.
    fn replay(&mut self, ws: &Workspace) -> Value {
        if let Some(archive) = self.pending_archive.as_ref() {
            match archive.recover(ws, &self.id, &self.response["text_check"]) {
                Ok(ArchiveRecovery::Recorded) => {
                    self.response["record_saved"] = json!(true);
                    self.response["record_error"] = Value::Null;
                    self.pending_archive = None;
                }
                Ok(ArchiveRecovery::Refused(error)) => {
                    self.response["record_error"] = json!(error);
                    self.pending_archive = None;
                }
                Err(error) => self.response["record_error"] = json!(error),
            }
            if self.pending_archive.is_none() {
                self.response
                    .as_object_mut()
                    .expect("template result object")
                    .remove("record_retryable");
            }
        }
        self.response.clone()
    }
}

pub fn pending() -> Result<Option<String>, String> {
    Ok(TASK
        .lock()
        .map_err(|_| "Template editing unavailable")?
        .as_ref()
        .map(|task| task.id.clone()))
}
pub(crate) fn job_context_digest(
    ws: &waypoint_workspace::Workspace,
    job: &str,
) -> Result<String, String> {
    let job = waypoint_domain::JobIdentityId::new(job).map_err(|e| e.to_string())?;
    let (_, _, _, fit_digest) = crate::fit_input::fit_inputs(ws, &job)?;
    let revision = ws.profile_revision().map_err(|e| e.to_string())?;
    let listing = ws
        .job(&job)
        .map_err(|e| e.to_string())?
        .ok_or("Job not found")?;
    let description = ws.job_description(&job).map_err(|e| e.to_string())?;
    let profile: Value = match ws.candidate_profile().map_err(|e| e.to_string())? {
        Some(profile) => serde_json::from_str(&profile).map_err(|_| "Stored profile is invalid")?,
        None => json!({}),
    };
    let instructions: String = profile["document_instructions"]
        .as_str()
        .unwrap_or("")
        .chars()
        .take(2000)
        .collect();
    Ok(sha256_hex(
        json!({"job":listing, "description":description, "fit":fit_digest, "profile_revision":revision, "document_instructions":instructions})
            .to_string()
            .as_bytes(),
    ))
}
/// Validates the reviewed edits and binds the selected job before processing.
/// The caller may supply a workspace read snapshot to bind the inputs together.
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
    let context_digest = job_id
        .as_deref()
        .map(|job| job_context_digest(ws, job))
        .transpose()?;
    Ok(PreparedBatch {
        document_id,
        name,
        source,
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
pub(crate) fn start_prepared_batch(id: String, batch: PreparedBatch) -> Result<(), String> {
    let PreparedBatch {
        document_id,
        name,
        source,
        job_id,
        context_digest,
        edits,
        is_pdf,
    } = batch;
    let mut task = TASK.lock().map_err(|_| "Template editing unavailable")?;
    if task.is_some() {
        return Err("Finish or recover the previous template edit first".into());
    }
    *task = Some(Task {
        id: id.clone(),
        document_id,
        digest: sha256_hex(&source),
        name,
        job_id,
        context_digest,
        edits: edits.clone(),
        result: None,
    });
    drop(task);
    std::thread::spawn(move || {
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
    });
    Ok(())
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
    let batch = prepare_batch(ws, document_id, name, source, job_id, edits)?;
    start_prepared_batch(id, batch)
}

struct PublishedEdit {
    original: Vec<u8>,
    docx: Option<(String, String)>,
    pdf: (String, String),
}

enum EditPublication {
    Saved(PublishedEdit),
    Rejected(&'static str),
}

/// Rechecks the saved source for `task` and writes the generated files together.
/// The writer reservation prevents the context from changing before publication.
fn publish_edit(
    ws: &waypoint_workspace::Workspace,
    task: &Task,
    docx: Option<&[u8]>,
    pdf: &[u8],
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
        let edited = (|| -> Result<_, String> {
            let docx = docx.map(|bytes| save("docx", bytes)).transpose()?;
            Ok(PublishedEdit {
                original,
                docx,
                pdf: save("pdf", pdf)?,
            })
        })()
        .map_err(|error| format!("Could not save edited files; retry status: {error}"))?;
        Ok(EditPublication::Saved(edited))
    })
    .map_err(|error| match error {
        RequestError::Message(message) => message,
        other => format!("Could not save edited files; retry status: {other}"),
    })
}

/// Returns the running state or the retained collection result for `id`.
/// A storage failure keeps the exact rendered files available for retry.
pub fn poll(id: &str, ws: &waypoint_workspace::Workspace) -> Result<Value, String> {
    let mut tasks = TASK.lock().map_err(|_| "Template editing unavailable")?;
    let Some(task) = tasks.as_mut().filter(|t| t.id == id) else {
        return COMPLETED
            .lock()
            .map_err(|_| "Template editing unavailable")?
            .as_mut()
            .filter(|completed| completed.id == id)
            .map(|completed| completed.replay(ws))
            .ok_or("Template edit not found".into());
    };
    let Some(result) = task.result.take() else {
        return Ok(json!({"status":"running"}));
    };
    let mut pending_archive = None;
    let mut response = match result {
        Err(error) => json!({"status":"failed","error":error}),
        Ok((docx, pdf, text_check)) => match publish_edit(ws, task, docx.as_deref(), &pdf) {
            Ok(EditPublication::Rejected(error)) => json!({"status":"failed","error":error}),
            Ok(EditPublication::Saved(edited)) => {
                let record = task.job_id.as_deref().map(|job_id| {
                    let job = JobIdentityId::new(job_id).map_err(|error| error.to_string())?;
                    let archived = record_edit(
                        ws,
                        &job,
                        id,
                        &task.name,
                        &edited.original,
                        (docx.as_deref(), &pdf, &text_check),
                        &task.edits,
                    );
                    if archived.is_err() {
                        pending_archive = PendingArchive::from_publication(
                            ws,
                            task,
                            job,
                            &edited,
                            docx.as_deref(),
                            &pdf,
                        );
                    }
                    archived
                });
                let record_saved = record.as_ref().map(|result| result.is_ok());
                let record_error = record.and_then(Result::err);
                let (pdf_id, pdf_name) = edited.pdf;
                json!({"status":"complete",
                    "docx_id": edited.docx.as_ref().map(|(id, _)| id),
                    "docx_name": edited.docx.as_ref().map(|(_, name)| name),
                    "pdf_id": pdf_id, "pdf_name": pdf_name,
                    "record_saved": record_saved, "record_error": record_error,
                    "text_check": text_check})
            }
            Err(error) => {
                task.result = Some(Ok((docx, pdf, text_check)));
                return Err(error);
            }
        },
    };
    if pending_archive.is_some() {
        response["record_retryable"] = json!(true);
    }
    *COMPLETED
        .lock()
        .map_err(|_| "Template editing unavailable")? = Some(CompletedEdit {
        id: id.to_owned(),
        response: response.clone(),
        pending_archive,
    });
    *tasks = None;
    Ok(response)
}

/// Saves the reviewed `edits` and exact input and output files for a new job attempt.
fn record_edit(
    ws: &waypoint_workspace::Workspace,
    job: &JobIdentityId,
    attempt_id: &str,
    name: &str,
    original: &[u8],
    output: (Option<&[u8]>, &[u8], &Value),
    edits: &[Edit],
) -> Result<(), String> {
    let (docx, pdf, text_check) = output;
    if !crate::attempt_record::application_archive_absent(ws, job, attempt_id)? {
        return Err("The existing edit record is incomplete and needs review".into());
    }
    let mut record =
        crate::attempt_record::AttemptRecord::start(ws, job, attempt_id, crate::now())?
            .ok_or("Application record requires a disk workspace")?;
    let original_name = record.material(&format!("original-{name}"), original)?;
    let docx_name = docx
        .map(|bytes| record.material("edited-template.docx", bytes))
        .transpose()?;
    let pdf_name = record.material("edited-template.pdf", pdf)?;
    let changes: Vec<_> = edits
        .iter()
        .map(|edit| (&edit.before, &edit.after))
        .collect();
    let job_evidence: Vec<_> = edits
        .iter()
        .enumerate()
        .filter_map(|(index, edit)| {
            edit.job_evidence
                .as_ref()
                .map(|proof| json!({"change":index + 1,"evidence":proof}))
        })
        .collect();
    record.event(json!({"type":"template_edited","time":crate::now(),"original":original_name,"docx":docx_name,"pdf":pdf_name,"original_sha256":sha256_hex(original),"pdf_sha256":sha256_hex(pdf),"edits":changes,"job_evidence":job_evidence,"text_check":text_check,"note":"Reviewed template edit; no application was submitted."}))?;
    record.status("manual_review", crate::now())?;
    Ok(())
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
    fn completed_edit_can_be_replayed_without_duplicate_files() {
        let _guard = TASK_TEST_LOCK.lock().unwrap();
        let ws = waypoint_workspace::Workspace::in_memory().unwrap();
        ws.add_document("original", "fixture.docx", b"fictional original", 1)
            .unwrap();
        *TASK.lock().unwrap() = Some(Task {
            id: "replay-edit".into(),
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
        assert_eq!(ws.documents().unwrap().len(), 3);
        let attempts = crate::attempt_record::list(&ws, &job).unwrap();
        let attempts = attempts["attempts"].as_array().unwrap();
        assert_eq!(attempts.len(), 1);
        assert_eq!(attempts[0]["attempt_id"], "retry-edit");
    }

    #[test]
    fn archive_retry_rejects_revised_job_context_and_preserves_published_files() {
        let _guard = TASK_TEST_LOCK.lock().unwrap();
        let root = tempfile::tempdir().unwrap();
        let (mut ws, _, first) = publish_with_missing_archive(root.path());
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
        record_edit(
            &ws,
            &job,
            "fixture-edit-record",
            "template.docx",
            b"original",
            (
                Some(b"edited"),
                b"%PDF-example",
                &json!({"status":"differs"}),
            ),
            &[Edit {
                before: "before".into(),
                after: "after".into(),
                job_evidence: Some(evidence.clone()),
            }],
        )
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
