//! Explicit manual-review queue, independent of submission state.
use crate::{Store, StoreError};
use rusqlite::{params, OptionalExtension, Row};
use waypoint_domain::{JobIdentityId, Sha256Digest};

/// Historical browser evidence. No contact values, page text, URLs or delivery authority.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LinkCheck {
    pub checked_at: i64,
    pub finding: LinkFinding,
}

/// Association of visible email and file inputs. Native identifiers never leave the browser check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EmailUploadRelation {
    SameForm,
    SeparateForms,
    Unknown,
}

/// A point-in-time observation cannot decide whether a vacancy is open.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LinkFinding {
    Incomplete,
    Http {
        status: u16,
        followed: bool,
    },
    ChangedPosting,
    Redirected,
    Inspected {
        fields: usize,
        upload: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        email_upload: Option<EmailUploadRelation>,
        followed: bool,
        redirected: bool,
        obstructed: bool,
        sign_in: bool,
        verification: bool,
    },
}

/// Compare the binding against the current saved listing before display.
pub struct StoredLinkCheck {
    pub source_route: bool,
    pub binding: Option<String>,
    pub check: LinkCheck,
}

impl Store {
    /// Record the latest observation. A repeated collection returns false so
    /// a retry cannot re-open a review already handled by the user.
    /// # Errors
    /// Reports encoding, missing job or storage errors.
    pub fn save_link_check(
        &self,
        job: &JobIdentityId,
        source_route: bool,
        binding: &Sha256Digest,
        receipt: &Sha256Digest,
        check: &LinkCheck,
    ) -> Result<bool, StoreError> {
        let value = serde_json::to_string(check)
            .map_err(|e| StoreError::ToSqlConversionFailure(Box::new(e)))?;
        Ok(self.conn.execute(
            "INSERT INTO link_checks(job_id,source_route,binding,receipt,observation) VALUES(?1,?2,?3,?4,?5)
             ON CONFLICT(job_id,source_route) DO UPDATE SET binding=excluded.binding,
             receipt=excluded.receipt, observation=excluded.observation
             WHERE link_checks.receipt<>excluded.receipt",
            params![job.as_str(), source_route, binding.as_str(), receipt.as_str(), value],
        )? == 1)
    }

    /// Load at most two summaries for one job. Do not copy these into every dashboard row.
    /// # Errors
    /// Reports query and observation decoding errors.
    pub fn link_checks(&self, job: &JobIdentityId) -> Result<Vec<StoredLinkCheck>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT source_route,binding,observation FROM link_checks WHERE job_id=?1 ORDER BY source_route")?;
        let rows = stmt.query_map([job.as_str()], |row| {
            let value: String = row.get(2)?;
            let check = serde_json::from_str(&value).map_err(|e| {
                StoreError::FromSqlConversionFailure(2, rusqlite::types::Type::Text, Box::new(e))
            })?;
            Ok(StoredLinkCheck {
                source_route: row.get(0)?,
                binding: row.get(1)?,
                check,
            })
        })?;
        rows.collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManualReview {
    pub job_id: String,
    pub reason: String,
    pub updated_at: i64,
    pub revision: i64,
    pub reason_count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ReviewReason {
    pub reason: String,
    pub revision: i64,
}

/// A pending visual capture. Only the exact persisted revision can retire it.
pub struct PendingVisual {
    pub job: String,
    pub reason: String,
    pub revision: i64,
    pub attempt: String,
}

impl Store {
    /// Save the queue reason and archive binding in a single transaction.
    pub fn begin_visual_attempt(
        &self,
        job: &str,
        reason: &str,
        attempt: &str,
        now: i64,
    ) -> Result<i64, StoreError> {
        self.write_transaction(|| {
            self.mark_manual_review(job,reason,now)?;
            self.conn.query_row(
                "UPDATE manual_review_reasons SET visual_attempt=?3 WHERE job_id=?1 AND reason=?2 RETURNING revision",
                params![job,reason,attempt], |row|row.get(0))
        })
    }

    /// Read a bounded page of interrupted captures without walking the archive.
    pub fn pending_visual_attempts(&self, after: i64) -> Result<Vec<PendingVisual>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT job_id,reason,revision,visual_attempt FROM manual_review_reasons
            WHERE visual_attempt IS NOT NULL AND revision>?1 ORDER BY revision LIMIT 32",
        )?;
        let rows = stmt.query_map([after], |row| {
            Ok(PendingVisual {
                job: row.get(0)?,
                reason: row.get(1)?,
                revision: row.get(2)?,
                attempt: row.get(3)?,
            })
        })?;
        rows.collect()
    }

