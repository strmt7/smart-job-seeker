//! Page-segment, targeted visual review and completed-field focus routes.

use crate::{
    capture_field_label, current_attachment_groups, form_admission_id, form_preview, json_reply,
    model_preferences, now, random_id, request_error::RequestError, staged_attachments_unchanged,
    visual_review, ReviewSession,
};
use serde_json::{json, Value};
use std::{
    io::Write,
    time::{Duration, Instant},
};
use waypoint_applications::driver::BrowserDriver;
use waypoint_domain::{JobIdentityId, Sha256Digest};
use waypoint_workspace::Workspace;

/// Bind reviewed answers to the current controls even if a changed label
/// association has no effect on the screenshot or native input values.
fn same_form(
    preview: &form_preview::FormPreview,
    live: &waypoint_applications::driver::LiveForm,
) -> bool {
    live.schema == preview.schema && live.origin == preview.schema.origin
}

/// Inspect without changing fields. A failed read cannot establish continuity.
fn form_status(current: &mut ReviewSession) -> &'static str {
    match current
        .driver
        .with_review_timeout(|driver| driver.inspect_current())
    {
        Ok(live)
            if same_form(&current.preview, &live) && !current.driver.review_binding_changed() =>
        {
            "same"
        }
        Ok(_) => "changed",
        Err(_) => "unavailable",
    }
}

/// Keep the transcription as historical evidence. A value in a control
/// that now belongs to another question cannot verify a reviewed answer.
fn invalidate_matches(review: &mut Value) {
    if let Some(items) = review["comparisons"].as_array_mut() {
        for item in items {
            if item["dom_status"] == "matches" {
                item["dom_status"] = json!("unconfirmed");
            }
        }
    }
}

#[test]
fn visual_identity_includes_section_and_origin_even_with_the_same_caption() {
    use waypoint_applications::{
        driver::LiveForm,
        form_mapping::{FormField, FormFieldType, FormSchema, FormSection},
    };
    let mut field: FormField = serde_json::from_value(json!({
        "selector":"#city", "label":"City", "field_type":FormFieldType::Text,
        "required":true,"sensitive":false
    }))
    .unwrap();
    field.context.sections.push(FormSection {
        id: "employment-1".into(),
        label: "Employer".into(),
        inferred: false,
    });
    let schema = FormSchema {
        origin: "https://fixture.invalid".into(),
        fields: vec![field],
        multi_step: false,
        steps: 1,
    };
    let preview = form_preview::FormPreview {
        schema: schema.clone(),
        suggestions: vec![],
        manual_review: vec![],
        model_review_selectors: Default::default(),
    };
    let mut live = LiveForm {
        origin: schema.origin.clone(),
        schema,
        walls: vec![],
        independent_fields: None,
    };
    assert!(same_form(&preview, &live));
    live.schema.fields[0].context.sections[0].id = "employment-2".into();
    assert!(!same_form(&preview, &live));
    live.schema = preview.schema.clone();
    live.origin = "https://other.invalid".into();
    assert!(!same_form(&preview, &live));
}

#[test]
fn invalidating_current_values_preserves_the_original_readings() {
    let mut review = json!({"comparisons":[
        {"status":"matches_transcription","dom_status":"matches"},
        {"status":"unobserved"},
        {"status":"differs"}
    ]});
    let mut expected = review.clone();
    expected["comparisons"][0]["dom_status"] = json!("unconfirmed");
    invalidate_matches(&mut review);
    assert_eq!(review, expected);
    invalidate_matches(&mut review);
    assert_eq!(review, expected);
}

/// Routes page/targeted visual reviews and completed-field focus using `body`,
/// the current `session` and workspace `ws`. Returns `None` for unrelated paths.
/// # Errors
/// Rejects invalid captures, mismatched receipts and unavailable evidence.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let response = match path {
        "/api/form/visual-review-start" => start(ws, session, body),
        "/api/form/visual-review-status" => status(ws, session, body),
        "/api/form/visual-followup-stop" => stop_followups(ws, session.as_mut(), body),
        "/api/form/visual-focus" => focus(ws, session, body),
        _ => return None,
    };
    Some(response.map(|value| json_reply(stream, "200 OK", value)))
}

