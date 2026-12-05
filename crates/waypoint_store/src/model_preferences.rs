//! Sealed, revisioned model choices independent of candidate facts.
use crate::{Store, StoreError};
use rusqlite::{params, OptionalExtension};
use waypoint_seal::SealerKind;

fn invalid(message: &'static str) -> StoreError {
    StoreError::ToSqlConversionFailure(Box::new(std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        message,
    )))
}

impl Store {
    /// Reads the earlier model setting as `(revision, choice_bytes)`; absence
    /// returns `(0, None)`, clearing retains a revision.
    /// # Errors
    /// Returns read, bounds or unsealing failure.
    pub fn model_preferences(&self) -> Result<(u64, Option<Vec<u8>>), StoreError> {
        self.read_model_preferences("model_preferences")
    }

    /// Reads native settings separately from earlier choices, returning
    /// `(revision, choice_bytes)` or `(0, None)` for an absent row.
    /// # Errors
    /// Returns read, bounds or unsealing failure.
    pub fn native_model_preferences(&self) -> Result<(u64, Option<Vec<u8>>), StoreError> {
        self.read_model_preferences("native_model_preferences")
    }

    /// Reads the latest native-check receipt bytes or None if absent. Does not
    /// validate the receipt against a selected model.
    /// # Errors
    /// Returns read, bounds or unsealing failure.
    pub fn native_model_check(&self) -> Result<Option<Vec<u8>>, StoreError> {
        let sealed = self
            .conn
            .query_row(
                "SELECT sealed_content FROM native_model_check WHERE id=1",
                [],
                |row| row.get::<_, Vec<u8>>(0),
            )
            .optional()?;
        self.unseal_model_settings(sealed)
    }

    /// Seals and replaces the saved check `content`, which must be nonempty
    /// and at most 8,192 bytes. Does not run a model.
    /// # Errors
    /// Returns bounds, unavailable Windows sealing or write failure.
    pub fn save_native_model_check(&self, content: &[u8]) -> Result<(), StoreError> {
        let sealed = self.seal_model_settings(Some(content))?;
        self.conn.execute(
            "INSERT INTO native_model_check(id,sealed_content) VALUES(1,?1)
             ON CONFLICT(id) DO UPDATE SET sealed_content=excluded.sealed_content",
            params![sealed],
        )?;
        Ok(())
    }

    /// Writes `choice` and `check` together in one transaction at revision
    /// `expected`. Returns a new revision or None for a stale comparison.
    /// # Errors
    /// Returns bounds, sealing or transaction failure.
    pub fn save_checked_native_model_preferences(
        &self,
        expected: u64,
        choice: &[u8],
        check: &[u8],
    ) -> Result<Option<u64>, StoreError> {
        let transaction = self.conn.unchecked_transaction()?;
        let revision = self.save_native_model_preferences(expected, Some(choice))?;
        if revision.is_some() {
            self.save_native_model_check(check)?;
        }
        transaction.commit()?;
        Ok(revision)
    }

