//! Script-free conditional controls on a private file page, with no submission surface.
use super::{save_image, Case};
use crate::form_preview::{
    apply_reviewed_text_fields, fill_payload_digest, FillContext, FormPreview,
};
use crate::form_task::{prepare_mapping, ModelSource};
use serde_json::{json, Value};
use std::path::Path;
use waypoint_applications::driver::{BrowserDriver, LiveForm};
use waypoint_applications::form_mapping::PacketValue;
use waypoint_browser::CdpDriver;
use waypoint_domain::{
    ApplicationState, ApprovalGrant, GrantId, GrantOperation, IntentId, JobIdentityId, Sha256Digest,
};
use waypoint_workspace::Workspace;

pub(super) const EMAIL: &str = "Your contact email address";
const COUNTRY: &str = "Country of your mailing address";
const CITY: &str = "City of residence";

pub(super) fn case() -> Case {
    Case {
        id: "conditional",
        html: r#"<style>select{font:22px Arial;width:520px;padding:10px}
            .locality{display:none}body:has(option[value=fi]:checked) .locality{display:block}</style>
            <label for="nation">Country of your mailing address</label>
            <select id="nation"><option value="">Choose a country</option>
            <option value="is">Iceland</option><option value="fi">Finland</option><option value="no">Norway</option></select>
            <div class="locality"><label for="town">City of residence</label><input id="town"></div>
            <label for="reply">Your contact email address</label><input id="reply">"#,
        expected: vec![
            (COUNTRY, "Finland"),
            (CITY, "Tampere"),
            (EMAIL, "sara+work@example.invalid"),
        ],
        matches: true,
        manual_allowed: false,
    }
}

fn capture(browser: &mut CdpDriver, folder: &Path, name: &str) -> Result<(), String> {
    let image = browser
        .screenshot_tile(0.0, 0.0, 900.0, 620.0)
        .map_err(|e| e.to_string())?;
    save_image(&folder.join(name), &image)
}

// Independently grade the entire proposal before each synthetic approval.
// The planner only receives the observed form and the fixture profile.
fn plan(
    live: LiveForm,
    profile: &Value,
    expanded: bool,
    evidence: &mut Value,
) -> Result<FormPreview, String> {
    let planned = prepare_mapping(
        ModelSource::Native(None),
        live,
        profile,
        &[],
        &Default::default(),
    )?;
    let preview = planned.preview;
    let runtime = planned
        .inference
        .ok_or("Missing conditional mapping receipt")?;
    *evidence = json!({"runtime":runtime, "suggestions":preview.suggestions,
        "warnings":preview.manual_review,"schema":preview.schema});
    let mut expected = vec![
        ("#nation", "Finland"),
        ("#reply", "sara+work@example.invalid"),
    ];
    if expanded {
        expected.insert(1, ("#town", "Tampere"));
    }
    if runtime["engine"] != "Strata"
        || runtime["requests"][0]["task"] != "form_mapping"
        || runtime["stopped"] != true
        || runtime["invalid_completions"] != 0
        || preview.schema.fields.len() != expected.len()
        || preview.suggestions.len() != expected.len()
        || preview
            .suggestions
            .iter()
            .zip(expected)
            .any(|(m, (selector, value))| {
                m.field_selector != selector
                    || m.value != PacketValue::Text(value.into())
                    || preview.model_review_selectors.contains(selector)
            })
    {
        return Err(
            "The conditional form or its ordered mappings differed from the independent key".into(),
        );
    }
    Ok(preview)
}

pub(super) fn run(
    browser: &mut CdpDriver,
    url: &str,
    entry: LiveForm,
    folder: &Path,
    evidence: &mut Value,
) -> Result<FormPreview, String> {
    if !url.starts_with("file:") {
        return Err("Conditional qualification requires a private file page".into());
    }
    *evidence = json!({"passed":false});
    let mut ws = Workspace::in_memory().map_err(|e| e.to_string())?;
    let id = JobIdentityId::new("conditional-fixture").unwrap();
    ws.import_job(waypoint_store::StoredJob {
        id: id.clone(),
        title: "Fictional opening".into(),
        employer: "Example".into(),
        location: String::new(),
        state: ApplicationState::Shortlisted,
        canonical_url: Some(url.into()),
        content_hash: None,
        first_seen: None,
        last_seen: None,
        remote: false,
        source: "user_supplied_url".into(),
        requisition_id: None,
        posted_at: None,
    })
    .map_err(|e| e.to_string())?;
    let profile = json!({"country":"Finland","city":"Tampere","email":"sara+work@example.invalid"});
    let packet = Sha256Digest::of(&profile.to_string());
    let mut live = entry;
    for (stage, expanded) in [("initial", false), ("replanned", true)] {
        let row = &mut evidence[stage];
        capture(browser, folder, &format!("{stage}.png"))?;
        let preview = plan(live, &profile, expanded, row)?;
        let intent = IntentId::new(format!("review-{stage}")).unwrap();
        let mut grant = ApprovalGrant {
            id: GrantId::new(format!("grant-{stage}")).unwrap(),
            intent_id: intent.clone(),
            bound_payload_sha256: fill_payload_digest(&preview, &Default::default())?,
            profile_revision: 1,
            packet_sha256: packet.clone(),
            form_schema_sha256: Sha256Digest::of(&preview.schema.schema_hash_input()),
            destination_origin: preview.schema.origin.clone(),
            operation: GrantOperation::Prefill,
            nonce: stage.into(),
            explicit_user_gesture: true,
            consumed: false,
            expired: false,
        };
        let mut completed = Vec::new();
        let result = apply_reviewed_text_fields(
            &mut ws,
            &id,
            browser,
            url,
            &preview,
            &mut grant,
            FillContext {
                intent: &intent,
                packet_digest: &packet,
                source_reviewed: true,
                timestamp: crate::now(),
                completed: &mut completed,
            },
        );
        row["completed"] = json!(completed);
        row["grant_consumed"] = json!(grant.consumed);
        row["result"] = json!(result);
        if !grant.consumed
            || completed.first().is_none_or(|c| c["selector"] != "#nation")
            || completed.iter().any(|c| c["verified"] != true)
        {
            return Err("Conditional entry did not verify the selected country".into());
        }
        if expanded {
            if result? != 3 || completed.len() != 3 || completed[0]["already_matching"] != true {
                return Err("Replanned entry must retain the previously selected country".into());
            }
            evidence["passed"] = json!(true);
            return Ok(preview);
        }
        if !result.is_err_and(|e| e.contains("form changed after filling")) || completed.len() != 1
        {
            return Err("The first plan did not stop at the conditional change".into());
        }
        live = browser.inspect_current().map_err(|e| e.to_string())?;
        for selector in ["#town", "#reply"] {
            browser
                .verify_text_value(selector, "")
                .map_err(|e| e.to_string())?;
        }
        row["pending_fields_blank"] = json!(true);
    }
    Err("Missing second review".into())
}
