//! HTTP ownership for edits to the saved candidate profile and qualifications.

use crate::{
    campaign_constraints, candidate_history, interrupt_session, job_capture, json_reply, now,
    request_error::RequestError, ReviewSession, PROFILE_FIELDS,
};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_workspace::{FactOrigin, Workspace};

/// Handles candidate profile and qualification POST writes for the workspace.
///
/// The request body supplies either a directly attested qualification, a
/// correction with its original text, or a profile with its expected revision.
/// The session pointer lets a profile save or correction retire an affected
/// form session. Returns `None` when the route belongs to another owner.
///
/// # Errors
/// Rejects invalid or stale values and propagates workspace and session errors.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &mut Workspace,
    session: &mut Option<ReviewSession>,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let result = match path {
        "/api/facts" => add_fact(ws, body),
        "/api/facts/correct" => correct_fact(ws, session, body),
        "/api/profile" => save_profile(ws, session, body),
        _ => return None,
    };
    Some(result.map(|value| json_reply(stream, "200 OK", value)))
}

/// Records `body.text` as an attested qualification and returns its ID.
/// The accepted write invalidates saved candidate-dependent page captures.
///
/// # Errors
/// The qualification may be invalid or the workspace may reject the write.
fn add_fact(ws: &mut Workspace, body: &Value) -> Result<Value, RequestError> {
    let text = body["text"].as_str().ok_or("missing fact")?;
    if text.len() > 4000 {
        return Err("fact too long".into());
    }
    let id = ws
        .add_fact(text, FactOrigin::UserAttested)
        .map_err(|e| e.to_string())?;
    job_capture::invalidate_candidate_inputs(ws, job_capture::CandidateChange::Facts)?;
    Ok(json!({"id": id}))
}

/// Replaces the qualification named in the body if its original text matches.
/// Returns the new claim ID and a report on affected application preparation.
///
/// # Errors
/// The correction may be invalid, stale or unavailable to the workspace.
fn correct_fact(
    ws: &mut Workspace,
    session: &mut Option<ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let id = body["id"]
        .as_str()
        .filter(|id| !id.is_empty() && id.len() <= 128)
        .ok_or("Invalid qualification identity")?;
    let text = body["text"]
        .as_str()
        .filter(|text| !text.trim().is_empty() && text.len() <= 4000)
        .ok_or("Use a nonempty qualification up to 4,000 bytes")?;
    let expected = body["expected_text"]
        .as_str()
        .filter(|text| text.len() <= 4000)
        .ok_or("Original qualification text is required")?;
    let report = ws
        .correct_fact_if_unchanged(id, expected, text, now())
        .map_err(|e| e.to_string())?;
    job_capture::invalidate_candidate_inputs(ws, job_capture::CandidateChange::Facts)?;
    interrupt_session(ws, session, "Qualification changed")?;
    Ok(
        json!({"id":report.new_claim_id,"profile_revision":report.new_profile_revision,"invalidated_packets":report.invalidated_packets,"expired_grants":report.expired_grants,"reopened_to_prepared":report.reopened_to_prepared,"submitted_untouched":report.submitted_untouched}),
    )
}

/// Saves recognized profile fields at the specified revision and returns its
/// new revision. An older editor can omit career history to retain it.
///
/// # Errors
/// The request may fail validation, the revision check or a workspace operation.
fn save_profile(
    ws: &mut Workspace,
    session: &mut Option<ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let input = body.as_object().ok_or("profile must be an object")?;
    if input
        .keys()
        .any(|key| key != "_expected_profile_revision" && !PROFILE_FIELDS.contains(&key.as_str()))
    {
        return Err("unknown profile field".into());
    }
    let mut profile = serde_json::Map::new();
    // An older open editor has no history control. Preserve this newer
    // field unless explicitly supplied; the revision check below still
    // rejects a concurrent save. An explicit empty string clears it.
    let previous: Value = ws
        .candidate_profile()?
        .map(|raw| serde_json::from_str(&raw).map_err(|_| "Saved profile could not be read"))
        .transpose()?
        .unwrap_or(json!({}));
    for &field in PROFILE_FIELDS {
        let supplied = input.get(field).or_else(|| {
            (field == "career_history")
                .then(|| previous.get(field))
                .flatten()
        });
        let value = match supplied {
            Some(value) => value.as_str().ok_or("profile fields must be text")?,
            None => "",
        };
        if field == "career_history" {
            profile.insert(field.into(), json!(candidate_history::canonicalize(value)?));
            continue;
        }
        let limit = if matches!(field, "instructions" | "document_instructions") {
            16000
        } else {
            2000
        };
        if value.len() > limit {
            return Err(format!("{field} exceeds the size limit").into());
        }
        profile.insert(field.into(), json!(value));
    }
    for key in ["cv_template_id", "cover_template_id"] {
        let id = profile[key].as_str().unwrap_or("");
        if !id.is_empty() {
            let valid = ws
                .documents()
                .map_err(|e| e.to_string())?
                .iter()
                .any(|doc| {
                    doc.id == id
                        && (doc.name.to_lowercase().ends_with(".pdf")
                            || doc.name.to_lowercase().ends_with(".docx"))
                });
            if !valid {
                let label = if key == "cv_template_id" {
                    "CV"
                } else {
                    "cover letter"
                };
                return Err(format!("The selected {label} template is unavailable. Choose a saved PDF or DOCX, or clear the selection.").into());
            }
        }
    }
    campaign_constraints(&Value::Object(profile.clone()))?;
    if !["", "on", "off"].contains(&profile["auto_assess_ai"].as_str().unwrap_or("")) {
        return Err("Invalid automatic assessment setting".into());
    }
    let content = Value::Object(profile).to_string();
    let expected = input
        .get("_expected_profile_revision")
        .and_then(Value::as_str)
        .filter(|digest| {
            digest.len() == 64
                && digest
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
        .ok_or("Profile revision is missing or invalid; reload the page before saving")?;
    if !ws.save_candidate_profile_if_current(expected, &content)? {
        return Err(RequestError::ProfileChanged);
    }
    let revision = waypoint_domain::sha256_hex(content.as_bytes());
    if revision != expected {
        job_capture::invalidate_candidate_inputs(ws, job_capture::CandidateChange::Profile)?;
    }
    interrupt_session(ws, session, "Profile changed")?;
    Ok(json!({"ok":true,"profile_revision":revision}))
}
