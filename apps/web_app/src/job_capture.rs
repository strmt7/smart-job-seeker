//! Background public-page copies. No candidate-entry driver or delivery path.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    time::{Duration, Instant},
};
use waypoint_domain::JobIdentityId;
use waypoint_workspace::Workspace;

pub const WORKER_FLAG: &str = "--job-source-worker";
const CANCELLED: &str = "Page capture was cancelled; partial files were retained";
#[cfg(windows)]
const CAPTURE_SETUP_SECONDS: u64 = 1500;
// A single selected report is decoded in memory. Browser images and response
// bodies live in separate files. Keep the pipe for the receipt and errors.
pub(crate) const CAPTURE_RESULT_BYTES: usize = 8 * 1024 * 1024;
pub(crate) const SOURCE_SUMMARY_BYTES: usize = CAPTURE_RESULT_BYTES + 16 * 1024;
#[cfg(any(windows, test))]
const WORKER_RESULT: &str = "worker-result.json";

#[cfg(any(windows, test))]
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkerReceipt {
    schema: u8,
    task_id: String,
    bytes: usize,
    sha256: String,
}

#[cfg(any(windows, test))]
fn save_worker_result(
    destination: &Path,
    task_id: &str,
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
        schema: 1,
        task_id: task_id.to_owned(),
        bytes: bytes.len(),
        sha256: waypoint_domain::sha256_hex(&bytes),
    })
}

#[cfg(any(windows, test))]
fn load_worker_result(
    destination: &Path,
    task_id: &str,
    receipt: WorkerReceipt,
) -> Result<Value, String> {
    if receipt.schema != 1
        || !checked_id(task_id)
        || receipt.task_id != task_id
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    replay: Option<crate::recorded_preview::Source>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    model_choice: Option<crate::private_inference::Selection>,
}
struct Task {
    id: String,
    job: JobIdentityId,
    workspace: PathBuf,
    source_url: String,
    replay: bool,
    record: crate::attempt_record::AttemptRecord,
    root: PathBuf,
    cancel: Arc<AtomicBool>,
    rx: mpsc::Receiver<Result<Value, String>>,
    result: Option<Result<Value, String>>,
    candidate_revision: Option<String>,
    facts_revision: Option<String>,
    invalidated: Option<&'static str>,
}
static TASK: Mutex<Option<Task>> = Mutex::new(None);
static COMPLETED: Mutex<Option<(String, PathBuf, Value, Instant)>> = Mutex::new(None);

fn checked_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}
pub fn busy() -> bool {
    TASK.lock().map(|t| t.is_some()).unwrap_or(true)
}

/// Prefer the current application link for a new copy. An existing copy can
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
pub fn start(ws: &Workspace, job: &JobIdentityId, id: String) -> Result<(), String> {
    start_task(
        ws,
        job,
        id,
        None,
        crate::rehearsal_candidate::InputSelection::default(),
        &[],
    )
}
pub fn start_preview(
    ws: &Workspace,
    job: &JobIdentityId,
    id: String,
    attempt: &str,
    rehearse: bool,
) -> Result<(), String> {
    start_preview_with_research(ws, job, id, attempt, rehearse, false)
}

