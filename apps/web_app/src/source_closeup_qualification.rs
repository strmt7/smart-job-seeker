//! Exercise the real read-only review handlers on an isolated, already-filled contact page.
use super::super::ContactTruth;
use super::{session, Review};
use crate::{attempt_record::AttemptRecord, form_preview::FormPreview};
use serde_json::{json, Value};
use std::{
    path::Path,
    time::{Duration, Instant},
};
use waypoint_applications::{
    driver::BrowserDriver,
    form_mapping::{BrowserCommand, PacketValue},
};
use waypoint_browser::CdpDriver;
use waypoint_domain::{JobIdentityId, Sha256Digest};
use waypoint_workspace::Workspace;

const START: &str = "/api/form/visual-review-start";
const STATUS: &str = "/api/form/visual-review-status";

pub(in super::super) fn exercise(
    owner: &mut Option<CdpDriver>,
    preview: FormPreview,
    key: &ContactTruth<'_>,
    root: &Path,
    deadline: Instant,
    reports: &mut Vec<Value>,
) -> Result<(), String> {
    let driver = owner.as_mut().ok_or("Missing browser")?;
    let url = driver.current_url().map_err(|e| e.to_string())?;
    if !url.starts_with("file:") {
        return Err("Expected isolated local page".into());
    }
    key.verify_untouched(driver)?;
    for item in &preview.suggestions {
        driver
            .execute(&BrowserCommand::Fill {
                selector: item.field_selector.clone(),
                value: item.value.clone(),
            })
            .map_err(|e| e.to_string())?;
        key.verify_untouched(driver)?;
    }
    let mut ws = Workspace::open(&root.join("workspace")).map_err(|e| e.to_string())?;
    let job = crate::manual_job::add(&mut ws,
        &json!({"url":"https://example.invalid/contacts","title":"Fictional role","employer":"Fixture"}),1)
        .map_err(|e|e.to_string())?;
    let id =
        JobIdentityId::new(job["id"].as_str().ok_or("Missing job")?).map_err(|e| e.to_string())?;
    let record = AttemptRecord::start(&ws, &id, "closeup-review", 2)
        .map_err(|e| e.to_string())?
        .ok_or("No capture record")?;
    let mut live = session(
        owner.take().unwrap(),
        preview,
        id,
        &url,
        &json!({}),
        0,
        deadline,
    );
    live.filled = true;
    live.fill_attempted = true;
    live.record = Some(record);
    live.completed_selectors = live
        .preview
        .suggestions
        .iter()
        .map(|m| m.field_selector.clone())
        .collect();
    let mut review = Review {
        ws,
        session: Some(live),
        deadline,
    };
    let result = inspect(&mut review, key, reports);
    *owner = review.session.map(|s| s.driver);
    result
}

fn inspect(
    review: &mut Review,
    key: &ContactTruth<'_>,
    reports: &mut Vec<Value>,
) -> Result<(), String> {
    let session = review.current()?.id.clone();
    for (index, &(selector, label, answer)) in key.applicant.iter().enumerate() {
        let focused = review.post(
            "/api/form/visual-focus",
            &json!({"session_id":session,"selector":selector}),
        )?;
        if focused["value_retained"] != true
            || focused["unverified_count"] != 0
            || focused["failed_fields"] != json!([])
            || focused["record_saved"] != true
            || focused["verified_count"] != 2
            || focused["failed_attachments"] != 0
            || focused["unverified_attachments"] != 0
        {
            return Err("Workspace could not confirm the filled controls".into());
        }
        let request = json!({"session_id":session,"request_id":format!("b-{index:032x}"),
            "segment":0,"half":null,"target_selector":selector});
        let start = review.post(START, &request)?;
        if start["target_selector"] != selector
            || start["record_saved"] != true
            || start["comparisons_truncated"] != false
            || start["omitted_labels"] != json!([])
            || review.post(START, &request)? != start
        {
            return Err("Capture was incomplete or admission replay changed".into());
        }
        let image = start["screenshot"].as_str().ok_or("No capture")?;
        let hash = Sha256Digest::of(image);
        let poll = json!({"session_id":session,"task_id":start["task_id"],"segment":0,
            "half":null,"target_selector":selector});
        let reply = loop {
            if Instant::now() >= review.deadline {
                return Err("Focused review expired".into());
            }
            let status = review.post(STATUS, &poll)?;
            if status["status"] != "running" {
                break status;
            }
            std::thread::sleep(Duration::from_millis(250));
        };
        reports.push(json!({"selector":selector,"reply":reply,"image_sha256":hash.as_str()}));
        let result = &reply["visual_review"];
        let compared = &result["comparisons"];
        if reply["status"] != "complete"
            || reply["visual_freshness"] != "same"
            || reply["final_signature_status"] != "same"
            || reply["record_saved"] != true
            || reply["freshness_record_saved"] != true
            || reply["screenshot_hash"] != hash.as_str()
            || reply["target_selector"] != selector
            || result["presence_assisted"] != true
            || result["inference"]["verified_completions"] != 1
            || result["inference"]["stopped"] != true
            || compared.as_array().map(Vec::len) != Some(1)
            || compared[0]["label"] != label
            || compared[0]["expected"] != answer
            || compared[0]["status"] != "matches_transcription"
            || compared[0]["dom_status"] != "matches"
        {
            return Err("Focused reading was incomplete or disagreed with the live field".into());
        }
        key.verify_untouched(&mut review.current()?.driver)?;
    }
    // A changed answer must be refused even if the caller omits visual-focus.
    let selector = key.applicant[0].0;
    review
        .current()?
        .driver
        .execute(&BrowserCommand::Fill {
            selector: selector.into(),
            value: PacketValue::Text("other@example.invalid".into()),
        })
        .map_err(|e| e.to_string())?;
    let stale = review.post(
        START,
        &json!({"session_id":session,"target_selector":selector}),
    );
    if !stale.is_err_and(|e| e.contains("The field value changed or could not be verified")) {
        return Err("Changed answer did not stop the next capture".into());
    }
    key.verify_untouched(&mut review.current()?.driver)
}
