//! A selected posting can be checked without importing its board.
use crate::{Workspace, WorkspaceError};
use waypoint_connectors::greenhouse_pay::Listing;
use waypoint_domain::{compensation::GreenhousePay, JobIdentityId};
use waypoint_store::{greenhouse_pay::PayObservation, StoredJob};

pub struct Check {
    job: StoredJob,
    request: String,
    listing: Listing,
    endpoint: String,
}

/// Returns whether `job` has a recognized Greenhouse listing address. Does not establish that
/// compensation evidence exists.
pub fn supported(job: &StoredJob) -> bool {
    job.canonical_url
        .as_deref()
        .and_then(|url| Listing::from_saved(&job.source, url))
        .is_some()
}

impl Workspace {
    /// Plans a permitted public posting request and reserves `request` against the supplied saved
    /// job. Returns None if the saved binding no longer matches; does not fetch.
    /// # Errors
    /// Rejects unsupported listing, unavailable request plan or failed reservation.
    pub fn begin_greenhouse_pay(
        &self,
        job: StoredJob,
        request: String,
    ) -> Result<Option<Check>, WorkspaceError> {
        let listing = job
            .canonical_url
            .as_deref()
            .and_then(|url| Listing::from_saved(&job.source, url))
            .ok_or_else(|| {
                WorkspaceError::PublicSource(
                    "No supported Greenhouse posting address is saved for this job".into(),
                )
            })?;
        let endpoint = listing
            .endpoint(&self.registry)
            .map_err(|e| WorkspaceError::PublicSource(e.to_string()))?;
        if !self.store.reserve_greenhouse_pay(&job, &request)? {
            return Ok(None);
        }
        Ok(Some(Check {
            job,
            request,
            listing,
            endpoint,
        }))
    }

    /// Stores `pay` at `checked_at` Unix seconds for the reserved check. Returns false if the
    /// request or saved posting binding is no longer current.
    /// # Errors
    /// Reports serialization or persistence failure.
    pub fn record_greenhouse_pay(
        &self,
        check: &Check,
        checked_at: i64,
        pay: &GreenhousePay,
    ) -> Result<bool, WorkspaceError> {
        Ok(self
            .store
            .record_greenhouse_pay(&check.job, &check.request, checked_at, pay)?)
    }

    /// Returns the stored compensation observation for `id` only while its saved posting binding
    /// matches, otherwise None.
    /// # Errors
    /// Reports stored-row read or decoding failure.
    pub fn greenhouse_pay(
        &self,
        id: &JobIdentityId,
    ) -> Result<Option<PayObservation>, WorkspaceError> {
        Ok(self.store.greenhouse_pay(id)?)
    }
}

impl Check {
    /// Returns whether `job` matches the exact saved posting bound to this check.
    pub fn covers_saved_listing(&self, job: &StoredJob) -> bool {
        let bound = &self.job;
        job.id == bound.id
            && job.source == bound.source
            && job.canonical_url == bound.canonical_url
            && job.content_hash == bound.content_hash
            && job.title == bound.title
            && job.employer == bound.employer
    }

    /// Fetches the planned public posting response and parses its compensation evidence; does not
    /// persist it.
    /// # Errors
    /// Reports fetch or posting response validation failure.
    pub fn fetch(&self) -> Result<GreenhousePay, String> {
        let body = crate::public_discovery::get_greenhouse_pay(&self.endpoint)?;
        self.parse(&body)
    }

    /// Parses response bytes against the bound listing, title and employer, without fetching or
    /// writing.
    /// # Errors
    /// Reports invalid or mismatched posting response.
    pub fn parse(&self, bytes: &[u8]) -> Result<GreenhousePay, String> {
        self.listing
            .parse(bytes, &self.job.title, &self.job.employer)
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use waypoint_domain::ApplicationState;

    #[test]
    fn newer_checks_win_and_only_the_current_listing_can_reopen_pay() {
        let dir = tempfile::tempdir().unwrap();
        let mut first = Workspace::open(dir.path()).unwrap();
        let id = JobIdentityId::new("posting-47").unwrap();
        let mut job = StoredJob {
            id: id.clone(),
            title: "Staff engineer".into(),
            employer: "Example".into(),
            location: String::new(),
            state: ApplicationState::Shortlisted,
            canonical_url: Some("https://job-boards.greenhouse.io/example/jobs/47".into()),
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: true,
            source: "greenhouse".into(),
            requisition_id: None,
            posted_at: None,
        };
        first.import_job(job.clone()).unwrap();
        let check = |ws: &Workspace, j: &StoredJob, ticket: &str| {
            ws.begin_greenhouse_pay(j.clone(), ticket.into())
                .unwrap()
                .unwrap()
        };
        let slow = check(&first, &job, "earlier");
        let fast = check(&first, &job, "later");
        let raw=br#"{"id":47,"title":"Staff engineer","company_name":"Example","absolute_url":"https://job-boards.greenhouse.io/example/jobs/47","pay_input_ranges":[{"title":"On Target Earnings","min_cents":8500055,"currency_type":"USD"}]}"#;
        let pay = fast.parse(raw).unwrap();
        assert!(first.record_greenhouse_pay(&fast, 100, &pay).unwrap());
        assert!(!first
            .record_greenhouse_pay(&slow, 101, &GreenhousePay::default())
            .unwrap());
        let pending = check(&first, &job, "during-outage");
        assert!(pending.parse(br#"{"error":"unavailable"}"#).is_err());
        assert_eq!(first.greenhouse_pay(&id).unwrap().unwrap().pay, pay);
        assert!(pending.covers_saved_listing(&job));
        job.content_hash = Some("new content".into());
        first.import_job(job.clone()).unwrap();
        assert!(!pending.covers_saved_listing(&job));
        assert!(!first.record_greenhouse_pay(&pending, 102, &pay).unwrap());
        assert!(first.greenhouse_pay(&id).unwrap().is_none());
        let revised = check(&first, &job, "updated");
        assert!(first
            .record_greenhouse_pay(&revised, 103, &GreenhousePay::default())
            .unwrap());
        drop(first);
        let mut reopened = Workspace::open(dir.path()).unwrap();
        let observation = reopened.greenhouse_pay(&id).unwrap().unwrap();
        assert_eq!(observation.pay, GreenhousePay::default());
        assert_eq!(observation.checked_at, 103);
        assert_eq!(
            reopened.job(&id).unwrap().unwrap().state,
            ApplicationState::Shortlisted
        );
        let stale = job.clone();
        job.title = "Engineering director".into();
        reopened.import_job(job).unwrap();
        assert!(reopened.greenhouse_pay(&id).unwrap().is_none());
        assert!(reopened
            .begin_greenhouse_pay(stale, "stale".into())
            .unwrap()
            .is_none());
        assert!(!reopened.record_greenhouse_pay(&revised, 104, &pay).unwrap());
    }
}
