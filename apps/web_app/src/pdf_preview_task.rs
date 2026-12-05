//! One bounded, on-demand PDF page rendering task.
use serde_json::{json, Value};
use std::sync::Mutex;
pub(crate) const ADMISSION_PREFIX: &str = "pdf-preview-";

/// Exact saved PDF and zero-based page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    pub(crate) document: String,
    pub(crate) page: usize,
}

struct Task {
    id: String,
    scope: Scope,
    source_sha: String,
    outcome: Option<Result<Value, String>>,
}
impl Task {
    fn attach(&self, mut value: Value) -> Value {
        if self.id.starts_with(ADMISSION_PREFIX) {
            value["task_id"] = json!(self.id);
            value["document_id"] = json!(self.scope.document);
            value["page_index"] = json!(self.scope.page);
            value["source_sha256"] = json!(self.source_sha);
        }
        value
    }
    fn admission(&self) -> Value {
        self.attach(json!({"task_id":self.id}))
    }
    fn check_scope(&self, scope: Option<&Scope>) -> Result<(), String> {
        if scope.is_some_and(|scope| scope != &self.scope)
            || self.id.starts_with(ADMISSION_PREFIX) && scope.is_none()
        {
            return Err("PDF preview does not match the original document and page".into());
        }
        Ok(())
    }
}

static TASK: Mutex<Option<Task>> = Mutex::new(None);
#[cfg(test)]
static TEST_LOCK: Mutex<()> = Mutex::new(());

/// Replays the current preview before reading the PDF bytes.
/// Returns None when another preview has replaced the requested task.
/// # Errors
/// Refuses a changed document or page.
pub(crate) fn replay_admission(id: &str, scope: &Scope) -> Result<Option<Value>, String> {
    let tasks = TASK.lock().map_err(|_| "PDF preview unavailable")?;
    let Some(task) = tasks.as_ref().filter(|task| task.id == id) else {
        return Ok(None);
    };
    task.check_scope(Some(scope))?;
    Ok(Some(task.admission()))
}

/// Starts rendering the zero-based `page` from the saved PDF `bytes` under `id`.
///
/// # Errors
/// Reports an occupied renderer or OS thread startup failure.
pub(crate) fn start_scoped(id: String, scope: Scope, bytes: Vec<u8>) -> Result<Value, String> {
    let page = scope.page;
    let mut task = TASK.lock().map_err(|_| "PDF preview unavailable")?;
    if task.as_ref().is_some_and(|t| t.outcome.is_none()) {
        return Err("A PDF preview is already running".into());
    }
    let registered = Task {
        id: id.clone(),
        scope,
        source_sha: waypoint_domain::sha256_hex(&bytes),
        outcome: None,
    };
    let admitted = registered.admission();
    crate::task_slot::spawn(&mut task, registered, "pdf-preview", move || {
        let outcome = std::panic::catch_unwind(|| crate::pdf_extract::render_page(&bytes, page))
            .unwrap_or_else(|_| Err("PDF preview stopped unexpectedly".into()));
        if let Ok(mut task) = TASK.lock() {
            if let Some(task) = task.as_mut().filter(|t| t.id == id) {
                task.outcome = Some(outcome);
            }
        }
    })
    .map_err(|_| "PDF preview could not start")?;
    Ok(admitted)
}

