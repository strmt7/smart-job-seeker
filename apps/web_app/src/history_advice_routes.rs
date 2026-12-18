//! Reviewed history advice HTTP admission, exact value readback and settlement.
use crate::{
    candidate_history, form_admission_id, form_review_current, history_advice,
    history_answer_source, history_batch, history_record_choice, json_reply, local_advice,
    model_preferences, remaining_session_seconds, request_error::RequestError, suggestions,
    ReviewSession,
};
use serde_json::{json, Value};
use std::{io::Write, time::Instant};
use waypoint_domain::Sha256Digest;
use waypoint_workspace::Workspace;

/// Handles one reviewed history route at `path`; returns None for unrelated paths.
/// Preserves form-session ownership, request binding, expiry and response shape.
/// # Errors
/// Returns malformed request, stale context or task lifecycle failures.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let result = match path {
        "/api/form/history-value" => read_value(ws, session.as_mut(), body),
        "/api/form/history-advice-pending" => {
            history_advice::TASK.pending().map_err(RequestError::from)
        }
        "/api/form/history-advice-start" => start(ws, session, body),
        "/api/form/history-advice-cancel" => cancel(body),
        "/api/form/history-advice-status" => status(ws, session.as_mut(), body),
        _ => return None,
    };
    Some(result.map(|value| json_reply(stream, "200 OK", value)))
}

/// Returns the selected reviewed component and exact history source link for a field.
/// # Errors
/// Rejects unavailable review/field, component or incompatible saved value.
fn read_value(
    ws: &Workspace,
    session: Option<&mut ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let id = body["session_id"].as_str().ok_or("Missing form session")?;
    let entry = body["entry_id"]
        .as_str()
        .filter(|entry| *entry != "auto")
        .ok_or("Choose a particular checked history entry")?;
    let selector = body["selector"].as_str().ok_or("Missing history field")?;
    let component = body["component"]
        .as_str()
        .filter(|key| key.len() <= 40)
        .ok_or("Invalid history component")?;
    let current = session
        .filter(|session| session.id == id)
        .ok_or("Form session expired")?;
    let (input, _) = history_inputs(ws, current, entry, &[selector.into()])?;
    verify_history_page(current)?;
    let history_advice::HistorySource::Selected(record) = input.source else {
        return Err("Choose a particular history entry".into());
    };
    let value = record
        .values
        .get(component)
        .and_then(|value| history_advice::value_for(&input.fields[0], component, value))
        .ok_or("The saved value does not fit this field or its subject")?;
    let digest = history_answer_source::source_digest(&record, component)
        .ok_or("History component is unavailable")?;
    let schema = Sha256Digest::of(&current.preview.schema.schema_hash_input());
    let review =
        history_answer_source::review_digest(&current.id, &schema, selector, digest.as_str());
    let source = history_answer_source::HistoryLink {
        entry_id: record.id,
        component: component.into(),
        source_sha256: digest.as_str().into(),
        review_sha256: review.as_str().into(),
    };
    Ok(json!({"selector":selector,"value":value,"history_source":source}))
}