    /// Retire an exact interrupted capture. A superseded or resolved occurrence is a no-op.
    pub fn recover_visual_attempt(
        &self,
        receipt: &PendingVisual,
        outcome: &str,
        now: i64,
    ) -> Result<bool, StoreError> {
        self.write_transaction(|| {
            if self.conn.execute("DELETE FROM manual_review_reasons WHERE job_id=?1 AND reason=?2 AND revision=?3 AND visual_attempt=?4",
                params![receipt.job,receipt.reason,receipt.revision,receipt.attempt])? == 0 {
                return Ok(false);
            }
            self.mark_manual_review(&receipt.job,outcome,now)?;
            Ok(true)
        })
    }

    const MANUAL_REVIEW_ROWS: &'static str =
        "SELECT m.job_id,
                COALESCE((SELECT group_concat(reason, char(10))
                  FROM (SELECT reason FROM manual_review_reasons WHERE job_id=m.job_id ORDER BY updated_at DESC, reason)), m.reason),
                m.updated_at,
                COALESCE((SELECT MAX(revision) FROM manual_review_reasons WHERE job_id=m.job_id),0),
                (SELECT COUNT(*) FROM manual_review_reasons WHERE job_id=m.job_id)
         FROM manual_reviews m";

    /// Returns the retained manual-review projection for the exact job, or None if absent.
    /// # Errors
    /// Reports a database query or stored-row decoding failure.
    pub fn manual_review(&self, job_id: &str) -> Result<Option<ManualReview>, StoreError> {
        self.conn
            .query_row(
                &format!("{} WHERE m.job_id=?1", Self::MANUAL_REVIEW_ROWS),
                [job_id],
                read_manual_review,
            )
            .optional()
    }

    /// Creates or replaces the job’s primary manual-review reason and timestamp, advancing the
    /// report generation when replacing a row.
    /// # Errors
    /// Reports a database write or transaction failure.
    pub fn mark_manual_review(
        &self,
        job_id: &str,
        reason: &str,
        timestamp: i64,
    ) -> Result<(), StoreError> {
        self.conn.execute("INSERT INTO manual_reviews(job_id,reason,updated_at) VALUES(?1,?2,?3) ON CONFLICT(job_id) DO UPDATE SET reason=excluded.reason, updated_at=excluded.updated_at, report_generation=manual_reviews.report_generation+1", params![job_id, reason, timestamp])?;
        Ok(())
    }
    /// Returns all retained manual-review rows ordered by descending update time then job
    /// identity.
    /// # Errors
    /// Reports a database query or stored-row decoding failure.
    pub fn manual_reviews(&self) -> Result<Vec<ManualReview>, StoreError> {
        let mut stmt = self.conn.prepare(&format!(
            "{} ORDER BY m.updated_at DESC,m.job_id",
            Self::MANUAL_REVIEW_ROWS
        ))?;
        let rows = stmt.query_map([], read_manual_review)?;
        rows.collect()
    }
    /// Returns up to 20 retained reason/revision pairs for the job, ordered by descending update
    /// time then reason.
    /// # Errors
    /// Reports a database query or stored-row decoding failure.
    pub fn manual_review_reasons(&self, job_id: &str) -> Result<Vec<ReviewReason>, StoreError> {
        let mut stmt = self.conn.prepare("SELECT reason,revision FROM manual_review_reasons WHERE job_id=?1 ORDER BY updated_at DESC, reason LIMIT 20")?;
        let rows = stmt.query_map([job_id], |row| {
            Ok(ReviewReason {
                reason: row.get(0)?,
                revision: row.get(1)?,
            })
        })?;
        rows.collect()
    }

