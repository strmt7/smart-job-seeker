//! One bounded, on-demand PDF page rendering task.
use serde_json::{json, Value};
use std::sync::Mutex;
struct Task {
    id: String,
    outcome: Option<Result<Value, String>>,
}
static TASK: Mutex<Option<Task>> = Mutex::new(None);

/// Starts rendering the zero-based `page` from the saved PDF `bytes` under `id`.
///
/// # Errors
/// Rejects a new preview while the current renderer is running.
pub fn start(id: String, bytes: Vec<u8>, page: usize) -> Result<(), String> {
    let mut task = TASK.lock().map_err(|_| "PDF preview unavailable")?;
    if task.as_ref().is_some_and(|t| t.outcome.is_none()) {
        return Err("A PDF preview is already running".into());
    }
    *task = Some(Task {
        id: id.clone(),
        outcome: None,
    });
    drop(task);
    std::thread::spawn(move || {
        let outcome = std::panic::catch_unwind(|| crate::pdf_extract::render_page(&bytes, page))
            .unwrap_or_else(|_| Err("PDF preview stopped unexpectedly".into()));
        if let Ok(mut task) = TASK.lock() {
            if let Some(task) = task.as_mut().filter(|t| t.id == id) {
                task.outcome = Some(outcome);
            }
        }
    });
    Ok(())
}

/// Returns the running or terminal preview for `id`. The latest result can
/// be read again until another preview replaces it.
///
/// # Errors
/// Returns an error if `id` no longer identifies the current task.
pub fn poll(id: &str) -> Result<Value, String> {
    let tasks = TASK.lock().map_err(|_| "PDF preview unavailable")?;
    let task = tasks
        .as_ref()
        .filter(|t| t.id == id)
        .ok_or("PDF preview not found")?;
    match &task.outcome {
        None => Ok(json!({"status":"running"})),
        Some(Ok(page)) => Ok(json!({"status":"complete","page":page})),
        Some(Err(error)) => Ok(json!({"status":"failed","error":error})),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn terminal_preview_replays_until_replaced() {
        let page = crate::pdf_extract::PDF_MAX_PAGES;
        start("first-preview".into(), Vec::new(), page).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        let first = loop {
            let result = poll("first-preview").unwrap();
            if result["status"] != "running" {
                break result;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(first["status"], "failed");
        assert_eq!(first, poll("first-preview").unwrap());
        start("second-preview".into(), Vec::new(), page).unwrap();
        assert_eq!(poll("first-preview"), Err("PDF preview not found".into()));
    }
}
