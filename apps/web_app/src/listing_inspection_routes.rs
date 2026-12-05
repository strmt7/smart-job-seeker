//! HTTP ownership for listing inspection and reviewed description replacement.

use crate::{
    application_check, candidate_selection, candidate_task, custom_choice_action, email_worker,
    form_admission_id, form_capture_task, form_links, form_task, job_capture, json_reply,
    manual_job, model_preferences, now, request_error::RequestError,
};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_domain::JobIdentityId;
use waypoint_workspace::Workspace;

/// Handles listing inspection POST requests and writes their JSON response.
///
/// The workspace owns saved listings and retained captures. The request body
/// supplies the URL, exact task ID or reviewed replacement choice according
/// to the route. An active form session prevents inspection and replacement.
/// Returns `None` when the request belongs to another route family.
///
/// # Errors
/// Returns a request error for invalid inputs, unavailable tasks and failed
/// reads or writes. The caller owns error response formatting.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &mut Workspace,
    path: &str,
    body: &Value,
    session_active: bool,
) -> Option<Result<(), RequestError>> {
    let result = match path {
        "/api/listing-inspect/start" => start(ws, body, session_active),
        "/api/listing-inspect/pending" => pending(),
        "/api/listing-inspect/status" => status(ws, body),
        "/api/listing-inspect/discard" => discard(body),
        "/api/listing-inspect/apply-description" => apply_description(ws, body, session_active),
        _ => return None,
    };
    Some(result.map(|value| json_reply(stream, "200 OK", value)))
}

/// Normalizes the caller and optional saved job carried by the receipt.
fn purpose(
    body: &Value,
    required: bool,
) -> Result<(candidate_task::Purpose, Option<&str>), RequestError> {
    let purpose = match body.get("purpose") {
        Some(Value::String(value)) => candidate_task::Purpose::parse(value)?,
        None if !required => candidate_task::Purpose::Standalone,
        _ => return Err("Listing inspection requires its original caller".into()),
    };
    let job = match body.get("saved_job_id") {
        Some(Value::Null) => None,
        Some(Value::String(value)) => {
            JobIdentityId::new(value).map_err(|e| e.to_string())?;
            Some(value.as_str())
        }
        None if !required => None,
        _ => return Err("Listing inspection requires its original saved job scope".into()),
    };
    if (purpose == candidate_task::Purpose::Reinspection) != job.is_some() {
        return Err("Invalid listing inspection saved job scope".into());
    }
    Ok((purpose, job))
}

/// Starts or replays inspection for the normalized URL and original context.
/// # Errors
/// Rejects an altered admission, busy browser or invalid saved reinspection.
fn start(ws: &Workspace, body: &Value, session_active: bool) -> Result<Value, RequestError> {
    let stable = body.get("request_id").is_some();
    let raw = body["url"].as_str().ok_or("missing listing URL")?;
    let parsed = url::Url::parse(raw).map_err(|_| "Invalid listing URL")?;
    if parsed.scheme() != "https"
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || !waypoint_connectors::is_public_host_url(parsed.as_str())
    {
        return Err("Listing URL must be public HTTPS".into());
    }
    let (purpose, saved_job) = purpose(body, stable)?;
    let admission = candidate_task::Admission {
        purpose,
        saved_job: saved_job.map(str::to_owned),
        search_context: candidate_selection::search_context(&body["search_context"])?,
    };
    let id = form_admission_id(
        body,
        candidate_task::ADMISSION_PREFIX,
        "Invalid listing inspection request ID",
    )?;
    if stable {
        if let Some(receipt) = candidate_task::replay_admission(&id, parsed.as_str(), &admission)? {
            return Ok(receipt);
        }
    }
    if session_active
        || form_task::busy()
        || application_check::busy()
        || candidate_task::busy()
        || form_links::busy()
        || custom_choice_action::busy()
        || form_capture_task::busy()
        || job_capture::busy()
    {
        return Err("Finish the current browser session before inspecting a listing".into());
    }
    if let Some(job) = saved_job {
        let job = JobIdentityId::new(job).map_err(|e| e.to_string())?;
        let current = ws.job(&job)?.ok_or("Listing no longer exists")?;
        let current_url = current
            .canonical_url
            .as_deref()
            .and_then(|value| url::Url::parse(value).ok());
        if current_url.as_ref() != Some(&parsed) {
            return Err("Saved listing URL changed; inspect its current URL".into());
        }
    }
    let host = parsed.host_str().ok_or("Listing URL has no host")?;
    let source = manual_job::source(host);
    waypoint_workspace::default_registry()
        .check_public_route(source, waypoint_policy::Operation::Read)
        .map_err(|e| e.to_string())?;
    let model = model_preferences::ModelSelection::configured(ws);
    candidate_task::start(id.clone(), parsed.to_string(), admission, model)?;
    Ok(json!({"task_id":id}))
}

