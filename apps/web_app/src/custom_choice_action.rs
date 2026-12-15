//! Runs one user-reviewed choice action on a background worker.
use crate::{form_preview, now, ReviewSession};
use serde_json::{json, Value};
use std::sync::{mpsc, Mutex};
use waypoint_domain::JobIdentityId;
use waypoint_workspace::Workspace;

pub(crate) const ADMISSION_PREFIX: &str = "form-choice-action-";

pub(crate) struct Scope<'a> {
    pub(crate) session: &'a str,
    pub(crate) selector: &'a str,
    pub(crate) option: Option<&'a str>,
    pub(crate) scroll: Option<bool>,
}

pub(crate) struct Binding {
    session: String,
    selector: String,
    option: Option<String>,
    scroll: Option<bool>,
    admission_digest: Option<String>,
}

impl Binding {
    fn check(&self, scope: Option<Scope<'_>>) -> Result<(), String> {
        let Some(scope) = scope else { return Ok(()) };
        if self.session == scope.session
            && self.selector == scope.selector
            && self.option.as_deref() == scope.option
            && self.scroll == scope.scroll
        {
            return Ok(());
        }
        Err(if scope.option.is_some() {
            "The choice action belongs to a different option, field or review"
        } else {
            "The choice action belongs to a different field, review or direction"
        }
        .into())
    }
}

struct Task {
    id: String,
    binding: Binding,
    job_id: JobIdentityId,
    inspection_id: String,
    revision: i64,
    rx: mpsc::Receiver<(ReviewSession, Value)>,
}
#[derive(Default)]
struct ActionState {
    active: Option<Task>,
    completed: Option<(String, Binding, Value)>,
}
static STATE: Mutex<ActionState> = Mutex::new(ActionState {
    active: None,
    completed: None,
});

/// Returns the original admission for an identical active or last completed action.
/// A conflicting ID or occupied slot fails before any new interaction.
pub(crate) fn replay_admission(id: &str, digest: &str) -> Result<Option<Value>, String> {
    let state = STATE.lock().map_err(|_| "Choice action unavailable")?;
    let binding = state
        .active
        .as_ref()
        .filter(|task| task.id == id)
        .map(|task| &task.binding)
        .or_else(|| {
            state
                .completed
                .as_ref()
                .filter(|(key, _, _)| key == id)
                .map(|(_, binding, _)| binding)
        });
    if let Some(binding) = binding {
        if binding.admission_digest.as_deref() != Some(digest) {
            return Err("Choice action request ID belongs to a different approval".into());
        }
        return Ok(Some(json!({"task_id":id})));
    }
    if state.active.is_some() {
        return Err("A choice action is already running".into());
    }
    Ok(None)
}

/// Returns whether a reviewed choice action is active; unavailable state is conservatively busy.
pub fn busy() -> bool {
    STATE
        .lock()
        .map(|state| state.active.is_some())
        .unwrap_or(true)
}

fn reason(id: &str) -> String {
    format!("Custom choice opening pending: {id}")
}

/// Records the exact choice-action pending reason for the saved job and returns its retained
/// revision.
///
/// # Errors
/// Reports persistence failure or missing retained reason.
pub fn begin_pending(ws: &Workspace, job: &JobIdentityId, id: &str) -> Result<i64, String> {
    let reason = reason(id);
    ws.mark_manual_review(job, &reason, now())
        .map_err(|error| error.to_string())?;
    ws.manual_review_reasons(job)
        .map_err(|error| error.to_string())?
        .into_iter()
        .find(|entry| entry.reason == reason)
        .map(|entry| entry.revision)
        .ok_or_else(|| "Pending choice action was not recorded".into())
}

/// Attempts to clear the exact choice pending reason at its saved revision. A nonmatching reason
/// is not an error.
///
/// # Errors
/// Reports workspace update failure.
pub fn finish_pending(
    ws: &Workspace,
    job: &JobIdentityId,
    id: &str,
    revision: i64,
) -> Result<(), String> {
    ws.clear_manual_review_reason(job, &reason(id), revision)
        .map_err(|error| error.to_string())?;
    Ok(())
}

/// Returns the active choice and inspection pending reasons for this saved job, or an empty list
/// when none match.
///
/// # Errors
/// Reports unavailable active state.
pub fn protected_reasons(job: &JobIdentityId) -> Result<Vec<String>, String> {
    let state = STATE.lock().map_err(|_| "Choice action unavailable")?;
    Ok(state
        .active
        .as_ref()
        .filter(|task| &task.job_id == job)
        .map_or_else(Vec::new, |task| {
            vec![
                reason(&task.id),
                crate::form_task::pending_reason(&task.inspection_id),
            ]
        }))
}

/// Returns the active choice task and session identity, or an inactive receipt. Does not start
/// work.
///
/// # Errors
/// Reports unavailable task state.
pub fn pending() -> Result<Value, String> {
    let state = STATE.lock().map_err(|_| "Choice action unavailable")?;
    Ok(state.active.as_ref().map_or_else(
        || json!({"active":false}),
        |task| json!({"active":true,"task_id":task.id,"session_id":task.binding.session}),
    ))
}

