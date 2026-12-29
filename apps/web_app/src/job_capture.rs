//! Background public-page copies. No candidate-entry driver or delivery path.
use crate::request_error::RequestError;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};
use waypoint_domain::{JobIdentityId, Sha256Digest};
pub(crate) use waypoint_store::source_runs::SOURCE_SUMMARY_BYTES;
use waypoint_store::source_runs::{
    SourceRun, SourceRunKind, SourceRunOutcome, SourceRunReceipt, SourceRunState,
};
use waypoint_workspace::{SourceRunAccess, Workspace, WorkspaceError};

#[cfg(windows)]
#[path = "archive_read.rs"]
pub(crate) mod archive_read;
#[cfg(windows)]
#[path = "capture_child.rs"]
mod capture_child;
#[cfg(windows)]
#[path = "capture_recovery.rs"]
mod capture_recovery;
#[cfg(windows)]
#[path = "email_prepare_worker.rs"]
pub(crate) mod email_prepare_worker;
#[cfg(windows)]
#[path = "source_report_read.rs"]
pub(crate) mod report_read;

pub const WORKER_FLAG: &str = "--job-source-worker";
const CANCELLED: &str = "Page capture was cancelled; partial files were retained";
const CAPTURE_DRAIN_TIMEOUT: Duration = Duration::from_secs(5);
#[cfg(any(windows, test))]
const PROGRESS_PREFIX: &str = "capture-progress ";
#[cfg(any(windows, test))]
const PROGRESS_LINE_BYTES: usize = 512;
const REPORT_RETRY_INTERVAL: Duration = Duration::from_millis(150);
const REPORT_WAIT: &str = "The workspace is busy. The app will keep trying to save the report.";
#[cfg(windows)]
const CAPTURE_SETUP_SECONDS: u64 = 1500;
// A single selected report is decoded in memory. Browser images and response
// bodies live in separate files. Keep the pipe for the receipt and errors.
pub(crate) const CAPTURE_RESULT_BYTES: usize = 8 * 1024 * 1024;
#[cfg(any(windows, test))]
const WORKER_RESULT: &str = "worker-result.json";

#[cfg(any(windows, test))]
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkerReceipt {
    schema: u8,
    task_id: String,
    request_sha256: String,
    bytes: usize,
    sha256: String,
}

#[cfg(any(windows, test))]
fn save_worker_result(
    destination: &Path,
    task_id: &str,
    request_sha256: &str,
    result: &Value,
) -> Result<WorkerReceipt, String> {
    use std::io::Write;
    crate::recorded_preview::directory(destination)?;
    if !checked_id(task_id) || result["task_id"] != task_id {
        return Err("Page capture result does not match the request".into());
    }
    let bytes = serde_json::to_vec(result).map_err(|_| "Cannot encode page capture result")?;
    if bytes.len() > CAPTURE_RESULT_BYTES {
        return Err(
            "Page capture result exceeds the selected-report budget. Partial files were retained."
                .into(),
        );
    }
    let mut file = tempfile::NamedTempFile::new_in(destination)
        .map_err(|_| "Cannot stage page capture result")?;
    file.write_all(&bytes)
        .and_then(|()| file.as_file().sync_all())
        .map_err(|_| "Cannot save page capture result")?;
    file.persist_noclobber(destination.join(WORKER_RESULT))
        .map_err(|_| "Cannot preserve page capture result")?;
    Ok(WorkerReceipt {
        schema: 2,
        task_id: task_id.to_owned(),
        request_sha256: request_sha256.to_owned(),
        bytes: bytes.len(),
        sha256: waypoint_domain::sha256_hex(&bytes),
    })
}

#[cfg(any(windows, test))]
fn load_worker_result(
    destination: &Path,
    task_id: &str,
    request_sha256: &str,
    receipt: WorkerReceipt,
) -> Result<Value, String> {
    if receipt.schema != 2
        || !checked_id(task_id)
        || receipt.task_id != task_id
        || receipt.request_sha256 != request_sha256
        || !(1..=CAPTURE_RESULT_BYTES).contains(&receipt.bytes)
        || receipt.sha256.len() != 64
        || !receipt.sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err("Invalid page capture result receipt".into());
    }
    crate::recorded_preview::directory(destination)?;
    let bytes = crate::recorded_preview::read(&destination.join(WORKER_RESULT), receipt.bytes)?;
    if bytes.len() != receipt.bytes || waypoint_domain::sha256_hex(&bytes) != receipt.sha256 {
        return Err("Saved page capture result differs from its receipt".into());
    }
    let value: Value =
        serde_json::from_slice(&bytes).map_err(|_| "Invalid saved page capture result")?;
    if value["task_id"] != task_id {
        return Err("Page capture result does not match the request".into());
    }
    Ok(value)
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    task_id: String,
    url: String,
    source: String,
    destination: PathBuf,
    policy_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    replay: Option<crate::recorded_preview::Source>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    model_choice: Option<crate::private_inference::Selection>,
}
struct PreparedCapture {
    id: String,
    job: JobIdentityId,
    workspace: PathBuf,
    source_url: String,
    kind: SourceRunKind,
    record: crate::attempt_record::AttemptRecord,
    root: PathBuf,
    request_sha256: Sha256Digest,
    candidate_revision: Option<String>,
    facts_revision: Option<String>,
    candidate_snapshot_sha256: Option<String>,
    source_page: Option<PreparedSourcePage>,
    invalidated: Option<&'static str>,
}

#[derive(Serialize)]
struct PreparedSourcePage {
    attempt_id: String,
    summary_sha256: String,
    inventory_sha256: String,
}

struct Task {
    id: String,
    job: JobIdentityId,
    preview: bool,
    workspace: PathBuf,
    inputs: crate::rehearsal_candidate::InputSelection,
    preparation: Option<Value>,
    control: Arc<RunControl>,
    worker: JoinHandle<Result<(), String>>,
}

struct RunControl {
    cancel: AtomicBool,
    stop_publication: AtomicBool,
    progress: Mutex<RunProgress>,
}

struct RunProgress {
    phase: &'static str,
    invalidated: Option<&'static str>,
    waiting_for_storage: bool,
}

impl RunControl {
    fn new() -> Self {
        Self {
            cancel: AtomicBool::new(false),
            stop_publication: AtomicBool::new(false),
            progress: Mutex::new(RunProgress {
                phase: "preparing",
                invalidated: None,
                waiting_for_storage: false,
            }),
        }
    }

    fn check_running(&self) -> Result<(), String> {
        if self.cancel.load(Ordering::Acquire) {
            Err(CANCELLED.into())
        } else {
            Ok(())
        }
    }

    fn progress(&self) -> Result<std::sync::MutexGuard<'_, RunProgress>, String> {
        self.progress
            .lock()
            .map_err(|_| "Page-copy progress unavailable".into())
    }

    #[cfg(any(windows, test))]
    fn observe_worker_progress(&self, line: &str, task_id: &str) {
        let Some(phase) = read_progress_line(line, task_id) else {
            return;
        };
        if let Ok(mut progress) = self.progress() {
            if progress.phase != "publishing" {
                progress.phase = phase;
            }
        }
    }

    fn publish(&self) -> Result<(bool, Option<&'static str>), String> {
        let mut progress = self.progress()?;
        progress.phase = "publishing";
        Ok((self.cancel.load(Ordering::Acquire), progress.invalidated))
    }
}

struct Recovery {
    workspace: PathBuf,
    worker: JoinHandle<Result<(), String>>,
}

enum Work {
    Running(Task),
    Recovering(Recovery),
    NeedsRecovery { workspace: PathBuf, error: String },
}

impl Work {
    fn workspace(&self) -> &Path {
        match self {
            Self::Running(task) => &task.workspace,
            Self::Recovering(recovery) => &recovery.workspace,
            Self::NeedsRecovery { workspace, .. } => workspace,
        }
    }
}

static TASK: Mutex<Option<Work>> = Mutex::new(None);

fn checked_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}
/// Returns whether page-copy work is registered; unavailable task state is conservatively busy.
pub fn busy() -> bool {
    TASK.lock().map(|t| t.is_some()).unwrap_or(true)
}

/// Prefer the application link for a new copy unless multiple saved listings
/// use it. A shared form can lose the selected role. An existing copy can
/// still refer to either the current listing or its current application link.
pub(crate) fn capture_url(
    ws: &Workspace,
    job: &waypoint_store::StoredJob,
    saved_digest: Option<&str>,
) -> Result<Option<String>, String> {
    let Some(listing) = job.canonical_url.as_deref() else {
        return Ok(None);
    };
    let application = ws
        .job_application_route(&job.id)
        .map_err(|e| e.to_string())?;
    let Some(digest) = saved_digest else {
        if let Some(route) = &application {
            if ws
                .shared_application_route(route)
                .map_err(|e| e.to_string())?
            {
                return Ok(Some(listing.to_owned()));
            }
        }
        return Ok(Some(application.unwrap_or_else(|| listing.to_owned())));
    };
    Ok(application
        .as_deref()
        .into_iter()
        .chain(std::iter::once(listing))
        .filter_map(|raw| url::Url::parse(raw).ok())
        .find(|url| waypoint_domain::sha256_hex(url.as_str().as_bytes()) == digest)
        .map(|url| url.to_string()))
}

fn public_url(raw: &str, profile: &Value) -> Result<(String, String), String> {
    let url = url::Url::parse(raw).map_err(|_| "Invalid source page URL")?;
    if url.scheme() != "https"
        || url.port_or_known_default() != Some(443)
        || !url.username().is_empty()
        || url.password().is_some()
        || !waypoint_connectors::is_public_host_url(url.as_str())
    {
        return Err("Source page needs a public HTTPS URL".into());
    }
    let decoded = waypoint_browser::capture_privacy::checked_reference(url.as_str())
        .map_err(|_| "Source page URL is private, authenticated or needs review")?;
    if crate::search_planner::contains_protected(
        &decoded,
        &crate::search_planner::protected_identifiers(profile),
    ) {
        return Err(
            "Source page URL contains personal information; use a public job listing".into(),
        );
    }
    let source =
        crate::manual_job::source(url.host_str().ok_or("Source page has no host")?).to_owned();
    waypoint_workspace::default_registry()
        .check_public_route(&source, waypoint_policy::Operation::Read)
        .map_err(|e| e.to_string())?;
    Ok((url.to_string(), source))
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StartCommand {
    #[serde(rename = "id")]
    pub(crate) job: JobIdentityId,
    #[serde(default, skip_serializing)]
    operation_key: Option<String>,
    attempt_id: Option<String>,
    #[serde(default)]
    rehearse: bool,
    #[serde(default)]
    public_research: bool,
    #[serde(default)]
    use_saved_contacts: bool,
    #[serde(default)]
    use_saved_history: bool,
    #[serde(default)]
    use_reviewed_facts: bool,
    #[serde(default)]
    selected_documents: Vec<crate::rehearsal_candidate::DocumentSelection>,
}

impl StartCommand {
    /// Consumes the decoded request and validates its job identity, copy/preview mode and selected
    /// input shape. Does not reserve or open a page.
    /// # Errors
    /// Rejects malformed request, mismatched mode, invalid operation key or unsupported rehearsal
    /// options.
    pub(crate) fn parse(value: Value, preview: bool) -> Result<Self, String> {
        let command: Self =
            serde_json::from_value(value).map_err(|_| "Invalid page-copy options")?;
        if command.job.as_str().trim().is_empty() || command.job.as_str().len() > 256 {
            return Err("Invalid job identity".into());
        }
        if command.attempt_id.is_some() != preview || (command.rehearse && !preview) {
            return Err("Invalid saved page selection".into());
        }
        if command
            .operation_key
            .as_deref()
            .is_some_and(|key| !checked_id(key))
        {
            return Err("Invalid page-copy operation key".into());
        }
        crate::rehearsal_candidate::validate_selections(&command.selected_documents)?;
        if !command.rehearse
            && (command.public_research
                || command.use_saved_contacts
                || command.use_saved_history
                || command.use_reviewed_facts
                || !command.selected_documents.is_empty())
        {
            return Err("Research, saved candidate information and selected PDFs require an offline rehearsal".into());
        }
        Ok(command)
    }

    fn kind(&self) -> SourceRunKind {
        if self.rehearse {
            SourceRunKind::Rehearsal
        } else if self.attempt_id.is_some() {
            SourceRunKind::Preview
        } else {
            SourceRunKind::Copy
        }
    }

    fn digest(&self) -> Result<Sha256Digest, String> {
        let json = serde_json::to_string(self).map_err(|_| "Cannot bind page-copy options")?;
        Ok(Sha256Digest::of(&json))
    }

    fn inputs(&self) -> crate::rehearsal_candidate::InputSelection {
        crate::rehearsal_candidate::InputSelection {
            contacts: self.use_saved_contacts,
            history: self.use_saved_history,
            facts: self.use_reviewed_facts,
        }
    }

    fn preparation_selection(&self) -> Option<Value> {
        self.rehearse.then(|| {
            let documents: Vec<_> = self
                .selected_documents
                .iter()
                .map(|doc| {
                    json!({
                        "document_id":doc.document_id,
                        "role":doc.role,
                        "visual_attempt":doc.visual_attempt,
                    })
                })
                .collect();
            json!({
                "source_attempt_id":self.attempt_id,
                "documents":documents,
                "saved_contacts":self.use_saved_contacts,
                "saved_history":self.use_saved_history,
                "reviewed_facts":self.use_reviewed_facts,
                "public_research":self.public_research,
            })
        })
    }

    /// Returns the retained task ID for this exact operation key and command digest, or None when
    /// no key is retained.
    /// # Errors
    /// Rejects a different command using the same key or a stored-run read failure.
    pub(crate) fn existing(&self, ws: &Workspace) -> Result<Option<String>, String> {
        let Some(key) = self.operation_key.as_deref() else {
            return Ok(None);
        };
        let Some(run) = ws.source_run_for_key(key).map_err(|e| e.to_string())? else {
            return Ok(None);
        };
        if run.command_sha256 != self.digest()? {
            return Err("The operation key already identifies a different page copy".into());
        }
        Ok(Some(run.task_id))
    }
}

/// Admits or recovers the exact page-copy command. Returns its retained task identity, reserving
/// the saved run before starting new work.
/// # Errors
/// Rejects busy/recovery state, unsaved or missing job, conflicting reservation or worker
/// admission failure.
pub(crate) fn start(ws: &Workspace, command: &StartCommand) -> Result<String, String> {
    #[cfg(debug_assertions)]
    crate::recovery_observation::CAPTURE_START.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut active = TASK.lock().map_err(|_| "Page capture unavailable")?;
    if let Some(id) = command.existing(ws)? {
        return Ok(id);
    }
    match active.as_ref() {
        Some(Work::Recovering(_)) => {
            return Err(
                "Checking cleanup from the previous page copy. Try again in a moment.".into(),
            );
        }
        Some(Work::NeedsRecovery { error, .. }) => return Err(error.clone()),
        Some(_) => return Err("Another page copy is already running".into()),
        None => {}
    }
    let workspace = ws
        .db_path
        .clone()
        .ok_or("Page copies require a saved workspace")?;
    if ws.job(&command.job).map_err(|e| e.to_string())?.is_none() {
        return Err("Job not found".into());
    }
    let access = ws.source_run_access().map_err(|e| e.to_string())?;
    let id = crate::random_id()?;
    let key = command.operation_key.as_deref().unwrap_or(&id);
    if !ws
        .reserve_source_run(
            &id,
            key,
            &command.job,
            command.kind(),
            &command.digest()?,
            crate::now(),
        )
        .map_err(|e| e.to_string())?
    {
        return Err("Another page copy is already reserved".into());
    }
    let control = Arc::new(RunControl::new());
    let worker_control = control.clone();
    let worker_command = command.clone();
    let worker_id = id.clone();
    let worker_workspace = workspace.clone();
    let worker = std::thread::Builder::new()
        .name("job-page-copy".into())
        .spawn(move || {
            prepare_run_and_publish(
                access,
                worker_command,
                worker_id,
                worker_workspace,
                &worker_control,
            )
        });
    match worker {
        Ok(worker) => {
            *active = Some(Work::Running(Task {
                id: id.clone(),
                job: command.job.clone(),
                preview: command.kind() != SourceRunKind::Copy,
                workspace,
                inputs: command.inputs(),
                preparation: command.preparation_selection(),
                control,
                worker,
            }))
        }
        Err(_) => {
            let outcome = failed("Cannot start page capture".into(), true);
            if !matches!(
                ws.finish_source_run(&id, None, &outcome, crate::now()),
                Ok(true)
            ) {
                *active = Some(Work::NeedsRecovery {
                    workspace,
                    error: "Could not record the page-copy startup failure. Reopen the app to recover it.".into(),
                });
            }
        }
    }
    Ok(id)
}

fn prepare_run_and_publish(
    access: SourceRunAccess,
    command: StartCommand,
    id: String,
    workspace: PathBuf,
    control: &RunControl,
) -> Result<(), String> {
    let ws = access.open().map_err(|e| e.to_string())?;
    let drained = AtomicBool::new(true);
    let mut binding = None;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        control.check_running()?;
        let (mut prepared, request, input) =
            prepare_capture(&ws, &command, &id, workspace.clone(), control)?;
        let result = execute_prepared(
            &ws,
            &mut prepared,
            request,
            input,
            &mut binding,
            control,
            &drained,
        );
        refresh_prepared_inputs(&ws, &mut prepared);
        let (stop, invalidated) = control.publish()?;
        prepared.invalidated = invalidated.or(prepared.invalidated);
        let stopped = stop || prepared.invalidated.is_some();
        let (value, receipt) = finalize(
            &ws,
            &mut prepared,
            result,
            stopped,
            drained.load(Ordering::Acquire),
            binding.as_ref(),
        );
        let state = match value["status"].as_str() {
            Some("complete") => SourceRunState::Complete,
            Some("cancelled") => SourceRunState::Cancelled,
            _ => SourceRunState::Failed,
        };
        Ok::<_, String>(SourceRunOutcome {
            state,
            receipt,
            error: value["error"].as_str().map(bounded_error),
            runtime_drained: drained.load(Ordering::Acquire),
        })
    }))
    .unwrap_or_else(|_| Err("Page capture worker stopped unexpectedly".into()));
    let drained = drained.load(Ordering::Acquire);
    let _ = control.publish();
    let outcome = match result {
        Ok(outcome) => outcome,
        Err(error) if error == CANCELLED && drained => SourceRunOutcome {
            state: SourceRunState::Cancelled,
            receipt: None,
            error: Some(error),
            runtime_drained: true,
        },
        Err(error) => failed(error, drained),
    };
    save_outcome(&ws, &id, binding.as_ref(), &outcome, control)?;
    if !drained {
        return Err(
            "Page-copy cleanup could not be verified. Reopen the app to check it again.".into(),
        );
    }
    Ok(())
}

