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
    pub fn save_history_snapshot(
        &self,
        job: &JobIdentityId,
        snapshot: &HistorySnapshot,
    ) -> Result<(), StoreError> {
        let transaction = self.conn.unchecked_transaction()?;
        let current: bool = transaction.query_row(
            "SELECT EXISTS(SELECT 1 FROM archive_history_snapshots WHERE job_id=?1 AND revision=?2)",
            params![job.as_str(), snapshot.revision.as_str()], |row| row.get(0),
        )?;
        if current {
            return transaction.commit();
        }
        transaction.execute(
            "INSERT INTO archive_history_snapshots(job_id,revision,entries) VALUES(?1,?2,?3)
             ON CONFLICT(job_id) DO UPDATE SET revision=excluded.revision, entries=excluded.entries",
            params![
                job.as_str(),
                snapshot.revision.as_str(),
                snapshot.entries.len()
            ],
        )?;
        transaction.execute(
            "DELETE FROM archive_history_entries WHERE job_id=?1",
            [job.as_str()],
        )?;
        {
            let mut add = transaction.prepare_cached(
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
        }
        transaction.commit()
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
        store.save_history_snapshot(job, &original).unwrap();
        let broken = HistorySnapshot::from_ordered(job, vec![entry("c"), entry("c")]);
        assert!(store.save_history_snapshot(job, &broken).is_err());
        assert_eq!(
            store
                .history_snapshot_page(job, &original.revision, 1, 50)
                .unwrap(),
            Some((2, vec![entry("a")]))
        );
        let updated = HistorySnapshot::from_ordered(job, vec![entry("c"), entry("b"), entry("a")]);
        store.save_history_snapshot(job, &updated).unwrap();
        store.save_history_snapshot(job, &updated).unwrap();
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
}