/// Returns the owned inspection task ID and URL, or a null task ID.
///
/// # Errors
/// Returns an error if the task owner cannot report its current state.
fn pending() -> Result<Value, RequestError> {
    Ok(candidate_task::pending_receipt()?)
}

/// Validates the original URL and caller of a stable status or discard.
fn scoped_receipt(body: &Value, id: &str) -> Result<Value, RequestError> {
    let stable = id.starts_with(candidate_task::ADMISSION_PREFIX);
    if !stable
        && ["requested_url", "purpose", "saved_job_id"]
            .iter()
            .all(|key| body.get(*key).is_none())
    {
        return Ok(candidate_task::scoped_receipt(id, None)?);
    }
    let raw = body["requested_url"]
        .as_str()
        .ok_or("Listing inspection status requires its original URL")?;
    let url = url::Url::parse(raw).map_err(|_| "Invalid listing URL")?;
    let (purpose, saved_job) = purpose(body, true)?;
    Ok(candidate_task::scoped_receipt(
        id,
        Some(&candidate_task::Scope {
            url: url.as_str(),
            purpose,
            saved_job,
        }),
    )?)
}

/// Discards the finished inspection named by `body.task_id` and acknowledges it.
///
/// # Errors
/// A missing, unknown or active task cannot be discarded.
fn discard(body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    scoped_receipt(body, id)?;
    candidate_task::discard(id)?;
    Ok(json!({"discarded":true}))
}

