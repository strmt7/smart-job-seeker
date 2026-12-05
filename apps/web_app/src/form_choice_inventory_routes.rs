//! Read-only custom-choice and radio inventory for the exact live review.
use crate::{
    check_choice_page, custom_choice_snapshot, custom_radio_snapshot, json_reply,
    request_error::RequestError, ReviewSession,
};
use serde_json::{json, Value};
use std::io::Write;

/// Reads the requested custom control inventory in `session`. Returns None for unrelated routes.
/// # Errors
/// Reports stale review or unavailable current inventory.
pub(crate) fn reply(
    stream: &mut impl Write,
    session: &mut Option<ReviewSession>,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let response = match path {
        "/api/form/custom-choices" => choices(session, body),
        "/api/form/custom-radio-groups" => radio_groups(session, body),
        _ => return None,
    };
    Some(response.map(|value| json_reply(stream, "200 OK", value)))
}

/// Returns the observed inventory and exact current snapshot digest for the requested session.
/// # Errors
/// Rejects expired/mismatched session or failed native inventory read.
fn choices(session: &mut Option<ReviewSession>, body: &Value) -> Result<Value, RequestError> {
    let id = body["session_id"].as_str().ok_or("missing session")?;
    let current = session
        .as_mut()
        .filter(|s| s.id == id && s.created.elapsed() <= s.ttl)
        .ok_or("Form session expired")?;
    let (choices, digest) = custom_choice_snapshot(&mut current.driver)?;
    let can_open = check_choice_page(current).is_ok();
    let pending_selected =
        current
            .pending_choice_visual
            .as_ref()
            .and_then(|(selector, _, _, option)| {
                option
                    .as_ref()
                    .map(|option| json!({"selector":selector,"option":option}))
            });
    Ok(
        json!({"choices":choices.choices,"incomplete":choices.incomplete,"snapshot_digest":digest,"can_open":can_open,"pending_selected":pending_selected}),
    )
}

/// Returns the observed inventory and exact current snapshot digest for the requested session.
/// # Errors
/// Rejects expired/mismatched session or failed native inventory read.
fn radio_groups(session: &mut Option<ReviewSession>, body: &Value) -> Result<Value, RequestError> {
    let id = body["session_id"].as_str().ok_or("missing session")?;
    let current = session
        .as_mut()
        .filter(|s| s.id == id && s.created.elapsed() <= s.ttl)
        .ok_or("Form session expired")?;
    let (inventory, digest) = custom_radio_snapshot(&mut current.driver)?;
    Ok(
        json!({"groups":inventory.groups,"incomplete":inventory.incomplete,"snapshot_digest":digest}),
    )
}
