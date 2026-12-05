//! Collect status for saved Jobicy listings and retain their application history.
use crate::{Workspace, WorkspaceError};
use std::collections::{BTreeSet, HashMap};
use waypoint_connectors::jobicy_status::{self, Report, BATCH_LIMIT};
use waypoint_domain::JobIdentityId;
use waypoint_store::{
    jobicy_observations::{JobicyObservation, JobicyObservationBinding},
    StoredJob,
};

pub use crate::public_discovery::JobicyResponseError;

struct Binding {
    job: JobIdentityId,
    listing_url: String,
    posting: u64,
}

pub struct Check {
    bindings: Vec<Binding>,
    postings: BTreeSet<u64>,
    url: String,
}

/// Returns whether `job` has the Jobicy source and a recognized listing address. Does not
/// establish that the listing is still open.
pub fn supported(job: &StoredJob) -> bool {
    job.source == "jobicy"
        && job
            .canonical_url
            .as_deref()
            .and_then(jobicy_status::listing_id)
            .is_some()
}

impl Workspace {
    /// Keep a selected listing first and recheck the oldest observations first.
    /// A single request carries only public posting IDs, in a bounded batch.
    pub fn plan_jobicy_check(&self, selected: &JobIdentityId) -> Result<Check, WorkspaceError> {
        let mut bindings: Vec<_> = self
            .store
            .jobicy_check_candidates(selected)?
            .into_iter()
            .filter_map(|(job, listing_url)| {
                let posting = jobicy_status::listing_id(&listing_url)?;
                Some(Binding {
                    job,
                    listing_url,
                    posting,
                })
            })
            .collect();
        if !bindings.iter().any(|binding| &binding.job == selected) {
            return Err(WorkspaceError::PublicSource(
                "No supported Jobicy listing is saved for this job".into(),
            ));
        }
        let mut postings = BTreeSet::new();
        bindings.retain(|binding| {
            if postings.len() < BATCH_LIMIT {
                postings.insert(binding.posting);
                true
            } else {
                postings.contains(&binding.posting)
            }
        });
        let url = jobicy_status::plan(&self.registry, &postings)
            .map_err(|error| WorkspaceError::PublicSource(error.to_string()))?;
        Ok(Check {
            bindings,
            postings,
            url,
        })
    }

    /// Attempts to reserve a status fetch at `now` Unix seconds under the persisted quota. Returns
    /// false if it is not yet due; does not fetch.
    /// # Errors
    /// Reports a reservation read or write failure.
    pub fn reserve_jobicy_status_fetch(&mut self, now: i64) -> Result<bool, WorkspaceError> {
        Ok(self.store.reserve_jobicy_status_fetch(now)?)
    }

    /// Extends the shared Jobicy request deferral to `retry_at` Unix seconds if later than the
    /// saved deferral.
    /// # Errors
    /// Reports a persistence failure.
    pub fn defer_jobicy_requests(&self, retry_at: i64) -> Result<(), WorkspaceError> {
        Ok(self.store.defer_jobicy_requests(retry_at)?)
    }

    /// Returns the retained observations keyed by saved job identity, restricted to currently
    /// matching listing addresses.
    /// # Errors
    /// Reports stored-row read or decoding failure.
    pub fn jobicy_observations(
        &self,
    ) -> Result<HashMap<String, JobicyObservation>, WorkspaceError> {
        Ok(self.store.jobicy_observations()?)
    }

    /// Returns the retained observation for `id` only when its saved listing address still
    /// matches; None means no matching observation.
    /// # Errors
    /// Reports stored-row read or decoding failure.
    pub fn jobicy_observation(
        &self,
        id: &JobIdentityId,
    ) -> Result<Option<JobicyObservation>, WorkspaceError> {
        Ok(self.store.jobicy_observation(id)?)
    }

    /// Records `report` for the exact posting set in `check`. Returns the number of saved bindings
    /// updated; stale URLs or check times are ignored.
    /// # Errors
    /// Rejects a different posting set, invalid report time or persistence failure.
    pub fn record_jobicy_check(
        &mut self,
        check: &Check,
        report: &Report,
    ) -> Result<usize, WorkspaceError> {
        if !report.statuses.keys().eq(&check.postings) {
            return Err(WorkspaceError::PublicSource(
                "Jobicy returned a different set of posting IDs".into(),
            ));
        }
        let bindings: Vec<_> = check
            .bindings
            .iter()
            .map(|binding| JobicyObservationBinding {
                job: &binding.job,
                listing_url: &binding.listing_url,
                status: report.statuses[&binding.posting],
            })
            .collect();
        Ok(self
            .store
            .record_jobicy_observations(&report.checked_at, &bindings)?)
    }
}

impl Check {
    /// Returns whether this batch covers the current address of the saved `job`.
    pub fn covers_saved_listing(&self, job: &StoredJob) -> bool {
        supported(job)
            && self.bindings.iter().any(|binding| {
                binding.job == job.id
                    && Some(binding.listing_url.as_str()) == job.canonical_url.as_deref()
            })
    }

    /// Returns the number of saved listing bindings in this check, not the number of distinct
    /// publisher posting IDs.
    pub fn listing_count(&self) -> usize {
        self.bindings.len()
    }

    /// Fetches the public status report for this planned batch and parses it; does not persist
    /// observations.
    /// # Errors
    /// Reports fetch failure or an invalid or incomplete report.
    pub fn fetch(&self) -> Result<Report, JobicyResponseError> {
        let response = crate::public_discovery::get_jobicy_status(&self.url)?;
        self.parse(&response.body)
    }

