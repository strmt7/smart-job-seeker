//! HTTP ownership of form inspection and review-session lifecycle.

use crate::{
    application_check, attempt_record, candidate_task, custom_choice_action,
    experience_selection_current, form_capture_task, form_hint_inventory, form_links,
    form_review_context::{self, CompletedReviewPage},
    form_review_current, form_task, history_advice, interrupt_session, job_capture, json_reply,
    model_preferences, now, random_id, record_inspection_failure,
    request_error::RequestError,
    saved_listing_binding::SavedListingBinding,
    workspace_read, ReviewSession, SESSION_TTL, VISIBLE_SESSION_TTL,
};
use serde_json::{json, Value};
use std::{io::Write, time::Instant};
use waypoint_domain::JobIdentityId;
use waypoint_workspace::{form_experience::ExperienceMatch, Workspace};

/// Saved evidence available when admitting a new form inspection.
struct InspectionInputs {
    url: String,
    listing: SavedListingBinding,
    profile: Value,
    experiences: Vec<ExperienceMatch>,
}

/// Test-only worker inputs. An offline browser is moved exactly once.
#[cfg(test)]
pub(crate) enum Fixture {
    Readiness(std::net::SocketAddr),
    #[cfg(windows)]
    Replay(Box<waypoint_browser::CdpDriver>),
}

#[cfg(test)]
impl Fixture {
    pub(crate) fn readiness(&self) -> Option<std::net::SocketAddr> {
        match self {
            Self::Readiness(address) => Some(*address),
            #[cfg(windows)]
            Self::Replay(_) => None,
        }
    }
}

/// Routes a decoded form lifecycle POST `body` by `path` using `ws` and the active `session`.
/// Returns `None` for unrelated paths and writes the HTTP reply for handled paths.
/// Tests can supply a readiness probe or a sealed browser through `fixture`.
///
/// # Errors
/// A handled route can reject malformed, unavailable, stale or mismatched inputs.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &mut Workspace,
    session: &mut Option<ReviewSession>,
    path: &str,
    body: &Value,
    #[cfg(test)] fixture: Option<Fixture>,
) -> Option<Result<(), RequestError>> {
    let result = match path {
        "/api/form/inspect-start" => start(
            ws,
            session,
            body,
            #[cfg(test)]
            fixture,
        ),
        "/api/form/inspect-cancel" => cancel(body),
        "/api/form/inspect-status" => status(ws, session, body),
        "/api/form/review-context" => form_review_context::read(ws, session.as_ref(), body),
        "/api/form/session-status" => session_status(session.as_ref(), body),
        "/api/form/close" => close(ws, session, body),
        _ => return None,
    };
    Some(result.map(|json| json_reply(stream, "200 OK", json)))
}

/// Starts inspection for the saved job in `body` and returns the task ID.
/// Uses the workspace `ws` to bind the listing and record a pending reason.
/// Only an expired `session` can be replaced without an explicit close.
/// Test builds may supply a `fixture`.
fn start(
    ws: &mut Workspace,
    session: &mut Option<ReviewSession>,
    body: &Value,
    #[cfg(test)] fixture: Option<Fixture>,
) -> Result<Value, RequestError> {
    if application_check::busy()
        || form_task::busy()
        || candidate_task::busy()
        || form_links::busy()
        || custom_choice_action::busy()
        || form_capture_task::busy()
        || job_capture::busy()
    {
        return Err("Wait for the current browser inspection to finish".into());
    }
    let queued = body["queued_review"].as_bool() == Some(true);
    // Every client must close a live review explicitly, even after a tab switch
    // or when an older workspace omits the optional no-session hint.
    if session
        .as_ref()
        .is_some_and(|current| current.created.elapsed() <= current.ttl)
    {
        return Err("Close the active review session before starting another inspection".into());
    }
    let id =
        JobIdentityId::new(body["id"].as_str().ok_or("missing id")?).map_err(|e| e.to_string())?;
    let source_route = body["source_application"].as_bool() == Some(true);
    let InspectionInputs {
        url,
        listing,
        profile,
        experiences,
    } = read_inputs(ws, &id, queued, source_route)?;
    let visible = body["visible"].as_bool().unwrap_or(false);
    let model = form_task::ModelSource::Native(model_preferences::for_native(ws)?);
    #[cfg(test)]
    let model = fixture
        .as_ref()
        .and_then(Fixture::readiness)
        .map_or(model, form_task::ModelSource::ReadinessFixture);
    interrupt_session(ws, session, "Another application was opened")?;
    let task_id = random_id()?;
    let pending_revision = if queued {
        let revision = body["queue_revision"]
            .as_str()
            .ok_or("Refresh the saved review list before inspecting.")?;
        ws.write_transaction::<_, RequestError>(|ws| {
            let job = ws.job(&id)?.ok_or("This queued job is no longer saved")?;
            if let Some(reason) = workspace_read::review_queue_status(ws, &job)?.blocker(true) {
                return Err(reason.into());
            }
            if !listing.matches_destination(ws, &job, &url)? {
                return Err("The job changed before inspection. Refresh the review list.".into());
            }
            crate::review_list::bind_inspection(ws, revision, &job, &task_id)?;
            Ok(form_task::begin_pending(ws, &id, &task_id, now())?)
        })?
    } else {
        form_task::begin_pending(ws, &id, &task_id, now())?
    };
    if let Err(error) = form_task::start_with_source(
        task_id.clone(),
        id.clone(),
        url,
        profile,
        model,
        visible,
        form_task::InspectionContext {
            pending_revision,
            experiences,
            listing_binding: Some(listing),
            queued_review: queued,
            #[cfg(all(test, windows))]
            replay: match fixture {
                Some(Fixture::Replay(driver)) => Some(driver),
                _ => None,
            },
        },
    ) {
        if let Err(cleanup) = form_task::finish_pending(ws, &id, &task_id, pending_revision) {
            return Err(format!("{error}; {cleanup}").into());
        }
        return Err(error.into());
    }
    Ok(json!({"task_id":task_id}))
}

