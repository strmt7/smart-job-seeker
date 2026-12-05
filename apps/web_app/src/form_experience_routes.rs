//! Reviewed form-experience HTTP lifecycle; observations never execute actions.
use crate::{form_task, json_reply, now, random_id, request_error::RequestError, ReviewSession};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_workspace::{
    form_experience::{Control, Experience, Outcome, Platform, Stage},
    Workspace,
};

/// Handles one reviewed experience POST `path` with `body` in `ws`.
/// Returns None for unrelated paths, otherwise writes its JSON response.
/// Mutations that can change active lesson advice use the original session guard.
/// # Errors
/// Returns confirmation, category, revision or workspace failures unchanged.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &Workspace,
    session: Option<&ReviewSession>,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let result = match path {
        "/api/form-experiences/list" => list(ws),
        "/api/form-experiences/related" => related(ws, body),
        "/api/form-experiences/save" => save(ws, body),
        "/api/form-experiences/revoke" => revoke(ws, session, body),
        "/api/form-experiences/correct-outcome" => correct_outcome(ws, session, body),
        "/api/form-experiences/correct-note" => correct_note(ws, session, body),
        "/api/form-experiences/correct-expiry" => correct_expiry(ws, session, body),
        "/api/form-experiences/set-enabled" => set_enabled(ws, session, body),
        _ => return None,
    };
    Some(result.map(|response| json_reply(stream, "200 OK", response)))
}

/// Returns all saved observations and the current observation reference time.
fn list(ws: &Workspace) -> Result<Value, RequestError> {
    let entries = ws.form_experiences().map_err(|error| error.to_string())?;
    Ok(json!({"experiences":entries,"as_of":now()}))
}

/// Returns observations related to the selected stage/control and optional platform.
/// # Errors
/// Rejects invalid category values or unreadable workspace evidence.
fn related(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let stage: Stage =
        serde_json::from_value(body["stage"].clone()).map_err(|_| "Invalid stage")?;
    let control: Control =
        serde_json::from_value(body["control"].clone()).map_err(|_| "Invalid control")?;
    let platform: Option<Platform> =
        serde_json::from_value(body["platform"].clone()).map_err(|_| "Invalid platform")?;
    let entries = ws
        .related_form_experiences(stage, control, platform)
        .map_err(|error| error.to_string())?;
    Ok(json!({"experiences":entries}))
}

/// Saves one explicitly reviewed observation under a fresh server identity.
/// Returns the saved ID and revision; server-owned review/time fields replace
/// any supplied values before validation.
/// # Errors
/// Rejects missing confirmation, malformed categories or storage failure.
fn save(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    if body["confirmed"] != true {
        return Err("Review and confirm this experience before saving".into());
    }
    let mut value = body["experience"].clone();
    let object = value.as_object_mut().ok_or("Missing experience")?;
    object.insert("version".into(), json!(1));
    object.insert("reviewed".into(), json!(true));
    object.insert("enabled".into(), json!(true));
    object.insert("observed_at".into(), json!(now()));
    let experience: Experience =
        serde_json::from_value(value).map_err(|_| "Invalid experience categories")?;
    let id = random_id()?;
    let revision = ws
        .save_form_experience(&id, 0, &experience)
        .map_err(|error| error.to_string())?;
    Ok(json!({"id":id,"revision":revision}))
}

/// Checks whether a current form worker or unexpired review owns lesson advice.
fn mutation_blocked(session: Option<&ReviewSession>) -> bool {
    form_task::busy() || session.is_some_and(|review| review.created.elapsed() <= review.ttl)
}

/// Returns the reviewed observation identity and expected revision in `body`.
/// Checks a blocked review first, then the operation's confirmation, then ID
/// and revision; each operation retains its original confirmation message.
/// # Errors
/// Rejects active review, missing confirmation or incomplete identity.
fn mutation_identity<'a>(
    body: &'a Value,
    blocked: bool,
    confirmation: &'static str,
) -> Result<(&'a str, u64), RequestError> {
    if blocked {
        return Err("Close the active form review before changing lessons".into());
    }
    if body["confirmed"] != true {
        return Err(confirmation.into());
    }
    let id = body["id"].as_str().ok_or("Missing experience ID")?;
    let revision = body["revision"]
        .as_u64()
        .ok_or("Missing experience revision")?;
    Ok((id, revision))
}

