//! One background extraction task; no document content is persisted here.
use serde_json::{json, Value};
use std::sync::Mutex;
use std::time::{Duration, Instant};
pub(crate) const ADMISSION_PREFIX: &str = "document-extract-";

/// Exact saved document and normalized extraction mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    pub(crate) document: String,
    pub(crate) layout: bool,
}

impl Scope {
    fn mode(&self) -> &'static str {
        if self.layout {
            "layout"
        } else {
            "normal"
        }
    }
}

struct Task {
    id: String,
    scope: Scope,
    name: String,
    source_sha: String,
    outcome: Option<Result<(String, Option<Value>), String>>,
    completed: Option<Instant>,
    collected: bool,
}
impl Task {
    fn attach(&self, mut value: Value) -> Value {
        if self.id.starts_with(ADMISSION_PREFIX) {
            value["task_id"] = json!(self.id);
            value["document_id"] = json!(self.scope.document);
            value["mode"] = json!(self.scope.mode());
            value["source_sha256"] = json!(self.source_sha);
            value["name"] = json!(self.name);
        }
        value
    }
    fn admission(&self) -> Value {
        self.attach(json!({"task_id":self.id,"id":self.scope.document,"name":self.name}))
    }
    fn check_scope(&self, scope: Option<&Scope>) -> Result<(), String> {
        if scope.is_some_and(|scope| scope != &self.scope)
            || self.id.starts_with(ADMISSION_PREFIX) && scope.is_none()
        {
            return Err("Extraction does not match the original document and mode".into());
        }
        Ok(())
    }
}

static TASK: Mutex<Option<Task>> = Mutex::new(None);
const RETENTION: Duration = Duration::from_secs(60);
#[cfg(test)]
static TEST_LOCK: Mutex<()> = Mutex::new(());

fn expire_completed(task: &mut Option<Task>) {
    if task
        .as_ref()
        .and_then(|t| t.completed)
        .is_some_and(|at| at.elapsed() >= RETENTION)
    {
        *task = None;
    }
}

/// Parses the optional mode from a request. Returns whether to preserve layout.
pub fn layout_mode(value: Option<&Value>) -> Result<bool, String> {
    match value {
        None => Ok(false),
        Some(Value::String(mode)) if mode == "normal" => Ok(false),
        Some(Value::String(mode)) if mode == "layout" => Ok(true),
        _ => Err("Invalid document extraction mode".into()),
    }
}

/// Replays an active or retained extraction before reading the saved source.
/// Returns None if the task no longer exists.
/// # Errors
/// Refuses a changed document or extraction mode.
pub(crate) fn replay_admission(id: &str, scope: &Scope) -> Result<Option<Value>, String> {
    let mut tasks = TASK
        .lock()
        .map_err(|_| "Extraction task state unavailable")?;
    expire_completed(&mut tasks);
    let Some(task) = tasks.as_ref().filter(|task| task.id == id) else {
        return Ok(None);
    };
    task.check_scope(Some(scope))?;
    Ok(Some(task.admission()))
}

/// Starts extracting `bytes` for `id`, using the saved `name` to select a reader.
/// Layout mode is available for PDF files.
///
/// # Errors
/// Rejects unsupported layout requests, an occupied worker or failed thread creation.
pub(crate) fn start_scoped(
    id: String,
    scope: Scope,
    name: String,
    bytes: Vec<u8>,
) -> Result<Value, String> {
    let layout = scope.layout;
    if layout && !name.to_ascii_lowercase().ends_with(".pdf") {
        return Err("Layout text review requires a PDF".into());
    }
    let mut task = TASK
        .lock()
        .map_err(|_| "Extraction task state unavailable")?;
    expire_completed(&mut task);
    if task.as_ref().is_some_and(|t| !t.collected) {
        return Err("A document extraction is running or its result is awaiting collection; uncollected results expire after 60 seconds".into());
    }
    let registered = Task {
        id: id.clone(),
        scope,
        name: name.clone(),
        source_sha: waypoint_domain::sha256_hex(&bytes),
        outcome: None,
        completed: None,
        collected: false,
    };
    let admitted = registered.admission();
    crate::task_slot::spawn(&mut task, registered, "document-extract", move || {
        let outcome = std::panic::catch_unwind(|| {
            if layout {
                crate::pdf_extract::extract_layout_with_coverage(&bytes)
                    .map(|(text, coverage)| (text, Some(coverage)))
            } else {
                crate::document_extract::extract_for_review(&name, &bytes)
            }
        })
        .unwrap_or_else(|_| Err("Document extraction stopped unexpectedly".into()));
        if let Ok(mut task) = TASK.lock() {
            if let Some(task) = task.as_mut() {
                if task.id == id {
                    task.outcome = Some(outcome);
                    task.completed = Some(Instant::now());
                }
            }
        }
    })
    .map_err(|_| "Document extraction could not start")?;
    Ok(admitted)
}
/// Returns the running or completed state for `id`. Reading the terminal state
/// allows the worker to accept the next task while this result remains replayable.
///
/// # Errors
/// Returns an error if the task was replaced, expired or unavailable.
pub(crate) fn poll_scoped(id: &str, scope: Option<&Scope>) -> Result<Value, String> {
    let mut tasks = TASK
        .lock()
        .map_err(|_| "Extraction task state unavailable")?;
    expire_completed(&mut tasks);
    let task = tasks
        .as_mut()
        .filter(|task| task.id == id)
        .ok_or("Extraction task not found")?;
    task.check_scope(scope)?;
    let value = match &task.outcome {
        None => json!({"status":"running"}),
        Some(Ok((text, coverage))) => {
            task.collected = true;
            json!({"status":"complete","text":text,"coverage":coverage})
        }
        Some(Err(error)) => {
            task.collected = true;
            json!({"status":"failed","error":error})
        }
    };
    Ok(task.attach(value))
}