fn save_outcome(
    ws: &Workspace,
    id: &str,
    binding: Option<&Sha256Digest>,
    outcome: &SourceRunOutcome,
    control: &RunControl,
) -> Result<(), String> {
    loop {
        if control.stop_publication.load(Ordering::Acquire) {
            return Err("Report saving was interrupted. Reopen the app to recover the run.".into());
        }
        let saved = (|| {
            if outcome.state == SourceRunState::Cancelled && !ws.stop_source_run(id)? {
                return Ok(false);
            }
            ws.finish_source_run(id, binding, outcome, crate::now())
        })();
        match saved {
            Ok(true) => return Ok(()),
            Ok(false) => return Err("Page-copy result no longer matches its reservation".into()),
            Err(WorkspaceError::Store(error)) if waypoint_store::is_database_busy(&error) => {
                control.progress()?.waiting_for_storage = true;
                std::thread::sleep(REPORT_RETRY_INTERVAL);
            }
            Err(error) => {
                return Err(format!(
                "Could not save the page-copy report. Reopen the app to recover the run. {error}"
            ))
            }
        }
    }
}

fn prepare_capture(
    ws: &Workspace,
    command: &StartCommand,
    id: &str,
    workspace: PathBuf,
    control: &RunControl,
) -> Result<(PreparedCapture, Request, String), String> {
    let job = &command.job;
    let documents = &command.selected_documents;
    let use_saved_contacts = command.use_saved_contacts;
    let use_saved_history = command.use_saved_history;
    let use_reviewed_facts = command.use_reviewed_facts;
    let inputs = command.inputs();
    let mut replay = command
        .attempt_id
        .as_deref()
        .map(|attempt| {
            let directory = crate::attempt_record::attempt_directory(ws, job, attempt)?;
            let proof = crate::recorded_preview::SourceProof::read(&directory)?;
            if let Some(run) = ws.source_run(attempt).map_err(|e| e.to_string())? {
                if run.job_id != *job
                    || run.kind != SourceRunKind::Copy
                    || run.state != SourceRunState::Complete
                {
                    return Err("The selected page copy has no committed archive".into());
                }
                let report = verified_report(&run, &directory, SOURCE_SUMMARY_BYTES)?;
                if run.receipt.as_ref().map(|receipt| receipt.sha256.as_str())
                    != Some(proof.summary_sha256.as_str())
                    || report["result"]["archive_inventory_sha256"] != proof.inventory_sha256
                {
                    return Err("The saved page archive inventory changed".into());
                }
            }
            Ok::<_, String>(crate::recorded_preview::Source {
                directory,
                attempt_id: attempt.to_owned(),
                job_id: job.as_str().to_owned(),
                rehearse: command.rehearse,
                public_research: command.public_research,
                candidate_snapshot_sha256: None,
                proof: Some(proof),
            })
        })
        .transpose()?;
    control.check_running()?;
    let selected = ws
        .job(job)
        .map_err(|e| e.to_string())?
        .ok_or("Job not found")?;
    waypoint_workspace::default_registry()
        .check_public_route(&selected.source, waypoint_policy::Operation::Read)
        .map_err(|e| e.to_string())?;
    let raw_profile = ws.candidate_profile().map_err(|e| e.to_string())?;
    let profile: Value = raw_profile
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|_| "Stored profile is invalid")?
        .unwrap_or_else(|| json!({}));
    if use_saved_contacts {
        if !replay.as_ref().is_some_and(|source| source.rehearse) {
            return Err("Saved contacts require an offline rehearsal".into());
        }
        if raw_profile
            .as_ref()
            .is_none_or(|raw| raw.len() > 256 * 1024)
        {
            return Err(
                "Saved contact profile is unavailable or exceeds the rehearsal input limit".into(),
            );
        }
        crate::suggestions::contact_profile_snapshot(&profile)?;
    }
    if use_saved_history {
        if !replay.as_ref().is_some_and(|source| source.rehearse)
            || raw_profile
                .as_ref()
                .is_none_or(|raw| raw.len() > 256 * 1024)
        {
            return Err(
                "Checked history requires an available saved profile and offline rehearsal".into(),
            );
        }
        crate::candidate_history::checked_snapshot(
            profile["career_history"]
                .as_str()
                .ok_or("Add checked career history before using this option")?,
        )?;
    }
    if use_reviewed_facts {
        if !replay.as_ref().is_some_and(|source| source.rehearse)
            || raw_profile
                .as_ref()
                .is_none_or(|raw| raw.len() > 256 * 1024)
        {
            return Err(
                "Reviewed qualifications require a saved profile and offline rehearsal".into(),
            );
        }
        crate::rehearsal_facts::Snapshot::stage(ws, &profile)?;
    }
    let facts_revision = use_reviewed_facts
        .then(|| ws.active_facts_digest().map_err(|e| e.to_string()))
        .transpose()?;
    let candidate_revision = (use_saved_contacts || use_saved_history || use_reviewed_facts)
        .then(|| {
            raw_profile
                .as_ref()
                .map(|raw| waypoint_domain::sha256_hex(raw.as_bytes()))
        })
        .flatten();
    let source_digest = replay
        .as_ref()
        .map(crate::recorded_preview::Source::source_digest)
        .transpose()?;
    let raw_url = capture_url(ws, &selected, source_digest.as_deref())?.ok_or(
        if source_digest.is_some() {
            "Save a page copy for the current job link first"
        } else {
            "Job has no source URL"
        },
    )?;
    let (url, source) = public_url(&raw_url, &profile)?;
    let cache_root = workspace
        .parent()
        .ok_or("Workspace model cache folder is unavailable")?
        .join("model-cache");
    let model_choice = if replay.as_ref().is_some_and(|source| source.rehearse) {
        use crate::model_preferences::NativeSelection;
        let (choice, native_choice) = match crate::model_preferences::for_native(ws)? {
            Some(NativeSelection::Reviewed(choice)) => (Some(choice), None),
            Some(NativeSelection::Custom(choice)) => (None, Some(choice)),
            None => (None, None),
        };
        Some(crate::private_inference::Selection {
            choice,
            native_choice,
            cache_root: cache_root.clone(),
        })
    } else {
        None
    };
    control.check_running()?;
    let include_materials = !replay.as_ref().is_some_and(|source| source.rehearse);
    let mut record = crate::attempt_record::AttemptRecord::start_with_materials(
        ws,
        job,
        id,
        crate::now(),
        include_materials,
    )?
    .ok_or("Page copies require a saved workspace")?;
    let root = record.source_capture_directory();
    std::fs::create_dir(&root).map_err(|_| "Cannot create page-copy folder")?;
    if use_saved_contacts || use_saved_history || use_reviewed_facts || !documents.is_empty() {
        let source = replay
            .as_mut()
            .filter(|source| source.rehearse)
            .ok_or("Saved contacts require an offline rehearsal")?;
        let raw = if use_saved_contacts || use_saved_history || use_reviewed_facts {
            Some(
                raw_profile
                    .as_deref()
                    .ok_or("Add saved contact details before using this rehearsal option")?,
            )
        } else {
            None
        };
        let snapshots = root
            .parent()
            .ok_or("Candidate record is unavailable")?
            .join("screenshots");
        source.candidate_snapshot_sha256 = Some(crate::rehearsal_candidate::stage_inputs(
            ws,
            &snapshots,
            job.as_str(),
            raw,
            inputs,
            documents,
            || control.check_running(),
        )?);
    }
    let scope = match &replay {
        Some(source) if source.rehearse => "recorded_autofill_rehearsal",
        Some(_) => "recorded_page_preview",
        None => "anonymous_public_page_copy",
    };
    record.event(
        json!({"type":"source_capture_started","time":crate::now(),"task_id":id,"scope":scope}),
    )?;
    let request = Request {
        task_id: id.to_owned(),
        url: url.clone(),
        source,
        destination: root.clone(),
        policy_sha256: waypoint_domain::sha256_hex(
            waypoint_policy::INITIAL_REGISTRY_JSON.as_bytes(),
        ),
        replay,
        model_choice,
    };
    let input = serde_json::to_string(&request).map_err(|_| "Cannot prepare page capture")?;
    if input.len() > 65536 {
        return Err("Page capture request exceeds its input budget".into());
    }
    let prepared = PreparedCapture {
        id: id.to_owned(),
        job: job.clone(),
        workspace,
        source_url: url,
        kind: command.kind(),
        record,
        root,
        request_sha256: Sha256Digest::of(&input),
        candidate_revision,
        facts_revision,
        candidate_snapshot_sha256: request
            .replay
            .as_ref()
            .and_then(|source| source.candidate_snapshot_sha256.clone()),
        source_page: request.replay.as_ref().and_then(|source| {
            let proof = source.proof.as_ref()?;
            Some(PreparedSourcePage {
                attempt_id: source.attempt_id.clone(),
                summary_sha256: proof.summary_sha256.clone(),
                inventory_sha256: proof.inventory_sha256.clone(),
            })
        }),
        invalidated: None,
    };
    Ok((prepared, request, input))
}

fn execute_prepared(
    ws: &Workspace,
    prepared: &mut PreparedCapture,
    request: Request,
    input: String,
    binding: &mut Option<Sha256Digest>,
    control: &RunControl,
    drained: &AtomicBool,
) -> Result<Value, String> {
    control.check_running()?;
    refresh_prepared_inputs(ws, prepared);
    if prepared.invalidated.is_some() {
        return Err(CANCELLED.into());
    }
    let selected = ws
        .job(&prepared.job)
        .map_err(|e| e.to_string())?
        .ok_or("Job not found")?;
    let source_digest = waypoint_domain::sha256_hex(prepared.source_url.as_bytes());
    if capture_url(ws, &selected, Some(&source_digest))?.is_none() {
        return Err("The job link changed during preparation. Start a fresh page copy.".into());
    }
    if request.replay.is_none() {
        let profile = ws
            .candidate_profile()
            .map_err(|e| e.to_string())?
            .as_deref()
            .map(serde_json::from_str)
            .transpose()
            .map_err(|_| "Stored profile is invalid")?
            .unwrap_or_else(|| json!({}));
        public_url(&request.url, &profile)?;
    }
    let _model_lease = request
        .model_choice
        .is_some()
        .then(crate::doc_suggest::lease)
        .transpose()?;
    if !ws
        .bind_source_run(&prepared.id, &prepared.request_sha256)
        .map_err(|e| e.to_string())?
    {
        if ws
            .source_run(&prepared.id)
            .map_err(|e| e.to_string())?
            .is_some_and(|run| run.state == SourceRunState::Stopping)
        {
            return Err(CANCELLED.into());
        }
        return Err("Page capture reservation changed before launch".into());
    }
    *binding = Some(prepared.request_sha256.clone());
    control.check_running()?;
    let namespace = if request.model_choice.is_some() {
        let attempt = prepared
            .root
            .parent()
            .ok_or("Model record folder is unavailable")?;
        if let Err(error) = crate::private_inference::create_namespace(attempt, &prepared.id) {
            drained.store(false, Ordering::Release);
            return Err(error);
        }
        Some(attempt)
    } else {
        None
    };
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        run_request(request, input, control, drained)
    }))
    .unwrap_or_else(|_| Err("Page capture stopped unexpectedly".into()));
    if let Some(attempt) = namespace {
        let cleanup = if drained.load(Ordering::Acquire) {
            crate::private_inference::cleanup_namespace(attempt, &prepared.id)
        } else {
            Err("Model worker teardown is unverified; private files were retained".into())
        };
        if let Err(error) = cleanup {
            drained.store(false, Ordering::Release);
            return Err(match result {
                Ok(_) => error,
                Err(original) => format!("{original}; {error}"),
            });
        }
    }
    result
}

pub(crate) enum CandidateChange {
    Profile,
    Facts,
}

/// Only rehearsals that selected the changed material need to stop. The
/// worker also rechecks the exact prepared revisions before launch and review.
pub(crate) fn invalidate_candidate_inputs(
    ws: &Workspace,
    change: CandidateChange,
) -> Result<(), String> {
    let active = TASK.lock().map_err(|_| "Page capture unavailable")?;
    let Some(Work::Running(task)) = active
        .as_ref()
        .filter(|work| ws.db_path.as_deref() == Some(work.workspace()))
    else {
        return Ok(());
    };
    let reason = match change {
        CandidateChange::Profile
            if task.inputs.contacts || task.inputs.history || task.inputs.facts =>
        {
            "candidate_profile_changed"
        }
        CandidateChange::Facts if task.inputs.facts => "candidate_facts_changed",
        _ => return Ok(()),
    };
    let mut progress = task.control.progress()?;
    if progress.phase != "publishing" {
        progress.invalidated = Some(reason);
        task.control.cancel.store(true, Ordering::Release);
    }
    Ok(())
}

fn refresh_prepared_inputs(ws: &Workspace, task: &mut PreparedCapture) {
    if ws.db_path.as_ref() != Some(&task.workspace) || task.invalidated.is_some() {
        return;
    }
    if let Some(expected) = &task.facts_revision {
        let current = ws.active_facts_digest().ok();
        if current.as_ref() != Some(expected) {
            task.invalidated = Some(if current.is_some() {
                "candidate_facts_changed"
            } else {
                "candidate_facts_unavailable"
            });
            return;
        }
    }
    if let Some(expected) = &task.candidate_revision {
        let current = ws
            .candidate_profile()
            .ok()
            .flatten()
            .map(|raw| waypoint_domain::sha256_hex(raw.as_bytes()));
        if current.as_ref() != Some(expected) {
            task.invalidated = Some(if current.is_some() {
                "candidate_profile_changed"
            } else {
                "candidate_profile_unavailable"
            });
        }
    }
}

enum Status {
    Immediate(Value),
    Report(SelectedReport),
}

struct SelectedReport {
    run: SourceRun,
    pending: bool,
}

pub(crate) enum StatusQuery<'a> {
    Task(&'a str),
    Pending {
        include_last: bool,
    },
    LatestForJob {
        job: JobIdentityId,
        completed_copy: bool,
    },
}

impl<'a> StatusQuery<'a> {
    /// Parses a pending, job-based or task-based status query from the supplied path and JSON.
    /// Does not collect a result.
    /// # Errors
    /// Rejects malformed or conflicting query identities/options.
    pub(crate) fn parse(path: &str, body: &'a Value) -> Result<Self, String> {
        if path == "/api/job-source/pending" {
            let include_last = body
                .get("include_last")
                .map(|value| value.as_bool().ok_or("Invalid page-copy status query"))
                .transpose()?
                .unwrap_or(true);
            return Ok(Self::Pending { include_last });
        }
        if let Some(job) = body.get("job_id") {
            if body.get("task_id").is_some() {
                return Err("Choose either a job or a page-copy task".into());
            }
            let job = JobIdentityId::new(job.as_str().ok_or("Invalid job identity")?)
                .map_err(|error| error.to_string())?;
            let completed_copy = body
                .get("completed_copy")
                .map(|value| value.as_bool().ok_or("Invalid page-copy status query"))
                .transpose()?
                .unwrap_or(false);
            return Ok(Self::LatestForJob {
                job,
                completed_copy,
            });
        }
        if body.get("completed_copy").is_some() {
            return Err("A completed-copy lookup needs a job identity".into());
        }
        let task = body["task_id"]
            .as_str()
            .ok_or("Missing page-copy identity")?;
        Ok(Self::Task(task))
    }
}

fn status(ws: &Workspace, query: StatusQuery<'_>) -> Result<Status, RequestError> {
    let (run, pending) = match query {
        StatusQuery::Task(id) => {
            if !checked_id(id) {
                return Err("Page copy not found".into());
            }
            if let Some(value) = active_status(ws, Some(id))? {
                return Ok(Status::Immediate(value));
            }
            let run = ws.source_run(id)?.ok_or("Page copy not found")?;
            (run, false)
        }
        StatusQuery::Pending { include_last } => {
            if let Some(value) = active_status(ws, None)? {
                return Ok(Status::Immediate(value));
            }
            let Some(run) = ws.latest_source_run()? else {
                return Ok(Status::Immediate(json!({"active":false})));
            };
            if !include_last {
                return Ok(Status::Immediate(pending_status(ws, &run, None)?));
            }
            (run, true)
        }
        StatusQuery::LatestForJob {
            job,
            completed_copy,
        } => {
            let Some(run) = ws.latest_finished_source_run(&job, completed_copy)? else {
                return Ok(Status::Immediate(Value::Null));
            };
            (run, false)
        }
    };
    if run.receipt.is_some() && !run.state.active() {
        return Ok(Status::Report(SelectedReport { run, pending }));
    }
    let value = saved_status(ws, &run)?;
    Ok(Status::Immediate(status_envelope(
        ws, &run, pending, value,
    )?))
}

fn status_envelope(
    ws: &Workspace,
    run: &SourceRun,
    pending: bool,
    value: Value,
) -> Result<Value, String> {
    if !pending {
        return Ok(value);
    }
    pending_status(ws, run, Some(value))
}

fn pending_status(ws: &Workspace, run: &SourceRun, last: Option<Value>) -> Result<Value, String> {
    let mut value = json!({"active":false});
    if let Some(last) = last {
        value["last"] = last;
    }
    let active = TASK.lock().map_err(|_| "Page capture unavailable")?;
    // A committed cleanup can be visible before the owner collects its
    // finished worker. Keep reporting the admission gate until then.
    let cleanup = match active
        .as_ref()
        .filter(|work| ws.db_path.as_deref() == Some(work.workspace()))
    {
        Some(Work::NeedsRecovery { error, .. }) => {
            Some(json!({"status":"unverified","error":error}))
        }
        Some(Work::Recovering(_)) => Some(json!({"status":"recovering"})),
        _ if run.cleanup_pending => Some(json!({"status":"recovering"})),
        _ => None,
    };
    if let Some(cleanup) = cleanup {
        value["cleanup"] = cleanup;
    }
    Ok(value)
}

impl SelectedReport {
    fn finish(self, ws: &Workspace, result: Result<Value, String>) -> Result<Value, String> {
        if self.pending {
            if let Some(value) = active_status(ws, None)? {
                return Ok(value);
            }
        }
        let value = match result {
            Ok(value) => with_current_source(ws, value),
            Err(error) => terminal_value(&self.run, Some(&error)),
        };
        status_envelope(ws, &self.run, self.pending, value)
    }
}

