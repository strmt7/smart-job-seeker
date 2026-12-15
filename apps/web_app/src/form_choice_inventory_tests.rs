//! Actual read-only custom-control inventory parity on fictional local pages.
use super::*;
use waypoint_applications::driver::BrowserDriver;

#[test]
#[ignore = "starts local browsers on fictional choice/radio inventory pages; no field changes"]
fn choice_inventory_routes_return_the_exact_native_inventory_and_scope() {
    let mut ws = Workspace::in_memory().unwrap();
    let sid = "fictional-choice-review";
    let profile = json!({});
    for (fixture, route) in [
        ("form_custom_choice_paging.html", "/api/form/custom-choices"),
        (
            "form_custom_radio_required.html",
            "/api/form/custom-radio-groups",
        ),
    ] {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/waypoint_browser/tests/fixtures")
            .join(fixture)
            .canonicalize()
            .unwrap();
        let url = url::Url::from_file_path(fixture).unwrap().to_string();
        let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
        let live = driver.open(&url).unwrap();
        let preview = form_preview::suggest_without_model(live, &profile, "fixture").unwrap();
        let mut session = Some(ReviewSession {
            id: sid.into(),
            job_id: JobIdentityId::new("fictional-choice-job").unwrap(),
            inspection_task_id: "fixture".into(),
            navigation_task_id: None,
            rescan: None,
            inspection_pending_revision: 0,
            experience_revisions: vec![],
            url,
            listing_binding: None,
            profile_digest: Sha256Digest::of(&profile.to_string()),
            preview,
            driver,
            created: Instant::now(),
            ttl: SESSION_TTL,
            filled: false,
            fill_attempted: false,
            completed_selectors: vec![],
            prior_sections: vec![],
            prior_sections_omitted: false,
            selected_choices: vec![],
            answer_drafts: Default::default(),
            visible: false,
            staged_files: vec![],
            attachments: vec![],
            pending_choice_visual: None,
            last_visual_freshness_key: None,
            record: None,
        });
        let current = session.as_mut().unwrap();
        let expected = if route.ends_with("custom-choices") {
            let (inventory, digest) = custom_choice_snapshot(&mut current.driver).unwrap();
            assert_eq!(inventory.choices.len(), 45);
            assert!(inventory.incomplete);
            let can_open = check_choice_page(current).is_ok();
            json!({"choices":inventory.choices,"incomplete":inventory.incomplete,"snapshot_digest":digest,"can_open":can_open,"pending_selected":Value::Null})
        } else {
            let (inventory, digest) = custom_radio_snapshot(&mut current.driver).unwrap();
            assert!(!inventory.groups.is_empty());
            json!({"groups":inventory.groups,"incomplete":inventory.incomplete,"snapshot_digest":digest})
        };
        let (result, actual) = history_answer_source_browser_tests::call_path(
            &mut ws,
            &mut session,
            &json!({"session_id":sid}),
            route,
        );
        result.unwrap();
        assert_eq!(actual, expected);
        let (result, _) = history_answer_source_browser_tests::call_path(
            &mut ws,
            &mut session,
            &json!({"session_id":"other"}),
            route,
        );
        assert!(result.is_err());
        assert!(session
            .as_ref()
            .unwrap()
            .driver
            .trace
            .iter()
            .all(|event| !event.contains("typed")
                && !event.contains("clicked")
                && !event.contains("submitted")));
    }
}
