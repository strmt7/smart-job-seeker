//! Bounded, account-protected listing images; the first captured listing is retained.
use crate::{Store, StoreError};
use rusqlite::{params, OptionalExtension};
use waypoint_seal::SealerKind;

pub type JobCapture = (Vec<u8>, Vec<Vec<u8>>);

fn failure(error: impl std::error::Error + Send + Sync + 'static) -> StoreError {
    StoreError::ToSqlConversionFailure(Box::new(error))
}
fn invalid(message: &str) -> StoreError {
    failure(std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        message.to_owned(),
    ))
}
impl Store {
    /// Preserve the first source-only observation independently of later images.
    pub fn save_job_source_only(&self, id: &str, metadata: &[u8]) -> Result<bool, StoreError> {
        if metadata.is_empty() || metadata.len() > 512 * 1024 {
            return Err(invalid("Invalid or oversized listing source"));
        }
        let sealer = self
            .sealer
            .as_ref()
            .filter(|s| s.kind() == SealerKind::Dpapi)
            .ok_or_else(|| failure(waypoint_seal::SealError::Unavailable))?;
        let encrypted = sealer.seal(metadata).map_err(failure)?;
        let added = self.conn.execute(
            "INSERT INTO job_source_only(job_id,sealed_metadata) SELECT ?1,?2 WHERE NOT EXISTS(SELECT 1 FROM job_capture_metadata WHERE job_id=?1) ON CONFLICT(job_id) DO NOTHING",
            params![id, encrypted],
        )?;
        Ok(added == 1)
    }

    /// Returns only retained source metadata bytes for the job, or None if absent.
    /// # Errors
    /// Reports missing protection, unsealing or database read failure.
    pub fn job_source_only(&self, id: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.read_capture_metadata(
            id,
            "SELECT sealed_metadata FROM job_source_only WHERE job_id=?1",
        )
    }

    /// Atomically inserts the first bounded protected capture metadata and ordered PNG segments.
    /// Returns false if a first capture already exists.
    /// # Errors
    /// Rejects invalid payload, unavailable protection or persistence failure.
    pub fn save_job_capture(
        &self,
        id: &str,
        metadata: &[u8],
        segments: &[Vec<u8>],
    ) -> Result<bool, StoreError> {
        if metadata.len() > 512 * 1024
            || segments.is_empty()
            || segments.len() > 5
            || segments
                .iter()
                .any(|p| p.len() > 2 * 1024 * 1024 || !p.starts_with(b"\x89PNG\r\n\x1a\n"))
            || segments.iter().map(Vec::len).sum::<usize>() > 6 * 1024 * 1024
        {
            return Err(invalid("Invalid or oversized listing capture"));
        }
        let sealer = self
            .sealer
            .as_ref()
            .filter(|s| s.kind() == SealerKind::Dpapi)
            .ok_or_else(|| failure(waypoint_seal::SealError::Unavailable))?;
        let encrypted_metadata = sealer.seal(metadata).map_err(failure)?;
        let transaction = self.conn.unchecked_transaction()?;
        let added=transaction.execute("INSERT INTO job_capture_metadata(job_id,sealed_metadata) VALUES(?1,?2) ON CONFLICT(job_id) DO NOTHING",params![id,encrypted_metadata])?;
        if added == 1 {
            for (index, png) in segments.iter().enumerate() {
                let sealed = sealer.seal(png).map_err(failure)?;
                transaction.execute(
                    "INSERT INTO job_capture_segments(job_id,sequence,sealed_png) VALUES(?1,?2,?3)",
                    params![id, index as i64, sealed],
                )?;
            }
        }
        transaction.commit()?;
        Ok(added == 1)
    }
    /// Retain one complete follow-up without changing the first observation.
    /// Both observations must identify the same requested and reached addresses.
    pub fn save_job_capture_followup(
        &self,
        id: &str,
        metadata: &[u8],
        segments: &[Vec<u8>],
    ) -> Result<bool, StoreError> {
        if metadata.len() > 512 * 1024
            || segments.is_empty()
            || segments.len() > 5
            || segments
                .iter()
                .any(|p| p.len() > 2 * 1024 * 1024 || !p.starts_with(b"\x89PNG\r\n\x1a\n"))
            || segments.iter().map(Vec::len).sum::<usize>() > 6 * 1024 * 1024
        {
            return Err(invalid("Invalid or oversized listing capture"));
        }
        let Some(first) = self.job_capture_metadata(id)? else {
            return Ok(false);
        };
        let original: serde_json::Value = serde_json::from_slice(&first).map_err(failure)?;
        let later: serde_json::Value = serde_json::from_slice(metadata).map_err(failure)?;
        if original["full_dimensions_captured"] != false
            || later["full_dimensions_captured"] != true
        {
            return Ok(false);
        }
        for key in ["requested_url", "source_url"] {
            let Some(value) = original[key].as_str().filter(|value| !value.is_empty()) else {
                return Ok(false);
            };
            if later[key].as_str() != Some(value) {
                return Ok(false);
            }
        }
        let sealer = self
            .sealer
            .as_ref()
            .filter(|s| s.kind() == SealerKind::Dpapi)
            .ok_or_else(|| failure(waypoint_seal::SealError::Unavailable))?;
        let encrypted = sealer.seal(metadata).map_err(failure)?;
        let transaction = self.conn.unchecked_transaction()?;
        let added = transaction.execute("INSERT INTO job_capture_followup_metadata(job_id,sealed_metadata) VALUES(?1,?2) ON CONFLICT(job_id) DO NOTHING", params![id,encrypted])?;
        if added == 1 {
            for (index, png) in segments.iter().enumerate() {
                let sealed = sealer.seal(png).map_err(failure)?;
                transaction.execute("INSERT INTO job_capture_followup_segments(job_id,sequence,sealed_png) VALUES(?1,?2,?3)", params![id,index as i64,sealed])?;
            }
        }
        transaction.commit()?;
        Ok(added == 1)
    }