/// Hold new native work while the prior generation's resources are reconciled.
/// Keep the workspace lock across cleanup and its durable acknowledgement.
pub(crate) fn recover_on_open(ws: &Workspace) -> Result<(), String> {
    ws.interrupt_source_runs(crate::now())
        .map_err(|error| error.to_string())?;
    let Some(run) = ws
        .source_run_needing_cleanup()
        .map_err(|error| error.to_string())?
    else {
        return Ok(());
    };
    let mut active = TASK.lock().map_err(|_| "Page capture unavailable")?;
    if active.is_some() {
        return Err("Previous page-copy cleanup cannot replace active work".into());
    }
    let access = ws.source_run_access().map_err(|error| error.to_string())?;
    let workspace = ws
        .db_path
        .clone()
        .ok_or("Page-copy recovery requires a saved workspace")?;
    let worker = std::thread::Builder::new()
        .name("job-page-recovery".into())
        .spawn(move || reconcile_runtime(access, run));
    *active = Some(match worker {
        Ok(worker) => Work::Recovering(Recovery { workspace, worker }),
        Err(_) => Work::NeedsRecovery {
            workspace,
            error: "Cannot start previous page-copy cleanup".into(),
        },
    });
    Ok(())
}

fn reconcile_runtime(access: SourceRunAccess, run: SourceRun) -> Result<(), String> {
    let ws = access.open().map_err(|error| error.to_string())?;
    #[cfg(windows)]
    capture_recovery::reconcile(&ws, &run)?;
    #[cfg(not(windows))]
    if run.cleanup_pending {
        return Err("Previous page-copy cleanup requires Windows".into());
    }
    let request = run
        .request_sha256
        .as_ref()
        .ok_or("Previous page-copy cleanup has no request binding")?;
    let recovery = (run.state == SourceRunState::Interrupted
        && run.kind == SourceRunKind::Rehearsal)
        .then(|| {
            crate::attempt_record::attempt_directory(&ws, &run.job_id, &run.task_id)
                .and_then(|root| crate::rehearsal_archive::recover(&root, &run))
                .map_err(|error| bounded_error(&error))
        });
    if !ws
        .confirm_source_run_cleanup(&run.task_id, request, recovery)
        .map_err(|error| error.to_string())?
    {
        return Err("Previous page-copy cleanup no longer matches its record".into());
    }
    Ok(())
}

/// Requests cancellation for the exact page-copy task and returns its status outcome. Does not
/// itself establish native cleanup.
/// # Errors
/// Reports unavailable or invalid task or cancellation failure.
pub fn cancel(ws: &Workspace, id: &str) -> Result<Value, String> {
    #[cfg(debug_assertions)]
    crate::recovery_observation::CAPTURE_CANCEL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let active = TASK.lock().map_err(|_| "Page capture unavailable")?;
    let task = match active.as_ref() {
        Some(Work::Running(task))
            if task.id == id && ws.db_path.as_ref() == Some(&task.workspace) =>
        {
            task
        }
        _ => return Err("This page copy has finished or is saving its report".into()),
    };
    let progress = task.control.progress()?;
    if progress.phase == "publishing" && !task.control.cancel.load(Ordering::Acquire) {
        return Err("This page copy is saving its report".into());
    }
    task.control.cancel.store(true, Ordering::Release);
    Ok(json!({"ok":true,"stop_state":"requested","phase":progress.phase}))
}

/// Advances registered page-copy worker collection and cleanup/recovery state using the saved
/// workspace.
/// # Errors
/// Reports unavailable task state or failed retained-state update.
pub(crate) fn collect_background(ws: &Workspace) -> Result<(), String> {
    let mut active = TASK.lock().map_err(|_| "Page capture unavailable")?;
    if !active
        .as_ref()
        .is_some_and(|work| ws.db_path.as_deref() == Some(work.workspace()))
    {
        return Ok(());
    }
    let finished = match active.as_ref() {
        Some(Work::Running(task)) => task.worker.is_finished(),
        Some(Work::Recovering(recovery)) => recovery.worker.is_finished(),
        _ => false,
    };
    if !finished {
        return Ok(());
    }
    let (workspace, worker) = match active.take() {
        Some(Work::Running(task)) => (task.workspace, task.worker),
        Some(Work::Recovering(recovery)) => (recovery.workspace, recovery.worker),
        _ => unreachable!(),
    };
    if let Err(error) = worker.join().unwrap_or_else(|_| {
        Err("Page-copy worker stopped unexpectedly. Reopen the app to recover the run.".into())
    }) {
        *active = Some(Work::NeedsRecovery {
            workspace,
            error: bounded_error(&error),
        });
        return Err(error);
    }
    Ok(())
}

/// Requests page-copy shutdown and drives bounded background collection. Does not claim cleanup
/// when it cannot be confirmed.
/// # Errors
/// Reports unavailable owner, failed collection or unconfirmed cleanup.
pub(crate) fn shutdown(ws: &Workspace) -> Result<(), String> {
    // Allow the owned process shutdown, bounded profile recovery and terminal write.
    #[cfg(windows)]
    let timeout = CAPTURE_DRAIN_TIMEOUT * 3 + waypoint_browser::rehearsal::PROFILE_RECOVERY_TIMEOUT;
    #[cfg(not(windows))]
    let timeout = CAPTURE_DRAIN_TIMEOUT * 3;
    let deadline = Instant::now() + timeout;
    loop {
        let expired = Instant::now() >= deadline;
        {
            let active = TASK.lock().map_err(|_| "Page capture unavailable")?;
            match active
                .as_ref()
                .filter(|work| ws.db_path.as_deref() == Some(work.workspace()))
            {
                Some(Work::Running(task)) => {
                    let progress = task.control.progress()?;
                    if progress.phase != "publishing" {
                        task.control.cancel.store(true, Ordering::Release);
                    }
                    if expired {
                        task.control.stop_publication.store(true, Ordering::Release);
                    }
                }
                Some(Work::NeedsRecovery { error, .. }) => return Err(error.clone()),
                Some(Work::Recovering(_)) => {}
                None => return Ok(()),
            }
        }
        if expired {
            return Err("Page-copy shutdown did not reach a verified terminal state".into());
        }
        collect_background(ws)?;
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(any(windows, test))]
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkerProgress<'a> {
    phase: &'a str,
    task_id: &'a str,
}

#[cfg(any(windows, test))]
fn read_progress_line(line: &str, task_id: &str) -> Option<&'static str> {
    if line.len() > PROGRESS_LINE_BYTES {
        return None;
    }
    let notice: WorkerProgress<'_> =
        serde_json::from_str(line.strip_prefix(PROGRESS_PREFIX)?).ok()?;
    if notice.task_id != task_id {
        return None;
    }
    [
        "tools",
        "reading",
        "resources",
        "preview",
        "checking_fields",
        "rehearsal",
        "saved",
    ]
    .into_iter()
    .find(|phase| *phase == notice.phase)
}
#[cfg(any(not(windows), test))]
/// Collects the decoded status query and reads the committed selected report when necessary,
/// returning the projected outcome.
/// # Errors
/// Reports unavailable task/receipt, invalid report or workspace read failure.
pub(crate) fn status_from_disk(
    ws: &Workspace,
    query: StatusQuery<'_>,
) -> Result<Value, RequestError> {
    match status(ws, query)? {
        Status::Immediate(value) => Ok(value),
        Status::Report(report) => {
            let result = ws
                .db_path
                .as_deref()
                .and_then(Path::parent)
                .ok_or("Page copy directory is unavailable".to_owned())
                .and_then(|root| {
                    crate::attempt_record::SourcePage::committed(&report.run).read(root)
                })
                .map(|(_, value)| value);
            Ok(report.finish(ws, result)?)
        }
    }
}

/// A live worker's status stays available while SQL or report I/O is blocked.
fn active_status(ws: &Workspace, id: Option<&str>) -> Result<Option<Value>, String> {
    let active = TASK.lock().map_err(|_| "Page capture unavailable")?;
    let Some(Work::Running(task)) = active
        .as_ref()
        .filter(|work| ws.db_path.as_deref() == Some(work.workspace()))
    else {
        return Ok(None);
    };
    if id.is_some_and(|id| id != task.id) {
        return Ok(None);
    }
    let progress = task.control.progress()?;
    Ok(Some(json!({
        "active":true,"status":"running","task_id":task.id,"job_id":task.job.as_str(),
        "phase":progress.phase,"preview":task.preview,"cancelling":task.control.cancel.load(Ordering::Acquire),
        "preparation":task.preparation,
        "progress_warning":progress.waiting_for_storage.then_some(REPORT_WAIT)
    })))
}

fn saved_status(ws: &Workspace, run: &SourceRun) -> Result<Value, String> {
    if !run.state.active() {
        return Ok(terminal_value(run, None));
    }
    let active = TASK.lock().map_err(|_| "Page capture unavailable")?;
    let error = match active
        .as_ref()
        .filter(|work| ws.db_path.as_deref() == Some(work.workspace()))
    {
        Some(Work::NeedsRecovery { error, .. }) => error,
        _ => "The saved run must be recovered. Reopen the app.",
    };
    let mut value = json!({
        "status":"recovery_required","error":error,"task_id":run.task_id,"attempt_id":run.task_id,
        "job_id":run.job_id.as_str(),"record_saved":false
    });
    if run.kind != SourceRunKind::Copy {
        value["kind"] = json!("recorded_preview");
    }
    Ok(value)
}

/// The same size, identity and digest checks serve status, history and replay.
pub(crate) fn verified_report(
    run: &SourceRun,
    directory: &Path,
    limit: usize,
) -> Result<Value, String> {
    let receipt = run
        .receipt
        .as_ref()
        .ok_or("The page copy has no committed report")?;
    if receipt.bytes > limit {
        return Err("The selected page report exceeds its read budget".into());
    }
    let parent = directory
        .parent()
        .ok_or("Page copy directory is unavailable")?;
    crate::recorded_preview::directory(parent)?;
    crate::recorded_preview::directory(directory)?;
    if run.state == SourceRunState::Interrupted && run.kind == SourceRunKind::Rehearsal {
        let mut value = terminal_value(run, None);
        value["retained_preparation"] = crate::rehearsal_archive::retained(directory, run, receipt)
            .unwrap_or_else(|error| json!({"status":"unavailable","error":error}));
        return Ok(value);
    }
    let bytes =
        crate::recorded_preview::read(&directory.join("source-page-summary.json"), receipt.bytes)?;
    if bytes.len() != receipt.bytes
        || waypoint_domain::sha256_hex(&bytes) != receipt.sha256.as_str()
    {
        return Err("The saved page report has changed".into());
    }
    let mut value: Value =
        serde_json::from_slice(&bytes).map_err(|_| "Invalid saved page report")?;
    if value["task_id"] != run.task_id
        || value["attempt_id"] != run.task_id
        || value["job_id"] != run.job_id.as_str()
        || value["status"] != run.state.name()
        || value["request_sha256"].as_str() != run.request_sha256.as_ref().map(Sha256Digest::as_str)
        || (value["kind"] == "recorded_preview") != (run.kind != SourceRunKind::Copy)
        || value["record_saved"] != true
    {
        return Err("The saved page report does not match its run".into());
    }
    if run.kind == SourceRunKind::Copy && value["result"]["archive_written"] == true {
        let digest = crate::recorded_preview::inventory_digest(&directory.join("source-page"))?;
        if value["result"]["archive_inventory_sha256"] != digest {
            return Err("The saved page archive inventory changed".into());
        }
    }
    let archive = &value["result"]["preview"]["preparation_archive"];
    if archive["status"] == "saved" {
        crate::rehearsal_archive::verify(directory, archive)?;
    }
    if run.kind == SourceRunKind::Rehearsal
        && matches!(
            run.state,
            SourceRunState::Failed | SourceRunState::Cancelled
        )
        && value["retained_preparation"]["status"] == "saved"
    {
        if let Err(error) =
            crate::rehearsal_archive::verify_stopped(directory, &value["retained_preparation"])
        {
            value["retained_preparation"] = json!({"status":"unavailable","error":error});
        }
    }
    Ok(value)
}

fn terminal_value(run: &SourceRun, read_error: Option<&str>) -> Value {
    let (state, error) = if let Some(error) = read_error {
        ("evidence_unavailable", error)
    } else if run.state == SourceRunState::Interrupted {
        ("interrupted", "The previous session ended before this attempt finished. Available files remain in the application record.")
    } else {
        (
            run.state.name(),
            run.error
                .as_deref()
                .unwrap_or("The page copy could not finish."),
        )
    };
    let mut value = json!({"status":state,"error":error,"task_id":run.task_id,
        "attempt_id":run.task_id,"job_id":run.job_id.as_str(),"record_saved":false});
    if run.kind != SourceRunKind::Copy {
        value["kind"] = json!("recorded_preview");
    }
    if run.kind == SourceRunKind::Rehearsal && run.state == SourceRunState::Interrupted {
        if let Some(error) = &run.error {
            value["retained_preparation"] = json!({"status":"unavailable","error":error});
        }
    }
    value
}

fn with_current_source(ws: &Workspace, mut value: Value) -> Value {
    let matches = (|| {
        let job = JobIdentityId::new(value["job_id"].as_str()?).ok()?;
        let digest = value["source_url_sha256"].as_str()?;
        Some(
            capture_url(ws, &ws.job(&job).ok()??, Some(digest))
                .ok()?
                .is_some(),
        )
    })();
    value["current_source"] = json!(matches);
    with_current_candidate(ws, value)
}
/// Returns whether the recorded candidate source declares contacts, history or facts bound to
/// profile context.
pub(crate) fn candidate_profile_bound(source: &Value) -> bool {
    source["scope"] == "saved_candidate_contacts"
        || (source["scope"] == "saved_candidate_materials"
            && (source["contacts_selected"] == true
                || source["history_selected"] == true
                || source["facts_selected"] == true))
}
/// Compares a valid retained source-profile digest to the supplied current digest. Returns None
/// when the retained digest is invalid or either digest is absent.
pub(crate) fn candidate_profile_match(source: &Value, current: Option<&str>) -> Option<bool> {
    let expected = source["source_profile_sha256"]
        .as_str()
        .filter(|value| value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit()))?;
    current.map(|current| current == expected)
}
fn with_current_candidate(ws: &Workspace, mut value: Value) -> Value {
    let source = value["result"]["preview"]["rehearsal"]["candidate_source"].clone();
    if candidate_profile_bound(&source) {
        let current = ws
            .candidate_profile()
            .ok()
            .flatten()
            .map(|raw| waypoint_domain::sha256_hex(raw.as_bytes()));
        value["current_candidate_profile"] =
            json!(candidate_profile_match(&source, current.as_deref()));
    }
    if source["facts_selected"] == true {
        value["current_candidate_facts"] = json!(candidate_facts_match(
            &source,
            ws.active_facts_digest().ok().as_deref()
        ));
    }
    if let Some(job) = value["job_id"]
        .as_str()
        .and_then(|id| JobIdentityId::new(id).ok())
    {
        if let Some(preview) = value.pointer_mut("/result/preview") {
            crate::rehearsal_candidate::project_review_currency(ws, &job, preview);
        }
    }
    value
}

/// Compares a valid retained source-facts digest to the supplied current digest. Returns None when
/// the retained digest is invalid or either digest is absent.
pub(crate) fn candidate_facts_match(source: &Value, current: Option<&str>) -> Option<bool> {
    let expected = source["source_facts_sha256"]
        .as_str()
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))?;
    current.map(|current| current == expected)
}

