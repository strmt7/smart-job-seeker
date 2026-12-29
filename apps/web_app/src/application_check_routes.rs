//! HTTP ownership for checking the application destination of a saved listing.

use crate::{
    application_check, candidate_task, custom_choice_action, form_admission_id, form_capture_task,
    form_links, form_task, job_capture, json_reply, model_preferences, now,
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

/// Decodes the original destination and caller choices from `body`.
/// # Errors
/// Rejects a non-boolean choice rather than silently changing its meaning.
fn check_options(body: &Value) -> Result<application_check::CheckOptions, RequestError> {
    let choice = |key: &str| -> Result<bool, RequestError> {
        match body.get(key) {
            None => Ok(false),
            Some(Value::Bool(value)) => Ok(*value),
            _ => Err("Invalid application check option".into()),
        }
    };
    Ok(application_check::CheckOptions {
        source_route: choice("source_application")?,
        allow_external: choice("allow_external")?,
        queued: choice("queued")?,
    })
}

/// Captures the listing and requested destination for `body.id` in `ws`.
/// Returns an existing exact admission before reading new listing evidence.
/// # Errors
/// A busy browser, changed request, unknown job or unavailable destination
/// prevents admission.
fn start(ws: &Workspace, body: &Value, session_active: bool) -> Result<Value, RequestError> {
    let job_id =
        JobIdentityId::new(body["id"].as_str().ok_or("missing id")?).map_err(|e| e.to_string())?;
    let options = check_options(body)?;
    let id = form_admission_id(
        body,
        application_check::ADMISSION_PREFIX,
        "Invalid application check request ID",
    )?;
    if body.get("request_id").is_some() {
        let scope = application_check::Scope {
            job: job_id.as_str(),
            options: Some(options),
        };
        if let Some(receipt) = application_check::replay_admission(&id, &scope)? {
            return Ok(receipt);
        }
    }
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
    let source_route = options.source_route;
    let (url, saved) = ws.read_snapshot(|ws| -> Result<_, RequestError> {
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
        Ok((url, (binding, application_check::ReviewRole::from(&job))))
    })?;
    if !url.starts_with("https://") || !waypoint_connectors::is_public_host_url(&url) {
        return Err("Application URL is not a public HTTPS URL".into());
    }
    application_check::start_bound(
        id.clone(),
        job_id.as_str().to_owned(),
        url,
        options,
        Some(saved),
        model_preferences::for_native(ws)?,
    )?;
    Ok(json!({"task_id":id}))
}

/// Returns the pending application check and its saved job ID, or a null task.
///
/// # Errors
/// Returns an error when the task owner cannot read its current state.
fn pending() -> Result<Value, RequestError> {
    Ok(application_check::pending_receipt()?)
}

/// Decodes the status scope. Stable receipts require all original choices;
/// older callers may still collect a task-only or job-only receipt.
fn status_scope<'a>(
    body: &'a Value,
    id: &str,
) -> Result<Option<application_check::Scope<'a>>, RequestError> {
    let stable = id.starts_with(application_check::ADMISSION_PREFIX);
    let keys = ["source_application", "allow_external", "queued"];
    let has_options = keys.iter().any(|key| body.get(*key).is_some());
    if !stable && !has_options && body.get("job_id").is_none() {
        return Ok(None);
    }
    let job = body["job_id"]
        .as_str()
        .ok_or("Application check status requires its original job")?;
    JobIdentityId::new(job).map_err(|e| e.to_string())?;
    if (stable || has_options) && keys.iter().any(|key| body.get(*key).is_none()) {
        return Err("Application check status requires its original route choices".into());
    }
    Ok(Some(application_check::Scope {
        job,
        options: if stable || has_options {
            Some(check_options(body)?)
        } else {
            None
        },
    }))
}

/// Collects the result for `body.task_id` and verifies its destination against
/// the current saved listing before returning its evidence.
///
/// # Errors
/// The task or workspace read may fail. Changed listings return a stale receipt.
fn status(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    let scope = status_scope(body, id)?;
    let mut receipt = application_check::scoped_receipt(id, scope.as_ref())?;
    let result = match application_check::poll(id)? {
        Some((job_id, checked_url, result, review)) => {
            let job_id = JobIdentityId::new(&job_id).map_err(|e| e.to_string())?;
            let binding = application_check::listing_binding(id)?;
            let evidence = application_check::evidence(id)?;
            // First collection takes the writer reservation before checking the
            // revision. A retry of an acknowledged response needs no write.
            let collect = |ws: &Workspace| -> Result<_, RequestError> {
                let job = ws.job(&job_id)?;
                let current = match (job.as_ref(), binding.as_ref()) {
                    (Some(job), Some(bound))
                        if result != application_check::STALE_CHECK
                            && bound.matches_destination(ws, job, &checked_url)? =>
                    {
                        Some((job, bound))
                    }
                    _ => None,
                };
                if current.is_none() {
                    // A failed review write must never resurrect stale evidence on retry.
                    application_check::invalidate(id)?;
                }
                if review && job.is_some() {
                    if let Some((_, bound)) = current {
                        let key = saved_listing_binding::check_key(bound.revision(), &checked_url);
                        let receipt = Sha256Digest::of(
                            &json!([id, key.as_str(), evidence.check.checked_at]).to_string(),
                        );
                        if ws.save_link_check(
                            &job_id,
                            bound.source_route,
                            &key,
                            &receipt,
                            &evidence.check,
                        )? {
                            ws.mark_manual_review(&job_id, &result, now())?;
                        }
                    } else {
                        ws.mark_manual_review(&job_id, application_check::STALE_CHECK, now())?;
                    }
                }
                Ok(current.map(|(job, _)| saved_listing_binding::display_identity(job)))
            };
            let listing_identity = if review {
                ws.write_transaction(collect)?
            } else {
                ws.read_snapshot(collect)?
            };
            let current = listing_identity.is_some();
            let (message, contacts, inference) = if current {
                (result, evidence.contacts, evidence.inference)
            } else {
                (application_check::STALE_CHECK.into(), Vec::new(), None)
            };
            application_check::acknowledge(id)?;
            let source_route = binding.as_ref().filter(|binding| binding.source_route);
            let revision = binding
                .as_ref()
                .filter(|_| current)
                .map(|binding| binding.revision().as_str());
            json!({"status":"complete","result":message,"checked_url":checked_url,
                    "current":current,"listing_identity":listing_identity.filter(|_| current),
                    "listing_revision":revision,"contacts":contacts,"source_route":source_route.is_some(),
                    "listing_url":source_route.map(|binding| &binding.listing_url),"inference":inference})
        }
        None => json!({"status":"running"}),
    };
    // Preserve the original task/job/route choices even for stale results.
    receipt
        .as_object_mut()
        .expect("receipt object")
        .extend(result.as_object().expect("result object").clone());
    Ok(receipt)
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
