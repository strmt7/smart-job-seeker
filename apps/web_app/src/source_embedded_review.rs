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

const FRAME: &str = r#"<!doctype html><meta charset="utf-8">
<style>body {font:18px sans-serif;margin:20px} iframe{display:block;width:600px;height:220px;border:0}</style>
<aside id="sidebar">Fictional employer</aside>
<iframe id="job" title="Applicant information" srcdoc="<!doctype html>
<style>body{font:18px sans-serif}input{font:inherit;display:block;margin:6px 0 16px}</style>
<div aria-current='step'>Personal details</div>
<label for='given'>First name</label><input id='given'>
<label for='family'>Last name</label><input id='family'>"></iframe>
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
    for phase in ["unchanged", "sibling", "owner"] {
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
        let changed = phase == "owner";
        let navigation = crate::form_links::rehearsal_navigation_check(
            &mut current,
            &links.likely[0],
            |during_capture| {
                if phase != "unchanged" {
                    during_capture
                        .driver
                        .remount_fixture_frame_node(changed)
                        .unwrap();
                }
            },
        );
        if changed {
            assert!(navigation.unwrap_err().contains("page changed"));
        } else {
            navigation.unwrap();
        }
        let fresh = current.driver.inspect_current().unwrap();
        assert_eq!(current.driver.current_url().unwrap(), ENTRY);
        assert_eq!(fresh.schema.fields.len(), 2, "{:?}", fresh.walls);
        let new_given = &fresh.schema.fields[0].selector;
        let new_family = &fresh.schema.fields[1].selector;
        assert_eq!(given != *new_given, changed);
        assert_eq!(family != *new_family, changed);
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
                filled.driver.remount_fixture_frame_node(true).unwrap();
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
    driver.execute(&BrowserCommand::Close).unwrap();
    drop(driver);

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
