//! Actual loopback value readback on the local fictional form; no sealed lesson,
//! model, field write or external page is needed for this read-only fixture.
use super::*;
use waypoint_applications::driver::BrowserDriver;

#[test]
#[ignore = "starts one headless browser on the fictional existing-value form; readback only"]
fn exact_existing_value_snapshots_preserve_the_original_reader_digest_and_field_scope() {
    let mut ws = Workspace::in_memory().unwrap();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/form-existing-value.html")
        .canonicalize()
        .unwrap();
    let url = url::Url::from_file_path(fixture).unwrap().to_string();
    let job = JobIdentityId::new("fictional-value-snapshot").unwrap();
    ws.import_job(waypoint_store::StoredJob {
        id: job.clone(),
        title: "Fictional role".into(),
        employer: "Example".into(),
        location: String::new(),
        state: ApplicationState::Shortlisted,
        canonical_url: Some(url.clone()),
        content_hash: None,
        first_seen: None,
        last_seen: None,
        remote: false,
        source: "user_supplied_url".into(),
        requisition_id: None,
        posted_at: None,
    })
    .unwrap();
    let profile = json!({});
    ws.save_candidate_profile(&profile.to_string()).unwrap();
    let mut driver = waypoint_browser::CdpDriver::launch(vec![]).unwrap();
    let live = driver.open(&url).unwrap();
    let id = "fictional-value-review";
    let prefill = format!("prefill-{id}");
    let mut session = Some(ReviewSession {
        id: id.into(),
        job_id: job,
        inspection_task_id: "fixture-inspection".into(),
        navigation_task_id: None,
        rescan: None,
        inspection_pending_revision: 0,
        experience_revisions: vec![],
        url,
        listing_binding: None,
        profile_digest: Sha256Digest::of(&profile.to_string()),
        preview: form_preview::FormPreview {
            schema: live.schema,
            suggestions: vec![],
            manual_review: vec![],
            model_review_selectors: Default::default(),
        },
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
    let request =
        |ws: &mut Workspace, session: &mut Option<ReviewSession>, route: &str, selector: &str| {
            history_answer_source_browser_tests::call_path(
                ws,
                session,
                &json!({"session_id":id,"selector":selector}),
                route,
            )
        };
    let text = session
        .as_mut()
        .unwrap()
        .driver
        .text_value_snapshot("#second")
        .unwrap();
    let expected =
        json!({"text":text,"digest":form_preview::text_snapshot_digest(&prefill,"#second",&text)});
    assert_eq!(text.value, "Existing answer");
    let (result, actual) = request(&mut ws, &mut session, "/api/form/text-snapshot", "#second");
    result.unwrap();
    assert_eq!(actual, expected);
    let (result, again) = request(&mut ws, &mut session, "/api/form/text-snapshot", "#second");
    result.unwrap();
    assert_eq!(again, expected);
    let selection = session
        .as_mut()
        .unwrap()
        .driver
        .selected_option_snapshot("#existing-choice")
        .unwrap();
    assert_eq!(selection.label, "Alpha");
    let expected = json!({"selection":selection,"digest":form_preview::selection_snapshot_digest(&prefill,"#existing-choice",&selection)});
    let (result, actual) = request(
        &mut ws,
        &mut session,
        "/api/form/selection-snapshot",
        "#existing-choice",
    );
    result.unwrap();
    assert_eq!(actual, expected);
    for (selector, kind) in [
        ("#previous-check", "checkbox"),
        ("#previous-multi", "multi"),
        ("#previous-radio", "radio"),
    ] {
        let choice = session
            .as_mut()
            .unwrap()
            .driver
            .choice_snapshot(selector, kind)
            .unwrap();
        let expected = json!({"choice":choice,"digest":form_preview::choice_snapshot_digest(&prefill,selector,&choice)});
        let (result, actual) =
            request(&mut ws, &mut session, "/api/form/choice-snapshot", selector);
        result.unwrap();
        assert_eq!(actual, expected);
    }
    for (route, selector) in [
        ("/api/form/text-snapshot", "#existing-choice"),
        ("/api/form/selection-snapshot", "#second"),
        ("/api/form/choice-snapshot", "#second"),
    ] {
        assert_eq!(
            request(&mut ws, &mut session, route, selector)
                .0
                .unwrap_err(),
            "This field requires manual handling"
        );
    }
    assert_eq!(
        request(&mut ws, &mut session, "/api/form/text-snapshot", "#missing")
            .0
            .unwrap_err(),
        "Field is no longer present"
    );
    session
        .as_mut()
        .unwrap()
        .preview
        .model_review_selectors
        .insert("#second".into());
    assert_eq!(
        request(&mut ws, &mut session, "/api/form/text-snapshot", "#second")
            .0
            .unwrap_err(),
        "This field requires manual handling"
    );
    session
        .as_mut()
        .unwrap()
        .preview
        .model_review_selectors
        .clear();
    session
        .as_mut()
        .unwrap()
        .preview
        .schema
        .fields
        .iter_mut()
        .find(|f| f.selector == "#second")
        .unwrap()
        .sensitive = true;
    assert_eq!(
        request(&mut ws, &mut session, "/api/form/text-snapshot", "#second")
            .0
            .unwrap_err(),
        "This field requires manual handling"
    );
    let current = session.as_mut().unwrap();
    current
        .preview
        .schema
        .fields
        .iter_mut()
        .find(|f| f.selector == "#second")
        .unwrap()
        .sensitive = false;
    assert!(!current.fill_attempted);
    assert!(current
        .driver
        .trace
        .iter()
        .all(|event| !event.contains("typed") && !event.contains("submitted")));
    current.filled = true;
    for (route, selector) in [
        ("/api/form/text-snapshot", "#second"),
        ("/api/form/selection-snapshot", "#existing-choice"),
        ("/api/form/choice-snapshot", "#previous-check"),
    ] {
        assert_eq!(
            request(&mut ws, &mut session, route, selector)
                .0
                .unwrap_err(),
            "Form session expired or already filled"
        );
    }
}
