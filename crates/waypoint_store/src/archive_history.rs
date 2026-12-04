//! A rebuildable page order. The application archive owns each attempt's evidence.
use super::{Store, StoreError};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use waypoint_domain::{JobIdentityId, Sha256Digest};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchivedAttempt {
    pub started_at: i64,
    pub attempt_id: String,
}

#[derive(Serialize, Deserialize)]
pub struct HistorySnapshot {
    pub revision: Sha256Digest,
    pub entries: Vec<ArchivedAttempt>,
    pub unreadable: usize,
}

impl HistorySnapshot {
    /// Builds a revision for `job` from the exact readable order and known gap count.
    /// Retains the saved revision format for orders from archives with no gaps.
    pub fn from_ordered(
        job: &JobIdentityId,
        entries: Vec<ArchivedAttempt>,
        unreadable: usize,
    ) -> Self {
        let order = if unreadable == 0 {
            serde_json::to_string(&(job, &entries))
        } else {
            serde_json::to_string(&(job, &entries, unreadable))
        }
        .expect("archive identities serialize");
        Self {
            revision: Sha256Digest::of(&order),
            entries,
            unreadable,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct HistorySlice {
    pub total: usize,
    pub unreadable: usize,
    pub entries: Vec<ArchivedAttempt>,
}

impl Store {
    /// Reads the published history order for `job`, if one exists.
    ///
    /// # Errors
    /// Returns a store error if the query fails or the saved revision is invalid.
    pub fn history_snapshot_revision(
        &self,
        job: &JobIdentityId,
    ) -> Result<Option<Sha256Digest>, StoreError> {
        let revision: Option<String> = self
            .conn
            .query_row(
                "SELECT revision FROM archive_history_snapshots WHERE job_id=?1",
                [job.as_str()],
                |row| row.get(0),
            )
            .optional()?;
        revision
            .map(|value| Sha256Digest::new(value).map_err(|_| StoreError::InvalidQuery))
            .transpose()
    }

    /// Publishes `snapshot` against the order observed before scanning `job`.
    /// Pass `None` as `baseline` if no order was published then. Returns true
    /// when the order is accepted or already exists and false when it has been
    /// replaced by a competing scan. A confirmed unchanged order needs no writer.
    ///
    /// # Errors
    /// Returns a store error if the writer cannot be reserved or the order
    /// cannot be read or saved. A failed replacement leaves the old order intact.
    pub fn save_history_snapshot(
        &self,
        job: &JobIdentityId,
        snapshot: &HistorySnapshot,
        baseline: Option<&Sha256Digest>,
    ) -> Result<bool, StoreError> {
        if baseline == Some(&snapshot.revision)
            && self.history_snapshot_revision(job)?.as_ref() == baseline
        {
            return Ok(true);
        }
        self.write_transaction(|| {
            let current = self.history_snapshot_revision(job)?;
            if current.as_ref() == Some(&snapshot.revision) {
                return Ok(true);
            }
            if current.as_ref() != baseline {
                return Ok(false);
            }
            self.replace_history_snapshot(job, snapshot)?;
            Ok(true)
        })
    }

    /// Replaces the order after the caller validates the baseline and reserves the writer.
    pub(super) fn replace_history_snapshot(
        &self,
        job: &JobIdentityId,
        snapshot: &HistorySnapshot,
    ) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT INTO archive_history_snapshots(job_id,revision,entries,unreadable) VALUES(?1,?2,?3,?4)
             ON CONFLICT(job_id) DO UPDATE SET revision=excluded.revision,
               entries=excluded.entries, unreadable=excluded.unreadable",
            params![job.as_str(), snapshot.revision.as_str(), snapshot.entries.len(), snapshot.unreadable],
        )?;
        self.conn.execute(
            "DELETE FROM archive_history_entries WHERE job_id=?1",
            [job.as_str()],
        )?;
        let mut add = self.conn.prepare_cached(
            "INSERT INTO archive_history_entries(job_id,position,attempt_id,started_at) VALUES(?1,?2,?3,?4)",
        )?;
        for (position, entry) in snapshot.entries.iter().enumerate() {
            add.execute(params![
                job.as_str(),
                position,
                entry.attempt_id,
                entry.started_at
            ])?;
        }
        Ok(())
    }

    /// Reads up to `limit` saved entries from `start` and the scan's coverage.
    /// Returns `None` when `job` has no published order with `revision`.
    ///
    /// # Errors
    /// Returns a store error on query failure or an inconsistent saved order.
    pub fn history_snapshot_page(
        &self,
        job: &JobIdentityId,
        revision: &Sha256Digest,
        start: usize,
        limit: usize,
    ) -> Result<Option<HistorySlice>, StoreError> {
        self.read_snapshot(|| {
            let coverage: Option<(usize, usize)> = self
                .conn
                .query_row(
                    "SELECT entries,unreadable FROM archive_history_snapshots WHERE job_id=?1 AND revision=?2",
                    params![job.as_str(), revision.as_str()],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?;
            let Some((total, unreadable)) = coverage else {
                return Ok(None);
            };
            let mut query = self.conn.prepare_cached(
                "SELECT started_at,attempt_id FROM archive_history_entries
                 WHERE job_id=?1 AND position>=?2 ORDER BY position LIMIT ?3",
            )?;
            let entries = query
                .query_map(params![job.as_str(), start, limit], |row| {
                    Ok(ArchivedAttempt {
                        started_at: row.get(0)?,
                        attempt_id: row.get(1)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            if entries.len() != limit.min(total.saturating_sub(start)) {
                return Err(StoreError::InvalidQuery);
            }
            Ok(Some(HistorySlice { total, unreadable, entries }))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_orders_reopen_with_their_original_revision_after_migration() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        connection.execute_batch("PRAGMA foreign_keys=ON").unwrap();
        for migration in &crate::MIGRATIONS[..70] {
            connection.execute_batch(migration).unwrap();
        }
        let job = JobIdentityId::new("legacy-history").unwrap();
        let entries = vec![ArchivedAttempt {
            started_at: 5,
            attempt_id: "old-attempt".into(),
        }];
        let revision = Sha256Digest::of(&serde_json::to_string(&(&job, &entries)).unwrap());
        connection.execute(
            "INSERT INTO jobs(id,title,employer,location,state) VALUES(?1,'Role','Example','','\"discovered\"')",
            [job.as_str()],
        ).unwrap();
        connection
            .execute(
                "INSERT INTO archive_history_snapshots(job_id,revision,entries) VALUES(?1,?2,1)",
                params![job.as_str(), revision.as_str()],
            )
            .unwrap();
        connection.execute(
            "INSERT INTO archive_history_entries(job_id,position,attempt_id,started_at) VALUES(?1,0,'old-attempt',5)",
            [job.as_str()],
        ).unwrap();

        let store = Store::migrate(connection).unwrap();
        let page = store
            .history_snapshot_page(&job, &revision, 0, 1)
            .unwrap()
            .unwrap();
        assert_eq!(page.total, 1);
        assert_eq!(page.unreadable, 0);
        assert_eq!(page.entries, entries);
        assert_eq!(
            HistorySnapshot::from_ordered(&job, entries, 0).revision,
            revision
        );
    }

    #[test]
    fn replacing_an_order_is_atomic_and_old_revisions_expire_together() {
        let mut store = Store::in_memory().unwrap();
        let listing = crate::tests_support::job("history-job");
        store.upsert_job(&listing).unwrap();
        let job = &listing.id;
        let entry = |id: &str| ArchivedAttempt {
            started_at: 5,
            attempt_id: id.into(),
        };
        let original = HistorySnapshot::from_ordered(job, vec![entry("b"), entry("a")], 0);
        assert!(store.save_history_snapshot(job, &original, None).unwrap());
        let broken = HistorySnapshot::from_ordered(job, vec![entry("c"), entry("c")], 1);
        assert!(store
            .save_history_snapshot(job, &broken, Some(&original.revision))
            .is_err());
        assert_eq!(
            store
                .history_snapshot_page(job, &original.revision, 1, 50)
                .unwrap(),
            Some(HistorySlice {
                total: 2,
                unreadable: 0,
                entries: vec![entry("a")]
            })
        );
        let updated =
            HistorySnapshot::from_ordered(job, vec![entry("c"), entry("b"), entry("a")], 1);
        assert!(store
            .save_history_snapshot(job, &updated, Some(&original.revision))
            .unwrap());
        assert!(store.save_history_snapshot(job, &updated, None).unwrap());
        assert!(!store.save_history_snapshot(job, &original, None).unwrap());
        assert!(store
            .history_snapshot_page(job, &original.revision, 0, 50)
            .unwrap()
            .is_none());
        assert_eq!(
            store
                .history_snapshot_page(job, &updated.revision, 0, 2)
                .unwrap(),
            Some(HistorySlice {
                total: 3,
                unreadable: 1,
                entries: vec![entry("c"), entry("b")]
            })
        );
    }

    #[test]
    fn an_unchanged_order_does_not_wait_for_a_competing_writer() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("archive-history.sqlite");
        let mut store = Store::open(&path).unwrap();
        store.set_busy_timeout(std::time::Duration::ZERO).unwrap();
        let listing = crate::tests_support::job("contended-history-job");
        store.upsert_job(&listing).unwrap();
        let job = &listing.id;
        let original = HistorySnapshot::from_ordered(job, Vec::new(), 0);
        assert!(store.save_history_snapshot(job, &original, None).unwrap());

        let writer = Store::open_existing_nowait(&path, None).unwrap();
        let lock = rusqlite::Transaction::new_unchecked(
            &writer.conn,
            rusqlite::TransactionBehavior::Immediate,
        )
        .unwrap();
        assert!(store
            .save_history_snapshot(job, &original, Some(&original.revision))
            .unwrap());
        let changed = HistorySnapshot::from_ordered(
            job,
            vec![ArchivedAttempt {
                started_at: 10,
                attempt_id: "newly-saved".into(),
            }],
            0,
        );
        let error = store
            .save_history_snapshot(job, &changed, Some(&original.revision))
            .unwrap_err();
        assert!(crate::is_database_busy(&error));
        assert_eq!(
            store.history_snapshot_revision(job).unwrap(),
            Some(original.revision)
        );
        lock.rollback().unwrap();
    }
}
