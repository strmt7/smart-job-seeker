//! Bounded, on-demand local dependency check; never installs anything.
use serde_json::{json, Value};
use std::sync::Mutex;
use std::thread::JoinHandle;
use std::time::Instant;

struct Task {
    id: String,
    worker: JoinHandle<Result<Value, String>>,
}

struct ProbeState {
    task: Option<Task>,
    completed: Option<(String, Value)>,
}

static STATE: Mutex<ProbeState> = Mutex::new(ProbeState {
    task: None,
    completed: None,
});

/// Returns the identity of the running or uncollected dependency check.
///
/// # Errors
/// Returns an error if the check state is unavailable.
pub fn pending() -> Result<Option<String>, String> {
    let state = STATE.lock().map_err(|_| "PDF check unavailable")?;
    Ok(state.task.as_ref().map(|task| task.id.clone()))
}

/// Registers a read-only dependency check under `id`.
///
/// # Errors
/// Returns an error if a check is active or its worker cannot start.
pub fn start(id: String) -> Result<(), String> {
    crate::runtime_start::check_shutting_down()?;
    let mut state = STATE.lock().map_err(|_| "PDF check unavailable")?;
    if state.task.is_some() {
        return Err("A PDF check is running or awaiting its result".into());
    }
    let worker = std::thread::Builder::new()
        .name("smart-jobseeker-pdf-probe".into())
        .spawn(crate::pdf_extract::probe_packages)
        .map_err(|error| format!("Could not start the PDF dependency check: {error}"))?;
    state.task = Some(Task { id, worker });
    Ok(())
}

/// Reads the check under `id`. Returns running status, the verified versions
/// or the worker's failure. Collecting releases the active slot and keeps the
/// latest terminal response for a retry of the same ID.
///
/// # Errors
/// Returns an error if the check is unknown or its state is unavailable.
pub fn poll(id: &str) -> Result<Value, String> {
    let mut state = STATE.lock().map_err(|_| "PDF check unavailable")?;
    let Some(task) = state.task.as_ref().filter(|task| task.id == id) else {
        return state
            .completed
            .as_ref()
            .filter(|(task_id, _)| task_id == id)
            .map(|(_, result)| result.clone())
            .ok_or_else(|| "PDF check not found".into());
    };
    if !task.worker.is_finished() {
        return Ok(json!({"status":"running"}));
    }
    let result = state
        .task
        .take()
        .ok_or("PDF check not found")?
        .worker
        .join()
        .unwrap_or_else(|_| Err("PDF dependency check stopped unexpectedly".into()));
    let result = match result {
        Ok(versions) => json!({"status":"complete","versions":versions}),
        Err(error) => json!({"status":"failed","error":error}),
    };
    state.completed = Some((id.to_owned(), result.clone()));
    Ok(result)
}

/// Confirms the probe worker has exited by the shared shutdown `deadline`.
///
/// # Errors
/// Returns an error if the worker remains active or its state cannot be read.
pub(crate) fn shutdown(deadline: Instant) -> Result<(), String> {
    let task = STATE
        .lock()
        .map_err(|_| "PDF check unavailable")?
        .task
        .take();
    task.map_or(Ok(()), |task| {
        crate::runtime_start::join_worker(task.worker, deadline, "PDF dependency check")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_probe_replays_the_exact_result_after_releasing_the_active_slot() {
        {
            let mut state = STATE.lock().unwrap();
            state.task = Some(Task {
                id: "fixture-replay".into(),
                worker: std::thread::spawn(|| Ok(json!({"python":"fixture"}))),
            });
        }
        assert_eq!(pending().unwrap().as_deref(), Some("fixture-replay"));
        let deadline = Instant::now() + std::time::Duration::from_secs(2);
        let result = loop {
            let result = poll("fixture-replay").unwrap();
            if result["status"] != "running" {
                break result;
            }
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        };
        assert_eq!(result["status"], "complete");
        assert_eq!(pending().unwrap(), None);
        assert_eq!(poll("fixture-replay").unwrap(), result);
        assert!(poll("another-check").is_err());
    }

    #[test]
    #[ignore = "checks an explicitly configured local Python PDF environment"]
    fn reports_installed_pdf_dependencies() {
        super::start("fixture".into()).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(35);
        loop {
            let result = super::poll("fixture").unwrap();
            if result["status"] == "complete" {
                for key in ["python", "pypdf", "pypdfium2", "pillow"] {
                    assert!(!result["versions"][key].as_str().unwrap().is_empty());
                }
                break;
            }
            assert_eq!(result["status"], "running", "{result}");
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
}
