//! HTTP ownership for checking the application destination of a saved listing.

use crate::{
    application_check, candidate_task, custom_choice_action, form_capture_task, form_links,
    form_task, job_capture, json_reply, model_preferences, now, random_id,
    request_error::RequestError, saved_listing_binding,
};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_domain::{JobIdentityId, Sha256Digest};
use waypoint_workspace::Workspace;

/// Handles application-check POST requests and writes their JSON response.
///
/// The workspace owns each saved listing and its application link. The task
/// owner owns the checked destination, captured binding and receipt. The
/// session flag controls admission for new checks. Returns `None` for paths
/// outside this owner.
///
/// # Errors
/// Invalid, unavailable or stale inputs can prevent a route from succeeding.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &Workspace,
    path: &str,
    body: &Value,
    session_active: bool,
) -> Option<Result<(), RequestError>> {
    let result = match path {
        "/api/application-check/start" => start(ws, body, session_active),
        "/api/application-check/pending" => pending(),
        "/api/application-check/status" => status(ws, body),
        "/api/application-check/contact-current" => contact_current(ws, body),
        _ => return None,
    };
    Some(result.map(|value| json_reply(stream, "200 OK", value)))
}

/// Captures the listing and requested application destination for `body.id`.
/// Returns the task ID after the browser accepts the check.
///
/// # Errors
/// A busy browser, unknown job or unavailable destination prevents admission.
fn start(ws: &Workspace, body: &Value, session_active: bool) -> Result<Value, RequestError> {
    if session_active
        || form_task::busy()
        || candidate_task::busy()
        || form_links::busy()
        || custom_choice_action::busy()
        || form_capture_task::busy()
        || job_capture::busy()
    {
        return Err(
            "Close or finish the active form inspection before checking another page".into(),
        );
    }
    let job_id =
        JobIdentityId::new(body["id"].as_str().ok_or("missing id")?).map_err(|e| e.to_string())?;
    let source_route = body["source_application"].as_bool().unwrap_or(false);
    let (url, binding) = ws.read_snapshot(|ws| -> Result<_, RequestError> {
        let job = ws.job(&job_id)?.ok_or("Job not found")?;
        if job.source == "jobicy" {
            return Err(
                "Jobicy supplies a listing; open it to find the employer application URL".into(),
            );
        }
        waypoint_workspace::default_registry()
            .check_public_route(&job.source, waypoint_policy::Operation::Read)
            .map_err(|e| e.to_string())?;
        let description = ws.job_description(&job_id)?;
        let binding = saved_listing_binding::SavedListingBinding::capture(
            &job,
            description.as_deref(),
            source_route,
        )?;
        let url = if source_route {
            ws.job_application_route(&job_id)?
                .ok_or("Source application link is unavailable; refresh the listing")?
        } else {
            binding.listing_url.clone()
        };
        Ok((url, binding))
    })?;
    if !url.starts_with("https://") || !waypoint_connectors::is_public_host_url(&url) {
        return Err("Application URL is not a public HTTPS URL".into());
    }
    let id = random_id()?;
    let allow_external = body["allow_external"].as_bool().unwrap_or(false);
    application_check::start_bound(
        id.clone(),
        job_id.as_str().to_owned(),
        url,
        allow_external,
        Some(binding),
        model_preferences::for_native(ws)?,
    )?;
    Ok(json!({"task_id":id}))
}

/// Returns the pending application check and its saved job ID, or a null task.
///
/// # Errors
/// Returns an error when the task owner cannot read its current state.
fn pending() -> Result<Value, RequestError> {
    Ok(match application_check::pending()? {
        Some((task_id, job_id)) => json!({"task_id":task_id,"job_id":job_id}),
        None => json!({"task_id":null}),
    })
}

/// Collects the result for `body.task_id` and verifies its destination against
/// the current saved listing before returning its evidence.
///
/// # Errors
/// The task or workspace read may fail. Changed listings return a stale receipt.
fn status(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    match application_check::poll(id)? {
        Some((job_id, checked_url, result, review)) => {
            let job_id = JobIdentityId::new(&job_id).map_err(|e| e.to_string())?;
            let binding = application_check::listing_binding(id)?;
            let (job_exists, listing_identity) =
                ws.read_snapshot(|ws| -> Result<_, RequestError> {
                    let job = ws.job(&job_id)?;
                    let Some((job, binding)) = job.as_ref().zip(binding.as_ref()) else {
                        return Ok((job.is_some(), None));
                    };
                    let identity = binding
                        .matches_destination(ws, job, &checked_url)?
                        .then(|| saved_listing_binding::display_identity(job));
                    Ok((true, identity))
                })?;
            let current = result != application_check::STALE_CHECK && listing_identity.is_some();
            let message = if current {
                result
            } else {
                application_check::invalidate(id)?;
                application_check::STALE_CHECK.into()
            };
            if review && job_exists {
                ws.mark_manual_review(&job_id, &message, now())
                    .map_err(|e| e.to_string())?;
            }
            let (contacts, inference) = if current {
                application_check::evidence(id)?
            } else {
                (Vec::new(), None)
            };
            application_check::acknowledge(id)?;
            let source_route = binding.as_ref().filter(|binding| binding.source_route);
            let revision = binding
                .as_ref()
                .filter(|_| current)
                .map(|binding| binding.revision().as_str());
            Ok(
                json!({"status":"complete","result":message,"checked_url":checked_url,
                    "current":current,"listing_identity":listing_identity.filter(|_| current),
                    "listing_revision":revision,"contacts":contacts,"source_route":source_route.is_some(),
                    "listing_url":source_route.map(|binding| &binding.listing_url),"inference":inference}),
            )
        }
        None => Ok(json!({"status":"running"})),
    }
}

/// Checks that the supplied listing revision and checked URL still identify
/// the requested application destination for `body.id`.
///
/// # Errors
/// Rejects incomplete references and propagates workspace read failures.
fn contact_current(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = JobIdentityId::new(body["id"].as_str().ok_or("Missing listing id")?)
        .map_err(|_| "Invalid listing id")?;
    let checked_url = body["checked_url"]
        .as_str()
        .filter(|url| !url.is_empty() && url.len() <= 2048)
        .ok_or("Invalid checked URL")?;
    let source_route = body["source_application"]
        .as_bool()
        .ok_or("Missing checked route kind")?;
    let revision = Sha256Digest::new(
        body["listing_revision"]
            .as_str()
            .ok_or("Missing listing revision")?,
    )
    .map_err(|_| "Invalid listing revision")?;
    let current = ws.read_snapshot(|ws| -> Result<_, RequestError> {
        let Some(job) = ws.job(&id)? else {
            return Ok(false);
        };
        Ok(saved_listing_binding::matches_checked_destination(
            ws,
            &job,
            checked_url,
            source_route,
            &revision,
        )?)
    })?;
    Ok(json!({"current":current}))
}
