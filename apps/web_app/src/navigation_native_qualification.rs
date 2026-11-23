use super::{begin_pending, pending_failure, pending_reason, start, ModelSource};
use crate::{http_server::Request, ReviewSession, Workspace};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use waypoint_applications::driver::BrowserDriver;
use waypoint_domain::{ApplicationState, JobIdentityId, Sha256Digest};

fn api(ws: &mut Workspace, session: &mut Option<ReviewSession>, route: &str, body: Value) -> Value {
    let request = Request {
        method: "POST".into(),
        path: format!("/api/form/{route}"),
        filename: String::new(),
        body: body.to_string().into_bytes(),
    };
    let mut response = Vec::new();
    if let Err(error) = crate::serve_request(
        &mut response,
        request,
        ws,
        session,
        "127.0.0.1:11434".parse().unwrap(),
    ) {
        return json!({"error":error.to_string()});
    }
    let offset = response
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .unwrap()
        + 4;
    serde_json::from_slice(&response[offset..]).unwrap()
}

#[test]
#[ignore = "requires a fictional HTTPS replay and a qualified owned native model"]
fn native_rescan_rebinds_the_form_and_expires_uncollected_navigation() {
    let target = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .unwrap();
    let manifest = PathBuf::from(std::env::var_os("WAYPOINT_NATIVE_NAVIGATION_FIXTURE").unwrap())
        .canonicalize()
        .unwrap();
    assert!(manifest.starts_with(&target) && manifest.metadata().unwrap().len() <= 128 * 1024);
    let bytes = std::fs::read(&manifest).unwrap();
    assert_eq!(
        waypoint_domain::sha256_hex(&bytes),
        std::env::var("WAYPOINT_NATIVE_NAVIGATION_FIXTURE_SHA256").unwrap()
    );
    let config: waypoint_browser::rehearsal::RehearsalConfig =
        serde_json::from_slice(&bytes).unwrap();
    assert!(config.schema == 2 && config.replay_manifest.is_some() && config.attachments.is_none());
    assert!(config
        .content_root
        .canonicalize()
        .unwrap()
        .starts_with(&target));
    let (mut driver, ready) = waypoint_browser::CdpDriver::launch_rehearsal(
        &crate::pdf_extract::configured_python().unwrap(),
        config,
    )
    .unwrap();
    let initial = "https://fixture.invalid/application/identity";
    let next = "https://fixture.invalid/application/contact";
    assert_eq!(ready.entry_url, initial);
    assert!(
        ready.appcontainer && ready.capabilities == 0 && !ready.network_isolation.loopback_exempt
    );
    assert_eq!(ready.replay.as_ref().unwrap().resources, 2);
    let profile = json!({"first_name":"Avery","email":"avery@example.invalid"});
    let live = driver.open(initial).unwrap();
    let preview = crate::form_preview::suggest_without_model(live, &profile, "fixture").unwrap();
    assert_eq!(preview.suggestions.len(), 1);
    driver.verify_text_value("#given", "Avery").unwrap();
    let directory = tempfile::tempdir_in(&target).unwrap();
    let mut ws = Workspace::open(directory.path()).unwrap();
    ws.save_candidate_profile(&profile.to_string()).unwrap();
    let job = crate::manual_job::add(
        &mut ws,
        &json!({"url":initial,"title":"Role","employer":"Fixture"}),
        1,
    )
    .unwrap();
    let job_id = JobIdentityId::new(job["id"].as_str().unwrap()).unwrap();
    ws.set_state(&job_id, ApplicationState::Shortlisted)
        .unwrap();
    let mut record =
        crate::attempt_record::AttemptRecord::start(&ws, &job_id, "native-rescan-fixture", 2)
            .unwrap()
            .unwrap();
    let record_directory = record.test_directory().to_owned();
    crate::attempt_record::capture_before_navigation(&mut driver, &mut record, 3).unwrap();
    driver.open(next).unwrap();
    assert_eq!(driver.current_url().unwrap(), next);
    let mut session = Some(ReviewSession {
        id: "previous-section".into(),
        job_id: job_id.clone(),
        inspection_task_id: "fixture".into(),
        inspection_pending_revision: 0,
        experience_revisions: vec![],
        url: initial.into(),
        route_binding: None,
        profile_digest: Sha256Digest::of(&profile.to_string()),
        preview,
        driver,
        created: Instant::now(),
        ttl: Duration::from_secs(120),
        filled: true,
        fill_attempted: true,
        completed_selectors: vec!["#given".into()],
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
    let started = api(
        &mut ws,
        &mut session,
        "rescan-start",
        json!({"session_id":"previous-section"}),
    );
    let task = started["task_id"]
        .as_str()
        .unwrap_or_else(|| panic!("Rescan refused: {started}"));
    assert!(session.is_none());
    assert!(ws
        .manual_review_reasons(&job_id)
        .unwrap()
        .iter()
        .any(|reason| reason.reason == pending_reason(task)));
    let deadline = Instant::now() + Duration::from_secs(800);
    let result = loop {
        let result = api(
            &mut ws,
            &mut session,
            "open-link-status",
            json!({"task_id":task}),
        );
        if result["status"] != "running" {
            break result;
        }
        assert!(Instant::now() < deadline, "Native rescan did not settle");
        std::thread::sleep(Duration::from_millis(250));
    };
    let receipt = &result["inference"];
    println!(
        "Native navigation result {}",
        json!({"status":result["status"],"suggestions":result["suggestions"],"manual_review":result["manual_review"],"inference":receipt,"error":result["error"]})
    );
    assert_eq!(result["status"], "complete", "{result}");
    assert_ne!(result["session_id"], "previous-section");
    assert_eq!(result["fill_attempted"], true);
    let mappings = result["suggestions"].as_array().unwrap();
    assert_eq!(mappings.len(), 2);
    for (selector, value) in [
        ("#applicant-name", "Avery"),
        ("#applicant-email", "avery@example.invalid"),
    ] {
        let mapping = mappings
            .iter()
            .find(|mapping| mapping["field_selector"] == selector)
            .unwrap();
        assert_eq!(mapping["value"], json!({"text":value}));
    }
    assert_eq!(receipt["engine"], "llama.cpp");
    assert_eq!(receipt["context_tokens"], 65_536);
    assert_eq!(receipt["reasoning_effort"], "xhigh");
    assert_eq!(receipt["stopped"], true);
    assert!(receipt["verified_completions"].as_u64().unwrap() >= 1);
    assert!(!ws
        .manual_review_reasons(&job_id)
        .unwrap()
        .iter()
        .any(|reason| reason.reason == pending_reason(task)));
    let mut current = session.take().unwrap();
    assert_eq!(current.driver.current_url().unwrap(), next);
    assert!(current.completed_selectors.is_empty());
    assert_eq!(current.prior_sections.len(), 1);
    assert_eq!(current.prior_sections[0].completed, ["#given"]);
    assert_eq!(
        current.prior_sections[0].preview.suggestions[0].field_selector,
        "#given"
    );
    for selector in [
        "#applicant-name",
        "#applicant-email",
        "#applicant-portfolio",
        "#referee-email",
    ] {
        assert!(current
            .driver
            .text_value_snapshot(selector)
            .unwrap()
            .value
            .is_empty());
    }
    let replay = current.driver.rehearsal_replay_report().unwrap();
    assert_eq!(replay["cached_non_read_replies"], 0);
    assert_eq!(replay["unmanaged_child_sessions"], 0);
    assert!(current.driver.trace.iter().all(|event| ![
        "typed",
        "clicked",
        "attached",
        "selected",
        "submitted"
    ]
    .iter()
    .any(|action| event.contains(action))));
    let events = std::fs::read_to_string(record_directory.join("events.jsonl")).unwrap();
    let events: Vec<Value> = events
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert!(events
        .iter()
        .any(|event| event["type"] == "navigation_capture_complete"));
    assert!(events
        .iter()
        .any(|event| event["type"] == "navigation_mapping" && event["inference"] == *receipt));

    // A second rescan exercises expiry without loading another model.
    current.ttl = Duration::from_millis(100);
    let id = "uncollected-navigation";
    let revision = begin_pending(&ws, &job_id, id, crate::now()).unwrap();
    assert!(start(
        id.into(),
        current,
        None,
        false,
        None,
        profile,
        (revision, vec![], ModelSource::Ready(Ok(None)))
    )
    .is_ok());
    let deadline = Instant::now() + Duration::from_secs(30);
    let failure = loop {
        if let Some((task, failure)) = pending_failure().unwrap() {
            assert_eq!(task, id);
            break failure;
        }
        assert!(
            Instant::now() < deadline,
            "Unclaimed navigation retained its browser"
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(
        failure.reason.contains("expired before it was collected"),
        "{}",
        failure.reason
    );
    assert!(
        !failure.reason.contains("cleanup was not confirmed"),
        "{}",
        failure.reason
    );
    crate::collect_pending_navigation_failure(&ws).unwrap();
    let failed = api(
        &mut ws,
        &mut session,
        "open-link-status",
        json!({"task_id":id}),
    );
    assert_eq!(failed["status"], "failed");
    assert!(session.is_none());
    assert!(!super::busy());
    let reasons = ws.manual_review_reasons(&job_id).unwrap();
    assert!(!reasons
        .iter()
        .any(|reason| reason.reason == pending_reason(id)));
    assert!(reasons
        .iter()
        .any(|reason| reason.reason.contains("navigation stopped")));
    println!(
        "Native navigation expiry {}",
        json!({"reason":failure.reason,"prior_section_retained":true,"manual_review_saved":true,"replay":replay})
    );
}