/// Admits the original reviewed history request or recovers its exact existing receipt.
/// # Errors
/// Rejects malformed or mismatched scope, changed review or unavailable worker.
fn start(
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let id = body["session_id"].as_str().ok_or("Missing form session")?;
    let entry = body["entry_id"].as_str().ok_or("Choose a history entry")?;
    let selectors: Vec<String> =
        serde_json::from_value(body["selectors"].clone()).map_err(|_| "Select history fields")?;
    if body.get("request_digest").is_some() && body.get("request_id").is_none() {
        return Err("Missing history advice request ID".into());
    }
    let task = form_admission_id(
        body,
        HISTORY_ADMISSION_PREFIX,
        "Invalid history advice request ID",
    )?;
    let scope = history_admission_scope(body, &task)?;
    if let Some((_, supplied)) = scope {
        if supplied != history_admission_digest(id, entry, &selectors) {
            return Err("History advice request digest does not match the original fields".into());
        }
        if let Some(binding) = history_advice::TASK.binding(&task)? {
            if binding["session_id"].as_str() != Some(id)
                || binding["request_digest"].as_str() != Some(supplied)
            {
                return Err("History advice belongs to a different request".into());
            }
            let expires = session
                .as_ref()
                .filter(|current| current.id == id)
                .map(|current| remaining_session_seconds(current.ttl, current.created.elapsed()));
            return Ok(history_receipt(
                &task,
                scope,
                json!({"task_id":task,"expires_in_seconds":expires}),
            ));
        }
    }
    let current = session
        .as_mut()
        .filter(|session| session.id == id)
        .ok_or("Form session expired")?;
    let (input, digest) = history_inputs(ws, current, entry, &selectors)?;
    verify_history_page(current)?;
    let model = match std::env::var_os("SJS_STRATA_HISTORY") {
        Some(flag) if flag == "1" => local_advice::Backend::Strata,
        Some(_) => return Err("Set SJS_STRATA_HISTORY to 1 or leave it unset".into()),
        None => local_advice::Backend::Native(model_preferences::for_native(ws)?),
    };
    let mut binding =
        json!({"session_id":id,"entry_id":entry,"selectors":selectors,"digest":digest});
    if let Some((_, supplied)) = scope {
        binding["request_digest"] = json!(supplied);
    }
    history_advice::TASK.start(task.clone(), binding, model, move |model, control| {
        history_advice::propose_controlled(model, &input, control)
    })?;
    if let Some(current) = session.as_mut().filter(|session| session.id == id) {
        current.created = Instant::now();
        current.ttl = current.ttl.max(local_advice::RUN_BUDGET);
    }
    let expires = session
        .as_ref()
        .map(|current| remaining_session_seconds(current.ttl, current.created.elapsed()));
    Ok(history_receipt(
        &task,
        scope,
        json!({"task_id":task,"expires_in_seconds":expires}),
    ))
}

/// Requests cancellation of the task bound to the submitted review and scope.
/// # Errors
/// Rejects a missing or mismatched task or review.
fn cancel(body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("Missing history task")?;
    let session_id = body["session_id"].as_str().ok_or("Missing form session")?;
    let scope = history_admission_scope(body, id)?;
    if scope.is_none() {
        let pending = history_advice::TASK.pending()?;
        if pending["task_id"].as_str() != Some(id)
            || pending["binding"]["session_id"].as_str() != Some(session_id)
        {
            return Err("The history task does not belong to this review".into());
        }
    }
    history_advice::TASK.cancel_scoped(id, scope)?;
    Ok(history_receipt(id, scope, json!({"cancel_requested":true})))
}

/// Collects current reviewed advice, removing internal binding from readback.
/// # Errors
/// Rejects mismatched scope or invalid/unavailable task status.
fn status(
    ws: &Workspace,
    mut session: Option<&mut ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let id = body["task_id"]
        .as_str()
        .ok_or("Missing history advice task")?;
    let scope = history_admission_scope(body, id)?;
    let mut result = history_advice_status_scoped(ws, session.as_deref_mut(), id, scope)?;
    if result["status"] == "complete" {
        let current = session.ok_or("Form session expired")?;
        let schema = Sha256Digest::of(&current.preview.schema.schema_hash_input());
        for proposal in result["advice"]["proposals"]
            .as_array_mut()
            .ok_or("Missing history proposals")?
        {
            let selector = proposal["selector"]
                .as_str()
                .ok_or("Missing history field")?;
            let source = proposal["source_sha256"]
                .as_str()
                .ok_or("Missing history source")?;
            let digest =
                history_answer_source::review_digest(&current.id, &schema, selector, source);
            proposal["review_sha256"] = json!(digest.as_str());
        }
    }
    result
        .as_object_mut()
        .ok_or("Invalid history advice state")?
        .remove("binding");
    Ok(history_receipt(id, scope, result))
}

