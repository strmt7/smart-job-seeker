//! Durable collection results for published reviewed template edits.
use crate::{Store, StoreError};
use rusqlite::{params, OptionalExtension};

/// The published PDF identity and its saved edit response.
pub struct TemplateEditReceipt {
    pub pdf_id: String,
    pub outcome: Vec<u8>,
}

impl Store {
    /// Writes the edit `outcome` for `task_id` alongside the new `pdf_id`.
    /// The caller includes the new receipt and all edited files in one transaction.
    pub fn add_template_edit_receipt(
        &self,
        task_id: &str,
        pdf_id: &str,
        pending_archive: bool,
        outcome: &[u8],
    ) -> Result<(), StoreError> {
        let (bytes, sealed) = self.encode_document_receipt(outcome)?;
        self.conn.execute(
            "INSERT INTO template_edit_receipts(task_id,pdf_id,pending_archive,outcome,sealed)
             VALUES(?1,?2,?3,?4,?5)",
            params![task_id, pdf_id, pending_archive, bytes, sealed],
        )?;
        Ok(())
    }

    /// Returns the published result for `task_id` when the saved PDF still exists.
    pub fn template_edit_receipt(
        &self,
        task_id: &str,
    ) -> Result<Option<TemplateEditReceipt>, StoreError> {
        self.conn
            .query_row(
                "SELECT pdf_id,outcome,sealed FROM template_edit_receipts WHERE task_id=?1",
                [task_id],
                |row| {
                    Ok(TemplateEditReceipt {
                        pdf_id: row.get(0)?,
                        outcome: self.decode_document_receipt(row.get(1)?, row.get(2)?)?,
                    })
                },
            )
            .optional()
    }

    /// Finalizes the pending `task_id` receipt for the exact `pdf_id`, dropping retry inputs.
    pub fn finish_template_edit_receipt(
        &self,
        task_id: &str,
        pdf_id: &str,
        outcome: &[u8],
    ) -> Result<(), StoreError> {
        let (bytes, sealed) = self.encode_document_receipt(outcome)?;
        let changed = self.conn.execute(
            "UPDATE template_edit_receipts SET pending_archive=0,outcome=?3,sealed=?4
             WHERE task_id=?1 AND pdf_id=?2 AND pending_archive=1",
            params![task_id, pdf_id, bytes, sealed],
        )?;
        if changed != 1 {
            return Err(StoreError::QueryReturnedNoRows);
        }
        Ok(())
    }

    /// Returns the most recently published edit with a pending job record.
    pub fn pending_template_edit_archive(&self) -> Result<Option<String>, StoreError> {
        self.conn
            .query_row(
                "SELECT task_id FROM template_edit_receipts WHERE pending_archive=1
             ORDER BY publication_id DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()
    }

    /// Seals existing plaintext receipts when the workspace enables its sealer.
    pub(crate) fn seal_template_edit_receipts(&self) -> Result<usize, StoreError> {
        let mut migrated = 0;
        loop {
            let row: Option<(String, Vec<u8>)> = self
                .conn
                .query_row(
                    "SELECT task_id,outcome FROM template_edit_receipts WHERE sealed=0 LIMIT 1",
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
                "UPDATE template_edit_receipts SET outcome=?1,sealed=1 WHERE task_id=?2 AND sealed=0",
                params![bytes, id],
            )?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previous_schema_preserves_documents_and_reviewed_exports() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        for migration in &crate::MIGRATIONS[..73] {
            connection.execute_batch(migration).unwrap();
        }
        connection
            .execute(
                "INSERT INTO documents(id,name,content,sealed,size,created_at)
             VALUES('old-pdf',?1,?2,0,4,1)",
                params![b"Old.pdf".as_slice(), b"%PDF".as_slice()],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO jobs(id,title,employer,location,state)
             VALUES('old-job','Role','Fixture','','shortlisted')",
                [],
            )
            .unwrap();
        connection.execute(
            "INSERT INTO reviewed_export_receipts(task_id,request_hash,job_id,document_id,provenance_available,outcome,sealed)
             VALUES(?1,?2,'old-job','old-pdf',0,?3,0)",
            params!["reviewed-02020202020202020202020202020202", "2".repeat(64), b"previous outcome".as_slice()],
        ).unwrap();
        let store = Store::migrate(connection).unwrap();
        assert_eq!(
            store.document_content("old-pdf").unwrap().as_deref(),
            Some(b"%PDF".as_slice())
        );
        assert_eq!(
            store
                .reviewed_export_receipt("reviewed-02020202020202020202020202020202")
                .unwrap()
                .unwrap()
                .outcome,
            b"previous outcome",
        );
        assert!(store.pending_template_edit_archive().unwrap().is_none());
    }

    #[test]
    fn receipt_pending_order_and_finalization_preserve_exact_results() {
        let store = Store::in_memory().unwrap();
        for (task, pdf) in [("older-edit", "older-pdf"), ("latest-edit", "latest-pdf")] {
            store
                .write_transaction(|| -> Result<(), StoreError> {
                    store.add_document(pdf, "Fictional.pdf", b"%PDF", 1)?;
                    store.add_template_edit_receipt(task, pdf, true, b"pending")?;
                    Ok(())
                })
                .unwrap();
        }
        let store = store.with_sealer(std::sync::Arc::new(waypoint_seal::PlaintextSealer));
        assert_eq!(store.seal_template_edit_receipts().unwrap(), 2);
        assert_eq!(store.seal_template_edit_receipts().unwrap(), 0);
        assert_eq!(
            store.pending_template_edit_archive().unwrap().as_deref(),
            Some("latest-edit")
        );
        assert!(store
            .finish_template_edit_receipt("latest-edit", "older-pdf", b"wrong")
            .is_err());
        store
            .finish_template_edit_receipt("latest-edit", "latest-pdf", b"complete")
            .unwrap();
        assert_eq!(
            store.pending_template_edit_archive().unwrap().as_deref(),
            Some("older-edit")
        );
        let receipt = store.template_edit_receipt("latest-edit").unwrap().unwrap();
        assert_eq!(receipt.pdf_id, "latest-pdf");
        assert_eq!(receipt.outcome, b"complete");
        assert!(store
            .finish_template_edit_receipt("latest-edit", "latest-pdf", b"other")
            .is_err());
        assert!(store
            .write_transaction(|| -> Result<(), StoreError> {
                store.add_document("duplicate-pdf", "Unexpected.pdf", b"%PDF", 2)?;
                store.add_template_edit_receipt(
                    "latest-edit",
                    "duplicate-pdf",
                    true,
                    b"duplicate",
                )?;
                Ok(())
            })
            .is_err());
        assert!(store.document_content("duplicate-pdf").unwrap().is_none());
    }
}
