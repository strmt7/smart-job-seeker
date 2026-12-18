//! Reopen the current form review with the saved job, profile and file names it uses.
use crate::{
    form_preview::ReviewMode, request_error::RequestError, workspace_read::document_entries,
    ReviewSession,
};
use serde_json::{json, Value};
use waypoint_applications::driver::PageLink;
use waypoint_domain::Sha256Digest;
use waypoint_workspace::Workspace;

impl ReviewSession {
    /// A navigation starts a new selection unless a verified automatic
    /// addition still binds the earlier controls and their answers.
    pub(crate) fn requires_field_selection(&self) -> bool {
        self.rescan.as_ref().map_or_else(
            || self.navigation_task_id.is_some(),
            |guard| guard.requires_selection(),
        )
    }
}

/// Page observations returned with a completed inspection or navigation.
pub(super) struct CompletedReviewPage {
    pub screenshot: Option<String>,
    pub links: Vec<PageLink>,
    pub other_links: Vec<PageLink>,
    pub other_links_available: bool,
    pub inference: Option<Value>,
}

impl CompletedReviewPage {
    /// Projects the active `review` and its page observations into the
    /// browser's completed response. `expires_in_seconds` is the remaining lease.
    pub(super) fn response(self, review: &ReviewSession, expires_in_seconds: u64) -> Value {
        json!({
            "status": "complete",
            "review_mode": review.preview.review_mode(),
            "fields": review.preview.fields_for_review(),
            "model_review_selectors": review.preview.model_review_selectors,
            "repeated_label_selectors": review.preview.repeated_label_selectors(),
            "suggestions": review.preview.suggestions,
            "manual_review": review.preview.manual_review,
            "session_id": review.id,
            "origin": review.preview.schema.origin,
            "expires_in_seconds": expires_in_seconds,
            "visible": review.visible,
            "source_route": review.listing_binding.as_ref().is_some_and(|binding| binding.source_route),
            "fill_attempted": review.fill_attempted,
            "requires_selection": review.requires_field_selection(),
            "screenshot": self.screenshot,
            "links": self.links.iter().map(|link| &link.url).collect::<Vec<_>>(),
            "application_links": self.links,
            "other_links": self.other_links,
            "other_links_available": self.other_links_available,
            "inference": self.inference,
        })
    }
}

/// Reads the exact active `session` in `request` against one `workspace` snapshot.
/// Returns the task IDs, role, profile and PDFs for reviewable file fields.
/// Includes the unreadable count when that library read reports unavailable records.
/// A changed or inactive role keeps its review context with preparation withheld.
///
/// # Errors
/// Returns a request error for an expired or mismatched session, a missing
/// saved job or a workspace read that cannot be completed.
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
        let mode = session.preview.review_mode();
        let profile = if mode != ReviewMode::InspectAgain
            && crate::form_review_current(ws,&job,&session.url,session.listing_binding.as_ref())? {
            let candidate: Value = ws.candidate_profile()?
                .map(|raw| serde_json::from_str(&raw))
                .transpose()
                .map_err(|_| "Stored profile is invalid")?
                .unwrap_or_else(|| json!({}));
            (Sha256Digest::of(&candidate.to_string()) == session.profile_digest).then_some(candidate)
        } else {
            None
        };
        let current = profile.is_some();
        let needs_documents = current && session.preview.schema.fields.iter()
            .any(|field| session.preview.is_reviewable_file_field(field));
        let (documents, unreadable) = if needs_documents {
            let library = ws.document_library()?;
            let documents = document_entries(library.documents.into_iter().filter(|document| {
                document.name.rsplit_once('.').is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("pdf"))
            }));
            (documents, library.unreadable)
        } else {
            (Vec::new(), 0)
        };
        let mut context = json!({
            "session_id": session.id,
            "inspection_task_id": session.inspection_task_id,
            "navigation_task_id": session.navigation_task_id,
            "job": {"id": job.id, "title": job.title, "employer": job.employer},
            "review_mode": if current { mode } else { ReviewMode::InspectAgain },
            "profile": profile.unwrap_or_else(|| json!({})),
            "documents": documents,
            "review_only_reason": (!current).then_some(crate::form_preview::CHANGED_INFORMATIONAL_PREVIEW),
        });
        if unreadable > 0 {
            context["unreadable_documents"] = json!(unreadable);
        }
        Ok(context)
    })
}