/// Reads the role `id`, destination, profile and usable hints from one `ws` snapshot.
/// `queued` supplies queue-specific admission messages. `source_route` chooses
/// the publisher-reported application address. Returns the exact inputs for the worker.
///
/// # Errors
/// Refuses a missing or ineligible role, unavailable destination or invalid profile.
fn read_inputs(
    ws: &Workspace,
    id: &JobIdentityId,
    queued: bool,
    source_route: bool,
) -> Result<InspectionInputs, RequestError> {
    ws.read_snapshot(|ws| {
        let job = ws.job(id)?.ok_or(if queued {
            "This queued job is no longer saved"
        } else {
            "Job not found"
        })?;
        if let Some(reason) = workspace_read::review_queue_status(ws, &job)?.blocker(queued) {
            return Err(reason.into());
        }
        waypoint_workspace::default_registry()
            .check_public_route(&job.source, waypoint_policy::Operation::Read)
            .map_err(|error| error.to_string())?;
        let description = ws.job_description(id)?;
        let listing = SavedListingBinding::capture(&job, description.as_deref(), source_route)
            .map_err(|_| "Job has no application URL")?;
        let url = if source_route {
            ws.job_application_route(id)?
                .ok_or("Source application link is unavailable; refresh the listing")?
        } else {
            listing.listing_url.clone()
        };
        if !url.starts_with("https://") || !waypoint_connectors::is_public_host_url(&url) {
            return Err("Application URL is not a public HTTPS URL".into());
        }
        let experiences = form_hint_inventory(ws)?;
        let profile = match ws.candidate_profile().map_err(|error| error.to_string())? {
            Some(text) => serde_json::from_str(&text).map_err(|_| "stored profile is invalid")?,
            None => json!({}),
        };
        Ok(InspectionInputs {
            url,
            listing,
            profile,
            experiences,
        })
    })
}

/// Requests cancellation of the `task_id` in `body` and returns its current phase.
fn cancel(body: &Value) -> Result<Value, RequestError> {
    let task_id = body["task_id"]
        .as_str()
        .ok_or("Missing form inspection task")?;
    Ok(form_task::cancel(task_id)?)
}

