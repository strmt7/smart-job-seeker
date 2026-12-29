//! Saved-job stage, visibility and manual-review HTTP mutations.
use crate::{
    active_form_review_reasons, json_reply, manual_job, now, request_error::RequestError,
    ReviewSession,
};
use serde_json::{json, Value};
use std::{collections::HashSet, io::Write};
use waypoint_domain::JobIdentityId;
use waypoint_store::job_visibility::{JobVisibilityUpdate, MAX_ARCHIVE_REVISION};
use waypoint_workspace::{ShortlistStatus, Workspace};

type Reply = (&'static str, Value);

/// Handles one saved-job mutation or manual-review read at `path`.
/// Returns None for unrelated paths, otherwise writes the original HTTP status
/// and JSON body. The active review remains authoritative for protected reasons.
/// # Errors
/// Returns validation, workspace and active-review failures unchanged.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &mut Workspace,
    session: &Option<ReviewSession>,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let result = match path {
        "/api/jobs/add" => manual_job::add(ws, body, now()).map(ok),
        "/api/jobs/visibility" => visibility(ws, body),
        "/api/shortlist" => shortlist(ws, body),
        "/api/jobs/shortlist-selection" => shortlist_selection(ws, body),
        "/api/jobs/review-list/save" => crate::review_list::save(ws, body).map(ok),
        "/api/jobs/review-list/advance" => {
            if session.as_ref().is_some_and(|active| {
                body["id"] == active.job_id.as_str() && body["task"] == active.inspection_task_id
            }) {
                crate::review_list::advance(ws, body).map(ok)
            } else {
                // A duplicate acknowledgement after close may only reread.
                crate::review_list::read(ws).map(ok)
            }
        }
        "/api/review" => review(ws, session, body),
        "/api/review/reasons" => reasons(ws, body),
        "/api/review/resolve" => resolve(ws, session, body),
        _ => return None,
    };
    Some(result.map(|(status, value)| json_reply(stream, status, value)))
}

/// Wraps a successful JSON payload in its existing HTTP status.
fn ok(value: Value) -> Reply {
    ("200 OK", value)
}

/// Parses the saved job identity in `body` with the route's original missing message.
fn job_id(body: &Value, missing: &'static str) -> Result<JobIdentityId, RequestError> {
    JobIdentityId::new(body["id"].as_str().ok_or(missing)?)
        .map_err(|error| error.to_string().into())
}

/// Reads the expected nonnegative manual-review revision from the request.
fn review_revision(body: &Value) -> Result<i64, RequestError> {
    Ok(body["revision"]
        .as_i64()
        .filter(|value| *value >= 0)
        .ok_or("missing or invalid review revision")?)
}

/// Saves the requested archive choice at the observed visibility revision.
/// Returns the saved visibility or the existing conflict response.
/// # Errors
/// Rejects missing identity, invalid archive choice/revision or store failure.
fn visibility(ws: &mut Workspace, body: &Value) -> Result<Reply, RequestError> {
    let job = job_id(body, "Missing job ID")?;
    let archived = body["archived"].as_bool().ok_or("Missing archive choice")?;
    let revision = body["archive_revision"]
        .as_u64()
        .filter(|revision| *revision <= MAX_ARCHIVE_REVISION)
        .ok_or("Invalid archive revision")?;
    Ok(match ws.set_job_visibility(&job, archived, revision)? {
        JobVisibilityUpdate::Saved(visibility) => ok(json!(visibility)),
        JobVisibilityUpdate::Missing => return Err("Job not found".into()),
        JobVisibilityUpdate::Stale => (
            "409 Conflict",
            json!({"error":"Saved job visibility changed. Refresh saved jobs and try again."}),
        ),
        JobVisibilityUpdate::RevisionLimit => (
            "409 Conflict",
            json!({"error":"This job has reached its visibility revision limit."}),
        ),
    })
}