    /// Returns the retained follow-up metadata and ordered image bytes, or None if absent. Does
    /// not refresh the page.
    /// # Errors
    /// Reports missing protection, unsealing or database read failure.
    pub fn job_capture_followup(&self, id: &str) -> Result<Option<JobCapture>, StoreError> {
        let Some(metadata) = self.job_capture_followup_metadata(id)? else {
            return Ok(None);
        };
        let sealer = self
            .sealer
            .as_ref()
            .filter(|s| s.kind() == SealerKind::Dpapi)
            .ok_or_else(|| failure(waypoint_seal::SealError::Unavailable))?;
        let mut statement = self.conn.prepare("SELECT sealed_png FROM job_capture_followup_segments WHERE job_id=?1 ORDER BY sequence")?;
        let rows = statement.query_map([id], |row| row.get::<_, Vec<u8>>(0))?;
        let mut segments = Vec::new();
        for row in rows {
            segments.push(sealer.unseal(&row?).map_err(failure)?);
        }
        Ok(Some((metadata, segments)))
    }

    /// Read the bounded metadata without loading or decrypting screenshot segments.
    pub fn job_capture_metadata(&self, id: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.read_capture_metadata(
            id,
            "SELECT sealed_metadata FROM job_capture_metadata WHERE job_id=?1",
        )
    }

    /// Returns the retained follow-up metadata only, or None if absent.
    /// # Errors
    /// Reports missing protection, unsealing or database read failure.
    pub fn job_capture_followup_metadata(&self, id: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.read_capture_metadata(
            id,
            "SELECT sealed_metadata FROM job_capture_followup_metadata WHERE job_id=?1",
        )
    }

    fn read_capture_metadata(&self, id: &str, query: &str) -> Result<Option<Vec<u8>>, StoreError> {
        let metadata: Option<Vec<u8>> =
            self.conn.query_row(query, [id], |r| r.get(0)).optional()?;
        let Some(metadata) = metadata else {
            return Ok(None);
        };
        let sealer = self
            .sealer
            .as_ref()
            .filter(|s| s.kind() == SealerKind::Dpapi)
            .ok_or_else(|| failure(waypoint_seal::SealError::Unavailable))?;
        Ok(Some(sealer.unseal(&metadata).map_err(failure)?))
    }