/// Transfers the reviewed session to the existing choice action worker with the supplied selector,
/// option/scroll scope, pending revision and optional admission digest. Returns the session on
/// admission failure.
///
/// # Errors
/// Rejects an occupied/unavailable slot or failed thread creation, returning the session without
/// executing the requested action.
pub fn start(
    id: String,
    session: ReviewSession,
    selector: String,
    option: Option<String>,
    scroll: Option<bool>,
    revision: i64,
    admission_digest: Option<String>,
) -> Result<(), (Box<ReviewSession>, String)> {
    let mut state = match STATE.lock() {
        Ok(task) => task,
        Err(_) => return Err((Box::new(session), "Choice action unavailable".into())),
    };
    if state.active.is_some() {
        return Err((
            Box::new(session),
            "A choice action is already running".into(),
        ));
    }
    let (tx, rx) = mpsc::channel();
    let task = Task {
        id: id.clone(),
        binding: Binding {
            session: session.id.clone(),
            selector: selector.clone(),
            option: option.clone(),
            scroll,
            admission_digest,
        },
        job_id: session.job_id.clone(),
        inspection_id: session.inspection_task_id.clone(),
        revision,
        rx,
    };
    let worker = crate::task_slot::spawn_with_input(
        session,
        "custom-choice-action",
        move |mut session| {
            let action = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                if let Some(down) = scroll {
                    session
                        .driver
                        .scroll_custom_choice_options(&selector, down)
                        .map(Some)
                } else if let Some(value) = option.as_deref() {
                    session
                        .driver
                        .select_custom_choice_option(&selector, value)
                        .map(|()| None)
                } else {
                    session.driver.open_custom_choice(&selector).map(Some)
                }
            }))
            .map_err(|_| "Choice opening stopped unexpectedly".to_string())
            .and_then(|result| result.map_err(|error| error.to_string()));
            let screenshot = session
                .driver
                .with_review_timeout(|driver| driver.screenshot_base64())
                .ok();
            let saved = match (&mut session.record, &screenshot) {
            (Some(record), Some(image)) => record.screenshot_with_name(image).and_then(|name| record.event(json!({"type":"custom_choice_action_result","time":now(),"selector":selector,"option":option,"scroll_down":scroll,"succeeded":action.is_ok(),"screenshot":format!("screenshots/{name}"),"note":"A new visual review is required before further action."}))).is_ok(),
            _ => false,
        };
            let check = session.completed_selectors.first().cloned().map(|first| {
                session.driver.with_review_timeout(|driver| {
                    form_preview::verify_completed_fields(
                        driver,
                        &session.preview,
                        &session.completed_selectors,
                        &first,
                    )
                })
            });
            let previous_verified = check.as_ref().is_none_or(|check| {
                check.selected_retained && check.failed_labels.is_empty() && check.unverified == 0
            }) && crate::verify_selected_choices_except(
                &mut session,
                option.as_ref().map(|_| selector.as_str()),
            )
            .is_ok();
            let attachments_verified = crate::choice_attachments_verified(&mut session);
            let previous_verified = previous_verified && attachments_verified;
            let result = match action {
                Ok(Some(choice)) => {
                    json!({"status":"complete","opened":scroll.is_none(),"scrolled":scroll.is_some(),"choice":choice,"screenshot":screenshot,"record_saved":saved,"previous_fields_verified":previous_verified,"attachments_verified":attachments_verified,"visual_review_required":true})
                }
                Ok(None) => {
                    json!({"status":"complete","selected":true,"option":option,"screenshot":screenshot,"record_saved":saved,"previous_fields_verified":previous_verified,"attachments_verified":attachments_verified,"visual_review_required":true})
                }
                Err(error) => {
                    json!({"status":"uncertain","opened":false,"error":error,"screenshot":screenshot,"record_saved":saved,"previous_fields_verified":previous_verified,"attachments_verified":attachments_verified,"visual_review_required":true})
                }
            };
            session.pending_choice_visual = Some((selector, id, revision, option));
            session
                .preview
                .manual_review
                .push(form_preview::POST_CHOICE_VISUAL_REQUIRED.into());
            session.created = std::time::Instant::now();
            let _ = tx.send((session, result));
        },
    );
    match worker {
        Ok(_) => {
            state.active = Some(task);
            Ok(())
        }
        Err((session, _)) => Err((
            Box::new(session),
            "Choice action could not start; inspect again".into(),
        )),
    }
}

pub(crate) enum Poll {
    Running,
    Complete(Box<ReviewSession>, Value, i64, Binding),
    Lost(JobIdentityId, i64, Binding),
    Cached(Value),
}

/// Collects the result for an action after matching any requested review, field and operation.
///
/// # Errors
/// Refuses unknown tasks, mismatched scopes and unavailable worker state.
pub(crate) fn poll(id: &str, scope: Option<Scope<'_>>) -> Result<Poll, String> {
    let mut state = STATE.lock().map_err(|_| "Choice action unavailable")?;
    let Some(active) = state.active.as_mut().filter(|task| task.id == id) else {
        let (_, binding, value) = state
            .completed
            .as_ref()
            .filter(|(key, _, _)| key == id)
            .ok_or("Choice action not found")?;
        binding.check(scope)?;
        return Ok(Poll::Cached(value.clone()));
    };
    active.binding.check(scope)?;
    match active.rx.try_recv() {
        Ok((session, result)) => {
            let active = state.active.take().expect("matched choice action");
            Ok(Poll::Complete(
                Box::new(session),
                result,
                active.revision,
                active.binding,
            ))
        }
        Err(mpsc::TryRecvError::Empty) => Ok(Poll::Running),
        Err(mpsc::TryRecvError::Disconnected) => {
            let active = state.active.take().expect("matched choice action");
            Ok(Poll::Lost(active.job_id, active.revision, active.binding))
        }
    }
}

