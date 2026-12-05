//! Reversible local visibility for saved listings.
use crate::{Store, StoreError};
use rusqlite::{params, OptionalExtension, Row, TransactionBehavior};
use serde::Serialize;
use std::collections::HashMap;
use waypoint_domain::JobIdentityId;

/// Revisions travel as exact integers in the browser's JSON API.
pub const MAX_ARCHIVE_REVISION: u64 = (1 << 53) - 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct JobVisibility {
    pub archived: bool,
    pub archive_revision: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobVisibilityUpdate {
    Saved(JobVisibility),
    Missing,
    Stale,
    RevisionLimit,
}

impl JobVisibility {
    fn read(row: &Row<'_>, offset: usize) -> Result<Self, StoreError> {
        Ok(Self {
            archived: row.get(offset)?,
            archive_revision: row.get(offset + 1)?,
        })
    }
}

impl Store {
    /// Returns the retained archive flag and revision for the job, or None if no visibility row
    /// exists.
    /// # Errors
    /// Reports a database query or stored-row decoding failure.
    pub fn job_visibility(&self, job: &JobIdentityId) -> Result<Option<JobVisibility>, StoreError> {
        self.conn
            .query_row(
                "SELECT archived,archive_revision FROM job_visibility WHERE job_id=?1",
                [job.as_str()],
                |row| JobVisibility::read(row, 0),
            )
            .optional()
    }

    /// Jobs that have never changed visibility are absent and default to active.
    pub fn job_visibility_overrides(&self) -> Result<HashMap<String, JobVisibility>, StoreError> {
        let mut statement = self
            .conn
            .prepare("SELECT job_id,archived,archive_revision FROM job_visibility")?;
        let rows =
            statement.query_map([], |row| Ok((row.get(0)?, JobVisibility::read(row, 1)?)))?;
        rows.collect()
    }

    /// Apply a transition only to the observed revision. A restored job keeps
    /// its row so an earlier active revision cannot be replayed.
    pub fn set_job_visibility(
        &mut self,
        job: &JobIdentityId,
        archived: bool,
        observed_revision: u64,
    ) -> Result<JobVisibilityUpdate, StoreError> {
        let transaction = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let current = transaction
            .query_row(
                "SELECT COALESCE(visibility.archived,0),COALESCE(visibility.archive_revision,0)
                 FROM jobs LEFT JOIN job_visibility AS visibility ON visibility.job_id=jobs.id
                 WHERE jobs.id=?1",
                [job.as_str()],
                |row| JobVisibility::read(row, 0),
            )
            .optional()?;
        let Some(current) = current else {
            return Ok(JobVisibilityUpdate::Missing);
        };
        if current.archive_revision != observed_revision {
            return Ok(JobVisibilityUpdate::Stale);
        }
        if current.archived == archived {
            return Ok(JobVisibilityUpdate::Saved(current));
        }
        if current.archive_revision == MAX_ARCHIVE_REVISION {
            return Ok(JobVisibilityUpdate::RevisionLimit);
        }
        let archive_revision = current.archive_revision + 1;
        transaction.execute(
            "INSERT INTO job_visibility(job_id,archived,archive_revision) VALUES(?1,?2,?3)
             ON CONFLICT(job_id) DO UPDATE SET
               archived=excluded.archived,archive_revision=excluded.archive_revision",
            params![job.as_str(), archived, archive_revision],
        )?;
        transaction.commit()?;
        Ok(JobVisibilityUpdate::Saved(JobVisibility {
            archived,
            archive_revision,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{tests_support::job, MIGRATIONS};
    use rusqlite::Connection;
    use std::{sync::Barrier, time::Duration};
    use waypoint_domain::ApplicationState;

    fn saved(archived: bool, archive_revision: u64) -> JobVisibilityUpdate {
        JobVisibilityUpdate::Saved(JobVisibility {
            archived,
            archive_revision,
        })
    }

    #[test]
    fn existing_jobs_migrate_to_an_implicit_active_revision() {
        let connection = Connection::open_in_memory().unwrap();
        for migration in &MIGRATIONS[..57] {
            connection.execute_batch(migration).unwrap();
        }
        let mut legacy = Store {
            conn: connection,
            sealer: None,
        };
        let listing = job("pre-archive-fixture");
        legacy.upsert_job(&listing).unwrap();

        let mut migrated = Store::migrate(legacy.conn).unwrap();
        assert_eq!(
            migrated.get_job(&listing.id).unwrap(),
            Some(listing.clone())
        );
        assert!(migrated.job_visibility_overrides().unwrap().is_empty());
        assert_eq!(
            migrated.set_job_visibility(&listing.id, false, 0).unwrap(),
            saved(false, 0)
        );
        assert!(migrated.job_visibility_overrides().unwrap().is_empty());
        assert_eq!(
            migrated.set_job_visibility(&listing.id, true, 0).unwrap(),
            saved(true, 1)
        );
    }

    #[test]
    fn archive_survives_source_refresh_and_restore_does_not_reset_revision() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("archive.sqlite3");
        let mut listing = job("archived-fixture");
        listing.state = ApplicationState::Shortlisted;
        {
            let mut store = Store::open(&path).unwrap();
            store.upsert_job(&listing).unwrap();
            assert_eq!(
                store.set_job_visibility(&listing.id, true, 0).unwrap(),
                saved(true, 1)
            );
            assert_eq!(
                store.set_job_visibility(&listing.id, true, 1).unwrap(),
                saved(true, 1)
            );
            assert_eq!(
                store.set_job_visibility(&listing.id, true, 0).unwrap(),
                JobVisibilityUpdate::Stale
            );

            listing.title = "Fictional refreshed title".into();
            store
                .upsert_observed_job(&listing, Some("Fictional updated duties"))
                .unwrap();
            assert!(store
                .refresh_job_observation(&listing, "Fictional updated duties", 1_798_000_000)
                .unwrap());
            let other = job("new-fixture");
            store.upsert_job(&other).unwrap();
            let overrides = store.job_visibility_overrides().unwrap();
            assert_eq!(overrides.len(), 1);
            assert!(overrides[listing.id.as_str()].archived);
            assert!(!overrides.contains_key(other.id.as_str()));
            assert_eq!(
                store.get_job(&listing.id).unwrap().unwrap().state,
                ApplicationState::Shortlisted
            );
        }
        let mut reopened = Store::open(&path).unwrap();
        assert_eq!(
            reopened.set_job_visibility(&listing.id, false, 1).unwrap(),
            saved(false, 2)
        );
        assert_eq!(
            reopened.set_job_visibility(&listing.id, true, 0).unwrap(),
            JobVisibilityUpdate::Stale
        );
        drop(reopened);
        let reopened = Store::open(&path).unwrap();
        assert_eq!(
            reopened.job_visibility_overrides().unwrap()[listing.id.as_str()],
            JobVisibility {
                archived: false,
                archive_revision: 2,
            }
        );
    }

    #[test]
    fn competing_writers_can_spend_the_same_archive_revision_once() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("archive.sqlite3");
        let mut store = Store::open(&path).unwrap();
        let listing = job("competing-fixture");
        store.upsert_job(&listing).unwrap();
        let writers = [(); 2].map(|()| {
            let writer = Store::open_existing(&path, None).unwrap();
            writer.set_busy_timeout(Duration::from_secs(5)).unwrap();
            writer
        });
        let start = Barrier::new(2);
        let attempts = std::thread::scope(|scope| {
            let [first, second] = writers;
            let start = &start;
            let id = &listing.id;
            let write = |mut writer: Store| {
                start.wait();
                writer.set_job_visibility(id, true, 0).unwrap()
            };
            let first = scope.spawn(move || write(first));
            let second = scope.spawn(move || write(second));
            [first.join().unwrap(), second.join().unwrap()]
        });
        assert!(attempts.contains(&saved(true, 1)));
        assert!(attempts.contains(&JobVisibilityUpdate::Stale));
        assert_eq!(
            store.job_visibility_overrides().unwrap()[listing.id.as_str()],
            JobVisibility {
                archived: true,
                archive_revision: 1,
            }
        );
    }

    #[test]
    fn absent_jobs_and_exhausted_revisions_do_not_create_or_change_rows() {
        let mut store = Store::in_memory().unwrap();
        let listing = job("revision-limit-fixture");
        assert_eq!(
            store.set_job_visibility(&listing.id, true, 0).unwrap(),
            JobVisibilityUpdate::Missing
        );
        assert!(store.job_visibility_overrides().unwrap().is_empty());
        store.upsert_job(&listing).unwrap();
        store
            .conn
            .execute(
                "INSERT INTO job_visibility(job_id,archived,archive_revision) VALUES(?1,1,?2)",
                params![listing.id.as_str(), MAX_ARCHIVE_REVISION],
            )
            .unwrap();
        assert_eq!(
            store
                .set_job_visibility(&listing.id, false, MAX_ARCHIVE_REVISION)
                .unwrap(),
            JobVisibilityUpdate::RevisionLimit
        );
        assert_eq!(
            store
                .set_job_visibility(&listing.id, true, MAX_ARCHIVE_REVISION)
                .unwrap(),
            saved(true, MAX_ARCHIVE_REVISION)
        );
    }
}
