//! Offline frame identity, visual focus and shadow-root instruction checks.
use super::{
    career_redraw::native_fixture, fictional_workspace, live_ui::ENTRY, session, Review, INSPECTION,
};
use serde_json::json;
use std::{
    fs,
    time::{Duration, Instant},
};
use waypoint_applications::{driver::BrowserDriver, form_mapping::BrowserCommand};

use waypoint_browser::FixtureRemount;

const FRAME: &str = r#"<!doctype html><meta charset="utf-8">
<style>body {font:18px sans-serif;margin:20px} iframe{display:block;width:600px;height:220px;border:0}</style>
<aside id="sidebar">Fictional employer</aside>
<iframe id="job" title="Applicant information" srcdoc="<!doctype html>
<style>body{font:18px sans-serif}input{font:inherit;display:block;margin:6px 0 16px}</style>
<div aria-current='step'>Personal details</div>
<form id='contact'><label for='given'>First name</label><input id='given'>
<label for='family'>Last name</label><input id='family'></form>"></iframe>
<a href="https://jobs.example.org/details">Apply now</a>"#;

const SHADOW: &str = r#"<!doctype html><meta charset="utf-8">
<div id="job"><template shadowrootmode="open">
<style>:host {display:block} .later{display:none} details[open] ~ p .later{display:inline}
details[open] ~ p .first{display:none}</style>
<details><summary id="change">Change step</summary></details>
<p id="guide"><span class="first">Current location</span><span class="later">Preferred location</span></p>
<form aria-describedby="guide"><label for="city">City</label><input id="city"></form>
</template></div>"#;