/// Shortlists the exact selected saved job, preserving idempotent success.
/// Returns a conflict for archived, closed or unverified roles.
/// # Errors
/// Rejects invalid identity, missing job, unsupported stage or workspace failure.
fn shortlist(ws: &mut Workspace, body: &Value) -> Result<Reply, RequestError> {
    let id = job_id(body, "missing id")?;
    let outcome = ws
        .shortlist_selection(&[id])?
        .pop()
        .ok_or("Shortlist result unavailable")?;
    Ok(match outcome {
        ShortlistStatus::Shortlisted | ShortlistStatus::AlreadyShortlisted => {
            ok(json!({"ok":true}))
        }
        ShortlistStatus::Archived | ShortlistStatus::Unavailable => {
            let error = if outcome == ShortlistStatus::Archived {
                "Restore the archived job before shortlisting it."
            } else {
                "Check the closed or unverified posting before shortlisting it."
            };
            (
                "409 Conflict",
                json!({"code":"shortlist_inactive","error":error}),
            )
        }
        ShortlistStatus::Missing => return Err("Job not found".into()),
        ShortlistStatus::OtherStage => return Err("Only discovered jobs can be shortlisted".into()),
    })
}

/// Shortlists up to fifty distinct saved IDs and returns per-job outcomes in
/// the original selection order, including skipped or unavailable rows.
/// # Errors
/// Rejects invalid count, identity, duplicate IDs or workspace failure.
fn shortlist_selection(ws: &mut Workspace, body: &Value) -> Result<Reply, RequestError> {
    let requested = body["ids"].as_array().ok_or("Missing selected job IDs")?;
    if !(1..=50).contains(&requested.len()) {
        return Err("Choose between 1 and 50 saved jobs per shortlist request".into());
    }
    let mut ids = Vec::with_capacity(requested.len());
    let mut seen = HashSet::with_capacity(requested.len());
    for value in requested {
        let id = value
            .as_str()
            .filter(|id| id.encode_utf16().count() <= 200)
            .ok_or("Invalid selected job ID")?;
        if !seen.insert(id) {
            return Err("Selected job IDs must be distinct".into());
        }
        ids.push(JobIdentityId::new(id).map_err(|error| error.to_string())?);
    }
    let statuses = ws.shortlist_selection(&ids)?;
    let jobs: Vec<_> = ids
        .into_iter()
        .zip(statuses)
        .map(|(id, status)| json!({"id":id,"status":status}))
        .collect();
    Ok(ok(json!({"jobs":jobs})))
}

/// Marks manual review or clears the exact current revision of all reasons.
/// Returns whether the saved review state changed.
/// # Errors
/// Rejects invalid identity/status/revision or protected active review reasons.
fn review(
    ws: &mut Workspace,
    session: &Option<ReviewSession>,
    body: &Value,
) -> Result<Reply, RequestError> {
    let id = job_id(body, "missing id")?;
    let required = body["required"].as_bool().ok_or("missing review status")?;
    let changed = if required {
        ws.mark_manual_review(&id, "Manual review requested", now())
            .map_err(|error| error.to_string())?;
        true
    } else {
        let revision = review_revision(body)?;
        if !active_form_review_reasons(&id, session)?.is_empty() {
            return Err(
                "Finish or close the active application review before clearing all review reasons"
                    .into(),
            );
        }
        ws.clear_manual_review_if_current(&id, revision)
            .map_err(|error| error.to_string())?
    };
    Ok(ok(json!({"ok":true,"changed":changed})))
}

/// Returns the current saved manual-review reasons for one job identity.
fn reasons(ws: &Workspace, body: &Value) -> Result<Reply, RequestError> {
    let id = job_id(body, "missing id")?;
    let reasons = ws
        .manual_review_reasons(&id)
        .map_err(|error| error.to_string())?;
    Ok(ok(json!({"reasons":reasons})))
}

/// Clears one exact reviewed reason at its observed revision.
/// Returns whether it was removed, without clearing any other reason.
/// # Errors
/// Rejects invalid identity/reason/revision or a protected active review reason.
fn resolve(
    ws: &mut Workspace,
    session: &Option<ReviewSession>,
    body: &Value,
) -> Result<Reply, RequestError> {
    let id = job_id(body, "missing id")?;
    let reason = body["reason"]
        .as_str()
        .filter(|value| !value.is_empty())
        .ok_or("missing review reason")?;
    let revision = review_revision(body)?;
    if active_form_review_reasons(&id, session)?
        .iter()
        .any(|active| active == reason)
    {
        return Err(
            "Finish or close the active application review before clearing its pending reason"
                .into(),
        );
    }
    let removed = ws
        .clear_manual_review_reason(&id, reason, revision)
        .map_err(|error| error.to_string())?;
    Ok(ok(json!({"removed":removed})))
}
