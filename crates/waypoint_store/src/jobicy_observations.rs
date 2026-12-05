//! Retain Jobicy observations for the exact saved posting that was checked.
use crate::{Store, StoreError, StoredJob};
use rusqlite::{params, OptionalExtension, Row};
use serde::Serialize;
use std::collections::HashMap;
use waypoint_domain::{JobIdentityId, ObservationStatus};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct JobicyObservation {
    pub status: ObservationStatus,
    pub checked_at: i64,
}

pub struct JobicyObservationBinding<'a> {
    pub job: &'a JobIdentityId,
    pub listing_url: &'a str,
    pub status: ObservationStatus,
}

fn invalid(message: &'static str) -> StoreError {
    StoreError::ToSqlConversionFailure(Box::new(std::io::Error::other(message)))
}

impl Store {
    /// Return the selected listing first, then unchecked and older exact addresses.
    pub fn jobicy_check_candidates(
        &self,
        selected: &JobIdentityId,
    ) -> Result<Vec<(JobIdentityId, String)>, StoreError> {
        let mut query = self.conn.prepare_cached(
            "SELECT j.id, j.canonical_url FROM jobs j
             LEFT JOIN jobicy_observations o ON j.id=o.job_id AND j.canonical_url=o.listing_url
             WHERE j.source='jobicy' AND j.canonical_url IS NOT NULL
             ORDER BY j.id<>?1, o.checked_at, j.id",
        )?;
        let rows = query.query_map([selected.as_str()], |row| {
            Ok((Self::read_job_id(row, 0)?, row.get(1)?))
        })?;
        rows.collect()
    }

    /// Find saved Jobicy rows for this publisher ID. The observation flag
    /// establishes a feed import for jobs whose older ID contains an employer name.
    pub fn jobicy_posting_candidates(
        &self,
        posting: u64,
    ) -> Result<Vec<(StoredJob, bool)>, StoreError> {
        let mut query = self.conn.prepare_cached(
            "SELECT j.id,j.title,j.employer,j.location,j.state,j.canonical_url,j.content_hash,
                    j.first_seen,j.last_seen,j.remote,j.source,j.requisition_id,j.posted_at,
                    COALESCE(e.remote,0)
             FROM jobs j LEFT JOIN job_remote_evidence e
               ON e.job_id=j.id AND e.content_hash=j.content_hash AND e.needs_review=0
             WHERE j.source='jobicy' AND lower(trim(j.requisition_id))=?1",
        )?;
        let rows = query.query_map([posting.to_string()], |row| {
            Ok((Self::row_to_job(row)?, row.get::<_, bool>(13)?))
        })?;
        rows.collect()
    }

    /// Store the whole batch together and ignore a response for a superseded URL or time.
    pub fn record_jobicy_observations(
        &mut self,
        checked_at: &str,
        bindings: &[JobicyObservationBinding<'_>],
    ) -> Result<usize, StoreError> {
        let timestamp: Option<i64> =
            self.conn
                .query_row("SELECT unixepoch(?1)", [checked_at], |row| row.get(0))?;
        let timestamp = timestamp
            .filter(|time| *time > 0)
            .ok_or_else(|| invalid("Jobicy returned an invalid status check time"))?;
        self.atomic_write(|store| {
            let mut query = store.conn.prepare_cached(
                "INSERT INTO jobicy_observations(job_id,listing_url,checked_at,status)
                 SELECT id,canonical_url,?3,?4 FROM jobs
                 WHERE id=?1 AND source='jobicy' AND canonical_url=?2
                 ON CONFLICT(job_id) DO UPDATE SET listing_url=excluded.listing_url,
                   checked_at=excluded.checked_at,status=excluded.status
                 WHERE jobicy_observations.checked_at<excluded.checked_at",
            )?;
            let mut updated = 0;
            for binding in bindings {
                let status = match binding.status {
                    ObservationStatus::Open => "open",
                    ObservationStatus::Closed => "closed",
                    ObservationStatus::Unknown => "unknown",
                    ObservationStatus::Stale => return Err(invalid("Invalid Jobicy status")),
                };
                updated += query.execute(params![
                    binding.job.as_str(),
                    binding.listing_url,
                    timestamp,
                    status
                ])?;
            }
            Ok(updated)
        })
    }

    const CURRENT_JOBICY_OBSERVATIONS: &'static str =
        "SELECT o.job_id,o.checked_at,o.status FROM jobicy_observations o
         JOIN jobs j ON j.id=o.job_id AND j.source='jobicy' AND j.canonical_url=o.listing_url";

    /// Returns the observation for `job` only when its current source and listing address still
    /// match, otherwise None.
    /// # Errors
    /// Reports stored-row read or decoding failure.
    pub fn jobicy_observation(
        &self,
        job: &JobIdentityId,
    ) -> Result<Option<JobicyObservation>, StoreError> {
        self.conn
            .query_row(
                &format!("{} WHERE o.job_id=?1", Self::CURRENT_JOBICY_OBSERVATIONS),
                [job.as_str()],
                read_observation,
            )
            .optional()
    }

    /// Returns all observations that still match a saved Jobicy row, keyed by job identity.
    /// # Errors
    /// Reports stored-row read or decoding failure.
    pub fn jobicy_observations(&self) -> Result<HashMap<String, JobicyObservation>, StoreError> {
        let mut query = self.conn.prepare(Self::CURRENT_JOBICY_OBSERVATIONS)?;
        let rows = query.query_map([], |row| Ok((row.get(0)?, read_observation(row)?)))?;
        rows.collect()
    }
}

fn read_observation(row: &Row<'_>) -> Result<JobicyObservation, StoreError> {
    let status = match row.get_ref(2)?.as_str()? {
        "open" => ObservationStatus::Open,
        "closed" => ObservationStatus::Closed,
        "unknown" => ObservationStatus::Unknown,
        _ => return Err(invalid("Invalid stored Jobicy status")),
    };
    Ok(JobicyObservation {
        checked_at: row.get(1)?,
        status,
    })
}
