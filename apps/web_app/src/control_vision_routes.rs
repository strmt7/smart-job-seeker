//! HTTP status collection for a control visual review.

use crate::{
    choice_field_scope, choice_option_scope, control_rank, control_vision, custom_choice_action,
    custom_choice_snapshot, custom_radio_snapshot, form_preview, json_reply, now,
    request_error::RequestError, verify_selected_choices_except, ReviewSession,
};
use serde_json::{json, Value};
use std::{io::Write, time::Instant};
use waypoint_domain::JobIdentityId;
use waypoint_workspace::Workspace;

/// Routes a visual status POST by `path` and writes its result for the live `session`.
/// Returns `None` for unrelated paths. Review completion can update evidence in `ws`.
///
/// # Errors
/// Rejects invalid task scopes and reports failures to collect or persist the result.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let result = match path {
        "/api/form/control-vision-pending" => control_vision::pending().map_err(RequestError::from),
        "/api/form/control-vision-status" => status(ws, session, body),
        _ => return None,
    };
    Some(result.map(|value| json_reply(stream, "200 OK", value)))
}

/// Qualifies the task in `body` against the live `session` and updates `ws`
/// when evidence or a pending review needs to be recorded. Returns the public
/// status without internal selector, snapshot or image identity fields.
///
/// # Errors
/// Reports unavailable tasks, invalid scopes and workspace update failures.
fn status(
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    let mut result = poll(id, body)?;
    if matches!(result["status"].as_str(), Some("running" | "complete")) {
        let current = session.as_mut().filter(|s| {
            Some(s.id.as_str()) == result["session_id"].as_str() && s.created.elapsed() <= s.ttl
        });
        if let Some(current) = current {
            current.created = Instant::now();
            if result["status"] == "complete" {
                let choice = result["choice"] == true;
                let radio = matches!(
                    result["rank_task_id"].as_str(),
                    Some("custom-radio-option" | "custom-radio-group")
                );
                let current_snapshot = if radio {
                    custom_radio_snapshot(&mut current.driver).map(|(_, digest)| digest)
                } else if choice {
                    custom_choice_snapshot(&mut current.driver).map(|(_, digest)| digest)
                } else {
                    control_rank::snapshot(&mut current.driver).map(|(_, digest)| digest)
                }
                .ok();
                let image = result["selector"].as_str().and_then(|selector| {
                    current
                        .driver
                        .with_review_timeout(|driver| {
                            if result["rank_task_id"] == "custom-radio-group" {
                                driver.screenshot_custom_radio_question(selector)
                            } else if radio {
                                driver.screenshot_custom_radio_option(
                                    selector,
                                    result["label"].as_str().unwrap_or(""),
                                )
                            } else if result["rank_task_id"] == "custom-choice-selected" {
                                driver.screenshot_control(selector)
                            } else if result["rank_task_id"] == "custom-choice-option" {
                                driver.screenshot_custom_choice_option(
                                    selector,
                                    result["label"].as_str().unwrap_or(""),
                                )
                            } else if choice {
                                driver.screenshot_field_context(selector)
                            } else {
                                driver.screenshot_control(selector)
                            }
                        })
                        .ok()
                });
                let final_snapshot = if radio {
                    custom_radio_snapshot(&mut current.driver).map(|(_, digest)| digest)
                } else if choice {
                    custom_choice_snapshot(&mut current.driver).map(|(_, digest)| digest)
                } else {
                    control_rank::snapshot(&mut current.driver).map(|(_, digest)| digest)
                }
                .ok();
                let same = control_vision::capture_is_current(
                    result["snapshot_digest"].as_str(),
                    current_snapshot.as_deref(),
                    final_snapshot.as_deref(),
                    result["image_hash"].as_str(),
                    image.as_deref(),
                );
                let previously_stale = result["comparison"] == "stale";
                if !same || previously_stale {
                    result["comparison"] = json!("stale");
                    if result["rank_task_id"] == "custom-choice-selected" {
                        result["post_choice_review_finished"] = json!(false);
                    }
                }
                if result["comparison"] != "label_observed" {
                    let reason = "Control visual review is uncertain or stale; inspect manually";
                    ws.mark_manual_review(&current.job_id, reason, now())
                        .map_err(|e| e.to_string())?;
                    if !current
                        .preview
                        .manual_review
                        .iter()
                        .any(|item| item == reason)
                    {
                        current.preview.manual_review.push(reason.into());
                    }
                }
                if result["result_saved"].is_null() {
                    let saved = current.record.as_mut().is_some_and(|record| record.event(json!({"type":"control_visual_result","time":now(),"task_id":id,"label":result["label"],"buttons":result["buttons"],"comparison":result["comparison"],"inference":result["inference"],"image_sha256":result["image_hash"],"note":"Model transcription is advisory and does not prove a control's effect."})).is_ok());
                    result["result_saved"] = json!(saved);
                } else if !same && !previously_stale {
                    let saved = current.record.as_mut().is_some_and(|record| {
                        record
                            .event(json!({"type":"control_visual_stale","time":now(),"task_id":id}))
                            .is_ok()
                    });
                    result["result_saved"] = json!(saved && result["result_saved"] == true);
                }
            }
        } else if result["status"] == "complete" {
            result = json!({"status":"failed","session_id":result["session_id"],"job_id":result["job_id"],"pending_revision":result["pending_revision"],"error":"The review session ended; inspect the page manually"});
        } else {
            result["session_unavailable"] = json!(true);
        }
    }
    if result["status"] == "failed" && result["failure_recorded"].is_null() {
        let job = JobIdentityId::new(result["job_id"].as_str().ok_or("missing review job")?)
            .map_err(|e| e.to_string())?;
        let reason = "Control visual review failed; inspect manually";
        ws.mark_manual_review(&job, reason, now())
            .map_err(|e| e.to_string())?;
        if let Some(current) = session.as_mut().filter(|s| s.job_id == job) {
            if !current
                .preview
                .manual_review
                .iter()
                .any(|item| item == reason)
            {
                current.preview.manual_review.push(reason.into());
            }
        }
        result["failure_recorded"] = json!(true);
    }
    if result["status"] != "running" {
        if result["pending_finished"].is_null() {
            let job = JobIdentityId::new(result["job_id"].as_str().ok_or("missing review job")?)
                .map_err(|e| e.to_string())?;
            let revision = result["pending_revision"]
                .as_i64()
                .ok_or("missing pending review revision")?;
            control_vision::finish_pending(ws, &job, id, revision)?;
            result["pending_finished"] = json!(true);
        }
        if result["choice"] == true
            && matches!(
                result["rank_task_id"].as_str(),
                Some("custom-choice" | "custom-choice-selected")
            )
            && result["comparison"] == "label_observed"
            && result["capture_saved"] == true
            && result["result_saved"] == true
            && result["pending_finished"] == true
        {
            if let Some(current) = session
                .as_mut()
                .filter(|s| Some(s.id.as_str()) == result["session_id"].as_str())
            {
                if let Some((selector, action_id, revision, selected)) =
                    current.pending_choice_visual.clone()
                {
                    if result["selector"].as_str() == Some(selector.as_str()) {
                        let (inventory, digest) = custom_choice_snapshot(&mut current.driver)?;
                        let expanded = inventory
                            .choices
                            .iter()
                            .filter(|choice| choice.selector == selector && choice.expanded)
                            .count()
                            == 1;
                        let expected_visual = match selected.as_deref() {
                            Some(value) => {
                                result["rank_task_id"] == "custom-choice-selected"
                                    && result["label"].as_str() == Some(value)
                            }
                            None => result["rank_task_id"] == "custom-choice" && expanded,
                        };
                        if expected_visual
                            && result["snapshot_digest"].as_str() == Some(digest.as_str())
                        {
                            if let Some(value) = selected.as_deref() {
                                verify_selected_choices_except(current, Some(&selector))?;
                                current
                                    .driver
                                    .with_review_timeout(|driver| {
                                        driver.verify_custom_choice_value(&selector, value)
                                    })
                                    .map_err(|_| "Selected value changed during visual review")?;
                            }
                            custom_choice_action::finish_pending(
                                ws,
                                &current.job_id,
                                &action_id,
                                revision,
                            )?;
                            if let Some(value) = selected {
                                current
                                    .selected_choices
                                    .retain(|(previous, _)| previous != &selector);
                                current.selected_choices.push((selector, value));
                            }
                            current.pending_choice_visual = None;
                            current.preview.manual_review.retain(|reason| {
                                reason != form_preview::POST_CHOICE_VISUAL_REQUIRED
                            });
                            result["post_choice_review_finished"] = json!(true);
                        }
                    }
                }
            }
        }
        control_vision::complete(id, result.clone())?;
    }
    if let Some(object) = result.as_object_mut() {
        object.remove("selector");
        object.remove("snapshot_digest");
        object.remove("image_hash");
    }
    Ok(result)
}

