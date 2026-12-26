//! Run and persist checks of the app-owned native model.
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use waypoint_workspace::Workspace;

use crate::model_preferences::{self, NativeCandidate, NativeChoice, NativeConfiguration};

struct Outcome {
    receipt: Value,
    checked_at: i64,
    model: CheckedModel,
}

enum CheckedModel {
    Current(NativeConfiguration),
    Candidate { revision: u64, choice: NativeChoice },
}

struct Task {
    id: String,
    workspace: Option<PathBuf>,
    worker: JoinHandle<Result<Outcome, String>>,
    stop: Arc<AtomicBool>,
}
static TASK: Mutex<Option<Task>> = Mutex::new(None);
static COMPLETED: Mutex<Option<(String, Value)>> = Mutex::new(None);

static SHUTTING_DOWN: AtomicBool = AtomicBool::new(false);

/// Checks the process-wide shutdown flag before admitting additional runtime work.
/// # Errors
/// Reports that shutdown has been requested.
pub(crate) fn check_shutting_down() -> Result<(), String> {
    if SHUTTING_DOWN.load(Ordering::Acquire) {
        return Err("Smart Jobseeker is closing".into());
    }
    Ok(())
}

/// Sets the process-wide shutdown flag; does not itself stop or join workers.
pub(crate) fn request_shutdown() {
    SHUTTING_DOWN.store(true, Ordering::Release);
}

/// Waits until the worker exits or the supplied deadline is reached, then joins a finished worker.
/// A returned worker error is logged during shutdown; this does not establish operation success.
/// # Errors
/// Reports unconfirmed worker exit or worker panic.
pub(crate) fn join_worker<T>(
    worker: JoinHandle<Result<T, String>>,
    deadline: Instant,
    label: &str,
) -> Result<(), String> {
    while !worker.is_finished() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(20));
    }
    if !worker.is_finished() {
        return Err(format!("{label} worker exit was not confirmed"));
    }
    match worker.join() {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(error)) => {
            eprintln!("{label} ended during shutdown. {error}");
            Ok(())
        }
        Err(_) => Err(format!("{label} worker stopped unexpectedly")),
    }
}

/// Takes the registered runtime startup task and waits for its worker within the supplied
/// deadline, if present.
/// # Errors
/// Reports unavailable state or unconfirmed/failed worker exit.
pub(crate) fn shutdown(deadline: Instant) -> Result<(), String> {
    let task = TASK
        .lock()
        .map_err(|_| "Runtime startup unavailable")?
        .take();
    task.map_or(Ok(()), |task| {
        join_worker(task.worker, deadline, "Runtime startup")
    })
}

pub(crate) enum Action {
    CheckNative(NativeConfiguration),
    SelectNative {
        revision: u64,
        candidate: NativeCandidate,
    },
}

impl Action {
    /// Parses and validates the candidate native model settings and expected workspace revision
    /// for a selection operation. Does not start the check.
    /// # Errors
    /// Rejects unsupported platform, invalid configuration or stale settings revision.
    pub(crate) fn select(ws: &Workspace, value: &Value) -> Result<Self, String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Request {
            revision: u64,
            candidate: NativeCandidate,
        }
        if !cfg!(all(windows, target_arch = "x86_64")) {
            return Err("Native model selection is available on Windows x64".into());
        }
        let request: Request = serde_json::from_value(value.clone())
            .map_err(|_| "Enter a name, two local GGUF files and a context size")?;
        request.candidate.validate()?;
        if model_preferences::native_preferences(ws)?.0 != request.revision {
            return Err("Native model settings changed. Refresh before checking the pair".into());
        }
        Ok(Self::SelectNative {
            revision: request.revision,
            candidate: request.candidate,
        })
    }

    fn run(self, stop: Arc<AtomicBool>) -> Result<Outcome, String> {
        let (receipt, model) = match self {
            Action::CheckNative(configuration) => {
                #[cfg(windows)]
                let result =
                    if crate::strata_profile::selected(None, configuration.selection.as_ref())? {
                        crate::strata_runtime::check_workspace(&*native_guard(stop))
                    } else {
                        crate::llama_cpp_runtime::check(
                            configuration.selection.clone(),
                            native_guard(stop),
                        )
                    };
                #[cfg(not(windows))]
                let result = {
                    let _ = stop;
                    Err::<Value, String>(
                        "The private llama.cpp runtime check is available on Windows".into(),
                    )
                };
                (result?, CheckedModel::Current(configuration))
            }
            Action::SelectNative {
                revision,
                candidate,
            } => {
                #[cfg(windows)]
                let result = if crate::strata_profile::selected(None, None)? {
                    return Err("End the Strata session before checking a different model".into());
                } else {
                    crate::llama_cpp_runtime::qualify(candidate, native_guard(stop))
                };
                #[cfg(not(windows))]
                let result = {
                    let _ = (candidate, stop);
                    Err::<(NativeChoice, Value), String>(
                        "Native model selection is available on Windows x64".into(),
                    )
                };
                let (choice, receipt) = result?;
                (receipt, CheckedModel::Candidate { revision, choice })
            }
        };
        Ok(Outcome {
            receipt,
            checked_at: crate::now(),
            model,
        })
    }
}