    /// Returns the first retained metadata and ordered image bytes, or None if absent. Does not
    /// establish current page state.
    /// # Errors
    /// Reports missing protection, unsealing or database read failure.
    pub fn job_capture(&self, id: &str) -> Result<Option<JobCapture>, StoreError> {
        let Some(metadata) = self.job_capture_metadata(id)? else {
            return Ok(None);
        };
        let sealer = self
            .sealer
            .as_ref()
            .filter(|s| s.kind() == SealerKind::Dpapi)
            .ok_or_else(|| failure(waypoint_seal::SealError::Unavailable))?;
        let mut statement = self.conn.prepare(
            "SELECT sealed_png FROM job_capture_segments WHERE job_id=?1 ORDER BY sequence",
        )?;
        let rows = statement.query_map([id], |r| r.get::<_, Vec<u8>>(0))?;
        let mut segments = Vec::new();
        for row in rows {
            segments.push(sealer.unseal(&row?).map_err(failure)?);
        }
        Ok(Some((metadata, segments)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StoredJob;
    use waypoint_domain::{ApplicationState, JobIdentityId};
    #[test]
    fn captures_require_dpapi_and_preserve_first_version() {
        let plain = Store::in_memory().unwrap();
        let png = b"\x89PNG\r\n\x1a\nfictional listing image".to_vec();
        assert!(plain
            .save_job_capture("job", b"{}", std::slice::from_ref(&png))
            .is_err());
        assert!(plain.save_job_source_only("job", b"{}").is_err());
        let Some(sealer) =
            waypoint_seal::platform_sealer().filter(|s| s.kind() == SealerKind::Dpapi)
        else {
            return;
        };
        let mut store = Store::in_memory().unwrap().with_sealer(sealer);
        let id = JobIdentityId::new("job").unwrap();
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
        let mut second = store.get_job(&id).unwrap().unwrap();
        second.id = JobIdentityId::new("followup").unwrap();
        store.upsert_job(&second).unwrap();
        let first = br#"{"requested_url":"https://example.test/job","source_url":"https://example.test/job","full_dimensions_captured":false}"#;
        let complete = br#"{"requested_url":"https://example.test/job","source_url":"https://example.test/job","full_dimensions_captured":true}"#;
        let wrong = br#"{"requested_url":"https://example.test/job","source_url":"https://example.test/other","full_dimensions_captured":true}"#;
        assert!(!store
            .save_job_capture_followup("followup", complete, std::slice::from_ref(&png))
            .unwrap());
        assert!(store
            .save_job_capture("followup", first, std::slice::from_ref(&png))
            .unwrap());
        assert!(!store
            .save_job_capture_followup("followup", wrong, std::slice::from_ref(&png))
            .unwrap());
        assert!(!store
            .save_job_capture_followup("followup", first, std::slice::from_ref(&png))
            .unwrap());
        assert!(store
            .save_job_capture_followup("followup", complete, std::slice::from_ref(&png))
            .unwrap());
        assert!(!store
            .save_job_capture_followup("followup", complete, std::slice::from_ref(&png))
            .unwrap());
        assert_eq!(store.job_capture("followup").unwrap().unwrap().0, first);
        assert_eq!(
            store.job_capture_followup("followup").unwrap().unwrap(),
            (complete.to_vec(), vec![png.clone()])
        );
        assert_eq!(
            store
                .job_capture_followup_metadata("followup")
                .unwrap()
                .unwrap(),
            complete
        );
        assert!(store
            .job_capture_followup_metadata("missing")
            .unwrap()
            .is_none());
        let sealed: Vec<u8> = store
            .conn
            .query_row(
                "SELECT sealed_metadata FROM job_capture_followup_metadata WHERE job_id='followup'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(!sealed
            .windows(complete.len())
            .any(|window| window == complete));
        let source_only = br#"{"source_url":"https://example.test/first","segments":0}"#;
        assert!(store.save_job_source_only("job", source_only).unwrap());
        assert!(!store.save_job_source_only("job", b"second").unwrap());
        assert_eq!(store.job_source_only("job").unwrap().unwrap(), source_only);
        let metadata = br#"{"structured_source_scripts":["fictional original listing"]}"#;
        assert!(store
            .save_job_capture("job", metadata, std::slice::from_ref(&png))
            .unwrap());
        assert!(!store
            .save_job_capture("job", b"second", std::slice::from_ref(&png))
            .unwrap());
        let (metadata, segments) = store.job_capture("job").unwrap().unwrap();
        assert_eq!(
            metadata,
            br#"{"structured_source_scripts":["fictional original listing"]}"#
        );
        assert_eq!(segments, vec![png.clone()]);
        // Later screenshots keep their own metadata and cannot overwrite the first source.
        assert_eq!(store.job_source_only("job").unwrap().unwrap(), source_only);
        assert_eq!(
            store.job_capture_metadata("job").unwrap().unwrap(),
            metadata
        );
        assert!(store.job_capture_metadata("missing").unwrap().is_none());
        let encrypted: Vec<u8> = store
            .conn
            .query_row(
                "SELECT sealed_png FROM job_capture_segments WHERE job_id='job'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(!encrypted.windows(png.len()).any(|w| w == png));
        let encrypted_metadata: Vec<u8> = store
            .conn
            .query_row(
                "SELECT sealed_metadata FROM job_capture_metadata WHERE job_id='job'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(!encrypted_metadata
            .windows(b"fictional original listing".len())
            .any(|w| w == b"fictional original listing"));
        store
            .conn
            .execute(
                "UPDATE job_capture_segments SET sealed_png=?1 WHERE job_id='job'",
                [b"invalid".as_slice()],
            )
            .unwrap();
        assert_eq!(
            store.job_capture_metadata("job").unwrap().unwrap(),
            metadata
        );
        assert!(store.job_capture("job").is_err());
    }
}