#[cfg(test)]
fn start(id: String, name: String, bytes: Vec<u8>, layout: bool) -> Result<Value, String> {
    start_scoped(
        id,
        Scope {
            document: String::new(),
            layout,
        },
        name,
        bytes,
    )
}
#[cfg(test)]
fn poll(id: &str) -> Result<Value, String> {
    poll_scoped(id, None)
}

#[cfg(test)]
mod tests {
    #[test]
    fn failed_extraction_worker_launch_keeps_collected_receipt() {
        use super::*;
        let _guard = TEST_LOCK.lock().unwrap();
        let scope = Scope {
            document: "fixture".into(),
            layout: false,
        };
        let id = "document-extract-previous-fixture";
        *TASK.lock().unwrap() = Some(Task {
            id: id.into(),
            scope: scope.clone(),
            name: "Fictional.txt".into(),
            source_sha: "b".repeat(64),
            outcome: Some(Ok(("Fictional text".into(), None))),
            completed: Some(Instant::now()),
            collected: true,
        });
        let receipt = replay_admission(id, &scope).unwrap().unwrap();
        let result = poll_scoped(id, Some(&scope)).unwrap();
        crate::task_slot::reject_next_launch_for_test();
        assert_eq!(
            start_scoped(
                "document-extract-new-fixture".into(),
                scope.clone(),
                "Fictional.txt".into(),
                Vec::new()
            )
            .unwrap_err(),
            "Document extraction could not start"
        );
        assert_eq!(replay_admission(id, &scope).unwrap().unwrap(), receipt);
        assert_eq!(poll_scoped(id, Some(&scope)).unwrap(), result);
        assert!(replay_admission("document-extract-new-fixture", &scope)
            .unwrap()
            .is_none());
        *TASK.lock().unwrap() = None;
    }

