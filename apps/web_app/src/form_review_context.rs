//! Reopen the current form review with the saved job, profile and file names it uses.
use crate::{
    request_error::RequestError,
    workspace_read::{document_entries, review_queue_status, ReviewQueueStatus},
    ReviewSession,
};
use serde_json::{json, Value};
use waypoint_domain::Sha256Digest;
use waypoint_workspace::Workspace;

/// Reads the exact active `session` in `request` against one `workspace` snapshot.
/// Returns the saved role, candidate profile and PDFs available for preparation.
/// A changed or inactive role keeps its review context with preparation withheld.
pub(super) fn read(
    workspace: &Workspace,
    session: Option<&ReviewSession>,
    request: &Value,
) -> Result<Value, RequestError> {
    let id = request["session_id"]
        .as_str()
        .ok_or("Missing review session")?;
    let job_id = request["job_id"].as_str().ok_or("Missing saved job")?;
    let session = session
        .filter(|session| {
            session.id == id
                && session.job_id.as_str() == job_id
                && session.created.elapsed() <= session.ttl
        })
        .ok_or("This form review expired or belongs to a different job")?;
    workspace.read_snapshot(|ws| {
        let job = ws.job(&session.job_id)?.ok_or("The job is no longer saved")?;
        let profile: Value = ws.candidate_profile()?
            .map(|raw| serde_json::from_str(&raw))
            .transpose()
            .map_err(|_| "Stored profile is invalid")?
            .unwrap_or_else(|| json!({}));
        let current = review_queue_status(ws, &job)? == ReviewQueueStatus::Ready
            && crate::form_destination_current(ws,&job,&session.url,session.listing_binding.as_ref())?
            && Sha256Digest::of(&profile.to_string()) == session.profile_digest;
        let documents = if current {
            document_entries(ws.documents()?.into_iter().filter(|document| {
                document.name.rsplit_once('.').is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("pdf"))
            }))
        } else {
            Vec::new()
        };
        Ok(json!({
            "session_id": session.id,
            "job": {"id": job.id, "title": job.title, "employer": job.employer},
            "profile": if current { profile } else {json!({})},
            "documents": documents,
            "review_only_reason": (!current).then_some(crate::form_preview::CHANGED_INFORMATIONAL_PREVIEW),
        }))
    })
}
