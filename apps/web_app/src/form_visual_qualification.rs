use super::{pending_reason, TEST_TASK_LOCK, TRANSCRIPTION_MISMATCH_REASON};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use waypoint_applications::driver::BrowserDriver;
use waypoint_applications::form_mapping::{BrowserCommand, PacketValue};
use waypoint_domain::{JobIdentityId, Sha256Digest};

#[test]
#[ignore = "requires an isolated fictional page and an owned native model"]
fn live_form_visual_api_checks_reviewed_values_and_freshness() {
    let _lock = TEST_TASK_LOCK.lock().unwrap();
    let target = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .unwrap();
    let manifest = PathBuf::from(std::env::var_os("WAYPOINT_NATIVE_READBACK_FIXTURE").unwrap())
        .canonicalize()
        .unwrap();
    assert!(manifest.starts_with(&target) && manifest.metadata().unwrap().len() <= 128 * 1024);
    let bytes = std::fs::read(&manifest).unwrap();
    assert_eq!(
        waypoint_domain::sha256_hex(&bytes),
        std::env::var("WAYPOINT_NATIVE_READBACK_FIXTURE_SHA256").unwrap()
    );
    let config: waypoint_browser::rehearsal::RehearsalConfig =
        serde_json::from_slice(&bytes).unwrap();
    assert_eq!(config.schema, 1);
    assert!(config.replay_manifest.is_none() && config.attachments.is_none());
    assert!(config
        .content_root
        .canonicalize()
        .unwrap()
        .starts_with(&target));
    let evidence = manifest.parent().unwrap().join("captures");
    std::fs::create_dir(&evidence).unwrap();
    let python = crate::pdf_extract::configured_python().unwrap();
    let (mut driver, ready) =
        waypoint_browser::CdpDriver::launch_rehearsal(&python, config).unwrap();
    assert!(ready.appcontainer && ready.capabilities == 0 && ready.entry_url.starts_with("file:"));
    let url = url::Url::parse(&ready.entry_url).unwrap();
    let live = driver.open(url.as_str()).unwrap();
    let preview = crate::form_preview::suggest_without_model(
        live,
        &json!({"first_name":"Mira", "last_name":"Reed"}),
        "fixture",
    )
    .unwrap();
    assert_eq!(preview.suggestions.len(), 2);
    let completed_selectors = preview
        .suggestions
        .iter()
        .map(|mapping| mapping.field_selector.clone())
        .collect();
    let first = preview
        .schema
        .fields
        .iter()
        .find(|field| field.label == "First name")
        .unwrap()
        .selector
        .clone();
    driver.verify_text_value(&first, "Mira").unwrap();
    let directory = tempfile::tempdir_in(&target).unwrap();
    let mut ws = waypoint_workspace::Workspace::open(directory.path()).unwrap();
    let job = crate::manual_job::add(&mut ws, &json!({"url":"https://example.invalid/visual-fixture","title":"Role","employer":"Fixture"}), 1).unwrap();
    let job_id = JobIdentityId::new(job["id"].as_str().unwrap()).unwrap();
    let attempt = "native-visual-fixture";
    let record = crate::attempt_record::AttemptRecord::start(&ws, &job_id, attempt, 2)
        .unwrap()
        .unwrap();
    let record_directory = record.test_directory().to_owned();
    let mut session = Some(crate::ReviewSession {
        id: "visual-fixture".into(),
        job_id: job_id.clone(),
        inspection_task_id: "fixture".into(),
        navigation_task_id: None,
        rescan: None,
        inspection_pending_revision: 0,
        experience_revisions: vec![],
        url: url.to_string(),
        listing_binding: None,
        profile_digest: Sha256Digest::of("fixture"),
        preview,
        driver,
        created: Instant::now(),
        ttl: Duration::from_secs(120),
        filled: true,
        fill_attempted: true,
        completed_selectors,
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
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let call = |ws: &mut waypoint_workspace::Workspace,
                session: &mut Option<crate::ReviewSession>,
                path: &str,
                value: Value|
     -> Value {
        std::thread::scope(|scope| {
            let client = scope.spawn(move || {
                let body = value.to_string();
                let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
                client.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
                write!(client, "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
                let mut response = String::new();
                client.read_to_string(&mut response).unwrap();
                serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap()
            });
            let (mut server, _) = listener.accept().unwrap();
            if let Err(error) = crate::serve(&mut server, ws, session, "fixture-token", port) {
                crate::json_reply(&mut server, "400 Bad Request", json!({"error":error}));
            }
            drop(server);
            client.join().unwrap()
        })
    };
    let status_path = "/api/form/visual-review-status";
    let mut first_task = None;
    for (case, selector, comparisons) in
        [("segment", None, 2), ("focused", Some(first.as_str()), 1)]
    {
        let started = call(
            &mut ws,
            &mut session,
            "/api/form/visual-review-start",
            json!({"session_id":"visual-fixture","target_selector":selector}),
        );
        let id = started["task_id"]
            .as_str()
            .unwrap_or_else(|| panic!("{started}"));
        assert_eq!(started["record_saved"], true);
        assert_eq!(started["comparisons_truncated"], false);
        assert_eq!(started["target_selector"], json!(selector));
        assert_eq!(started["segments"], 1);
        let screenshot = started["screenshot"].as_str().unwrap();
        std::fs::write(
            evidence.join(format!("{case}.png")),
            STANDARD.decode(screenshot).unwrap(),
        )
        .unwrap();
        assert!(ws
            .manual_review_reasons(&job_id)
            .unwrap()
            .iter()
            .any(|entry| entry.reason == pending_reason(id)));
        let deadline = Instant::now() + Duration::from_secs(470);
        let result = loop {
            let result = call(&mut ws, &mut session, status_path, json!({"task_id":id}));
            if result["status"] != "running" {
                break result;
            }
            assert!(Instant::now() < deadline, "Local vision task timed out");
            std::thread::sleep(Duration::from_millis(250));
        };
        let review = &result["visual_review"];
        let receipt = &review["inference"];
        println!(
            "Form visual evidence {}",
            json!({"case":case,"observations":review["observations"],"comparisons":review["comparisons"],"freshness":result["visual_freshness"],"image_sha256":result["screenshot_hash"],"inference":receipt,"error":result["error"]})
        );
        assert_eq!(result["status"], "complete", "{result}");
        assert_eq!(result["visual_freshness"], "same");
        assert_eq!(result["final_signature_status"], "same");
        assert_eq!(result["record_saved"], true);
        assert_eq!(result["freshness_record_saved"], true);
        assert_eq!(receipt["engine"], "llama.cpp");
        assert_eq!(receipt["context_tokens"], 65_536);
        assert_eq!(receipt["reasoning_effort"], "xhigh");
        assert_eq!(receipt["stopped"], true);
        assert_eq!(receipt["verified_completions"], 1);
        assert_eq!(
            result["screenshot_hash"],
            Sha256Digest::of(screenshot).as_str()
        );
        let compared = review["comparisons"].as_array().unwrap();
        assert_eq!(compared.len(), comparisons);
        let first_readback = compared
            .iter()
            .find(|field| field["label"] == "First name")
            .unwrap();
        assert_eq!(first_readback["status"], "matches_transcription");
        assert_eq!(first_readback["dom_status"], "matches");
        let observations = review["observations"].as_array().unwrap();
        let observed = |label: &str, value: &str| {
            let full_page_label = format!("Fictional application review — {label}");
            observations.iter().any(|item| {
                item["visible_value"] == value
                    && (item["label"] == label
                        || (selector.is_none() && item["label"] == full_page_label))
            })
        };
        assert!(observed("First name", "Mira"));
        if selector.is_none() {
            let last_readback = compared
                .iter()
                .find(|field| field["label"] == "Last name")
                .unwrap();
            assert_eq!(last_readback["status"], "differs_from_transcription");
            assert!(observed("Last name", "Kearns"));
            first_task = Some(id.to_owned());
        }
        let saved =
            crate::attempt_record::saved_visual_result(directory.path(), &job_id, attempt, id)
                .unwrap();
        assert_eq!(saved["visual_review"]["inference"], *receipt);
        assert_eq!(
            saved["visual_review"]["observations"],
            review["observations"]
        );
        assert!(!ws
            .manual_review_reasons(&job_id)
            .unwrap()
            .iter()
            .any(|entry| entry.reason == pending_reason(id)));
    }
    let id = first_task.unwrap();
    let driver = &mut session.as_mut().unwrap().driver;
    driver
        .execute(&BrowserCommand::Fill {
            selector: first,
            value: PacketValue::Text("A different fixture value".into()),
        })
        .unwrap();
    let stale = call(&mut ws, &mut session, status_path, json!({"task_id":id}));
    assert_eq!(stale["visual_freshness"], "changed");
    assert!(stale["visual_review"]["comparisons"]
        .as_array()
        .unwrap()
        .iter()
        .all(|item| item["status"] != "matches_transcription"));
    let reasons = ws.manual_review_reasons(&job_id).unwrap();
    assert!(reasons
        .iter()
        .any(|item| item.reason == TRANSCRIPTION_MISMATCH_REASON));
    assert!(reasons
        .iter()
        .any(|item| item.reason == "Form changed during visual review"));
    let events = std::fs::read_to_string(record_directory.join("events.jsonl")).unwrap();
    let changed = events
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find(|event| {
            event["type"] == "visual_freshness_checked"
                && event["task_id"] == id
                && event["status"] == "changed"
        })
        .unwrap();
    std::fs::copy(
        record_directory.join(changed["screenshot"].as_str().unwrap()),
        evidence.join("changed.png"),
    )
    .unwrap();
    let mut moved = url;
    moved.set_fragment(Some("after-review"));
    session
        .as_mut()
        .unwrap()
        .driver
        .open(moved.as_str())
        .unwrap();
    let stale_page = call(&mut ws, &mut session, status_path, json!({"task_id":id}));
    assert!(stale_page["error"]
        .as_str()
        .is_some_and(|error| error.contains("no longer current")));
    assert!(session
        .as_ref()
        .unwrap()
        .driver
        .trace
        .iter()
        .all(|event| !event.contains("clicked") && !event.contains("submitted")));
    println!(
        "Form visual stale {}",
        json!({"freshness":stale["visual_freshness"],"changed_image_saved":true,"manual_review":true,"changed_url_refused":true})
    );
    session
        .as_mut()
        .unwrap()
        .driver
        .execute(&BrowserCommand::Close)
        .unwrap();
}
