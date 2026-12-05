//! Own the public check while the workspace continues answering local requests.
use crate::{public_check::State, request_error::RequestError};
use serde_json::{json, Value};
use std::sync::{mpsc, Arc, Mutex};
use waypoint_connectors::jobicy_status::Report;
use waypoint_domain::JobIdentityId;
use waypoint_workspace::{
    jobicy_status::{Check, JobicyResponseError},
    Workspace,
};

type Observation = Result<Report, JobicyResponseError>;

struct Task {
    id: String,
    job: JobIdentityId,
    request_id: Option<String>,
    check: Arc<Check>,
    state: State<Observation>,
}

static TASK: Mutex<Option<Task>> = Mutex::new(None);

/// Starts a status batch for `job` or replays its admission for `request_id`.
/// The replay returns the same task and listing count without reserving another fetch.
///
/// # Errors
/// Returns a request error when the listing changed, the worker is busy or
/// the workspace cannot plan and reserve a new check.
pub fn start(
    ws: &mut Workspace,
    job: &JobIdentityId,
    request_id: Option<&str>,
) -> Result<Value, RequestError> {
    start_with_fetch(ws, job, request_id, Check::fetch)
}

fn start_with_fetch(
    ws: &mut Workspace,
    job: &JobIdentityId,
    request_id: Option<&str>,
    fetch: impl FnOnce(&Check) -> Observation + Send + 'static,
) -> Result<Value, RequestError> {
    let mut slot = TASK
        .lock()
        .map_err(|_| "Jobicy availability checks are unavailable")?;
    if let Some(task) = slot
        .as_ref()
        .filter(|task| request_id.is_some() && task.request_id.as_deref() == request_id)
    {
        if &task.job != job
            || !ws
                .job(job)?
                .is_some_and(|saved| task.check.covers_saved_listing(&saved))
        {
            return Err("The saved listing for this Jobicy check changed. Refresh jobs before checking again.".into());
        }
        return Ok(task.admission());
    }
    if slot
        .as_ref()
        .is_some_and(|task| !matches!(task.state, State::Complete(_)))
    {
        return Err("A Jobicy availability check is already running".into());
    }
    let check = Arc::new(ws.plan_jobicy_check(job)?);
    let id = crate::random_id()?;
    let (result, pending) = mpsc::sync_channel(1);
    let (admit, admitted) = mpsc::sync_channel(1);
    let worker_check = check.clone();
    std::thread::Builder::new()
        .name("jobicy-status".into())
        .spawn(move || {
            if admitted.recv().is_ok() {
                let _ = result.send(fetch(&worker_check));
            }
        })
        .map_err(|_| "Could not start the Jobicy availability check")?;
    if !ws.reserve_jobicy_status_fetch(crate::now())? {
        return Err(
            "Jobicy availability can be checked once per hour or after its requested retry time"
                .into(),
        );
    }
    admit
        .send(())
        .map_err(|_| "Jobicy availability check stopped before it could start")?;
    let task = Task {
        id,
        job: job.clone(),
        request_id: request_id.map(str::to_owned),
        check,
        state: State::Fetching(pending),
    };
    let response = task.admission();
    *slot = Some(task);
    Ok(response)
}

/// Collects the retained Jobicy availability observation for the exact task into the workspace and
/// returns its status.
///
/// # Errors
/// Reports unavailable or unknown task or workspace collection failure.
pub fn poll(ws: &mut Workspace, id: &str) -> Result<Value, RequestError> {
    let mut slot = TASK
        .lock()
        .map_err(|_| "Jobicy availability checks are unavailable")?;
    let task = slot
        .as_mut()
        .filter(|task| task.id == id)
        .ok_or("Jobicy availability check not found")?;
    task.collect(ws)?;
    Ok(task.state.status())
}

/// Collects available Jobicy evidence for the retained task into the workspace if present.
///
/// # Errors
/// Reports unavailable state or collection failure.
pub fn collect_background(ws: &mut Workspace) -> Result<(), RequestError> {
    if let Some(task) = TASK
        .lock()
        .map_err(|_| "Jobicy availability checks are unavailable")?
        .as_mut()
    {
        task.collect(ws)?;
    }
    Ok(())
}

impl Task {
    fn admission(&self) -> Value {
        json!({"task_id":self.id,"listings":self.check.listing_count()})
    }