#[test]
#[ignore = "use tools/qualify_review_ui.py --native-embedded-review with the isolated browser"]
fn embedded_owner_replacement_retires_review() {
    let (root, mut driver) = native_fixture("frame", FRAME);
    let mut results = Vec::new();
    for phase in ["unchanged", "sibling", "owner", "form"] {
        let live = driver.open(ENTRY).unwrap();
        assert_eq!(live.schema.fields.len(), 2, "{:?}", live.walls);
        assert!(live.walls.is_empty(), "{:?}", live.walls);
        let given = live.schema.fields[0].selector.clone();
        let family = live.schema.fields[1].selector.clone();
        assert!(
            given.starts_with("waypoint-frame:") && given.ends_with(":#given"),
            "{given}"
        );
        assert!(family.ends_with(":#family"));
        let (ws, job) = fictional_workspace(&root.join(phase), phase, ENTRY).unwrap();
        let profile = json!({"first_name":"Avery"});
        ws.save_candidate_profile(&profile.to_string()).unwrap();
        let revision =
            crate::form_task::begin_pending(&ws, &job, INSPECTION, crate::now()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(90);
        let preview = crate::form_preview::FormPreview {
            schema: live.schema.clone(),
            suggestions: vec![],
            manual_review: vec![],
            model_review_selectors: Default::default(),
        };
        let mut current = session(driver, preview, job, ENTRY, &profile, revision, deadline);
        assert!(crate::form_links::controls_are_current(&mut current));
        let links = crate::form_links::link_choices(&mut current.driver).unwrap();
        assert_eq!(links.likely.len(), 1);
        let request = json!({"session_id":current.id,"reviewed":true,"job_id":phase,
            "selectors":[],"answers":[{"selector":given,"value":"Avery"}]});
        let before = current.driver.screenshot_tile(0., 0., 660., 300.).unwrap();
        super::save_image(&root.join(format!("{phase}-before.png")), &before).unwrap();
        let changed = matches!(phase, "owner" | "form");
        let navigation = crate::form_links::rehearsal_navigation_check(
            &mut current,
            &links.likely[0],
            |during_capture| {
                if phase != "unchanged" {
                    during_capture
                        .driver
                        .remount_fixture_frame_node(match phase {
                            "owner" => FixtureRemount::Frame,
                            "form" => FixtureRemount::Form,
                            _ => FixtureRemount::Sidebar,
                        })
                        .unwrap();
                }
            },
        );
        let fresh = current.driver.inspect_current().unwrap();
        assert_eq!(current.driver.current_url().unwrap(), ENTRY);
        assert_eq!(fresh.schema.fields.len(), 2, "{:?}", fresh.walls);
        let new_given = &fresh.schema.fields[0].selector;
        let new_family = &fresh.schema.fields[1].selector;
        assert_eq!(given != *new_given, phase == "owner");
        assert_eq!(family != *new_family, phase == "owner");
        if phase != "owner" {
            assert_eq!(
                serde_json::to_vec(&live.schema).unwrap(),
                serde_json::to_vec(&fresh.schema).unwrap()
            );
        }
        if changed {
            assert!(navigation.unwrap_err().contains("page changed"));
        } else {
            navigation.unwrap();
        }
        for (old, new) in live.schema.fields.iter().zip(&fresh.schema.fields) {
            assert_eq!(old.label, new.label);
            assert_eq!(old.field_type, new.field_type);
        }
        assert_eq!(current.driver.review_binding_changed(), changed);
        assert_eq!(
            crate::form_links::link_choices(&mut current.driver)
                .unwrap()
                .likely,
            links.likely
        );
        let after = current.driver.screenshot_tile(0., 0., 660., 300.).unwrap();
        super::save_image(&root.join(format!("{phase}-after.png")), &after).unwrap();
        assert!(before == after, "{phase} changed the rendered page");
        let mut review = Review {
            ws,
            session: Some(current),
            deadline,
        };
        if changed {
            for _ in 0..2 {
                let error = review.post("/api/form/fill", &request).unwrap_err();
                assert!(error.starts_with("form_changed: "), "{error}");
            }
            let retired = review.current().unwrap();
            assert!(!retired.fill_attempted && retired.record.is_none());
            retired.driver.verify_text_value(new_given, "").unwrap();
            results
                .push(json!({"phase":phase,"refusals":2,"untouched":2,"navigation_refused":true}));
        } else {
            review.post("/api/form/fill", &request).unwrap();
            let filled = review.current().unwrap();
            assert!(filled.filled && filled.record.is_some());
            filled.driver.verify_text_value(new_given, "Avery").unwrap();
            filled.driver.verify_text_value(new_family, "").unwrap();
            if phase == "unchanged" {
                let focus = json!({"session_id":filled.id,"selector":given});
                let evidence = review.post("/api/form/visual-focus", &focus).unwrap();
                assert_eq!(evidence["record_saved"], true);
                assert_eq!(evidence["visual_freshness"], "same");
                assert_eq!(evidence["verified_count"], 1);
                assert_eq!(evidence["value_retained"], true);
                let filled = review.current().unwrap();
                filled
                    .driver
                    .remount_fixture_frame_node(FixtureRemount::Frame)
                    .unwrap();
                let replaced = filled.driver.inspect_current().unwrap();
                assert_eq!(replaced.schema.fields.len(), 2);
                assert_ne!(replaced.schema.fields[0].selector, given);
                assert!(filled.driver.review_binding_changed());
                let error = review
                    .post("/api/form/visual-focus", &focus)
                    .map(|_| ())
                    .unwrap_err();
                assert!(error.contains("Form changed"), "{error}");
                results.push(json!({"phase":phase,"filled":1,"focus_verified":true,"stale_focus_refused":true}));
            } else {
                results.push(json!({"phase":phase,"filled":1}));
            }
        }
        driver = review.session.take().unwrap().driver;
        if phase != "unchanged" {
            driver.verify_text_value(new_family, "").unwrap();
        }
        assert_eq!(driver.observed_non_read_requests().unwrap(), 0);
    }
    let baseline = driver.open(ENTRY).unwrap();
    driver.bind_form_review();
    let stable = driver
        .inspect_during_fixture_remount(FixtureRemount::Sidebar)
        .unwrap();
    assert_eq!(stable, baseline);
    assert!(!driver.review_binding_changed());
    let changed = driver
        .inspect_during_fixture_remount(FixtureRemount::Form)
        .unwrap();
    assert_eq!(changed.schema, baseline.schema);
    assert!(changed
        .walls
        .iter()
        .any(|wall| wall == waypoint_browser::CHANGED_DURING_INSPECTION));
    assert!(driver.review_binding_changed());
    for field in &baseline.schema.fields {
        driver.verify_text_value(&field.selector, "").unwrap();
    }
    assert_eq!(driver.observed_non_read_requests().unwrap(), 0);
    results.push(
        json!({"phase":"during_scan","sidebar_preserved":true,"owner_retired":true,"untouched":2}),
    );
    let baseline = driver.open(ENTRY).unwrap();
    driver.bind_form_review();
    let changed = driver
        .inspect_during_fixture_remount(FixtureRemount::Question)
        .unwrap();
    assert!(changed
        .walls
        .iter()
        .any(|wall| wall == waypoint_browser::CHANGED_DURING_INSPECTION));
    assert!(driver.review_binding_changed());
    assert_eq!(changed.schema.fields[0].label, "Preferred name");
    assert_eq!(changed.schema.fields.len(), baseline.schema.fields.len());
    for (old, new) in baseline.schema.fields.iter().zip(&changed.schema.fields) {
        assert_eq!(old.selector, new.selector);
        driver.verify_text_value(&old.selector, "").unwrap();
    }
    assert_eq!(driver.observed_non_read_requests().unwrap(), 0);
    results.push(json!({"phase":"question_edit","label_refreshed":true,"untouched":2}));
    check_partial(&root, driver);
    results.push(json!({"phase":"late_listing","requested":2,"verified":1,"other_attempts":0,"retry_refused":true}));

    results.push(json!({"phase":"expiry","interruptions":1,"indexed":1,"archive_preserved":true}));
    let (_, mut shadow) = native_fixture("shadow", SHADOW);
    let live = shadow.open(ENTRY).unwrap();
    assert_eq!(live.schema.fields.len(), 1, "{:?}", live.walls);
    let selector = &live.schema.fields[0].selector;
    assert!(selector.starts_with("waypoint-shadow:"), "{selector}");
    let prefix = selector.strip_suffix("#city").unwrap();
    shadow.bind_form_review();
    shadow.inspect_current().unwrap();
    assert!(!shadow.review_binding_changed());
    shadow
        .execute(&BrowserCommand::Click {
            selector: format!("{prefix}#change"),
        })
        .unwrap();
    let changed = shadow.inspect_current().unwrap();
    assert!(live.schema == changed.schema);
    assert!(shadow.review_binding_changed());
    shadow.verify_text_value(selector, "").unwrap();
    assert_eq!(shadow.observed_non_read_requests().unwrap(), 0);
    shadow.execute(&BrowserCommand::Close).unwrap();
    results.push(json!({"phase":"shadow","stable":true,"guidance_changed":true}));
    fs::write(
        root.join("results.private.json"),
        serde_json::to_vec(&results).unwrap(),
    )
    .unwrap();
}

#[test]
#[ignore = "use tools/qualify_review_ui.py --native-origin-review with the isolated browser"]
fn separate_origin_review_classifies_widgets() {
    const CHILD: &str = "https://apply.fixture.invalid/questions.html";
    let parent = format!(
        r#"<!doctype html><label>First name<input id="first"></label>
        <iframe title="Details" src="{CHILD}" style="display:block;width:500px;height:160px"></iframe>"#
    );
    let mut results = Vec::new();
    results.push(check_external_entry());
    let cases = [
        ("native", "<label>City<input></label>", true),
        ("info", "<p>Open Monday to Friday</p>", false),
        ("widget", "<div role='combobox' tabindex='0' aria-expanded='false' aria-label='City'>Choose a city</div>", true),
    ];
    for (phase, body, expected) in cases {
        let html = format!("<!doctype html><style>body{{font:20px sans-serif}}</style>{body}");
        let (root, mut driver) =
            super::career_redraw::native_frame_fixture(phase, &parent, Some((CHILD, &html)));
        let live = driver.open(ENTRY).unwrap();
        let image = driver.screenshot_tile(0., 0., 560., 220.).unwrap();
        super::save_image(&root.join(format!("{phase}.png")), &image).unwrap();
        assert_eq!(live.schema.fields.len(), 1, "{phase} {:?}", live.walls);
        assert_eq!(live.schema.fields[0].selector, "#first");
        driver.verify_text_value("#first", "").unwrap();
        assert_eq!(driver.observed_non_read_requests().unwrap(), 0);
        driver.execute(&BrowserCommand::Close).unwrap();
        let detected = live
            .walls
            .iter()
            .any(|wall| wall == waypoint_browser::INACCESSIBLE_FRAME_FORM_REVIEW);
        assert!(
            !live
                .walls
                .iter()
                .any(|wall| wall == waypoint_browser::ISOLATED_FRAME_INSPECTION_UNAVAILABLE),
            "{phase} {:?}",
            live.walls
        );
        assert!(live
            .walls
            .iter()
            .any(|wall| wall == waypoint_browser::UNINSPECTED_FRAME_REVIEW));
        assert_eq!(detected, expected, "{phase} {:?}", live.walls);
        results.push(
            json!({"phase":phase,"detected":detected,"manual":true,"parent_fields":1,"writes":0}),
        );
        fs::write(
            root.join("results.private.json"),
            serde_json::to_vec(&results).unwrap(),
        )
        .unwrap();
    }
}

/// Parent and child deliberately reuse the same selector and label.
fn check_external_entry() -> serde_json::Value {
    const CHILD: &str = "https://apply.example.invalid/questions.html";
    const INPUT: &str =
        "<label for='first'>First name</label><input id='first' autocomplete='given-name'>";
    let parent = format!(
        r#"<!doctype html>{INPUT}
        <iframe title="Application" src="{CHILD}" style="display:block;width:700px;height:340px"></iframe>"#
    );
    let html = format!("<!doctype html><style>body{{font:20px sans-serif}}input{{display:block;font:inherit}}</style><form>{INPUT}</form>");
    let (root, mut driver) =
        super::career_redraw::native_frame_fixture("external", &parent, Some((CHILD, &html)));
    let original = driver.open(ENTRY).unwrap();
    assert_eq!(original.schema.fields.len(), 1);
    let frames = driver.captured_frames().unwrap();
    assert!(!frames.truncated);
    assert_eq!(frames.uninspected, 0, "{:?}", original.walls);
    assert_eq!(frames.frames.len(), 1, "{:?}", original.walls);
    let target = &frames.frames[0];
    assert_eq!(target.origin(), "https://apply.example.invalid");
    let child = driver.enter_captured_frame(target).unwrap();
    assert_eq!(child.origin, target.origin());
    assert_eq!(driver.current_url().unwrap(), CHILD);
    assert_eq!(child.schema.fields.len(), 1, "{:?}", child.walls);
    let field = &child.schema.fields[0];
    assert_eq!(field.label, "First name");
    assert!(
        field.selector.starts_with("waypoint-captured:") && field.selector.ends_with(":#first")
    );
    assert!(driver.verify_text_value("#first", "").is_err());
    let entry = driver
        .rehearse_recorded_field_progressive(&child, &field.selector, "Avery", &[], |target| {
            assert_eq!(target.label(), "First name");
            Ok(())
        })
        .unwrap_or_else(|error| panic!("{error} {:?}", child.walls));
    assert_eq!(entry.observed_value(), "Avery");
    driver.verify_text_value(&field.selector, "Avery").unwrap();
    let image = driver.screenshot_captured_frame().unwrap();
    super::save_image(&root.join("external.png"), &image).unwrap();
    let restored = driver.leave_captured_frame().unwrap();
    assert_eq!(restored.schema, original.schema);
    assert_eq!(driver.current_url().unwrap(), ENTRY);
    assert!(driver.verify_text_value(&field.selector, "Avery").is_err());
    driver.verify_text_value("#first", "").unwrap();
    let image = driver.screenshot_tile(0., 0., 740., 400.).unwrap();
    super::save_image(&root.join("restored.png"), &image).unwrap();
    assert_eq!(driver.observed_non_read_requests().unwrap(), 0);
    driver.execute(&BrowserCommand::Close).unwrap();
    json!({"phase":"external","child_verified":1,"parent_untouched":true,"foreign_refusals":2,"writes":0})
}

/// Change the saved listing on a separate connection after native readback.
/// Keep a second shortlisted job in the same workspace across reopen.
fn check_partial(root: &std::path::Path, mut driver: waypoint_browser::CdpDriver) {
    use crate::attempt_record;
    use waypoint_workspace::Workspace;
    let folder = root.join("partial");
    let (mut ws, job) = fictional_workspace(&folder, "partial", ENTRY).unwrap();
    let saved = ws.job(&job).unwrap().unwrap();
    let mut other = saved.clone();
    other.id = waypoint_domain::JobIdentityId::new("other").unwrap();
    other.title = "Designer".into();
    other.employer = "Other studio".into();
    other.canonical_url = Some("https://example.org/designer".into());
    ws.import_manual_job(other.clone(), Some("Create illustrations"))
        .unwrap();
    crate::require_duplicate_index_ready(&ws).unwrap();
    let profile = json!({"first_name":"Avery","last_name":"Example"});
    ws.save_candidate_profile(&profile.to_string()).unwrap();
    let live = driver.open(ENTRY).unwrap();
    let given = live.schema.fields[0].selector.clone();
    let family = live.schema.fields[1].selector.clone();
    let preview = crate::form_preview::FormPreview {
        schema: live.schema,
        suggestions: vec![],
        manual_review: vec![],
        model_review_selectors: Default::default(),
    };
    let revision = crate::form_task::begin_pending(&ws, &job, INSPECTION, crate::now()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(90);
    let mut current = session(
        driver,
        preview,
        job.clone(),
        ENTRY,
        &profile,
        revision,
        deadline,
    );
    current.listing_binding = Some(
        crate::saved_listing_binding::SavedListingBinding::capture(
            &saved,
            Some(super::DESCRIPTION),
            false,
        )
        .unwrap(),
    );
    let request = json!({"session_id":current.id,"reviewed":true,"job_id":"partial",
        "selectors":[],"answers":[{"selector":given,"value":"Avery"},{"selector":family,"value":"Example"}]});
    let mut review = Review {
        ws,
        session: Some(current),
        deadline,
    };
    let path = folder.join("jobs.sqlite3");
    let key = job.clone();
    crate::form_preview::AFTER_REVIEWED_FIELD.set(Some(Box::new(move || {
        std::thread::spawn(move || {
            let writer = Workspace::open_workspace_rank_worker(&path).unwrap();
            assert_eq!(
                writer
                    .replace_reviewed_description(
                        &key,
                        Some(super::DESCRIPTION),
                        "Revised opening",
                        "110"
                    )
                    .unwrap(),
                waypoint_store::ReviewedDescriptionResult::Updated
            );
        })
        .join()
        .unwrap();
    })));
    let error = review.post("/api/form/fill", &request).unwrap_err();
    assert!(
        error.starts_with("fill_review_invalidated: Autofill stopped after checking one field."),
        "{error}"
    );
    assert!(error.contains("Job or destination changed"), "{error}");
    let retry = review.post("/api/form/fill", &request).unwrap_err();
    assert!(retry.starts_with("listing_changed:"), "{retry}");
    let done = review.current().unwrap();
    assert_eq!(done.completed_selectors, vec![given.clone()]);
    done.driver.verify_text_value(&given, "Avery").unwrap();
    done.driver.verify_text_value(&family, "").unwrap();
    assert_eq!(done.driver.observed_non_read_requests().unwrap(), 0);
    expire_during_index(&mut review, &folder, &job, &other);
    assert!(review.session.is_none());
    drop(review);
    let reopened = Workspace::open(&folder).unwrap();
    assert_eq!(
        reopened.job_description(&job).unwrap().as_deref(),
        Some("Revised opening")
    );
    assert!(reopened
        .manual_review_reasons(&job)
        .unwrap()
        .iter()
        .any(|r| r.reason == "Application needs manual review"));
    assert_eq!(reopened.job(&other.id).unwrap().unwrap().state, other.state);
    assert!(reopened.manual_review(&other.id).unwrap().is_none());
    assert_eq!(
        attempt_record::list(&reopened, &other.id).unwrap()["attempts"],
        json!([])
    );
    let list = attempt_record::list(&reopened, &job).unwrap();
    assert_eq!(list["attempts"].as_array().unwrap().len(), 1);
    let id = list["attempts"][0]["attempt_id"].as_str().unwrap();
    let dir = attempt_record::attempt_directory(&reopened, &job, id).unwrap();
    let read = |file: &str| -> serde_json::Value {
        serde_json::from_slice(&fs::read(dir.join(file)).unwrap()).unwrap()
    };
    assert_eq!(read("original-job.json")["description"], super::DESCRIPTION);
    assert_eq!(read("attempt.json")["status"], "manual_review");
    assert_eq!(
        attempt_record::review_summary(&folder, &job, id).unwrap()["submission_status"],
        "not_assessed"
    );
    let history = attempt_record::answer_history(&reopened, &job, id, 0).unwrap();
    assert_eq!(history["unreadable"], 0);
    let items = history["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["data"]["type"], "fields_requested");
    assert_eq!(items[0]["data"]["fields"].as_array().unwrap().len(), 2);
    assert_eq!(items[1]["data"]["type"], "fill_incomplete");
    let commands = items[1]["data"]["completed_commands"].as_array().unwrap();
    assert_eq!(commands.len(), 1);
    assert_eq!(commands[0]["selector"], given);
    assert_eq!(commands[0]["verified"], true);
    let events = fs::read_to_string(dir.join("events.jsonl")).unwrap();
    let interruptions: Vec<_> = events
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .filter(|event| event["type"] == "review_interrupted")
        .collect();
    assert_eq!(interruptions.len(), 1);
    assert_eq!(interruptions[0]["reason"], "Review session expired");
    let reasons = reopened.manual_review_reasons(&job).unwrap();
    assert!(reasons
        .iter()
        .any(|r| r.reason == "Application review session interrupted"));
    assert!(!reasons
        .iter()
        .any(|r| r.reason == crate::form_task::pending_reason(INSPECTION)));
    assert!(!reopened.duplicate_index_pending().unwrap());
    let capture = events
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .find(|event| event["type"] == "fill_failure_viewport")
        .unwrap();
    assert!(fs::read(dir.join(capture["screenshot"].as_str().unwrap()))
        .unwrap()
        .starts_with(b"\x89PNG\r\n\x1a\n"));
}

/// Keep a real archive snapshot open while an incoming discovery is indexed.
/// Rollback journaling can defer the nowait indexer until the reader exits.
fn expire_during_index(
    review: &mut Review,
    folder: &std::path::Path,
    job: &waypoint_domain::JobIdentityId,
    other: &waypoint_store::StoredJob,
) {
    use crate::attempt_record;
    use waypoint_workspace::{Workspace, WorkspaceError};
    let db = folder.join("jobs.sqlite3");
    let mut incoming = other.clone();
    incoming.id = waypoint_domain::JobIdentityId::new("incoming").unwrap();
    incoming.title = "Forester".into();
    incoming.employer = "Example Woods".into();
    incoming.canonical_url = Some("https://example.org/woods".into());
    incoming.state = waypoint_domain::ApplicationState::Discovered;
    {
        let mut store = waypoint_store::Store::open(&db).unwrap();
        store.upsert_job(&incoming).unwrap();
        store
            .set_job_description(&incoming.id, Some("Manage woodland"))
            .unwrap();
    }
    let index = review.ws.duplicate_indexer().unwrap();
    let archive = Workspace::open_archive_reader(&db).unwrap();
    let read = |ws: &Workspace| {
        let list = attempt_record::list(ws, job).unwrap();
        assert_eq!(list["attempts"].as_array().unwrap().len(), 1);
        let id = list["attempts"][0]["attempt_id"].as_str().unwrap();
        let answers = attempt_record::answer_history(ws, job, id, 0).unwrap();
        assert_eq!(answers["items"].as_array().unwrap().len(), 2);
        assert_eq!(
            attempt_record::list(ws, &other.id).unwrap()["attempts"],
            json!([])
        );
        answers
    };
    crate::expire_review_session(&review.ws, &mut review.session).unwrap();
    assert!(review.session.is_some());
    let before = archive
        .read_snapshot(|ws| -> Result<_, WorkspaceError> {
            assert!(ws.duplicate_index_pending()?);
            let history = read(ws);
            let result = index.index_next_step("");
            match result {
                Ok(step) => assert!(step.compared),
                Err(WorkspaceError::DuplicateIndexBusy) => (),
                Err(e) => panic!("Unexpected index failure: {e}"),
            }
            assert!(ws.duplicate_index_pending()?);
            assert_eq!(read(ws), history);
            Ok(history)
        })
        .unwrap();
    review.current().unwrap().ttl = Duration::ZERO;
    std::thread::scope(|scope| {
        let worker = scope.spawn(move || {
            if archive.duplicate_index_pending().unwrap() {
                match index.index_next_step("") {
                    Ok(step) => assert!(step.compared),
                    Err(WorkspaceError::DuplicateIndexBusy) => (),
                    Err(e) => panic!("Unexpected index failure: {e}"),
                }
            }
            (index, archive)
        });
        crate::expire_review_session(&review.ws, &mut review.session).unwrap();
        crate::expire_review_session(&review.ws, &mut review.session).unwrap();
        let (index, archive) = worker.join().unwrap();
        if archive.duplicate_index_pending().unwrap() {
            assert!(index.index_next_step("").unwrap().compared);
        }
        assert!(!archive.duplicate_index_pending().unwrap());
        assert_eq!(read(&archive), before);
    });
}

/// The first three screenshots must match, even though form= reverses ownership.
#[test]
#[ignore = "use tools/qualify_review_ui.py --native-link-checks with the isolated browser"]
fn rendered_link_checks_use_native_form_owners() {
    use crate::application_check::{email_upload_relation, ensure_inspected_form};
    use waypoint_store::review::EmailUploadRelation::*;
    let cases = [
        ("together", "contact", "email", Some(SameForm)),
        ("apart", "support", "email", Some(SeparateForms)),
        ("unowned", "missing", "email", Some(Unknown)),
        ("file_only", "contact", "off", None),
    ];
    let mut results = Vec::new();
    for (phase, owner, purpose, expected) in cases {
        let html = format!(
            r#"<!doctype html><meta charset="utf-8">
        <style>body{{font:20px sans-serif}}input{{display:block;font:inherit;margin:8px}}</style>
        <form id="contact"><label>Επικοινωνία<input id="address" autocomplete="{purpose}"></label></form>
        <form id="support"><label>Αρχείο<input id="file" type="file" form="{owner}"></label></form>"#
        );
        let (root, mut driver) = native_fixture(phase, &html);
        let page = driver.open(ENTRY).unwrap();
        let image = driver.screenshot_tile(0., 0., 560., 220.).unwrap();
        super::save_image(&root.join(format!("{phase}.png")), &image).unwrap();
        let checked = ensure_inspected_form(&mut driver, ENTRY, &page);
        let writes = driver.observed_non_read_requests().unwrap();
        driver.execute(&BrowserCommand::Close).unwrap();
        assert_eq!(checked, Ok(false), "{phase}");
        assert_eq!(writes, 0);
        assert!(page.walls.is_empty(), "{phase} {:?}", page.walls);
        let fields = page.schema.fields.len();
        assert_eq!(fields, 2);
        let relation = email_upload_relation(&page);
        assert_eq!(relation, expected, "{phase}");
        results.push(json!({"phase":phase,"fields":fields,"relation":relation,"writes":writes}));
    }
    // A closure for a different vacancy appears below the original viewport and
    // after the old 6,000 byte text boundary. No controls are edited or clicked.
    for (phase, height, expected) in [
        ("whole", 2800, true),
        ("tall", 5000, true),
        ("oversized", 14000, false),
    ] {
        let html = format!(
            r#"<!doctype html><meta charset="utf-8">
        <style>body{{margin:0;position:relative;height:{height}px;font:18px Arial}}
        h1{{margin:0;background:#1361a4;color:white}}footer{{position:absolute;bottom:0;
        width:100%;height:72px;background:#752485;color:white}}</style>
        <h1>Μηχανικός</h1><p>Δεχόμαστε αιτήσεις.</p><p>{}</p>
        <footer>Τεχνικός<br>Οι αιτήσεις έκλεισαν.</footer>"#,
            "Περιγραφή θέσης. ".repeat(240)
        );
        let (root, mut driver) = native_fixture(phase, &html);
        driver.open(ENTRY).unwrap();
        let mut page = crate::application_check::PageObservation::capture(&mut driver).unwrap();
        super::save_image(&root.join(format!("{phase}.png")), &page.image).unwrap();
        assert_eq!(page.document, expected);
        assert!(page.text.find("Οι αιτήσεις έκλεισαν.").unwrap() > 6000 && !page.truncated);
        assert!(page.still_current(&mut driver));
        page.text.clear();
        assert!(!page.still_current(&mut driver));
        let writes = driver.observed_non_read_requests().unwrap();
        driver.execute(&BrowserCommand::Close).unwrap();
        assert_eq!(writes, 0);
        results.push(json!({"phase":phase,"document":page.document,"writes":writes}));
        fs::write(
            root.join("results.private.json"),
            serde_json::to_vec(&results).unwrap(),
        )
        .unwrap();
    }
}

#[test]
#[ignore = "use tools/qualify_review_ui.py --native-link-owners with the isolated browser"]
fn rendered_job_links_belong_to_the_selected_opening() {
    let (root, mut driver) = native_fixture(
        "vacancies",
        r#"<!doctype html><meta charset="utf-8">
    <article><h2>Engineer</h2><p>Dublin</p><a href="/west">Apply</a></article>
    <article><h2>Designer</h2><p>Dublin</p><a href="/studio">Apply</a></article>
    <div style="height:1500px"></div>
    <article><h2>Engineer</h2><p>Berlin</p><a href="/east">Apply</a></article>
    <ul><li><h3>Τεχνικός</h3><p>Αθήνα</p><a href="/one">Apply</a></li>
    <li><h3>Τεχνικός</h3><p>Πάτρα</p><a href="/two">Apply</a></li></ul>
    <article><h2>Analyst</h2><p>Dublin</p><a href="/shared">Apply</a></article>
    <article><h2>Analyst</h2><p>Berlin</p><a href="/more/../shared">Apply</a></article>
    <article><h2>Planner</h2><p>Rome</p><a href="/plan">Apply</a><a href="/plan">Submit</a></article>
    <article><h2>Writer</h2><p>Paris</p><a href="/copy">Apply</a></article>
    <article><h2>Writer</h2><p>Paris</p><a href="/edit">Apply</a></article>"#,
    );
    driver.open(ENTRY).unwrap();
    let mut rows = Vec::new();
    for (phase, title, city, path) in [
        ("above", "Engineer", "Dublin", Some("/west")),
        ("below", "Engineer", "Berlin", Some("/east")),
        ("adjacent", "Designer", "Dublin", Some("/studio")),
        ("greek", "Τεχνικός", "Πάτρα", Some("/two")),
        ("absent", "Engineer", "Vienna", None),
        ("alias", "Analyst", "Berlin", None),
        ("conflict", "Planner", "Rome", None),
        ("same", "Writer", "Paris", None),
    ] {
        let role = Some(waypoint_browser::OpeningIdentity {
            title,
            employer: "Example",
            location: city,
        });
        let snapshot = driver.job_link_snapshot(role).unwrap();
        assert_eq!(snapshot, driver.job_link_snapshot(role).unwrap());
        let target = crate::application_check::checked_job_link(
            "https://example.org/careers",
            &snapshot,
            false,
        );
        assert_eq!(
            target,
            path.map(|p| format!("https://example.org{p}")),
            "{phase}"
        );
        let writes = driver.observed_non_read_requests().unwrap();
        assert_eq!(writes, 0);
        rows.push(json!({"phase":phase,"destination":target,"writes":writes}));
    }
    driver.execute(&BrowserCommand::Close).unwrap();
    type Case<'a> = (&'a str, &'a str, &'a str, &'a str, Option<&'a str>);
    let pages: [(&str, &str, &[Case<'_>]); 3] = [
        (
            "firms",
            r#"<!doctype html><meta charset="utf-8">
        <div itemscope itemtype="https://schema.org/JobPosting">
          <div itemprop="title">Engineer</div>
          <div itemprop="jobLocation">Berlin</div>
          <div itemprop="hiringOrganization">Birch</div>
          <a href="/birch">Apply</a>
        </div>
        <div style="height:1600px"></div>
        <div itemscope itemtype="https://schema.org/JobPosting">
          <div itemprop="hiringOrganization"><span itemprop="name">Aspen</span></div>
          <h3 itemprop="title">Engineer</h3>
          <p>Permanent</p>
          <div itemprop="jobLocation"><span itemprop="addressLocality">Berlin</span></div>
          <a href="/aspen">Apply</a>
        </div>"#,
            &[
                ("city-first", "Engineer", "Birch", "Berlin", Some("/birch")),
                (
                    "employer-first",
                    "Engineer",
                    "Aspen",
                    "Berlin",
                    Some("/aspen"),
                ),
                ("absent-company", "Engineer", "Elm", "Berlin", None),
                ("absent-region", "Engineer", "Aspen", "London", None),
            ],
        ),
        (
            "visibility",
            r#"<!doctype html><meta charset="utf-8">
          <style>.concealed{display:none}.transparent{opacity:0}</style>
          <section><h2>Writer</h2><p>Paris</p><a class="concealed" href="/draft">Apply</a></section>
          <section><h2>Planner</h2><p>Rome</p><a aria-label="Apply" href="/end">Submit application</a></section>
          <article><h2>Designer</h2><p>Lisbon</p><span itemprop="hiringOrganization" class="transparent">Leaf</span><a href="/post">Apply</a></article>
          <article><h2>Designer</h2><p>Lisbon</p><span itemprop="hiringOrganization">Ink</span><a href="/ink">Apply</a></article>
          <article><h2>Analyst</h2><p><span style="visibility:hidden">Madrid</span></p><a href="/es">Apply</a></article>
          <article><h2>Editor</h2><p>Dublin</p><a href="/edit">Apply</a></article>"#,
            &[
                ("hidden-action", "Writer", "Ink", "Paris", None),
                ("misleading-label", "Planner", "Ink", "Rome", None),
                ("hidden-company", "Designer", "Leaf", "Lisbon", None),
                ("hidden-rival", "Designer", "Ink", "Lisbon", None),
                ("hidden-city", "Analyst", "Ink", "Madrid", None),
                ("visible", "Editor", "Ink", "Dublin", Some("/edit")),
            ],
        ),
        (
            "ordered",
            r#"<!doctype html><meta charset="utf-8">
          <ol><li><h2>Τεχνικός</h2><p>Πεύκο</p><p>Αθήνα</p><a href="/north">Apply</a></li>
          <li><h2>Τεχνικός</h2><p>Πάτρα</p><p>Πεύκο</p><a href="/south">Apply</a></li>
          <li><h2>Σχεδιαστής</h2><p>Λάρισα</p></li>
          <li><h2>Οδηγός</h2><p>Λάρισα</p><a href="/driver">Apply</a></li></ol>"#,
            &[
                (
                    "plain-company",
                    "Τεχνικός",
                    "Πεύκο",
                    "Αθήνα",
                    Some("/north"),
                ),
                ("plain-city", "Τεχνικός", "Πεύκο", "Πάτρα", Some("/south")),
                ("adjacent-action", "Σχεδιαστής", "Πεύκο", "Λάρισα", None),
            ],
        ),
    ];
    for (name, html, checks) in pages {
        let (_, mut browser) = native_fixture(name, html);
        browser.open(ENTRY).unwrap();
        for &(phase, title, employer, location, path) in checks {
            let identity = Some(waypoint_browser::OpeningIdentity {
                title,
                employer,
                location,
            });
            let observed = browser.job_link_snapshot(identity).unwrap();
            let target = crate::application_check::checked_job_link(
                "https://example.org/careers",
                &observed,
                false,
            );
            assert_eq!(
                target,
                path.map(|p| format!("https://example.org{p}")),
                "{phase} {observed:?}"
            );
            assert_eq!(observed, browser.job_link_snapshot(identity).unwrap());
            if phase == "city-first" {
                browser.open(ENTRY).unwrap();
                let new_page = browser.job_link_snapshot(identity).unwrap();
                assert_ne!(observed, new_page);
                assert_eq!(
                    target,
                    crate::application_check::checked_job_link(
                        "https://example.org/careers",
                        &new_page,
                        false
                    )
                );
            }
            let writes = browser.observed_non_read_requests().unwrap();
            assert_eq!(writes, 0);
            rows.push(json!({"phase":phase,"destination":target,"writes":writes}));
        }
        browser.execute(&BrowserCommand::Close).unwrap();
    }
    let (_, mut browser) = native_fixture(
        "suggestions",
        r#"<!doctype html><meta charset="utf-8">
        <style>.concealed {display:none}</style>
        <article><h2>Designer</h2><p itemprop="hiringOrganization">Birch</p><p>Berlin</p>
        <a href="/alpha">Δείτε τη θέση</a><a href="/both">Details</a>
        <a class="concealed" href="/missing">Information</a></article>
        <div style="height:1400px"></div>
        <article><h2>Designer</h2><p itemprop="hiringOrganization">Aspen</p><p>Berlin</p>
        <a href="/beta">Más información</a><a href="./both">Details</a></article>
        <article><h2>Planner</h2><p>Birch</p><p>Berlin</p><a href="/a">Details</a></article>
        <article><h2>Planner</h2><p>Aspen</p><p>Berlin</p><a href="/b">Details</a></article>
        <footer><a href="/all">Other roles</a></footer>"#,
    );
    browser.open(ENTRY).unwrap();
    let base = url::Url::parse("https://example.org/careers").unwrap();
    let candidates = crate::form_links::vetted_page_links(&base, browser.review_links().unwrap())
        .into_iter()
        .filter_map(|(link, known)| (!known).then_some(link))
        .collect::<Vec<_>>();
    let ambiguous = waypoint_browser::OpeningIdentity {
        title: "Planner",
        employer: "Birch",
        location: "Berlin",
    };
    assert!(browser
        .job_link_suggestions(ambiguous, &base, &candidates)
        .is_err());
    for (employer, expected) in [("Birch", "alpha"), ("Aspen", "beta")] {
        let role = waypoint_browser::OpeningIdentity {
            title: "Designer",
            employer,
            location: "Berlin",
        };
        let (proof, labels) = browser
            .job_link_suggestions(role, &base, &candidates)
            .unwrap();
        assert_eq!(labels.len(), 1, "{employer} {labels:?} {proof:?}");
        assert_eq!(labels[0].url, format!("https://example.org/{expected}"));
        assert!(proof.application_hrefs(&base).unwrap().is_empty());
        let writes = browser.observed_non_read_requests().unwrap();
        assert_eq!(writes, 0);
        rows.push(json!({"phase":employer,"suggestion":labels[0].url,"writes":writes}));
    }
    browser.execute(&BrowserCommand::Close).unwrap();
    fs::write(
        root.join("results.private.json"),
        serde_json::to_vec(&rows).unwrap(),
    )
    .unwrap();
}