// Read native state only at admission and when returning usable answers.
// Status polling while the model runs must not repeatedly inspect the page.
fn verify_history_page(session: &mut ReviewSession) -> Result<(), String> {
    if !crate::form_links::controls_are_current(session) {
        session.preview.invalidate_changed_page();
        return Err(crate::form_preview::CHANGED_INFORMATIONAL_PREVIEW.into());
    }
    Ok(())
}

/// Builds bounded reviewed history inputs for `entry` and ordered `selectors`.
/// Returns the inputs and the exact current evidence binding digest.
/// Captures the job, destination and raw profile in one workspace read snapshot;
/// profile decoding and field/source construction happen after the read closes.
/// # Errors
/// Rejects expired/filled reviews, changed job or profile, or ineligible fields.
pub(crate) fn history_inputs(
    ws: &Workspace,
    session: &ReviewSession,
    entry: &str,
    selectors: &[String],
) -> Result<(history_advice::Inputs, String), String> {
    if session.created.elapsed() > session.ttl
        || session.filled
        || session.preview.review_mode() != crate::form_preview::ReviewMode::Active
    {
        return Err("Inspect the current form again".into());
    }
    let (job, raw_profile) = ws.read_snapshot(|ws| {
        let job = ws
            .job(&session.job_id)
            .map_err(|error| error.to_string())?
            .ok_or("Job not found")?;
        if !form_review_current(ws, &job, &session.url, session.listing_binding.as_ref())? {
            return Err("Job or destination changed; inspect again".into());
        }
        let raw_profile = ws.candidate_profile().map_err(|error| error.to_string())?;
        Ok::<_, RequestError>((job, raw_profile))
    })?;
    let profile: Value = raw_profile
        .map(|raw| serde_json::from_str(&raw))
        .transpose()
        .map_err(|_| "Stored profile is invalid")?
        .unwrap_or(json!({}));
    if Sha256Digest::of(&profile.to_string()) != session.profile_digest {
        return Err("Profile changed; inspect the form again".into());
    }
    let limit = if entry == "all" {
        suggestions::MAX_FIELDS
    } else {
        20
    };
    if selectors.is_empty() || selectors.len() > limit {
        return Err(format!("Select from one to {limit} fields"));
    }
    let mut fields = Vec::new();
    for selector in selectors {
        let field = session
            .preview
            .schema
            .fields
            .iter()
            .find(|field| &field.selector == selector)
            .ok_or("Selected history field is no longer present")?;
        if session.preview.model_review_selectors.contains(selector) {
            return Err("A selected field requires manual handling".into());
        }
        fields.push(field.clone());
    }
    if entry == "all" {
        history_batch::validate_fields(&fields)?;
    } else {
        history_advice::validate_scope(&fields)?;
    }
    let raw = profile["career_history"]
        .as_str()
        .ok_or("Add checked career history first")?;
    let source = if entry == "all" {
        let records = candidate_history::reviewed(raw)?;
        if records.is_empty() {
            return Err("Add checked career history first".into());
        }
        history_advice::HistorySource::AllFields(records)
    } else if entry == "auto" {
        history_record_choice::validate_section(&fields)?;
        let records = candidate_history::reviewed(raw)?;
        if records.is_empty() {
            return Err("Add checked career history first".into());
        }
        history_advice::HistorySource::Automatic(records)
    } else {
        history_advice::HistorySource::Selected(candidate_history::selected(raw, entry)?)
    };
    let digest=Sha256Digest::of(&json!({"version":2,"session":session.id,"job":job,"url":session.url,"profile":session.profile_digest.as_str(),"schema":session.preview.schema.schema_hash_input(),"source":source,"history_month":if matches!(entry,"auto"|"all") {history_record_choice::current_utc_month()} else {None},"selectors":selectors}).to_string()).as_str().to_owned();
    Ok((history_advice::Inputs { source, fields }, digest))
}

pub(crate) const HISTORY_ADMISSION_PREFIX: &str = "history-advice-";

/// Computes the compact original history-advice admission binding. The full
/// current history and inspected form are separately bound by `history_inputs`.
pub(crate) fn history_admission_digest(session: &str, entry: &str, selectors: &[String]) -> String {
    Sha256Digest::of(&json!(["waypoint-history-advice-v1", session, entry, selectors]).to_string())
        .as_str()
        .to_owned()
}

