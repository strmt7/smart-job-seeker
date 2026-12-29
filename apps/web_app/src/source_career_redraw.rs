//! Replace both inputs in an employment fieldset while keeping the pixels unchanged.
//! The model result is synthetic. Browser identity, history checks and entry are native.
use super::{
    configure_frame_replay, fictional_workspace, live_ui::ENTRY, session, Review, INSPECTION,
};
use crate::history_advice_routes::{history_advice_status, history_inputs};
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};
use waypoint_applications::{
    driver::BrowserDriver,
    form_mapping::{BrowserCommand, PacketValue},
};
use waypoint_browser::{rehearsal::RehearsalConfig, CdpDriver};

#[test]
#[ignore = "use tools/qualify_review_ui.py --native-career-redraw with the isolated browser"]
fn career_group_replacement_retires_review_before_entry() {
    let (case, truth) = super::super::grouped_contacts("career-order");
    let profile = truth.profile.as_ref().unwrap();
    // Fragment navigation changes the active step without replacing the form.
    // These controls are separate from the frozen vision corpus.
    let wizard = r##"<style>nav {display:none} nav:target {display:block}</style>
    <style>
    [aria-current=step] {height:28px;line-height:24px}
    .later, .updated, .other-tab, .other-guide {display:none}
    body:has(#tab[open]) .other-tab, body:has(#guide[open]) .other-guide {display:inline}
    body:has(#tab[open]) .first-tab, body:has(#guide[open]) .first-guide {display:none}
    body:has(#switch[open]) .later, body:has(#progress[open]) .updated {display:inline}
    body:has(#switch[open]) .initial, body:has(#progress[open]) .original {display:none}
    </style>
    <div aria-current="step">
      <span class="initial">Enter your most recent completed job</span>
      <span class="later">Enter an earlier completed job</span>
      <span role="status"><span class="original">20%</span><span class="updated">40%</span></span>
    </div>
    <details id="progress"><summary id="progress-toggle">Update progress</summary></details>
    <details id="switch"><summary id="switch-toggle">Change employment step</summary></details>
    <div role="tablist"><span role="tab" aria-selected="true" aria-controls="job-form">
      <span class="first-tab">Current role</span><span class="other-tab">Previous role</span>
    </span></div>
    <div id="instructions"><span class="first-guide">Use the current year</span>
      <span class="other-guide">Use the previous year</span></div>
    <details id="tab"><summary id="tab-toggle">Change tab</summary></details>
    <details id="guide"><summary id="guide-toggle">Change form guidance</summary></details>
    <nav id="first">Employment 1 <a href="#second">Next</a></nav>
    <nav id="second">Employment 2 <a href="#first">Back</a></nav>"##;
    let body = case.html.replacen(
        "<form ",
        r#"<form id="job-form" aria-describedby="instructions" "#,
        1,
    );
    let destinations = r#"
        <a href="https://jobs.example.org/opening-a" aria-labelledby="opening-a-label"><span id="opening-a-label">Apply now</span></a>
        <a href="https://jobs.example.org/opening-b" aria-labelledby="opening-b-label"><span id="opening-b-label">Start application</span></a>
        <a href="https://jobs.example.org/opening-c">Apply now</a>
        <a href="https://jobs.example.org/conflicting">Apply now</a>
        <a href="https://jobs.example.org/conflicting">Submit application</a>"#;
    let html = format!("{wizard}{body}{destinations}");
    let (root, mut driver) = native_fixture("career", &html);
    let mut results = Vec::new();
    for phase in ["pending", "selected", "stable"] {
        let first = format!("{ENTRY}#first");
        let live = driver
            .open(if phase == "stable" { &first } else { ENTRY })
            .unwrap();
        let (ws, job) = fictional_workspace(&root.join(phase), phase, ENTRY).unwrap();
        ws.save_candidate_profile(&profile.to_string()).unwrap();
        let revision =
            crate::form_task::begin_pending(&ws, &job, INSPECTION, crate::now()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(150);
        let preview = crate::form_preview::FormPreview {
            schema: live.schema.clone(),
            suggestions: vec![],
            manual_review: live.walls.clone(),
            model_review_selectors: Default::default(),
        };
        let mut current = session(driver, preview, job, ENTRY, profile, revision, deadline);
        assert!(crate::form_links::controls_are_current(&mut current));
        if phase == "pending" {
            crate::form_links::check_rehearsal_link_change(&mut current);
        }
        let selectors = vec!["#c1".to_string(), "#c5".to_string()];
        let (_, digest) = history_inputs(&ws, &current, "all", &selectors).unwrap();
        let binding =
            json!({"session_id":current.id,"entry_id":"all","selectors":selectors,"digest":digest});
        let record = crate::candidate_history::selected(
            profile["career_history"].as_str().unwrap(),
            &"b".repeat(32),
        )
        .unwrap();
        let answer = |selector: &str, component: &str| {
            let source = crate::history_answer_source::source_digest(&record, component).unwrap();
            let schema =
                waypoint_domain::Sha256Digest::of(&current.preview.schema.schema_hash_input());
            let review = crate::history_answer_source::review_digest(
                &current.id,
                &schema,
                selector,
                source.as_str(),
            );
            json!({"selector":selector,"value":record.values[component],
            "history_source":{"entry_id":record.id,"component":component,
            "source_sha256":source.as_str(),"review_sha256":review.as_str()}})
        };
        let answers = json!([answer("#c1", "employer"), answer("#c5", "start_year")]);
        let request = json!({"session_id":current.id,"reviewed":true,"job_id":phase,"selectors":[],"answers":answers});
        let (width, height) = current.driver.page_dimensions().unwrap();
        let before = current
            .driver
            .screenshot_tile(0., 0., width, height)
            .unwrap();
        super::save_image(&root.join(format!("{phase}-before.png")), &before).unwrap();
        crate::history_advice::TASK.set_completed_fixture(
            phase,
            binding,
            json!({"proposals":answers}),
        );
        if phase != "pending" {
            assert_eq!(
                history_advice_status(&ws, Some(&mut current), phase).unwrap()["status"],
                "complete"
            );
        }
        if phase == "stable" {
            let mut review = Review {
                ws,
                session: Some(current),
                deadline,
            };
            review.post("/api/form/fill", &request).unwrap();
            let filled = review.current().unwrap();
            assert!(filled.fill_attempted && filled.filled && filled.record.is_some());
            let driver_ref = &mut filled.driver;
            driver_ref.verify_text_value("#c1", "Maple Press").unwrap();
            driver_ref.verify_text_value("#c5", "2019").unwrap();
            for selector in ["#c3", "#c4", "#c2", "#c6", "#c8"] {
                driver_ref.verify_text_value(selector, "").unwrap();
            }
            assert_eq!(driver_ref.observed_non_read_requests().unwrap(), 0);
            let image = driver_ref.screenshot_tile(0., 0., width, height).unwrap();
            super::save_image(&root.join("stable-filled.png"), &image).unwrap();
            assert!(image != before);
            results.push(json!({"phase":phase,"untouched":5,"filled":2}));
            check_section_return(&mut review, profile, &answers);
            results.push(json!({"phase":"return","rescans":2,"rejected_batches":2,"verified":2}));
            check_step_change(&mut review, profile, &answers, &root);
            results.push(json!({"phase":"instructions","rescans":2,"rejected_batches":2,"progress_retained":true,"other_context_changes":2}));
            check_wizard_return(&mut review, profile, &answers);
            let done = review.session.take().unwrap();
            let name = done
                .record
                .unwrap()
                .test_directory()
                .file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .to_owned();
            driver = done.driver;
            drop(review);
            let (_, attempt) = name.rsplit_once('-').unwrap();
            check_reopened_wizard(&root.join(phase), &done.job_id, attempt, &answers);
            results.push(json!({"phase":"wizard","rescans":2,"rejected_batches":2,"preserved_edits":1,"archived_batches":1}));
            continue;
        }
        current.driver.replace_career_group().unwrap();
        let remounted = current.driver.inspect_current().unwrap();
        super::live_ui::verify_career_remount(&live, &remounted).unwrap();
        assert!(current.driver.review_binding_changed());
        let after = current
            .driver
            .screenshot_tile(0., 0., width, height)
            .unwrap();
        super::save_image(&root.join(format!("{phase}-after.png")), &after).unwrap();
        assert!(
            before == after,
            "Replacement must preserve the rendered page"
        );
        if phase == "pending" {
            let status = history_advice_status(&ws, Some(&mut current), phase).unwrap();
            assert_eq!(status["status"], "failed");
            assert_eq!(status["inspect_again"], true);
            assert!(status.get("advice").is_none());
        }
        let mut review = Review {
            ws,
            session: Some(current),
            deadline,
        };
        for _ in 0..2 {
            let refusal = review.post("/api/form/fill", &request).unwrap_err();
            assert!(refusal.starts_with("form_changed: "), "{refusal}");
        }
        let current = review.session.take().unwrap();
        assert!(!current.fill_attempted && !current.filled && current.record.is_none());
        assert!(current.preview.review_mode() == crate::form_preview::ReviewMode::InspectAgain);
        driver = current.driver;
        assert!(driver.review_binding_changed());
        for selector in ["#c1", "#c5", "#c3", "#c4", "#c2", "#c6", "#c8"] {
            driver.verify_text_value(selector, "").unwrap();
        }
        assert_eq!(driver.observed_non_read_requests().unwrap(), 0);
        results.push(json!({"phase":phase,"untouched":7,"refusals":2}));
    }
    results
        .push(json!({"phase":"destinations","late_change_refused":true,"conflict_excluded":true}));
    driver.execute(&BrowserCommand::Close).unwrap();
    fs::write(
        root.join("results.private.json"),
        serde_json::to_vec(&results).unwrap(),
    )
    .unwrap();
}

/// Reuse the same input nodes under another heading and then restore the
/// original schema. Previous values can be verified without reauthorizing entry.
fn check_section_return(review: &mut Review, profile: &Value, answers: &Value) {
    let original = review.current().unwrap().id.clone();
    for restore in [false, true] {
        let mut previous = review.session.take().unwrap();
        previous.driver.relabel_career_group(restore).unwrap();
        let old_id = previous.id.clone();
        reinspect(review, previous, profile);
        let current = review.current().unwrap();
        assert_ne!(current.id, old_id);
        assert_ne!(current.id, original);
        assert!(current.requires_field_selection() && current.completed_selectors.is_empty());
        assert_eq!(current.prior_sections.len(), 1);
        let prior = &current.prior_sections[0];
        assert_eq!(prior.inspection_id, original);
        assert_eq!(prior.completed.len(), 2);
        assert_eq!(prior.preview.schema == current.preview.schema, restore);
        assert_eq!(
            current
                .preview
                .manual_review
                .iter()
                .any(|note| note.contains("browser readback matched 2 recorded")),
            restore
        );
        let mut fields = rejected_batch(current, profile, answers);
        current
            .driver
            .verify_text_value("#c1", "Maple Press")
            .unwrap();
        current.driver.verify_text_value("#c5", "2019").unwrap();
        if restore {
            let id = current.id.clone();
            let mut fresh = Vec::new();
            for answer in answers.as_array().unwrap() {
                let source = &answer["history_source"];
                let new = review.post("/api/form/history-value", &json!({"session_id":id,
                    "selector":answer["selector"],"entry_id":source["entry_id"],"component":source["component"]})).unwrap();
                assert_eq!(
                    new["history_source"]["source_sha256"],
                    source["source_sha256"]
                );
                assert_ne!(
                    new["history_source"]["review_sha256"],
                    source["review_sha256"]
                );
                assert_eq!(new["selector"], answer["selector"]);
                assert_eq!(new["value"]["text"], answer["value"]);
                fresh.push(
                    json!({"selector":new["selector"],"value":new["value"]["text"],
                    "history_source":new["history_source"]}),
                );
            }
            crate::history_answer_source::attach(
                &id,
                profile,
                &review.current().unwrap().preview,
                &fresh,
                &mut fields,
            )
            .unwrap();
        }
        assert_eq!(
            review
                .current()
                .unwrap()
                .driver
                .observed_non_read_requests()
                .unwrap(),
            0
        );
    }
}

fn reinspect(review: &mut Review, previous: crate::ReviewSession, profile: &Value) {
    let task = crate::random_id().unwrap();
    let revision =
        crate::form_links::begin_pending(&review.ws, &previous.job_id, &task, crate::now())
            .unwrap();
    crate::form_links::start(
        task.clone(),
        previous,
        None,
        false,
        None,
        profile.clone(),
        (
            revision,
            vec![],
            crate::form_task::ModelSource::WithoutModel(None),
        ),
    )
    .map_err(|(_, message)| message)
    .unwrap();
    loop {
        let result = review
            .post("/api/form/open-link-status", &json!({"task_id":task}))
            .unwrap();
        if result["status"] != "running" {
            assert_eq!(result["status"], "complete", "{}", result["error"]);
            break;
        }
        assert!(Instant::now() < review.deadline);
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn rejected_batch(current: &crate::ReviewSession, profile: &Value, answers: &Value) -> [Value; 2] {
    let mut fields = [
        json!({"selector":"#c1","value":{"text":"Maple Press"}}),
        json!({"selector":"#c5","value":{"text":"2019"}}),
    ];
    assert!(crate::history_answer_source::attach(
        &current.id,
        profile,
        &current.preview,
        answers.as_array().unwrap(),
        &mut fields
    )
    .unwrap_err()
    .contains("different field or inspection"));
    assert!(fields
        .iter()
        .all(|item| item.get("source_career_history").is_none()));

    fields
}

/// Follow only the two local fragment links. The form nodes, field labels
/// and values initially stay identical across the two employment steps.
fn check_wizard_return(review: &mut Review, profile: &Value, answers: &Value) {
    for (label, fragment) in [("Next", "#second"), ("Back", "#first")] {
        let mut prior = review.session.take().unwrap();
        let before = prior.id.clone();
        let links = prior.driver.page_links().unwrap();
        let mut targets = links.iter().filter(|link| link.label == label);
        let target = &targets.next().unwrap().url;
        assert!(targets.next().is_none());
        assert_eq!(target, fragment);
        let url = format!("{ENTRY}{target}");
        let live = prior.driver.open(&url).unwrap();
        assert_eq!(prior.driver.current_url().unwrap(), url);
        assert!(live.schema == prior.preview.schema);
        assert!(prior.driver.review_binding_changed());
        assert!(!crate::form_links::controls_are_current(&mut prior));
        reinspect(review, prior, profile);
        let current = review.current().unwrap();
        assert_ne!(before, current.id);
        assert!(current.requires_field_selection() && current.completed_selectors.is_empty());
        assert_eq!(current.prior_sections.len(), 1);
        assert!(current.preview.schema == current.prior_sections[0].preview.schema);
        rejected_batch(current, profile, answers);
        let notes = &current.preview.manual_review;
        if label == "Next" {
            assert!(notes
                .iter()
                .all(|note| !note.contains("possible earlier section")));
            current.driver.verify_text_value("#c5", "2019").unwrap();
            // Stand in for a manual correction, outside the application fill route.
            current
                .driver
                .execute(&BrowserCommand::Fill {
                    selector: "#c5".into(),
                    value: PacketValue::Text("2020".into()),
                })
                .unwrap();
        } else {
            assert!(
                notes
                    .iter()
                    .any(|note| note.contains("could not be verified or changed")),
                "{notes:?}"
            );
            assert!(notes
                .iter()
                .all(|note| !note.contains("readback matched 2")));
        }
        current.driver.verify_text_value("#c5", "2020").unwrap();
        current
            .driver
            .verify_text_value("#c1", "Maple Press")
            .unwrap();
        for selector in ["#c3", "#c4", "#c2", "#c6", "#c8"] {
            current.driver.verify_text_value(selector, "").unwrap();
        }
        assert_eq!(current.driver.observed_non_read_requests().unwrap(), 0);
    }
}

/// Reopen the persisted attempt after dropping the original workspace.
/// A subsequent manual edit must not rewrite the initial request or appear
/// as a second fill by the application.
fn check_reopened_wizard(
    root: &std::path::Path,
    job: &waypoint_domain::JobIdentityId,
    attempt: &str,
    answers: &Value,
) {
    let ws = waypoint_workspace::Workspace::open(root).unwrap();
    let history = crate::attempt_record::answer_history(&ws, job, attempt, 0).unwrap();
    assert_eq!(history["unreadable"], 0);
    assert_eq!(history["truncated"], false);
    let rows = history["items"].as_array().unwrap();
    assert_eq!(rows.len(), 8);
    assert_eq!(rows[0]["data"]["type"], "fields_requested");
    assert_eq!(rows[1]["data"]["type"], "fill_commands_verified");
    let fields = rows[0]["data"]["fields"].as_array().unwrap();
    assert_eq!(fields.len(), 2);
    for answer in answers.as_array().unwrap() {
        let field = fields
            .iter()
            .find(|row| row["selector"] == answer["selector"])
            .unwrap();
        assert_eq!(field["value"]["text"], answer["value"]);
        let source = &field["source_career_history"];
        assert_eq!(source["current_entry_status"], "entry_unchanged");
        for key in ["entry_id", "component", "source_sha256", "review_sha256"] {
            assert_eq!(source[key], answer["history_source"][key]);
        }
    }
    for row in &rows[2..] {
        assert_eq!(row["data"]["type"], "fields_inspected");
        let fields = row["data"]["fields"].as_array().unwrap();
        assert_eq!(fields.len(), 7);
        assert!(fields.iter().all(|field| field.get("value").is_none()));
    }
    assert_eq!(
        crate::attempt_record::review_summary(root, job, attempt).unwrap()["submission_status"],
        "not_assessed"
    );
}

/// Two native disclosures change only CSS visibility. A counter update
/// should keep the review, while changed instructions require reinspection.
fn check_step_change(
    review: &mut Review,
    profile: &Value,
    answers: &Value,
    root: &std::path::Path,
) {
    let current = review.current().unwrap();
    let url = current.driver.current_url().unwrap();
    let original = current.driver.reviewed_route().unwrap();
    let toggle = |driver: &mut CdpDriver, selector: &str| {
        driver
            .execute(&BrowserCommand::Click {
                selector: selector.into(),
            })
            .unwrap();
        assert_eq!(driver.current_url().unwrap(), url);
    };
    let capture = |driver: &mut CdpDriver, name: &str| {
        let image = driver.screenshot_tile(0., 0., 500., 34.).unwrap();
        super::save_image(&root.join(format!("step-{name}.png")), &image).unwrap();
        image
    };
    let initial = capture(&mut current.driver, "initial");
    toggle(&mut current.driver, "#progress-toggle");
    let updated = capture(&mut current.driver, "progress");
    assert!(updated != initial);
    assert!(crate::form_links::controls_are_current(current));
    for restored in [false, true] {
        let mut previous = review.session.take().unwrap();
        toggle(&mut previous.driver, "#switch-toggle");
        let image = capture(
            &mut previous.driver,
            if restored { "original" } else { "changed" },
        );
        assert_eq!(image == updated, restored);
        let live = previous.driver.inspect_current().unwrap();
        assert!(live.schema == previous.preview.schema);
        assert!(previous.driver.review_binding_changed());
        assert!(!crate::form_links::controls_are_current(&mut previous));
        reinspect(review, previous, profile);
        let fresh = review.current().unwrap();
        assert_eq!(fresh.driver.reviewed_route().unwrap() == original, restored);
        assert!(fresh.requires_field_selection() && fresh.completed_selectors.is_empty());
        assert_eq!(
            fresh
                .preview
                .manual_review
                .iter()
                .any(|note| note.contains("browser readback matched 2 recorded")),
            restored
        );
        rejected_batch(fresh, profile, answers);
        fresh
            .driver
            .verify_text_value("#c1", "Maple Press")
            .unwrap();
        fresh.driver.verify_text_value("#c5", "2019").unwrap();
        assert_eq!(fresh.driver.observed_non_read_requests().unwrap(), 0);
    }

    let fresh = review.current().unwrap();
    for selector in ["#tab-toggle", "#guide-toggle"] {
        toggle(&mut fresh.driver, selector);
        let live = fresh.driver.inspect_current().unwrap();
        assert!(live.schema == fresh.preview.schema);
        assert!(fresh.driver.review_binding_changed(), "{selector}");
        toggle(&mut fresh.driver, selector);
        assert!(crate::form_links::controls_are_current(fresh), "{selector}");
    }
}

/// Launch one named fictional page under the same isolated replay contract.
pub(super) fn native_fixture(name: &str, html: &str) -> (PathBuf, CdpDriver) {
    native_frame_fixture(name, html, None)
}

pub(super) fn native_frame_fixture(
    name: &str,
    html: &str,
    child: Option<(&str, &str)>,
) -> (PathBuf, CdpDriver) {
    assert_eq!(
        std::env::var("WAYPOINT_REVIEW_CONTAINED").as_deref(),
        Ok("1")
    );
    let target = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .unwrap();
    let root = PathBuf::from(std::env::var_os("WAYPOINT_CAREER_PROBE").unwrap())
        .canonicalize()
        .unwrap();
    assert_eq!(root.parent(), Some(target.as_path()));
    assert!(root
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("career-native-"));
    let dir = match name {
        "career" => root.clone(),
        "frame" | "shadow" | "external" | "native" | "widget" | "info" | "together" | "apart"
        | "unowned" | "file_only" | "whole" | "tall" | "oversized" | "vacancies" | "firms"
        | "visibility" | "ordered" | "suggestions" => {
            let path = root.join(name);
            fs::create_dir(&path).unwrap();
            path
        }
        _ => panic!("Unknown native fixture"),
    };
    let content = dir.join("content");
    fs::create_dir(&content).unwrap();
    let entry = "career.html".to_string();
    fs::write(content.join(&entry), html).unwrap();
    let engine = PathBuf::from(std::env::var_os("WAYPOINT_NATIVE_VISION_BROWSER").unwrap())
        .canonicalize()
        .unwrap();
    assert!(engine.starts_with(&target));
    let mut config = RehearsalConfig {
        schema: 1,
        engine_files: crate::job_capture::inventory(&engine).unwrap(),
        engine_root: engine,
        content_root: content,
        content_files: [(entry.clone(), waypoint_domain::sha256_hex(html.as_bytes()))].into(),
        entry,
        seconds: 180,
        replay_manifest: None,
        attachments: None,
    };
    configure_frame_replay(&mut config, &dir, child).unwrap();
    let python = crate::pdf_extract::configured_python().unwrap();
    let (driver, ready) = CdpDriver::launch_rehearsal(&python, config).unwrap();
    assert!(
        ready.appcontainer && ready.capabilities == 0 && !ready.network_isolation.loopback_exempt
    );
    assert_eq!(ready.entry_url, ENTRY);
    (root, driver)
}
