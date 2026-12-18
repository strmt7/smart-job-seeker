//! Replace both inputs in an employment fieldset while keeping the pixels unchanged.
//! The model result is synthetic. Browser identity, history checks and entry are native.
use super::{configure_replay, fictional_workspace, live_ui::ENTRY, session, Review, INSPECTION};
use crate::history_advice_routes::{history_advice_status, history_inputs};
use serde_json::json;
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};
use waypoint_applications::{driver::BrowserDriver, form_mapping::BrowserCommand};
use waypoint_browser::{rehearsal::RehearsalConfig, CdpDriver};

#[test]
#[ignore = "use tools/qualify_review_ui.py --native-career-redraw with the isolated browser"]
fn career_group_replacement_retires_review_before_entry() {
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
    let (case, truth) = super::super::grouped_contacts("career-order");
    let profile = truth.profile.as_ref().unwrap();
    let content = root.join("content");
    fs::create_dir(&content).unwrap();
    let entry = "career.html".to_string();
    fs::write(content.join(&entry), case.html).unwrap();
    let engine = PathBuf::from(std::env::var_os("WAYPOINT_NATIVE_VISION_BROWSER").unwrap())
        .canonicalize()
        .unwrap();
    assert!(engine.starts_with(&target));
    let mut config = RehearsalConfig {
        schema: 1,
        engine_files: crate::job_capture::inventory(&engine).unwrap(),
        engine_root: engine,
        content_root: content,
        content_files: [(
            entry.clone(),
            waypoint_domain::sha256_hex(case.html.as_bytes()),
        )]
        .into(),
        entry,
        seconds: 120,
        replay_manifest: None,
        attachments: None,
    };
    configure_replay(&mut config, &root).unwrap();
    let python = crate::pdf_extract::configured_python().unwrap();
    let (mut driver, ready) = CdpDriver::launch_rehearsal(&python, config).unwrap();
    assert!(
        ready.appcontainer && ready.capabilities == 0 && !ready.network_isolation.loopback_exempt
    );
    assert_eq!(ready.entry_url, ENTRY);
    let mut results = Vec::new();
    for phase in ["pending", "selected", "stable"] {
        let live = driver.open(ENTRY).unwrap();
        let (ws, job) = fictional_workspace(&root.join(phase), phase, ENTRY).unwrap();
        ws.save_candidate_profile(&profile.to_string()).unwrap();
        let revision =
            crate::form_task::begin_pending(&ws, &job, INSPECTION, crate::now()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(90);
        let preview = crate::form_preview::FormPreview {
            schema: live.schema.clone(),
            suggestions: vec![],
            manual_review: live.walls.clone(),
            model_review_selectors: Default::default(),
        };
        let mut current = session(driver, preview, job, ENTRY, profile, revision, deadline);
        assert!(crate::form_links::controls_are_current(&mut current));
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
            json!({"selector":selector,"value":record.values[component],
            "history_source":{"entry_id":record.id,"component":component,
            "source_sha256":crate::history_answer_source::source_digest(&record,component).unwrap().as_str()}})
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
            let filled = review.session.take().unwrap();
            assert!(filled.fill_attempted && filled.filled && filled.record.is_some());
            driver = filled.driver;
            driver.verify_text_value("#c1", "Maple Press").unwrap();
            driver.verify_text_value("#c5", "2019").unwrap();
            for selector in ["#c3", "#c4", "#c2", "#c6", "#c8"] {
                driver.verify_text_value(selector, "").unwrap();
            }
            assert_eq!(driver.observed_non_read_requests().unwrap(), 0);
            let filled = driver.screenshot_tile(0., 0., width, height).unwrap();
            super::save_image(&root.join("stable-filled.png"), &filled).unwrap();
            assert!(filled != before);
            results.push(json!({"phase":phase,"untouched":5,"filled":2}));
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
    driver.execute(&BrowserCommand::Close).unwrap();
    fs::write(
        root.join("results.private.json"),
        serde_json::to_vec(&results).unwrap(),
    )
    .unwrap();
}
