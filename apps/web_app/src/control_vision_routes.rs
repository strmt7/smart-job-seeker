//! HTTP admission and status collection for a control visual review.

use crate::{
    choice_field_scope, choice_option_scope, control_rank, control_vision, custom_choice_action,
    custom_choice_snapshot, custom_radio_snapshot, form_admission_id, form_preview, json_reply,
    model_preferences, now, request_error::RequestError, scroll_closed_choice_for_visual,
    verify_selected_choices_except, ReviewSession,
};
use serde_json::{json, Value};
use std::{io::Write, time::Instant};
use waypoint_domain::JobIdentityId;
use waypoint_workspace::Workspace;

/// Routes a visual admission or status POST by `path` and writes its result for the live `session`.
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
        "/api/form/custom-radio-option-vision-start"
        | "/api/form/custom-radio-group-vision-start" => start_radio(ws, session, path, body),
        "/api/form/custom-choice-vision-start"
        | "/api/form/custom-choice-option-vision-start"
        | "/api/form/custom-choice-selected-vision-start" => start_choice(ws, session, path, body),
        "/api/form/control-vision-start" => start_control(ws, session, body),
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
    let focused = body.get("rank_task_id").is_some() || body.get("control_index").is_some();
    match (selected, field, option, radio, focused) {
        (None, None, false, false, true) => {
            let review = body["session_id"]
                .as_str()
                .filter(|value| !value.trim().is_empty())
                .ok_or("The control check needs its review session")?;
            let rank = body["rank_task_id"]
                .as_str()
                .filter(|value| !value.trim().is_empty())
                .ok_or("Missing control ranking")?;
            let index = body["control_index"]
                .as_u64()
                .and_then(|value| usize::try_from(value).ok())
                .filter(|value| *value < 30)
                .ok_or("Invalid control index")?;
            control_vision::poll_focused(id, review, rank, index)
        }
        (None, None, false, true, false) => {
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
        (None, None, true, false, false) => {
            let (review, selector, label) =
                choice_option_scope(body, "option_selector", "option_label")?;
            control_vision::poll_option(id, review, selector, label)
        }
        (Some(selector), None, false, false, false) => {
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
        (None, Some(_), false, false, false) => {
            let (review, selector) = choice_field_scope(body, "field_selector")?;
            control_vision::poll_field(id, review, selector)
        }
        (None, None, false, false, false) if id.starts_with(control_vision::ADMISSION_PREFIX) => {
            Err("The visual check requires its original scope".into())
        }
        (None, None, false, false, false) => control_vision::poll(id),
        _ => Err("Choose a single visual check scope".into()),
    }
}

/// Captures the requested radio question or option after checking the exact group and inventory.
/// Uses the live `session` to read and capture the field specified in `body`.
/// Saves the capture and pending review in `ws`, then returns the task receipt.
///
/// # Errors
/// Rejects incomplete or stale evidence and reports capture or admission failures.
fn start_radio(
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    path: &str,
    body: &Value,
) -> Result<Value, RequestError> {
    let option_review = path == "/api/form/custom-radio-option-vision-start";
    let id = body["session_id"].as_str().ok_or("missing session")?;
    let selector = body["selector"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 4096)
        .ok_or("Invalid radio selector")?;
    let option = if option_review {
        Some(
            body["option"]
                .as_str()
                .filter(|s| !s.is_empty() && s.len() <= 200 && *s == s.trim())
                .ok_or("Invalid radio option")?,
        )
    } else {
        None
    };
    let expected = body["snapshot_digest"]
        .as_str()
        .filter(|s| s.len() == 64)
        .ok_or("Missing radio snapshot")?;
    let admission = VisualAdmission::new(
        path,
        body,
        json!({"session_id":id,"selector":selector,"option":option,"snapshot_digest":expected}),
    )?;
    if let Some(receipt) = admission.replay()? {
        return Ok(receipt);
    }
    let current = session
        .as_mut()
        .filter(|s| s.id == id && s.created.elapsed() <= s.ttl)
        .ok_or("Form session expired")?;
    let (inventory, digest) = custom_radio_snapshot(&mut current.driver)?;
    if digest != expected {
        return Err("The page changed; inspect radio groups again".into());
    }
    let groups: Vec<_> = inventory
        .groups
        .iter()
        .filter(|group| group.selector == selector)
        .collect();
    if inventory.incomplete || groups.len() != 1 || groups[0].incomplete {
        return Err("Radio group is unavailable or incomplete".into());
    }
    let label = if let Some(option) = option {
        if groups[0]
            .options
            .iter()
            .any(|item| item.checked != Some(false))
            || groups[0]
                .options
                .iter()
                .filter(|item| item.label == option && !item.disabled)
                .count()
                != 1
        {
            return Err("Radio option is unavailable, ambiguous, or already selected".into());
        }
        option.to_owned()
    } else {
        let label = &groups[0].label;
        if label == "Unlabelled radio group"
            || inventory
                .groups
                .iter()
                .filter(|group| {
                    control_vision::normalize_choice_label(&group.label)
                        == control_vision::normalize_choice_label(label)
                })
                .count()
                != 1
        {
            return Err("Radio question is unlabelled or ambiguous".into());
        }
        label.clone()
    };
    let image = current
        .driver
        .with_review_timeout(|driver| {
            if option_review {
                driver.screenshot_custom_radio_option(selector, &label)
            } else {
                driver.screenshot_custom_radio_question(selector)
            }
        })
        .map_err(|error| format!("Could not capture the radio control: {error}"))?;
    if custom_radio_snapshot(&mut current.driver)?.1 != digest {
        return Err("The page changed during capture; inspect radio groups again".into());
    }
    admit_capture(
        ws,
        current,
        admission,
        CapturedReview {
            rank_task: if option_review {
                "custom-radio-option"
            } else {
                "custom-radio-group"
            }
            .into(),
            control_index: 0,
            selector: selector.into(),
            digest,
            image,
            label,
            ambiguous: false,
            kind: CaptureKind::Radio,
        },
    )
}

/// Captures the reviewed field, displayed option or selected value after checking the current inventory.
/// Uses the live `session` to read and capture the field specified in `body`.
/// Saves the capture and pending review in `ws`, then returns the task receipt.
///
/// # Errors
/// Rejects incomplete or stale evidence and reports capture or admission failures.
fn start_choice(
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    path: &str,
    body: &Value,
) -> Result<Value, RequestError> {
    let option_review = path == "/api/form/custom-choice-option-vision-start";
    let selected_review = path == "/api/form/custom-choice-selected-vision-start";
    let id = body["session_id"].as_str().ok_or("missing session")?;
    let selector = body["selector"]
        .as_str()
        .filter(|value| !value.is_empty() && value.len() <= 4096)
        .ok_or("Invalid choice selector")?;
    let expected = body["snapshot_digest"]
        .as_str()
        .filter(|value| value.len() == 64)
        .ok_or("Missing choice snapshot")?;
    let option = if option_review {
        body["option"].as_str()
    } else {
        None
    };
    let admission = VisualAdmission::new(
        path,
        body,
        json!({"session_id":id,"selector":selector,"option":option,"snapshot_digest":expected}),
    )?;
    if let Some(receipt) = admission.replay()? {
        return Ok(receipt);
    }
    let current = session
        .as_mut()
        .filter(|s| s.id == id && s.created.elapsed() <= s.ttl)
        .ok_or("Form session expired")?;
    let (inventory, digest) = custom_choice_snapshot(&mut current.driver)?;
    if digest != expected {
        return Err("The page changed; inspect choices again".into());
    }
    let matches: Vec<_> = inventory
        .choices
        .iter()
        .filter(|choice| choice.selector == selector)
        .collect();
    if matches.len() != 1 {
        return Err("The choice is unavailable or ambiguous".into());
    }
    let label = if selected_review {
        current
            .pending_choice_visual
            .as_ref()
            .filter(|pending| pending.0 == selector)
            .and_then(|pending| pending.3.clone())
            .ok_or("No selected value is awaiting visual review")?
    } else if option_review {
        let option = body["option"]
            .as_str()
            .filter(|value| !value.is_empty() && value.len() <= 200 && *value == value.trim())
            .ok_or("Invalid choice option")?;
        if !matches[0].expanded
            || matches[0]
                .options
                .iter()
                .filter(|value| value.as_str() == option)
                .count()
                != 1
        {
            return Err("Choice option is unavailable or ambiguous; inspect again".into());
        }
        option.to_owned()
    } else {
        matches[0].label.clone()
    };
    // A closed choice can be offscreen even though it appears in the
    // inventory. Locate it for the visual check, then reject any page
    // or inventory change caused by scroll handlers. Never scroll an
    // open list here: that can close it or change the reviewed option.
    if !selected_review && !option_review && !matches[0].expanded {
        scroll_closed_choice_for_visual(current, selector, &digest)?;
    }
    let normalized = |value: &str| {
        value
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    let ambiguous = if selected_review {
        false
    } else if option_review {
        matches[0]
            .options
            .iter()
            .filter(|option| normalized(option) == normalized(&label))
            .count()
            != 1
    } else {
        label == "Unlabelled choice"
            || inventory
                .choices
                .iter()
                .filter(|choice| {
                    control_vision::normalize_choice_label(&choice.label)
                        == control_vision::normalize_choice_label(&label)
                })
                .count()
                != 1
    };
    let image = current
        .driver
        .with_review_timeout(|driver| {
            if selected_review {
                driver.screenshot_control(selector)
            } else if option_review {
                driver.screenshot_custom_choice_option(selector, &label)
            } else {
                driver.screenshot_field_context(selector)
            }
        })
        .map_err(|error| format!("Could not capture the choice: {error}"))?;
    if custom_choice_snapshot(&mut current.driver)?.1 != digest {
        return Err("The page changed during capture; inspect choices again".into());
    }
    admit_capture(
        ws,
        current,
        admission,
        CapturedReview {
            rank_task: if selected_review {
                "custom-choice-selected"
            } else if option_review {
                "custom-choice-option"
            } else {
                "custom-choice"
            }
            .into(),
            control_index: 0,
            selector: selector.into(),
            digest,
            image,
            label,
            ambiguous,
            kind: CaptureKind::Choice,
        },
    )
}

/// Captures the control identified by the completed ranked advice and current snapshot.
/// Uses the live `session` to read and capture the field specified in `body`.
/// Saves the capture and pending review in `ws`, then returns the task receipt.
///
/// # Errors
/// Rejects incomplete or stale evidence and reports capture or admission failures.
fn start_control(
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let source = body["task_id"].as_str().ok_or("missing advice task")?;
    let index = body["index"]
        .as_u64()
        .and_then(|value| usize::try_from(value).ok())
        .filter(|value| *value < 30)
        .ok_or("Invalid control index")?;
    let admission = VisualAdmission::new(
        "/api/form/control-vision-start",
        body,
        json!({"rank_task_id":source,"control_index":index}),
    )?;
    if let Some(receipt) = admission.replay()? {
        return Ok(receipt);
    }
    let advice = control_rank::poll(source)?;
    if advice["status"] != "complete" {
        return Err("Control advice is unavailable; inspect again".into());
    }
    let current = session
        .as_mut()
        .filter(|s| {
            Some(s.id.as_str()) == advice["session_id"].as_str() && s.created.elapsed() <= s.ttl
        })
        .ok_or("Form session expired")?;
    let controls = advice["controls"]["controls"]
        .as_array()
        .ok_or("Control inventory unavailable")?;
    let control = controls.get(index).ok_or("Control is unavailable")?;
    let label = control["label"]
        .as_str()
        .filter(|label| !label.is_empty())
        .ok_or("Control label unavailable")?
        .to_owned();
    let selector = control["selector"]
        .as_str()
        .filter(|selector| !selector.is_empty() && selector.len() <= 4096)
        .ok_or("Control selector unavailable")?
        .to_owned();
    let digest = advice["snapshot_digest"]
        .as_str()
        .ok_or("Control snapshot unavailable")?
        .to_owned();
    let normalized = |value: &str| {
        value
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    let ambiguous = label == "Unlabelled control"
        || controls
            .iter()
            .filter(|item| {
                item["label"]
                    .as_str()
                    .is_some_and(|value| normalized(value) == normalized(&label))
            })
            .count()
            != 1;
    if control_rank::snapshot(&mut current.driver)
        .ok()
        .map(|(_, value)| value)
        .as_deref()
        != Some(digest.as_str())
    {
        return Err("The page changed; inspect it again".into());
    }
    let image = current
        .driver
        .with_review_timeout(|driver| driver.screenshot_control(&selector))
        .map_err(|e| format!("Could not capture the control: {e}"))?;
    if control_rank::snapshot(&mut current.driver)
        .ok()
        .map(|(_, value)| value)
        .as_deref()
        != Some(digest.as_str())
    {
        return Err("The page changed during capture; inspect it again".into());
    }
    admit_capture(
        ws,
        current,
        admission,
        CapturedReview {
            rank_task: source.to_owned(),
            control_index: index,
            selector,
            digest,
            image,
            label,
            ambiguous,
            kind: CaptureKind::Control,
        },
    )
}

/// The request identity used for new visual work or an exact admission replay.
struct VisualAdmission {
    task_id: String,
    digest: Option<String>,
}

impl VisualAdmission {
    /// Derives a stable ID from the optional nonce and binds the route's actual input
    /// scope. Legacy callers keep randomly issued IDs and their existing contract.
    /// # Errors
    /// Rejects an invalid nonce or unavailable task identity.
    fn new(path: &str, body: &Value, scope: Value) -> Result<Self, RequestError> {
        let task_id = form_admission_id(
            body,
            control_vision::ADMISSION_PREFIX,
            "Invalid visual review request ID",
        )?;
        let digest = task_id
            .starts_with(control_vision::ADMISSION_PREFIX)
            .then(|| {
                waypoint_domain::Sha256Digest::of(&json!({"path":path,"scope":scope}).to_string())
                    .as_str()
                    .to_owned()
            });
        Ok(Self { task_id, digest })
    }

    /// Returns a retained original crop before taking another screenshot or
    /// publishing a second capture. New and legacy requests continue admission.
    fn replay(&self) -> Result<Option<Value>, RequestError> {
        if let Some(digest) = self.digest.as_deref() {
            Ok(control_vision::replay_admission(&self.task_id, digest)?)
        } else {
            Ok(None)
        }
    }
}

/// Identifies the capture event and whether it is advisory choice evidence.
enum CaptureKind {
    Radio,
    Choice,
    Control,
}

/// The captured image and identity established by the admission eligibility checks.
struct CapturedReview {
    rank_task: String,
    control_index: usize,
    selector: String,
    digest: String,
    image: String,
    label: String,
    ambiguous: bool,
    kind: CaptureKind,
}

/// Saves `capture` for `current` in `ws`, admits the preallocated
/// `admission` to its visual worker and returns the task ID, screenshot
/// and capture recording status. Exact duplicate admissions return before here.
///
/// # Errors
/// Reports unavailable model settings or failed admission. If worker startup
/// fails after creating the pending review, clears that pending reason.
fn admit_capture(
    ws: &Workspace,
    current: &mut ReviewSession,
    admission: VisualAdmission,
    capture: CapturedReview,
) -> Result<Value, RequestError> {
    let CapturedReview {
        rank_task,
        control_index,
        selector,
        digest,
        image,
        label,
        ambiguous,
        kind,
    } = capture;
    let (event_type, note, choice) = match kind {
        CaptureKind::Radio => (
            "custom_radio_visual_capture",
            "Advisory radio option crop; no control was clicked.",
            true,
        ),
        CaptureKind::Choice => (
            "custom_choice_visual_capture",
            "Advisory choice crop; no control was clicked.",
            true,
        ),
        CaptureKind::Control => (
            "control_visual_capture",
            "Advisory crop; no control was clicked.",
            false,
        ),
    };
    let model = model_preferences::for_native(ws)?;
    let VisualAdmission {
        task_id,
        digest: admission_digest,
    } = admission;
    let capture_saved = current.record.as_mut().is_some_and(|record| {
        record
            .screenshot_with_name(&image)
            .and_then(|name| {
                record.event(json!({
                    "type": event_type,
                    "time": now(),
                    "task_id": task_id,
                    "screenshot": format!("screenshots/{name}"),
                    "note": note
                }))
            })
            .is_ok()
    });
    let pending_revision = control_vision::begin_pending(ws, &current.job_id, &task_id, now())?;
    if let Err(error) = control_vision::start(control_vision::Request {
        id: task_id.clone(),
        admission_digest,
        session: current.id.clone(),
        rank_task,
        control_index,
        job_id: current.job_id.as_str().to_owned(),
        pending_revision,
        model,
        selector,
        digest,
        image: image.clone(),
        label,
        ambiguous,
        capture_saved,
        choice,
    }) {
        control_vision::finish_pending(ws, &current.job_id, &task_id, pending_revision)?;
        return Err(error.into());
    }
    current.created = Instant::now();
    Ok(json!({"task_id":task_id,"screenshot":image,"capture_saved":capture_saved}))
}
