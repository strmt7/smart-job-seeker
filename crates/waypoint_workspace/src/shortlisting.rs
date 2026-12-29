//! Recheck saved selection eligibility in the transaction that changes its stage.

use super::{Store, Workspace, WorkspaceError};
use serde::Serialize;
use waypoint_domain::{ApplicationState, JobIdentityId, ObservationStatus};
use waypoint_store::review_list::ReviewList;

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