pub fn start_preview_with_research(
    ws: &Workspace,
    job: &JobIdentityId,
    id: String,
    attempt: &str,
    rehearse: bool,
    public_research: bool,
) -> Result<(), String> {
    start_preview_options(ws, job, id, attempt, rehearse, public_research, false)
}
pub fn start_preview_options(
    ws: &Workspace,
    job: &JobIdentityId,
    id: String,
    attempt: &str,
    rehearse: bool,
    public_research: bool,
    use_saved_contacts: bool,
) -> Result<(), String> {
    start_selected_preview(
        ws,
        job,
        id,
        attempt,
        PreviewOptions {
            rehearse,
            public_research,
            use_saved_contacts,
            use_saved_history: false,
            use_reviewed_facts: false,
            documents: Vec::new(),
        },
    )
}
pub(crate) struct PreviewOptions {
    pub(crate) rehearse: bool,
    pub(crate) public_research: bool,
    pub(crate) use_saved_contacts: bool,
    pub(crate) use_saved_history: bool,
    pub(crate) use_reviewed_facts: bool,
    pub(crate) documents: Vec<crate::rehearsal_candidate::DocumentSelection>,
}
pub(crate) fn start_selected_preview(
    ws: &Workspace,
    job: &JobIdentityId,
    id: String,
    attempt: &str,
    options: PreviewOptions,
) -> Result<(), String> {
    let PreviewOptions {
        rehearse,
        public_research,
        use_saved_contacts,
        use_saved_history,
        use_reviewed_facts,
        documents,
    } = options;
    crate::rehearsal_candidate::validate_selections(&documents)?;
    if (public_research
        || use_saved_contacts
        || use_saved_history
        || use_reviewed_facts
        || !documents.is_empty())
        && !rehearse
    {
        return Err(
            "Research, saved contacts and selected PDFs are offline autofill rehearsal options"
                .into(),
        );
    }
    let directory = crate::attempt_record::attempt_directory(ws, job, attempt)?;
    start_task(
        ws,
        job,
        id,
        Some(crate::recorded_preview::Source {
            directory,
            attempt_id: attempt.to_owned(),
            job_id: job.as_str().to_owned(),
            rehearse,
            public_research,
            candidate_snapshot_sha256: None,
        }),
        crate::rehearsal_candidate::InputSelection {
            contacts: use_saved_contacts,
            history: use_saved_history,
            facts: use_reviewed_facts,
        },
        &documents,
    )
}
fn start_task(
    ws: &Workspace,
    job: &JobIdentityId,
    id: String,
    mut replay: Option<crate::recorded_preview::Source>,
    inputs: crate::rehearsal_candidate::InputSelection,
    documents: &[crate::rehearsal_candidate::DocumentSelection],
) -> Result<(), String> {
    let crate::rehearsal_candidate::InputSelection {
        contacts: use_saved_contacts,
        history: use_saved_history,
        facts: use_reviewed_facts,
    } = inputs;
    if !checked_id(&id) {
        return Err("Invalid page-copy identity".into());
    }
    let mut active = TASK.lock().map_err(|_| "Page capture unavailable")?;
    if active.is_some() {
        return Err("Another page copy is running".into());
    }
    let workspace = ws
        .db_path
        .clone()
        .ok_or("Page copies require a saved workspace")?;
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
        Some(crate::private_inference::Selection {
            choice: crate::model_preferences::read(ws)?.1,
            cache_root: cache_root.clone(),
        })
    } else {
        None
    };
    let model_lease = replay
        .as_ref()
        .filter(|source| source.rehearse)
        .map(|_| crate::doc_suggest::lease())
        .transpose()?;
    let preview = replay.is_some();
    let include_materials = !replay.as_ref().is_some_and(|source| source.rehearse);
    let mut record = crate::attempt_record::AttemptRecord::start_with_materials(
        ws,
        job,
        &id,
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
        source.candidate_snapshot_sha256 = Some(if use_saved_history || use_reviewed_facts {
            crate::rehearsal_candidate::stage_inputs(
                ws,
                &snapshots,
                job.as_str(),
                raw,
                inputs,
                documents,
            )?
        } else if documents.is_empty() {
            crate::rehearsal_candidate::stage(
                &snapshots,
                raw.ok_or("Saved contacts were not selected")?,
            )?
        } else {
            crate::rehearsal_candidate::stage_selected(
                ws,
                &snapshots,
                job.as_str(),
                raw,
                documents,
            )?
        });
    }
    let scope = match &replay {
        Some(source) if source.rehearse => "recorded_autofill_rehearsal",
        Some(_) => "recorded_page_preview",
        None => "anonymous_public_page_copy",
    };
    record.event(
        json!({"type":"source_capture_started","time":crate::now(),"task_id":id,"scope":scope}),
    )?;
    let model_namespace = model_choice.is_some();
    let model_attempt = root
        .parent()
        .ok_or("Model record folder is unavailable")?
        .to_owned();
    if model_namespace {
        crate::private_inference::create_namespace(&model_attempt, &id)?;
    }
    let model_task = id.clone();
    let cleanup_attempt = model_attempt.clone();
    let cleanup_task = model_task.clone();
    let request = Request {
        task_id: id.clone(),
        url: url.clone(),
        source,
        destination: root.clone(),
        replay,
        model_choice,
    };
    let cancel = Arc::new(AtomicBool::new(false));
    let child_cancel = cancel.clone();
    let (tx, rx) = mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("job-page-copy".into())
        .spawn(move || {
            let _model_lease = model_lease;
            let drained = AtomicBool::new(false);
            let mut result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                run_request(request, child_cancel, &drained)
            }))
            .unwrap_or_else(|_| Err("Page capture stopped unexpectedly".into()));
            if model_namespace {
                let cleanup = if drained.load(Ordering::Acquire) {
                    crate::private_inference::cleanup_namespace(&model_attempt, &model_task)
                } else {
                    Err("Model worker teardown is unverified; private files were retained".into())
                };
                if let Err(error) = cleanup {
                    result = Err(match result {
                        Ok(_) => error,
                        Err(original) => format!("{original}; {error}"),
                    });
                }
            }
            let _ = tx.send(result);
        });
    let spawned = match spawned {
        Ok(worker) => worker,
        Err(_) => {
            if model_namespace {
                crate::private_inference::cleanup_namespace(&cleanup_attempt, &cleanup_task)?;
            }
            return Err("Cannot start page capture".into());
        }
    };
    drop(spawned);
    *active = Some(Task {
        id,
        job: job.clone(),
        workspace,
        source_url: url,
        replay: preview,
        record,
        root,
        cancel,
        rx,
        result: None,
        candidate_revision,
        facts_revision,
        invalidated: None,
    });
    Ok(())
}
/// Revoke a running saved-candidate input after a correction. The owned worker
/// remains tracked until native teardown is observed; no retry is scheduled.
pub(crate) fn invalidate_candidate_profile(ws: &Workspace) -> Result<(), String> {
    let mut active = TASK.lock().map_err(|_| "Page capture unavailable")?;
    if let Some(task) = active.as_mut() {
        invalidate_task_profile(ws, task);
    }

    Ok(())
}
fn invalidate_task_profile(ws: &Workspace, task: &mut Task) {
    if ws.db_path.as_ref() == Some(&task.workspace) {
        if let Some(expected) = &task.facts_revision {
            let current = ws.active_facts_digest().ok();
            if current.as_ref() != Some(expected) {
                task.invalidated = Some(if current.is_some() {
                    "candidate_facts_changed"
                } else {
                    "candidate_facts_unavailable"
                });
                task.cancel.store(true, Ordering::Release);
                return;
            }
        }
    }
    if ws.db_path.as_ref() != Some(&task.workspace) || task.candidate_revision.is_none() {
        return;
    }
    let current = ws
        .candidate_profile()
        .ok()
        .flatten()
        .map(|raw| waypoint_domain::sha256_hex(raw.as_bytes()));
    if current.as_ref() != task.candidate_revision.as_ref() {
        task.invalidated = Some(if current.is_some() {
            "candidate_profile_changed"
        } else {
            "candidate_profile_unavailable"
        });
        task.cancel.store(true, Ordering::Release);
    }
}
pub fn pending(ws: &Workspace) -> Result<Value, String> {
    let active = TASK.lock().map_err(|_| "Page capture unavailable")?;
    if let Some(task) = active
        .as_ref()
        .filter(|t| ws.db_path.as_ref() == Some(&t.workspace))
    {
        return Ok(
            json!({"active":true,"task_id":task.id,"job_id":task.job.as_str(),"preview":task.replay}),
        );
    }
    let completed = COMPLETED.lock().map_err(|_| "Page capture unavailable")?;
    if let Some((_, path, value, at)) = completed.as_ref().filter(|(_, path, _, at)| {
        ws.db_path.as_ref() == Some(path) && at.elapsed() < Duration::from_secs(600)
    }) {
        let _ = (path, at);
        return Ok(json!({"active":false,"last":with_current_source(ws,value.clone())}));
    }
    Ok(json!({"active":false}))
}
pub fn cancel(ws: &Workspace, id: &str) -> Result<Value, String> {
    let active = TASK.lock().map_err(|_| "Page capture unavailable")?;
    let task = active
        .as_ref()
        .filter(|t| t.id == id && ws.db_path.as_ref() == Some(&t.workspace))
        .ok_or("Page copy not found")?;
    task.cancel.store(true, Ordering::Release);
    Ok(json!({"ok":true}))
}
fn progress(root: &Path, id: &str) -> Value {
    use std::io::Read;
    for phase in [
        "saved",
        "rehearsal",
        "preview",
        "resources",
        "reading",
        "tools",
    ] {
        if let Ok(file) = std::fs::File::open(root.join(format!("phase-{phase}.json"))) {
            let mut bytes = Vec::new();
            if file.take(4097).read_to_end(&mut bytes).is_ok() && bytes.len() <= 4096 {
                if let Ok(value) = serde_json::from_slice::<Value>(&bytes) {
                    if value["task_id"] == id && value["phase"] == phase {
                        return json!(phase);
                    }
                }
            }
        }
    }
    json!("starting")
}
pub fn poll(ws: &Workspace, id: &str) -> Result<Value, String> {
    invalidate_candidate_profile(ws)?;
    let mut active = TASK.lock().map_err(|_| "Page capture unavailable")?;
    let Some(task) = active
        .as_mut()
        .filter(|t| t.id == id && ws.db_path.as_ref() == Some(&t.workspace))
    else {
        let completed = COMPLETED.lock().map_err(|_| "Page capture unavailable")?;
        return completed
            .as_ref()
            .filter(|(key, path, _, at)| {
                key == id
                    && ws.db_path.as_ref() == Some(path)
                    && at.elapsed() < Duration::from_secs(600)
            })
            .map(|(_, _, result, _)| with_current_source(ws, result.clone()))
            .ok_or("Page copy not found".into());
    };
    let result = if let Some(result) = task.result.as_ref() {
        result.clone()
    } else {
        match task.rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => {
                return Ok(
                    json!({"status":"running","task_id":id,"job_id":task.job.as_str(),"phase":progress(&task.root,id),"preview":task.replay,"cancelling":task.cancel.load(Ordering::Acquire)}),
                )
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                Err("Page capture stopped unexpectedly".into())
            }
            Ok(result) => result,
        }
    };
    task.result = Some(result.clone());
    let value = finalize(ws, task, result)?;
    *COMPLETED.lock().map_err(|_| "Page capture unavailable")? = Some((
        id.to_owned(),
        task.workspace.clone(),
        value.clone(),
        Instant::now(),
    ));
    *active = None;
    Ok(value)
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
pub(crate) fn candidate_profile_bound(source: &Value) -> bool {
    source["scope"] == "saved_candidate_contacts"
        || (source["scope"] == "saved_candidate_materials"
            && (source["contacts_selected"] == true
                || source["history_selected"] == true
                || source["facts_selected"] == true))
}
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
    value
}