/// Validate the scope in `body` and read the matching active or retained task.
/// An unscoped request reads the task by `id` for older callers.
///
/// # Errors
/// Rejects conflicting selectors or a scope that does not match the task.
fn poll(id: &str, body: &Value) -> Result<Value, String> {
    let selected = body.get("selected_selector");
    let field = body.get("field_selector");
    let option = body.get("option_selector").is_some() || body.get("option_label").is_some();
    let radio = body.get("radio_selector").is_some() || body.get("radio_option").is_some();
    match (selected, field, option, radio) {
        (None, None, false, true) => {
            let (review, selector, label) = if body.get("radio_option").is_some() {
                let (review, selector, label) =
                    choice_option_scope(body, "radio_selector", "radio_option")?;
                (review, selector, Some(label))
            } else {
                let (review, selector) = choice_field_scope(body, "radio_selector")?;
                (review, selector, None)
            };
            control_vision::poll_radio(id, review, selector, label)
        }
        (None, None, true, false) => {
            let (review, selector, label) =
                choice_option_scope(body, "option_selector", "option_label")?;
            control_vision::poll_option(id, review, selector, label)
        }
        (Some(selector), None, false, false) => {
            let selector = selector
                .as_str()
                .filter(|value| !value.trim().is_empty() && value.len() <= 4096)
                .ok_or("Invalid selected field selector")?;
            let review = body["session_id"]
                .as_str()
                .filter(|value| !value.trim().is_empty())
                .ok_or("The selected value check needs its review session")?;
            control_vision::poll_selected(id, review, selector)
        }
        (None, Some(_), false, false) => {
            let (review, selector) = choice_field_scope(body, "field_selector")?;
            control_vision::poll_field(id, review, selector)
        }
        (None, None, false, false) => control_vision::poll(id),
        _ => Err("Choose a single visual check scope".into()),
    }
}
