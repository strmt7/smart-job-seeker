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
}

impl HistorySnapshot {
    pub fn from_ordered(job: &JobIdentityId, entries: Vec<ArchivedAttempt>) -> Self {
        let order = serde_json::to_string(&(job, &entries)).expect("archive identities serialize");
        Self {
            revision: Sha256Digest::of(&order),
            entries,
        }
    }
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
            self.conn.execute(
                "INSERT INTO archive_history_snapshots(job_id,revision,entries) VALUES(?1,?2,?3)
                 ON CONFLICT(job_id) DO UPDATE SET revision=excluded.revision, entries=excluded.entries",
                params![job.as_str(), snapshot.revision.as_str(), snapshot.entries.len()],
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
            Ok(true)
        })
    }

    pub fn history_snapshot_page(
        &self,
        job: &JobIdentityId,
        revision: &Sha256Digest,
        start: usize,
        limit: usize,
    ) -> Result<Option<(usize, Vec<ArchivedAttempt>)>, StoreError> {
        self.read_snapshot(|| {
            let total: Option<usize> = self
                .conn
                .query_row(
                    "SELECT entries FROM archive_history_snapshots WHERE job_id=?1 AND revision=?2",
                    params![job.as_str(), revision.as_str()],
                    |row| row.get(0),
                )
                .optional()?;
            let Some(total) = total else {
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
            Ok(Some((total, entries)))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let original = HistorySnapshot::from_ordered(job, vec![entry("b"), entry("a")]);
        assert!(store.save_history_snapshot(job, &original, None).unwrap());
        let broken = HistorySnapshot::from_ordered(job, vec![entry("c"), entry("c")]);
        assert!(store
            .save_history_snapshot(job, &broken, Some(&original.revision))
            .is_err());
        assert_eq!(
            store
                .history_snapshot_page(job, &original.revision, 1, 50)
                .unwrap(),
            Some((2, vec![entry("a")]))
        );
        let updated = HistorySnapshot::from_ordered(job, vec![entry("c"), entry("b"), entry("a")]);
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
            Some((3, vec![entry("c"), entry("b")]))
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
        let original = HistorySnapshot::from_ordered(job, Vec::new());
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
