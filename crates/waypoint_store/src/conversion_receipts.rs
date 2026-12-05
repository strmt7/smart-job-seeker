//! Durable results for a converted PDF and its exact original document.
use crate::{Store, StoreError};
use rusqlite::{params, OptionalExtension};

/// The source and published PDF identities, with the serialized result.
pub struct ConversionReceipt {
    pub source_document_id: String,
    pub pdf_id: String,
    pub outcome: Vec<u8>,
}

impl Store {
    /// Records the result of `task_id` for `source_document_id` and the newly
    /// published `pdf_id`. The caller owns the transaction that saves the PDF.
    ///
    /// # Errors
    /// Rejects duplicate task or PDF identities and unavailable storage.
    pub fn add_conversion_receipt(
        &self,
        task_id: &str,
        source_document_id: &str,
        pdf_id: &str,
        outcome: &[u8],
    ) -> Result<(), StoreError> {
        let (bytes, sealed) = self.encode_document_receipt(outcome)?;
        self.conn.execute(
            "INSERT INTO conversion_receipts(task_id,source_document_id,pdf_id,outcome,sealed)
             VALUES(?1,?2,?3,?4,?5)",
            params![task_id, source_document_id, pdf_id, bytes, sealed],
        )?;
        Ok(())
    }

    /// Reads the published conversion for `task_id`, or None if it has not
    /// been published or its converted PDF was removed.
    ///
    /// # Errors
    /// Returns a database or stored receipt decoding error.
    pub fn conversion_receipt(
        &self,
        task_id: &str,
    ) -> Result<Option<ConversionReceipt>, StoreError> {
        self.conn
            .query_row(
                "SELECT source_document_id,pdf_id,outcome,sealed FROM conversion_receipts WHERE task_id=?1",
                [task_id],
                |row| {
                    Ok(ConversionReceipt {
                        source_document_id: row.get(0)?,
                        pdf_id: row.get(1)?,
                        outcome: self.decode_document_receipt(row.get(2)?, row.get(3)?)?,
                    })
                },
            )
            .optional()
    }

    /// Migrates existing plaintext conversion outcomes using the workspace's
    /// existing document receipt encoding. Returns the number changed.
    pub(crate) fn seal_conversion_receipts(&self) -> Result<usize, StoreError> {
        let mut migrated = 0;
        loop {
            let row: Option<(String, Vec<u8>)> = self
                .conn
                .query_row(
                    "SELECT task_id,outcome FROM conversion_receipts WHERE sealed=0 LIMIT 1",
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?;
            let Some((id, outcome)) = row else {
                return Ok(migrated);
            };
            let (bytes, sealed) = self.encode_document_receipt(&outcome)?;
            if !sealed {
                return Ok(migrated);
            }
            migrated += self.conn.execute(
                "UPDATE conversion_receipts SET outcome=?1,sealed=1 WHERE task_id=?2 AND sealed=0",
                params![bytes, id],
            )?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversion_migration_preserves_existing_document_and_receipt() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        for migration in &crate::MIGRATIONS[..74] {
            conn.execute_batch(migration).unwrap();
        }
        conn.execute(
            "INSERT INTO documents(id,name,content,sealed,size,created_at)
             VALUES('old-pdf',?1,?2,0,4,1)",
            params![b"Old.pdf".as_slice(), b"%PDF".as_slice()],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO template_edit_receipts(task_id,pdf_id,pending_archive,outcome,sealed)
             VALUES('old-edit','old-pdf',0,?1,0)",
            [b"original edit outcome".as_slice()],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO jobs(id,title,employer,location,state)
             VALUES('old-job','Role','Fixture','','shortlisted')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO reviewed_export_receipts(task_id,request_hash,job_id,document_id,provenance_available,outcome,sealed)
             VALUES(?1,?2,'old-job','old-pdf',0,?3,0)",
            params!["reviewed-02020202020202020202020202020202","2".repeat(64),b"original reviewed outcome".as_slice()],
        ).unwrap();
        let store = Store::migrate(conn).unwrap();
        assert_eq!(
            store.document_content("old-pdf").unwrap().as_deref(),
            Some(b"%PDF".as_slice())
        );
        assert_eq!(
            store
                .template_edit_receipt("old-edit")
                .unwrap()
                .unwrap()
                .outcome,
            b"original edit outcome"
        );
        assert_eq!(
            store
                .reviewed_export_receipt("reviewed-02020202020202020202020202020202")
                .unwrap()
                .unwrap()
                .outcome,
            b"original reviewed outcome"
        );
        assert!(store.conversion_receipt("old-edit").unwrap().is_none());
    }

    #[test]
    fn conversion_publication_is_atomic_and_keeps_original_identity() {
        let store = Store::in_memory().unwrap();
        store
            .add_document("source", "original.txt", b"fictional", 1)
            .unwrap();
        store
            .write_transaction(|| -> Result<(), StoreError> {
                store.add_document("pdf", "original.pdf", b"%PDF", 2)?;
                store.add_conversion_receipt("conversion", "source", "pdf", b"conversion outcome")
            })
            .unwrap();
        let saved = store.conversion_receipt("conversion").unwrap().unwrap();
        assert_eq!(saved.source_document_id, "source");
        assert_eq!(saved.pdf_id, "pdf");
        assert_eq!(saved.outcome, b"conversion outcome");
        assert!(store
            .write_transaction(|| -> Result<(), StoreError> {
                store.add_document("duplicate", "duplicate.pdf", b"%PDF", 3)?;
                store.add_conversion_receipt("conversion", "other-source", "duplicate", b"other")
            })
            .is_err());
        assert!(store.document_info("duplicate").unwrap().is_none());
        assert_eq!(store.documents().unwrap().len(), 2);
        let store = store.with_sealer(std::sync::Arc::new(waypoint_seal::PlaintextSealer));
        assert_eq!(store.seal_conversion_receipts().unwrap(), 1);
        assert_eq!(store.seal_conversion_receipts().unwrap(), 0);

        assert_eq!(
            store
                .conversion_receipt("conversion")
                .unwrap()
                .unwrap()
                .outcome,
            b"conversion outcome"
        );
    }
}