fn bounded_error(error: &str) -> String {
    error
        .chars()
        .take(2048)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

fn failed(error: String, runtime_drained: bool) -> SourceRunOutcome {
    SourceRunOutcome {
        state: SourceRunState::Failed,
        receipt: None,
        error: Some(bounded_error(&error)),
        runtime_drained,
    }
}

fn finalize(
    ws: &Workspace,
    task: &mut PreparedCapture,
    result: Result<Value, String>,
    stop: bool,
    drained: bool,
    binding: Option<&Sha256Digest>,
) -> (Value, Option<SourceRunReceipt>) {
    let result = result.and_then(|result| {
        if !drained {
            return Err("Owned page-copy teardown is unverified".into());
        }
        if task.kind == SourceRunKind::Copy && result["archive_written"] == true {
            let digest = crate::recorded_preview::inventory_digest(&task.root)?;
            if result["archive_inventory_sha256"] != digest {
                return Err("The page copy inventory differs from its worker receipt".into());
            }
        }
        if let Some(snapshot) = &task.candidate_snapshot_sha256 {
            let directory = task
                .root
                .parent()
                .ok_or("Candidate record is unavailable")?;
            crate::rehearsal_candidate::verify_staged_inputs(
                &directory.join("screenshots"),
                task.job.as_str(),
                snapshot,
                result.pointer("/preview/rehearsal/candidate_source"),
            )?;
        }
        Ok(result)
    });
    let id = &task.id;
    let mut value = json!({
        "task_id":id,"job_id":task.job.as_str(),"attempt_id":id,
        "request_sha256":binding.map(Sha256Digest::as_str),
        "source_url_sha256":waypoint_domain::sha256_hex(task.source_url.as_bytes()),
    });
    if task.kind != SourceRunKind::Copy {
        value["kind"] = json!("recorded_preview");
    }
    if let Some(snapshot) = &task.candidate_snapshot_sha256 {
        value["candidate_snapshot_sha256"] = json!(snapshot);
    }
    if let Some(source) = &task.source_page {
        value["source_page"] = json!(source);
    }
    match result {
        Ok(result) => {
            value["status"] = json!(if stop { "cancelled" } else { "complete" });
            value["result"] = result;
            if stop {
                value["error"] = json!(CANCELLED);
            }
        }
        Err(error) => {
            value["status"] = json!(if error == CANCELLED && drained {
                "cancelled"
            } else {
                "failed"
            });
            value["error"] = json!(bounded_error(&error));
        }
    }
    if let Some(reason) = task.invalidated {
        value["candidate_input_invalidated"] = json!(reason);
        if value["status"] == "cancelled" {
            value["error"] = json!("Saved candidate information changed or became unavailable. Start a fresh rehearsal. Partial evidence was retained.");
        }
    }
    if let (Some(binding), Some(root)) = (&task.candidate_snapshot_sha256, task.root.parent()) {
        let images = value
            .pointer_mut("/result/preview")
            .and_then(Value::as_object_mut)
            .and_then(|preview| preview.remove("retained_screenshot_digests"));
        if let Some(images) = images {
            let archive = crate::rehearsal_archive::publish(root, &value, binding, &images)
                .unwrap_or_else(
                    |error| json!({"status":"incomplete","error":bounded_error(&error)}),
                );
            value["result"]["preview"]["preparation_archive"] = archive;
        }
    }
    if task.kind == SourceRunKind::Rehearsal
        && drained
        && binding.is_some()
        && value.get("result").is_none()
    {
        let archive = task
            .root
            .parent()
            .ok_or("The rehearsal record is unavailable".to_owned())
            .and_then(|root| crate::rehearsal_archive::publish_stopped(root, &value));
        value["retained_preparation"] = archive
            .unwrap_or_else(|error| json!({"status":"unavailable","error":bounded_error(&error)}));
    }
    value = with_current_source(ws, value);
    let event = task.record.event(json!({
        "type":"source_capture_result","time":crate::now(),"task_id":id,
        "status":value["status"],"current_source":value["current_source"],
        "archive_written":value["result"]["archive_written"],"needs_review":value["result"]["needs_review"],
    }));
    let status = task.record.status("manual_review", crate::now());
    let metadata_saved = event.is_ok() && status.is_ok();
    if task.kind == SourceRunKind::Copy
        && (value["status"] != "complete"
            || value["result"]["needs_review"] == true
            || value["current_source"] != true
            || !metadata_saved)
    {
        value["review_flag_saved"] = json!(ws
            .mark_manual_review(&task.job, "Saved page copy needs review", crate::now())
            .is_ok());
    }
    value["record_saved"] = json!(metadata_saved);
    let receipt = task
        .record
        .source_capture_result(&value)
        .ok()
        .filter(|_| metadata_saved);
    if receipt.is_none() {
        value["record_saved"] = json!(false);
        // Keep any already-written files, but publish no success without a
        // fully finalized report and its attempt record.
        if value["status"] != "failed" {
            value["status"] = json!("failed");
            value["error"] =
                json!("The page-copy report could not be saved. Partial evidence was retained.");
        }
        if task.kind == SourceRunKind::Copy && value["review_flag_saved"].is_null() {
            value["review_flag_saved"] = json!(ws
                .mark_manual_review(&task.job, "Saved page copy needs review", crate::now())
                .is_ok());
        }
    }
    (value, receipt)
}

#[cfg(any(windows, test))]
fn host_reserve(free: u64, total: u64) -> Result<(), String> {
    crate::runtime_memory::headroom(free, total)
        .map(|_| ())
        .map_err(|_| {
            "Page capture stopped to preserve host RAM. Partial files were retained.".into()
        })
}

#[cfg(any(windows, test))]
fn memory_limit(free: u64, total: u64, rehearsal: bool) -> Result<u64, String> {
    const GIB: u64 = 1024u64.pow(3);
    // Limit the whole capture tree. A shared server is outside that Job.
    // The inference worker rechecks RAM and commit before a cold load.
    let room = crate::runtime_memory::headroom(free, total)
        .map_err(|_| "Page capture paused. Check available system memory.")?;
    if room < 2 * GIB {
        return Err("Page capture needs 2 GiB above the 10% system memory reserve.".into());
    }
    Ok(room.min(if rehearsal { 20 * GIB } else { 4 * GIB }))
}

#[cfg(windows)]
fn run_request(
    request: Request,
    input: String,
    control: &RunControl,
    drained: &AtomicBool,
) -> Result<Value, String> {
    drained.store(true, Ordering::Release);
    control.check_running()?;
    control.progress()?.phase = "starting";
    #[cfg(debug_assertions)]
    crate::recovery_observation::CAPTURE_WORKER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    use processkit::{ProcessGroup, ProcessGroupOptions};
    let mut sys = sysinfo::System::new().map_err(|_| "Cannot sample memory for page capture")?;
    sys.refresh_memory();
    let memory = memory_limit(
        sys.available_memory(),
        sys.total_memory(),
        request.model_choice.is_some(),
    )?;
    let request_sha256 = Sha256Digest::of(&input);
    let rehearsal_seconds = request
        .replay
        .as_ref()
        .filter(|source| source.rehearse)
        .map_or(0, |_| crate::recorded_preview::REHEARSAL_SECONDS);
    // Preserve the declared browser session after tool and model preparation.
    let worker_time = Duration::from_secs(CAPTURE_SETUP_SECONDS + rehearsal_seconds);
    let exe = std::env::current_exe().map_err(|_| "Cannot locate the application worker")?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "Cannot start page capture runtime")?;
    let attempt = request
        .destination
        .parent()
        .ok_or("Capture record folder is unavailable")?;
    crate::recorded_preview::directory(attempt)?;
    let scratch = attempt.join(capture_recovery::SCRATCH);
    drained.store(false, Ordering::Release);
    std::fs::create_dir(&scratch).map_err(|_| "Cannot create capture scratch folder")?;
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        runtime.block_on(async {
            let group =
                ProcessGroup::with_options(ProcessGroupOptions::default().max_memory(memory))
                    .map_err(|_| "Cannot contain page capture")?;
            let mut process = capture_child::gated_command(&exe)
                .arg(WORKER_FLAG)
                .env("TEMP", &scratch)
                .env("TMP", &scratch)
                .env(
                    waypoint_browser::rehearsal::CAPTURE_RECOVERY_ID_ENV,
                    &request.task_id,
                )
                .spawn()
                .map_err(|_| "Cannot start page capture worker")?;
            let deadline = Instant::now() + worker_time;
            let mut contained = false;
            let outcome = async {
                let pid = process
                    .id()
                    .ok_or("Capture process identity is unavailable")?;
                // No request can reach the child until its native handle has
                // been assigned and the job reports this child as a member.
                group
                    .adopt(&process)
                    .map_err(|_| "Cannot assign page capture to its owned group")?;
                contained = true;
                capture_child::verify_member(&group, pid)?;
                capture_recovery::record_launch(
                    attempt,
                    &scratch,
                    &request.task_id,
                    &request_sha256,
                    pid,
                )?;
                control.check_running()?;
                tokio::time::timeout(
                    CAPTURE_DRAIN_TIMEOUT,
                    capture_child::send(&mut process, input.as_bytes()),
                )
                .await
                .map_err(|_| "Capture input pipe timed out")?
                .map_err(|_| "Cannot send page capture request")?;
                let future = capture_child::output(&mut process, control, &request.task_id);
                tokio::pin!(future);
                let mut memory_checked = Instant::now();
                let (exit, output) = loop {
                    control.check_running()?;
                    if Instant::now() >= deadline {
                        return Err("Page capture timed out; partial files were retained".into());
                    }
                    if memory_checked.elapsed() >= Duration::from_millis(500) {
                        sys.refresh_memory();
                        memory_checked = Instant::now();
                        host_reserve(sys.available_memory(), sys.total_memory())?;
                    }
                    if let Ok(result) =
                        tokio::time::timeout(Duration::from_millis(150), future.as_mut()).await
                    {
                        break result?;
                    }
                };
                let value: Value =
                    serde_json::from_slice(&output).map_err(|_| "Invalid page capture result")?;
                if value["task_id"] != request.task_id {
                    return Err("Page capture result does not match the request".into());
                }
                if !exit.success() {
                    return Err(value["error"]
                        .as_str()
                        .unwrap_or("Page capture worker failed")
                        .chars()
                        .take(1000)
                        .collect());
                }
                serde_json::from_value::<WorkerReceipt>(value)
                    .map_err(|_| "Invalid page capture result receipt".to_owned())
            }
            .await;
            let cleanup = capture_child::drain(&group, &mut process, contained).await;
            if cleanup.is_ok() {
                drained.store(true, Ordering::Release);
            }
            match (outcome, cleanup) {
                (Err(error), Err(cleanup)) => Err(format!("{error}; {cleanup}")),
                (Err(error), _) => Err(error),
                (Ok(_), Ok(())) if control.cancel.load(Ordering::Acquire) => {
                    Err(CANCELLED.to_owned())
                }
                (Ok(receipt), Ok(())) => load_worker_result(
                    &request.destination,
                    &request.task_id,
                    request_sha256.as_str(),
                    receipt,
                ),
                (Ok(_), Err(error)) => Err(error),
            }
        })
    }))
    .unwrap_or_else(|_| Err("Page capture stopped unexpectedly".into()));
    if !drained.load(Ordering::Acquire) {
        return outcome;
    }
    drained.store(false, Ordering::Release);
    if let Err(error) = capture_recovery::clear_scratch(attempt, &request.task_id, false) {
        return Err(match outcome {
            Ok(_) => error,
            Err(original) => format!("{original}; {error}"),
        });
    }
    drained.store(true, Ordering::Release);
    outcome
}
#[cfg(not(windows))]
fn run_request(
    _: Request,
    _: String,
    _: &RunControl,
    drained: &AtomicBool,
) -> Result<Value, String> {
    drained.store(true, Ordering::Release);
    Err("Background page capture requires Windows".into())
}

#[cfg(windows)]
pub(crate) fn report_phase(task_id: &str, name: &str) -> Result<String, String> {
    use std::io::Write;
    let notice = serde_json::to_string(&WorkerProgress {
        phase: name,
        task_id,
    })
    .map_err(|_| "Cannot encode capture progress")?;
    // Notify the supervisor before writing filesystem evidence. The receiver
    // leaves the terminal receipt on stdout and never reads these files.
    writeln!(std::io::stderr().lock(), "{PROGRESS_PREFIX}{notice}")
        .map_err(|_| "Cannot send capture progress")?;
    Ok(notice)
}