/// Applies the reviewed replacement for `body.task_id` to its exact saved listing.
/// The stored listing and its prior description must still match the receipt.
///
/// # Errors
/// Rejects busy, stale, incomplete or unreviewed replacements and write failures.
fn apply_description(
    ws: &Workspace,
    body: &Value,
    session_active: bool,
) -> Result<Value, RequestError> {
    if session_active
        || form_task::busy()
        || application_check::busy()
        || candidate_task::busy()
        || form_links::busy()
        || custom_choice_action::busy()
        || form_capture_task::busy()
        || job_capture::busy()
        || email_worker::busy()
    {
        return Err(
            "Finish the active application or inspection before updating this listing".into(),
        );
    }
    if body["reviewed"] != true {
        return Err("Review both descriptions before applying this update".into());
    }
    let task_id = body["task_id"].as_str().ok_or("missing task id")?;
    let result = candidate_task::completed(task_id)?
        .ok_or("Inspection is no longer available; inspect the listing again")?;
    if result["status"] != "complete"
        || result["saved"]["existing"] != true
        || result["previous_description"]["truncated"] != false
    {
        return Err("This inspection cannot be applied; review the listing again".into());
    }
    let id = JobIdentityId::new(result["saved"]["id"].as_str().ok_or("missing saved id")?)
        .map_err(|e| e.to_string())?;
    let job = ws
        .job(&id)
        .map_err(|e| e.to_string())?
        .ok_or("Listing no longer exists")?;
    let job_digest =
        waypoint_domain::sha256_hex(&serde_json::to_vec(&job).map_err(|e| e.to_string())?);
    if result["previous_description"]["job_digest"].as_str() != Some(job_digest.as_str()) {
        return Err("The saved listing changed since inspection; inspect it again".into());
    }
    let current = ws.job_description(&id).map_err(|e| e.to_string())?;
    let description_digest =
        waypoint_domain::sha256_hex(&serde_json::to_vec(&current).map_err(|e| e.to_string())?);
    if result["previous_description"]["digest"].as_str() != Some(description_digest.as_str()) {
        return Err("The saved description changed since inspection; inspect it again".into());
    }
    let replacement = match body["source"].as_str().unwrap_or("extracted") {
        "extracted" => result["job"]["description"].as_str(),
        "observed_section" if result["job"]["observed_section"]["truncated"] == false => {
            result["job"]["observed_section"]["text"].as_str()
        }
        _ => return Err("The selected source text is unavailable or incomplete".into()),
    }
    .map(str::trim)
    .filter(|s| {
        !s.is_empty()
            && s.len() <= 30_000
            && !s
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    })
    .ok_or("No usable inspected description is available")?;
    match ws
        .replace_reviewed_description(&id, current.as_deref(), replacement, &now().to_string())
        .map_err(|e| e.to_string())?
    {
        waypoint_store::ReviewedDescriptionResult::Updated => Ok(json!({"updated":true})),
        waypoint_store::ReviewedDescriptionResult::Unchanged => {
            Err("Description has not changed".into())
        }
        waypoint_store::ReviewedDescriptionResult::Stale => {
            Err("The saved description changed since inspection; inspect it again".into())
        }
        waypoint_store::ReviewedDescriptionResult::NotFound => {
            Err("Listing no longer exists".into())
        }
        waypoint_store::ReviewedDescriptionResult::ApplicationInProgressOrComplete => {
            Err("Descriptions cannot be replaced after application submission begins".into())
        }
    }
}

/// Returns the status of `body.task_id` and replays any recorded terminal result.
/// An accepted result may save the listing, its capture and manual review notes.
///
/// # Errors
/// Returns an error for an unavailable task or a failed receipt or workspace write.
fn status(ws: &mut Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    let receipt = scoped_receipt(body, id)?;
    let mut result = collect(ws, id, &receipt)?;
    if id.starts_with(candidate_task::ADMISSION_PREFIX) {
        result
            .as_object_mut()
            .expect("result object")
            .extend(receipt.as_object().expect("receipt object").clone());
    }
    Ok(result)
}