/// Reads the task in `body` and returns progress, a recorded failure or a review.
/// A completed inspection rechecks the saved destination in `ws`, captures the
/// review evidence and moves the owned browser into `session`.
fn status(
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let task_id = body["task_id"].as_str().ok_or("missing task id")?;
    if let Some(error) = form_task::completed_failure(task_id)? {
        return Ok(json!({"status":"failed","error":error}));
    }
    let Some(finished) = form_task::poll_for_review(task_id, |inspection| {
        rejection_reason(ws, inspection).map_err(|error| error.to_string())
    })?
    else {
        return Ok(form_task::progress(task_id)?);
    };
    let form_task::Finished {
        job_id,
        pending_revision,
        url,
        listing_binding,
        profile_digest,
        visible,
        experience_revisions,
        inference,
        result,
    } = finished;
    let (mut driver, mut preview) = match result {
        Ok(value) => value,
        Err(error) => {
            let error = record_inspection_failure(ws, task_id, &job_id, pending_revision, error)?;
            return Ok(json!({"status":"failed","error":error}));
        }
    };
    if !experience_revisions.is_empty() {
        let current = ws.form_experiences().map_err(|e| e.to_string())?;
        if !experience_selection_current(&experience_revisions, &preview.schema, &current) {
            preview.suggestions.clear();
            preview.manual_review.push(
                concat!(
                    "The selected lessons changed or expired during inspection. ",
                    "Suggestions were discarded. Inspect again."
                )
                .into(),
            );
        }
    }
    if !preview.manual_review.is_empty() {
        ws.mark_manual_review(&job_id, "Application needs manual review", now())
            .map_err(|e| e.to_string())?;
    }
    let ttl = if visible {
        VISIBLE_SESSION_TTL
    } else {
        SESSION_TTL
    };
    let session_id = random_id()?;
    let screenshot = driver.screenshot_base64().ok();
    if screenshot.is_none() {
        preview
            .manual_review
            .push("Inspection screenshot is unavailable".into());
    }
    let (links, other_links, other_links_available) =
        form_links::links_for_review(&mut driver, &mut preview.manual_review);
    let mut record = match random_id()
        .and_then(|id| attempt_record::AttemptRecord::start(ws, &job_id, &id, now()))
    {
        Ok(Some(record)) => Some(record),
        Ok(None) => {
            preview
                .manual_review
                .push("Attempt record unavailable: a disk-backed workspace is required".into());
            None
        }
        Err(error) => {
            preview
                .manual_review
                .push(format!("Attempt record unavailable: {error}"));
            None
        }
    };
    if let Some(record) = &mut record {
        if let Some(binding) = listing_binding
            .as_ref()
            .filter(|binding| binding.source_route)
        {
            if let Err(error) = record.source_application_route(&binding.source, &url, now()) {
                preview
                    .manual_review
                    .push(format!("Source route record incomplete: {error}"));
            }
        }
        if let Err(error) = attempt_record::capture_inspection(
            &mut driver,
            record,
            &preview.schema.origin,
            &preview.manual_review,
            &preview.fields_for_review(),
            screenshot.as_deref(),
            now(),
        ) {
            preview
                .manual_review
                .push(format!("Inspection evidence incomplete: {error}"));
        }
    }
    if !preview.manual_review.is_empty() {
        ws.mark_manual_review(&job_id, "Application needs manual review", now())
            .map_err(|e| e.to_string())?;
    }
    driver.bind_form_review();
    let review = ReviewSession {
        id: session_id,
        job_id,
        inspection_task_id: task_id.to_owned(),
        navigation_task_id: None,
        rescan: None,
        inspection_pending_revision: pending_revision,
        experience_revisions,
        url,
        listing_binding,
        profile_digest,
        preview,
        driver,
        created: Instant::now(),
        ttl,
        filled: false,
        fill_attempted: false,
        completed_selectors: vec![],
        prior_sections: vec![],
        prior_sections_omitted: false,
        answer_drafts: Default::default(),
        visible,
        staged_files: vec![],
        attachments: vec![],
        pending_choice_visual: None,
        selected_choices: vec![],
        last_visual_freshness_key: None,
        record,
    };
    let response = CompletedReviewPage {
        screenshot,
        links,
        other_links,
        other_links_available,
        inference,
    }
    .response(&review, ttl.as_secs());
    *session = Some(review);
    Ok(response)
}

/// Rechecks the finished `inspection` against one current `ws` snapshot.
/// Returns the reason to withhold review when the role or destination changed.
fn rejection_reason(
    ws: &Workspace,
    inspection: &form_task::Finished,
) -> Result<Option<String>, RequestError> {
    ws.read_snapshot(|ws| {
        let Some(job) = ws
            .job(&inspection.job_id)
            .map_err(|error| error.to_string())?
        else {
            return Ok(Some("Job no longer exists".into()));
        };
        let current = form_review_current(
            ws,
            &job,
            &inspection.url,
            inspection.listing_binding.as_ref(),
        )?;
        Ok((!current).then(|| "Job or destination changed. Inspect the application again.".into()))
    })
}