#[cfg(windows)]
fn native_guard(stop: Arc<AtomicBool>) -> crate::visual_review::RequestGuard {
    Arc::new(move || {
        if stop.load(Ordering::Acquire) {
            return Err("Native model check stopped".into());
        }
        check_shutting_down()
    })
}

/// Registers the exact runtime action and workspace binding, reserving the existing inference
/// lease and starting the worker. Does not publish a check yet.
/// # Errors
/// Rejects shutdown, active task, unavailable lease/state or worker startup failure.
pub(crate) fn start(id: String, ws: &Workspace, action: Action) -> Result<(), String> {
    check_shutting_down()?;
    let mut task = TASK.lock().map_err(|_| "Runtime startup unavailable")?;
    if task.is_some() {
        return Err("Runtime startup is running or awaiting its result".into());
    }
    let lease = crate::doc_suggest::lease()?;
    let stop = Arc::new(AtomicBool::new(false));
    let task_stop = stop.clone();
    let worker = thread::Builder::new()
        .name("runtime-startup".into())
        .spawn(move || {
            let _lease = lease;
            action.run(task_stop)
        })
        .map_err(|_| "Cannot start the runtime startup worker")?;
    *task = Some(Task {
        id,
        workspace: ws.db_path.clone(),
        worker,
        stop,
    });
    Ok(())
}
/// Returns the registered runtime startup task identity, or None if absent.
/// # Errors
/// Reports unavailable task state.
pub fn active() -> Result<Option<String>, String> {
    Ok(TASK
        .lock()
        .map_err(|_| "Runtime startup unavailable")?
        .as_ref()
        .map(|task| task.id.clone()))
}

/// Returns whether a startup task is retained for the supplied workspace path.
/// # Errors
/// Reports unavailable task state.
pub(crate) fn native_check_pending(ws: &Workspace) -> Result<bool, String> {
    Ok(TASK
        .lock()
        .map_err(|_| "Runtime startup unavailable")?
        .as_ref()
        .is_some_and(|task| task.workspace == ws.db_path))
}
/// Sets the cancellation flag for the exact registered native check. Does not join or establish
/// cleanup.
/// # Errors
/// Reports unknown task or unavailable state.
pub fn cancel(id: &str) -> Result<(), String> {
    let tasks = TASK.lock().map_err(|_| "Runtime startup unavailable")?;
    let stop = tasks
        .as_ref()
        .filter(|task| task.id == id)
        .map(|task| &task.stop)
        .ok_or("Native model check not found")?;
    stop.store(true, Ordering::Release);
    Ok(())
}

/// Returns running status or collects the exact completed runtime check for the workspace.
/// Publishes a current or candidate receipt only after the existing cancellation and settings
/// checks, and caches the outcome.
/// # Errors
/// Reports unavailable task/result state; worker and receipt failures become a failed outcome.
pub fn poll(id: &str, ws: &Workspace) -> Result<Value, String> {
    let mut tasks = TASK.lock().map_err(|_| "Runtime startup unavailable")?;
    let Some(task) = tasks
        .as_ref()
        .filter(|task| task.id == id && task.workspace == ws.db_path)
    else {
        return COMPLETED
            .lock()
            .map_err(|_| "Runtime startup unavailable")?
            .as_ref()
            .filter(|(key, _)| key == id)
            .map(|(_, value)| value.clone())
            .ok_or_else(|| "Runtime startup not found".into());
    };
    if !task.worker.is_finished() {
        let can_cancel = !task.stop.load(Ordering::Acquire);
        return Ok(json!({"status":"running","can_cancel":can_cancel}));
    }
    let task = tasks.take().expect("finished runtime startup task");
    let result = task.worker.join().unwrap_or_else(|_| {
        Err("Runtime startup stopped unexpectedly; check status before retrying".into())
    });
    let result = result.and_then(|mut outcome| {
        if task.stop.load(Ordering::Acquire) {
            return Err("Native model check stopped".into());
        }
        check_shutting_down()?;
        match outcome.model {
            CheckedModel::Current(configuration) => {
                model_preferences::record_check(
                    ws,
                    &configuration,
                    &outcome.receipt,
                    outcome.checked_at,
                )?;
            }
            CheckedModel::Candidate { revision, choice } => {
                let revision = model_preferences::save_checked_native(
                    ws,
                    revision,
                    choice,
                    &outcome.receipt,
                    outcome.checked_at,
                )?;
                outcome.receipt["native_choice_revision"] = json!(revision);
            }
        }
        outcome.receipt["checked_at"] = json!(outcome.checked_at);
        Ok(outcome.receipt)
    });
    let result = match result {
        Ok(value) => json!({"status":"complete","result":value}),
        Err(error) => json!({"status":"failed","error":error}),
    };
    *COMPLETED
        .lock()
        .map_err(|_| "Runtime startup unavailable")? = Some((id.into(), result.clone()));
    Ok(result)
}