    /// Report a new reason and retire only the specified pending occurrence.
    /// A cleared or superseded pending reason does not erase the new failure.
    /// Removing the exact pending revision first makes room even at capacity.
    /// # Errors
    /// Any failed write rolls back both operations, including the pending removal.
    pub fn replace_pending_review(
        &self,
        job_id: &str,
        pending: &str,
        revision: i64,
        outcome: &str,
        timestamp: i64,
    ) -> Result<(), StoreError> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "DELETE FROM manual_review_reasons WHERE job_id=?1 AND reason=?2 AND revision=?3",
            params![job_id, pending, revision],
        )?;
        self.mark_manual_review(job_id, outcome, timestamp)?;
        tx.commit()
    }

    /// Resolve one exact reason atomically, retaining the other review reasons.
    pub fn clear_manual_review_reason(
        &self,
        job_id: &str,
        reason: &str,
        revision: i64,
    ) -> Result<bool, StoreError> {
        let tx = self.conn.unchecked_transaction()?;
        let removed = tx.execute(
            "DELETE FROM manual_review_reasons WHERE job_id=?1 AND reason=?2 AND revision=?3",
            params![job_id, reason, revision],
        )? > 0;
        if removed {
            let next: Option<(String, i64)> = tx.query_row(
                "SELECT reason,updated_at FROM manual_review_reasons WHERE job_id=?1 ORDER BY updated_at DESC,reason LIMIT 1",
                [job_id], |row| Ok((row.get(0)?, row.get(1)?)),
            ).optional()?;
            if let Some((next_reason, timestamp)) = next {
                tx.execute(
                    "UPDATE manual_reviews SET reason=?2,updated_at=?3 WHERE job_id=?1",
                    params![job_id, next_reason, timestamp],
                )?;
            } else {
                tx.execute("DELETE FROM manual_reviews WHERE job_id=?1", [job_id])?;
            }
        }
        tx.commit()?;
        Ok(removed)
    }

    /// Clear the complete queue only if none of its reasons changed since review.
    pub fn clear_manual_review_if_current(
        &self,
        job_id: &str,
        revision: i64,
    ) -> Result<bool, StoreError> {
        let count = self.conn.execute(
            "DELETE FROM manual_reviews WHERE job_id=?1 AND EXISTS(SELECT 1 FROM manual_review_reasons WHERE job_id=?1) AND (SELECT MAX(revision) FROM manual_review_reasons WHERE job_id=?1)=?2",
            params![job_id, revision],
        )?;
        Ok(count > 0)
    }

    /// Removes the primary manual-review row for the exact job. Absence is success.
    /// # Errors
    /// Reports a database write or transaction failure.
    pub fn clear_manual_review(&self, job_id: &str) -> Result<(), StoreError> {
        self.conn
            .execute("DELETE FROM manual_reviews WHERE job_id=?1", [job_id])?;
        Ok(())
    }
}

