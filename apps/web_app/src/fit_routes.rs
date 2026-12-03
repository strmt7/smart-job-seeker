//! HTTP routes for starting, collecting and reviewing saved-job assessments.

use crate::{
    fit_assessment_inputs, fit_batch_summary, fit_review_revision, fit_sort_batch,
    fit_source_coverage, fit_task, json_reply, model_preferences, now, random_id, read_fit,
    request_error::RequestError,
};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_domain::{JobIdentityId, Sha256Digest};
use waypoint_workspace::Workspace;

/// Replies for a recognized assessment POST `path` with its decoded JSON `body`.
/// Uses the `ws` owner for task input, current assessments and review writes.
/// Returns `None` for unrelated paths and writes the HTTP reply for handled paths.
/// Tests can provide a fictional `readiness_fixture` in place of the model.
///
/// # Errors
/// A handled route can reject malformed, unavailable, stale or mismatched inputs.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &mut Workspace,
    path: &str,
    body: &Value,
    #[cfg(test)] readiness_fixture: Option<std::net::SocketAddr>,
) -> Option<Result<(), RequestError>> {
    let result = match path {
        "/api/fit/start" => start(
            ws,
            body,
            #[cfg(test)]
            readiness_fixture,
        ),
        "/api/fit/cancel" => cancel(body),
        "/api/fit/status" => status(ws, body),
        "/api/fit/review" => save_review(ws, body),
        "/api/fit/read" => saved_job(body).and_then(|id| read_fit(ws, &id)),
        "/api/fit/discard" => discard(body),
        "/api/fit/pending" => fit_task::pending().map_err(Into::into),
        "/api/fit/batch" => return Some(reply_batch(stream, ws, body)),
        _ => return None,
    };
    Some(result.map(|json| json_reply(stream, "200 OK", json)))
}

/// Extracts and validates the exact saved job `id` from a request body.
fn saved_job(body: &Value) -> Result<JobIdentityId, RequestError> {
    let id = body["id"].as_str().ok_or("missing id")?;
    JobIdentityId::new(id).map_err(|error| error.to_string().into())
}

/// Starts an assessment for the saved `id` in `body` and returns the task ID.
/// Uses the reviewed candidate inputs in `ws` and the selected local runtime.
///
/// # Errors
/// Returns an error if the job, candidate inputs or runtime cannot be prepared.
fn start(
    ws: &Workspace,
    body: &Value,
    #[cfg(test)] readiness_fixture: Option<std::net::SocketAddr>,
) -> Result<Value, RequestError> {
    let job_id = saved_job(body)?;
    let (pool, instructions, listing, digest) = fit_assessment_inputs(ws, &job_id)?;
    if pool.facts.is_empty() && instructions.trim().is_empty() {
        return Err("Add reviewed qualifications or search instructions first".into());
    }
    let task_id = random_id()?;
    let job = ws
        .job(&job_id)
        .map_err(|e| e.to_string())?
        .ok_or("Job not found")?;
    let description = ws
        .job_description(&job_id)
        .map_err(|e| e.to_string())?
        .unwrap_or_default();
    // The model still receives only its bounded excerpt. The separate
    // source is used solely for deterministic citation checks.
    let source_bytes = [
        job.title.len(),
        job.employer.len(),
        job.location.len(),
        description.len(),
        "Title: \nEmployer: \nLocation: \nDescription: ".len(),
    ]
    .into_iter()
    .try_fold(0usize, usize::checked_add);
    let verification_text = source_bytes.filter(|size| *size <= 1_048_576).map(|_| {
        format!(
            "Title: {}\nEmployer: {}\nLocation: {}\nDescription: {}",
            job.title, job.employer, job.location, description
        )
    });
    let choice = model_preferences::for_native(ws)?;
    let fit_runtime = fit_task::Runtime::Native(choice);
    #[cfg(test)]
    let fit_runtime = readiness_fixture.map_or(fit_runtime, fit_task::Runtime::ReadinessFixture);
    fit_task::start(
        task_id.clone(),
        fit_runtime,
        job_id.as_str().to_owned(),
        digest,
        pool,
        instructions,
        fit_task::FitListing {
            model_text: listing,
            verification_text,
        },
    )?;
    Ok(json!({"task_id":task_id}))
}