/// Returns the unexpired `session` or the pending work that can be recovered.
/// `body` may supply the exact session ID to read its completed selectors.
fn session_status(session: Option<&ReviewSession>, body: &Value) -> Result<Value, RequestError> {
    let current = session.filter(|current| current.created.elapsed() <= current.ttl);
    let pending_inspection = form_task::pending()?;
    let pending_navigation = form_links::pending()?;
    Ok(match current {
        Some(current) => {
            let completed = (body["session_id"].as_str() == Some(current.id.as_str()))
                .then_some(&current.completed_selectors);
            json!({
                "active": true,
                "session_id": current.id,
                "job_id": current.job_id.as_str(),
                "inspection_task_id": current.inspection_task_id,
                "navigation_task_id": current.navigation_task_id,
                "visible": current.visible,
                "source_route": current.listing_binding.as_ref().is_some_and(|binding| binding.source_route),
                "fill_attempted": current.fill_attempted,
                "completed_selectors": completed,
            })
        }
        None => json!({
            "active": false,
            "inspection": pending_inspection,
            "navigation": pending_navigation,
            "recapture": form_capture_task::pending()?,
        }),
    })
}

/// Closes the exact session in `body`, records its outcome in `ws` and
/// clears the owned browser and session advice. Returns the close acknowledgement.
fn close(
    ws: &Workspace,
    session: &mut Option<ReviewSession>,
    body: &Value,
) -> Result<Value, RequestError> {
    let requested = body["session_id"].as_str().ok_or("missing session")?;
    let current = session
        .as_mut()
        .filter(|current| current.id == requested)
        .ok_or("Form session expired or does not match")?;
    if let Some(record) = &mut current.record {
        record.event(
            json!({"type":"review_session_closed","time":now(),"submitted_by_waypoint":false}),
        )?;
        record.status("review_session_closed", now())?;
    }
    form_task::finish_pending(
        ws,
        &current.job_id,
        &current.inspection_task_id,
        current.inspection_pending_revision,
    )?;
    history_advice::TASK.invalidate_session(requested, "Review session closed")?;
    *session = None;
    Ok(json!({"ok":true}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use waypoint_domain::{ApplicationState, Sha256Digest};
    use waypoint_workspace::{DiscoveryTarget, StaticFetcher};

    #[test]
    fn captures_publisher_route_and_rechecks_the_exact_listing() {
        let mut ws = Workspace::in_memory().unwrap();
        let listing = "https://jobs.ashbyhq.com/ashby/calibration";
        let route = "https://jobs.ashbyhq.com/ashby/calibration/application";
        let response = json!({"jobs":[{
            "id":"calibration", "title":"Fictional engineer", "jobUrl":listing,
            "applyUrl":route, "descriptionPlain":"Original fictional description",
        }]});
        let fetcher = StaticFetcher::default().route(
            "https://api.ashbyhq.com/posting-api/job-board/ashby?includeCompensation=true",
            &response.to_string(),
        );
        assert_eq!(
            ws.discover(&[DiscoveryTarget::new("ashby", "ashby")], &fetcher, 100)
                .inserted,
            1
        );
        let job = ws.jobs().unwrap().remove(0);
        ws.set_state(&job.id, ApplicationState::Shortlisted)
            .unwrap();
        let profile = json!({"first_name":"Fictional", "location":"Athens"});
        ws.save_candidate_profile(&profile.to_string()).unwrap();
        let captured = read_inputs(&ws, &job.id, true, true).unwrap();
        assert_eq!(captured.url, route);
        assert_eq!(captured.profile, profile);
        assert_eq!(captured.listing.listing_url, listing);
        assert_eq!(
            read_inputs(&ws, &job.id, false, false).unwrap().url,
            listing
        );
        let inspection = form_task::Finished {
            job_id: job.id.clone(),
            pending_revision: 0,
            url: captured.url,
            listing_binding: Some(captured.listing),
            profile_digest: Sha256Digest::of(&profile.to_string()),
            visible: false,
            experience_revisions: Vec::new(),
            inference: None,
            result: Err("No browser needed for a saved destination comparison".into()),
        };
        assert!(rejection_reason(&ws, &inspection).unwrap().is_none());
        ws.set_job_visibility(&job.id, true, 0).unwrap();
        for source in [false, true] {
            let result = read_inputs(&ws, &job.id, false, source);
            assert_eq!(
                result.err().unwrap().to_string(),
                "Restore the archived job before inspecting its application."
            );
        }
        assert!(rejection_reason(&ws, &inspection).unwrap().is_some());
        ws.set_job_visibility(&job.id, false, 1).unwrap();
        assert!(rejection_reason(&ws, &inspection).unwrap().is_none());
        let description = ws.job_description(&job.id).unwrap();
        assert_eq!(
            ws.replace_reviewed_description(
                &job.id,
                description.as_deref(),
                "Revised fictional description",
                "101"
            )
            .unwrap(),
            waypoint_store::ReviewedDescriptionResult::Updated,
        );
        assert_eq!(
            rejection_reason(&ws, &inspection).unwrap().as_deref(),
            Some("Job or destination changed. Inspect the application again.")
        );
    }
}
