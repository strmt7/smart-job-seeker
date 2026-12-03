use crate::{public_check::State, request_error::RequestError, saved_listing_evidence};
use serde_json::{json, Value};
use std::sync::{mpsc, Arc, Mutex};
use waypoint_domain::compensation::GreenhousePay;
use waypoint_workspace::{greenhouse_pay::Check, Workspace};

type Observation = Result<(i64, GreenhousePay), String>;

struct Task {
    id: String,
    check: Arc<Check>,
    state: State<Observation>,
}

static TASK: Mutex<Option<Task>> = Mutex::new(None);

pub fn start(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    start_with_fetch(ws, body, Check::fetch)
}

fn start_with_fetch(
    ws: &Workspace,
    body: &Value,
    fetch: impl FnOnce(&Check) -> Result<GreenhousePay, String> + Send + 'static,
) -> Result<Value, RequestError> {
    let job = saved_listing_evidence::selected(ws, body, true)?;
    let mut slot = TASK
        .lock()
        .map_err(|_| "Greenhouse pay checks are unavailable")?;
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
    *slot = Some(Task {
        id: id.clone(),
        check,
        state: State::Fetching(pending),
    });
    Ok(json!({"task_id":id}))
}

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
        let body = json!({"id":added["id"],"expected_listing":expected});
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
        let start=start_with_fetch(&ws,&body,move |check| {
            wait.recv_timeout(Duration::from_secs(3)).unwrap();
            check.parse(br#"{"id":19,"title":"Engineer","company_name":"Fixture Co","absolute_url":"https://boards.greenhouse.io/fixture/jobs/19","pay_input_ranges":[{"title":"Base salary","currency_type":"USD","min_cents":10555555}]}"#)
        }).unwrap();
        let task = start["task_id"].as_str().unwrap();
        assert_eq!(poll(&ws, task).unwrap()["status"], "running");
        assert!(start_with_fetch(&ws, &body, |_| panic!("duplicate check")).is_err());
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
        drop(ws);
        let reopened = Workspace::open(folder.path()).unwrap();
        let before =
            saved_listing_evidence::read(&reopened, &body).unwrap()["greenhouse_pay"].clone();
        assert_eq!(before["pay"]["ranges"][0]["minimum_cents"], "10555555");
        let retry =
            start_with_fetch(&reopened, &body, |_| Err("Publisher is unavailable".into())).unwrap();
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