pub(crate) fn candidate_facts_match(source: &Value, current: Option<&str>) -> Option<bool> {
    let expected = source["source_facts_sha256"]
        .as_str()
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))?;
    current.map(|current| current == expected)
}

fn finalize(
    ws: &Workspace,
    task: &mut Task,
    result: Result<Value, String>,
) -> Result<Value, String> {
    let id = task.id.clone();
    let digest = waypoint_domain::sha256_hex(task.source_url.as_bytes());
    let current = match ws.job(&task.job).map_err(|e| e.to_string())? {
        Some(job) => capture_url(ws, &job, Some(&digest))?.is_some(),
        None => false,
    };
    let mut value = match result {
        Ok(result) => {
            let mut outcome = json!({"status":"complete","task_id":id,"job_id":task.job.as_str(),"attempt_id":id,"current_source":current});
            outcome["result"] = result;
            outcome
        }
        Err(error) => {
            json!({"status":if error==CANCELLED{"cancelled"}else{"failed"},"task_id":id,"job_id":task.job.as_str(),"attempt_id":id,"error":error})
        }
    };
    if let Some(reason) = task.invalidated {
        value["candidate_input_invalidated"] = json!(reason);
        if value["status"] == "complete" || value["status"] == "cancelled" {
            value["status"] = json!("cancelled");
            value["error"] = json!("Saved candidate information changed or became unavailable; start a fresh rehearsal. Partial evidence was retained.");
        }
    }
    if task.replay {
        value["kind"] = json!("recorded_preview");
    }
    value["source_url_sha256"] = json!(digest);
    value = with_current_candidate(ws, value);
    let event = task.record.event(json!({
        "type":"source_capture_result",
        "time":crate::now(),
        "task_id":id,
        "status":value["status"],
        "current_source":current,
        "archive_written":value["result"]["archive_written"],
        "needs_review":value["result"]["needs_review"],
    }));
    let summary_saved = task.record.source_capture_result(&value).is_ok();
    let status_saved = task.record.status("manual_review", crate::now()).is_ok();
    let saved = event.is_ok() && summary_saved && status_saved;
    value["record_saved"] = json!(saved);
    if !task.replay
        && (value["status"] != "complete"
            || value["result"]["needs_review"] == true
            || !current
            || !saved)
    {
        value["review_flag_saved"] = json!(ws
            .mark_manual_review(&task.job, "Saved page copy needs review", crate::now())
            .is_ok());
    }
    Ok(value)
}

