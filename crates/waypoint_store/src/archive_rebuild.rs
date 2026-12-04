//! Durable staged ordering for archives whose metadata spans several reads.
use super::{
    archive_history::{ArchivedAttempt, HistorySnapshot},
    Store, StoreError,
};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use waypoint_domain::{JobIdentityId, Sha256Digest};

pub const MAX_REBUILD_ENTRIES: usize = 131_072;
pub const MAX_REBUILD_BATCH: usize = 512;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct HistoryRebuildProgress {
    pub membership: Sha256Digest,
    pub baseline: Option<Sha256Digest>,
    pub last_id: String,
    pub scanned: usize,
    pub unreadable: usize,
    pub revision: Option<Sha256Digest>,
}

impl HistoryRebuildProgress {
    /// Returns whether this unfinished checkpoint can be used for the observed archive.
    pub fn can_continue(&self, membership: &Sha256Digest, baseline: Option<&Sha256Digest>) -> bool {
        &self.membership == membership
            && self.baseline.as_ref() == baseline
            && self.revision.is_none()
    }
}

#[derive(Deserialize, Serialize)]
pub struct HistoryRebuildRow {
    pub attempt_id: String,
    pub started_at: Option<i64>,
}

#[derive(Deserialize, Serialize)]
pub struct HistoryRebuildBatch {
    pub membership: Sha256Digest,
    pub baseline: Option<Sha256Digest>,
    pub observed: Option<HistoryRebuildProgress>,
    pub total: usize,
    pub unreadable_names: usize,
    pub rows: Vec<HistoryRebuildRow>,
}

