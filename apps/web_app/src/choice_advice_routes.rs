//! HTTP admission and scoped status collection for advisory form choices.

use crate::{
    choice_advice, choice_field_scope, custom_choice_snapshot, custom_radio_snapshot,
    form_admission_id, json_reply, model_preferences, request_error::RequestError, ReviewSession,
};
use serde_json::{json, Value};
use std::{io::Write, time::Instant};
use waypoint_domain::Sha256Digest;
use waypoint_workspace::Workspace;

/// Dispatches the advisory choice POST `body` for `path` using the live
/// `session` and model settings in `ws`. Returns `None` for unrelated paths.
///
/// # Errors
/// Rejects invalid advice requests, unavailable reviews and unsupported answers.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let result = match path {
        "/api/form/custom-choice-advice-pending" => {
            choice_advice::pending().map_err(RequestError::from)
        }
        "/api/form/custom-choice-advice-start" => start(ws, session, body, false),
        "/api/form/custom-radio-advice-start" => start(ws, session, body, true),
        "/api/form/custom-choice-advice-status" => status(session, body),
        _ => return None,
    };
    Some(result.map(|value| json_reply(stream, "200 OK", value)))
}

/// Resolves the exact answer and current control specified in `body`.
/// Returns deterministic advice for a unique exact option, or a model task
/// receipt. An optional request nonce binds either result before the first
/// send. `radio` chooses the inspected control kind and error messages.
///
/// # Errors
/// Rejects stale snapshots, invalid answers and unsupported control inventories.
fn start(
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    body: &Value,
    radio: bool,
) -> Result<Value, RequestError> {
    let id = body["session_id"].as_str().ok_or("missing session")?;
    let selector = body["selector"]
        .as_str()
        .filter(|value| !value.is_empty() && value.len() <= 4096)
        .ok_or(if radio {
            "Invalid radio selector"
        } else {
            "Invalid choice selector"
        })?;
    let answer = body["answer"]
        .as_str()
        .filter(|value| !value.trim().is_empty() && value.len() <= 600)
        .ok_or("Provide an answer of at most 600 bytes")?;
    let expected = body["snapshot_digest"]
        .as_str()
        .filter(|value| value.len() == 64)
        .ok_or(if radio {
            "Missing radio snapshot"
        } else {
            "Missing choice snapshot"
        })?;
    let task_id = form_admission_id(
        body,
        choice_advice::ADMISSION_PREFIX,
        "Invalid choice advice request ID",
    )?;
    let current = session
        .as_mut()
        .filter(|s| s.id == id && s.created.elapsed() <= s.ttl)
        .ok_or("Form session expired")?;
    let (question, options, digest) = if radio {
        radio_options(current, selector, expected)?
    } else {
        choice_options(current, selector, expected)?
    };
    let result = choice_advice::admit(
        choice_advice::Request {
            id: task_id,
            session: current.id.clone(),
            selector: selector.to_owned(),
            digest,
            question,
            answer: answer.to_owned(),
            options,
            radio,
        },
        || model_preferences::ModelSelection::configured(ws),
    )?;
    current.created = Instant::now();
    Ok(result)
}

/// Returns the labelled choice, its visible options and matching snapshot
/// for `selector` in `current`, or rejects an unavailable control.
fn choice_options(
    current: &mut ReviewSession,
    selector: &str,
    expected: &str,
) -> Result<(String, Vec<String>, String), RequestError> {
    let (inventory, digest) = custom_choice_snapshot(&mut current.driver)?;
    if digest != expected {
        return Err("The page changed; inspect choices again".into());
    }
    let invalid = "Open an unambiguous, labelled choice before requesting advice";
    let mut matches = inventory
        .choices
        .into_iter()
        .filter(|choice| choice.selector == selector);
    let choice = matches.next().ok_or(invalid)?;
    if matches.next().is_some()
        || !choice.expanded
        || choice.label == "Unlabelled choice"
        || choice.options.is_empty()
    {
        return Err(invalid.into());
    }
    Ok((choice.label, choice.options, digest))
}

/// Returns the labelled radio group, available options and matching snapshot
/// for `selector` in `current`, or rejects an unavailable radio inventory.
fn radio_options(
    current: &mut ReviewSession,
    selector: &str,
    expected: &str,
) -> Result<(String, Vec<String>, String), RequestError> {
    let (inventory, digest) = custom_radio_snapshot(&mut current.driver)?;
    if digest != expected {
        return Err("The page changed; inspect radio groups again".into());
    }
    let invalid = "Radio question is unavailable or incomplete; review it manually";
    let mut groups = inventory
        .groups
        .into_iter()
        .filter(|group| group.selector == selector);
    let group = groups.next().ok_or(invalid)?;
    if inventory.incomplete
        || groups.next().is_some()
        || group.incomplete
        || group.label == "Unlabelled radio group"
    {
        return Err(invalid.into());
    }
    let options: Vec<_> = group
        .options
        .into_iter()
        .filter(|option| !option.disabled)
        .map(|option| option.label)
        .collect();
    if options.is_empty() {
        return Err("No available radio options were found".into());
    }
    Ok((group.label, options, digest))
}

/// Collects the scoped or legacy task in `body`, checks current page evidence
/// through `session` and returns the public result without internal snapshot
/// identity. Returns an error if the task scope does not match.
fn status(session: &mut Option<ReviewSession>, body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    let answer_digest = body
        .get("answer_sha256")
        .map(|value| {
            let hash = value.as_str().ok_or("Invalid choice answer digest")?;
            Sha256Digest::new(hash).map_err(|_| "Invalid choice answer digest")
        })
        .transpose()?;
    let scope =
        if body.get("selector").is_some() || body.get("radio").is_some() || answer_digest.is_some()
        {
            let (session, selector) = choice_field_scope(body, "selector")?;
            let radio = body["radio"]
                .as_bool()
                .ok_or("Missing choice advice kind")?;
            let answer_digest = answer_digest
                .as_ref()
                .ok_or("Missing choice answer digest")?;
            Some(choice_advice::Scope {
                session,
                selector,
                radio,
                answer_digest,
            })
        } else {
            None
        };
    if id.starts_with(choice_advice::ADMISSION_PREFIX) && scope.is_none() {
        return Err("The choice advice requires its original scope".into());
    }
    let mut result = choice_advice::poll(id, scope)?;
    if matches!(result["status"].as_str(), Some("running" | "complete")) {
        if let Some(current) = session.as_mut().filter(|s| {
            Some(s.id.as_str()) == result["session_id"].as_str() && s.created.elapsed() <= s.ttl
        }) {
            current.created = Instant::now();
            if result["status"] == "complete" {
                let fresh_digest = if result["radio"] == true {
                    custom_radio_snapshot(&mut current.driver)
                        .ok()
                        .map(|(_, digest)| digest)
                } else {
                    custom_choice_snapshot(&mut current.driver)
                        .ok()
                        .map(|(_, digest)| digest)
                };
                if fresh_digest != result["snapshot_digest"].as_str().map(str::to_owned) {
                    result = json!({"status":"failed","session_id":current.id,"error":"The page changed; inspect the choice again"});
                }
            }
        } else if result["status"] == "complete" {
            result = json!({"status":"failed","session_id":result["session_id"],"error":"The review session ended or changed"});
        }
    }
    if result["status"] != "running" {
        choice_advice::complete(id, result.clone())?;
    }
    if let Some(object) = result.as_object_mut() {
        object.remove("snapshot_digest");
    }
    Ok(result)
}