/// Retains the supplied completion under the exact task and action binding for status recovery.
///
/// # Errors
/// Reports unavailable completion state.
pub(crate) fn remember(id: &str, binding: Binding, value: Value) -> Result<(), String> {
    STATE
        .lock()
        .map_err(|_| "Choice action unavailable")?
        .completed = Some((id.into(), binding, value));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use waypoint_applications::driver::BrowserDriver;
    use waypoint_domain::{ApplicationState, Sha256Digest};

    #[test]
    #[ignore = "starts one browser on a fictional form that clears an upload"]
    fn choice_action_reports_upload_cleared_by_page() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/waypoint_browser/tests/fixtures/form_choice_clears_upload.html");
        let url = url::Url::from_file_path(fixture.canonicalize().unwrap()).unwrap();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(url.as_str()).unwrap();
        let preview = form_preview::suggest_without_model(live, &json!({}), "fixture").unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::open(dir.path()).unwrap();
        let job = JobIdentityId::new("cleared-upload-fixture").unwrap();
        ws.import_job(waypoint_store::StoredJob {
            id: job.clone(),
            title: "Role".into(),
            employer: "Fixture".into(),
            location: String::new(),
            state: ApplicationState::Shortlisted,
            canonical_url: Some(url.to_string()),
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: false,
            source: "user_supplied_url".into(),
            requisition_id: None,
            posted_at: None,
        })
        .unwrap();
        let record =
            crate::attempt_record::AttemptRecord::start(&ws, &job, "cleared-upload", now())
                .unwrap()
                .unwrap();
        let staged = dir.path().join("staged.pdf");
        std::fs::write(&staged, b"fictional document").unwrap();
        driver.attach_local_file("#upload", &staged).unwrap();
        let mut session = ReviewSession {
            id: "upload-session".into(),
            job_id: job.clone(),
            inspection_task_id: "fixture".into(),
            navigation_task_id: None,
            rescan: None,
            inspection_pending_revision: 0,
            experience_revisions: vec![],
            url: url.to_string(),
            listing_binding: None,
            profile_digest: Sha256Digest::of(&json!({}).to_string()),
            preview,
            driver,
            created: std::time::Instant::now(),
            ttl: std::time::Duration::from_secs(120),
            filled: false,
            fill_attempted: false,
            completed_selectors: vec![],
            prior_sections: vec![],
            prior_sections_omitted: false,
            answer_drafts: Default::default(),
            visible: false,
            staged_files: vec![],
            attachments: vec![(
                "#upload".into(),
                staged,
                "upload-session".into(),
                waypoint_domain::sha256_hex(b"fictional document"),
            )],
            pending_choice_visual: None,
            selected_choices: vec![],
            last_visual_freshness_key: None,
            record: Some(record),
        };
        let (inventory, _) = crate::custom_choice_snapshot(&mut session.driver).unwrap();
        let selector = inventory
            .choices
            .iter()
            .find(|choice| choice.label == "Location")
            .unwrap()
            .selector
            .clone();
        start(
            "upload-choice".into(),
            session,
            selector,
            None,
            None,
            1,
            None,
        )
        .map_err(|(_, error)| error)
        .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut returned_session = None;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        loop {
            let body = json!({"task_id":"upload-choice"}).to_string();
            let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(client, "POST /api/form/custom-choice-action-status HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
            let (mut server, _) = listener.accept().unwrap();
            crate::serve(
                &mut server,
                &mut ws,
                &mut returned_session,
                "fixture-token",
                port,
            )
            .unwrap();
            drop(server);
            let mut response = String::new();
            client.read_to_string(&mut response).unwrap();
            let result: Value =
                serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
            if result["status"] == "running" {
                assert!(std::time::Instant::now() < deadline);
                std::thread::sleep(std::time::Duration::from_millis(50));
                continue;
            }
            assert_eq!(result["opened"], true, "{}", result["error"]);
            assert_eq!(result["attachments_verified"], false);
            assert_eq!(result["previous_fields_verified"], false);
            assert!(ws
                .manual_review_reasons(&job)
                .unwrap()
                .iter()
                .any(|reason| reason.reason
                    == "Previously attached files changed or could not be verified"));
            break;
        }
    }

    #[test]
    #[ignore = "starts one browser and opens only a fictional choice"]
    fn reviewed_open_is_recorded_one_use_and_recoverable() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/waypoint_browser/tests/fixtures/form_custom_choice_open.html");
        exercise_reviewed_choice(&fixture);
    }

    #[test]
    #[ignore = "starts one browser and reviews a fictional multi-reference choice"]
    fn reviewed_multi_reference_choice_is_recorded_and_recoverable() {
        let original = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/waypoint_browser/tests/fixtures/form_custom_choice_open.html");
        let html = std::fs::read_to_string(original).unwrap();
        assert_eq!(html.matches("aria-controls=\"locations\"").count(), 1);
        let html = html
            .replace(
                "aria-controls=\"locations\"",
                "aria-controls=\"location-help locations\"",
            )
            .replace(
                "<form onsubmit=",
                "<div id=\"location-help\">Choose a location.</div><form onsubmit=",
            );
        let dir = tempfile::tempdir().unwrap();
        let fixture = dir.path().join("choice.html");
        std::fs::write(&fixture, html).unwrap();
        exercise_reviewed_choice(&fixture);
    }

    fn exercise_reviewed_choice(fixture: &std::path::Path) {
        let open_nonce = format!(
            "b-{}",
            &Sha256Digest::of(&format!("open:{}", fixture.display())).as_str()[..32]
        );
        let select_nonce = format!(
            "b-{}",
            &Sha256Digest::of(&format!("select:{}", fixture.display())).as_str()[..32]
        );
        let url = url::Url::from_file_path(fixture.canonicalize().unwrap()).unwrap();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(url.as_str()).unwrap();
        let preview = form_preview::suggest_without_model(live, &json!({}), "fixture").unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::open(dir.path()).unwrap();
        let job = JobIdentityId::new("choice-fixture").unwrap();
        ws.import_job(waypoint_store::StoredJob {
            id: job.clone(),
            title: "Role".into(),
            employer: "Fixture".into(),
            location: String::new(),
            state: ApplicationState::Shortlisted,
            canonical_url: Some(url.to_string()),
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: false,
            source: "user_supplied_url".into(),
            requisition_id: None,
            posted_at: None,
        })
        .unwrap();
        let mut cursor = String::new();
        for _ in 0..16 {
            if !ws.duplicate_index_pending().unwrap() {
                break;
            }
            cursor = ws
                .index_next_duplicate_step(&cursor)
                .unwrap()
                .cursor
                .unwrap_or_default();
        }
        assert!(
            !ws.duplicate_index_pending().unwrap(),
            "fixture duplicate indexing did not settle"
        );
        let record =
            crate::attempt_record::AttemptRecord::start(&ws, &job, "choice-fixture", now())
                .unwrap()
                .unwrap();
        let mut session = Some(ReviewSession {
            id: "choice-session".into(),
            job_id: job.clone(),
            inspection_task_id: "fixture".into(),
            navigation_task_id: None,
            rescan: None,
            inspection_pending_revision: 0,
            experience_revisions: vec![],
            url: url.to_string(),
            listing_binding: None,
            profile_digest: Sha256Digest::of(&json!({}).to_string()),
            preview,
            driver,
            created: std::time::Instant::now(),
            ttl: std::time::Duration::from_secs(120),
            filled: false,
            fill_attempted: false,
            completed_selectors: vec![],
            prior_sections: vec![],
            prior_sections_omitted: false,
            answer_drafts: Default::default(),
            visible: false,
            staged_files: vec![],
            attachments: vec![],
            pending_choice_visual: None,
            selected_choices: vec![],
            last_visual_freshness_key: None,
            record: Some(record),
        });
        // A later choice action must not silently accept an attachment that the
        // page replaced, even when the staged file itself is unchanged.
        let staged = dir.path().join("staged.pdf");
        let replacement = dir.path().join("replacement.pdf");
        std::fs::write(&staged, b"fixture original").unwrap();
        std::fs::write(&replacement, b"fixture replacement").unwrap();
        let current = session.as_mut().unwrap();
        current
            .driver
            .attach_local_file("#fixture-upload", &staged)
            .unwrap();
        current.attachments.push((
            "#fixture-upload".into(),
            staged.clone(),
            current.id.clone(),
            waypoint_domain::sha256_hex(b"fixture original"),
        ));
        assert!(crate::choice_attachments_verified(current));
        current
            .driver
            .attach_local_file("#fixture-upload", &replacement)
            .unwrap();
        assert!(!crate::choice_attachments_verified(current));
        current.attachments.clear();
        let (inventory, digest) =
            crate::custom_choice_snapshot(&mut session.as_mut().unwrap().driver).unwrap();
        let choice = inventory
            .choices
            .iter()
            .find(|choice| choice.label == "Location")
            .unwrap();
        let selector = choice.selector.clone();
        let image = session
            .as_mut()
            .unwrap()
            .driver
            .screenshot_field_context(&selector)
            .unwrap();
        let record = session.as_mut().unwrap().record.as_mut().unwrap();
        let name = record.screenshot_with_name(&image).unwrap();
        record
            .event(json!({"type":"fixture_capture","screenshot":name}))
            .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let request = |ws: &mut Workspace,
                       session: &mut Option<ReviewSession>,
                       path: &str,
                       body: Value|
         -> Result<Value, String> {
            let body = body.to_string();
            let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(client,"POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
            let (mut server, _) = listener.accept().unwrap();
            let served = crate::serve(&mut server, ws, session, "fixture-token", port);
            drop(server);
            served?;
            let mut response = String::new();
            client.read_to_string(&mut response).unwrap();
            serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1)
                .map_err(|error| error.to_string())
        };
        let visual_id = if std::env::var("WAYPOINT_CHOICE_LIVE_VISION").as_deref() == Ok("1") {
            request(
                &mut ws,
                &mut session,
                "/api/form/custom-choice-vision-start",
                json!({"session_id":"choice-session","selector":selector,"snapshot_digest":digest}),
            )
            .unwrap()["task_id"]
                .as_str()
                .unwrap()
                .to_owned()
        } else {
            let revision =
                crate::control_vision::begin_pending(&ws, &job, "choice-visual", now()).unwrap();
            crate::control_vision::set_choice_fixture(
                "choice-visual",
                "choice-session",
                job.as_str(),
                revision,
                (&selector, &digest, &image, "Location"),
                true,
            );
            "choice-visual".to_owned()
        };
        let rejected_evidence = request(
            &mut ws,
            &mut session,
            "/api/form/control-vision-status",
            json!({"task_id":visual_id,"session_id":"choice-session","field_selector":"#other-choice"}),
        ).unwrap_err();
        assert!(rejected_evidence.contains("belongs to a different field"));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
        let evidence = loop {
            let result = request(
                &mut ws,
                &mut session,
                "/api/form/control-vision-status",
                json!({"task_id":visual_id,"session_id":"choice-session","field_selector":selector}),
            )
            .unwrap();
            if result["status"] != "running" {
                break result;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        println!(
            "choice visual expected={} observed={} comparison={}",
            evidence["label"], evidence["buttons"], evidence["comparison"]
        );
        assert_eq!(evidence["comparison"], "label_observed");
        assert_eq!(evidence["result_saved"], true);
        let unreviewed = json!({"session_id":"choice-session","visual_task_id":visual_id,"reviewed":false,"source_reviewed":true});
        assert!(request(
            &mut ws,
            &mut session,
            "/api/form/custom-choice-open",
            unreviewed
        )
        .is_err());
        let approved = json!({"session_id":"choice-session","visual_task_id":visual_id,"selector":selector,"reviewed":true,"source_reviewed":true,"request_id":open_nonce});
        let started = request(
            &mut ws,
            &mut session,
            "/api/form/custom-choice-open",
            approved.clone(),
        )
        .unwrap();
        let task_id = started["task_id"].as_str().unwrap();
        assert_eq!(
            task_id,
            format!(
                "form-choice-action-{}",
                approved["request_id"].as_str().unwrap()
            )
        );
        let pending_before = ws.manual_review_reasons(&job).unwrap();
        assert_eq!(
            request(
                &mut ws,
                &mut session,
                "/api/form/custom-choice-open",
                approved.clone()
            )
            .unwrap(),
            started
        );
        let mut changed = approved.clone();
        changed["visual_task_id"] = json!("unrelated-visual");
        assert!(request(
            &mut ws,
            &mut session,
            "/api/form/custom-choice-open",
            changed
        )
        .unwrap_err()
        .contains("different approval"));
        assert!(request(
            &mut ws,
            &mut session,
            "/api/form/custom-choice-action-status",
            json!({"task_id":task_id})
        )
        .unwrap_err()
        .contains("original review and field scope"));
        assert_eq!(
            ws.manual_review_reasons(&job)
                .unwrap()
                .iter()
                .map(|r| (&r.reason, r.revision))
                .collect::<Vec<_>>(),
            pending_before
                .iter()
                .map(|r| (&r.reason, r.revision))
                .collect::<Vec<_>>()
        );
        assert!(session.is_none());

        let rejected_action = request(
            &mut ws,
            &mut session,
            "/api/form/custom-choice-action-status",
            json!({"task_id":task_id,"session_id":"choice-session","selector":selector,"direction":"down"}),
        ).unwrap_err();
        assert!(rejected_action.contains("belongs to a different field, review or direction"));
        assert!(session.is_none());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        let result = loop {
            let result = request(
                &mut ws,
                &mut session,
                "/api/form/custom-choice-action-status",
                json!({"task_id":task_id,"session_id":"choice-session","selector":selector}),
            )
            .unwrap();
            if result["status"] != "running" {
                break result;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(50));
        };
        assert_eq!(result["status"], "complete", "{result}");
        assert_eq!(result["opened"], true);
        assert_eq!(result["record_saved"], true);
        assert_eq!(result["visual_review_required"], true);
        assert!(session.as_ref().unwrap().pending_choice_visual.is_some());
        assert!(!form_preview::same_reviewable_walls(
            &session.as_ref().unwrap().preview,
            &[]
        ));
        let clicks = session
            .as_ref()
            .unwrap()
            .driver
            .trace
            .iter()
            .filter(|event| event.contains("clicked"))
            .count();
        let replay = request(
            &mut ws,
            &mut session,
            "/api/form/custom-choice-action-status",
            json!({"task_id":task_id,"session_id":"choice-session","selector":selector}),
        )
        .unwrap();
        assert_eq!(replay["opened"], true);
        assert_eq!(
            request(
                &mut ws,
                &mut session,
                "/api/form/custom-choice-open",
                approved.clone()
            )
            .unwrap(),
            started
        );
        let mut fresh = approved;
        fresh.as_object_mut().unwrap().remove("request_id");
        assert!(request(&mut ws, &mut session, "/api/form/custom-choice-open", fresh).is_err());
        let (inventory, digest) =
            crate::custom_choice_snapshot(&mut session.as_mut().unwrap().driver).unwrap();
        assert!(inventory
            .choices
            .iter()
            .any(|choice| choice.selector == selector && choice.expanded));
        for option in ["Missing", "Duplicate"] {
            assert!(request(&mut ws, &mut session, "/api/form/custom-choice-option-vision-start", json!({"session_id":"choice-session","selector":selector,"option":option,"snapshot_digest":digest})).is_err());
        }
        let exact = request(&mut ws, &mut session, "/api/form/custom-choice-advice-start", json!({"session_id":"choice-session","selector":selector,"snapshot_digest":digest,"answer":" Berlin "})).unwrap();
        assert_eq!(exact["status"], "complete");
        assert_eq!(exact["method"], "exact");
        assert_eq!(exact["radio"], false);
        assert_eq!(exact["advice"]["option"], "Berlin");
        assert!(exact["task_id"].is_null());
        assert_eq!(crate::choice_advice::pending().unwrap()["active"], false);
        let exact_nonce = Sha256Digest::of(&format!("exact:{}", fixture.display()));
        let exact_request = format!("b-{}", &exact_nonce.as_str()[..32]);
        let exact_id = format!("form-choice-advice-{exact_request}");
        let exact_start = json!({"session_id":"choice-session","selector":selector,"snapshot_digest":digest,"answer":" Berlin ","request_id":exact_request});
        let exact_scope = json!({"task_id":exact_id,"session_id":"choice-session","selector":selector,"radio":false,"answer_sha256":Sha256Digest::of(" Berlin ").as_str()});
        for _ in 0..2 {
            assert_eq!(
                request(
                    &mut ws,
                    &mut session,
                    "/api/form/custom-choice-advice-start",
                    exact_start.clone()
                )
                .unwrap(),
                exact
            );
        }
        assert_eq!(crate::choice_advice::pending().unwrap()["active"], false);
        assert_eq!(
            request(
                &mut ws,
                &mut session,
                "/api/form/custom-choice-advice-status",
                exact_scope.clone()
            )
            .unwrap(),
            exact
        );
        assert!(request(
            &mut ws,
            &mut session,
            "/api/form/custom-choice-advice-status",
            json!({"task_id":exact_id})
        )
        .unwrap_err()
        .contains("requires its original scope"));
        let mut changed = exact_start.clone();
        changed["answer"] = json!("Berlin");
        assert!(request(
            &mut ws,
            &mut session,
            "/api/form/custom-choice-advice-start",
            changed
        )
        .unwrap_err()
        .contains("belongs to different inputs"));
        assert!(request(&mut ws, &mut session, "/api/form/custom-choice-advice-start", json!({"session_id":"choice-session","selector":selector,"snapshot_digest":digest,"answer":"Duplicate"})).is_err());
        assert!(request(&mut ws, &mut session, "/api/form/custom-choice-advice-start", json!({"session_id":"choice-session","selector":selector,"snapshot_digest":"0".repeat(64),"answer":"Berlin"})).is_err());
        let model_nonce = Sha256Digest::of(&format!("model:{}", fixture.display()));
        let model_request = format!("b-{}", &model_nonce.as_str()[..32]);
        let model_id = format!("form-choice-advice-{model_request}");
        let model_start = json!({"session_id":"choice-session","selector":selector,"snapshot_digest":digest,"answer":"I prefer Berlin","request_id":model_request});
        let advice_task = if std::env::var("WAYPOINT_CHOICE_ADVICE_LIVE").as_deref() == Ok("1") {
            request(&mut ws, &mut session, "/api/form/custom-choice-advice-start", json!({"session_id":"choice-session","selector":selector,"snapshot_digest":digest,"answer":"I prefer Berlin"})).unwrap()["task_id"].as_str().unwrap().to_owned()
        } else {
            crate::choice_advice::set_fixture(&model_id, "choice-session", &digest);
            crate::choice_advice::scope_fixture(&selector, "I prefer Berlin");
            assert_eq!(
                request(
                    &mut ws,
                    &mut session,
                    "/api/form/custom-choice-advice-start",
                    model_start.clone()
                )
                .unwrap(),
                json!({"task_id":model_id})
            );
            assert_eq!(
                request(
                    &mut ws,
                    &mut session,
                    "/api/form/custom-choice-advice-status",
                    exact_scope.clone()
                )
                .unwrap(),
                exact
            );
            assert_eq!(
                crate::choice_advice::pending().unwrap()["task_id"],
                model_id
            );
            model_id.to_owned()
        };
        let advice_route = "/api/form/custom-choice-advice-status";
        let answer = Sha256Digest::of("I prefer Berlin");
        let other_answer = Sha256Digest::of("I prefer Lisbon");
        for (field, radio, digest) in [
            ("#unrelated-choice", false, answer.as_str()),
            (selector.as_str(), true, answer.as_str()),
            (selector.as_str(), false, other_answer.as_str()),
        ] {
            let error = request(
                &mut ws,
                &mut session,
                advice_route,
                json!({"task_id":advice_task,"session_id":"choice-session","selector":field,"radio":radio,"answer_sha256":digest}),
            ).unwrap_err();
            assert!(error.contains("belongs to a different field, answer or review"));
        }
        let advice_scope = json!({"task_id":advice_task,"session_id":"choice-session","selector":selector,"radio":false,"answer_sha256":answer.as_str()});
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
        let advice = loop {
            let value = request(&mut ws, &mut session, advice_route, advice_scope.clone()).unwrap();
            if value["status"] != "running" {
                break value;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        assert_eq!(advice["advice"]["option"], "Berlin", "{advice}");
        assert!(advice.get("answer_sha256").is_none());
        let wrong_replay = request(
            &mut ws,
            &mut session,
            advice_route,
            json!({"task_id":advice_task,"session_id":"choice-session","selector":selector,"radio":false,"answer_sha256":other_answer.as_str()}),
        ).unwrap_err();
        assert!(wrong_replay.contains("belongs to a different field, answer or review"));
        assert_eq!(
            request(&mut ws, &mut session, advice_route, advice_scope).unwrap(),
            advice
        );
        if advice_task == model_id {
            assert_eq!(
                request(
                    &mut ws,
                    &mut session,
                    "/api/form/custom-choice-advice-start",
                    model_start
                )
                .unwrap(),
                json!({"task_id":model_id})
            );
        }
        // Model collection has its own retained slot; it cannot displace
        // the still-recoverable deterministic exact result.
        assert_eq!(
            request(&mut ws, &mut session, advice_route, exact_scope.clone()).unwrap(),
            exact
        );
        crate::choice_advice::set_fixture("choice-advice-stale", "choice-session", "stale");
        let stale = request(
            &mut ws,
            &mut session,
            "/api/form/custom-choice-advice-status",
            json!({"task_id":"choice-advice-stale"}),
        )
        .unwrap();
        assert_eq!(stale["status"], "failed");
        assert!(stale["advice"].is_null());
        let image = session
            .as_mut()
            .unwrap()
            .driver
            .screenshot_field_context(&selector)
            .unwrap();
        session
            .as_mut()
            .unwrap()
            .record
            .as_mut()
            .unwrap()
            .screenshot_with_name(&image)
            .unwrap();
        let option_revision =
            crate::control_vision::begin_pending(&ws, &job, "option-visual", now()).unwrap();
        let option_image = session
            .as_mut()
            .unwrap()
            .driver
            .screenshot_custom_choice_option(&selector, "Berlin")
            .unwrap();
        session
            .as_mut()
            .unwrap()
            .record
            .as_mut()
            .unwrap()
            .screenshot_with_name(&option_image)
            .unwrap();
        crate::control_vision::set_option_fixture(
            "option-visual",
            "choice-session",
            job.as_str(),
            option_revision,
            (&selector, &digest, &option_image, "Berlin"),
        );
        let option_review = request(
            &mut ws,
            &mut session,
            "/api/form/control-vision-status",
            json!({"task_id":"option-visual"}),
        )
        .unwrap();
        assert_eq!(option_review["comparison"], "label_observed");
        assert!(session.as_ref().unwrap().pending_choice_visual.is_some());
        assert!(request(&mut ws, &mut session, "/api/form/custom-choice-open", json!({"session_id":"choice-session","visual_task_id":"option-visual","reviewed":true,"source_reviewed":true})).is_err());
        let revision =
            crate::control_vision::begin_pending(&ws, &job, "choice-after", now()).unwrap();
        crate::control_vision::set_choice_fixture(
            "choice-after",
            "choice-session",
            job.as_str(),
            revision,
            (&selector, &digest, &image, "Location"),
            true,
        );
        let visual = request(
            &mut ws,
            &mut session,
            "/api/form/control-vision-status",
            json!({"task_id":"choice-after"}),
        )
        .unwrap();
        assert_eq!(
            visual["post_choice_review_finished"], true,
            "{:?}",
            visual["comparison"]
        );
        assert!(session.as_ref().unwrap().pending_choice_visual.is_none());
        let current = session.as_mut().unwrap();
        assert_eq!(
            current
                .driver
                .trace
                .iter()
                .filter(|event| event.contains("clicked"))
                .count(),
            clicks
        );
        let (text, _) = current.driver.page_text_bounded(2000).unwrap();
        assert!(text.contains("NOT SUBMITTED"), "{text}");
        let (_, digest) =
            crate::custom_choice_snapshot(&mut session.as_mut().unwrap().driver).unwrap();
        let image = session
            .as_mut()
            .unwrap()
            .driver
            .screenshot_custom_choice_option(&selector, "Berlin")
            .unwrap();
        session
            .as_mut()
            .unwrap()
            .record
            .as_mut()
            .unwrap()
            .screenshot_with_name(&image)
            .unwrap();
        let option_task = if std::env::var("WAYPOINT_CHOICE_LIVE_VISION").as_deref() == Ok("1") {
            request(&mut ws, &mut session, "/api/form/custom-choice-option-vision-start", json!({"session_id":"choice-session","selector":selector,"option":"Berlin","snapshot_digest":digest})).unwrap()["task_id"].as_str().unwrap().to_owned()
        } else {
            let revision =
                crate::control_vision::begin_pending(&ws, &job, "option-select", now()).unwrap();
            crate::control_vision::set_option_fixture(
                "option-select",
                "choice-session",
                job.as_str(),
                revision,
                (&selector, &digest, &image, "Berlin"),
            );
            "option-select".to_owned()
        };
        let option_route = "/api/form/control-vision-status";
        for (review, field, option) in [
            ("another-review", selector.as_str(), "Berlin"),
            ("choice-session", "#unrelated-choice", "Berlin"),
            ("choice-session", selector.as_str(), "Lisbon"),
        ] {
            let error = request(
                &mut ws,
                &mut session,
                option_route,
                json!({"task_id":option_task,"session_id":review,"option_selector":field,"option_label":option}),
            )
            .unwrap_err();
            assert!(error.contains("belongs to a different option"), "{error}");
        }
        let scope = json!({"task_id":option_task,"session_id":"choice-session","option_selector":selector,"option_label":"Berlin"});
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
        let option_result = loop {
            let value = request(&mut ws, &mut session, option_route, scope.clone()).unwrap();
            if value["status"] != "running" {
                break value;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        assert_eq!(option_result["comparison"], "label_observed");
        assert!(option_result.get("selector").is_none());
        let replayed = request(&mut ws, &mut session, option_route, scope).unwrap();
        assert_eq!(replayed["comparison"], "label_observed");
        let rejected = request(
            &mut ws,
            &mut session,
            "/api/form/custom-choice-select",
            json!({"session_id":"choice-session","visual_task_id":option_task,"selector":selector,"option":"Lisbon","reviewed":true,"source_reviewed":true}),
        ).unwrap_err();
        assert!(
            rejected.contains("belongs to a different option"),
            "{rejected}"
        );
        let approved = json!({"session_id":"choice-session","visual_task_id":option_task,"selector":selector,"option":"Berlin","reviewed":true,"source_reviewed":true,"request_id":select_nonce});
        let started = request(
            &mut ws,
            &mut session,
            "/api/form/custom-choice-select",
            approved.clone(),
        )
        .unwrap();
        let action_id = started["task_id"].as_str().unwrap();
        assert_eq!(
            action_id,
            format!(
                "form-choice-action-{}",
                approved["request_id"].as_str().unwrap()
            )
        );
        let pending_before = ws.manual_review_reasons(&job).unwrap();
        assert_eq!(
            request(
                &mut ws,
                &mut session,
                "/api/form/custom-choice-select",
                approved.clone()
            )
            .unwrap(),
            started
        );
        let mut changed = approved.clone();
        changed["visual_task_id"] = json!("unrelated-visual");
        assert!(request(
            &mut ws,
            &mut session,
            "/api/form/custom-choice-select",
            changed
        )
        .unwrap_err()
        .contains("different approval"));
        assert!(request(
            &mut ws,
            &mut session,
            "/api/form/custom-choice-action-status",
            json!({"task_id":action_id})
        )
        .unwrap_err()
        .contains("original review and field scope"));
        assert_eq!(
            ws.manual_review_reasons(&job)
                .unwrap()
                .iter()
                .map(|r| (&r.reason, r.revision))
                .collect::<Vec<_>>(),
            pending_before
                .iter()
                .map(|r| (&r.reason, r.revision))
                .collect::<Vec<_>>()
        );
        assert!(session.is_none());

        let action_route = "/api/form/custom-choice-action-status";
        for (review, field, option) in [
            ("another-review", selector.as_str(), "Berlin"),
            ("choice-session", "#unrelated-choice", "Berlin"),
            ("choice-session", selector.as_str(), "Lisbon"),
        ] {
            let error = request(
                &mut ws,
                &mut session,
                action_route,
                json!({"task_id":action_id,"session_id":review,"selector":field,"option":option}),
            )
            .unwrap_err();
            assert!(error.contains("belongs to a different option"), "{error}");
            assert!(session.is_none());
        }
        let action_scope = json!({"task_id":action_id,"session_id":"choice-session","selector":selector,"option":"Berlin"});
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        let selected = loop {
            let value = request(&mut ws, &mut session, action_route, action_scope.clone()).unwrap();
            if value["status"] != "running" {
                break value;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(50));
        };
        assert_eq!(selected["selected"], true, "{:?}", selected["error"]);
        assert_eq!(selected["option"], "Berlin");
        assert!(selected.get("selector").is_none());
        let wrong_replay = request(
            &mut ws,
            &mut session,
            action_route,
            json!({"task_id":action_id,"session_id":"choice-session","selector":"#unrelated-choice","option":"Berlin"}),
        ).unwrap_err();
        assert!(wrong_replay.contains("belongs to a different option"));
        assert_eq!(
            request(&mut ws, &mut session, action_route, action_scope).unwrap(),
            selected
        );
        assert_eq!(
            request(
                &mut ws,
                &mut session,
                "/api/form/custom-choice-select",
                approved.clone()
            )
            .unwrap(),
            started
        );
        let mut fresh = approved;
        fresh.as_object_mut().unwrap().remove("request_id");
        assert!(request(
            &mut ws,
            &mut session,
            "/api/form/custom-choice-select",
            fresh
        )
        .is_err());
        assert!(session.as_ref().unwrap().pending_choice_visual.is_some());
        session
            .as_mut()
            .unwrap()
            .driver
            .execute(&waypoint_applications::form_mapping::BrowserCommand::Fill {
                selector: "#name".into(),
                value: waypoint_applications::form_mapping::PacketValue::Text(
                    "Fictional applicant".into(),
                ),
            })
            .unwrap();
        session
            .as_mut()
            .unwrap()
            .completed_selectors
            .push("#name".into());
        let rescan = request(
            &mut ws,
            &mut session,
            "/api/form/rescan-start",
            json!({"session_id":"choice-session"}),
        )
        .unwrap();
        let rescan_id = rescan["task_id"].as_str().unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
        let rescanned = loop {
            let value = request(
                &mut ws,
                &mut session,
                "/api/form/open-link-status",
                json!({"task_id":rescan_id}),
            )
            .unwrap();
            if value["status"] != "running" {
                break value;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        assert_eq!(rescanned["status"], "complete");
        let resumed_session = rescanned["session_id"].as_str().unwrap().to_owned();
        assert_ne!(resumed_session, "choice-session");
        let ended_exact =
            request(&mut ws, &mut session, advice_route, exact_scope.clone()).unwrap();
        assert_eq!(ended_exact["status"], "failed");
        assert!(ended_exact["advice"].is_null());
        assert_eq!(ended_exact["error"], "The review session ended or changed");
        assert_eq!(
            request(&mut ws, &mut session, advice_route, exact_scope).unwrap(),
            ended_exact
        );
        assert!(session
            .as_ref()
            .unwrap()
            .preview
            .manual_review
            .iter()
            .any(|reason| reason == form_preview::POST_CHOICE_VISUAL_REQUIRED));
        assert!(session
            .as_ref()
            .unwrap()
            .preview
            .manual_review
            .iter()
            .any(|reason| reason.contains("Fields filled before this inspection")));
        let inventory = request(
            &mut ws,
            &mut session,
            "/api/form/custom-choices",
            json!({"session_id":resumed_session}),
        )
        .unwrap();
        assert_eq!(inventory["can_open"], false);
        assert_eq!(inventory["pending_selected"]["option"], "Berlin");
        let (_, digest) =
            crate::custom_choice_snapshot(&mut session.as_mut().unwrap().driver).unwrap();
        let field_image = session
            .as_mut()
            .unwrap()
            .driver
            .screenshot_field_context(&selector)
            .unwrap();
        session
            .as_mut()
            .unwrap()
            .record
            .as_mut()
            .unwrap()
            .screenshot_with_name(&field_image)
            .unwrap();
        let revision =
            crate::control_vision::begin_pending(&ws, &job, "wrong-visual", now()).unwrap();
        crate::control_vision::set_choice_fixture(
            "wrong-visual",
            &resumed_session,
            job.as_str(),
            revision,
            (&selector, &digest, &field_image, "Location"),
            true,
        );
        let wrong = request(
            &mut ws,
            &mut session,
            "/api/form/control-vision-status",
            json!({"task_id":"wrong-visual"}),
        )
        .unwrap();
        assert_eq!(wrong["comparison"], "label_observed");
        assert!(session.as_ref().unwrap().pending_choice_visual.is_some());
        let image = session
            .as_mut()
            .unwrap()
            .driver
            .screenshot_control(&selector)
            .unwrap();
        session
            .as_mut()
            .unwrap()
            .record
            .as_mut()
            .unwrap()
            .screenshot_with_name(&image)
            .unwrap();
        let task = if std::env::var("WAYPOINT_CHOICE_LIVE_VISION").as_deref() == Ok("1") {
            request(
                &mut ws,
                &mut session,
                "/api/form/custom-choice-selected-vision-start",
                json!({"session_id":resumed_session,"selector":selector,"snapshot_digest":digest}),
            )
            .unwrap()["task_id"]
                .as_str()
                .unwrap()
                .to_owned()
        } else {
            let revision =
                crate::control_vision::begin_pending(&ws, &job, "selected-visual", now()).unwrap();
            crate::control_vision::set_selected_fixture(
                "selected-visual",
                &resumed_session,
                job.as_str(),
                revision,
                (&selector, &digest, &image, "Berlin"),
            );
            "selected-visual".to_owned()
        };
        let status_route = "/api/form/control-vision-status";
        for (review, field) in [
            (resumed_session.as_str(), "#unrelated-choice"),
            ("another-review", selector.as_str()),
        ] {
            let error = request(
                &mut ws,
                &mut session,
                status_route,
                json!({"task_id":task,"session_id":review,"selected_selector":field}),
            )
            .unwrap_err();
            assert!(
                error.contains("belongs to a different field or review"),
                "{error}"
            );
            assert!(session.as_ref().unwrap().pending_choice_visual.is_some());
        }
        let scope =
            json!({"task_id":task,"session_id":resumed_session,"selected_selector":selector});
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
        let visual = loop {
            let value = request(&mut ws, &mut session, status_route, scope.clone()).unwrap();
            if value["status"] != "running" {
                break value;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        assert_eq!(visual["post_choice_review_finished"], true);
        assert!(visual.get("selector").is_none());
        let retained_mismatch = request(
            &mut ws,
            &mut session,
            status_route,
            json!({"task_id":task,"session_id":resumed_session,"selected_selector":"#unrelated-choice"}),
        )
        .unwrap_err();
        assert!(retained_mismatch.contains("belongs to a different field or review"));
        let retained = request(&mut ws, &mut session, status_route, scope.clone()).unwrap();
        assert_eq!(retained["post_choice_review_finished"], true);
        assert!(retained.get("selector").is_none());
        assert!(session.as_ref().unwrap().pending_choice_visual.is_none());
        assert_eq!(
            session.as_ref().unwrap().selected_choices,
            vec![(selector.clone(), "Berlin".into())]
        );
        assert!(crate::verify_selected_choices(session.as_mut().unwrap()).is_ok());
        session
            .as_mut()
            .unwrap()
            .driver
            .select_custom_choice_option(&selector, "Lisbon")
            .unwrap();
        assert!(crate::verify_selected_choices(session.as_mut().unwrap()).is_err());
        let stale = request(&mut ws, &mut session, status_route, scope).unwrap();
        assert_eq!(stale["comparison"], "stale");
        assert_eq!(stale["post_choice_review_finished"], false);
        let inventory = request(
            &mut ws,
            &mut session,
            "/api/form/custom-choices",
            json!({"session_id":resumed_session}),
        )
        .unwrap();
        assert_eq!(inventory["can_open"], false);
        let error = request(
            &mut ws,
            &mut session,
            "/api/form/fill",
            json!({"session_id":resumed_session,"job_id":"choice-fixture","reviewed":true}),
        )
        .unwrap_err();
        assert!(error.contains("previously selected choice"), "{error}");
        let (text, _) = session
            .as_mut()
            .unwrap()
            .driver
            .page_text_bounded(2000)
            .unwrap();
        assert!(text.contains("NOT SUBMITTED"), "{text}");

        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/waypoint_browser/tests/fixtures/form_custom_choice_scroll.html");
        let scroll_url = url::Url::from_file_path(fixture.canonicalize().unwrap()).unwrap();
        let scroll_job = JobIdentityId::new("scroll-fixture").unwrap();
        ws.import_job(waypoint_store::StoredJob {
            id: scroll_job.clone(),
            title: "Different opportunity".into(),
            employer: "Another fixture".into(),
            location: String::new(),
            state: ApplicationState::Shortlisted,
            canonical_url: Some(scroll_url.to_string()),
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: false,
            source: "user_supplied_url".into(),
            requisition_id: None,
            posted_at: None,
        })
        .unwrap();
        let mut cursor = String::new();
        for _ in 0..16 {
            if !ws.duplicate_index_pending().unwrap() {
                break;
            }
            cursor = ws
                .index_next_duplicate_step(&cursor)
                .unwrap()
                .cursor
                .unwrap_or_default();
        }
        assert!(
            !ws.duplicate_index_pending().unwrap(),
            "fixture duplicate indexing did not settle"
        );
        let mut current = session.take().unwrap();
        let live = current.driver.open(scroll_url.as_str()).unwrap();
        current.id = "scroll-session".into();
        current.job_id = scroll_job.clone();
        current.url = scroll_url.to_string();
        current.preview = form_preview::suggest_without_model(live, &json!({}), "fixture").unwrap();
        current.selected_choices.clear();
        current.completed_selectors.clear();
        current.filled = false;
        current.pending_choice_visual = None;
        current.record =
            crate::attempt_record::AttemptRecord::start(&ws, &scroll_job, "scroll-fixture", now())
                .unwrap();
        session = Some(current);
        let (inventory, digest) =
            crate::custom_choice_snapshot(&mut session.as_mut().unwrap().driver).unwrap();
        let selector = inventory
            .choices
            .iter()
            .find(|choice| choice.label == "City")
            .unwrap()
            .selector
            .clone();
        let image = session
            .as_mut()
            .unwrap()
            .driver
            .screenshot_field_context(&selector)
            .unwrap();
        session
            .as_mut()
            .unwrap()
            .record
            .as_mut()
            .unwrap()
            .screenshot_with_name(&image)
            .unwrap();
        let revision =
            crate::control_vision::begin_pending(&ws, &scroll_job, "scroll-visual", now()).unwrap();
        crate::control_vision::set_choice_fixture(
            "scroll-visual",
            "scroll-session",
            scroll_job.as_str(),
            revision,
            (&selector, &digest, &image, "City"),
            true,
        );
        request(
            &mut ws,
            &mut session,
            "/api/form/control-vision-status",
            json!({"task_id":"scroll-visual"}),
        )
        .unwrap();
        let boundary = json!({"session_id":"scroll-session","visual_task_id":"scroll-visual","direction":"up","reviewed":true,"source_reviewed":true});
        assert!(request(
            &mut ws,
            &mut session,
            "/api/form/custom-choice-scroll",
            boundary
        )
        .unwrap_err()
        .contains("boundary"));
        let approval = json!({"session_id":"scroll-session","visual_task_id":"scroll-visual","direction":"down","selector":selector,"reviewed":true,"source_reviewed":true,"request_id":format!("b-{}", &Sha256Digest::of(&format!("scroll:{}",fixture.display())).as_str()[..32])});
        let started = request(
            &mut ws,
            &mut session,
            "/api/form/custom-choice-scroll",
            approval.clone(),
        )
        .unwrap();
        let task = started["task_id"].as_str().unwrap();
        assert_eq!(
            task,
            format!(
                "form-choice-action-{}",
                approval["request_id"].as_str().unwrap()
            )
        );
        let pending_before = ws.manual_review_reasons(&scroll_job).unwrap();
        assert_eq!(
            request(
                &mut ws,
                &mut session,
                "/api/form/custom-choice-scroll",
                approval.clone()
            )
            .unwrap(),
            started
        );
        let mut changed = approval.clone();
        changed["visual_task_id"] = json!("unrelated-visual");
        assert!(request(
            &mut ws,
            &mut session,
            "/api/form/custom-choice-scroll",
            changed
        )
        .unwrap_err()
        .contains("different approval"));
        assert!(request(
            &mut ws,
            &mut session,
            "/api/form/custom-choice-action-status",
            json!({"task_id":task})
        )
        .unwrap_err()
        .contains("original review and field scope"));
        assert_eq!(
            ws.manual_review_reasons(&scroll_job)
                .unwrap()
                .iter()
                .map(|r| (&r.reason, r.revision))
                .collect::<Vec<_>>(),
            pending_before
                .iter()
                .map(|r| (&r.reason, r.revision))
                .collect::<Vec<_>>()
        );
        assert!(session.is_none());

        let wrong_scroll = json!({"task_id":task,"session_id":"scroll-session","selector":selector,"direction":"up"});
        let correct_scroll = json!({"task_id":task,"session_id":"scroll-session","selector":selector,"direction":"down"});
        let error = request(
            &mut ws,
            &mut session,
            "/api/form/custom-choice-action-status",
            wrong_scroll.clone(),
        )
        .unwrap_err();
        assert!(error.contains("belongs to a different field, review or direction"));
        assert!(session.is_none());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        let scrolled = loop {
            let value = request(
                &mut ws,
                &mut session,
                "/api/form/custom-choice-action-status",
                correct_scroll.clone(),
            )
            .unwrap();
            if value["status"] != "running" {
                break value;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(50));
        };
        let error = request(
            &mut ws,
            &mut session,
            "/api/form/custom-choice-action-status",
            wrong_scroll,
        )
        .unwrap_err();
        assert!(error.contains("belongs to a different field, review or direction"));
        assert_eq!(
            request(
                &mut ws,
                &mut session,
                "/api/form/custom-choice-action-status",
                correct_scroll
            )
            .unwrap(),
            scrolled
        );
        assert_eq!(scrolled["scrolled"], true, "{:?}", scrolled["error"]);
        assert_eq!(scrolled["record_saved"], true);
        assert!(session.as_ref().unwrap().pending_choice_visual.is_some());
        assert_eq!(
            request(
                &mut ws,
                &mut session,
                "/api/form/custom-choice-scroll",
                approval.clone()
            )
            .unwrap(),
            started
        );
        let mut fresh = approval;
        fresh.as_object_mut().unwrap().remove("request_id");
        assert!(request(
            &mut ws,
            &mut session,
            "/api/form/custom-choice-scroll",
            fresh
        )
        .is_err());
        let (_, digest) =
            crate::custom_choice_snapshot(&mut session.as_mut().unwrap().driver).unwrap();
        let image = session
            .as_mut()
            .unwrap()
            .driver
            .screenshot_field_context(&selector)
            .unwrap();
        session
            .as_mut()
            .unwrap()
            .record
            .as_mut()
            .unwrap()
            .screenshot_with_name(&image)
            .unwrap();
        let task = if std::env::var("WAYPOINT_CHOICE_LIVE_VISION").as_deref() == Ok("1") {
            request(
                &mut ws,
                &mut session,
                "/api/form/custom-choice-vision-start",
                json!({"session_id":"scroll-session","selector":selector,"snapshot_digest":digest}),
            )
            .unwrap()["task_id"]
                .as_str()
                .unwrap()
                .to_owned()
        } else {
            let revision =
                crate::control_vision::begin_pending(&ws, &scroll_job, "scroll-after", now())
                    .unwrap();
            crate::control_vision::set_choice_fixture(
                "scroll-after",
                "scroll-session",
                scroll_job.as_str(),
                revision,
                (&selector, &digest, &image, "City"),
                true,
            );
            "scroll-after".to_owned()
        };
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
        let visual = loop {
            let value = request(
                &mut ws,
                &mut session,
                "/api/form/control-vision-status",
                json!({"task_id":task}),
            )
            .unwrap();
            if value["status"] != "running" {
                break value;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        if std::env::var("WAYPOINT_CHOICE_LIVE_VISION").as_deref() == Ok("1")
            && visual["comparison"] == "not_observed"
        {
            println!(
                "Live vision did not observe label {}; observed {}; review remains pending",
                visual["label"], visual["buttons"]
            );
            assert!(session.as_ref().unwrap().pending_choice_visual.is_some());
            return;
        }
        assert_eq!(
            visual["post_choice_review_finished"], true,
            "{:?}",
            visual["comparison"]
        );
        assert!(session.as_ref().unwrap().pending_choice_visual.is_none());
        println!(
            "Post-scroll visual confirmed label {} from {}",
            visual["label"], visual["buttons"]
        );
        let (text, _) = session
            .as_mut()
            .unwrap()
            .driver
            .page_text_bounded(5000)
            .unwrap();
        assert!(text.contains("NOT SUBMITTED"));
    }
}