pub(crate) const STOP_REASON: &str = "Automatic close-ups stopped. Review any unchecked fields.";

/// The same immutable identity is used at admission and when stopping later checks.
fn capture_digest(
    session: &str,
    segment: u64,
    half: Option<usize>,
    target: Option<&str>,
) -> String {
    Sha256Digest::of(
        &json!({"session":session,"segment":segment,"half":half,"target_selector":target})
            .to_string(),
    )
    .as_str()
    .to_owned()
}

/// Save the user's stop against a completed field on the active job. This is
/// a scheduling decision only. Never cancel, poll or grade the current capture.
/// # Errors
/// Refuses stale sessions, unrelated fields and unavailable evidence.
fn stop_followups(
    ws: &Workspace,
    session: Option<&mut ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let current = session
        .filter(|review| {
            review.created.elapsed() <= review.ttl
                && body["session_id"] == review.id
                && body["job_id"] == review.job_id.as_str()
        })
        .ok_or("The active review changed")?;
    let task = body["task_id"]
        .as_str()
        .filter(|id| visual_review::valid_task_id(id))
        .ok_or("Missing close-up task")?;
    let selector = body["target_selector"]
        .as_str()
        .filter(|s| current.completed_selectors.iter().any(|field| field == *s))
        .ok_or("Missing completed field")?;
    let digest = capture_digest(&current.id, 0, None, Some(selector));
    visual_review::record_followup_stop(task, &digest, || {
        let timestamp = now();
        let event = current
            .record
            .as_mut()
            .ok_or_else(|| "Missing application record".to_string())
            .and_then(|record| {
                record.event(json!({"type":"visual_followup_stop_requested",
                "time":timestamp, "task_id":task}))
            });
        let reason = ws
            .mark_manual_review(&current.job_id, STOP_REASON, timestamp)
            .map_err(|error| error.to_string());
        event?;
        reason?;
        Ok(())
    })?;
    Ok(json!({"recorded":true, "task_id":task, "session_id":current.id}))
}