impl Store {
    /// Reads the stored checkpoint or completion receipt for `job`.
    ///
    /// # Errors
    /// Returns an error when the record or its digests cannot be read.
    pub fn history_rebuild_progress(
        &self,
        job: &JobIdentityId,
    ) -> Result<Option<HistoryRebuildProgress>, StoreError> {
        let progress = self
            .conn
            .query_row(
                "SELECT membership,baseline,last_id,scanned,unreadable,revision
             FROM archive_history_rebuilds WHERE job_id=?1",
                [job.as_str()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, Option<String>>(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get::<_, Option<String>>(5)?,
                    ))
                },
            )
            .optional()?;
        let hash = |value| Sha256Digest::new(value).map_err(|_| StoreError::InvalidQuery);
        progress
            .map(
                |(membership, baseline, last_id, scanned, unreadable, revision)| {
                    Ok(HistoryRebuildProgress {
                        membership: hash(membership)?,
                        baseline: baseline.map(hash).transpose()?,
                        last_id,
                        scanned,
                        unreadable,
                        revision: revision.map(hash).transpose()?,
                    })
                },
            )
            .transpose()
    }

    /// Appends a bounded batch observed for `job` against the known order and
    /// checkpoint. Returns the new checkpoint, or `None` if another scan won.
    /// The completed order replaces the published order in the same transaction.
    ///
    /// # Errors
    /// Returns an error for an invalid batch or a failed database operation.
    pub fn apply_history_rebuild(
        &self,
        job: &JobIdentityId,
        batch: &HistoryRebuildBatch,
    ) -> Result<Option<HistoryRebuildProgress>, StoreError> {
        let continuing = batch
            .observed
            .as_ref()
            .filter(|previous| previous.can_continue(&batch.membership, batch.baseline.as_ref()));
        let previous_count = continuing.map_or(0, |previous| previous.scanned);
        let scanned = previous_count
            .checked_add(batch.rows.len())
            .ok_or(StoreError::InvalidQuery)?;
        let last = batch.rows.last().ok_or(StoreError::InvalidQuery)?;
        let prior_id = continuing.map(|previous| previous.last_id.as_str());
        if batch.total > MAX_REBUILD_ENTRIES
            || batch.rows.len() > MAX_REBUILD_BATCH
            || scanned > batch.total
            || prior_id.is_some_and(|id| id >= batch.rows[0].attempt_id.as_str())
            || batch
                .rows
                .windows(2)
                .any(|pair| pair[0].attempt_id >= pair[1].attempt_id)
        {
            return Err(StoreError::InvalidQuery);
        }
        let unreadable = continuing
            .map_or(batch.unreadable_names, |previous| previous.unreadable)
            .checked_add(
                batch
                    .rows
                    .iter()
                    .filter(|row| row.started_at.is_none())
                    .count(),
            )
            .ok_or(StoreError::InvalidQuery)?;

        self.write_transaction(|| {
            if self.history_snapshot_revision(job)? != batch.baseline
                || self.history_rebuild_progress(job)? != batch.observed
            {
                return Ok(None);
            }
            if continuing.is_none() {
                self.conn.execute("DELETE FROM archive_history_rebuilds WHERE job_id=?1", [job.as_str()])?;
            }
            self.conn.execute(
                "INSERT INTO archive_history_rebuilds(job_id,membership,baseline,last_id,scanned,unreadable)
                 VALUES(?1,?2,?3,?4,?5,?6)
                 ON CONFLICT(job_id) DO UPDATE SET last_id=excluded.last_id, scanned=excluded.scanned,
                   unreadable=excluded.unreadable",
                params![job.as_str(), batch.membership.as_str(), batch.baseline.as_ref().map(Sha256Digest::as_str),
                    last.attempt_id, scanned, unreadable],
            )?;
            {
                let mut insert = self.conn.prepare_cached(
                    "INSERT INTO archive_history_staged_entries(job_id,attempt_id,started_at) VALUES(?1,?2,?3)",
                )?;
                for row in &batch.rows {
                    if let Some(started_at) = row.started_at {
                        insert.execute(params![job.as_str(), row.attempt_id, started_at])?;
                    }
                }
            }
            let revision = if scanned == batch.total {
                Some(self.publish_history_rebuild(job, unreadable)?)
            } else {
                None
            };
            Ok(Some(HistoryRebuildProgress {
                membership: batch.membership.clone(), baseline: batch.baseline.clone(),
                last_id: last.attempt_id.clone(), scanned, unreadable, revision,
            }))
        })
    }

    fn publish_history_rebuild(
        &self,
        job: &JobIdentityId,
        unreadable: usize,
    ) -> Result<Sha256Digest, StoreError> {
        let mut query = self.conn.prepare_cached(
            "SELECT started_at,attempt_id FROM archive_history_staged_entries
             WHERE job_id=?1 ORDER BY started_at DESC, attempt_id DESC",
        )?;
        let entries = query
            .query_map([job.as_str()], |row| {
                Ok(ArchivedAttempt {
                    started_at: row.get(0)?,
                    attempt_id: row.get(1)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let order = HistorySnapshot::from_ordered(job, entries, unreadable);
        if self.history_snapshot_revision(job)?.as_ref() != Some(&order.revision) {
            self.replace_history_snapshot(job, &order)?;
        }
        self.conn.execute(
            "UPDATE archive_history_rebuilds SET revision=?2 WHERE job_id=?1",
            params![job.as_str(), order.revision.as_str()],
        )?;
        self.conn.execute(
            "DELETE FROM archive_history_staged_entries WHERE job_id=?1",
            [job.as_str()],
        )?;
        Ok(order.revision)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_late_batch_cannot_replace_newer_progress_or_publish_an_older_set() {
        let mut store = Store::in_memory().unwrap();
        let listing = crate::tests_support::job("rebuilding-history");
        store.upsert_job(&listing).unwrap();
        let job = &listing.id;
        let old_order = HistorySnapshot::from_ordered(job, Vec::new(), 0);
        assert!(store.save_history_snapshot(job, &old_order, None).unwrap());
        let batch = |membership: &str, observed, id: &str, readable: bool| HistoryRebuildBatch {
            membership: Sha256Digest::of(membership),
            baseline: Some(old_order.revision.clone()),
            observed,
            total: 2,
            unreadable_names: 0,
            rows: vec![HistoryRebuildRow {
                attempt_id: id.into(),
                started_at: readable.then_some(10),
            }],
        };

        let first = store
            .apply_history_rebuild(job, &batch("earlier", None, "a", true))
            .unwrap()
            .unwrap();
        assert!(store
            .apply_history_rebuild(job, &batch("earlier", None, "a", true))
            .unwrap()
            .is_none());
        assert_eq!(
            store.history_snapshot_revision(job).unwrap(),
            Some(old_order.revision.clone())
        );
        let replacement = store
            .apply_history_rebuild(job, &batch("later", Some(first.clone()), "b", false))
            .unwrap()
            .unwrap();
        assert!(store
            .apply_history_rebuild(job, &batch("earlier", Some(first), "c", true))
            .unwrap()
            .is_none());
        let finished = store
            .apply_history_rebuild(job, &batch("later", Some(replacement), "c", true))
            .unwrap()
            .unwrap();

        let revision = finished.revision.as_ref().unwrap();
        let published = store
            .history_snapshot_page(job, revision, 0, 10)
            .unwrap()
            .unwrap();
        assert_eq!(
            published.entries,
            [ArchivedAttempt {
                started_at: 10,
                attempt_id: "c".into()
            }]
        );
        assert_eq!(published.unreadable, 1);
        assert_eq!(store.history_rebuild_progress(job).unwrap(), Some(finished));
        assert!(store
            .history_snapshot_page(job, &old_order.revision, 0, 10)
            .unwrap()
            .is_none());
    }
}