    fn collect(&mut self, ws: &mut Workspace) -> Result<(), RequestError> {
        self.state.collect("The Jobicy check stopped before returning a report", |report| {
            match report {
                Ok(report) => ws.record_jobicy_check(&self.check, report).map(|updated| json!({
                    "status":"complete", "updated":updated, "listings":self.check.listing_count(),
                })),
                Err(error) => {
                    let advice = error.retry_after;
                    let deferred = advice.map(|value| {
                        let retry = crate::web_search::retry_deadline(Some(value), std::time::SystemTime::now());
                        ws.defer_jobicy_requests(retry)
                    }).transpose();
                    deferred.map(|_| json!({"status":"failed", "error":error.message}))
                }
            }.map_err(RequestError::from)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_statuses_reopen_without_changing_the_application_stage() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let directory = tempfile::tempdir().unwrap();
        let mut ws = Workspace::open(directory.path()).unwrap();
        let mut jobs = Vec::new();
        for id in [21, 33, 54] {
            let saved = crate::manual_job::add(&mut ws, &json!({
                "url":format!("https://jobicy.com/jobs/{id}-fictional"),
                "title":format!("Fictional role {id}"),"employer":"Fictional company",
                "requisition_id":"Unrelated internal code","description":"Fictional description",
            }), 10).unwrap();
            jobs.push(JobIdentityId::new(saved["id"].as_str().unwrap()).unwrap());
        }
        ws.set_state(&jobs[0], waypoint_domain::ApplicationState::Shortlisted)
            .unwrap();
        let wrong = JobIdentityId::new("missing").unwrap();
        assert!(start_with_fetch(&mut ws, &wrong, None, |_| panic!(
            "a missing job never starts a fetch"
        ))
        .is_err());
        let calls = Arc::new(AtomicUsize::new(0));
        let worker_calls = calls.clone();
        let request_id = "a".repeat(32);
        let started = start_with_fetch(&mut ws, &jobs[0], Some(&request_id), move |check| {
            worker_calls.fetch_add(1, Ordering::SeqCst);
            check.parse(br#"{"success":true,"statusCode":200,"checkedAt":"2026-12-02T07:50:29+00:00",
                "count":3,"jobs":[{"id":21,"status":"closed"},{"id":33,"status":"unknown"},{"id":54,"status":"active"}]}"#)
        }).unwrap();
        let replay = |ws: &mut Workspace, job| {
            start_with_fetch(ws, job, Some(&request_id), |_| {
                panic!("a duplicate admission never starts another fetch")
            })
        };
        assert_eq!(replay(&mut ws, &jobs[0]).unwrap(), started);
        assert!(replay(&mut ws, &jobs[1]).is_err());
        assert_eq!(started["listings"], 3);
        let task = started["task_id"].as_str().unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        loop {
            collect_background(&mut ws).unwrap();
            let result = poll(&mut ws, task).unwrap();
            if result["status"] != "running" {
                assert_eq!(
                    result,
                    json!({"status":"complete","listings":3,"updated":3})
                );
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(replay(&mut ws, &jobs[0]).unwrap(), started);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        drop(ws);

        let mut reopened = Workspace::open(directory.path()).unwrap();
        let mut reply = Vec::new();
        crate::serve_request(
            &mut reply,
            crate::http_server::Request {
                method: "GET".into(),
                path: "/api/state".into(),
                filename: String::new(),
                body: Vec::new(),
            },
            &mut reopened,
            &mut None,
            None,
        )
        .unwrap();
        let body = String::from_utf8(reply).unwrap();
        let state: Value = serde_json::from_str(body.split_once("\r\n\r\n").unwrap().1).unwrap();
        let rows = state["jobs"].as_array().unwrap();
        assert_eq!(rows.len(), 3);
        for (index, status) in ["closed", "unknown", "open"].into_iter().enumerate() {
            let row = rows
                .iter()
                .find(|row| row["job"]["id"] == jobs[index].as_str())
                .unwrap();
            assert_eq!(row["jobicy_status"]["status"], status);
            assert_eq!(row["jobicy_status_supported"], true);
            assert_eq!(
                row["job"]["state"],
                if index == 0 {
                    "shortlisted"
                } else {
                    "discovered"
                }
            );
            assert!(row.get("archived").is_none());
            assert!(row["job"]["last_seen"].is_null());
        }
        assert!(start_with_fetch(&mut reopened, &jobs[1], None, |_| panic!(
            "the reservation survived restart"
        ))
        .is_err());
    }
}
