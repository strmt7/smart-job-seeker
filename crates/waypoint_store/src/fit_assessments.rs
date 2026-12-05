//! Candidate-specific assessments are never persisted in plaintext.
use crate::{Store, StoreError};
use rusqlite::{params, OptionalExtension};
use waypoint_seal::SealerKind;

fn failure(error: impl std::error::Error + Send + Sync + 'static) -> StoreError {
    StoreError::ToSqlConversionFailure(Box::new(error))
}
impl Store {
    /// Seals and replaces `job_id`'s assessment with `content`, advancing the
    /// shared fit revision in the same writer transaction.
    pub fn save_fit_assessment(&self, job_id: &str, content: &[u8]) -> Result<(), StoreError> {
        self.write_transaction(|| self.save_fit_assessment_in_transaction(job_id, content))
    }

    /// Seals and replaces `job_id`'s assessment and advances the fit revision
    /// inside the caller's writer transaction. The caller must propagate an
    /// error so the surrounding transaction rolls back both writes.
    ///
    /// # Errors
    /// Rejects calls outside a transaction, missing sealing and failed writes.
    pub fn save_fit_assessment_in_transaction(
        &self,
        job_id: &str,
        content: &[u8],
    ) -> Result<(), StoreError> {
        if self.conn.is_autocommit() {
            return Err(StoreError::InvalidQuery);
        }
        let sealer = self
            .sealer
            .as_ref()
            .filter(|s| s.kind() == SealerKind::Dpapi)
            .ok_or_else(|| failure(waypoint_seal::SealError::Unavailable))?;
        let sealed = sealer.seal(content).map_err(failure)?;
        self.conn.execute("INSERT INTO fit_assessments(job_id,sealed_content) VALUES(?1,?2) ON CONFLICT(job_id) DO UPDATE SET sealed_content=excluded.sealed_content", params![job_id,sealed])?;
        self.conn.execute(
            "INSERT INTO meta(key,value) VALUES('fit_assessment_revision','1')
             ON CONFLICT(key) DO UPDATE SET value=CAST(value AS INTEGER)+1",
            [],
        )?;
        Ok(())
    }

    /// Returns the persisted fit assessment revision, defaulting to zero when absent.
    /// # Errors
    /// Reports a database query or stored-row decoding failure.
    pub fn fit_assessment_revision(&self) -> Result<u64, StoreError> {
        self.conn.query_row(
            "SELECT COALESCE((SELECT CAST(value AS INTEGER) FROM meta WHERE key='fit_assessment_revision'),0)",
            [],
            |row| row.get(0),
        )
    }
    /// Returns the retained sealed fit assessment bytes for the job, or None if absent. Does not
    /// establish current assessment freshness.
    /// # Errors
    /// Reports missing protection, unsealing or database read failure.
    pub fn fit_assessment(&self, job_id: &str) -> Result<Option<Vec<u8>>, StoreError> {
        let data: Option<Vec<u8>> = self
            .conn
            .query_row(
                "SELECT sealed_content FROM fit_assessments WHERE job_id=?1",
                [job_id],
                |r| r.get(0),
            )
            .optional()?;
        data.map(|data| {
            let sealer = self
                .sealer
                .as_ref()
                .filter(|s| s.kind() == SealerKind::Dpapi)
                .ok_or_else(|| failure(waypoint_seal::SealError::Unavailable))?;
            sealer.unseal(&data).map_err(failure)
        })
        .transpose()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StoredJob;
    use waypoint_domain::{ApplicationState, JobIdentityId};
    #[test]
    fn assessment_requires_dpapi_and_roundtrips_sealed() {
        let plain = Store::in_memory().unwrap();
        assert_eq!(plain.fit_assessment_revision().unwrap(), 0);
        assert!(plain
            .save_fit_assessment("fictional", b"private fit")
            .is_err());
        let Some(sealer) =
            waypoint_seal::platform_sealer().filter(|s| s.kind() == SealerKind::Dpapi)
        else {
            return;
        };
        let mut store = Store::in_memory().unwrap().with_sealer(sealer);
        let id = JobIdentityId::new("fictional").unwrap();
        store
            .upsert_job(&StoredJob {
                id: id.clone(),
                title: "Role".into(),
                employer: "Example".into(),
                location: "".into(),
                state: ApplicationState::Discovered,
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
        let content = b"private fit assessment";
        store.save_fit_assessment(id.as_str(), content).unwrap();
        assert_eq!(store.fit_assessment_revision().unwrap(), 1);
        assert_eq!(
            store.fit_assessment(id.as_str()).unwrap().as_deref(),
            Some(content.as_slice())
        );
        let raw: Vec<u8> = store
            .conn
            .query_row(
                "SELECT sealed_content FROM fit_assessments WHERE job_id=?1",
                [id.as_str()],
                |r| r.get(0),
            )
            .unwrap();
        assert!(!raw.windows(content.len()).any(|v| v == content));
        store.conn.execute_batch("CREATE TRIGGER refuse_fit_revision BEFORE UPDATE ON meta
            WHEN OLD.key='fit_assessment_revision' BEGIN SELECT RAISE(ABORT,'fictional fixture'); END;").unwrap();
        assert!(store
            .save_fit_assessment(id.as_str(), b"discard this update")
            .is_err());
        assert_eq!(store.fit_assessment_revision().unwrap(), 1);
        assert_eq!(
            store.fit_assessment(id.as_str()).unwrap().as_deref(),
            Some(content.as_slice())
        );
    }
}
