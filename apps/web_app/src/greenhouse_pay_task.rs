use crate::{
    public_check::{self, State},
    request_error::RequestError,
    saved_listing_evidence,
};
use serde_json::{json, Value};
use std::sync::{mpsc, Arc, Mutex};
use waypoint_domain::compensation::GreenhousePay;
use waypoint_workspace::{greenhouse_pay::Check, Workspace};

type Observation = Result<(i64, GreenhousePay), String>;

struct Task {
    id: String,
    request_id: Option<String>,
    check: Arc<Check>,
    state: State<Observation>,
}

static TASK: Mutex<Option<Task>> = Mutex::new(None);

/// Returns the task ID for the displayed saved posting in `body`.
/// A repeated request ID for the same posting reuses its retained admission.
///
/// # Errors
/// Returns a request error for a changed posting, an invalid request, a busy
/// worker or a workspace that cannot reserve a new check.
pub fn start(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    start_with_fetch(ws, body, Check::fetch)
}

fn start_with_fetch(
    ws: &Workspace,
    body: &Value,
    fetch: impl FnOnce(&Check) -> Result<GreenhousePay, String> + Send + 'static,
) -> Result<Value, RequestError> {
    let request_id = public_check::request_id(body)?;
    let job = saved_listing_evidence::selected(ws, body, true)?;
    let mut slot = TASK
        .lock()
        .map_err(|_| "Greenhouse pay checks are unavailable")?;
    if let Some(task) = slot
        .as_ref()
        .filter(|task| request_id.is_some() && task.request_id.as_deref() == request_id)
    {
        if !task.check.covers_saved_listing(&job) {
            return Err(RequestError::ListingChanged);
        }
        return Ok(task.admission());
    }
    if slot
        .as_ref()
        .is_some_and(|t| !matches!(t.state, State::Complete(_)))
    {
        return Err("A Greenhouse pay check is already running".into());
    }
    let id = crate::random_id()?;
    let check = Arc::new(
        ws.begin_greenhouse_pay(job, id.clone())?
            .ok_or(RequestError::ListingChanged)?,
    );
    let worker = check.clone();
    let (result, pending) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name("greenhouse-posting-pay".into())
        .spawn(move || {
            let _ = result.send(fetch(&worker).map(|pay| (crate::now(), pay)));
        })
        .map_err(|_| "Could not start the Greenhouse pay check")?;
    let task = Task {
        id,
        request_id: request_id.map(str::to_owned),
        check,
        state: State::Fetching(pending),
    };
    let response = task.admission();
    *slot = Some(task);
    Ok(response)
}

/// Collects available saved pay-check evidence for the exact task and returns its current status.
/// Workspace contention leaves the task pending.
///
/// # Errors
/// Reports unavailable or unknown task or noncontention collection failure.
pub fn poll(ws: &Workspace, id: &str) -> Result<Value, RequestError> {
    let mut slot = TASK
        .lock()
        .map_err(|_| "Greenhouse pay checks are unavailable")?;
    let task = slot
        .as_mut()
        .filter(|t| t.id == id)
        .ok_or("Greenhouse pay check not found")?;
    match task.collect(ws) {
        Ok(()) | Err(RequestError::WorkspaceBusy) => {}
        Err(error) => return Err(error),
    }
    Ok(task.state.status())
}

/// Collects available evidence from the retained pay check into the workspace if present.
///
/// # Errors
/// Reports unavailable task state or collection failure.
pub fn collect_background(ws: &Workspace) -> Result<(), RequestError> {
    if let Some(task) = TASK
        .lock()
        .map_err(|_| "Greenhouse pay checks are unavailable")?
        .as_mut()
    {
        task.collect(ws)?;
    }
    Ok(())
}

impl Task {
    fn admission(&self) -> Value {
        json!({"task_id":self.id})
    }

