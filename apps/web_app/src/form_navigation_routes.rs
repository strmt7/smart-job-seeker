//! HTTP routes for navigation within a live application review.

use crate::{
    attempt_record, form_destination_current, form_hint_inventory, form_links, form_preview,
    form_review_context::CompletedReviewPage, form_task, json_reply, model_preferences, now,
    protect_navigation_experience_snapshot, random_id, record_navigation_failure,
    remaining_session_seconds, request_error::RequestError, workspace_read::review_queue_status,
    ReviewSession,
};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_domain::Sha256Digest;
use waypoint_workspace::Workspace;

/// Routes a decoded navigation POST `body` by `path` using `ws` and the live `session`.
/// Returns `None` for unrelated paths and writes the HTTP reply for handled paths.
///
/// # Errors
/// A handled route can reject a mismatched session, destination or task.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let result = match path {
        "/api/form/open-link-start" => start(ws, session, body, true),
        "/api/form/rescan-start" => start(ws, session, body, false),
        "/api/form/navigation-cancel" => cancel(body),
        "/api/form/open-link-status" => status(ws, session, body),
        _ => return None,
    };
    Some(result.map(|json| json_reply(stream, "200 OK", json)))
}

fn cancel(body: &Value) -> Result<Value, RequestError> {
    let task = body["task_id"]
        .as_str()
        .filter(|id| !id.trim().is_empty())
        .ok_or("Missing page review task")?;
    Ok(json!({"status":form_links::cancel(task)?}))
}

/// Starts a navigation task for the live `session` in `body` and returns its task ID.
/// `open_link` requires an explicitly reviewed target. A rescan uses the current page.
/// The workspace supplies the profile and reviewed hints and records the pending task.
fn start(
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    body: &Value,
    open_link: bool,
) -> Result<Value, RequestError> {
    if open_link && body["reviewed"].as_bool() != Some(true) {
        return Err("Review the destination before opening it".into());
    }
    let requested = body["session_id"].as_str().ok_or("missing session")?;
    let target = if open_link {
        Some(
            body["target"]
                .as_str()
                .filter(|value| value.len() <= 2048)
                .ok_or("missing or invalid target")?
                .to_owned(),
        )
    } else {
        None
    };
    let current = session
        .as_ref()
        .ok_or("Form session expired; inspect again")?;
    if current.id != requested || current.created.elapsed() > current.ttl {
        return Err("Form session expired or does not match".into());
    }
    let automatic = match body.get("after_addition") {
        None => false,
        Some(Value::Bool(true))
            if !open_link
                && current.filled
                && current.fill_attempted
                && body["job_id"] == current.job_id.as_str()
                && current.driver.has_review_extension() =>
        {
            true
        }
        _ => return Err("No matching review for newly added questions".into()),
    };
    let allow_other = open_link && body["allow_other"].as_bool() == Some(true);
    let (profile, reviewed_label, experiences) =
        ws.read_snapshot(|ws| -> Result<_, RequestError> {
            let job = ws.job(&current.job_id)?.ok_or("Job not found")?;
            if let Some(reason) = review_queue_status(ws, &job)?.blocker(false) {
                return Err(reason.into());
            }
            if !form_destination_current(ws, &job, &current.url, current.listing_binding.as_ref())?
            {
                return Err("Job or destination changed. Inspect the application again.".into());
            }
            let profile: Value = match ws.candidate_profile().map_err(|error| error.to_string())? {
                Some(text) => {
                    serde_json::from_str(&text).map_err(|_| "stored profile is invalid")?
                }
                None => json!({}),
            };
            let reviewed_label = if open_link {
                Some(
                    body["reviewed_label"]
                        .as_str()
                        .filter(|label| !label.trim().is_empty() && label.chars().count() <= 200)
                        .ok_or("Missing or invalid reviewed link label")?
                        .to_owned(),
                )
            } else {
                None
            };
            Ok((profile, reviewed_label, form_hint_inventory(ws)?))
        })?;
    if automatic && Sha256Digest::of(&profile.to_string()) != current.profile_digest {
        return Err(RequestError::ProfileChanged);
    }
    let model = model_preferences::for_native(ws)?;
    let task_id = random_id()?;
    let pending_revision = form_links::begin_pending(ws, &current.job_id, &task_id, now())?;
    let mut current = session.take().ok_or("Form session expired")?;
    if !automatic {
        current.driver.take_review_extension();
    }
    if let Err((current, error)) = form_links::start(
        task_id.clone(),
        current,
        target,
        allow_other,
        reviewed_label,
        profile,
        (
            pending_revision,
            experiences,
            form_task::ModelSource::Native(model),
        ),
    ) {
        let cleanup = form_links::finish_pending(ws, &current.job_id, &task_id, pending_revision);
        *session = Some(*current);
        cleanup?;
        return Err(error.into());
    }
    Ok(json!({"task_id":task_id}))
}

