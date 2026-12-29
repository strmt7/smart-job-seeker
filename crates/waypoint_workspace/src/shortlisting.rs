//! Recheck saved selection eligibility in the transaction that changes its stage.

use super::{Store, Workspace, WorkspaceError};
use serde::Serialize;
use waypoint_domain::{ApplicationState, JobIdentityId, ObservationStatus};
use waypoint_store::{preparation::Batch, review_list::ReviewList};

pub enum ListingActivity {
    Active,
    Archived,
    Unavailable,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ShortlistStatus {
    Shortlisted,
    AlreadyShortlisted,
    Archived,
    Unavailable,
    Missing,
    OtherStage,
}

/// Returns Archived first for a saved archive flag, then Unavailable for a current closed or
/// unknown Jobicy observation, otherwise Active. Does not establish job existence or live
/// availability.
/// # Errors
/// Reports a stored visibility or observation read failure.
pub(super) fn listing_activity(
    store: &Store,
    id: &JobIdentityId,
) -> Result<ListingActivity, WorkspaceError> {
    if store
        .job_visibility(id)?
        .is_some_and(|visibility| visibility.archived)
    {
        return Ok(ListingActivity::Archived);
    }
    if store.jobicy_observation(id)?.is_some_and(|observation| {
        matches!(
            observation.status,
            ObservationStatus::Closed | ObservationStatus::Unknown
        )
    }) {
        return Ok(ListingActivity::Unavailable);
    }
    Ok(ListingActivity::Active)
}

impl Workspace {
    /// Return the preferred job if duplicate and delivery evidence is clear.
    pub fn preparation_owner(
        &self,
        id: &JobIdentityId,
    ) -> Result<Option<(JobIdentityId, waypoint_domain::Sha256Digest)>, WorkspaceError> {
        Ok(self.store.preparation_owner(id)?)
    }

    /// Look up the retained parent of a draft, regardless of tab state.
    pub fn preparation_for_draft(&self, draft: &str) -> Result<Option<String>, WorkspaceError> {
        Ok(self.store.preparation_for_draft(draft)?)
    }

    /// Return the current reviewed export linked to this batch draft.
    pub fn prepared_pdf(
        &self,
        draft: &str,
    ) -> Result<Option<waypoint_store::preparation::PreparedPdf>, WorkspaceError> {
        Ok(self.store.prepared_pdf(draft)?)
    }

    /// Resolve a PDF to its original job, regardless of which library view selected it.
    pub fn pdf_origin(
        &self,
        document: &str,
    ) -> Result<Option<waypoint_store::preparation::PdfOrigin>, WorkspaceError> {
        Ok(self.store.pdf_origin(document)?)
    }

    /// Record the PDF in the same writer transaction as the file and any receipt.
    pub fn record_job_pdf(
        &self,
        pdf: waypoint_store::preparation::PublishedPdf<'_>,
        batch: Option<(&str, &str, &str)>,
    ) -> Result<(), WorkspaceError> {
        Ok(self.store.record_job_pdf(pdf, batch)?)
    }

    /// Locate the most recent batch even when its original tab has closed.
    pub fn latest_preparation_id(&self) -> Result<Option<String>, WorkspaceError> {
        Ok(self.store.latest_preparation_id()?)
    }

    /// Load one command receipt or the unfinished document batch.
    pub fn preparation_batch(
        &self,
        request: Option<&str>,
    ) -> Result<Option<(i64, Batch)>, WorkspaceError> {
        Ok(self.store.preparation_batch(request)?)
    }

    /// Admit or advance a batch at the expected revision.
    pub fn save_preparation(&self, expected: i64, batch: &Batch) -> Result<bool, WorkspaceError> {
        Ok(self.store.save_preparation(expected, batch)?)
    }

    /// Read the private inspection list and the revision needed to edit it.
    pub fn review_list(&self) -> Result<(i64, ReviewList), WorkspaceError> {
        Ok(self.store.review_list()?)
    }

    /// Persist only if this is still the caller's list revision.
    pub fn replace_review_list(
        &self,
        expected: i64,
        list: &ReviewList,
    ) -> Result<bool, WorkspaceError> {
        Ok(self.store.replace_review_list(expected, list)?)
    }

    /// Returns Archived first for a saved archive flag, then Unavailable for a current closed or
    /// unknown Jobicy observation, otherwise Active. Does not establish job existence or live
    /// availability.
    /// # Errors
    /// Reports a stored visibility or observation read failure.
    pub fn listing_activity(&self, id: &JobIdentityId) -> Result<ListingActivity, WorkspaceError> {
        listing_activity(&self.store, id)
    }

    /// Record the outcome of every requested ID, in order. A storage failure
    /// rolls back the entire batch. Repeating a saved change returns its stage.
    pub fn shortlist_selection(
        &mut self,
        ids: &[JobIdentityId],
    ) -> Result<Vec<ShortlistStatus>, WorkspaceError> {
        self.store.atomic_write(|store| {
            ids.iter()
                .map(|id| {
                    let Some(job) = store.get_job(id)? else {
                        return Ok(ShortlistStatus::Missing);
                    };
                    Ok(match listing_activity(store, id)? {
                        ListingActivity::Archived => ShortlistStatus::Archived,
                        ListingActivity::Unavailable => ShortlistStatus::Unavailable,
                        ListingActivity::Active => match job.state {
                            ApplicationState::Discovered => {
                                Self::set_state_in_store(store, id, ApplicationState::Shortlisted)?;
                                ShortlistStatus::Shortlisted
                            }
                            ApplicationState::Shortlisted => ShortlistStatus::AlreadyShortlisted,
                            _ => ShortlistStatus::OtherStage,
                        },
                    })
                })
                .collect()
        })
    }
}