/// Requests cancellation for the task in `body`, optionally bound to `job_id`.
/// Returns the owner’s stopping or finished status.
fn cancel(body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("Missing assessment task")?;
    let job = fit_task::expected_job(body)?;
    Ok(fit_task::cancel(id, job.as_ref())?)
}

/// Reads the task in `body`, optionally bound to `job_id`. For a successful
/// terminal response, rechecks the current inputs in `ws`, saves the result,
/// and returns the current review state. Moves terminal responses to replay.
///
/// # Errors
/// A missing or mismatched task, invalid saved result or workspace write can
/// fail before collection. A changed input digest returns a failed task status.
fn status(ws: &mut Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    let job = fit_task::expected_job(body)?;
    let mut result = fit_task::poll(id, job.as_ref())?;
    let progress = result
        .as_object_mut()
        .and_then(|value| value.remove("progress"));
    if result["status"] == "complete" {
        let job_id = JobIdentityId::new(result["job_id"].as_str().ok_or("missing job")?)
            .map_err(|e| e.to_string())?;
        let (_, instructions, listing, digest) = fit_assessment_inputs(ws, &job_id)?;
        if result["input_digest"].as_str() != Some(digest.as_str()) {
            result = json!({"status":"failed","error":"Job or candidate inputs changed during assessment; assess again"});
        } else if result["saved"].is_null() {
            result["assessment"]["source_coverage"] =
                fit_source_coverage(ws, &job_id, &listing, &instructions)?;
            result["assessment"]["qualification_coverage"] =
                json!(fit_task::qualification_coverage(&result["assessment"]));
            result["assessment"]["preference_coverage"] =
                json!(fit_task::preference_coverage(&result["assessment"]));
            result["assessment"]["requirement_coverage"] =
                json!(fit_task::requirement_coverage(&result["assessment"]));
            result["assessment"]["requirement_audit_incomplete"] = json!(
                fit_task::requirement_audit_incomplete(&result["assessment"])
            );
            if let Some(previous) = ws.fit_assessment(&job_id).map_err(|e| e.to_string())? {
                let previous: Value = serde_json::from_slice(&previous)
                    .map_err(|_| "Previous saved assessment is invalid; it was not replaced")?;
                if let Some(comparison) = fit_task::repeatability_comparison(&previous, &result) {
                    result["assessment"]["repeatability"] = comparison;
                }
                let (history, omitted) = fit_task::review_history(&previous)?;
                result["review_history"] = json!(history);
                result["review_history_omitted"] = json!(omitted);
            }
            ws.save_fit_assessment(&job_id, result.to_string().as_bytes())
                .map_err(|e| {
                    format!(
                        "Could not save assessment; retry after resolving the workspace error: {e}"
                    )
                })?;
            result["saved"] = json!(true);
        }
    }
    if result["status"] == "complete" {
        let job_id = JobIdentityId::new(result["job_id"].as_str().ok_or("missing job")?)
            .map_err(|e| e.to_string())?;
        let bytes = ws
            .fit_assessment(&job_id)
            .map_err(|e| e.to_string())?
            .ok_or("Saved assessment is unavailable")?;
        let saved: Value =
            serde_json::from_slice(&bytes).map_err(|_| "Stored assessment is invalid")?;
        if saved["assessment"] != result["assessment"]
            || saved["input_digest"] != result["input_digest"]
        {
            result = json!({"status":"failed","error":"The saved assessment changed; reopen the current assessment"});
        } else {
            result["user_review"] = saved["user_review"].clone();
            result["review_history"] = saved["review_history"].clone();
            result["review_history_omitted"] = saved["review_history_omitted"].clone();
            result["review_revision"] = json!(fit_review_revision(&saved));
        }
    }
    if let Some(progress) = progress {
        result["progress"] = progress;
    }
    if result["status"] != "running" {
        fit_task::complete(id, result.clone())?;
    }
    Ok(result)
}