/// Reads the task in `body` and returns progress, a recorded failure or a new review.
/// Completed work rechecks the saved role and profile in `ws`, retains the review
/// evidence and restores ownership of the browser in `session`.
fn status(
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    match form_links::poll(id)? {
        None => {
            let stopping = form_links::pending()?.is_some_and(|p| p.task == id && p.stopping);
            Ok(json!({"status":"running","stopping":stopping}))
        }
        Some(Err(error)) => {
            record_navigation_failure(ws, id, &error)?;
            Ok(json!({"status":"failed","error":error.reason}))
        }
        Some(Ok(mut completed)) => {
            let page = completed.capture();
            #[cfg(all(test, windows))]
            if let Err(error) =
                crate::source_vision_qualification::redraw::after_capture(&mut completed, &page)
            {
                // Return ownership for explicit teardown and network observation
                // even if the replay fails before it can apply the change.
                *session = Some(completed.session);
                return Err(error.into());
            }
            completed.publish(ws, session, id, page)
        }
    }
}

impl form_links::CompletedNavigation {
    /// Collect observations before deciding whether the plan can still be used.
    pub(crate) fn capture(&mut self) -> CompletedReviewPage {
        let current = &mut self.session;
        let (links, other_links, other_links_available) =
            form_links::links_for_review(&mut current.driver, &mut current.preview.manual_review);
        let screenshot = current.driver.screenshot_base64().ok();
        if screenshot.is_none() {
            current
                .preview
                .manual_review
                .push("Inspection screenshot is unavailable".into());
        }
        if let Some(record) = &mut current.record {
            if let Err(error) = attempt_record::capture_inspection(
                &mut current.driver,
                record,
                &current.preview.schema.origin,
                &current.preview.manual_review,
                &current.preview.fields_for_review(),
                screenshot.as_deref(),
                now(),
            ) {
                current
                    .preview
                    .manual_review
                    .push(format!("Inspection evidence incomplete: {error}"));
            }
        }
        CompletedReviewPage {
            screenshot,
            links,
            other_links,
            other_links_available,
            inference: self.inference.take(),
        }
    }

    /// Revalidate the page and stored inputs after capturing evidence. A stale
    /// inspection stays available for reference without actions or mapping credit.
    pub(crate) fn publish(
        self,
        ws: &Workspace,
        session: &mut Option<ReviewSession>,
        id: &str,
        mut page: CompletedReviewPage,
    ) -> Result<Value, RequestError> {
        let mut current = self.session;
        let pending_revision = self.pending_revision;
        current.experience_revisions = self.experience_revisions;
        // Capturing page segments can run long enough for a framework to
        // redraw controls. Recheck after the last capture before crediting
        // the mapping or exposing actions to the workspace.
        if !current.experience_revisions.is_empty() {
            let lessons = ws.form_experiences();
            if !protect_navigation_experience_snapshot(
                &mut current.preview,
                &current.experience_revisions,
                lessons.as_deref().ok(),
            ) {
                page.inference = None;
            }
        }
        if !current_review_inputs(ws, &current)? {
            page.inference = None;
            current.preview.suggestions.clear();
            current
                .preview
                .manual_review
                .push("The job or profile changed during inspection; inspect again".into());
        }
        let page_unchanged =
            form_links::page_is_current(&mut current, self.observed_url.as_deref());
        if !page_unchanged {
            page.inference = None;
            page.links.clear();
            page.other_links.clear();
            page.other_links_available = false;
            current.preview.invalidate_changed_page();
        }
        if let Some(record) = &mut current.record {
            let event = if !page_unchanged {
                Some(json!({
                    "type":"navigation_invalidated", "time":now(), "task_id":id,
                    "reason":form_preview::CHANGED_INFORMATIONAL_PREVIEW,
                }))
            } else {
                page.inference.as_ref().map(|receipt| {
                    json!({
                        "type":"navigation_mapping", "time":now(), "task_id":id,
                        "inference":receipt,
                    })
                })
            };
            if let Some(event) = event {
                if let Err(error) = record.event(event) {
                    current
                        .preview
                        .manual_review
                        .push(format!("Navigation evidence could not be saved: {error}"));
                }
            }
        }
        if !current.preview.manual_review.is_empty() {
            ws.mark_manual_review(&current.job_id, "Application needs manual review", now())
                .map_err(|e| e.to_string())?;
        }
        form_links::finish_pending(ws, &current.job_id, id, pending_revision)?;
        current.navigation_task_id = Some(id.to_owned());
        let response = page.response(
            &current,
            remaining_session_seconds(current.ttl, current.created.elapsed()),
        );
        *session = Some(current);
        Ok(response)
    }
}

/// Checks whether `current` still matches the active saved role, route and
/// candidate profile in one `ws` snapshot. Returns false for a stale review.
fn current_review_inputs(ws: &Workspace, current: &ReviewSession) -> Result<bool, RequestError> {
    ws.read_snapshot(|ws| {
        let job = ws.job(&current.job_id).map_err(|error| error.to_string())?;
        let job_current = if let Some(job) = job.as_ref() {
            crate::form_review_current(ws, job, &current.url, current.listing_binding.as_ref())?
        } else {
            false
        };
        let profile = match ws.candidate_profile().map_err(|error| error.to_string())? {
            Some(text) => serde_json::from_str::<Value>(&text).ok(),
            None => Some(json!({})),
        };
        Ok(job_current
            && profile.is_some_and(|profile| {
                Sha256Digest::of(&profile.to_string()) == current.profile_digest
            }))
    })
}
