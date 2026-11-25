//! Own resumable installation of the reviewed native model pair.
use serde_json::{json, Value};
#[cfg(windows)]
use std::thread;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread::JoinHandle,
    time::Instant,
};

#[cfg(windows)]
use crate::runtime_start::check_shutting_down;

const DEFAULT_DIGEST: &str = "552b71d645d94564cfacdce245ba98de155c265de8ec3aa7c5e515e9590e0d8f";
pub(crate) fn validate_default(choice: &crate::model_preferences::Choice) -> Result<(), String> {
    if choice.name != waypoint_inference::generation_profile::DEFAULT_MODEL
        || choice.digest != DEFAULT_DIGEST
    {
        return Err("The default Qwen version differs from the reviewed installation; repair or explicitly select a model in Settings".into());
    }
    Ok(())
}
struct Task {
    id: String,
    phase: String,
    completed: Option<u64>,
    total: Option<u64>,
    stop: Arc<AtomicBool>,
    worker: JoinHandle<Result<Value, String>>,
}
static TASK: Mutex<Option<Task>> = Mutex::new(None);
static COMPLETED: Mutex<Option<(String, Value)>> = Mutex::new(None);

#[cfg(windows)]
pub(crate) fn progress(id: &str, phase: &str, completed: Option<u64>, total: Option<u64>) {
    if let Ok(mut tasks) = TASK.lock() {
        if let Some(task) = tasks.as_mut().filter(|task| task.id == id) {
            if !task.stop.load(Ordering::Acquire) {
                task.phase = phase.into();
                task.completed = completed;
                task.total = total;
            }
        }
    }
}

pub(crate) const NATIVE_IMPORT: &str = "native-qwen-import";

#[cfg(windows)]
pub fn start(
    id: String,
    name: &str,
    preferred_store: Option<std::path::PathBuf>,
) -> Result<(), String> {
    check_shutting_down()?;
    if !matches!(name, "native-qwen" | NATIVE_IMPORT) {
        return Err("Choose a supported local model".into());
    }
    if !cfg!(target_arch = "x86_64") {
        return Err("Native model installation is available on Windows x64".into());
    }
    let source = (name == NATIVE_IMPORT)
        .then(|| crate::native_model_install::existing_store(preferred_store.as_deref()))
        .transpose()?;
    let mut task = TASK.lock().map_err(|_| "Model installation unavailable")?;
    if task.is_some() {
        return Err("A model installation is running or awaiting its result".into());
    }
    let lease = crate::doc_suggest::lease()?;
    let stop = Arc::new(AtomicBool::new(false));
    let worker_id = id.clone();
    let worker_stop = stop.clone();
    let worker = thread::Builder::new()
        .name("smart-jobseeker-model-install".into())
        .spawn(move || {
            let _lease = lease;
            check_shutting_down()?;
            crate::native_model_install::run(&worker_id, &worker_stop, source)
        })
        .map_err(|e| format!("Could not start model installation: {e}"))?;
    *task = Some(Task {
        id,
        phase: "Preparing local runtime".into(),
        completed: None,
        total: None,
        stop,
        worker,
    });
    Ok(())
}

#[cfg(not(windows))]
pub fn start(
    _id: String,
    _name: &str,
    _preferred_store: Option<std::path::PathBuf>,
) -> Result<(), String> {
    Err("Native model installation is available on Windows x64".into())
}

pub(crate) fn shutdown(deadline: Instant) -> Result<(), String> {
    let task = TASK
        .lock()
        .map_err(|_| "Model installation unavailable")?
        .take();
    task.map_or(Ok(()), |task| {
        crate::runtime_start::join_worker(task.worker, deadline, "Model installation")
    })
}

pub(crate) fn cancel(id: &str) -> Result<(), String> {
    let mut tasks = TASK.lock().map_err(|_| "Model installation unavailable")?;
    let task = tasks
        .as_mut()
        .filter(|task| task.id == id && !task.worker.is_finished())
        .ok_or("The active model installation was not found")?;
    task.stop.store(true, Ordering::Release);
    task.phase = "Pausing the native model installation".into();
    Ok(())
}
pub fn active() -> Result<Option<String>, String> {
    Ok(TASK
        .lock()
        .map_err(|_| "Model installation unavailable")?
        .as_ref()
        .map(|task| task.id.clone()))
}
pub fn poll(id: &str) -> Result<Value, String> {
    let mut tasks = TASK.lock().map_err(|_| "Model installation unavailable")?;
    let Some(task) = tasks.as_ref().filter(|task| task.id == id) else {
        return COMPLETED
            .lock()
            .map_err(|_| "Model installation unavailable")?
            .as_ref()
            .filter(|(key, _)| key == id)
            .map(|(_, value)| value.clone())
            .ok_or_else(|| "Model installation not found".into());
    };
    if !task.worker.is_finished() {
        return Ok(
            json!({"status":"running","phase":task.phase,"completed":task.completed,"total":task.total,"can_pause":!task.stop.load(Ordering::Acquire)}),
        );
    }
    let result = tasks
        .take()
        .ok_or("Model installation not found")?
        .worker
        .join()
        .unwrap_or_else(|_| {
            Err(
                "Model installation stopped unexpectedly; check installed models before retrying"
                    .into(),
            )
        });
    let result = match result {
        Ok(value) => json!({"status":"complete","result":value}),
        Err(error) => json!({"status":"failed","error":error}),
    };
    *COMPLETED
        .lock()
        .map_err(|_| "Model installation unavailable")? = Some((id.into(), result.clone()));
    Ok(result)
}