/// Saves confirmed criterion decisions for the exact saved `id` and `revision`
/// in `body`. Returns the saved review and its updated revision.
///
/// # Errors
/// Rejects an unconfirmed, stale or invalid review and reports storage errors.
fn save_review(ws: &mut Workspace, body: &Value) -> Result<Value, RequestError> {
    if body["reviewed"] != true {
        return Err("Confirm that you reviewed the criteria".into());
    }
    let job_id = saved_job(body)?;
    let bytes = ws
        .fit_assessment(&job_id)
        .map_err(|e| e.to_string())?
        .ok_or("Saved assessment is unavailable")?;
    let mut saved: Value =
        serde_json::from_slice(&bytes).map_err(|_| "Stored assessment is invalid")?;
    let (_, _, _, digest) = fit_assessment_inputs(ws, &job_id)?;
    if saved["input_digest"].as_str() != Some(digest.as_str()) {
        return Err("The assessment is stale; assess the current job again".into());
    }
    if body["revision"].as_str() != Some(fit_review_revision(&saved).as_str()) {
        return Err("The assessment or review changed; reload it before saving".into());
    }
    let mut review = fit_task::reviewed_rubric(&saved["assessment"], &body["decisions"])?;
    review["reviewed_at"] = json!(now());
    saved["user_review"] = review.clone();
    ws.save_fit_assessment(&job_id, saved.to_string().as_bytes())
        .map_err(|e| e.to_string())?;
    Ok(json!({"user_review":review,"review_revision":fit_review_revision(&saved)}))
}

/// Discards a finished task or replay in `body` and returns a confirmation.
/// The task owner checks the optional `job_id` before changing state.
fn discard(body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    let job = fit_task::expected_job(body)?;
    fit_task::discard(id, job.as_ref())?;
    Ok(json!({"discarded":true}))
}

/// Writes assessment summaries for up to 20 requested job `ids`. With
/// `sort_revision`, returns consistent fit-sort inputs or an HTTP 409 when
/// that revision expired. The read uses a workspace snapshot.
///
/// # Errors
/// Returns an error for invalid IDs, a malformed revision or a failed snapshot.
fn reply_batch(stream: &mut impl Write, ws: &Workspace, body: &Value) -> Result<(), RequestError> {
    let ids = body["ids"]
        .as_array()
        .filter(|ids| ids.len() <= 20)
        .ok_or("Supply at most 20 job IDs")?
        .iter()
        .map(|id| {
            JobIdentityId::new(id.as_str().ok_or("Invalid job ID")?)
                .map_err(|error| error.to_string())
        })
        .collect::<Result<Vec<_>, _>>()?;
    if let Some(revision) = body.get("sort_revision") {
        let expected = match revision {
            Value::Null => None,
            Value::String(value) => {
                Some(Sha256Digest::new(value).map_err(|_| "Invalid fit sort revision")?)
            }
            _ => return Err("Invalid fit sort revision".into()),
        };
        if let Some(result) = fit_sort_batch(ws, &ids, expected.as_ref())? {
            json_reply(stream, "200 OK", result);
        } else {
            json_reply(
                stream,
                "409 Conflict",
                json!({"code":"fit_sort_changed", "error":"Saved assessment inputs changed. Sort again to check the current reviews."}),
            );
        }
    } else {
        let results = ws.read_snapshot(|ws| -> Result<_, RequestError> {
            Ok(fit_batch_summary(ws, &ids, &mut None))
        })?;
        json_reply(stream, "200 OK", json!({"results":results}));
    }
    Ok(())
}