/// Revokes the exact reviewed observation and revision, returning success.
/// # Errors
/// Rejects a blocked or unconfirmed change, stale identity or storage failure.
fn revoke(
    ws: &Workspace,
    session: Option<&ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let (id, revision) = mutation_identity(
        body,
        mutation_blocked(session),
        "Confirm removal before revoking this experience",
    )?;
    if !ws
        .revoke_form_experience(id, revision)
        .map_err(|error| error.to_string())?
    {
        return Err("Experience changed or was already removed; reload".into());
    }
    Ok(json!({"ok":true}))
}

/// Records the corrected user-observed outcome for the expected revision.
/// Returns its new revision without treating the observation as proof.
/// # Errors
/// Rejects blocked, unconfirmed, invalid or stale changes.
fn correct_outcome(
    ws: &Workspace,
    session: Option<&ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let (id, revision) = mutation_identity(
        body,
        mutation_blocked(session),
        "Confirm the corrected outcome",
    )?;
    let outcome: Outcome =
        serde_json::from_value(body["outcome"].clone()).map_err(|_| "Invalid outcome")?;
    let revision = ws
        .correct_form_experience_outcome(id, revision, outcome)
        .map_err(|error| error.to_string())?;
    Ok(json!({"revision":revision}))
}

/// Revises or removes the note, retaining the explicit local-model permission.
/// Returns the new observation revision.
/// # Errors
/// Rejects blocked, unconfirmed, malformed or stale changes.
fn correct_note(
    ws: &Workspace,
    session: Option<&ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let (id, revision) = mutation_identity(
        body,
        mutation_blocked(session),
        "Confirm the corrected context",
    )?;
    let note = match body.get("note").ok_or("Missing context")? {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        _ => return Err("Invalid context".into()),
    };
    let use_note_in_model = body["use_note_in_model"]
        .as_bool()
        .ok_or("Choose whether the local model may use this note")?;
    let revision = ws
        .correct_form_experience_note(id, revision, note, use_note_in_model)
        .map_err(|error| error.to_string())?;
    Ok(json!({"revision":revision}))
}

/// Corrects the exclusive usability cutoff for the expected observation revision.
/// Returns the new revision while retaining the saved observation.
/// # Errors
/// Rejects blocked, unconfirmed, invalid or stale changes.
fn correct_expiry(
    ws: &Workspace,
    session: Option<&ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let (id, revision) = mutation_identity(
        body,
        mutation_blocked(session),
        "Confirm the corrected expiry",
    )?;
    let expires_at =
        serde_json::from_value(body.get("expires_at").ok_or("Missing expiry")?.clone())
            .map_err(|_| "Invalid expiry")?;
    let revision = ws
        .correct_form_experience_expiry(id, revision, expires_at, now())
        .map_err(|error| error.to_string())?;
    Ok(json!({"revision":revision}))
}

/// Changes whether the saved observation may be offered as related evidence.
/// Returns the new revision.
/// # Errors
/// Rejects blocked, unconfirmed, malformed or stale changes.
fn set_enabled(
    ws: &Workspace,
    session: Option<&ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let (id, revision) =
        mutation_identity(body, mutation_blocked(session), "Confirm the lesson change")?;
    let enabled = body["enabled"].as_bool().ok_or("Missing enabled state")?;
    let revision = ws
        .set_form_experience_enabled(id, revision, enabled)
        .map_err(|error| error.to_string())?;
    Ok(json!({"revision":revision}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mutation_identity_preserves_review_confirmation_and_revision_precedence() {
        let empty = json!({});
        assert_eq!(
            mutation_identity(&empty, true, "Confirm this change")
                .unwrap_err()
                .to_string(),
            "Close the active form review before changing lessons"
        );
        assert_eq!(
            mutation_identity(&empty, false, "Confirm this change")
                .unwrap_err()
                .to_string(),
            "Confirm this change"
        );
        let confirmed = json!({"confirmed":true});
        assert_eq!(
            mutation_identity(&confirmed, false, "Confirm this change")
                .unwrap_err()
                .to_string(),
            "Missing experience ID"
        );
        let missing_revision = json!({"confirmed":true,"id":"fictional"});
        assert_eq!(
            mutation_identity(&missing_revision, false, "Confirm this change")
                .unwrap_err()
                .to_string(),
            "Missing experience revision"
        );
        let valid = json!({"confirmed":true,"id":"fictional","revision":7});
        assert_eq!(
            mutation_identity(&valid, false, "Confirm this change").unwrap(),
            ("fictional", 7)
        );
    }
}
