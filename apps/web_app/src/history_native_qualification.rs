//! Exercise production history routes with the owned runtime and an isolated form.
use crate::{history_advice, http_server::Request, ReviewSession, Workspace};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use waypoint_applications::{driver::BrowserDriver, form_mapping::BrowserCommand};
use waypoint_domain::{ApplicationState, JobIdentityId, Sha256Digest};

fn api(ws: &mut Workspace, session: &mut Option<ReviewSession>, route: &str, body: Value) -> Value {
    let mut response = Vec::new();
    let request = Request {
        method: "POST".into(),
        path: format!("/api/form/history-advice-{route}"),
        filename: String::new(),
        body: body.to_string().into_bytes(),
    };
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
        .position(|bytes| bytes == b"\r\n\r\n")
        .unwrap()
        + 4;
    serde_json::from_slice(&response[offset..]).unwrap()
}

fn until(
    ws: &mut Workspace,
    session: &mut Option<ReviewSession>,
    task: &str,
    accept: impl Fn(&Value) -> bool,
) -> Value {
    let deadline = Instant::now() + crate::local_advice::RUN_BUDGET;
    loop {
        let result = api(ws, session, "status", json!({"task_id":task}));
        if result["status"] != "running" || accept(&result) {
            return result;
        }
        assert!(
            Instant::now() < deadline,
            "History task exceeded its qualification deadline"
        );
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[test]
#[ignore = "requires an isolated fictional form and an owned native model"]
fn native_history_api_preserves_checked_records_and_cancellation() {
    let target = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .unwrap();
    let manifest = PathBuf::from(std::env::var_os("WAYPOINT_NATIVE_HISTORY_FIXTURE").unwrap())
        .canonicalize()
        .unwrap();
    assert!(manifest.starts_with(&target) && manifest.metadata().unwrap().len() <= 128 * 1024);
    let bytes = std::fs::read(&manifest).unwrap();
    assert_eq!(
        waypoint_domain::sha256_hex(&bytes),
        std::env::var("WAYPOINT_NATIVE_HISTORY_FIXTURE_SHA256").unwrap()
    );
    let config: waypoint_browser::rehearsal::RehearsalConfig =
        serde_json::from_slice(&bytes).unwrap();
    assert!(config.schema == 1 && config.replay_manifest.is_none() && config.attachments.is_none());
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
    assert!(ready.appcontainer && ready.capabilities == 0 && ready.entry_url.starts_with("file:"));
    let employment = "a".repeat(32);
    let past = "b".repeat(32);
    let education = "c".repeat(32);
    let unchecked = "d".repeat(32);
    let history = json!({"version":1,"employment":[
        {"id":employment,"employer":"Fictional Engineering","title":"Systems Engineer","start_date":"2020-06","current":true,"reviewed":true},
        {"id":past,"employer":"Fictional Prior Works","title":"Design Engineer","start_date":"2016-02","end_date":"2019-10","reviewed":true},
        {"id":unchecked,"employer":"Unchecked Fictional","title":"Unconfirmed Role","current":true,"reviewed":false}
    ],"education":[{"id":education,"institution":"Fictional Institute","qualification":"BSc Engineering","reviewed":true}]}).to_string();
    let profile = json!({"career_history":history});
    let live = driver.open(&ready.entry_url).unwrap();
    let preview =
        crate::form_preview::suggest_without_model(live, &profile, "qualification fixture")
            .unwrap();
    let directory = tempfile::tempdir_in(&target).unwrap();
    let mut ws = Workspace::open(directory.path()).unwrap();
    ws.save_candidate_profile(&profile.to_string()).unwrap();
    let url = "https://example.invalid/native-history-fixture";
    let job = crate::manual_job::add(
        &mut ws,
        &json!({"url":url,"title":"Role","employer":"Fixture"}),
        1,
    )
    .unwrap();
    let job_id = JobIdentityId::new(job["id"].as_str().unwrap()).unwrap();
    ws.set_state(&job_id, ApplicationState::Shortlisted)
        .unwrap();
    let mut session = Some(ReviewSession {
        id: "history-fixture".into(),
        job_id,
        inspection_task_id: "fixture".into(),
        inspection_pending_revision: 0,
        experience_revisions: vec![],
        url: url.into(),
        route_binding: None,
        profile_digest: Sha256Digest::of(&profile.to_string()),
        preview,
        driver,
        created: Instant::now(),
        ttl: Duration::from_secs(120),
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
        record: None,
    });
    let start = |ws: &mut Workspace,
                 session: &mut Option<ReviewSession>,
                 entry: &str,
                 selectors: &[&str]| {
        let request =
            json!({"session_id":"history-fixture","entry_id":entry,"selectors":selectors});
        let response = api(ws, session, "start", request);
        let id = response["task_id"]
            .as_str()
            .unwrap_or_else(|| panic!("History start failed: {response}"));
        assert!(response["expires_in_seconds"].as_u64().unwrap() >= 595);
        id.to_owned()
    };
    let selected_fields = ["#work-company", "#work-title", "#work-month"];
    let whole_fields = [
        "#work-company",
        "#past-company",
        "#school-name",
        "#work-month",
        "#referee-company",
    ];
    let excluded = api(
        &mut ws,
        &mut session,
        "start",
        json!({"session_id":"history-fixture","entry_id":"all","selectors":["#salary"]}),
    );
    assert!(excluded["error"]
        .as_str()
        .is_some_and(|error| error.contains("unavailable")));
    assert_eq!(history_advice::TASK.pending().unwrap()["active"], false);
    let batch_only = std::env::var("WAYPOINT_NATIVE_HISTORY_BATCH_ONLY").as_deref() == Ok("1");
    let mut last_task = String::new();
    for (case, entry, fields, minimum_completions) in [
        (
            "selected",
            employment.as_str(),
            selected_fields.as_slice(),
            1,
        ),
        ("automatic", "auto", selected_fields.as_slice(), 2),
        ("whole", "all", whole_fields.as_slice(), 2),
    ] {
        if batch_only && entry != "all" {
            continue;
        }
        let task = start(&mut ws, &mut session, entry, fields);
        let result = until(&mut ws, &mut session, &task, |_| false);
        println!(
            "Native history outcome {}",
            json!({"case":case,"result":result})
        );
        assert_eq!(result["status"], "complete", "{result}");
        assert!(result.get("binding").is_none());
        let advice = &result["advice"];
        let receipt = &advice["inference"];
        assert_eq!(receipt["engine"], "llama.cpp");
        assert_eq!(receipt["context_tokens"], 65_536);
        assert_eq!(receipt["reasoning_effort"], "xhigh");
        assert_eq!(receipt["stopped"], true);
        assert!(receipt["verified_completions"].as_u64().unwrap() >= minimum_completions);
        let expected = [
            (
                "#work-company",
                employment.as_str(),
                "employer",
                json!({"text":"Fictional Engineering"}),
            ),
            (
                "#work-title",
                employment.as_str(),
                "title",
                json!({"text":"Systems Engineer"}),
            ),
            (
                "#work-month",
                employment.as_str(),
                "start_year_month",
                json!({"date":"2020-06"}),
            ),
            (
                "#past-company",
                past.as_str(),
                "employer",
                json!({"text":"Fictional Prior Works"}),
            ),
            (
                "#school-name",
                education.as_str(),
                "institution",
                json!({"text":"Fictional Institute"}),
            ),
        ];
        let proposals = advice["proposals"].as_array().unwrap();
        let desired_count = if entry == "all" { 4 } else { 3 };
        assert_eq!(proposals.len(), desired_count);
        for (selector, entry_id, component, value) in expected
            .iter()
            .filter(|(selector, ..)| fields.contains(selector))
        {
            let proposal = proposals
                .iter()
                .find(|item| item["selector"] == *selector)
                .unwrap();
            assert_eq!(proposal["entry_id"], *entry_id);
            assert_eq!(proposal["component"], *component);
            assert_eq!(proposal["value"], *value);
            let saved = crate::candidate_history::selected(&history, entry_id).unwrap();
            let digest = crate::history_answer_source::source_digest(&saved, component).unwrap();
            assert_eq!(proposal["source_sha256"], digest.as_str());
            if entry == "all" {
                assert_eq!(proposal["semantic_check"]["status"], "supported");
            }
        }
        if entry == "auto" {
            assert_eq!(advice["selection"]["basis"], "current");
            assert_eq!(advice["entry_id"], employment);
        }
        if entry == "all" {
            assert_eq!(advice["processed_fields"], fields.len());
            let manual = advice["manual_review"].as_array().unwrap();
            assert!(manual
                .iter()
                .any(|item| item["selector"] == "#referee-company"
                    && item["reason"] == "wrong_subject"));
            assert_eq!(manual.len(), 1);
        }
        last_task = task;
    }

    ws.save_candidate_profile("{}").unwrap();
    let stale = api(
        &mut ws,
        &mut session,
        "status",
        json!({"task_id":last_task}),
    );
    assert_eq!(stale["status"], "failed");
    assert!(stale["advice"].is_null());
    ws.save_candidate_profile(&profile.to_string()).unwrap();
    assert_eq!(
        api(
            &mut ws,
            &mut session,
            "status",
            json!({"task_id":last_task})
        )["status"],
        "failed"
    );

    let task = start(&mut ws, &mut session, "all", &selected_fields);
    let running = until(&mut ws, &mut session, &task, |result| {
        result["progress"]["model_calls"] == 1
    });
    assert_eq!(running["status"], "running", "{running}");
    let cancel = |ws: &mut Workspace, session: &mut Option<ReviewSession>, session_id: &str| {
        api(
            ws,
            session,
            "cancel",
            json!({"task_id":task,"session_id":session_id}),
        )
    };
    assert!(cancel(&mut ws, &mut session, "other-fixture")["error"].is_string());
    assert_eq!(
        cancel(&mut ws, &mut session, "history-fixture")["cancel_requested"],
        true
    );
    let cancelled = until(&mut ws, &mut session, &task, |_| false);
    println!(
        "Native history cancellation {}",
        json!({"progress":running["progress"],"stale_profile_rejected":true,"sensitive_field_rejected":true,"result":cancelled})
    );
    assert_eq!(cancelled["status"], "complete", "{cancelled}");
    assert_eq!(cancelled["advice"]["cancelled"], true);
    assert_eq!(cancelled["advice"]["proposals"], json!([]));
    assert_eq!(cancelled["advice"]["inference"]["stopped"], true);
    assert_eq!(history_advice::TASK.pending().unwrap()["active"], false);
    let driver = &mut session.as_mut().unwrap().driver;
    assert!(driver.trace.iter().all(|entry| ![
        "typed",
        "clicked",
        "attached",
        "selected",
        "submitted"
    ]
    .iter()
    .any(|action| entry.contains(action))));
    driver.execute(&BrowserCommand::Close).unwrap();
}
