//! Own the public check while the workspace continues answering local requests.
use crate::request_error::RequestError;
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
    check: Arc<Check>,
    state: State,
}

enum State {
    Fetching(mpsc::Receiver<Observation>),
    Ready(Observation),
    Complete(Value),
}

static TASK: Mutex<Option<Task>> = Mutex::new(None);

pub fn start(ws: &mut Workspace, job: &JobIdentityId) -> Result<Value, RequestError> {
    start_with_fetch(ws, job, Check::fetch)
}

fn start_with_fetch(
    ws: &mut Workspace,
    job: &JobIdentityId,
    fetch: impl FnOnce(&Check) -> Observation + Send + 'static,
) -> Result<Value, RequestError> {
    let mut slot = TASK
        .lock()
        .map_err(|_| "Jobicy availability checks are unavailable")?;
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
    let response = json!({"task_id":id,"listings":check.listing_count()});
    *slot = Some(Task {
        id,
        check,
        state: State::Fetching(pending),
    });
    Ok(response)
}

pub fn poll(ws: &mut Workspace, id: &str) -> Result<Value, RequestError> {
    let mut slot = TASK
        .lock()
        .map_err(|_| "Jobicy availability checks are unavailable")?;
    let task = slot
        .as_mut()
        .filter(|task| task.id == id)
        .ok_or("Jobicy availability check not found")?;
    task.collect(ws)?;
    Ok(match &task.state {
        State::Complete(report) => report.clone(),
        _ => json!({"status":"running"}),
    })
}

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
    fn collect(&mut self, ws: &mut Workspace) -> Result<(), RequestError> {
        if let State::Fetching(pending) = &self.state {
            self.state = match pending.try_recv() {
                Ok(result) => State::Ready(result),
                Err(mpsc::TryRecvError::Empty) => return Ok(()),
                Err(mpsc::TryRecvError::Disconnected) => State::Complete(json!({
                    "status":"failed", "error":"The Jobicy check stopped before returning a report",
                })),
            };
        }
        if let State::Ready(report) = &self.state {
            let result = match report {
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
            };
            self.state = State::Complete(match result.map_err(RequestError::from) {
                Ok(result) => result,
                Err(RequestError::WorkspaceBusy) => return Err(RequestError::WorkspaceBusy),
                Err(error) => json!({"status":"failed", "error":error.to_string()}),
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_statuses_reopen_without_changing_the_application_stage() {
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
        assert!(start_with_fetch(&mut ws, &wrong, |_| panic!(
            "a missing job never starts a fetch"
        ))
        .is_err());
        let started = start_with_fetch(&mut ws, &jobs[0], |check| {
            check.parse(br#"{"success":true,"statusCode":200,"checkedAt":"2026-12-02T07:50:29+00:00",
                "count":3,"jobs":[{"id":21,"status":"closed"},{"id":33,"status":"unknown"},{"id":54,"status":"active"}]}"#)
        }).unwrap();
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
        assert!(start_with_fetch(&mut reopened, &jobs[1], |_| panic!(
            "the reservation survived restart"
        ))
        .is_err());
    }
}