/// Captures the page segment or filled field identified by `body` in the
/// live `session`, records its pending review in `ws`, and returns the
/// original capture receipt after worker admission.
/// # Errors
/// Rejects expired reviews, invalid geometry or unavailable capture and worker state.
fn start(
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let id = body["session_id"].as_str().ok_or("missing session")?;
    let admission = if body.get("request_id").is_some() {
        let task_id = form_admission_id(
            body,
            visual_review::ADMISSION_PREFIX,
            "Invalid form visual request ID",
        )?;
        let segment = match body.get("segment") {
            None => 0,
            Some(value) => value
                .as_u64()
                .filter(|n| *n <= 5)
                .ok_or("Visual segment is outside the capture limit")?,
        };
        let half = capture_half(body)?;
        let target = match body.get("target_selector") {
            None | Some(Value::Null) => None,
            Some(Value::String(selector))
                if segment == 0 && half.is_none() && !selector.is_empty() =>
            {
                Some(selector.as_str())
            }
            _ => return Err("Invalid targeted visual review".into()),
        };
        let digest = capture_digest(id, segment, half, target);
        if let Some(receipt) = visual_review::replay_admission(&task_id, &digest)? {
            return Ok(receipt);
        }
        Some((task_id, digest))
    } else {
        None
    };
    let current = session
        .as_mut()
        .filter(|s| s.id == id && s.created.elapsed() <= s.ttl)
        .ok_or("Form session expired")?;
    if !current.completed_selectors.is_empty() && form_status(current) != "same" {
        ws.mark_manual_review(
            &current.job_id,
            "Form could not be verified before visual review",
            now(),
        )
        .map_err(|error| error.to_string())?;
        return Err(
            "The reviewed form could not be verified. Inspect it again before checking answers."
                .into(),
        );
    }
    let model = model_preferences::for_native(ws)?;
    let segment = body["segment"].as_u64().unwrap_or(0);
    if segment > 5 {
        return Err("Visual segment is outside the capture limit".into());
    }
    let half = capture_half(body)?;
    let target_field = match body.get("target_selector") {
        None | Some(Value::Null) => None,
        Some(Value::String(selector)) if segment == 0 && half.is_none() => {
            if !current.completed_selectors.contains(selector) {
                return Err("Select a field filled in this session".into());
            }
            let field = current
                .preview
                .schema
                .fields
                .iter()
                .find(|field| &field.selector == selector)
                .ok_or("Field is no longer present")?;
            Some(field)
        }
        _ => return Err("Invalid targeted visual review".into()),
    };
    let (width, height) = current
        .driver
        .page_dimensions()
        .map_err(|e| e.to_string())?;
    let (x, clip_width, y, clip_height, total, page_coverage_complete) =
        visual_review::segment_half_geometry(width, height, segment as usize, half)?;
    let coverage_complete = target_field.is_none()
        && page_coverage_complete
        && !current.preview.manual_review.iter().any(|reason| {
            reason == waypoint_browser::UNINSPECTED_FRAME_REVIEW
                || reason == waypoint_browser::SHADOW_FORM_REVIEW
        });
    let url = current.driver.current_url().map_err(|e| e.to_string())?;
    let signature = visual_review::page_signature(&url, width, height);
    let task_id = match admission.as_ref() {
        Some((id, _)) => id.clone(),
        None => random_id()?,
    };
    let target_selectors = target_field.map(|field| std::slice::from_ref(&field.selector));
    let (expected, comparisons_truncated) = visual_review::expected_from_preview(
        &current.preview,
        target_selectors.unwrap_or(&current.completed_selectors),
    );
    let (screenshot, target) = if let Some(field) = target_field {
        let (image, detail) = current.driver.with_review_timeout(|driver| {
            visual_review::capture_target(driver, field, &expected)
        })?;
        (image, Some(detail))
    } else {
        (
            current
                .driver
                .screenshot_tile(x, y, clip_width, clip_height)
                .map_err(|e| e.to_string())?,
            None,
        )
    };
    let omitted_labels = expected.omitted_labels.clone();
    let result_path = current
        .record
        .as_ref()
        .and_then(|record| record.visual_result_path(&task_id).ok());
    let pending_revision = if let Some(record) = &current.record {
        ws.begin_visual_attempt(
            &current.job_id,
            &visual_review::pending_reason(&task_id),
            record.visual_attempt_id(&current.job_id)?,
            now(),
        )?
    } else {
        visual_review::begin_pending_review(ws, &current.job_id, &task_id, now())?
    };
    if let Err(error) = visual_review::start(
        task_id.clone(),
        current.id.clone(),
        (
            signature.as_str().to_owned(),
            segment as usize,
            half,
            current.job_id.as_str().to_owned(),
            pending_revision,
        ),
        model,
        screenshot.clone(),
        (expected, target.clone()),
        result_path,
    ) {
        visual_review::finish_pending_review(ws, &current.job_id, &task_id, pending_revision)?;
        return Err(error.into());
    }
    let field_label = target
        .as_ref()
        .and_then(|field| capture_field_label(&current.preview.schema, &field.selector));
    let record_saved = current.record.as_mut().is_some_and(|record| {
        record.screenshot_with_name(&screenshot).and_then(|name| {
            record.event(json!({"type":"visual_capture","presence_assisted":target.as_ref().is_some_and(|field|field.verified_text_present),"time":now(),"task_id":task_id,"target_selector":target.as_ref().map(|field| &field.selector),"field_label":field_label,"segment":segment,"half":half,"clip":if target.is_none() { json!({"x":x,"y":y,"width":clip_width,"height":clip_height}) } else { Value::Null },"segments":if target.is_some() { 1 } else { total },"coverage_complete":coverage_complete,"comparisons_truncated":comparisons_truncated,"omitted_labels":omitted_labels,"page_signature":signature.as_str(),"screenshot":format!("screenshots/{name}"),"result_file":format!("visual-result-{task_id}.json")}))
        }).is_ok()
    });
    let response = json!({"task_id":task_id,"screenshot":screenshot,"target_selector":target.as_ref().map(|field| &field.selector),"segment":segment,"half":half,"segments":if target.is_some() { 1 } else { total },"coverage_complete":coverage_complete,"comparisons_truncated":comparisons_truncated,"omitted_labels":omitted_labels,"page_signature":signature.as_str(),"record_saved":record_saved});
    if let Some((_, digest)) = admission {
        visual_review::remember_admission(&task_id, digest, response.clone())?;
    }
    Ok(response)
}

