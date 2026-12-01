use waypoint_domain::Sha256Digest;
use waypoint_store::StoredJob;
use waypoint_workspace::{Workspace, WorkspaceError};

/// The saved listing associated with a browser check or form review.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SavedListingBinding {
    pub(crate) listing_url: String,
    pub(crate) source: String,
    pub(crate) source_route: bool,
    revision: Sha256Digest,
}

impl SavedListingBinding {
    pub(crate) fn capture(
        job: &StoredJob,
        description: Option<&str>,
        source_route: bool,
    ) -> Result<Self, &'static str> {
        Ok(Self {
            listing_url: job.canonical_url.clone().ok_or("Job has no URL")?,
            source: job.source.clone(),
            source_route,
            revision: listing_revision(job, description),
        })
    }

    pub(crate) fn matches(&self, job: &StoredJob, description: Option<&str>) -> bool {
        self.revision == listing_revision(job, description)
    }

    pub(crate) fn matches_destination(
        &self,
        workspace: &Workspace,
        job: &StoredJob,
        checked_url: &str,
    ) -> Result<bool, WorkspaceError> {
        let destination_matches = if self.source_route {
            workspace.job_application_route(&job.id)?.as_deref() == Some(checked_url)
        } else {
            job.canonical_url.as_deref() == Some(checked_url)
        };
        if !destination_matches {
            return Ok(false);
        }
        let description = workspace.job_description(&job.id)?;
        Ok(self.matches(job, description.as_deref()))
    }
}

fn listing_revision(job: &StoredJob, description: Option<&str>) -> Sha256Digest {
    let listing = serde_json::json!({
        "job_id": job.id, "source": job.source, "url": job.canonical_url,
        "requisition": job.requisition_id, "title": job.title, "employer": job.employer,
        "location": job.location, "remote": job.remote, "posted_at": job.posted_at,
        "content_hash": job.content_hash, "description": description,
    });
    Sha256Digest::of(&listing.to_string())
}
