//! HTTP routes for starting, collecting and reviewing saved-job assessments.

use crate::fit_input::{
    fit_assessment_inputs, fit_assessment_inputs_in_snapshot, load_fit_profile, FitAssessmentInputs,
};
use crate::{
    campaign_constraints, fit_batch_summary, fit_review_revision, fit_sort_batch, fit_task,
    json_reply, model_preferences, now, random_id, read_fit, request_error::RequestError,
};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_domain::{ApplicationState, JobIdentityId, ObservationStatus, Sha256Digest};
use waypoint_workspace::{ListingActivity, RankedEntry, Workspace};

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

/// Starts an assessment for the saved `id` in `body` using the reviewed
/// inputs in `ws` and the selected local runtime. Returns the task ID or,
/// for `automatic` or selected `batch` requests, a reason that the saved job
/// was skipped. Selected batches check availability with the saved inputs.
///
/// # Errors
/// Returns an error if the job, candidate inputs or runtime cannot be prepared.
fn start(
    ws: &Workspace,
    body: &Value,
    #[cfg(test)] readiness_fixture: Option<std::net::SocketAddr>,
) -> Result<Value, RequestError> {
    let job_id = saved_job(body)?;
    let automatic = match body.get("automatic") {
        Some(value) => value.as_bool().ok_or("Invalid assessment mode")?,
        None => false,
    };
    if automatic {
        let skipped = ws.read_snapshot(|ws| automatic_skip(ws, &job_id, &load_fit_profile(ws)?))?;
        if let Some(reason) = skipped {
            return Ok(json!({"status":"skipped","reason":reason}));
        }
    }
    let inputs = if body["batch"] == true {
        ws.read_snapshot(|ws| -> Result<_, RequestError> {
            if !matches!(ws.listing_activity(&job_id)?, ListingActivity::Active)
                || ws.job(&job_id)?.is_none()
            {
                return Ok(None);
            }
            let (inputs, _) = fit_assessment_inputs_in_snapshot(ws, &job_id, false)?;
            Ok(Some(inputs))
        })?
    } else {
        Some(fit_assessment_inputs(ws, &job_id)?)
    };
    let Some(FitAssessmentInputs {
        pool,
        instructions,
        listing,
        digest,
    }) = inputs
    else {
        return Ok(json!({"status":"skipped","reason":"inactive_job"}));
    };
    if pool.facts.is_empty() && instructions.trim().is_empty() {
        return Err("Add reviewed qualifications or search instructions first".into());
    }
    let task_id = random_id()?;
    let verification_text = listing.verification_text();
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
            model_text: listing.excerpt,
            verification_text,
        },
    )?;
    Ok(json!({"task_id":task_id}))
}

/// Checks `job_id` and the saved `profile` for an automatic assessment in
/// `ws`. Returns a skip reason when automatic work is off, or the exact role
/// is absent, excluded, archived, unavailable or beyond preparation.
fn automatic_skip(
    ws: &Workspace,
    job_id: &JobIdentityId,
    profile: &Value,
) -> Result<Option<&'static str>, RequestError> {
    if profile["auto_assess_ai"] == "off" {
        return Ok(Some("disabled"));
    }
    let constraints = campaign_constraints(profile)?;
    let Some(RankedEntry::Eligible(row)) = ws.ranked_job(job_id, &constraints, &[], now())? else {
        return Ok(Some("inactive_job"));
    };
    let eligible_stage = matches!(
        row.job.state,
        ApplicationState::Discovered | ApplicationState::Shortlisted | ApplicationState::Prepared
    );
    let archived = ws.job_visibility(job_id)?.is_some_and(|item| item.archived);
    let unavailable = ws.jobicy_observation(job_id)?.is_some_and(|item| {
        matches!(
            item.status,
            ObservationStatus::Closed | ObservationStatus::Unknown
        )
    });
    Ok((!eligible_stage || archived || unavailable).then_some("inactive_job"))
}

/// Requests cancellation for the task in `body`, optionally bound to `job_id`.
/// Returns the owner’s stopping or finished status.
fn cancel(body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("Missing assessment task")?;
    let job = fit_task::expected_job(body)?;
    Ok(fit_task::cancel(id, job.as_ref())?)
}