fn read_manual_review(row: &Row<'_>) -> Result<ManualReview, StoreError> {
    Ok(ManualReview {
        job_id: row.get(0)?,
        reason: row.get(1)?,
        updated_at: row.get(2)?,
        revision: row.get(3)?,
        reason_count: row.get(4)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StoredJob;
    use waypoint_domain::{ApplicationState, JobIdentityId};

    #[test]
    fn older_inspections_do_not_imply_that_fields_share_a_form() {
        let saved = serde_json::json!({
            "kind":"inspected","fields":7,"upload":true,"followed":true,
            "redirected":false,"obstructed":false,"sign_in":false,"verification":false
        });
        let result: LinkFinding = serde_json::from_value(saved.clone()).unwrap();
        assert!(matches!(
            result,
            LinkFinding::Inspected {
                email_upload: None,
                ..
            }
        ));
        assert_eq!(serde_json::to_value(result).unwrap(), saved);
    }

    #[test]
    fn link_checks_keep_each_entry_point_and_rollback_with_review() {
        let store = Store::in_memory().unwrap();
        store
            .conn
            .execute_batch(
                r#"
          INSERT INTO jobs(id,title,employer,location,state)
              VALUES('saved','Role','Example','Berlin','"shortlisted"');
          INSERT INTO job_application_routes VALUES ('saved','board','listing','first');
        "#,
            )
            .unwrap();
        let job = JobIdentityId::new("saved").unwrap();
        let binding = Sha256Digest::of("revision");
        let save = |source, time, finding| {
            store.save_link_check(
                &job,
                source,
                &binding,
                &Sha256Digest::of(&format!("receipt-{time}")),
                &LinkCheck {
                    checked_at: time,
                    finding,
                },
            )
        };
        assert!(save(false, 1, LinkFinding::Redirected).unwrap());
        assert!(save(true, 2, LinkFinding::ChangedPosting).unwrap());
        assert!(!save(true, 2, LinkFinding::Incomplete).unwrap());
        let before = store.link_checks(&job).unwrap();
        assert_eq!(before.len(), 2);
        assert_eq!(before[1].check.finding, LinkFinding::ChangedPosting);
        let rollback = store.write_transaction(|| -> Result<(), StoreError> {
            save(true, 3, LinkFinding::Incomplete)?;
            store.mark_manual_review(job.as_str(), "Temporary", 3)?;
            Err(StoreError::InvalidQuery)
        });
        assert!(rollback.is_err());
        assert!(store.manual_review(job.as_str()).unwrap().is_none());
        assert_eq!(store.link_checks(&job).unwrap()[1].check, before[1].check);
        let fields = LinkFinding::Inspected {
            fields: 7,
            upload: true,
            email_upload: Some(EmailUploadRelation::SeparateForms),
            followed: true,
            redirected: false,
            obstructed: false,
            sign_in: false,
            verification: false,
        };
        assert!(save(true, 4, fields.clone()).unwrap());
        store
            .conn
            .execute_batch(
                "
          UPDATE jobs SET last_seen='new',state='prepared',title=title;
          UPDATE job_application_routes SET application_url=application_url;
        ",
            )
            .unwrap();
        let after = store.link_checks(&job).unwrap();
        assert_eq!(after.len(), 2);
        assert_eq!(after[1].check.finding, fields);
        assert!(after.iter().all(|r| r.binding.is_some()));
        store
            .conn
            .execute_batch("DELETE FROM job_application_routes")
            .unwrap();
        let removed = store.link_checks(&job).unwrap();
        assert!(removed[0].binding.is_some());
        assert!(removed[1].binding.is_none());
        store
            .conn
            .execute_batch("UPDATE jobs SET title='New role'; UPDATE jobs SET title='Role';")
            .unwrap();
        assert!(store
            .link_checks(&job)
            .unwrap()
            .iter()
            .all(|r| r.binding.is_none()));
    }

    #[test]
    fn migration_preserves_and_accumulates_bounded_review_reasons() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        conn.execute_batch("PRAGMA foreign_keys=ON;").unwrap();
        for migration in &crate::MIGRATIONS[..21] {
            conn.execute_batch(migration).unwrap();
        }
        conn.execute("INSERT INTO jobs(id,title,employer,location,state) VALUES('legacy','Role','Fixture','','\"shortlisted\"')", []).unwrap();
        conn.execute("INSERT INTO manual_reviews(job_id,reason,updated_at) VALUES('legacy','Existing reason',1)", []).unwrap();
        let store = Store::migrate(conn).unwrap();
        store
            .mark_manual_review("legacy", "Another reason", 2)
            .unwrap();
        store
            .mark_manual_review("legacy", "Another reason", 3)
            .unwrap();
        let reviews = store.manual_reviews().unwrap();
        assert_eq!(reviews.len(), 1);
        assert_eq!(reviews[0].reason_count, 2);
        assert_eq!(reviews[0].reason, "Another reason\nExisting reason");
        for index in 0..18 {
            store
                .mark_manual_review("legacy", &format!("Reason {index}"), 4 + index)
                .unwrap();
        }
        assert!(store
            .mark_manual_review("legacy", "Over the limit", 99)
            .is_err());
        let review = &store.manual_reviews().unwrap()[0];
        assert!(review.reason.contains("Existing reason"));
        assert!(!review.reason.contains("Over the limit"));
        store
            .mark_manual_review("legacy", "Existing reason", 100)
            .unwrap();
        assert!(!store
            .clear_manual_review_reason("legacy", "Not present", 0)
            .unwrap());
        let current = store
            .manual_review_reasons("legacy")
            .unwrap()
            .into_iter()
            .find(|reason| reason.reason == "Another reason")
            .unwrap();
        assert!(store
            .clear_manual_review_reason("legacy", &current.reason, current.revision)
            .unwrap());
        let reasons = store.manual_review_reasons("legacy").unwrap();
        assert_eq!(reasons.len(), 19);
        assert!(!reasons
            .iter()
            .any(|reason| reason.reason == "Another reason"));
        assert!(reasons
            .iter()
            .any(|reason| reason.reason == "Existing reason"));
        store
            .mark_manual_review("legacy", "Over the limit", 101)
            .unwrap();
        while let Some(reason) = store
            .manual_review_reasons("legacy")
            .unwrap()
            .into_iter()
            .next()
        {
            assert!(store
                .clear_manual_review_reason("legacy", &reason.reason, reason.revision)
                .unwrap());
        }
        assert!(store.manual_reviews().unwrap().is_empty());
        store
            .mark_manual_review("legacy", "Repeated issue", 102)
            .unwrap();
        let old = store.manual_review_reasons("legacy").unwrap().remove(0);
        store
            .mark_manual_review("legacy", "Repeated issue", 102)
            .unwrap();
        assert!(!store
            .clear_manual_review_reason("legacy", &old.reason, old.revision)
            .unwrap());
        let recent = store.manual_review_reasons("legacy").unwrap().remove(0);
        assert!(store
            .clear_manual_review_reason("legacy", &recent.reason, recent.revision)
            .unwrap());
        store
            .mark_manual_review("legacy", "Repeated issue", 102)
            .unwrap();
        assert!(!store
            .clear_manual_review_reason("legacy", &old.reason, old.revision)
            .unwrap());
        let stale_queue = store.manual_reviews().unwrap()[0].revision;
        store
            .mark_manual_review("legacy", "New issue", 102)
            .unwrap();
        assert!(!store
            .clear_manual_review_if_current("legacy", stale_queue)
            .unwrap());
        assert_eq!(store.manual_review_reasons("legacy").unwrap().len(), 2);
        let current_queue = store.manual_reviews().unwrap()[0].revision;
        assert!(store
            .clear_manual_review_if_current("legacy", current_queue)
            .unwrap());
        store
            .mark_manual_review("legacy", "Repeated issue", 102)
            .unwrap();
        assert!(!store
            .clear_manual_review_if_current("legacy", current_queue)
            .unwrap());
        store.clear_manual_review("legacy").unwrap();
        assert!(store.manual_reviews().unwrap().is_empty());
        let count: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM manual_review_reasons", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn summary_refresh_preserves_other_reason_revision_after_v28_migration() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        conn.execute_batch("PRAGMA foreign_keys=ON;").unwrap();
        for migration in &crate::MIGRATIONS[..28] {
            conn.execute_batch(migration).unwrap();
        }
        conn.execute("INSERT INTO jobs(id,title,employer,location,state) VALUES('fixture29','Role','Fixture','','\"shortlisted\"')", []).unwrap();
        conn.execute(
            "INSERT INTO manual_reviews(job_id,reason,updated_at) VALUES('fixture29','Existing',1)",
            [],
        )
        .unwrap();
        let store = Store::migrate(conn).unwrap();
        let old = store.manual_review_reasons("fixture29").unwrap()[0].revision;
        store
            .mark_manual_review("fixture29", "Existing", 1)
            .unwrap();
        let new = store.manual_review_reasons("fixture29").unwrap()[0].revision;
        assert_ne!(old, new);
        assert!(!store
            .clear_manual_review_reason("fixture29", "Existing", old)
            .unwrap());
        store.mark_manual_review("fixture29", "Other", 2).unwrap();
        let other = store
            .manual_review_reasons("fixture29")
            .unwrap()
            .into_iter()
            .find(|r| r.reason == "Other")
            .unwrap();
        assert!(store
            .clear_manual_review_reason("fixture29", "Other", other.revision)
            .unwrap());
        let remaining = store.manual_review_reasons("fixture29").unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].revision, new);
        assert!(store
            .clear_manual_review_reason("fixture29", "Existing", new)
            .unwrap());
        assert!(store.manual_reviews().unwrap().is_empty());
    }

    #[test]
    fn visual_recovery_preserves_legacy_reasons_and_rejects_stale_bindings() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        conn.execute_batch("PRAGMA foreign_keys=ON;").unwrap();
        for migration in &crate::MIGRATIONS[..75] {
            conn.execute_batch(migration).unwrap();
        }
        conn.execute("INSERT INTO jobs(id,title,employer,location,state) VALUES('legacy75','Role','Fixture','','\"shortlisted\"')", []).unwrap();
        conn.execute("INSERT INTO manual_reviews(job_id,reason,updated_at) VALUES('legacy75','Existing issue',1)", []).unwrap();
        let store = Store::migrate(conn).unwrap();
        assert!(store.pending_visual_attempts(0).unwrap().is_empty());
        let old = store.manual_review_reasons("legacy75").unwrap().remove(0);
        let reason = "Visual form review pending: fixture";
        let rev = store
            .begin_visual_attempt("legacy75", reason, "first", 2)
            .unwrap();
        let mut receipt = store.pending_visual_attempts(0).unwrap().remove(0);
        assert_eq!(receipt.revision, rev);
        receipt.attempt = "second".into();
        assert!(!store
            .recover_visual_attempt(&receipt, "Unexpected", 3)
            .unwrap());
        receipt.attempt = "first".into();
        let new_rev = store
            .begin_visual_attempt("legacy75", reason, "second", 4)
            .unwrap();
        assert!(!store
            .recover_visual_attempt(&receipt, "Unexpected", 5)
            .unwrap());
        let current = store.pending_visual_attempts(rev).unwrap().remove(0);
        assert_eq!(current.revision, new_rev);
        assert_eq!(current.attempt, "second");
        assert!(store
            .recover_visual_attempt(&current, "Interrupted", 6)
            .unwrap());
        let reasons = store.manual_review_reasons("legacy75").unwrap();
        assert_eq!(reasons.len(), 2);
        assert!(reasons.contains(&old));
        assert!(reasons.iter().any(|r| r.reason == "Interrupted"));
        assert!(store.pending_visual_attempts(0).unwrap().is_empty());
    }

    #[test]
    fn revision_migration_preserves_v22_reasons() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        conn.execute_batch("PRAGMA foreign_keys=ON;").unwrap();
        for migration in &crate::MIGRATIONS[..22] {
            conn.execute_batch(migration).unwrap();
        }
        conn.execute("INSERT INTO jobs(id,title,employer,location,state) VALUES('legacy22','Role','Fixture','','\"shortlisted\"')", []).unwrap();
        conn.execute("INSERT INTO manual_reviews(job_id,reason,updated_at) VALUES('legacy22','Existing issue',1)", []).unwrap();
        let store = Store::migrate(conn).unwrap();
        let old = store.manual_review_reasons("legacy22").unwrap().remove(0);
        assert_eq!(old.reason, "Existing issue");
        assert_eq!(old.revision, 0);
        store
            .mark_manual_review("legacy22", "Existing issue", 1)
            .unwrap();
        assert!(!store
            .clear_manual_review_reason("legacy22", &old.reason, old.revision)
            .unwrap());
        assert_eq!(store.manual_review_reasons("legacy22").unwrap().len(), 1);
    }

    #[test]
    #[cfg(feature = "sqlcipher")]
    fn encrypted_disk_migration_preserves_review_reasons() {
        let dir = std::env::temp_dir().join(format!(
            "waypoint-review-migration-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("fixture.sqlite");
        let key = [12u8; 32];
        {
            let conn = rusqlite::Connection::open(&path).unwrap();
            conn.execute_batch(&format!(
                "PRAGMA key = '{}'; PRAGMA foreign_keys=ON;",
                "0c".repeat(32)
            ))
            .unwrap();
            for migration in &crate::MIGRATIONS[..21] {
                conn.execute_batch(migration).unwrap();
            }
            conn.execute("INSERT INTO jobs(id,title,employer,location,state) VALUES('legacy-disk','Role','Fixture','','\"shortlisted\"')", []).unwrap();
            conn.execute("INSERT INTO manual_reviews(job_id,reason,updated_at) VALUES('legacy-disk','Existing reason',1)", []).unwrap();
        }
        {
            let store = Store::open_encrypted(&path, &key).unwrap();
            store
                .mark_manual_review("legacy-disk", "New reason", 2)
                .unwrap();
            assert_eq!(store.manual_reviews().unwrap()[0].reason_count, 2);
        }
        assert!(!std::fs::read(&path)
            .unwrap()
            .starts_with(b"SQLite format 3\0"));
        assert!(Store::open_encrypted(&path, &[13u8; 32]).is_err());
        let reopened = Store::open_encrypted(&path, &key).unwrap();
        let review = reopened.manual_reviews().unwrap().remove(0);
        assert_eq!(review.reason_count, 2);
        assert!(review.reason.contains("Existing reason") && review.reason.contains("New reason"));
        drop(reopened);
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn review_queue_does_not_change_application_state() {
        let mut store = Store::in_memory().unwrap();
        let id = JobIdentityId::new("fixture").unwrap();
        store
            .upsert_job(&StoredJob {
                id: id.clone(),
                title: "Role".into(),
                employer: "Fixture".into(),
                location: "".into(),
                state: ApplicationState::Shortlisted,
                canonical_url: None,
                content_hash: None,
                first_seen: None,
                last_seen: None,
                remote: false,
                source: "fixture".into(),
                requisition_id: None,
                posted_at: None,
            })
            .unwrap();
        store
            .mark_manual_review(id.as_str(), "Manual review requested", 1)
            .unwrap();
        assert_eq!(store.manual_reviews().unwrap()[0].job_id, id.as_str());
        assert_eq!(
            store.get_job(&id).unwrap().unwrap().state,
            ApplicationState::Shortlisted
        );
        store.clear_manual_review(id.as_str()).unwrap();
        assert!(store.manual_reviews().unwrap().is_empty());
        assert_eq!(
            store.get_job(&id).unwrap().unwrap().state,
            ApplicationState::Shortlisted
        );
    }
}
