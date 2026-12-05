//! Local candidate document storage using the workspace's active sealer.
use crate::{Store, StoreError};
use rusqlite::{params, OptionalExtension};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentInfo {
    pub id: String,
    pub name: String,
    pub size: usize,
    pub created_at: i64,
}

/// Saved metadata in library order and the count of unreadable rows.
pub struct DocumentLibrary {
    pub documents: Vec<DocumentInfo>,
    pub unreadable: usize,
}

fn conversion(error: impl std::error::Error + Send + Sync + 'static) -> StoreError {
    StoreError::ToSqlConversionFailure(Box::new(error))
}

impl Store {
    /// Inserts the supplied document IDs, names, bytes and creation times in one transaction. A
    /// failure rolls back the batch.
    /// # Errors
    /// Reports seal, duplicate identity or database write failure.
    pub fn add_documents_atomic(
        &self,
        documents: &[(&str, &str, &[u8], i64)],
    ) -> Result<(), StoreError> {
        let transaction = self.conn.unchecked_transaction()?;
        for (id, name, bytes, created_at) in documents {
            self.add_document(id, name, bytes, *created_at)?;
        }
        transaction.commit()?;
        Ok(())
    }
    /// Inserts a new document with its exact name, content and creation time in Unix seconds. Uses
    /// configured sealing when available; does not replace an existing ID.
    /// # Errors
    /// Reports seal, duplicate identity or database write failure.
    pub fn add_document(
        &self,
        id: &str,
        name: &str,
        bytes: &[u8],
        created_at: i64,
    ) -> Result<(), StoreError> {
        let (name, content, sealed) = match &self.sealer {
            Some(sealer) => (
                sealer.seal(name.as_bytes()).map_err(conversion)?,
                sealer.seal(bytes).map_err(conversion)?,
                1,
            ),
            None => (name.as_bytes().to_vec(), bytes.to_vec(), 0),
        };
        self.conn.execute("INSERT INTO documents(id,name,content,sealed,size,created_at) VALUES(?1,?2,?3,?4,?5,?6)", params![id, name, content, sealed, bytes.len() as i64, created_at])?;
        Ok(())
    }

    fn document_name(&self, bytes: &[u8], sealed: bool) -> Result<String, StoreError> {
        let raw = if sealed {
            self.sealer
                .as_ref()
                .ok_or_else(|| conversion(waypoint_seal::SealError::Unavailable))?
                .unseal(bytes)
                .map_err(conversion)?
        } else {
            bytes.to_vec()
        };
        String::from_utf8(raw).map_err(conversion)
    }