    fn read_model_preferences(
        &self,
        table: &'static str,
    ) -> Result<(u64, Option<Vec<u8>>), StoreError> {
        let row: Option<(u64, Option<Vec<u8>>)> = self
            .conn
            .query_row(
                &format!("SELECT revision,sealed_content FROM {table} WHERE id=1"),
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let Some((revision, content)) = row else {
            return Ok((0, None));
        };
        Ok((revision, self.unseal_model_settings(content)?))
    }

    fn unseal_model_settings(
        &self,
        content: Option<Vec<u8>>,
    ) -> Result<Option<Vec<u8>>, StoreError> {
        content
            .map(|bytes| {
                if bytes.len() > 64 * 1024 {
                    return Err(invalid("Sealed model settings exceed their bounds"));
                }
                self.sealer
                    .as_ref()
                    .filter(|s| s.kind() == SealerKind::Dpapi)
                    .ok_or_else(|| invalid("Model settings need Windows user encryption"))?
                    .unseal(&bytes)
                    .map_err(|e| StoreError::ToSqlConversionFailure(Box::new(e)))
            })
            .transpose()
    }

    /// Writes earlier-model `content` (None clears) at revision `expected`.
    /// Returns the next revision or None if the comparison failed.
    /// # Errors
    /// Returns bounds, unavailable Windows sealing or write failure.
    pub fn save_model_preferences(
        &self,
        expected: u64,
        content: Option<&[u8]>,
    ) -> Result<Option<u64>, StoreError> {
        self.write_model_preferences("model_preferences", expected, content)
    }

    /// Writes native-choice `content` (None clears) independently at revision
    /// `expected`. Returns the new revision or None if stale.
    /// # Errors
    /// Returns bounds, unavailable Windows sealing or write failure.
    pub fn save_native_model_preferences(
        &self,
        expected: u64,
        content: Option<&[u8]>,
    ) -> Result<Option<u64>, StoreError> {
        self.write_model_preferences("native_model_preferences", expected, content)
    }

    // Table names are fixed by the two internal callers. Bind all row data.
    fn write_model_preferences(
        &self,
        table: &'static str,
        expected: u64,
        content: Option<&[u8]>,
    ) -> Result<Option<u64>, StoreError> {
        if expected >= i64::MAX as u64 {
            return Err(invalid("Model settings exceed their bounds"));
        }
        let sealed = self.seal_model_settings(content)?;
        let changed = if expected == 0 {
            self.conn.execute(&format!("INSERT INTO {table}(id,revision,sealed_content) VALUES(1,1,?1) ON CONFLICT(id) DO NOTHING"), params![sealed])?
        } else {
            self.conn.execute(&format!("UPDATE {table} SET revision=revision+1,sealed_content=?1 WHERE id=1 AND revision=?2"),params![sealed,expected])?
        };
        Ok((changed == 1).then_some(expected + 1))
    }

    fn seal_model_settings(&self, content: Option<&[u8]>) -> Result<Option<Vec<u8>>, StoreError> {
        if content.is_some_and(|bytes| bytes.is_empty() || bytes.len() > 8192) {
            return Err(invalid("Model settings exceed their bounds"));
        }
        let sealer = self
            .sealer
            .as_ref()
            .filter(|s| s.kind() == SealerKind::Dpapi)
            .ok_or_else(|| invalid("Model settings need Windows user encryption"))?;
        content
            .map(|bytes| {
                sealer
                    .seal(bytes)
                    .map_err(|e| StoreError::ToSqlConversionFailure(Box::new(e)))
            })
            .transpose()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_encryption_and_oversized_settings_are_refused() {
        let store = Store::in_memory().unwrap();
        assert_eq!(store.model_preferences().unwrap(), (0, None));
        assert_eq!(store.native_model_preferences().unwrap(), (0, None));
        assert!(store
            .save_native_model_preferences(0, Some(b"fictional"))
            .is_err());
        assert!(store.save_model_preferences(0, Some(b"fictional")).is_err());
        assert!(store
            .save_model_preferences(0, Some(&vec![0; 8193]))
            .is_err());
        assert_eq!(store.model_preferences().unwrap(), (0, None));
    }

    #[cfg(windows)]
    #[test]
    fn choice_is_sealed_and_clear_preserves_revision_without_touching_profile() {
        let store = Store::in_memory()
            .unwrap()
            .with_sealer(waypoint_seal::platform_sealer().unwrap());
        store.save_candidate_profile("candidate facts").unwrap();
        assert_eq!(
            store
                .save_model_preferences(0, Some(b"fictional model"))
                .unwrap(),
            Some(1)
        );
        let raw: Vec<u8> = store
            .conn
            .query_row("SELECT sealed_content FROM model_preferences", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert!(waypoint_seal::is_sealed(&raw));
        assert!(!raw
            .windows(b"fictional model".len())
            .any(|bytes| bytes == b"fictional model"));
        assert_eq!(
            store.model_preferences().unwrap(),
            (1, Some(b"fictional model".to_vec()))
        );
        assert_eq!(
            store.save_model_preferences(0, Some(b"stale")).unwrap(),
            None
        );
        assert_eq!(store.save_model_preferences(1, None).unwrap(), Some(2));
        assert_eq!(store.model_preferences().unwrap(), (2, None));
        assert_eq!(
            store
                .save_model_preferences(0, Some(b"stale after clear"))
                .unwrap(),
            None
        );
        assert_eq!(
            store.candidate_profile().unwrap().as_deref(),
            Some("candidate facts")
        );
    }

    #[cfg(windows)]
    #[test]
    fn native_and_legacy_choices_have_independent_sealed_revisions() {
        let store = Store::in_memory()
            .unwrap()
            .with_sealer(waypoint_seal::platform_sealer().unwrap());
        assert_eq!(
            store.save_model_preferences(0, Some(b"legacy")).unwrap(),
            Some(1)
        );
        assert_eq!(
            store
                .save_native_model_preferences(0, Some(b"native"))
                .unwrap(),
            Some(1)
        );
        assert_eq!(store.save_native_model_preferences(0, None).unwrap(), None);
        let raw: Vec<u8> = store
            .conn
            .query_row(
                "SELECT sealed_content FROM native_model_preferences WHERE id=1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(waypoint_seal::is_sealed(&raw));
        assert_eq!(
            store.native_model_preferences().unwrap(),
            (1, Some(b"native".to_vec()))
        );
        assert_eq!(
            store.save_native_model_preferences(1, None).unwrap(),
            Some(2)
        );
        assert_eq!(store.native_model_preferences().unwrap(), (2, None));
        assert_eq!(
            store.model_preferences().unwrap(),
            (1, Some(b"legacy".to_vec()))
        );
    }

    #[cfg(windows)]
    #[test]
    fn checked_selection_and_sealed_receipt_commit_together() {
        let store = Store::in_memory()
            .unwrap()
            .with_sealer(waypoint_seal::platform_sealer().unwrap());
        assert_eq!(store.native_model_check().unwrap(), None);
        assert!(store
            .save_checked_native_model_preferences(0, b"choice", b"")
            .is_err());
        assert_eq!(store.native_model_preferences().unwrap(), (0, None));
        assert_eq!(
            store
                .save_checked_native_model_preferences(0, b"choice", b"check")
                .unwrap(),
            Some(1)
        );
        assert_eq!(
            store
                .save_checked_native_model_preferences(0, b"stale choice", b"stale check")
                .unwrap(),
            None
        );
        assert_eq!(
            store.native_model_preferences().unwrap(),
            (1, Some(b"choice".to_vec()))
        );
        assert_eq!(store.native_model_check().unwrap(), Some(b"check".to_vec()));
        let raw: Vec<u8> = store
            .conn
            .query_row(
                "SELECT sealed_content FROM native_model_check WHERE id=1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(waypoint_seal::is_sealed(&raw));
    }
}