/// Reads the task in `body`, optionally bound to `job_id`. Publishes a new
/// result under a writer reservation in `ws`, or reopens its saved review
/// in a read snapshot. Moves terminal responses to replay after the transaction.
///
/// # Errors
/// A missing or mismatched task, invalid saved result or workspace write can
/// fail before collection. A changed input digest returns a failed task status.
fn status(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    let job = fit_task::expected_job(body)?;
    let mut result = fit_task::poll(id, job.as_ref())?;
    let progress = result
        .as_object_mut()
        .and_then(|value| value.remove("progress"));
    if result["status"] == "complete" {
        let job_id = JobIdentityId::new(result["job_id"].as_str().ok_or("missing job")?)
            .map_err(|e| e.to_string())?;
        let first_save = result["saved"].is_null();
        let collect = |ws: &Workspace| collect_assessment(ws, &job_id, result, first_save);
        result = if first_save {
            ws.write_transaction(collect)?
        } else {
            ws.read_snapshot(collect)?
        };
    }
    if let Some(progress) = progress {
        result["progress"] = progress;
    }
    if result["status"] != "running" {
        fit_task::complete(id, result.clone())?;
    }
    Ok(result)
}

/// Validates `result` against the current `job_id` inputs and projects its
/// saved review. A first save requires the caller's writer reservation so the
/// input check, previous review and fit revision all use the same transaction.
fn collect_assessment(
    ws: &Workspace,
    job_id: &JobIdentityId,
    mut result: Value,
    first_save: bool,
) -> Result<Value, RequestError> {
    let (inputs, source_coverage) = fit_assessment_inputs_in_snapshot(ws, job_id, first_save)?;
    if result["input_digest"].as_str() != Some(inputs.digest.as_str()) {
        return Ok(
            json!({"status":"failed","error":"Job or candidate inputs changed during assessment; assess again"}),
        );
    }
    if let Some(coverage) = source_coverage {
        result["assessment"]["source_coverage"] = coverage;
        result["assessment"]["qualification_coverage"] =
            json!(fit_task::qualification_coverage(&result["assessment"]));
        result["assessment"]["preference_coverage"] =
            json!(fit_task::preference_coverage(&result["assessment"]));
        result["assessment"]["requirement_coverage"] =
            json!(fit_task::requirement_coverage(&result["assessment"]));
        result["assessment"]["requirement_audit_incomplete"] = json!(
            fit_task::requirement_audit_incomplete(&result["assessment"])
        );
        if let Some(previous) = ws.fit_assessment(job_id)? {
            let previous: Value = serde_json::from_slice(&previous)
                .map_err(|_| "Previous saved assessment is invalid; it was not replaced")?;
            if let Some(comparison) = fit_task::repeatability_comparison(&previous, &result) {
                result["assessment"]["repeatability"] = comparison;
            }
            let (history, omitted) = fit_task::review_history(&previous)?;
            result["review_history"] = json!(history);
            result["review_history_omitted"] = json!(omitted);
        }
        ws.save_fit_assessment_in_transaction(job_id, result.to_string().as_bytes())
            .map_err(|error| {
                RequestError::workspace(
                    "Could not save assessment; retry after resolving the workspace error",
                    error,
                )
            })?;
        result["saved"] = json!(true);
    }
    let bytes = ws
        .fit_assessment(job_id)?
        .ok_or("Saved assessment is unavailable")?;
    let saved: Value =
        serde_json::from_slice(&bytes).map_err(|_| "Stored assessment is invalid")?;
    if saved["assessment"] != result["assessment"]
        || saved["input_digest"] != result["input_digest"]
    {
        return Ok(
            json!({"status":"failed","error":"The saved assessment changed; reopen the current assessment"}),
        );
    }
    result["user_review"] = saved["user_review"].clone();
    result["review_history"] = saved["review_history"].clone();
    result["review_history_omitted"] = saved["review_history_omitted"].clone();
    result["review_revision"] = json!(fit_review_revision(&saved));
    Ok(result)
}