    #[test]
    fn extraction_modes_are_explicit_and_layout_requires_pdf() {
        assert!(!super::layout_mode(None).unwrap());
        assert!(!super::layout_mode(Some(&serde_json::json!("normal"))).unwrap());
        assert!(super::layout_mode(Some(&serde_json::json!("layout"))).unwrap());
        for value in [
            serde_json::json!(true),
            serde_json::json!(null),
            serde_json::json!("unknown"),
        ] {
            assert!(super::layout_mode(Some(&value)).is_err());
        }
        assert!(super::start(
            "invalid".into(),
            "cv.docx".into(),
            b"fictional".to_vec(),
            true
        )
        .is_err());
    }
    #[test]
    #[ignore = "requires an explicitly configured local pypdf runtime"]
    fn background_pdf_extraction_reports_unreadable_pages() {
        let _guard = super::TEST_LOCK.lock().unwrap();
        super::start(
            "partial-fixture".into(),
            "cv.pdf".into(),
            include_bytes!("../tests/fictional-image-page.pdf").to_vec(),
            false,
        )
        .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            let result = super::poll("partial-fixture").unwrap();
            if result["status"] != "running" {
                assert_eq!(result["status"], "complete", "{result}");
                assert_eq!(
                    result["coverage"]["pages_without_selectable_text"],
                    serde_json::json!([2])
                );
                assert!(result["text"].as_str().is_some_and(|text| !text.is_empty()));
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    #[test]
    fn exact_extraction_scope_precedes_collection_and_source_read() {
        use super::*;
        let _guard = TEST_LOCK.lock().unwrap();
        let mut ws = waypoint_workspace::Workspace::in_memory().unwrap();
        let nonce = "b-0123456789abcdef0123456789abcdef";
        let id = format!("{ADMISSION_PREFIX}{nonce}");
        let scope = Scope {
            document: "fictional-pdf".into(),
            layout: true,
        };
        *TASK.lock().unwrap() = Some(Task {
            id: id.clone(),
            scope: scope.clone(),
            name: "Fictional.pdf".into(),
            source_sha: "a".repeat(64),
            outcome: None,
            completed: None,
            collected: false,
        });
        let call = |ws: &mut waypoint_workspace::Workspace, route: &str, body: &Value| {
            crate::history_answer_source_browser_tests::call_path(ws, &mut None, body, route)
        };
        let start = json!({"id":scope.document,"mode":"layout","request_id":nonce});
        let status = json!({"task_id":id,"document_id":scope.document,"mode":"layout"});
        let (outcome, admitted) = call(&mut ws, "/api/documents/extract-start", &start);
        outcome.unwrap();
        assert_eq!(admitted["document_id"], scope.document);
        assert_eq!(admitted["source_sha256"], "a".repeat(64));
        assert_eq!(
            call(&mut ws, "/api/documents/extract-status", &status).1["status"],
            "running"
        );
        for (key, value) in [("document_id", "other"), ("mode", "normal")] {
            let mut wrong = status.clone();
            wrong[key] = json!(value);
            assert!(call(&mut ws, "/api/documents/extract-status", &wrong)
                .0
                .unwrap_err()
                .contains("original document and mode"));
            let mut wrong_start = start.clone();
            wrong_start[if key == "document_id" { "id" } else { key }] = json!(value);
            assert!(call(&mut ws, "/api/documents/extract-start", &wrong_start)
                .0
                .unwrap_err()
                .contains("original document and mode"));
        }
        {
            let mut state = TASK.lock().unwrap();
            let task = state.as_mut().unwrap();
            task.outcome = Some(Ok((
                "Exact fictional text".into(),
                Some(json!({"pages":2})),
            )));
            task.completed = Some(Instant::now());
        }
        let mut wrong = status.clone();
        wrong["mode"] = json!("normal");
        assert!(call(&mut ws, "/api/documents/extract-status", &wrong)
            .0
            .is_err());
        assert!(!TASK.lock().unwrap().as_ref().unwrap().collected);
        let (outcome, complete) = call(&mut ws, "/api/documents/extract-status", &status);
        outcome.unwrap();
        assert_eq!(complete["text"], "Exact fictional text");
        assert_eq!(complete["mode"], "layout");
        assert_eq!(
            call(&mut ws, "/api/documents/extract-start", &start).1,
            admitted
        );
        assert_eq!(
            call(&mut ws, "/api/documents/extract-status", &status).1,
            complete
        );
        assert!(TASK.lock().unwrap().as_ref().unwrap().collected);
        *TASK.lock().unwrap() = None;
    }

    #[test]
    fn background_extraction_returns_text() {
        let _guard = super::TEST_LOCK.lock().unwrap();
        super::start(
            "fixture".into(),
            "cv.txt".into(),
            b"Fictional qualifications".to_vec(),
            false,
        )
        .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while super::TASK
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .outcome
            .is_none()
        {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(super::start(
            "second".into(),
            "other.txt".into(),
            b"Other".to_vec(),
            false
        )
        .is_err());
        loop {
            let result = super::poll("fixture").unwrap();
            if result["status"] == "complete" {
                assert_eq!(result["text"], "Fictional qualifications");
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(
            super::poll("fixture").unwrap()["text"],
            "Fictional qualifications"
        );
        super::start(
            "second".into(),
            "other.txt".into(),
            b"Other".to_vec(),
            false,
        )
        .unwrap();
        assert!(super::poll("fixture").is_err());
        loop {
            let result = super::poll("second").unwrap();
            if result["status"] == "complete" {
                assert_eq!(result["text"], "Other");
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    #[test]
    fn completed_result_is_retained_until_collection_or_expiry() {
        let mut task = Some(super::Task {
            id: "first".into(),
            scope: super::Scope {
                document: "fixture".into(),
                layout: false,
            },
            name: "fixture.txt".into(),
            source_sha: "a".repeat(64),
            outcome: Some(Ok(("Fictional CV".into(), None))),
            completed: Some(std::time::Instant::now()),
            collected: false,
        });
        super::expire_completed(&mut task);
        assert_eq!(task.as_ref().unwrap().id, "first");
        task.as_mut().unwrap().completed = Some(std::time::Instant::now() - super::RETENTION);
        super::expire_completed(&mut task);
        assert!(task.is_none());
    }
}