    /// Returns the saved document metadata for the exact ID, or None if absent. Does not read the
    /// content bytes.
    /// # Errors
    /// Reports database read, unsealing or metadata decoding failure.
    pub fn document_info(&self, id: &str) -> Result<Option<DocumentInfo>, StoreError> {
        let row: Option<(String, Vec<u8>, bool, i64, i64)> = self
            .conn
            .query_row(
                "SELECT id,name,sealed,size,created_at FROM documents WHERE id=?1",
                [id],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                    ))
                },
            )
            .optional()?;
        row.map(|(id, name, sealed, size, created_at)| {
            Ok(DocumentInfo {
                id,
                name: self.document_name(&name, sealed)?,
                size: usize::try_from(size).map_err(conversion)?,
                created_at,
            })
        })
        .transpose()
    }

    /// Reads all document metadata, newest first, and returns the first read error.
    pub fn documents(&self) -> Result<Vec<DocumentInfo>, StoreError> {
        self.read_document_library(false)
            .map(|library| library.documents)
    }

    /// Reads the displayable metadata and counts unreadable rows separately.
    ///
    /// # Errors
    /// Fails if the database query cannot run or finish. Individual metadata
    /// decoding failures leave the other saved files available in the library.
    pub fn document_library(&self) -> Result<DocumentLibrary, StoreError> {
        self.read_document_library(true)
    }

    fn read_document_library(&self, skip_unreadable: bool) -> Result<DocumentLibrary, StoreError> {
        let mut stmt = self.conn.prepare("SELECT id,name,sealed,size,created_at FROM documents ORDER BY created_at DESC, id DESC")?;
        let mut rows = stmt.query([])?;
        let mut documents = Vec::new();
        let mut unreadable = 0;
        while let Some(row) = rows.next()? {
            let decode = || -> Result<DocumentInfo, StoreError> {
                let size = usize::try_from(row.get::<_, i64>(3)?).map_err(conversion)?;
                let name: Vec<u8> = row.get(1)?;
                Ok(DocumentInfo {
                    id: row.get(0)?,
                    name: self.document_name(&name, row.get(2)?)?,
                    size,
                    created_at: row.get(4)?,
                })
            };
            match decode() {
                Ok(info) => documents.push(info),
                Err(_) if skip_unreadable => unreadable += 1,
                Err(error) => return Err(error),
            }
        }
        Ok(DocumentLibrary {
            documents,
            unreadable,
        })
    }

    /// Returns the original document bytes for the exact saved ID, or None if absent.
    /// # Errors
    /// Reports missing protection, unsealing or database read failure.
    pub fn document_content(&self, id: &str) -> Result<Option<Vec<u8>>, StoreError> {
        let row: Option<(Vec<u8>, bool)> = self
            .conn
            .query_row(
                "SELECT content,sealed FROM documents WHERE id=?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        match row {
            Some((bytes, true)) => Ok(Some(
                self.sealer
                    .as_ref()
                    .ok_or_else(|| conversion(waypoint_seal::SealError::Unavailable))?
                    .unseal(&bytes)
                    .map_err(conversion)?,
            )),
            Some((bytes, false)) => Ok(Some(bytes)),
            None => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_counts_unreadable_rows_and_keeps_exact_readable_documents() {
        let store = Store::in_memory().unwrap();
        for (id, created_at) in [("older", 1), ("bad-name", 2), ("bad-size", 3), ("newer", 4)] {
            store
                .add_document(id, "Fictional file.pdf", id.as_bytes(), created_at)
                .unwrap();
        }
        store
            .conn
            .execute(
                "UPDATE documents SET name=?1 WHERE id='bad-name'",
                [&[0xffu8][..]],
            )
            .unwrap();
        store
            .conn
            .execute("UPDATE documents SET size=-1 WHERE id='bad-size'", [])
            .unwrap();
        let library = store.document_library().unwrap();
        assert_eq!(library.unreadable, 2);
        assert_eq!(
            library
                .documents
                .iter()
                .map(|doc| doc.id.as_str())
                .collect::<Vec<_>>(),
            ["newer", "older"]
        );
        assert_eq!(store.document_content("newer").unwrap().unwrap(), b"newer");
        assert!(store.documents().is_err());
        store.conn.execute("DROP TABLE documents", []).unwrap();
        assert!(store.document_library().is_err());
    }

    #[test]
    fn file_round_trip_and_missing_file() {
        let store = Store::in_memory().unwrap();
        let contents = [0, 1, 255, 4];
        store
            .add_document("one", "Résumé.pdf", &contents, 7)
            .unwrap();
        assert_eq!(store.documents().unwrap()[0].name, "Résumé.pdf");
        assert_eq!(
            store.document_content("one").unwrap(),
            Some(contents.to_vec())
        );
        assert_eq!(store.document_content("missing").unwrap(), None);
        assert_eq!(
            store.document_info("one").unwrap(),
            Some(store.documents().unwrap().remove(0))
        );
        assert_eq!(store.document_info("missing").unwrap(), None);
    }

    #[test]
    fn paired_export_rolls_back_if_either_document_cannot_be_saved() {
        let store = Store::in_memory().unwrap();
        store.add_document("existing", "original", b"x", 1).unwrap();
        assert!(store
            .add_documents_atomic(&[
                ("new", "draft.docx", b"docx", 2),
                ("existing", "draft.pdf", b"pdf", 2)
            ])
            .is_err());
        assert!(store.document_content("new").unwrap().is_none());
        assert_eq!(store.document_content("existing").unwrap().unwrap(), b"x");
    }

    #[test]
    fn validation_and_document_writes_hold_one_writer_reservation() {
        let folder = tempfile::tempdir().unwrap();
        let database = folder.path().join("document-test.sqlite3");
        let store = Store::open(&database).unwrap();
        let other = Store::open_existing_nowait(&database, None).unwrap();
        store
            .add_document("source", "original.docx", b"source", 1)
            .unwrap();

        let failed = store.write_transaction(|| {
            assert_eq!(
                store.document_content("source")?.as_deref(),
                Some(b"source".as_slice())
            );
            let blocked = other
                .add_document("rival", "other.pdf", b"rival", 2)
                .unwrap_err();
            assert!(crate::is_database_busy(&blocked));
            store.add_document("edited", "edited.docx", b"docx", 3)?;
            store.add_document("source", "edited.pdf", b"pdf", 3)?;
            Ok::<_, StoreError>(())
        });
        assert!(failed.is_err());
        assert!(other.document_info("edited").unwrap().is_none());
        assert_eq!(
            other.document_content("source").unwrap().as_deref(),
            Some(b"source".as_slice())
        );

        store
            .write_transaction(|| {
                store.add_document("edited", "edited.docx", b"docx", 3)?;
                store.add_document("converted", "edited.pdf", b"pdf", 3)
            })
            .unwrap();
        assert_eq!(other.documents().unwrap().len(), 3);
    }

    #[cfg(windows)]
    #[test]
    fn dpapi_seals_new_and_migrated_files() {
        let mut store = Store::in_memory().unwrap();
        store
            .add_document("old", "private-name.txt", b"private-content", 1)
            .unwrap();
        store = store.with_sealer(waypoint_seal::platform_sealer().unwrap());
        assert_eq!(store.seal_existing_rows().unwrap(), 1);
        store
            .add_document("new", "new-private.txt", b"new-private-content", 2)
            .unwrap();
        for id in ["old", "new"] {
            let (name, content, sealed): (Vec<u8>, Vec<u8>, bool) = store
                .conn
                .query_row(
                    "SELECT name,content,sealed FROM documents WHERE id=?1",
                    [id],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .unwrap();
            assert!(sealed);
            assert!(waypoint_seal::is_sealed(&name));
            assert!(waypoint_seal::is_sealed(&content));
        }
        assert_eq!(
            store.document_content("old").unwrap().unwrap(),
            b"private-content"
        );
        assert_eq!(store.documents().unwrap().len(), 2);
        assert_eq!(
            store.document_info("new").unwrap().unwrap().name,
            "new-private.txt"
        );
        assert!(store.has_sealed_material().unwrap());
    }
}
