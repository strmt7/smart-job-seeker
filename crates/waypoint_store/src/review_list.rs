//! A bounded ordered selection in the workspace database. Only identifiers
//! and revision digests belong here. Selection never grants delivery rights.
use crate::{Store, StoreError};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use waypoint_domain::{JobIdentityId, Sha256Digest};

pub const CAPACITY: usize = 20;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ReviewItem {
    pub job: JobIdentityId,
    pub binding: Sha256Digest,
    pub inspection: Option<String>,
}

#[derive(Default, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ReviewList {
    pub items: Vec<ReviewItem>,
    pub last_edit: Option<Sha256Digest>,
}

impl ReviewList {
    fn validate(&self) -> Result<(), StoreError> {
        if self.items.len() > CAPACITY
            || self.items.iter().enumerate().any(|(i, item)| {
                let id = item.job.as_str();
                id.trim().is_empty()
                    || id.encode_utf16().count() > 200
                    || self.items[..i].iter().any(|prev| prev.job == item.job)
                    || item
                        .inspection
                        .as_ref()
                        .is_some_and(|task| task.is_empty() || task.len() > 200)
            })
        {
            return Err(StoreError::InvalidQuery);
        }
        Ok(())
    }
}

impl Store {
    /// Returns the ordered selection at its revision. An untouched workspace
    /// starts at revision zero. Invalid stored data is never treated as empty.
    pub fn review_list(&self) -> Result<(i64, ReviewList), StoreError> {
        let value = self
            .conn
            .query_row(
                "SELECT revision,contents FROM review_list WHERE id=1",
                [],
                |r| Ok((r.get(0)?, r.get::<_, Vec<u8>>(1)?)),
            )
            .optional()?;
        let Some((revision, bytes)) = value else {
            return Ok((0, ReviewList::default()));
        };
        let list: ReviewList = serde_json::from_slice(&bytes).map_err(|error| {
            StoreError::FromSqlConversionFailure(1, rusqlite::types::Type::Blob, Box::new(error))
        })?;
        list.validate()?;
        Ok((revision, list))
    }

    /// Compare and replace one selection. Returns false on conflicting edits.
    /// The caller can bind this write to a pending task in the same transaction.
    pub fn replace_review_list(
        &self,
        expected: i64,
        list: &ReviewList,
    ) -> Result<bool, StoreError> {
        list.validate()?;
        if !(0..i64::MAX).contains(&expected) {
            return Err(StoreError::InvalidQuery);
        }
        let bytes = serde_json::to_vec(list)
            .map_err(|e| StoreError::ToSqlConversionFailure(Box::new(e)))?;
        let changed = if expected == 0 {
            self.conn.execute(
                "INSERT INTO review_list(id,revision,contents) VALUES(1,1,?1)
                ON CONFLICT(id) DO NOTHING",
                [bytes],
            )?
        } else {
            self.conn.execute(
                "UPDATE review_list SET revision=revision+1,contents=?1 WHERE id=1 AND revision=?2",
                params![bytes, expected],
            )?
        };
        Ok(changed == 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selection() -> ReviewList {
        ReviewList {
            items: vec![ReviewItem {
                job: JobIdentityId::new("fixture-role").unwrap(),
                binding: Sha256Digest::of("fictional revision"),
                inspection: Some("fixture-inspection".into()),
            }],
            last_edit: Some(Sha256Digest::of("edit")),
        }
    }

    #[test]
    fn two_writers_and_reopen_preserve_order_and_cleared_revision() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("jobs.db");
        let first = Store::open(&path).unwrap();
        let second = Store::open(&path).unwrap();
        assert_eq!(first.review_list().unwrap(), (0, ReviewList::default()));
        assert!(first.replace_review_list(0, &selection()).unwrap());
        assert!(!second
            .replace_review_list(0, &ReviewList::default())
            .unwrap());
        assert_eq!(second.review_list().unwrap(), (1, selection()));
        let mut repeated = selection();
        repeated.items.push(repeated.items[0].clone());
        assert!(second.replace_review_list(1, &repeated).is_err());
        assert!(second
            .replace_review_list(1, &ReviewList::default())
            .unwrap());
        assert!(!first.replace_review_list(1, &selection()).unwrap());
        drop((first, second));
        assert_eq!(
            Store::open(&path).unwrap().review_list().unwrap(),
            (2, ReviewList::default())
        );
    }

    #[cfg(feature = "sqlcipher")]
    #[test]
    fn encrypted_selection_reopens_only_under_the_original_key() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("encrypted.db");
        let store = Store::open_encrypted(&path, &[17; 32]).unwrap();
        assert!(store.replace_review_list(0, &selection()).unwrap());
        drop(store);
        assert!(Store::open_encrypted(&path, &[18; 32]).is_err());
        let reopened = Store::open_encrypted(&path, &[17; 32]).unwrap();
        assert_eq!(reopened.review_list().unwrap(), (1, selection()));
    }
}