    fn collect(&mut self, ws: &Workspace) -> Result<(), RequestError> {
        self.state.collect(
            "The Greenhouse pay check stopped before returning a report",
            |result| match result {
                Ok((checked_at, pay)) => {
                    if ws.record_greenhouse_pay(&self.check, *checked_at, pay)? {
                        Ok(json!({"status":"complete"}))
                    } else {
                        Ok(json!({"status":"changed"}))
                    }
                }
                Err(message) => Ok(json!({"status":"failed","error":message})),
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn selected_pay_reopens_after_a_closed_tab_and_keeps_last_success_on_outage() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let folder = tempfile::tempdir().unwrap();
        let mut ws = Workspace::open(folder.path()).unwrap();
        let url = "https://boards.greenhouse.io/fixture/jobs/19";
        let added = crate::manual_job::add(
            &mut ws,
            &json!({"url":url,"title":"Engineer","employer":"Fixture Co"}),
            10,
        )
        .unwrap();
        let expected = json!({"title":"Engineer","employer":"Fixture Co","source":"greenhouse","canonical_url":url,"content_hash":null});
        let body =
            json!({"id":added["id"],"expected_listing":expected,"request_id":"a".repeat(32)});
        let initial = saved_listing_evidence::read(&ws, &body).unwrap();
        assert_eq!(initial["greenhouse_pay_supported"], true);
        assert!(initial["greenhouse_pay"].is_null());
        assert!(
            start_with_fetch(&ws, &json!({"id":added["id"]}), |_| panic!(
                "missing displayed job"
            ))
            .is_err()
        );
        let mut stale = body.clone();
        stale["expected_listing"]["employer"] = "Elsewhere".into();
        assert!(matches!(
            start_with_fetch(&ws, &stale, |_| panic!("stale job")),
            Err(RequestError::ListingChanged)
        ));
        let (release, wait) = mpsc::channel();
        let calls = Arc::new(AtomicUsize::new(0));
        let worker_calls = calls.clone();
        let start=start_with_fetch(&ws,&body,move |check| {
            worker_calls.fetch_add(1, Ordering::SeqCst);
            wait.recv_timeout(Duration::from_secs(3)).unwrap();
            check.parse(br#"{"id":19,"title":"Engineer","company_name":"Fixture Co","absolute_url":"https://boards.greenhouse.io/fixture/jobs/19","pay_input_ranges":[{"title":"Base salary","currency_type":"USD","min_cents":10555555}]}"#)
        }).unwrap();
        let task = start["task_id"].as_str().unwrap();
        assert_eq!(poll(&ws, task).unwrap()["status"], "running");
        let replay = |ws: &Workspace, body: &Value| {
            start_with_fetch(ws, body, |_| panic!("admission can never fetch again"))
        };
        assert_eq!(replay(&ws, &body).unwrap(), start);
        let mut next = body.clone();
        next["request_id"] = "b".repeat(32).into();
        assert!(replay(&ws, &next).is_err());
        release.send(()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            collect_background(&ws).unwrap();
            if !saved_listing_evidence::read(&ws, &body).unwrap()["greenhouse_pay"].is_null() {
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(replay(&ws, &body).unwrap(), start);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        let other_url = "https://boards.greenhouse.io/fixture/jobs/20";
        let other = crate::manual_job::add(
            &mut ws,
            &json!({"url":other_url,"title":"Engineer","employer":"Fixture Co"}),
            11,
        )
        .unwrap();
        let mut wrong_job = body.clone();
        wrong_job["id"] = other["id"].clone();
        wrong_job["expected_listing"]["canonical_url"] = other_url.into();
        assert!(matches!(
            replay(&ws, &wrong_job),
            Err(RequestError::ListingChanged)
        ));
        drop(ws);
        let reopened = Workspace::open(folder.path()).unwrap();
        let before =
            saved_listing_evidence::read(&reopened, &body).unwrap()["greenhouse_pay"].clone();
        assert_eq!(before["pay"]["ranges"][0]["minimum_cents"], "10555555");
        let retry =
            start_with_fetch(&reopened, &next, |_| Err("Publisher is unavailable".into())).unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            let report = poll(&reopened, retry["task_id"].as_str().unwrap()).unwrap();
            if report["status"] != "running" {
                assert_eq!(
                    report,
                    json!({"status":"failed","error":"Publisher is unavailable"})
                );
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            saved_listing_evidence::read(&reopened, &body).unwrap()["greenhouse_pay"],
            before
        );
    }
}