/// Decodes the optional half-segment from `body`.
/// # Errors
/// Rejects values other than null, zero or one.
fn capture_half(body: &Value) -> Result<Option<usize>, RequestError> {
    match body.get("half") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(value)) if value.as_u64().is_some_and(|n| n <= 1) => {
            Ok(value.as_u64().map(|n| n as usize))
        }
        _ => Err("Invalid visual segment subdivision".into()),
    }
}

/// Collects the visual task in `body` for its original review and capture.
/// Returns its status after rechecking the current page and recording freshness
/// and live field verification in `ws` and `session`.
/// # Errors
/// Rejects stale or mismatched captures and reports failures to record review evidence.
fn status(
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    let scope = if ["session_id", "segment", "half", "target_selector"]
        .iter()
        .any(|key| body.get(*key).is_some())
    {
        let session = body["session_id"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or("Visual review status requires its original review")?;
        let segment = body["segment"]
            .as_u64()
            .filter(|n| *n <= 5)
            .ok_or("Invalid visual segment")? as usize;
        let half = capture_half(body)?;
        let target_selector = match body.get("target_selector") {
            None => None,
            Some(Value::Null) => Some(None),
            Some(Value::String(selector))
                if segment == 0 && half.is_none() && !selector.is_empty() =>
            {
                Some(Some(selector.as_str()))
            }
            _ => return Err("Invalid targeted visual review".into()),
        };
        Some(visual_review::Scope {
            session,
            segment,
            half,
            target_selector,
        })
    } else {
        None
    };
    if id.starts_with(visual_review::ADMISSION_PREFIX)
        && scope
            .as_ref()
            .is_none_or(|scope| scope.target_selector.is_none())
    {
        return Err("Visual review status requires its original capture scope".into());
    }
    let mut result = visual_review::poll_in_workspace(ws, id, scope)?;
    if result["status"] == "failed" {
        let job = JobIdentityId::new(
            result["job_id"]
                .as_str()
                .ok_or("Visual review has no job")?,
        )
        .map_err(|e| e.to_string())?;
        if let Some(current) = session.as_mut().filter(|s| {
            Some(s.id.as_str()) == result["session_id"].as_str()
                && s.created.elapsed() <= s.ttl
                && s.job_id == job
        }) {
            let reason = visual_review::VISUAL_FAILURE_REASON;
            if !current
                .preview
                .manual_review
                .iter()
                .any(|item| item == reason)
            {
                current.preview.manual_review.push(reason.into());
            }
        }
    }
    if matches!(result["status"].as_str(), Some("running" | "complete")) {
        let current = session
            .as_mut()
            .filter(|s| {
                Some(s.id.as_str()) == result["session_id"].as_str() && s.created.elapsed() <= s.ttl
            })
            .ok_or("The form session expired; this visual observation is no longer current")?;
        if result["status"] == "complete" {
            let (url, (width, height)) = current
                .driver
                .with_review_timeout(|driver| {
                    Ok::<_, waypoint_applications::driver::DriverError>((
                        driver.current_url()?,
                        driver.page_dimensions()?,
                    ))
                })
                .map_err(|e| e.to_string())?;
            if result["page_signature"].as_str()
                != Some(visual_review::page_signature(&url, width, height).as_str())
            {
                ws.mark_manual_review(&current.job_id, "Form changed during visual review", now())
                    .map_err(|e| {
                        format!(
                            "The page changed, and its manual-review flag could not be saved: {e}"
                        )
                    })?;
                let saved = current.record.as_mut().is_some_and(|record| record.event(json!({"type":"visual_page_changed","time":now(),"task_id":id,"note":"The page URL or dimensions changed after the reviewed capture; inspect the live page."})).is_ok());
                let record_note = if saved {
                    ""
                } else {
                    " The stale-review event could not be saved to the application record."
                };
                return Err(format!("The page URL or dimensions changed; this visual observation is no longer current.{record_note}").into());
            }
            if result["visual_review"]["observation_limit_reached"] == true {
                let reason = "Visual segment reached the observation limit; inspect remaining fields manually";
                ws.mark_manual_review(&current.job_id, reason, now())
                    .map_err(|e| format!("Visual coverage may be incomplete, but its manual-review flag could not be saved: {e}"))?;
                if !current
                    .preview
                    .manual_review
                    .iter()
                    .any(|item| item == reason)
                {
                    current.preview.manual_review.push(reason.into());
                }
            }
            let capture_target = result["target_selector"].as_str().map(str::to_owned);
            let capture_segment = result["segment"].as_u64();
            let capture_half = result["half"]
                .as_u64()
                .and_then(|h| usize::try_from(h).ok());
            let capture = |driver: &mut waypoint_browser::CdpDriver| {
                if let Some(selector) = capture_target.as_deref() {
                    let field = current
                        .preview
                        .schema
                        .fields
                        .iter()
                        .find(|field| field.selector == selector)?;
                    driver.screenshot_review_field(field).ok()
                } else {
                    let segment = capture_segment?;
                    let (x, clip_width, y, clip_height, _, _) =
                        visual_review::segment_half_geometry(
                            width,
                            height,
                            segment as usize,
                            capture_half,
                        )
                        .ok()?;
                    driver.screenshot_tile(x, y, clip_width, clip_height).ok()
                }
            };
            let fresh_screenshot = current.driver.with_review_timeout(capture);
            let (mut verified, mut unconfirmed) = current.driver.with_review_timeout(|driver| {
                visual_review::crosscheck_live_values(
                    driver,
                    &current.preview,
                    &current.completed_selectors,
                    &mut result["visual_review"],
                )
            });
            let final_screenshot = if verified + unconfirmed == 0 {
                fresh_screenshot.clone()
            } else {
                current.driver.with_review_timeout(capture)
            };
            let mut freshness = visual_review::interval_freshness(
                result["screenshot_hash"].as_str(),
                fresh_screenshot.as_deref(),
                final_screenshot.as_deref(),
            );
            let mut final_signature_status = "not_rechecked";
            // Unobserved fields may schedule a close-up. Recheck the page
            // identity even when no native value was eligible to compare.
            if freshness != "changed" {
                let final_signature = current.driver.with_review_timeout(|driver| {
                    driver.current_url().ok().and_then(|url| {
                        driver.page_dimensions().ok().map(|(width, height)| {
                            visual_review::page_signature(&url, width, height)
                        })
                    })
                });
                final_signature_status = match final_signature {
                    Some(signature)
                        if Some(signature.as_str()) == result["page_signature"].as_str() =>
                    {
                        "same"
                    }
                    Some(_) => "changed",
                    None => "unavailable",
                };
                if final_signature_status == "changed" {
                    freshness = "changed";
                }
                if final_signature_status == "unavailable" {
                    freshness = "unavailable";
                }
            }
            let identity = form_status(current);
            if identity != "same" {
                invalidate_matches(&mut result["visual_review"]);
                unconfirmed += verified;
                verified = 0;
                if freshness != "changed" {
                    freshness = identity;
                }
            }
            result["form_identity_status"] = json!(identity);
            // After a section swap the original crop may no longer be valid.
            // Retain a separate viewport image without grading it as that crop.
            let fallback = if identity == "changed"
                && fresh_screenshot.is_none()
                && final_screenshot.is_none()
            {
                current
                    .driver
                    .with_review_timeout(|driver| driver.screenshot_base64().ok())
            } else {
                None
            };
            let changed_image = if visual_review::image_freshness(
                result["screenshot_hash"].as_str(),
                final_screenshot.as_deref(),
            ) == "changed"
            {
                final_screenshot.as_deref()
            } else {
                fresh_screenshot.as_deref().or(fallback.as_deref())
            };
            result["visual_freshness"] = json!(freshness);
            result["final_signature_status"] = json!(final_signature_status);
            if visual_review::flag_transcription_mismatch(
                ws,
                &current.job_id,
                &result["visual_review"],
                now(),
            )? {
                let reason = visual_review::TRANSCRIPTION_MISMATCH_REASON;
                if !current
                    .preview
                    .manual_review
                    .iter()
                    .any(|item| item == reason)
                {
                    current.preview.manual_review.push(reason.into());
                }
            }
            let target_unobserved = visual_review::flag_unobserved_target(
                ws,
                &current.job_id,
                capture_target.is_some(),
                &result["visual_review"],
                now(),
            )?;
            result["target_unobserved"] = json!(target_unobserved);
            if target_unobserved {
                let reason = visual_review::TARGET_UNOBSERVED_REASON;
                if !current
                    .preview
                    .manual_review
                    .iter()
                    .any(|item| item == reason)
                {
                    current.preview.manual_review.push(reason.into());
                }
            }
            if unconfirmed > 0 {
                let reason =
                    "A visually transcribed field could not be verified against its live value";
                ws.mark_manual_review(&current.job_id, reason, now())
                    .map_err(|e| format!("Live field verification needs review, but its flag could not be saved: {e}"))?;
                if !current
                    .preview
                    .manual_review
                    .iter()
                    .any(|item| item == reason)
                {
                    current.preview.manual_review.push(reason.into());
                }
            }
            if freshness != "same" {
                let reason = if freshness == "changed" {
                    "Form changed during visual review"
                } else {
                    "Form could not be recaptured after visual review"
                };
                ws.mark_manual_review(&current.job_id, reason, now())
                    .map_err(|e| format!("The visual check needs manual review, but its flag could not be saved: {e}"))?;
                if !current
                    .preview
                    .manual_review
                    .iter()
                    .any(|item| item == reason)
                {
                    current.preview.manual_review.push(reason.into());
                }
            }
            let image_key = visual_review::freshness_record_key(
                id,
                freshness,
                if freshness == "changed" {
                    changed_image
                } else {
                    final_screenshot.as_deref()
                },
            );
            let freshness_key = Sha256Digest::of(&json!({"image_key":image_key,"final_signature_status":final_signature_status,"form_identity_status":identity,"comparisons":result["visual_review"]["comparisons"]}).to_string()).as_str().to_owned();
            if current.last_visual_freshness_key.as_deref() != Some(freshness_key.as_str()) {
                let saved = current.record.as_mut().is_some_and(|record| {
                    let captured = if freshness == "changed" {
                        changed_image.and_then(|image| record.screenshot_with_name(image).ok())
                    } else { None };
                    if freshness == "changed" && captured.is_none() { return false; }
                    record.event(json!({
                        "type":"visual_freshness_checked","time":now(),"task_id":id,
                        "status":freshness,"form_identity_status":identity,
                        "final_signature_status":final_signature_status,
                        "viewport_fallback":fallback.is_some(),
                        "screenshot":captured.map(|name| format!("screenshots/{name}")),
                        "live_values_verified":verified,"live_values_unconfirmed":unconfirmed,
                        "comparisons":result["visual_review"]["comparisons"],
                        "note":"Image and live-value checks do not prove correctness; values can change."
                    })).is_ok()
                });
                if saved {
                    current.last_visual_freshness_key = Some(freshness_key);
                }
                result["freshness_record_saved"] = json!(saved);
                result["freshness_record_status"] = json!(if saved { "saved" } else { "failed" });
            } else {
                // The same task, status and image were already recorded.
                result["freshness_record_saved"] = json!(false);
                result["freshness_record_status"] = json!("already_saved");
            }
            if let Some(revision) = result["pending_revision"].as_i64() {
                visual_review::finish_pending_review(ws, &current.job_id, id, revision)?;
            }
        }
        current.created = Instant::now();
    }
    result["task_id"] = json!(id);
    Ok(result)
}

/// Reject changes to the reviewed controls or manual walls on either side of scrolling.
fn require_focus_binding(current: &mut ReviewSession) -> Result<(), RequestError> {
    let fresh = current
        .driver
        .with_review_timeout(|driver| driver.inspect_current())
        .map_err(|e| e.to_string())?;
    if current.driver.review_binding_changed()
        || !same_form(&current.preview, &fresh)
        || !form_preview::same_reviewable_walls(&current.preview, &fresh.walls)
    {
        return Err("Form changed or requires manual attention; inspect again".into());
    }
    Ok(())
}

/// Brings the requested completed field in `body` into view in its exact live
/// `session`, returns its current screenshot and retained value/file checks,
/// and records incomplete observations in `ws` without changing field values.
/// # Errors
/// Rejects mismatched/expired review, uncompleted fields or changed controls,
/// and reports failed focus, capture or required review recording.
fn focus(
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let id = body["session_id"].as_str().ok_or("missing session")?;
    let selector = body["selector"]
        .as_str()
        .filter(|value| !value.is_empty() && value.len() <= 8192)
        .ok_or("Invalid field selector")?;
    let current = session
        .as_mut()
        .filter(|s| s.id == id && s.created.elapsed() <= s.ttl)
        .ok_or("Form session expired")?;
    if !current
        .completed_selectors
        .iter()
        .any(|item| item == selector)
    {
        return Err("Only fields filled in this review session can be brought into view".into());
    }
    require_focus_binding(current)?;
    current
        .driver
        .scroll_field_into_view(selector)
        .map_err(|e| e.to_string())?;
    let before = match current
        .driver
        .with_review_timeout(|driver| settled_focus_image(|| driver.screenshot_base64()))
    {
        Ok(image) => image,
        Err(error) => {
            ws.mark_manual_review(
                &current.job_id,
                "Visual focus screenshot unavailable",
                now(),
            )
            .map_err(|e| {
                format!("Screenshot failed and the review flag could not be saved: {e}")
            })?;
            return Err(format!(
                "Could not capture the focused form; inspect it manually: {error}"
            )
            .into());
        }
    };
    // Scrolling can replace a control without changing its appearance.
    require_focus_binding(current)?;
    let check = current.driver.with_review_timeout(|driver| {
        form_preview::verify_completed_fields(
            driver,
            &current.preview,
            &current.completed_selectors,
            selector,
        )
    });
    let relevant = current_attachment_groups(&current.attachments, &current.id);
    let total_attachments: usize = relevant.iter().map(|(_, paths)| paths.len()).sum();
    let (mut checked_attachments, mut failed_attachments) = (0usize, 0usize);
    let started = Instant::now();
    for (selector, paths) in relevant.iter().take(8) {
        if started.elapsed() >= Duration::from_secs(4) {
            break;
        }
        checked_attachments += paths.len();
        if !staged_attachments_unchanged(&current.attachments, &current.id, selector)
            || current
                .driver
                .with_review_timeout(|driver| driver.verify_local_files(selector, paths))
                .is_err()
        {
            failed_attachments += paths.len();
        }
    }
    let unverified_attachments = total_attachments.saturating_sub(checked_attachments);
    let screenshot = match current
        .driver
        .with_review_timeout(|driver| driver.screenshot_base64())
    {
        Ok(image) => image,
        Err(error) => {
            ws.mark_manual_review(
                &current.job_id,
                "Visual focus screenshot unavailable",
                now(),
            )
            .map_err(|e| {
                format!("Screenshot failed and the review flag could not be saved: {e}")
            })?;
            return Err(format!(
                "Could not recapture the focused form; inspect it manually: {error}"
            )
            .into());
        }
    };
    let before_hash = Sha256Digest::of(&before);
    let freshness = visual_review::image_freshness(Some(before_hash.as_str()), Some(&screenshot));
    if !check.failed_labels.is_empty()
        || check.unverified > 0
        || failed_attachments > 0
        || unverified_attachments > 0
        || freshness != "same"
    {
        let reason =
            "Filled fields, attachments or the visible form changed, or could not all be verified after visual navigation";
        ws.mark_manual_review(&current.job_id, reason, now())
            .map_err(|e| {
                format!(
                    "Field verification was incomplete and the review flag could not be saved: {e}"
                )
            })?;
        if !current
            .preview
            .manual_review
            .iter()
            .any(|item| item == reason)
        {
            current.preview.manual_review.push(reason.into());
        }
    }
    let field_label = capture_field_label(&current.preview.schema, selector);
    let saved = current.record.as_mut().is_some_and(|record| {
        let original = if freshness != "same" { record.screenshot_with_name(&before).map(Some) } else { Ok(None) };
        original.and_then(|original| record.screenshot_with_name(&screenshot).and_then(|name| record.event(json!({"type":"visual_focus_capture","time":now(),"selector":selector,"field_label":field_label,"value_retained":check.selected_retained && freshness == "same","visual_freshness":freshness,"before_screenshot":original.map(|name| format!("screenshots/{name}")),"verified_count":check.verified,"unverified_count":check.unverified,"failed_fields":check.failed_labels,"failed_details":check.failed_details,"failed_attachments":failed_attachments,"unverified_attachments":unverified_attachments,"screenshot":format!("screenshots/{name}")})))).is_ok()
    });
    Ok(
        json!({"screenshot":screenshot,"record_saved":saved,"value_retained":check.selected_retained && freshness == "same","visual_freshness":freshness,"verified_count":check.verified,"unverified_count":check.unverified,"failed_fields":check.failed_labels,"failed_details":check.failed_details,"failed_attachments":failed_attachments,"unverified_attachments":unverified_attachments}),
    )
}

/// Establish a baseline after scrolling, before verifying any answers.
/// Permit one transient paint. The subsequent post-check must still match exactly.
fn settled_focus_image<E: std::fmt::Display>(
    mut capture: impl FnMut() -> Result<String, E>,
) -> Result<String, String> {
    let mut previous = capture().map_err(|e| e.to_string())?;
    for _ in 0..2 {
        let next = capture().map_err(|e| e.to_string())?;
        if next == previous {
            return Ok(next);
        }
        previous = next;
    }
    Err("The visible form did not settle after scrolling".into())
}

#[test]
fn focus_requires_two_consecutive_identical_paints_before_verification() {
    for (frames, expected) in [
        (vec!["a", "a"], Some("a")),
        (vec!["a", "b", "b"], Some("b")),
        (vec!["a", "b", "a", "a"], None),
        (vec!["a", "b", "c"], None),
        (vec!["a"], None),
    ] {
        let mut frames = frames.into_iter();
        let result = settled_focus_image(|| frames.next().map(String::from).ok_or("lost capture"));
        assert_eq!(result.ok().as_deref(), expected);
    }
}