    /// Parses the supplied response bytes against this batch’s exact posting ID set, without a
    /// fetch or write.
    /// # Errors
    /// Reports invalid response bytes or a mismatched posting set.
    pub fn parse(&self, bytes: &[u8]) -> Result<Report, JobicyResponseError> {
        jobicy_status::parse(bytes, &self.postings).map_err(|_| {
            JobicyResponseError::new("Jobicy's report did not cover all requested listings")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use waypoint_domain::{ApplicationState, ObservationStatus};

    #[test]
    fn late_or_moved_status_responses_cannot_replace_the_current_observation() {
        let mut ws = Workspace::in_memory().unwrap();
        let id = JobIdentityId::new("fixture").unwrap();
        let mut job = StoredJob {
            id: id.clone(),
            title: "Fictional role".into(),
            employer: "Fixture".into(),
            location: String::new(),
            state: ApplicationState::Discovered,
            canonical_url: Some("https://jobicy.com/jobs/17-fictional".into()),
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: true,
            source: "jobicy".into(),
            requisition_id: Some("900".into()),
            posted_at: None,
        };
        ws.import_manual_job(job.clone(), None).unwrap();
        let check = ws.plan_jobicy_check(&id).unwrap();
        assert_eq!(check.postings, BTreeSet::from([17]));
        let report = |time: &str, status, posting| Report {
            checked_at: time.into(),
            statuses: [(posting, status)].into(),
        };
        assert_eq!(
            ws.record_jobicy_check(
                &check,
                &report("2026-12-02T07:32:11Z", ObservationStatus::Closed, 17)
            )
            .unwrap(),
            1
        );
        assert_eq!(
            ws.record_jobicy_check(
                &check,
                &report("2026-12-02T07:20:00Z", ObservationStatus::Open, 17)
            )
            .unwrap(),
            0
        );
        assert_eq!(
            ws.jobicy_observations().unwrap()[id.as_str()].status,
            ObservationStatus::Closed
        );
        assert!(ws
            .record_jobicy_check(&check, &report("invalidT00Z", ObservationStatus::Open, 17))
            .is_err());
        assert!(ws
            .record_jobicy_check(
                &check,
                &report("2026-12-02T07:40:00Z", ObservationStatus::Open, 18)
            )
            .is_err());
        job.canonical_url = Some("https://jobicy.com/jobs/17-renamed".into());
        ws.store.upsert_job(&job).unwrap();
        assert_eq!(
            ws.record_jobicy_check(
                &check,
                &report("2026-12-02T07:40:00Z", ObservationStatus::Closed, 17)
            )
            .unwrap(),
            0
        );
        assert!(ws.jobicy_observations().unwrap().is_empty());
        let current = ws.plan_jobicy_check(&id).unwrap();
        assert_eq!(
            ws.record_jobicy_check(
                &current,
                &report("2026-12-02T07:40:01Z", ObservationStatus::Open, 17)
            )
            .unwrap(),
            1
        );
        assert_eq!(
            ws.jobicy_observations().unwrap()[id.as_str()].status,
            ObservationStatus::Open
        );

        job.canonical_url = Some("https://jobicy.com/jobs/17-fictional".into());
        ws.store.upsert_job(&job).unwrap();
        assert_eq!(
            ws.record_jobicy_check(
                &check,
                &report("2026-12-02T07:38:00Z", ObservationStatus::Closed, 17),
            )
            .unwrap(),
            0
        );
        assert!(ws.jobicy_observations().unwrap().is_empty());
        let current = ws.plan_jobicy_check(&id).unwrap();
        assert_eq!(
            ws.record_jobicy_check(
                &current,
                &report("2026-12-02T08:40:01Z", ObservationStatus::Unknown, 17),
            )
            .unwrap(),
            1
        );
        assert_eq!(
            ws.jobicy_observations().unwrap()[id.as_str()].status,
            ObservationStatus::Unknown
        );
    }

    #[test]
    fn saved_copies_share_the_provider_check_without_displacing_a_posting() {
        let mut ws = Workspace::in_memory().unwrap();
        let selected = JobIdentityId::new("role-001-first").unwrap();
        for (number, slug) in (1..=101)
            .map(|number| (number, "first"))
            .chain([(1, "second")])
        {
            let job = StoredJob {
                id: JobIdentityId::new(format!("role-{number:03}-{slug}")).unwrap(),
                title: format!("Fictional role {number}"),
                employer: "Fixture".into(),
                location: String::new(),
                state: ApplicationState::Discovered,
                canonical_url: Some(format!("https://jobicy.com/jobs/{number}-{slug}")),
                content_hash: None,
                first_seen: None,
                last_seen: None,
                remote: true,
                source: "jobicy".into(),
                requisition_id: None,
                posted_at: None,
            };
            ws.import_job(job).unwrap();
        }
        let check = ws.plan_jobicy_check(&selected).unwrap();
        assert_eq!(check.postings, (1..=100).collect());
        assert_eq!(check.listing_count(), 101);
        let report = Report {
            checked_at: "2026-12-02T07:40:01Z".into(),
            statuses: (1..=100)
                .map(|number| (number, ObservationStatus::Open))
                .collect(),
        };
        assert_eq!(ws.record_jobicy_check(&check, &report).unwrap(), 101);
        assert_eq!(ws.jobicy_observations().unwrap().len(), 101);
        let next = ws.plan_jobicy_check(&selected).unwrap();
        assert_eq!(next.bindings[0].job, selected);
        assert_eq!(next.bindings[1].posting, 101);
        assert!(next.postings.contains(&101));
        assert!(!next.postings.contains(&100));
        assert_eq!(next.listing_count(), 101);
    }
}