/// Saves confirmed criterion decisions for the exact saved `id` and `revision`
/// in `body` under one workspace writer reservation. Returns the saved review
/// and its updated revision.
///
/// # Errors
/// Rejects an unconfirmed, stale or invalid review, or a failed workspace write.
fn save_review(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    if body["reviewed"] != true {
        return Err("Confirm that you reviewed the criteria".into());
    }
    let job_id = saved_job(body)?;
    ws.write_transaction(|ws| {
        let bytes = ws
            .fit_assessment(&job_id)?
            .ok_or("Saved assessment is unavailable")?;
        let mut saved: Value =
            serde_json::from_slice(&bytes).map_err(|_| "Stored assessment is invalid")?;
        let (inputs, _) = fit_assessment_inputs_in_snapshot(ws, &job_id, false)?;
        if saved["input_digest"].as_str() != Some(inputs.digest.as_str()) {
            return Err("The assessment is stale; assess the current job again".into());
        }
        if body["revision"].as_str() != Some(fit_review_revision(&saved).as_str()) {
            return Err("The assessment or review changed; reload it before saving".into());
        }
        let mut review = fit_task::reviewed_rubric(&saved["assessment"], &body["decisions"])?;
        review["reviewed_at"] = json!(now());
        saved["user_review"] = review.clone();
        ws.save_fit_assessment_in_transaction(&job_id, saved.to_string().as_bytes())?;
        Ok(json!({"user_review":review,"review_revision":fit_review_revision(&saved)}))
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selected_fit_batch_skips_missing_archived_and_unverified_roles() {
        let mut ws = Workspace::in_memory().unwrap();
        let job = crate::manual_job::add(
            &mut ws,
            &json!({"url":"https://jobicy.com/jobs/17-fictional","title":"Fictional role","employer":"Fictional employer"}),
            1,
        )
        .unwrap();
        let id = saved_job(&job).unwrap();
        let batch = json!({"id":id,"batch":true});
        let skipped = json!({"status":"skipped","reason":"inactive_job"});
        assert!(start(&ws, &batch, None)
            .unwrap_err()
            .to_string()
            .contains("Add reviewed qualifications"));
        assert_eq!(
            start(&ws, &json!({"id":"missing-role","batch":true}), None).unwrap(),
            skipped
        );
        ws.set_job_visibility(&id, true, 0).unwrap();
        assert_eq!(start(&ws, &batch, None).unwrap(), skipped);
        ws.set_job_visibility(&id, false, 1).unwrap();
        let check = ws.plan_jobicy_check(&id).unwrap();
        ws.record_jobicy_check(
            &check,
            &waypoint_connectors::jobicy_status::Report {
                checked_at: "2026-12-04T16:30:00Z".into(),
                statuses: [(17, ObservationStatus::Unknown)].into(),
            },
        )
        .unwrap();
        assert_eq!(start(&ws, &batch, None).unwrap(), skipped);
        assert!(start(&ws, &json!({"id":id}), None)
            .unwrap_err()
            .to_string()
            .contains("Add reviewed qualifications"));
    }

    #[test]
    fn automatic_fit_admission_uses_current_workspace_settings_and_visibility() {
        let mut ws = Workspace::in_memory().unwrap();
        let added = crate::manual_job::add(
            &mut ws,
            &json!({"url":"https://example.test/fictional","title":"Fictional role","employer":"Fictional employer"}),
            1,
        )
        .unwrap();
        let id = saved_job(&added).unwrap();
        let automatic = json!({"id":id,"automatic":true});
        assert_eq!(automatic_skip(&ws, &id, &json!({})).unwrap(), None);

        ws.save_candidate_profile(r#"{"auto_assess_ai":"off"}"#)
            .unwrap();
        assert_eq!(
            start(&ws, &automatic, None).unwrap(),
            json!({"status":"skipped","reason":"disabled"})
        );
        ws.save_candidate_profile(r#"{"auto_assess_ai":"on"}"#)
            .unwrap();
        ws.set_job_visibility(&id, true, 0).unwrap();
        assert_eq!(
            start(&ws, &automatic, None).unwrap(),
            json!({"status":"skipped","reason":"inactive_job"})
        );
        let manual = json!({"id":id});
        assert!(start(&ws, &manual, None)
            .unwrap_err()
            .to_string()
            .contains("Add reviewed qualifications"));

        ws.set_job_visibility(&id, false, 1).unwrap();
        ws.set_state(&id, ApplicationState::ExternalAttested)
            .unwrap();
        assert_eq!(
            start(&ws, &automatic, None).unwrap(),
            json!({"status":"skipped","reason":"inactive_job"})
        );
    }
}