/// Collects the already-scoped task and preserves the original save behavior.
fn collect(ws: &mut Workspace, id: &str, receipt: &Value) -> Result<Value, RequestError> {
    if let Some(result) = candidate_task::completed(id)? {
        return Ok(result);
    }
    match candidate_task::poll(id)? {
        None => Ok(json!({"status":"running"})),
        Some(Err(error)) => {
            let result = json!({"status":"failed","error":error});
            candidate_task::complete(id, result.clone())?;
            Ok(result)
        }
        Some(Ok(inspected)) => {
            if let Some(saved_job) = receipt["saved_job_id"].as_str() {
                let target = JobIdentityId::new(saved_job).map_err(|e| e.to_string())?;
                let current = ws.job(&target)?;
                let matches = current
                    .as_ref()
                    .and_then(|job| job.canonical_url.as_deref())
                    .and_then(|url| url::Url::parse(url).ok())
                    .is_some_and(|url| Some(url.as_str()) == receipt["requested_url"].as_str());
                if !matches {
                    let result = json!({"status":"failed","error":"Saved listing URL changed; inspect its current URL"});
                    candidate_task::complete(id, result.clone())?;
                    return Ok(result);
                }
            }
            let job = &inspected.job;
            let uncertain = job["extraction"] == "local_model" && job["page_kind"] == "uncertain";
            let redirected = job["same_site_redirect"] == true;
            if job["possible_non_job"] == true || uncertain || redirected {
                // This classification is fallible. Keep the original
                // search result available for manual entry, but do not
                // turn an unconfirmed page into a saved vacancy.
                let destination = redirected
                    .then(|| {
                        candidate_task::redirect_review_destination(&inspected.capture.metadata)
                    })
                    .flatten();
                let response = json!({"status":"complete","job":job,"saved":null,"review_only":true,"review_reason":if redirected {"redirect"} else if uncertain {"uncertain"} else {"not_vacancy"},"review_destination":destination});
                candidate_task::complete(id, response.clone())?;
                return Ok(response);
            }
            let result = manual_job::add_inspected(
                ws,
                job,
                now(),
                inspected.capture.metadata["captured_at"].as_i64(),
            )?;
            let job_id = JobIdentityId::new(result["id"].as_str().ok_or("missing saved id")?)
                .map_err(|e| e.to_string())?;
            let previous_description = if result["existing"] == true {
                let existing = ws.job_description(&job_id).map_err(|e| e.to_string())?;
                let stored_job = ws
                    .job(&job_id)
                    .map_err(|e| e.to_string())?
                    .ok_or("Listing no longer exists")?;
                let digest = waypoint_domain::sha256_hex(
                    &serde_json::to_vec(&existing).map_err(|e| e.to_string())?,
                );
                let job_digest = waypoint_domain::sha256_hex(
                    &serde_json::to_vec(&stored_job).map_err(|e| e.to_string())?,
                );
                let text = existing.as_deref().unwrap_or_default();
                let end = text.floor_char_boundary(text.len().min(30_000));
                Some(
                    json!({"text":&text[..end],"truncated":end < text.len(),"digest":digest,"job_digest":job_digest}),
                )
            } else {
                None
            };
            let capture = if inspected.capture.segments.is_empty() {
                let has_source = inspected.capture.metadata["structured_source_status"]
                    == "captured"
                    || matches!(
                        inspected.capture.metadata["page_text_status"].as_str(),
                        Some("captured" | "truncated")
                    );
                if !has_source {
                    json!({"saved":false,"complete":false,"source_saved":false,"reason":"Listing screenshot and source were unavailable","detail":candidate_task::capture_incomplete_reason(&inspected.capture.metadata)})
                } else {
                    let metadata = serde_json::to_vec(&inspected.capture.metadata)
                        .map_err(|e| e.to_string())?;
                    match ws.save_job_source_only(&job_id, &metadata) {
                        Ok(saved) => {
                            json!({"saved":false,"complete":false,"source_saved":saved,"structured_source":if saved { inspected.capture.metadata["structured_source_status"].clone() } else { Value::Null },"reason":"Listing screenshot unavailable; source metadata retained when possible","detail":candidate_task::capture_incomplete_reason(&inspected.capture.metadata)})
                        }
                        Err(_) => {
                            json!({"saved":false,"complete":false,"source_saved":false,"reason":"Listing screenshot unavailable and source could not be saved securely"})
                        }
                    }
                }
            } else {
                let metadata =
                    serde_json::to_vec(&inspected.capture.metadata).map_err(|e| e.to_string())?;
                match ws.save_job_capture(&job_id, &metadata, &inspected.capture.segments) {
                    Ok(true) => {
                        json!({"saved":true,"complete":inspected.capture.metadata["full_dimensions_captured"],"structured_source":inspected.capture.metadata["structured_source_status"],"detail":candidate_task::capture_incomplete_reason(&inspected.capture.metadata)})
                    }
                    Ok(false) => {
                        let existing = ws
                            .job_capture_metadata(&job_id)
                            .ok()
                            .flatten()
                            .and_then(|metadata| serde_json::from_slice::<Value>(&metadata).ok())
                            .unwrap_or(Value::Null);
                        let new_capture_complete =
                            inspected.capture.metadata["full_dimensions_captured"] == true;
                        let followup_saved = if new_capture_complete
                            && existing["full_dimensions_captured"] == false
                        {
                            ws.save_job_capture_followup(
                                &job_id,
                                &metadata,
                                &inspected.capture.segments,
                            )
                            .unwrap_or(false)
                        } else {
                            false
                        };
                        json!({"saved":true,"preserved_existing":true,"new_capture_complete":new_capture_complete,"followup_saved":followup_saved,"complete":existing["full_dimensions_captured"].as_bool().unwrap_or(false),"structured_source":existing["structured_source_status"].as_str().unwrap_or("unavailable"),"detail":candidate_task::capture_incomplete_reason(&existing)})
                    }
                    Err(_) => {
                        json!({"saved":false,"complete":false,"reason":"Listing capture could not be saved securely"})
                    }
                }
            };
            {
                let reason = if job["extraction"] == "local_model" {
                    if job["page_text_truncated"] == true {
                        "Review locally extracted listing: the page may contain multiple roles, page text was truncated, and the application route is unverified"
                    } else {
                        "Review locally extracted listing: the page may contain multiple roles and the application route is unverified"
                    }
                } else {
                    "Review structured listing and unverified application route"
                };
                ws.mark_manual_review(&job_id, reason, now())
                    .map_err(|e| e.to_string())?;
            }
            if job["extraction_warnings"]
                .as_array()
                .is_some_and(|warnings| !warnings.is_empty())
            {
                ws.mark_manual_review(
                    &job_id,
                    "Some listing details are missing or could not be verified against the page",
                    now(),
                )
                .map_err(|e| e.to_string())?;
            }
            if job["extraction_warnings"]
                .as_array()
                .is_some_and(|warnings| {
                    warnings.iter().any(|warning| {
                        warning
                            .as_str()
                            .is_some_and(|text| text.contains("CAPTCHA"))
                    })
                })
            {
                ws.mark_manual_review(
                    &job_id,
                    "The application page reports a CAPTCHA; handle it manually before applying",
                    now(),
                )
                .map_err(|e| e.to_string())?;
            }
            if matches!(
                job["employer_audit"]["status"].as_str(),
                Some("conflict" | "uncertain")
            ) {
                ws.mark_manual_review(&job_id, "Verify the hiring organization: the extracted employer may be a department, client, recruiter or platform", now())
                    .map_err(|e| e.to_string())?;
            }
            if job["deadline_excerpt"]
                .as_str()
                .is_some_and(|text| !text.is_empty())
            {
                ws.mark_manual_review(&job_id, "Local AI found a possible application deadline; verify the date and its meaning on the original page", now())
                    .map_err(|e| e.to_string())?;
            }
            if job["possible_non_job"] == true {
                ws.mark_manual_review(&job_id, "Local AI suggests this page may not be a job vacancy; verify it on the original page", now())
                    .map_err(|e| e.to_string())?;
            } else if job["page_kind"] == "uncertain" {
                ws.mark_manual_review(&job_id, "Local AI could not determine whether this page is a job vacancy; verify the original page", now())
                    .map_err(|e| e.to_string())?;
            }
            if capture["saved"] == false || capture["complete"] == false {
                ws.mark_manual_review(
                    &job_id,
                    "Original listing capture is incomplete or unavailable",
                    now(),
                )
                .map_err(|e| e.to_string())?;
            }
            let search_context_supplied =
                inspected.capture.metadata.get("search_context").is_some()
                    || inspected.capture.metadata["search_context_status"] == "omitted_size_limit";
            let search_context_saved = search_context_supplied.then(|| {
                inspected.capture.metadata.get("search_context").is_some()
                    && (capture["source_saved"] == true
                        || (capture["saved"] == true && capture["preserved_existing"] != true))
            });
            let role_suggestions_saved = job["other_roles_status"].is_string().then(|| {
                inspected.capture.metadata["extraction_provenance"]["other_roles_status"]
                    .is_string()
                    && (capture["source_saved"] == true
                        || (capture["saved"] == true
                            && capture["preserved_existing"] != true
                            && matches!(ws.job_source_only(&job_id), Ok(None))))
            });
            let response = json!({"status":"complete","job":job,"saved":result,"capture":capture,"search_context_saved":search_context_saved,"role_suggestions_saved":role_suggestions_saved,"previous_description":previous_description});
            candidate_task::complete(id, response.clone())?;
            Ok(response)
        }
    }
}