/// Decodes stable status/cancellation scope without accessing model work.
/// # Errors
/// Refuses a missing or malformed session or digest on a stable task.
fn history_admission_scope<'a>(
    body: &'a Value,
    id: &str,
) -> Result<Option<(&'a str, &'a str)>, String> {
    if !id.starts_with(HISTORY_ADMISSION_PREFIX) && body.get("request_digest").is_none() {
        return Ok(None);
    }
    let session = body["session_id"]
        .as_str()
        .filter(|value| !value.is_empty())
        .ok_or("Missing form session")?;
    let digest = body["request_digest"]
        .as_str()
        .filter(|value| {
            value.len() == 64
                && value
                    .bytes()
                    .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        })
        .ok_or("Invalid or missing history advice request digest")?;
    Ok(Some((session, digest)))
}

/// Attaches the stable task and small original request scope to the response.
fn history_receipt(id: &str, scope: Option<(&str, &str)>, mut result: Value) -> Value {
    if let Some((session, digest)) = scope {
        result["task_id"] = json!(id);
        result["session_id"] = json!(session);
        result["request_digest"] = json!(digest);
    }
    result
}

#[cfg(test)]
pub(crate) fn history_advice_status(
    ws: &Workspace,
    session: Option<&mut ReviewSession>,
    id: &str,
) -> Result<Value, String> {
    history_advice_status_scoped(ws, session, id, None)
}

/// Collects current advice after checking the original request scope, then
/// revalidates the full saved history, job and form context before publication.
/// # Errors
/// Refuses mismatched or unavailable work and invalid current history.
fn history_advice_status_scoped(
    ws: &Workspace,
    mut session: Option<&mut ReviewSession>,
    id: &str,
    scope: Option<(&str, &str)>,
) -> Result<Value, String> {
    let mut result = history_advice::TASK.poll_scoped(id, scope)?;
    if result["status"] == "complete" || result["status"] == "running" {
        let binding = result["binding"].clone();
        let fresh = (|| -> Result<String, String> {
            let current = session
                .as_deref_mut()
                .filter(|session| Some(session.id.as_str()) == binding["session_id"].as_str())
                .ok_or("Form session expired")?;
            let selectors: Vec<String> = serde_json::from_value(binding["selectors"].clone())
                .map_err(|_| "Invalid history advice binding")?;
            if result["status"] == "complete" {
                verify_history_page(current)?;
            }
            history_inputs(
                ws,
                current,
                binding["entry_id"]
                    .as_str()
                    .ok_or("Missing history entry")?,
                &selectors,
            )
            .map(|(_, digest)| digest)
        })();
        if fresh.as_ref().ok().map(String::as_str) != binding["digest"].as_str() {
            if result["status"] == "running" {
                history_advice::TASK.invalidate_session(
                    binding["session_id"].as_str().unwrap_or(""),
                    "History, job or inspected form changed; request new suggestions",
                )?;
                result = history_advice::TASK.poll_scoped(id, scope)?;
                result["cancel_requested"] = json!(true);
            } else {
                let inspect_again = session.as_ref().is_some_and(|current| {
                    binding["session_id"].as_str() == Some(current.id.as_str())
                        && current.preview.review_mode()
                            == crate::form_preview::ReviewMode::InspectAgain
                });
                result = json!({"status":"failed","binding":binding,"inspect_again":inspect_again,
                    "error":"History, job or inspected form changed; inspect and request suggestions again"});
            }
        }
    }
    result["expires_in_seconds"] = session
        .as_ref()
        .filter(|current| result["binding"]["session_id"].as_str() == Some(current.id.as_str()))
        .map(|current| remaining_session_seconds(current.ttl, current.created.elapsed()))
        .map_or(Value::Null, |value| json!(value));
    if result["status"] != "running" {
        result = history_advice::TASK.complete(id, result)?;
    }
    Ok(result)
}