/// Returns the running or terminal preview for `id`. The latest result can
/// be read again until another preview replaces it.
///
/// # Errors
/// Returns an error if `id` no longer identifies the current task.
pub(crate) fn poll_scoped(id: &str, scope: Option<&Scope>) -> Result<Value, String> {
    let tasks = TASK.lock().map_err(|_| "PDF preview unavailable")?;
    let task = tasks
        .as_ref()
        .filter(|t| t.id == id)
        .ok_or("PDF preview not found")?;
    task.check_scope(scope)?;
    let value = match &task.outcome {
        None => json!({"status":"running"}),
        Some(Ok(page))
            if id.starts_with(ADMISSION_PREFIX)
                && (page["page"].as_u64() != Some(task.scope.page as u64)
                    || !page["pages"].as_u64().is_some_and(|pages| {
                        pages > task.scope.page as u64
                            && pages <= crate::pdf_extract::PDF_MAX_PAGES as u64
                    })
                    || !page["image"].as_str().is_some_and(|image| {
                        !image.is_empty() && image.len() <= 4 * 1024 * 1024
                    })) =>
        {
            json!({"status":"failed","error":"Rendered PDF preview does not match the original page"})
        }
        Some(Ok(page)) => json!({"status":"complete","page":page}),
        Some(Err(error)) => json!({"status":"failed","error":error}),
    };
    Ok(task.attach(value))
}
#[cfg(test)]
fn start(id: String, bytes: Vec<u8>, page: usize) -> Result<Value, String> {
    start_scoped(
        id,
        Scope {
            document: String::new(),
            page,
        },
        bytes,
    )
}
#[cfg(test)]
fn poll(id: &str) -> Result<Value, String> {
    poll_scoped(id, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_preview_worker_launch_keeps_previous_receipt() {
        let _guard = TEST_LOCK.lock().unwrap();
        let scope = Scope {
            document: "fixture".into(),
            page: 0,
        };
        let id = "pdf-preview-previous-fixture";
        let original = Task {
            id: id.into(),
            scope: scope.clone(),
            source_sha: "a".repeat(64),
            outcome: Some(Ok(json!({"page":0,"pages":1,"image":"fictional"}))),
        };
        *TASK.lock().unwrap() = Some(original);
        let receipt = replay_admission(id, &scope).unwrap().unwrap();
        let result = poll_scoped(id, Some(&scope)).unwrap();
        crate::task_slot::reject_next_launch_for_test();
        assert_eq!(
            start_scoped("pdf-preview-new-fixture".into(), scope.clone(), Vec::new()).unwrap_err(),
            "PDF preview could not start"
        );
        assert_eq!(replay_admission(id, &scope).unwrap().unwrap(), receipt);
        assert_eq!(poll_scoped(id, Some(&scope)).unwrap(), result);
        assert!(replay_admission("pdf-preview-new-fixture", &scope)
            .unwrap()
            .is_none());
        *TASK.lock().unwrap() = None;
    }

    use std::time::{Duration, Instant};

    #[test]
    fn exact_preview_scope_and_inner_page_precede_result() {
        let _guard = TEST_LOCK.lock().unwrap();
        let mut ws = waypoint_workspace::Workspace::in_memory().unwrap();
        let nonce = "b-0123456789abcdef0123456789abcdef";
        let id = format!("{ADMISSION_PREFIX}{nonce}");
        let scope = Scope {
            document: "fictional-pdf".into(),
            page: 1,
        };
        *TASK.lock().unwrap() = Some(Task {
            id: id.clone(),
            scope: scope.clone(),
            source_sha: "a".repeat(64),
            outcome: None,
        });
        let call = |ws: &mut waypoint_workspace::Workspace, route: &str, body: &Value| {
            crate::history_answer_source_browser_tests::call_path(ws, &mut None, body, route)
        };
        let start = json!({"id":scope.document,"page":scope.page,"request_id":nonce});
        let status = json!({"task_id":id,"document_id":scope.document,"page":scope.page});
        let (outcome, admitted) = call(&mut ws, "/api/documents/preview-start", &start);
        outcome.unwrap();
        assert_eq!(admitted["document_id"], scope.document);
        assert_eq!(admitted["page_index"], 1);
        for (key, value) in [("document_id", json!("other")), ("page", json!(0))] {
            let mut wrong = status.clone();
            wrong[key] = value.clone();
            assert!(call(&mut ws, "/api/documents/preview-status", &wrong)
                .0
                .unwrap_err()
                .contains("original document and page"));
            let mut wrong_start = start.clone();
            wrong_start[if key == "document_id" { "id" } else { key }] = value;
            assert!(call(&mut ws, "/api/documents/preview-start", &wrong_start)
                .0
                .unwrap_err()
                .contains("original document and page"));
        }
        let rendered = json!({"page":1,"pages":2,"image":"iVBORfictional"});
        TASK.lock().unwrap().as_mut().unwrap().outcome = Some(Ok(rendered.clone()));
        let (outcome, complete) = call(&mut ws, "/api/documents/preview-status", &status);
        outcome.unwrap();
        assert_eq!(complete["page"], rendered);
        assert_eq!(
            call(&mut ws, "/api/documents/preview-start", &start).1,
            admitted
        );
        assert_eq!(
            call(&mut ws, "/api/documents/preview-status", &status).1,
            complete
        );
        TASK.lock().unwrap().as_mut().unwrap().outcome =
            Some(Ok(json!({"page":0,"pages":2,"image":"iVBORfictional"})));
        let failed = poll_scoped(&id, Some(&scope)).unwrap();
        assert_eq!(failed["status"], "failed");
        assert!(failed.get("page").is_none());
        *TASK.lock().unwrap() = None;
    }

    #[test]
    fn terminal_preview_replays_until_replaced() {
        let _guard = TEST_LOCK.lock().unwrap();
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