#[cfg(windows)]
fn phase(request: &Request, name: &str) -> Result<(), String> {
    let notice = report_phase(&request.task_id, name)?;
    std::fs::write(
        request.destination.join(format!("phase-{name}.json")),
        notice,
    )
    .map_err(|_| "Cannot save capture progress".into())
}
#[cfg(windows)]
/// Returns the bounded retained file inventory with its content digests for the supplied owned
/// capture root. Does not modify files.
/// # Errors
/// Reports unavailable or invalid archive contents, exceeded bounds or file read failure.
pub(crate) fn inventory(root: &Path) -> Result<std::collections::BTreeMap<String, String>, String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    use std::os::windows::fs::MetadataExt;
    let mut pending = vec![root.to_owned()];
    let mut files = std::collections::BTreeMap::new();
    let mut total = 0u64;
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(dir).map_err(|_| "Cannot inspect the background browser")? {
            let path = entry.map_err(|_| "Cannot inspect browser files")?.path();
            let meta =
                std::fs::symlink_metadata(&path).map_err(|_| "Cannot inspect browser files")?;
            if meta.file_attributes() & 0x400 != 0 {
                return Err("Browser files contain a reparse point".into());
            }
            if meta.is_dir() {
                pending.push(path);
                if pending.len() > 4096 {
                    return Err("Browser directory limit exceeded".into());
                }
                continue;
            }
            if !meta.is_file() {
                return Err("Unexpected background browser file".into());
            }
            total = total.saturating_add(meta.len());
            if total > 600 * 1024 * 1024 || files.len() >= 4096 {
                return Err("Background browser budget exceeded".into());
            }
            let name = path
                .strip_prefix(root)
                .map_err(|_| "Invalid browser path")?
                .to_str()
                .ok_or("Browser path is not supported")?
                .replace('\\', "/");
            let mut input = std::fs::File::open(path).map_err(|_| "Cannot read browser files")?;
            let mut hash = Sha256::new();
            let mut buffer = [0u8; 65536];
            loop {
                let n = input
                    .read(&mut buffer)
                    .map_err(|_| "Cannot read browser files")?;
                if n == 0 {
                    break;
                }
                hash.update(&buffer[..n]);
            }
            files.insert(
                name,
                hash.finalize()
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect(),
            );
        }
    }
    Ok(files)
}
#[cfg(windows)]
fn worker(request: Request) -> Result<Value, String> {
    use waypoint_browser::{
        capture_session::{CaptureBudget, CaptureOrigin, CaptureOutcome, CaptureSession},
        rehearsal::RehearsalConfig,
    };
    if !checked_id(&request.task_id)
        || !request.destination.is_absolute()
        || !request.destination.is_dir()
    {
        return Err("Invalid capture worker request".into());
    }
    if request.policy_sha256
        != waypoint_domain::sha256_hex(waypoint_policy::INITIAL_REGISTRY_JSON.as_bytes())
    {
        return Err("Page capture policy changed before launch".into());
    }
    if request.model_choice.is_some()
        && !request
            .replay
            .as_ref()
            .is_some_and(|source| source.rehearse)
    {
        return Err("Model selection is only valid for offline rehearsal".into());
    }
    let (canonical, source) = public_url(&request.url, &json!({}))?;
    if canonical != request.url || source != request.source {
        return Err("Capture source does not match its public URL".into());
    }
    let url = url::Url::parse(&canonical).map_err(|_| "Invalid page URL")?;
    phase(&request, "tools")?;
    let python = crate::runtime_setup::ensure_pdf_tools()?;
    let engine = crate::runtime_setup::ensure(crate::runtime_setup::Tool::Browser)?;
    let engine_root = engine
        .parent()
        .ok_or("Background browser is unavailable")?
        .to_owned();
    let engine_files = inventory(&engine_root)?;
    let attempt = request
        .destination
        .parent()
        .ok_or("Capture record folder is unavailable")?;
    capture_recovery::record_browser_admission(attempt)?;
    if let Some(source) = &request.replay {
        phase(
            &request,
            if source.rehearse {
                "rehearsal"
            } else {
                "preview"
            },
        )?;
        let screenshots = attempt.join("screenshots");
        let config = RehearsalConfig {
            schema: 2,
            engine_root,
            engine_files,
            content_root: PathBuf::new(),
            content_files: Default::default(),
            entry: "index.html".into(),
            seconds: if source.rehearse {
                crate::recorded_preview::REHEARSAL_SECONDS
            } else {
                120
            },
            replay_manifest: None,
            attachments: None,
        };
        let preview = crate::recorded_preview::render(
            source,
            &request.url,
            &python,
            config,
            &screenshots,
            request.model_choice.as_ref(),
            &request.task_id,
        )?;
        phase(&request, "saved")?;
        return Ok(json!({"task_id":request.task_id,"preview":preview}));
    }
    let archive = request.destination.join("archive");
    let config = RehearsalConfig {
        schema: 3,
        engine_root,
        engine_files,
        content_root: archive.clone(),
        content_files: Default::default(),
        entry: "index.html".into(),
        seconds: 30,
        replay_manifest: None,
        attachments: None,
    };
    phase(&request, "reading")?;
    let document_accept = waypoint_browser::capture_discovery::document_request_accept(
        &python,
        config.clone(),
        &request.destination.join("document-request-probe"),
    )?;
    let mut capture = CaptureSession::start(
        &archive,
        &request.url,
        vec![CaptureOrigin {
            origin: url.origin().ascii_serialization(),
            source: request.source.clone(),
        }],
        waypoint_workspace::default_registry(),
        CaptureBudget::default(),
        Arc::new(AtomicBool::new(false)),
    )?;
    capture.set_document_accept(document_accept)?;
    let entry = capture.capture_entry();
    if matches!(entry, CaptureOutcome::Recorded { .. }) {
        phase(&request, "resources")?;
        capture.discover_resources(
            &python,
            config,
            waypoint_browser::capture_discovery::MAX_DISCOVERY_ROUNDS,
            1500,
        )?;
    }
    let report =
        serde_json::to_value(capture.report()).map_err(|_| "Cannot encode capture result")?;
    let frozen = capture.freeze();
    let state = report["discovery"]["stopped"]
        .as_str()
        .unwrap_or("not_started");
    let needs_review = frozen.is_err()
        || state != "no_new_requests"
        || report["unavailable_robots_asset_origins"]
            .as_array()
            .is_some_and(|origins| !origins.is_empty())
        || report["records"]
            .as_array()
            .is_some_and(|r| r.iter().any(|v| v["outcome"]["state"] == "needs_review"));
    let archive_inventory_sha256 = if let Ok(archive) = frozen.as_ref() {
        let mut file = tempfile::NamedTempFile::new_in(&request.destination)
            .map_err(|_| "Cannot save capture inventory")?;
        serde_json::to_writer_pretty(
            &mut file,
            &json!({"schema":1,"task_id":request.task_id,"files":archive.snapshot.files,
                "entry":archive.snapshot.entry}),
        )
        .map_err(|_| "Cannot save capture inventory")?;
        std::io::Write::flush(&mut file).map_err(|_| "Cannot save capture inventory")?;
        file.persist_noclobber(request.destination.join("inventory.json"))
            .map_err(|_| "Cannot preserve capture inventory")?;
        Some(crate::recorded_preview::inventory_digest(
            &request.destination,
        )?)
    } else {
        None
    };
    phase(&request, "saved")?;
    Ok(
        json!({"task_id":request.task_id,"needs_review":needs_review,"archive_written":frozen.is_ok(),"archive_inventory_sha256":archive_inventory_sha256,"report":report}),
    )
}
/// Runs the existing bounded worker entry using its admitted request and prints the resulting
/// receipt or failure. Returns a process status code; unsupported platforms refuse the work.
pub fn worker_main() -> i32 {
    use std::io::Read;
    let mut bytes = Vec::new();
    let read = std::io::stdin().take(65537).read_to_end(&mut bytes);
    if matches!(read, Ok(0)) {
        // The launcher closed before admitting this worker. Exit before any
        // native setup or writes to a result pipe that no longer has a reader.
        return 1;
    }
    let mut identity = String::new();
    let result: Result<Value, String> = if read.is_err() || bytes.len() > 65536 {
        Err("Invalid capture worker input".to_owned())
    } else {
        serde_json::from_slice::<Request>(&bytes)
            .map_err(|_| "Invalid capture worker input".to_owned())
            .and_then(|request| {
                identity = request.task_id.clone();
                #[cfg(windows)]
                {
                    let destination = request.destination.clone();
                    let result = worker(request)?;
                    save_worker_result(
                        &destination,
                        &identity,
                        &waypoint_domain::sha256_hex(&bytes),
                        &result,
                    )
                    .and_then(|receipt| {
                        serde_json::to_value(receipt)
                            .map_err(|_| "Cannot encode page capture receipt".into())
                    })
                }
                #[cfg(not(windows))]
                {
                    let _ = request;
                    Err("Page capture requires Windows".into())
                }
            })
    };
    match result {
        Ok(value) => {
            println!("{value}");
            0
        }
        Err(error) => {
            let detail: String = error
                .chars()
                .take(1000)
                .map(|c| if c.is_control() { ' ' } else { c })
                .collect();
            println!("{}", json!({"task_id":identity,"error":detail}));
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "0123456789abcdef0123456789abcdef";
    #[test]
    fn page_worker_receipt_binds_a_large_result_to_one_task() {
        let root = tempfile::tempdir().unwrap();
        let value = json!({"task_id":ID,"report":{"details":"x".repeat(512 * 1024)}});
        let binding = Sha256Digest::of("fictional request");
        let receipt = save_worker_result(root.path(), ID, binding.as_str(), &value).unwrap();
        let compact = serde_json::to_vec(&receipt).unwrap();
        assert!(compact.len() < 1024);
        assert!(receipt.bytes > 256 * 1024);
        let decode = || serde_json::from_slice(&compact).unwrap();
        assert_eq!(
            load_worker_result(root.path(), ID, binding.as_str(), decode()).unwrap(),
            value
        );
        assert!(
            load_worker_result(root.path(), &"f".repeat(32), binding.as_str(), decode()).is_err()
        );
        assert!(load_worker_result(root.path(), ID, &"f".repeat(64), decode()).is_err());
        assert!(save_worker_result(root.path(), ID, binding.as_str(), &value).is_err());
        assert_eq!(
            load_worker_result(root.path(), ID, binding.as_str(), decode()).unwrap(),
            value
        );
        let path = root.path().join(WORKER_RESULT);
        let mut changed = std::fs::read(&path).unwrap();
        let index = changed.iter().position(|byte| *byte == b'x').unwrap();
        changed[index] = b'y';
        std::fs::write(path, changed).unwrap();
        assert!(load_worker_result(root.path(), ID, binding.as_str(), decode()).is_err());
    }

    #[test]
    fn outbound_source_urls_refuse_identifiers_authentication_and_forbidden_sources() {
        let profile = json!({"first_name":"Avery","last_name":"Invented","email":"avery@fixture.invalid","phone":"+49 555 0199"});
        for raw in [
            "https://example.org/avery-invented/jobs",
            "https://example.org/?q=avery%40fixture.invalid",
            "https://example.org/?access_token=private",
            "https://example.org/?signature=private",
            "https://example.org/?code=private",
            "https://example.org/?id_token=private",
            "https://example.org/?session_id=private",
            "https://example.org/?user[email]=hidden",
            "https://example.org/avery%2520invented/jobs",
            "https://example.org/?next=https%3A%2F%2Fother.invalid%2F%3Ftoken%3Dprivate",
            "http://example.org/jobs",
            "https://user:private@example.org/jobs",
            "https://127.0.0.1/jobs",
            "https://www.linkedin.com/jobs/view/1",
        ] {
            assert!(public_url(raw, &profile).is_err(), "{raw}");
        }
        let (url, source) = public_url("https://example.org/jobs?jobId=42", &profile).unwrap();
        assert_eq!(url, "https://example.org/jobs?jobId=42");
        assert_eq!(source, "user_supplied_url");
    }
    #[test]
    fn child_request_has_no_candidate_or_credential_fields() {
        let valid = json!({"task_id":ID,"url":"https://example.org/jobs","source":"user_supplied_url","destination":std::env::temp_dir(),"policy_sha256":"a".repeat(64)});
        let request: Request = serde_json::from_value(valid.clone()).unwrap();
        let value = serde_json::to_value(request).unwrap();
        assert_eq!(value.as_object().unwrap().len(), 5);
        let mut preview = valid.clone();
        preview["replay"] =
            json!({"directory":std::env::temp_dir(),"attempt_id":"fixture","job_id":"fictional"});
        let request: Request = serde_json::from_value(preview.clone()).unwrap();
        assert_eq!(serde_json::to_value(request).unwrap(), preview);
        preview["replay"]["rehearse"] = json!(true);
        let request: Request = serde_json::from_value(preview.clone()).unwrap();
        assert!(request.replay.as_ref().unwrap().rehearse);
        assert_eq!(serde_json::to_value(request).unwrap(), preview);
        let mut bound = preview.clone();
        bound["replay"]["candidate_snapshot_sha256"] = json!("a".repeat(64));
        let request: Request = serde_json::from_value(bound.clone()).unwrap();
        assert_eq!(serde_json::to_value(request).unwrap(), bound);
        for field in [
            "profile",
            "career_history",
            "history",
            "records",
            "email",
            "password",
            "cookies",
            "headers",
            "body",
            "browser_script",
        ] {
            let mut bad = valid.clone();
            bad[field] = json!("fictional private value");
            assert!(serde_json::from_value::<Request>(bad).is_err());
            let mut bad = preview.clone();
            bad["replay"][field] = json!("fictional private value");
            assert!(serde_json::from_value::<Request>(bad).is_err());
        }
    }
    #[test]
    fn memory_admission_preserves_reserve_and_caps_the_worker() {
        let gib = 1024u64.pow(3);
        for total in [8 * gib, 64 * gib, 128 * gib] {
            let reserve = crate::runtime_memory::reserve_bytes(total);
            assert!(host_reserve(reserve, total).is_ok());
            assert!(host_reserve(reserve - 1, total).is_err());
            for rehearsal in [false, true] {
                assert_eq!(
                    memory_limit(reserve + 2 * gib, total, rehearsal).unwrap(),
                    2 * gib
                );
                for (free, size) in [(reserve + 2 * gib - 1, total), (total + 1, total), (0, 0)] {
                    assert!(memory_limit(free, size, rehearsal).is_err());
                }
            }
        }
        assert_eq!(memory_limit(32 * gib, 64 * gib, false).unwrap(), 4 * gib);
        assert_eq!(memory_limit(32 * gib, 64 * gib, true).unwrap(), 20 * gib);
        assert_eq!(memory_limit(12 * gib, 80 * gib, true).unwrap(), 4 * gib);
        assert!(host_reserve(9 * gib, 8 * gib).is_err());
        assert!(host_reserve(0, 0).is_err());
    }
    #[test]
    fn progress_is_bounded_and_bound_to_its_task() {
        let control = RunControl::new();
        let valid = format!(
            "{PROGRESS_PREFIX}{}",
            json!({"task_id":ID,"phase":"reading"})
        );
        for invalid in [
            valid.replacen(ID, "another-task", 1),
            valid.replacen("reading", "publishing", 1),
            format!("{valid}{}", " ".repeat(PROGRESS_LINE_BYTES)),
            format!(
                "{PROGRESS_PREFIX}{}",
                json!({"task_id":ID,"phase":"saved","extra":true})
            ),
            valid.trim_start_matches(PROGRESS_PREFIX).into(),
        ] {
            control.observe_worker_progress(&invalid, ID);
            assert_eq!(control.progress().unwrap().phase, "preparing");
        }
        control.observe_worker_progress(&valid, ID);
        assert_eq!(control.progress().unwrap().phase, "reading");
        control.observe_worker_progress(&valid.replacen("reading", "checking_fields", 1), ID);
        assert_eq!(control.progress().unwrap().phase, "checking_fields");
        control.publish().unwrap();
        control.observe_worker_progress(&valid.replacen("reading", "saved", 1), ID);
        assert_eq!(control.progress().unwrap().phase, "publishing");
    }

    // Cache only the empty schema in this test process. Each case still opens its
    // own file through Workspace, including locking, sealing and all job writes.
    fn empty_capture_directory() -> tempfile::TempDir {
        use std::{fs, io::Write, sync::OnceLock};

        static EMPTY_STORE: OnceLock<Vec<u8>> = OnceLock::new();
        let bytes = EMPTY_STORE.get_or_init(|| {
            let seed = tempfile::tempdir().unwrap();
            let path = seed.path().join("jobs.sqlite3");
            drop(waypoint_store::Store::open(&path).unwrap());
            // Never copy an active database or omit a journal or WAL.
            assert_eq!(seed.path().read_dir().unwrap().count(), 1);
            let image = fs::read(path).unwrap();
            seed.close().unwrap();
            image
        });
        let dir = tempfile::tempdir().unwrap();
        fs::File::create_new(dir.path().join("jobs.sqlite3"))
            .unwrap()
            .write_all(bytes)
            .unwrap();
        dir
    }

    #[test]
    fn capture_fixture_has_a_current_empty_store_before_workspace_open() {
        let dir = empty_capture_directory();
        let path = dir.path().join("jobs.sqlite3");
        let store = waypoint_store::Store::open_existing_read_only(&path, None).unwrap();
        assert_eq!(store.job_count().unwrap(), 0);
    }

    #[test]
    fn capture_fixture_writes_and_workspace_locks_are_independent() {
        let (dir, mut first, _) = fixture();
        let (_other_dir, other, _) = fixture();
        assert_ne!(first.db_path, other.db_path);
        assert!(Workspace::open(dir.path()).is_err());
        let job = json!({
            "url": "https://example.org/second",
            "title": "Another role",
            "employer": "Another fictional employer"
        });
        crate::manual_job::add(&mut first, &job, 3).unwrap();
        drop(first);
        let reopened = Workspace::open(dir.path()).unwrap();
        assert_eq!(reopened.job_count().unwrap(), 2);
        assert_eq!(other.job_count().unwrap(), 1);
    }

    fn fixture() -> (tempfile::TempDir, Workspace, PreparedCapture) {
        capture_in(empty_capture_directory(), ID)
    }

    // Keep the ignored interruption qualification on a fresh workspace.
    #[cfg(windows)]
    fn fixture_with_id(id: &str) -> (tempfile::TempDir, Workspace, PreparedCapture) {
        capture_in(tempfile::tempdir().unwrap(), id)
    }

    fn capture_in(
        dir: tempfile::TempDir,
        id: &str,
    ) -> (tempfile::TempDir, Workspace, PreparedCapture) {
        let mut ws = Workspace::open(dir.path()).unwrap();
        let added=crate::manual_job::add(&mut ws,&json!({"url":"https://example.org/fictional","title":"Fictional role","employer":"Fictional organization","description":"Fictional source description for capture."}),1).unwrap();
        let job = JobIdentityId::new(added["id"].as_str().unwrap()).unwrap();
        let record = crate::attempt_record::AttemptRecord::start(&ws, &job, id, 2)
            .unwrap()
            .unwrap();
        let root = record.source_capture_directory();
        std::fs::create_dir(&root).unwrap();
        let archive = root.join("archive");
        std::fs::create_dir(&archive).unwrap();
        std::fs::write(archive.join("replay.json"), TEST_MANIFEST).unwrap();
        std::fs::write(root.join("inventory.json"), test_inventory()).unwrap();
        let task = PreparedCapture {
            id: id.into(),
            job,
            workspace: ws.db_path.clone().unwrap(),
            source_url: "https://example.org/fictional".into(),
            kind: SourceRunKind::Copy,
            record,
            root,
            request_sha256: Sha256Digest::of("fictional request"),
            candidate_revision: None,
            facts_revision: None,
            candidate_snapshot_sha256: None,
            source_page: None,
            invalidated: None,
        };
        (dir, ws, task)
    }
    const TEST_MANIFEST: &str =
        r#"{"schema":1,"entry_url":"https://example.org/fictional","resources":[]}"#;

    fn test_inventory() -> String {
        json!({"schema":1,"task_id":ID,"files":{"replay.json":Sha256Digest::of(TEST_MANIFEST).as_str()}}).to_string()
    }

    fn completed() -> Value {
        json!({"task_id":ID,"archive_written":true,"archive_inventory_sha256":Sha256Digest::of(&test_inventory()).as_str(),"needs_review":false,"report":{"recorded_resources":1,"requests":2}})
    }

    fn preparation_fixture_root(target: &Path, root: &Path) -> bool {
        let Ok(relative) = root.strip_prefix(target) else {
            return false;
        };
        let mut parts = relative
            .iter()
            .map(|part| part.to_str().unwrap_or_default());
        match (parts.next(), parts.next(), parts.next()) {
            (Some(single), None, None) => single.starts_with("preparation-ui-"),
            (Some(panel), Some(case), None) if panel.starts_with("preparation-panel-") => case
                .strip_prefix("case-")
                .and_then(|id| id.strip_suffix("-run"))
                .is_some_and(|id| {
                    id.len() <= 96
                        && id.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
                        && id.bytes().all(|byte| {
                            byte.is_ascii_lowercase()
                                || byte.is_ascii_digit()
                                || matches!(byte, b'_' | b'.' | b'-')
                        })
                }),
            _ => false,
        }
    }

    #[test]
    fn preparation_seed_accepts_single_and_panel_run_directories() {
        let target = Path::new("checkout/target");
        for path in [
            "preparation-ui-fixture",
            "preparation-panel-fixture/case-realistic.panel_01-run",
        ] {
            assert!(
                preparation_fixture_root(target, &target.join(path)),
                "{path}"
            );
        }
        for path in [
            "preparation-panel-fixture",
            "preparation-panel-fixture/case--run",
            "preparation-panel-fixture/case-.hidden-run",
            "preparation-panel-fixture/case-Upper-run",
            "preparation-panel-fixture/case-valid-run/child",
            "preparation-ui-fixture/case-valid-run",
        ] {
            assert!(
                !preparation_fixture_root(target, &target.join(path)),
                "{path}"
            );
        }
        assert!(!preparation_fixture_root(
            target,
            Path::new("unrelated/preparation-ui-fixture")
        ));
    }

    #[test]
    #[ignore = "seeds only the owned fictional compiled-UI qualification workspace"]
    fn seed_preparation_ui_workspace() {
        let root = PathBuf::from(std::env::var_os("WAYPOINT_PREPARATION_UI_ROOT").unwrap())
            .canonicalize()
            .unwrap();
        let target = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .canonicalize()
            .unwrap();
        let scenario = std::env::var("WAYPOINT_PREPARATION_UI_CASE").unwrap();
        seed_preparation_fixture(&target, &root, &scenario);
    }

    fn open_preparation_workspace(path: &Path) -> Workspace {
        #[cfg(all(windows, feature = "sqlcipher"))]
        let workspace = Workspace::open_encrypted(path);
        #[cfg(not(all(windows, feature = "sqlcipher")))]
        let workspace = Workspace::open(path);
        workspace.unwrap()
    }

    fn seed_preparation_fixture(target: &Path, root: &Path, scenario: &str) {
        use std::fs;

        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct FrozenPdf {
            selection: crate::rehearsal_candidate::DocumentSelection,
            filename: String,
            sha256: String,
            size: usize,
        }

        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct FrozenCandidate {
            url: String,
            entry: String,
            files: std::collections::BTreeMap<String, String>,
            history: Option<Value>,
            contacts: Option<Value>,
            #[serde(default)]
            documents: Vec<FrozenPdf>,
        }

        assert!(
            preparation_fixture_root(target, root),
            "Use a single preparation fixture or a case directory in a panel segment"
        );
        let workspace = root.join("workspace");
        fs::create_dir(&workspace).unwrap();
        let mut ws = open_preparation_workspace(&workspace);
        let frozen: Option<FrozenCandidate> = match scenario {
            "history" | "history-review" | "contacts" | "contacts-review" | "mixed"
            | "mixed-review" => Some(
                serde_json::from_slice(
                    &crate::recorded_preview::read(
                        &root.join("frozen-source.private.json"),
                        256 * 1024,
                    )
                    .unwrap(),
                )
                .unwrap(),
            ),
            "complete" | "interrupt" | "stop" | "inspection-stop" => None,
            _ => panic!("Select a fictional preparation scenario"),
        };
        let complete = matches!(scenario, "complete" | "interrupt");
        if let Some(frozen) = &frozen {
            assert!(url::Url::parse(&frozen.url).is_ok_and(|url| {
                url.scheme() == "https"
                    && url
                        .host_str()
                        .is_some_and(|host| host.ends_with(".invalid"))
            }));
            let mut profile = if let Some(contacts) = &frozen.contacts {
                let profile = crate::suggestions::contact_profile_snapshot(contacts).unwrap();
                assert_eq!(&profile, contacts);
                profile
            } else {
                json!({})
            };
            if let Some(history) = &frozen.history {
                profile["career_history"] = json!(history.to_string());
            }
            if frozen.contacts.is_some() || frozen.history.is_some() {
                ws.save_candidate_profile(&profile.to_string()).unwrap();
            }
        } else if complete {
            ws.save_candidate_profile(
                r#"{"email":"avery.rowan@fixture.invalid","auto_assess_ai":"off"}"#,
            )
            .unwrap();
        }
        let url = frozen
            .as_ref()
            .map_or("https://example.org/fictional-preparation", |frozen| {
                frozen.url.as_str()
            });
        let added = crate::manual_job::add(
            &mut ws,
            &json!({"url":url,"title":"Fictional preparation role","employer":"Fixture employer",
                "description":"Fictional role for a saved application recovery check."}),
            10,
        )
        .unwrap();
        let job = JobIdentityId::new(added["id"].as_str().unwrap()).unwrap();
        let record = crate::attempt_record::AttemptRecord::start(&ws, &job, ID, 11)
            .unwrap()
            .unwrap();
        let source = record.source_capture_directory();
        let archive = source.join("archive");
        let (entry, files, resources) = if let Some(frozen) = &frozen {
            fs::create_dir_all(&source).unwrap();
            fs::rename(root.join("frozen-archive"), &archive).unwrap();
            let manifest_bytes =
                crate::recorded_preview::read(&archive.join("replay.json"), 1024 * 1024).unwrap();
            assert_eq!(
                frozen.files.get("replay.json"),
                Some(&waypoint_domain::sha256_hex(&manifest_bytes))
            );
            let manifest: Value = serde_json::from_slice(&manifest_bytes).unwrap();
            assert_eq!(manifest["entry_url"], url);
            (
                frozen.entry.clone(),
                frozen.files.clone(),
                manifest["resources"].as_array().unwrap().len(),
            )
        } else {
            fs::create_dir_all(&archive).unwrap();
            // The load delay gives the app time to reopen and stop the offline browser.
            let delayed = b"<!doctype html><title>Fictional preparation fixture</title><script>const end = performance.now() + 12000; while (performance.now() < end) {}</script><h1>Fictional application</h1><label>Resume <input type=file></label>";
            let pages: &[(&str, &str, &[u8])] = if scenario == "inspection-stop" {
                let inspection =
                    include_str!("../tests/fixtures/preparation/field-inspection.html");
                &[(url, "index.html", inspection.as_bytes())]
            } else if complete {
                &[
                    (
                        url,
                        "index.html",
                        include_bytes!("../tests/fixtures/preparation/contact.html"),
                    ),
                    (
                        "https://example.org/fictional-preparation-attachments",
                        "attachments.html",
                        include_bytes!("../tests/fixtures/preparation/attachments.html"),
                    ),
                    (
                        "https://example.org/fictional-preparation-review",
                        "review.html",
                        include_bytes!("../tests/fixtures/preparation/review.html"),
                    ),
                ]
            } else {
                &[(url, "index.html", delayed)]
            };
            let mut files = std::collections::BTreeMap::new();
            let resources: Vec<_> = pages.iter().map(|(page_url, name, body)| {
                fs::write(archive.join(name), body).unwrap();
                let body_sha = waypoint_domain::sha256_hex(body);
                files.insert((*name).to_owned(), body_sha.clone());
                json!({"url":page_url,"method":"GET","request_body_sha256":waypoint_domain::sha256_hex(b""),
                    "status":200,"headers":[{"name":"Content-Type","value":"text/html; charset=utf-8"}],
                    "body_file":name,"body_sha256":body_sha})
            }).collect();
            let manifest = json!({"schema":1,"body_representation":"decoded_http","entry_url":url,
                "resources":resources})
            .to_string();
            fs::write(archive.join("replay.json"), &manifest).unwrap();
            files.insert(
                "replay.json".into(),
                waypoint_domain::sha256_hex(manifest.as_bytes()),
            );
            ("index.html".to_owned(), files, pages.len())
        };
        let manifest_sha = files["replay.json"].clone();
        let inventory = json!({"schema":1,"task_id":ID,"files":files,"entry":entry}).to_string();
        fs::write(source.join("inventory.json"), &inventory).unwrap();
        let mut copy = PreparedCapture {
            id: ID.into(),
            job: job.clone(),
            workspace: ws.db_path.clone().unwrap(),
            source_url: url.into(),
            kind: SourceRunKind::Copy,
            record,
            root: source,
            request_sha256: Sha256Digest::of("fictional active-preparation source"),
            candidate_revision: None,
            facts_revision: None,
            candidate_snapshot_sha256: None,
            source_page: None,
            invalidated: None,
        };
        reserve_fixture(&ws, &copy);
        let request = copy.request_sha256.clone();
        let result = json!({"task_id":ID,"archive_written":true,
            "archive_inventory_sha256":Sha256Digest::of(&inventory).as_str(),
            "needs_review":false,"report":{"recorded_resources":resources,"requests":resources}});
        let (value, receipt) = finalize(&ws, &mut copy, Ok(result), false, true, Some(&request));
        assert_eq!(value["status"], "complete");
        assert!(ws
            .finish_source_run(
                ID,
                Some(&request),
                &SourceRunOutcome {
                    state: SourceRunState::Complete,
                    receipt,
                    error: None,
                    runtime_drained: true,
                },
                12
            )
            .unwrap());
        let mut published = json!({"job_id":job.as_str(),"copy_id":ID,"manifest_sha256":manifest_sha,
            "archive_inventory_sha256":Sha256Digest::of(&inventory).as_str()});
        if let Some(frozen) = &frozen {
            let selections: Vec<_> = frozen
                .documents
                .iter()
                .map(|pdf| pdf.selection.clone())
                .collect();
            crate::rehearsal_candidate::validate_selections(&selections).unwrap();
            if !selections.is_empty() {
                let pdf_root = root.join("frozen-pdfs");
                crate::recorded_preview::directory(&pdf_root).unwrap();
                let mut total = 0usize;
                for pdf in &frozen.documents {
                    let name = Path::new(&pdf.filename);
                    assert_eq!(
                        name.file_name().and_then(|part| part.to_str()),
                        Some(pdf.filename.as_str())
                    );
                    assert!(
                        pdf.filename.ends_with(".pdf") && pdf.selection.visual_attempt.is_none()
                    );
                    assert!((1..=10 * 1024 * 1024).contains(&pdf.size));
                    total += pdf.size;
                    assert!(total <= 64 * 1024 * 1024);
                    let bytes =
                        crate::recorded_preview::read(&pdf_root.join(name), pdf.size).unwrap();
                    assert_eq!(bytes.len(), pdf.size);
                    assert!(bytes.starts_with(b"%PDF-"));
                    assert_eq!(waypoint_domain::sha256_hex(&bytes), pdf.sha256);
                    ws.add_document(&pdf.selection.document_id, &pdf.filename, &bytes, 13)
                        .unwrap();
                }
            }
            let frozen_candidate = root.join("frozen-candidate");
            let candidate = frozen_candidate.join("screenshots");
            fs::create_dir_all(&candidate).unwrap();
            fs::create_dir(frozen_candidate.join("materials")).unwrap();
            let profile = ws.candidate_profile().unwrap();
            let selection = crate::rehearsal_candidate::InputSelection {
                history: frozen.history.is_some(),
                contacts: frozen.contacts.is_some(),
                ..Default::default()
            };
            let snapshot = crate::rehearsal_candidate::stage_inputs(
                &ws,
                &candidate,
                job.as_str(),
                profile.as_deref(),
                selection,
                &selections,
                || Ok(()),
            )
            .unwrap();
            let verified = crate::rehearsal_candidate::verify_staged_inputs(
                &candidate,
                job.as_str(),
                &snapshot,
                None,
            )
            .unwrap();
            published["candidate_inputs"] = json!({
                "history": selection.history,
                "contacts": selection.contacts,
                "documents": verified["documents"],
            });
            published["candidate_snapshot_sha256"] = json!(snapshot);
            published["candidate_profile_sha256"] = verified["profile_sha256"].clone();
            fs::write(root.join("fixture.private.json"), published.to_string()).unwrap();
            return;
        }
        let pdf = fs::read(root.join("candidate.pdf")).unwrap();
        assert!(pdf.starts_with(b"%PDF-") && pdf.len() < 1024 * 1024);
        let document = "fixture-resume";
        let name = "Fictional preparation resume.pdf";
        ws.add_document(document, name, &pdf, 13).unwrap();
        let check = "a".repeat(32);
        let mut review = crate::attempt_record::AttemptRecord::start(&ws, &job, &check, 14)
            .unwrap()
            .unwrap();
        let material = review.material(name, &pdf).unwrap();
        let sha = waypoint_domain::sha256_hex(&pdf);
        review.document_visual_report(&json!({"status":"complete","material":material,
            "document_sha256":sha,"context_sha256":crate::document_context::document_visual_digest(&ws,&job).unwrap().as_str(),
            "report":{"complete":true,"document_sha256":sha,"pages":1,"pages_inspected":1,"findings":[]}
        })).unwrap();
        published["pdf_id"] = json!(document);
        published["pdf_name"] = json!(name);
        published["pdf_sha256"] = json!(sha);
        published["check_id"] = json!(check);
        fs::write(root.join("fixture.private.json"), published.to_string()).unwrap();
    }

    #[test]
    fn compiled_preparation_seed_reopens_a_frozen_panel_case() {
        use std::fs;
        let folder = tempfile::tempdir().unwrap();
        let target = folder.path().canonicalize().unwrap();
        let root = target.join("preparation-panel-fixture/case-contact-run");
        let archive = root.join("frozen-archive");
        fs::create_dir_all(&archive).unwrap();
        let url = "https://fixture.invalid/contact";
        let body = include_bytes!("../tests/fixtures/preparation/contact.html");
        let body_sha = waypoint_domain::sha256_hex(body);
        let manifest = json!({"schema":1,"body_representation":"decoded_http","entry_url":url,
            "resources":[{"url":url,"method":"GET","request_body_sha256":Sha256Digest::of("").as_str(),
                "status":200,"headers":[{"name":"Content-Type","value":"text/html"}],
                "body_file":"index.html","body_sha256":body_sha}]}).to_string();
        let manifest_sha = Sha256Digest::of(&manifest);
        fs::write(archive.join("index.html"), body).unwrap();
        fs::write(archive.join("replay.json"), manifest.as_bytes()).unwrap();
        let original = json!({"url":url,"entry":"index.html",
            "files":{"index.html":body_sha.as_str(),"replay.json":manifest_sha.as_str()},
            "contacts":{"email":"fixture@example.invalid"},"history":null});
        fs::write(
            root.join("frozen-source.private.json"),
            original.to_string(),
        )
        .unwrap();
        seed_preparation_fixture(&target, &root, "contacts-review");

        let published: Value =
            serde_json::from_slice(&fs::read(root.join("fixture.private.json")).unwrap()).unwrap();
        assert_eq!(published["manifest_sha256"], manifest_sha.as_str());
        assert_eq!(published["candidate_inputs"]["contacts"], true);
        let workspace = open_preparation_workspace(&root.join("workspace"));
        let job = JobIdentityId::new(published["job_id"].as_str().unwrap()).unwrap();
        let restored = status_from_disk(
            &workspace,
            StatusQuery::LatestForJob {
                job,
                completed_copy: true,
            },
        )
        .unwrap();
        assert_eq!(restored["status"], "complete");
        assert_eq!(restored["record_saved"], true);
        assert_eq!(restored["attempt_id"], published["copy_id"]);
        assert_eq!(
            restored["result"]["archive_inventory_sha256"],
            published["archive_inventory_sha256"]
        );
    }

    fn finalize_fixture(
        ws: &Workspace,
        task: &mut PreparedCapture,
        result: Result<Value, String>,
    ) -> Value {
        let stopping = task.invalidated.is_some();
        let binding = task.request_sha256.clone();
        finalize(ws, task, result, stopping, true, Some(&binding)).0
    }
    #[test]
    fn completion_saves_summary_and_original_job_without_applying() {
        let (_dir, ws, mut task) = fixture();
        let value = finalize_fixture(&ws, &mut task, Ok(completed()));
        assert_eq!(value["status"], "complete");
        assert_eq!(value["record_saved"], true);
        assert_eq!(value["current_source"], true);
        let records = crate::attempt_record::list(&ws, &task.job).unwrap();
        assert_eq!(records["attempts"][0]["source_page_copy"]["resources"], 1);
        assert_eq!(records["attempts"][0]["status"], "manual_review");
        assert_eq!(
            ws.job(&task.job).unwrap().unwrap().state,
            waypoint_domain::ApplicationState::Discovered
        );
        assert!(
            std::fs::read_to_string(task.record.test_directory().join("original-job.txt"))
                .unwrap()
                .contains("Fictional source description for capture.")
        );
    }
    #[test]
    fn public_control_history_is_durable_and_rejects_value_bearing_metadata() {
        for injected in [false, true] {
            let (_dir, ws, mut task) = fixture();
            let mut result = completed();
            let mut outline = json!({"schema":1,"scope":"root_frame_accessibility_tree","status":"observed","reason":null,"nodes":3,"omitted_controls":0,"unlabelled_controls":0,"omitted_texts":0,"controls":[{"number":1,"role":"textbox","label":"Full name","description":null,"context":["Your details"],"context_incomplete":false,"required":true,"disabled":null}]});
            if injected {
                outline["controls"][0]["value"] = json!("private-value-must-not-be-projected");
            }
            result["report"]["discovery"] = json!({"form_outline":outline});
            finalize_fixture(&ws, &mut task, Ok(result));
            let records = crate::attempt_record::list(&ws, &task.job).unwrap();
            let saved = &records["attempts"][0]["source_page_copy"]["form_outline"];
            if injected {
                assert_eq!(saved["status"], "unavailable");
            } else {
                assert_eq!(saved["controls"][0]["label"], "Full name");
                assert!(saved["controls"][0]["disabled"].is_null());
            }
            assert!(!saved
                .to_string()
                .contains("private-value-must-not-be-projected"));
        }
    }
    #[test]
    fn cached_results_recheck_source_identity_instead_of_trusting_cached_flags() {
        let (_dir, ws, mut task) = fixture();
        let mut value = finalize_fixture(&ws, &mut task, Ok(completed()));
        value["current_source"] = json!(false);
        assert_eq!(
            with_current_source(&ws, value.clone())["current_source"],
            true
        );
        value["source_url_sha256"] = json!("another-source");
        value["current_source"] = json!(true);
        assert_eq!(
            with_current_source(&ws, value.clone())["current_source"],
            false
        );
        value.as_object_mut().unwrap().remove("source_url_sha256");
        assert!(with_current_source(&ws, value)["current_source"].is_null());
    }

    #[test]
    fn stored_application_link_and_listing_are_both_current_capture_sources() {
        let listing = "https://jobs.lever.co/fictional/fixture";
        let application = "https://jobs.lever.co/fictional/fixture/apply";
        let replacement = "https://jobs.lever.co/fictional/fixture/apply-now";
        let mut ws = Workspace::in_memory().unwrap();
        let discover = |ws: &mut Workspace, route: Option<&str>, time| {
            let response = json!([{
                "id":"fixture", "text":"Engineer", "hostedUrl":listing, "applyUrl":route
            }]);
            let fetcher = waypoint_workspace::StaticFetcher::default().route(
                "https://api.lever.co/v0/postings/fictional?mode=json",
                &response.to_string(),
            );
            ws.discover(
                &[waypoint_workspace::DiscoveryTarget::new(
                    "lever",
                    "fictional",
                )],
                &fetcher,
                time,
            )
        };
        assert_eq!(discover(&mut ws, Some(application), 100).inserted, 1);
        let id = JobIdentityId::new(ws.job_id_by_canonical_url(listing).unwrap().unwrap()).unwrap();
        let job = ws.job(&id).unwrap().unwrap();
        for (time, reported, route) in [
            (100, Some(application), Some(application)),
            (101, Some(replacement), Some(replacement)),
            (102, Some("https://example.org/apply"), None),
            (103, Some(application), Some(application)),
            (104, None, None),
        ] {
            if time > 100 {
                assert_eq!(discover(&mut ws, reported, time).unchanged, 1);
            }
            assert_eq!(
                capture_url(&ws, &job, None).unwrap().as_deref(),
                Some(route.unwrap_or(listing)),
            );
            for url in [listing, application, replacement] {
                let digest = waypoint_domain::sha256_hex(url.as_bytes());
                let expected = (url == listing || Some(url) == route).then_some(url);
                assert_eq!(
                    capture_url(&ws, &job, Some(&digest)).unwrap().as_deref(),
                    expected
                );
                let value = json!({"job_id":id,"source_url_sha256":digest});
                assert_eq!(
                    with_current_source(&ws, value)["current_source"],
                    expected.is_some()
                );
            }
        }
    }

    #[test]
    fn qualification_corrections_cancel_the_bound_task_and_change_cached_freshness() {
        let (_dir, mut ws, mut task) = fixture();
        ws.save_candidate_profile("{}").unwrap();
        let claim = ws
            .add_fact(
                "Fictional old skill",
                waypoint_workspace::FactOrigin::UserAttested,
            )
            .unwrap();
        let digest = ws.active_facts_digest().unwrap();
        task.facts_revision = Some(digest.clone());
        refresh_prepared_inputs(&ws, &mut task);
        assert!(task.invalidated.is_none());
        let source = json!({"scope":"saved_candidate_materials","facts_selected":true,"source_profile_sha256":waypoint_domain::sha256_hex(b"{}"),"source_facts_sha256":digest});
        let value = json!({"result":{"preview":{"rehearsal":{"candidate_source":source}}}});
        assert_eq!(
            with_current_candidate(&ws, value.clone())["current_candidate_facts"],
            true
        );
        ws.correct_fact_if_unchanged(&claim, "Fictional old skill", "Fictional new skill", 1)
            .unwrap();
        refresh_prepared_inputs(&ws, &mut task);
        assert_eq!(task.invalidated, Some("candidate_facts_changed"));
        assert!(task.invalidated.is_some());
        assert_eq!(
            with_current_candidate(&ws, value)["current_candidate_facts"],
            false
        );
        let value = finalize_fixture(&ws, &mut task, Ok(completed()));
        assert_eq!(value["status"], "cancelled");
        assert_eq!(value["record_saved"], true);
    }

    #[test]
    fn corrected_candidate_inputs_cancel_only_the_bound_workspace_and_preserve_evidence() {
        let (_dir, ws, mut task) = fixture();
        let raw = r#"{"first_name":"Avery"}"#;
        ws.save_candidate_profile(raw).unwrap();
        task.candidate_revision = Some(waypoint_domain::sha256_hex(raw.as_bytes()));
        refresh_prepared_inputs(&ws, &mut task);
        assert!(task.invalidated.is_none());
        let (_other_dir, other, _) = fixture();
        other.save_candidate_profile("{}").unwrap();
        refresh_prepared_inputs(&other, &mut task);
        assert!(task.invalidated.is_none());
        ws.save_candidate_profile(r#"{"first_name":"Morgan"}"#)
            .unwrap();
        refresh_prepared_inputs(&ws, &mut task);
        assert!(task.invalidated.is_some());
        assert_eq!(task.invalidated, Some("candidate_profile_changed"));
        let value = finalize_fixture(&ws, &mut task, Ok(completed()));
        assert_eq!(value["status"], "cancelled");
        assert_eq!(value["result"], completed());
        assert_eq!(value["record_saved"], true);
        let (_dir, ws, mut document_only) = fixture();
        document_only.candidate_revision = None;
        ws.save_candidate_profile("{}").unwrap();
        refresh_prepared_inputs(&ws, &mut document_only);
        assert!(document_only.invalidated.is_none());
    }
    #[test]
    fn candidate_invalidation_never_hides_a_failed_native_shutdown() {
        let (_dir, ws, mut task) = fixture();
        task.invalidated = Some("candidate_profile_changed");
        let value = finalize_fixture(
            &ws,
            &mut task,
            Err("Capture shutdown is unconfirmed".into()),
        );
        assert_eq!(value["status"], "failed");
        assert_eq!(value["error"], "Capture shutdown is unconfirmed");
        assert_eq!(
            value["candidate_input_invalidated"],
            "candidate_profile_changed"
        );
    }
    #[test]
    fn candidate_snapshot_freshness_is_recomputed_without_changing_its_source() {
        let (_dir, ws, _task) = fixture();
        let raw = r#"{"email":"morgan@example.invalid"}"#;
        ws.save_candidate_profile(raw).unwrap();
        let value = json!({"result":{"preview":{"rehearsal":{"candidate_source":{"scope":"saved_candidate_contacts","source_profile_sha256":waypoint_domain::sha256_hex(raw.as_bytes())}}}},"current_candidate_profile":false});
        assert_eq!(
            with_current_candidate(&ws, value.clone())["current_candidate_profile"],
            true
        );
        ws.save_candidate_profile(r#"{"email":"changed@example.invalid"}"#)
            .unwrap();
        let revised = with_current_candidate(&ws, value.clone());
        assert_eq!(revised["current_candidate_profile"], false);
        assert_eq!(revised["result"], value["result"]);
        let missing = json!({"result":{"preview":{"rehearsal":{"candidate_source":{"scope":"saved_candidate_contacts"}}}}});
        assert!(with_current_candidate(&ws, missing)["current_candidate_profile"].is_null());
    }
    #[test]
    fn cancellation_does_not_hide_an_unconfirmed_shutdown() {
        for (error, status) in [
            (CANCELLED, "cancelled"),
            ("Capture shutdown is unconfirmed", "failed"),
        ] {
            let (_dir, ws, mut task) = fixture();
            let value = finalize_fixture(&ws, &mut task, Err(error.into()));
            assert_eq!(value["status"], status);
            assert!(!ws.manual_review_reasons(&task.job).unwrap().is_empty());
        }
    }
    #[test]
    fn summary_write_failure_is_reported_and_does_not_leave_an_active_record() {
        let (_dir, ws, mut task) = fixture();
        std::fs::create_dir(
            task.record
                .test_directory()
                .join("source-page-summary.json"),
        )
        .unwrap();
        let value = finalize_fixture(&ws, &mut task, Ok(completed()));
        assert_eq!(value["record_saved"], false);
        assert_eq!(
            crate::attempt_record::list(&ws, &task.job).unwrap()["attempts"][0]["status"],
            "manual_review"
        );
        assert!(!ws.manual_review_reasons(&task.job).unwrap().is_empty());
    }

    fn reserve_fixture(ws: &Workspace, task: &PreparedCapture) {
        let cmd =
            StartCommand::parse(json!({"id":task.job.as_str(),"operation_key":ID}), false).unwrap();
        assert!(ws
            .reserve_source_run(
                ID,
                ID,
                &task.job,
                SourceRunKind::Copy,
                &cmd.digest().unwrap(),
                2
            )
            .unwrap());
        assert!(ws.bind_source_run(ID, &task.request_sha256).unwrap());
        assert_eq!(cmd.existing(ws).unwrap().as_deref(), Some(ID));
        let changed = StartCommand::parse(
            json!({"id":task.job.as_str(),"operation_key":ID,"attempt_id":"older"}),
            true,
        )
        .unwrap();
        assert!(changed.existing(ws).is_err());
    }

    #[cfg(all(windows, feature = "sqlcipher"))]
    #[test]
    fn staging_connection_retains_encrypted_workspace_protection_and_owner_lock() {
        let dir = tempfile::tempdir().unwrap();
        let owner = Workspace::open_encrypted(dir.path()).unwrap();
        let attached = owner.source_run_access().unwrap().open().unwrap();
        let profile = r#"{"first_name":"Fictional"}"#;
        owner.save_candidate_profile(profile).unwrap();
        assert_eq!(
            attached.candidate_profile().unwrap().as_deref(),
            Some(profile)
        );
        drop(owner);
        assert!(Workspace::open_encrypted(dir.path()).is_err());
        drop(attached);
        assert!(Workspace::open_encrypted(dir.path()).is_ok());
    }

    #[test]
    fn staged_report_without_a_commit_stays_interrupted_after_workspace_reopen() {
        let (dir, ws, mut task) = fixture();
        reserve_fixture(&ws, &task);
        assert!(ws.stop_source_run(ID).unwrap());
        let binding = task.request_sha256.clone();
        let (_, receipt) = finalize(&ws, &mut task, Ok(completed()), true, true, Some(&binding));
        assert!(receipt.is_some());
        let report = task
            .record
            .test_directory()
            .join("source-page-summary.json");
        let request = task.request_sha256.clone();
        let job = task.job.clone();
        drop(ws);
        let reopened = Workspace::open(dir.path()).unwrap();
        assert_eq!(reopened.interrupt_source_runs(3).unwrap(), 1);
        assert_eq!(reopened.interrupt_source_runs(4).unwrap(), 0);
        assert_eq!(
            status_from_disk(&reopened, StatusQuery::Task(ID)).unwrap()["status"],
            "interrupted"
        );
        assert!(report.is_file());
        assert!(crate::attempt_record::source_page_report(&reopened, &job, ID).is_err());
        let attempts = crate::attempt_record::list(&reopened, &job).unwrap();
        assert_eq!(
            attempts["attempts"][0]["source_page_copy"]["status"],
            "interrupted"
        );
        assert!(!reopened
            .finish_source_run(
                ID,
                Some(&request),
                &SourceRunOutcome {
                    state: SourceRunState::Cancelled,
                    receipt,
                    error: None,
                    runtime_drained: true,
                },
                5
            )
            .unwrap());
    }

    #[test]
    fn publication_retry_reuses_only_the_identical_saved_page_report() {
        let (_dir, _ws, task) = fixture();
        let expected = json!({"status":"complete","task_id":ID});
        let receipt = task.record.source_capture_result(&expected).unwrap();
        assert_eq!(
            task.record.source_capture_result(&expected).unwrap(),
            receipt
        );
        assert!(task
            .record
            .source_capture_result(&json!({"status":"finished","task_id":ID}))
            .is_err());
        assert_eq!(
            task.record.source_capture_result(&expected).unwrap(),
            receipt
        );
    }

    #[test]
    #[cfg(windows)]
    #[ignore = "private child of the contained Strata interruption test"]
    fn strata_interruption_child() {
        let task = std::env::var(waypoint_browser::rehearsal::CAPTURE_RECOVERY_ID_ENV).unwrap();
        assert!(checked_id(&task));
        let attempt: PathBuf = serde_json::from_reader(std::io::stdin().lock()).unwrap();
        crate::recorded_preview::tests::run_automatic_rehearsal(Some((&attempt, &task)));
    }

    #[test]
    #[cfg(windows)]
    #[ignore = "isolated fictional browser and GPU, interrupts only the owned child group"]
    fn strata_interruption_recovers_first_edit() {
        use processkit::{ProcessGroup, ProcessGroupOptions};
        use std::fs;
        assert_eq!(std::env::var("SJS_STRATA_REHEARSAL").as_deref(), Ok("1"));
        let target = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .canonicalize()
            .unwrap();
        assert!(std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .starts_with(&target));
        let control = crate::storage_settings::control_dir().unwrap();
        assert!(crate::pdf_setup::managed_python(&control)
            .unwrap()
            .canonicalize()
            .unwrap()
            .starts_with(&target));
        let nonce = tempfile::tempdir().unwrap();
        let identity = Sha256Digest::of(&nonce.path().to_string_lossy());
        let id = &identity.as_str()[..32];
        let (dir, ws, task) = fixture_with_id(id);
        assert!(ws
            .reserve_source_run(
                id,
                id,
                &task.job,
                SourceRunKind::Rehearsal,
                &task.request_sha256,
                2
            )
            .unwrap());
        assert!(ws.bind_source_run(id, &task.request_sha256).unwrap());
        let root = task.record.test_directory();
        let scratch = root.join(capture_recovery::SCRATCH);
        fs::create_dir(&scratch).unwrap();
        let checkpoint = root.join("answers/progress-entries-001.json");
        let ownership = root.join("model-session.json");
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let observed = runtime.block_on(async {
            let group = ProcessGroup::with_options(
                ProcessGroupOptions::default().max_memory(14 * 1024u64.pow(3)),
            )
            .unwrap();
            let mut child = capture_child::gated_command(&std::env::current_exe().unwrap())
                .args([
                    "--ignored",
                    "--exact",
                    "job_capture::tests::strata_interruption_child",
                    "--nocapture",
                ])
                .env("TEMP", &scratch)
                .env("TMP", &scratch)
                .env(waypoint_browser::rehearsal::CAPTURE_RECOVERY_ID_ENV, id)
                .spawn()
                .unwrap();
            let pid = child.id().unwrap();
            group.adopt(&child).unwrap();
            capture_child::verify_member(&group, pid).unwrap();
            capture_recovery::record_launch(root, &scratch, id, &task.request_sha256, pid).unwrap();
            capture_recovery::record_browser_admission(root).unwrap();
            capture_child::send(&mut child, &serde_json::to_vec(root).unwrap())
                .await
                .unwrap();
            let deadline = Instant::now() + Duration::from_secs(900);
            let mut system = sysinfo::System::new().unwrap();
            let observed = loop {
                if child.try_wait().unwrap().is_some() {
                    use tokio::io::AsyncReadExt;
                    let mut err = String::new();
                    child
                        .stderr
                        .take()
                        .unwrap()
                        .take(4096)
                        .read_to_string(&mut err)
                        .await
                        .unwrap();
                    break Err(format!("Child exited before checkpoint: {err}"));
                }
                system.refresh_memory();
                if system.available_memory() < 8 * 1024u64.pow(3) || Instant::now() >= deadline {
                    break Err("Host reserve or rehearsal deadline reached".to_owned());
                }
                if let Ok(bytes) = fs::read(&checkpoint) {
                    if let Ok(entry) = serde_json::from_slice::<Value>(&bytes) {
                        if entry["fields"][0]["native_verified"] == true
                            && entry["fields"][0]["status"] == "visually_matched"
                        {
                            break Ok(bytes);
                        }
                        break Err("First edit did not pass native and visual checks".to_owned());
                    }
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
            };
            capture_child::drain(&group, &mut child, true)
                .await
                .unwrap();
            observed
        });
        drop(runtime);
        drop(ws);
        let reopened = Workspace::open(dir.path()).unwrap();
        assert_eq!(reopened.interrupt_source_runs(3).unwrap(), 1);
        let run = reopened.source_run_needing_cleanup().unwrap().unwrap();
        reconcile_runtime(reopened.source_run_access().unwrap(), run).unwrap();
        let bytes = observed.unwrap();
        assert_eq!(fs::read(checkpoint).unwrap(), bytes);
        let owner: Value = serde_json::from_slice(&fs::read(ownership).unwrap()).unwrap();
        assert_eq!(owner["engine"], "Strata");
        assert_eq!(owner["session_state"], "starting");
        assert!(!scratch.exists() && !root.join("model-runtime").exists());
        assert!(reopened.source_run_needing_cleanup().unwrap().is_none());
        let status = status_from_disk(&reopened, StatusQuery::Task(id)).unwrap();
        assert_eq!(status["status"], "interrupted");
        assert_eq!(status["retained_preparation"]["status"], "saved");
        assert!(status["result"].is_null());
        let answers = crate::attempt_record::answer_history(&reopened, &task.job, id, 0).unwrap();
        assert_eq!(
            answers["preparation"]["items"][0]["matched_at_capture"],
            true
        );
        assert_eq!(reopened.interrupt_source_runs(4).unwrap(), 0);
    }

    #[test]
    fn interrupted_rehearsal_binds_only_the_retained_inventory() {
        let (_dir, ws, task) = fixture();
        let request = &task.request_sha256;
        assert!(ws
            .reserve_source_run(ID, ID, &task.job, SourceRunKind::Rehearsal, request, 2)
            .unwrap());
        assert!(ws.bind_source_run(ID, request).unwrap());
        let root = task.record.test_directory();
        let answer = root.join("answers/progress-entries-001.json");
        std::fs::write(&answer, b"fictional retained entry").unwrap();
        task.record
            .source_capture_result(&json!({"status":"complete","task_id":ID}))
            .unwrap();
        assert_eq!(ws.interrupt_source_runs(3).unwrap(), 1);
        let run = ws.source_run(ID).unwrap().unwrap();
        let receipt = crate::rehearsal_archive::recover(root, &run).unwrap();
        let status = || status_from_disk(&ws, StatusQuery::Task(ID)).unwrap();
        assert!(status()["retained_preparation"].is_null());
        assert_eq!(
            crate::rehearsal_archive::recover(root, &run).unwrap(),
            receipt
        );
        std::fs::write(&answer, b"changed").unwrap();
        assert!(crate::rehearsal_archive::recover(root, &run).is_err());
        std::fs::write(&answer, b"fictional retained entry").unwrap();
        assert!(!ws
            .confirm_source_run_cleanup(
                ID,
                &Sha256Digest::of("wrong request"),
                Some(Ok(receipt.clone())),
            )
            .unwrap());
        assert!(ws
            .confirm_source_run_cleanup(ID, request, Some(Ok(receipt)))
            .unwrap());
        assert!(ws.source_run_needing_cleanup().unwrap().is_none());
        let restored = status();
        assert_eq!(restored["status"], "interrupted");
        assert_eq!(restored["record_saved"], false);
        assert!(restored["result"].is_null());
        let reference = &restored["retained_preparation"];
        assert_eq!(reference["status"], "saved");
        let details = crate::attempt_record::source_page_details(&ws, &task.job, ID).unwrap();
        assert_eq!(details["details"]["status"], "interrupted");
        assert_eq!(&details["details"]["retained_preparation"], reference);
        let path = root.join(reference["name"].as_str().unwrap());
        let mut bytes = std::fs::read(&path).unwrap();
        bytes[0] ^= 1;
        std::fs::write(path, bytes).unwrap();
        let changed = status();
        assert_eq!(changed["status"], "interrupted");
        assert_eq!(changed["retained_preparation"]["status"], "unavailable");
    }

    #[test]
    fn a_drained_rehearsal_without_worker_output_preserves_only_retained_files() {
        for (state, reason) in [
            (
                SourceRunState::Failed,
                "Fictional worker stopped after writing answers",
            ),
            (SourceRunState::Cancelled, CANCELLED),
        ] {
            let (folder, ws, mut task) = fixture();
            task.kind = SourceRunKind::Rehearsal;
            // The snapshot used to stage the request is no longer available.
            // Recovery may still document the raw files left by the worker.
            task.candidate_snapshot_sha256 = Some(waypoint_domain::sha256_hex(b"missing input"));
            let request = task.request_sha256.clone();
            assert!(ws
                .reserve_source_run(ID, ID, &task.job, SourceRunKind::Rehearsal, &request, 2)
                .unwrap());
            assert!(ws.bind_source_run(ID, &request).unwrap());
            if state == SourceRunState::Cancelled {
                assert!(ws.stop_source_run(ID).unwrap());
            }
            let root = task.record.test_directory().to_path_buf();
            let answer = "answers/progress-entries-001.json";
            let answer_bytes = br#"{"scope":"fictional_partial_entries"}"#;
            std::fs::write(root.join(answer), answer_bytes).unwrap();
            std::fs::write(root.join("worker-result.json"), br#"{"status":"complete"}"#).unwrap();
            let (value, receipt) = finalize(
                &ws,
                &mut task,
                Err(reason.into()),
                false,
                true,
                Some(&request),
            );
            assert_eq!(value["status"], state.name());
            assert_eq!(value["error"], reason);
            assert!(value["result"].is_null());
            let reference = &value["retained_preparation"];
            assert_eq!(reference["status"], "saved");
            let inventory = root.join(reference["name"].as_str().unwrap());
            let bytes = std::fs::read(&inventory).unwrap();
            assert_eq!(reference["sha256"], waypoint_domain::sha256_hex(&bytes));
            let manifest: Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(manifest["job_id"], task.job.as_str());
            assert_eq!(manifest["attempt_id"], ID);
            assert_eq!(manifest["request_sha256"], request.as_str());
            assert_eq!(manifest["run_status"], state.name());
            assert_eq!(manifest["final_review_recorded"], false);
            assert_eq!(
                manifest["files"][answer]["sha256"],
                waypoint_domain::sha256_hex(answer_bytes)
            );
            assert!(manifest["files"].get("worker-result.json").is_none());
            assert!(ws
                .finish_source_run(
                    ID,
                    Some(&request),
                    &SourceRunOutcome {
                        state,
                        receipt,
                        error: Some(reason.into()),
                        runtime_drained: true,
                    },
                    3
                )
                .unwrap());
            let job = task.job.clone();
            drop(task);
            drop(ws);
            let reopened = Workspace::open(folder.path()).unwrap();
            let status = || status_from_disk(&reopened, StatusQuery::Task(ID)).unwrap();
            assert_eq!(status()["retained_preparation"], *reference);
            let details = crate::attempt_record::source_page_details(&reopened, &job, ID).unwrap();
            assert_eq!(details["details"]["retained_preparation"], *reference);
            assert!(details["details"]["preview"].is_null());

            let mut changed = bytes;
            changed[0] ^= 1;
            std::fs::write(inventory, changed).unwrap();
            let after_change = status();
            assert_eq!(after_change["status"], state.name());
            assert_eq!(after_change["error"], reason);
            assert_eq!(
                after_change["retained_preparation"]["status"],
                "unavailable"
            );
            let details = crate::attempt_record::source_page_details(&reopened, &job, ID).unwrap();
            assert_eq!(details["details"]["error"], reason);
            assert_eq!(
                details["details"]["retained_preparation"]["status"],
                "unavailable"
            );
        }
    }

    #[test]
    fn retaining_files_requires_a_bound_drained_run_and_preserves_a_publication_error() {
        for (drained, bound) in [(false, true), (true, false), (true, true)] {
            let (_folder, ws, mut task) = fixture();
            task.kind = SourceRunKind::Rehearsal;
            let root = task.record.test_directory();
            let output = root.join("stopped-preparation-manifest.json");
            if drained && bound {
                // A directory at the fixed destination cannot be replaced.
                std::fs::create_dir(&output).unwrap();
            }
            let request = task.request_sha256.clone();
            let (value, receipt) = finalize(
                &ws,
                &mut task,
                Err("Fictional original failure".into()),
                false,
                drained,
                bound.then_some(&request),
            );
            assert_eq!(value["status"], "failed");
            assert_eq!(value["error"], "Fictional original failure");
            assert!(receipt.is_some());
            if drained && bound {
                assert_eq!(value["retained_preparation"]["status"], "unavailable");
                assert!(output.is_dir());
            } else {
                assert!(value["retained_preparation"].is_null());
                assert!(!output.exists());
            }
        }
    }

    #[test]
    fn pending_reports_recovery_until_the_worker_is_collected() {
        let (_dir, ws, task) = fixture();
        reserve_fixture(&ws, &task);
        assert_eq!(ws.interrupt_source_runs(3).unwrap(), 1);
        assert!(ws
            .confirm_source_run_cleanup(ID, &task.request_sha256, None)
            .unwrap());
        let worker = std::thread::spawn(|| Ok(()));
        let deadline = Instant::now() + Duration::from_secs(3);
        while !worker.is_finished() {
            assert!(Instant::now() < deadline, "test worker did not exit");
            std::thread::sleep(Duration::from_millis(1));
        }
        {
            let mut active = TASK.lock().unwrap();
            assert!(active.is_none());
            *active = Some(Work::Recovering(Recovery {
                workspace: ws.db_path.clone().unwrap(),
                worker,
            }));
        }
        let pending = status_from_disk(
            &ws,
            StatusQuery::Pending {
                include_last: false,
            },
        );
        collect_background(&ws).unwrap();
        let pending = pending.unwrap();
        assert_eq!(pending["cleanup"]["status"], "recovering");
        assert!(!pending["active"].as_bool().unwrap());
        assert!(pending.get("last").is_none());
        assert!(
            status_from_disk(&ws, StatusQuery::Pending { include_last: true })
                .unwrap()
                .get("cleanup")
                .is_none()
        );
    }

    #[test]
    fn committed_report_and_archive_must_match_for_status_and_attempt_reads() {
        let (_dir, ws, mut task) = fixture();
        reserve_fixture(&ws, &task);
        let binding = task.request_sha256.clone();
        let (_, receipt) = finalize(&ws, &mut task, Ok(completed()), false, true, Some(&binding));
        let outcome = SourceRunOutcome {
            state: SourceRunState::Complete,
            receipt,
            error: None,
            runtime_drained: true,
        };
        assert!(!ws
            .finish_source_run(
                ID,
                Some(&Sha256Digest::of("different generation")),
                &outcome,
                3
            )
            .unwrap());
        assert!(ws
            .finish_source_run(ID, Some(&task.request_sha256), &outcome, 4)
            .unwrap());
        assert!(!ws.stop_source_run(ID).unwrap());
        assert_eq!(
            status_from_disk(&ws, StatusQuery::Task(ID)).unwrap()["status"],
            "complete"
        );
        assert!(crate::attempt_record::source_page_report(&ws, &task.job, ID).is_ok());
        std::fs::write(task.root.join("archive/replay.json"), b"changed").unwrap();
        assert_eq!(
            status_from_disk(&ws, StatusQuery::Task(ID)).unwrap()["status"],
            "evidence_unavailable"
        );
        assert_eq!(
            status_from_disk(&ws, StatusQuery::Pending { include_last: true }).unwrap()["last"]
                ["status"],
            "evidence_unavailable"
        );
        assert!(crate::attempt_record::source_page_report(&ws, &task.job, ID).is_err());
    }

    #[test]
    fn latest_finished_status_stays_with_its_job_across_other_runs_and_reopen() {
        let (dir, mut ws, mut task) = fixture();
        reserve_fixture(&ws, &task);
        let binding = task.request_sha256.clone();
        let (_, receipt) = finalize(&ws, &mut task, Ok(completed()), false, true, Some(&binding));
        assert!(ws
            .finish_source_run(
                ID,
                Some(&binding),
                &SourceRunOutcome {
                    state: SourceRunState::Complete,
                    receipt,
                    error: None,
                    runtime_drained: true,
                },
                4,
            )
            .unwrap());
        let added = crate::manual_job::add(
            &mut ws,
            &json!({"url":"https://example.org/other","title":"Another fictional role","employer":"Fictional employer","description":"Another fictional source for capture."}),
            5,
        )
        .unwrap();
        let other = JobIdentityId::new(added["id"].as_str().unwrap()).unwrap();
        let other_task = "1123456789abcdef0123456789abcdef";
        assert!(ws
            .reserve_source_run(
                other_task,
                other_task,
                &other,
                SourceRunKind::Copy,
                &binding,
                6
            )
            .unwrap());
        let lookup = |workspace: &Workspace, job: &JobIdentityId| {
            let body = json!({"job_id":job.as_str()});
            let query = StatusQuery::parse("/api/job-source/status", &body).unwrap();
            status_from_disk(workspace, query).unwrap()
        };
        assert_eq!(lookup(&ws, &task.job)["task_id"], ID);
        assert!(lookup(&ws, &other).is_null());
        assert!(!ws
            .reserve_source_run(
                "extra",
                "extra",
                &task.job,
                SourceRunKind::Copy,
                &binding,
                7
            )
            .unwrap());
        assert!(ws
            .finish_source_run(
                other_task,
                None,
                &failed("Fictional failure".into(), true),
                8
            )
            .unwrap());
        drop(ws);

        let reopened = Workspace::open(dir.path()).unwrap();
        assert_eq!(lookup(&reopened, &other)["status"], "failed");
        let restored = lookup(&reopened, &task.job);
        assert_eq!(restored["task_id"], ID);
        assert_eq!(restored["status"], "complete");
        assert_eq!(restored["current_source"], true);
        std::fs::write(task.root.join("archive/replay.json"), b"changed").unwrap();
        assert_eq!(
            lookup(&reopened, &task.job)["status"],
            "evidence_unavailable"
        );
    }

    #[test]
    fn preparation_uses_latest_completed_copy_and_retains_its_exact_proof() {
        let (dir, ws, mut copy) = fixture();
        reserve_fixture(&ws, &copy);
        let request = copy.request_sha256.clone();
        let (_, receipt) = finalize(&ws, &mut copy, Ok(completed()), false, true, Some(&request));
        let summary_sha = receipt.as_ref().unwrap().sha256.clone();
        assert!(ws
            .finish_source_run(
                ID,
                Some(&request),
                &SourceRunOutcome {
                    state: SourceRunState::Complete,
                    receipt,
                    error: None,
                    runtime_drained: true,
                },
                3,
            )
            .unwrap());
        ws.add_document("resume", "Fixture resume.pdf", b"%PDF-fictional", 4)
            .unwrap();
        let prep_id = "a123456789abcdef0123456789abcdef";
        let command = StartCommand::parse(
            json!({
                "id":copy.job.as_str(),"attempt_id":ID,"operation_key":prep_id,
                "rehearse":true,"selected_documents":[{"document_id":"resume","role":"cv"}]
            }),
            true,
        )
        .unwrap();
        assert!(ws
            .reserve_source_run(
                prep_id,
                prep_id,
                &copy.job,
                SourceRunKind::Rehearsal,
                &command.digest().unwrap(),
                5,
            )
            .unwrap());
        let (mut prepared, _, _) = prepare_capture(
            &ws,
            &command,
            prep_id,
            ws.db_path.clone().unwrap(),
            &RunControl::new(),
        )
        .unwrap();
        let binding = prepared.candidate_snapshot_sha256.as_deref().unwrap();
        let inputs = crate::rehearsal_candidate::verify_staged_inputs(
            &prepared.record.test_directory().join("screenshots"),
            copy.job.as_str(),
            binding,
            None,
        )
        .unwrap();
        let request = prepared.request_sha256.clone();
        assert!(ws.bind_source_run(prep_id, &request).unwrap());
        let result = json!({"preview":{"rehearsal":{"candidate_source":inputs}}});
        let (published, receipt) =
            finalize(&ws, &mut prepared, Ok(result), false, true, Some(&request));
        assert_eq!(published["status"], "complete");
        assert!(ws
            .finish_source_run(
                prep_id,
                Some(&request),
                &SourceRunOutcome {
                    state: SourceRunState::Complete,
                    receipt,
                    error: None,
                    runtime_drained: true,
                },
                6,
            )
            .unwrap());
        drop(ws);
        let ws = Workspace::open(dir.path()).unwrap();
        let lookup = |completed_copy| {
            let body = json!({"job_id":copy.job.as_str(),"completed_copy":completed_copy});
            let query = StatusQuery::parse("/api/job-source/status", &body).unwrap();
            status_from_disk(&ws, query).unwrap()
        };
        let reopened = lookup(false);
        assert_eq!(reopened["attempt_id"], prep_id);
        let preview = &reopened["result"]["preview"];
        assert_eq!(preview["source_page"]["attempt_id"], ID);
        assert_eq!(
            preview["source_page"]["summary_sha256"],
            summary_sha.as_str()
        );
        assert_eq!(
            preview["source_page"]["inventory_sha256"],
            completed()["archive_inventory_sha256"]
        );
        assert_eq!(preview["verified_candidate_inputs"], inputs);
        let reusable = lookup(true);
        assert_eq!(reusable["attempt_id"], ID);
        assert_eq!(reusable["current_source"], true);
        std::fs::write(copy.root.join("inventory.json"), b"changed").unwrap();
        assert_eq!(lookup(true)["status"], "evidence_unavailable");
    }

    #[test]
    fn rehearsal_reopen_verifies_linked_pdf_review_and_current_context() {
        let (dir, ws, mut task) = fixture();
        task.kind = SourceRunKind::Rehearsal;
        let review_id = "a123456789abcdef0123456789abcdef";
        let pdf = b"%PDF-fictional review specimen";
        let pdf_digest = waypoint_domain::sha256_hex(pdf);
        ws.add_document("cv", "Fictional CV.pdf", pdf, 2).unwrap();
        let mut review = crate::attempt_record::AttemptRecord::start(&ws, &task.job, review_id, 2)
            .unwrap()
            .unwrap();
        let material = review.material("Fictional CV.pdf", pdf).unwrap();
        let context = crate::document_context::document_visual_digest(&ws, &task.job).unwrap();
        review
            .document_visual_report(&json!({
                "status":"complete","material":material,"document_sha256":pdf_digest,
                "context_sha256":context.as_str(),"report":{
                    "complete":true,"document_sha256":pdf_digest,"pages":1,"pages_inspected":1,
                    "findings":[{"page":1,"issues":["Fictional check finding."]}]
                }
            }))
            .unwrap();
        let snapshots = task.record.test_directory().join("screenshots");
        let selected =
            serde_json::from_value::<Vec<crate::rehearsal_candidate::DocumentSelection>>(
                json!([{"document_id":"cv","role":"cv","visual_attempt":review_id}]),
            )
            .unwrap();
        let binding = crate::rehearsal_candidate::stage_selected(
            &ws,
            &snapshots,
            task.job.as_str(),
            None,
            &selected,
        )
        .unwrap();
        task.candidate_snapshot_sha256 = Some(binding.clone());
        let candidate = crate::rehearsal_candidate::verify_staged_inputs(
            &snapshots,
            task.job.as_str(),
            &binding,
            None,
        )
        .unwrap();
        assert_eq!(candidate["documents"][0]["sha256"], pdf_digest);
        assert_eq!(
            candidate["documents"][0]["selection"]["visual_attempt"],
            review_id
        );
        assert_eq!(
            candidate["documents"][0]["visual_review"]["needs_followup"],
            true
        );
        assert!(crate::rehearsal_candidate::verify_staged_inputs(
            &snapshots,
            task.job.as_str(),
            &binding,
            Some(&json!({"documents":[]})),
        )
        .is_err());
        let request = task.request_sha256.clone();
        assert!(ws
            .reserve_source_run(ID, ID, &task.job, SourceRunKind::Rehearsal, &request, 3)
            .unwrap());
        assert!(ws.bind_source_run(ID, &request).unwrap());
        let image = b"\x89PNG\r\n\x1a\nfictional capture";
        let image_digest = waypoint_domain::sha256_hex(image);
        let root = task.record.test_directory();
        let checkpoint = "answers/progress-entries-001.json";
        let answer = br#"{"schema":2,"scope":"partial_entry_checkpoint","final_review":false}"#;
        std::fs::write(root.join(checkpoint), answer).unwrap();
        let answer_digest = waypoint_domain::sha256_hex(answer);
        std::fs::write(snapshots.join("0001.png"), b"changed image").unwrap();
        let detail = b"\x89PNG\r\n\x1a\nfictional detail";
        let detail_digest = waypoint_domain::sha256_hex(detail);
        let detail_path = snapshots.join("0002.png");
        std::fs::write(&detail_path, detail).unwrap();
        let images = json!({"0001.png":image_digest,"0002.png":detail_digest});
        assert!(
            crate::rehearsal_archive::publish(root, &json!({}), &binding, &images)
                .unwrap_err()
                .contains("differs from its recorded fingerprint")
        );
        std::fs::write(snapshots.join("0001.png"), image).unwrap();
        let final_view = json!({"kind":"page","review_observation":true,"final_review":true,
            "final_summary":{"detail_reads":[{"key":{"sections":["Contact"],"label":"Email"},
                "images":[{"part":"answer","image":"0002.png","sha256":detail_digest}]}]},
            "image":"0001.png","sha256":image_digest});
        let result = json!({"preview":{
            "final_review_detail_issue":42,
            "retained_screenshot_digests":images,
            "views":[final_view],
            "rehearsal":{"candidate_source":candidate,"progress_checkpoints":[{"file":checkpoint,"sha256":answer_digest}]}
        }});
        let (published, receipt) =
            finalize(&ws, &mut task, Ok(result), false, true, Some(&request));
        assert_eq!(published["candidate_snapshot_sha256"], binding);
        let archive = &published["result"]["preview"]["preparation_archive"];
        assert_eq!(archive["status"], "saved");
        let manifest_bytes = std::fs::read(
            task.record
                .test_directory()
                .join("preparation-manifest.json"),
        )
        .unwrap();
        assert_eq!(
            archive["sha256"],
            waypoint_domain::sha256_hex(&manifest_bytes)
        );
        let manifest: Value = serde_json::from_slice(&manifest_bytes).unwrap();
        assert_eq!(manifest["attempt_id"], ID);
        assert_eq!(manifest["request_sha256"], request.as_str());
        assert_eq!(
            manifest["files"]["materials/rehearsal-documents/resume.pdf"]["sha256"],
            pdf_digest
        );
        assert_eq!(
            manifest["files"]["screenshots/0001.png"]["sha256"],
            image_digest
        );
        assert_eq!(manifest["files"][checkpoint]["sha256"], answer_digest);
        assert!(manifest["files"]["original-job.json"]["sha256"].is_string());
        assert!(ws
            .finish_source_run(
                ID,
                Some(&request),
                &SourceRunOutcome {
                    state: SourceRunState::Complete,
                    receipt,
                    error: None,
                    runtime_drained: true,
                },
                4,
            )
            .unwrap());
        let job = task.job.clone();
        let attempt = task.record.test_directory().to_owned();
        drop(ws);

        let ws = Workspace::open(dir.path()).unwrap();
        let lookup = || {
            status_from_disk(
                &ws,
                StatusQuery::LatestForJob {
                    job: job.clone(),
                    completed_copy: false,
                },
            )
            .unwrap()
        };
        let restored = lookup();
        let preview = &restored["result"]["preview"];
        assert_eq!(preview["verified_candidate_inputs"], candidate);
        assert_eq!(preview["linked_visual_context_current"], true);
        assert_eq!(preview["final_review_image_verified"], true);
        assert!(preview.get("final_review_detail_issue").is_none());
        std::fs::write(&detail_path, image).unwrap();
        let changed = lookup();
        let projection = &changed["result"]["preview"];
        assert_eq!(projection["final_review_image_verified"], false);
        assert_eq!(projection["final_review_detail_issue"], 0);
        assert_eq!(projection["views"][0], final_view);
        std::fs::remove_file(&detail_path).unwrap();
        let history = crate::attempt_record::source_page_details(&ws, &job, ID).unwrap();
        assert_eq!(
            history["details"]["preview"]["final_review_detail_issue"],
            0
        );
        assert_eq!(
            history["details"]["preview"]["final_review_image_verified"],
            false
        );
        std::fs::write(&detail_path, detail).unwrap();
        let restored = lookup();
        assert_eq!(
            restored["result"]["preview"]["final_review_image_verified"],
            true
        );
        assert!(restored["result"]["preview"]
            .get("final_review_detail_issue")
            .is_none());
        let final_image = snapshots.join("0001.png");
        std::fs::remove_file(&final_image).unwrap();
        let incomplete = lookup();
        assert_eq!(incomplete["status"], "complete");
        assert_eq!(
            incomplete["result"]["preview"]["final_review_image_verified"],
            false
        );
        assert_eq!(incomplete["result"]["preview"]["views"][0], final_view);
        let history = crate::attempt_record::source_page_details(&ws, &job, ID).unwrap();
        assert_eq!(
            history["details"]["preview"]["final_review_image_verified"],
            false
        );
        let mut changed_image = image.to_vec();
        *changed_image.last_mut().unwrap() ^= 1;
        std::fs::write(&final_image, changed_image).unwrap();
        assert_eq!(
            lookup()["result"]["preview"]["final_review_image_verified"],
            false
        );
        std::fs::write(&final_image, image).unwrap();
        assert_eq!(
            lookup()["result"]["preview"]["final_review_image_verified"],
            true
        );
        let manifest_path = attempt.join("preparation-manifest.json");
        let mut changed = manifest_bytes.clone();
        changed[0] ^= 1;
        std::fs::write(&manifest_path, changed).unwrap();
        assert_eq!(lookup()["status"], "evidence_unavailable");
        std::fs::write(manifest_path, manifest_bytes).unwrap();
        ws.save_candidate_profile(r#"{"email":"changed@example.invalid"}"#)
            .unwrap();
        let restored = lookup();
        assert_eq!(
            restored["result"]["preview"]["linked_visual_context_current"],
            false
        );
        assert_eq!(
            restored["result"]["preview"]["verified_candidate_inputs"],
            candidate
        );
        let archived_review = snapshots.join("candidate-resume.pdf.review.json");
        let original_review = std::fs::read(&archived_review).unwrap();
        std::fs::write(&archived_review, b"changed").unwrap();
        assert_eq!(lookup()["status"], "evidence_unavailable");
        std::fs::write(archived_review, original_review).unwrap();
        let archived_pdf = attempt.join("materials/rehearsal-documents/resume.pdf");
        std::fs::write(archived_pdf, b"%PDF-changed").unwrap();
        assert_eq!(lookup()["status"], "evidence_unavailable");
    }

    #[test]
    fn stopped_run_saves_on_its_own_connection_after_a_held_writer() {
        let (_dir, ws, task) = fixture();
        reserve_fixture(&ws, &task);
        let access = ws.source_run_access().unwrap();
        let control = RunControl::new();
        control.cancel.store(true, Ordering::Release);
        control.publish().unwrap();
        std::thread::scope(|scope| {
            let blocker = rusqlite::Connection::open(ws.db_path.as_ref().unwrap()).unwrap();
            blocker.execute_batch("BEGIN IMMEDIATE").unwrap();
            let worker = scope.spawn(|| {
                let attached = access.open().unwrap();
                save_outcome(
                    &attached,
                    ID,
                    Some(&task.request_sha256),
                    &SourceRunOutcome {
                        state: SourceRunState::Cancelled,
                        receipt: None,
                        error: Some(CANCELLED.into()),
                        runtime_drained: true,
                    },
                    &control,
                )
            });
            let deadline = Instant::now() + Duration::from_secs(5);
            while !control.progress().unwrap().waiting_for_storage {
                assert!(!worker.is_finished() && Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(10));
            }
            let before = ws.source_run(ID).unwrap().unwrap();
            assert_eq!(before.state, SourceRunState::Running);
            assert!(before.cleanup_pending);
            blocker.execute_batch("ROLLBACK").unwrap();
            worker.join().unwrap().unwrap();
        });
        let terminal = ws.source_run(ID).unwrap().unwrap();
        assert_eq!(terminal.state, SourceRunState::Cancelled);
        assert!(!terminal.cleanup_pending);
    }
}