#[cfg(any(windows, test))]
fn host_reserve(free: u64, total: u64) -> Result<(), String> {
    if total == 0 || free > total || free < 3 * 1024u64.pow(3) {
        return Err(
            "Page capture stopped to preserve host RAM; partial files were retained".into(),
        );
    }
    Ok(())
}
#[cfg(any(windows, test))]
fn memory_limit(free: u64, total: u64) -> Result<u64, String> {
    let gib = 1024u64.pow(3);
    if total == 0 || free > total || free < 5 * gib {
        return Err(
            "Page capture needs at least 5 GiB free RAM to keep a 3 GiB host reserve".into(),
        );
    }
    Ok(free.saturating_sub(3 * gib).min(4 * gib))
}

#[cfg(windows)]
fn run_request(
    request: Request,
    cancel: Arc<AtomicBool>,
    drained: &AtomicBool,
) -> Result<Value, String> {
    drained.store(true, Ordering::Release);
    use processkit::{Command, OutputBufferPolicy, ProcessGroup, ProcessGroupOptions, Stdin};
    let mut sys = sysinfo::System::new().map_err(|_| "Cannot sample memory for page capture")?;
    sys.refresh_memory();
    let memory = if request.model_choice.is_some() {
        crate::owned_runtime::memory_budget(sys.available_memory(), sys.total_memory())?
    } else {
        memory_limit(sys.available_memory(), sys.total_memory())?
    };
    let input = serde_json::to_vec(&request).map_err(|_| "Cannot prepare page capture")?;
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
    runtime.block_on(async {
        let group = ProcessGroup::with_options(ProcessGroupOptions::default().max_memory(memory))
            .map_err(|_| "Cannot contain page capture")?;
        drained.store(false, Ordering::Release);
        let outcome = async {
            let command = Command::new(exe)
                .args([WORKER_FLAG])
                .create_no_window()
                .stdin(Stdin::from_bytes(input))
                .timeout(worker_time)
                .output_buffer(OutputBufferPolicy::fail_loud(usize::MAX).with_max_bytes(16 * 1024));
            let process = group
                .start(&command)
                .await
                .map_err(|_| "Cannot start page capture worker")?;
            let future = process.output_bytes();
            tokio::pin!(future);
            let mut memory_checked = Instant::now();
            let output = loop {
                let reserve_error = if memory_checked.elapsed() >= Duration::from_millis(500) {
                    sys.refresh_memory();
                    memory_checked = Instant::now();
                    host_reserve(sys.available_memory(), sys.total_memory()).err()
                } else {
                    None
                };
                let stop_reason = if cancel.load(Ordering::Acquire) {
                    Some(CANCELLED.to_owned())
                } else {
                    reserve_error
                };
                if let Some(reason) = stop_reason {
                    group
                        .kill_all()
                        .map_err(|_| "Could not stop the owned capture process")?;
                    let _stopped = tokio::time::timeout(Duration::from_secs(5), future.as_mut())
                        .await
                        .map_err(|_| {
                            "Capture shutdown is unconfirmed; partial files were retained"
                        })?
                        .map_err(|_| "Capture shutdown failed")?;
                    return Err(reason);
                }
                if let Ok(result) =
                    tokio::time::timeout(Duration::from_millis(150), future.as_mut()).await
                {
                    break result.map_err(|_| "Page capture worker failed")?;
                }
            };
            if output.timed_out() {
                return Err("Page capture timed out; partial files were retained".into());
            }
            if output.truncated() {
                return Err(
                    "Page capture worker could not finish; partial files were retained".into(),
                );
            }
            let value: Value = serde_json::from_slice(output.stdout())
                .map_err(|_| "Invalid page capture result")?;
            if value["task_id"] != request.task_id {
                return Err("Page capture result does not match the request".into());
            }
            if !output.is_success() {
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
        let stopped = group
            .kill_all()
            .map_err(|_| "Capture process tree could not be stopped".to_owned());
        let deadline = Instant::now() + Duration::from_secs(5);
        let empty = loop {
            match group.members() {
                Ok(members) if members.is_empty() => break Ok(()),
                Ok(_) if Instant::now() < deadline => {
                    tokio::time::sleep(Duration::from_millis(20)).await
                }
                Ok(_) => break Err("Capture process tree did not drain".to_owned()),
                Err(_) => {
                    break Err("Capture process tree teardown could not be verified".to_owned())
                }
            }
        };
        let cleanup = stopped.and(empty);
        if cleanup.is_ok() {
            drained.store(true, Ordering::Release);
        }
        match (outcome, cleanup) {
            (Err(error), Err(cleanup)) => Err(format!("{error}; {cleanup}")),
            (Err(error), _) => Err(error),
            (Ok(_), Ok(())) if cancel.load(Ordering::Acquire) => Err(CANCELLED.to_owned()),
            (Ok(receipt), Ok(())) => {
                load_worker_result(&request.destination, &request.task_id, receipt)
            }
            (Ok(_), Err(error)) => Err(error),
        }
    })
}
#[cfg(not(windows))]
fn run_request(_: Request, _: Arc<AtomicBool>, drained: &AtomicBool) -> Result<Value, String> {
    drained.store(true, Ordering::Release);
    Err("Background page capture requires Windows".into())
}

#[cfg(windows)]
fn phase(request: &Request, name: &str) -> Result<(), String> {
    let bytes = serde_json::to_vec(&json!({"task_id":request.task_id,"phase":name}))
        .map_err(|_| "Cannot encode capture progress")?;
    std::fs::write(
        request.destination.join(format!("phase-{name}.json")),
        bytes,
    )
    .map_err(|_| "Cannot save capture progress".into())
}
#[cfg(windows)]
fn inventory(root: &Path) -> Result<std::collections::BTreeMap<String, String>, String> {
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
    if let Some(source) = &request.replay {
        phase(
            &request,
            if source.rehearse {
                "rehearsal"
            } else {
                "preview"
            },
        )?;
        let screenshots = request
            .destination
            .parent()
            .ok_or("Preview record directory is unavailable")?
            .join("screenshots");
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
    if let Ok(archive) = frozen.as_ref() {
        let mut file = tempfile::NamedTempFile::new_in(&request.destination)
            .map_err(|_| "Cannot save capture inventory")?;
        serde_json::to_writer_pretty(
            &mut file,
            &json!({"schema":1,"task_id":request.task_id,"files":archive.snapshot.files}),
        )
        .map_err(|_| "Cannot save capture inventory")?;
        std::io::Write::flush(&mut file).map_err(|_| "Cannot save capture inventory")?;
        file.persist_noclobber(request.destination.join("inventory.json"))
            .map_err(|_| "Cannot preserve capture inventory")?;
    }
    phase(&request, "saved")?;
    Ok(
        json!({"task_id":request.task_id,"needs_review":needs_review,"archive_written":frozen.is_ok(),"report":report}),
    )
}
pub fn worker_main() -> i32 {
    use std::io::Read;
    let mut bytes = Vec::new();
    let read = std::io::stdin().take(65537).read_to_end(&mut bytes);
    let mut identity = String::new();
    let result = if read.is_err() || bytes.len() > 65536 {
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
                    save_worker_result(&destination, &identity, &result).and_then(|receipt| {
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
        let receipt = save_worker_result(root.path(), ID, &value).unwrap();
        let compact = serde_json::to_vec(&receipt).unwrap();
        assert!(compact.len() < 1024);
        assert!(receipt.bytes > 256 * 1024);
        let decode = || serde_json::from_slice(&compact).unwrap();
        assert_eq!(
            load_worker_result(root.path(), ID, decode()).unwrap(),
            value
        );
        assert!(load_worker_result(root.path(), &"f".repeat(32), decode()).is_err());
        assert!(save_worker_result(root.path(), ID, &value).is_err());
        assert_eq!(
            load_worker_result(root.path(), ID, decode()).unwrap(),
            value
        );
        let path = root.path().join(WORKER_RESULT);
        let mut changed = std::fs::read(&path).unwrap();
        let index = changed.iter().position(|byte| *byte == b'x').unwrap();
        changed[index] = b'y';
        std::fs::write(path, changed).unwrap();
        assert!(load_worker_result(root.path(), ID, decode()).is_err());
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
        let valid = json!({"task_id":ID,"url":"https://example.org/jobs","source":"user_supplied_url","destination":std::env::temp_dir()});
        let request: Request = serde_json::from_value(valid.clone()).unwrap();
        let value = serde_json::to_value(request).unwrap();
        assert_eq!(value.as_object().unwrap().len(), 4);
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
        assert_eq!(memory_limit(5 * gib, 8 * gib).unwrap(), 2 * gib);
        assert_eq!(memory_limit(6 * gib, 8 * gib).unwrap(), 3 * gib);
        assert_eq!(memory_limit(20 * gib, 64 * gib).unwrap(), 4 * gib);
        for (free, total) in [(4 * gib, 8 * gib), (9 * gib, 8 * gib), (5 * gib, 0)] {
            assert!(memory_limit(free, total).is_err());
        }
        assert!(host_reserve(3 * gib, 8 * gib).is_ok());
        assert!(host_reserve(3 * gib - 1, 8 * gib).is_err());
        assert!(host_reserve(9 * gib, 8 * gib).is_err());
        assert!(host_reserve(0, 0).is_err());
    }
    #[test]
    fn progress_is_bounded_and_bound_to_its_task() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("phase-reading.json"),
            json!({"task_id":ID,"phase":"reading"}).to_string(),
        )
        .unwrap();
        std::fs::write(
            dir.path().join("phase-saved.json"),
            json!({"task_id":"another-task","phase":"saved"}).to_string(),
        )
        .unwrap();
        std::fs::write(dir.path().join("phase-resources.json"), vec![b'x'; 8192]).unwrap();
        assert_eq!(progress(dir.path(), ID), json!("reading"));
    }
    fn fixture() -> (tempfile::TempDir, Workspace, Task) {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::open(dir.path()).unwrap();
        let added=crate::manual_job::add(&mut ws,&json!({"url":"https://example.org/fictional","title":"Fictional role","employer":"Fictional organization","description":"Fictional source description for capture."}),1).unwrap();
        let job = JobIdentityId::new(added["id"].as_str().unwrap()).unwrap();
        let record = crate::attempt_record::AttemptRecord::start(&ws, &job, ID, 2)
            .unwrap()
            .unwrap();
        let root = record.source_capture_directory();
        std::fs::create_dir(&root).unwrap();
        let (_tx, rx) = mpsc::channel();
        let task = Task {
            id: ID.into(),
            job,
            workspace: ws.db_path.clone().unwrap(),
            source_url: "https://example.org/fictional".into(),
            replay: false,
            record,
            root,
            cancel: Arc::new(AtomicBool::new(false)),
            rx,
            result: None,
            candidate_revision: None,
            facts_revision: None,
            invalidated: None,
        };
        (dir, ws, task)
    }
    fn completed() -> Value {
        json!({"task_id":ID,"archive_written":true,"needs_review":false,"report":{"recorded_resources":1,"requests":2}})
    }
    #[test]
    fn completion_saves_summary_and_original_job_without_applying() {
        let (_dir, ws, mut task) = fixture();
        let value = finalize(&ws, &mut task, Ok(completed())).unwrap();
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
            finalize(&ws, &mut task, Ok(result)).unwrap();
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
        let mut value = finalize(&ws, &mut task, Ok(completed())).unwrap();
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
        invalidate_task_profile(&ws, &mut task);
        assert!(!task.cancel.load(Ordering::Acquire));
        let source = json!({"scope":"saved_candidate_materials","facts_selected":true,"source_profile_sha256":waypoint_domain::sha256_hex(b"{}"),"source_facts_sha256":digest});
        let value = json!({"result":{"preview":{"rehearsal":{"candidate_source":source}}}});
        assert_eq!(
            with_current_candidate(&ws, value.clone())["current_candidate_facts"],
            true
        );
        ws.correct_fact_if_unchanged(&claim, "Fictional old skill", "Fictional new skill", 1)
            .unwrap();
        invalidate_task_profile(&ws, &mut task);
        assert_eq!(task.invalidated, Some("candidate_facts_changed"));
        assert!(task.cancel.load(Ordering::Acquire));
        assert_eq!(
            with_current_candidate(&ws, value)["current_candidate_facts"],
            false
        );
        let value = finalize(&ws, &mut task, Ok(completed())).unwrap();
        assert_eq!(value["status"], "cancelled");
        assert_eq!(value["record_saved"], true);
    }

    #[test]
    fn corrected_candidate_inputs_cancel_only_the_bound_workspace_and_preserve_evidence() {
        let (_dir, ws, mut task) = fixture();
        let raw = r#"{"first_name":"Avery"}"#;
        ws.save_candidate_profile(raw).unwrap();
        task.candidate_revision = Some(waypoint_domain::sha256_hex(raw.as_bytes()));
        invalidate_task_profile(&ws, &mut task);
        assert!(!task.cancel.load(Ordering::Acquire));
        let (_other_dir, other, _) = fixture();
        other.save_candidate_profile("{}").unwrap();
        invalidate_task_profile(&other, &mut task);
        assert!(!task.cancel.load(Ordering::Acquire));
        ws.save_candidate_profile(r#"{"first_name":"Morgan"}"#)
            .unwrap();
        invalidate_task_profile(&ws, &mut task);
        assert!(task.cancel.load(Ordering::Acquire));
        assert_eq!(task.invalidated, Some("candidate_profile_changed"));
        let value = finalize(&ws, &mut task, Ok(completed())).unwrap();
        assert_eq!(value["status"], "cancelled");
        assert_eq!(value["result"], completed());
        assert_eq!(value["record_saved"], true);
        let (_dir, ws, mut document_only) = fixture();
        document_only.candidate_revision = None;
        ws.save_candidate_profile("{}").unwrap();
        invalidate_task_profile(&ws, &mut document_only);
        assert!(!document_only.cancel.load(Ordering::Acquire));
    }
    #[test]
    fn candidate_invalidation_never_hides_a_failed_native_shutdown() {
        let (_dir, ws, mut task) = fixture();
        task.invalidated = Some("candidate_profile_changed");
        let value = finalize(
            &ws,
            &mut task,
            Err("Capture shutdown is unconfirmed".into()),
        )
        .unwrap();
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
            task.cancel.store(true, Ordering::Release);
            let value = finalize(&ws, &mut task, Err(error.into())).unwrap();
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
        let value = finalize(&ws, &mut task, Ok(completed())).unwrap();
        assert_eq!(value["record_saved"], false);
        assert_eq!(
            crate::attempt_record::list(&ws, &task.job).unwrap()["attempts"][0]["status"],
            "manual_review"
        );
        assert!(!ws.manual_review_reasons(&task.job).unwrap().is_empty());
    }
}
