//! Durable request receipts for published reviewed PDFs.

use super::{Store, StoreError};
use rusqlite::{params, OptionalExtension};

/// A saved request binding and its current status response.
pub struct ReviewedExportReceipt {
    pub request_hash: String,
    pub job_id: String,
    pub document_id: String,
    pub provenance_available: bool,
    pub outcome: Vec<u8>,
}

impl Store {
    /// Records a keyed export in the same writer transaction as its PDF.
    /// The job and document must exist in the transaction's workspace.
    pub fn add_reviewed_export_receipt(
        &self,
        task_id: &str,
        request_hash: &str,
        job_id: &str,
        document_id: &str,
        provenance_available: bool,
        outcome: &[u8],
    ) -> Result<(), StoreError> {
        let (outcome, sealed) = self.encode_document_receipt(outcome)?;
        self.conn.execute(
            "INSERT INTO reviewed_export_receipts(
                task_id,request_hash,job_id,document_id,provenance_available,outcome,sealed
             ) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![
                task_id,
                request_hash,
                job_id,
                document_id,
                provenance_available,
                outcome,
                sealed
            ],
        )?;
        Ok(())
    }

    /// Updates the response for an existing exact request after archive collection.
    pub fn finish_reviewed_export_receipt(
        &self,
        task_id: &str,
        request_hash: &str,
        outcome: &[u8],
    ) -> Result<(), StoreError> {
        let (outcome, sealed) = self.encode_document_receipt(outcome)?;
        let changed = self.conn.execute(
            "UPDATE reviewed_export_receipts SET outcome=?1,sealed=?2 WHERE task_id=?3 AND request_hash=?4",
            params![outcome, sealed, task_id, request_hash],
        )?;
        if changed != 1 {
            return Err(StoreError::QueryReturnedNoRows);
        }
        Ok(())
    }

    /// Reads the bound PDF and saved result for the exact `task_id`.
    pub fn reviewed_export_receipt(
        &self,
        task_id: &str,
    ) -> Result<Option<ReviewedExportReceipt>, StoreError> {
        self.conn
            .query_row(
                "SELECT request_hash,job_id,document_id,provenance_available,outcome,sealed
             FROM reviewed_export_receipts WHERE task_id=?1",
                [task_id],
                |row| {
                    Ok(ReviewedExportReceipt {
                        request_hash: row.get(0)?,
                        job_id: row.get(1)?,
                        document_id: row.get(2)?,
                        provenance_available: row.get(3)?,
                        outcome: self.decode_document_receipt(row.get(4)?, row.get(5)?)?,
                    })
                },
            )
            .optional()
    }

    /// Bounds and optionally seals the serialized document workflow `outcome`.
    pub(crate) fn encode_document_receipt(
        &self,
        outcome: &[u8],
    ) -> Result<(Vec<u8>, bool), StoreError> {
        if !(1..=256 * 1024).contains(&outcome.len()) {
            return Err(conversion(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "Invalid document workflow receipt length",
            )));
        }
        match &self.sealer {
            Some(sealer) => Ok((sealer.seal(outcome).map_err(conversion)?, true)),
            None => Ok((outcome.to_vec(), false)),
        }
    }

    /// Reopens the serialized workflow receipt using its saved `sealed` marker.
    pub(crate) fn decode_document_receipt(
        &self,
        bytes: Vec<u8>,
        sealed: bool,
    ) -> Result<Vec<u8>, StoreError> {
        if !sealed {
            return Ok(bytes);
        }
        self.sealer
            .as_ref()
            .ok_or_else(|| conversion(waypoint_seal::SealError::Unavailable))?
            .unseal(&bytes)
            .map_err(conversion)
    }

    /// Seals older plaintext receipts when this workspace enables its sealer.
    pub(crate) fn seal_reviewed_export_receipts(&self) -> Result<usize, StoreError> {
        let mut migrated = 0;
        loop {
            let row: Option<(String, Vec<u8>)> = self
                .conn
                .query_row(
                    "SELECT task_id,outcome FROM reviewed_export_receipts WHERE sealed=0 LIMIT 1",
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?;
            let Some((id, outcome)) = row else {
                return Ok(migrated);
            };
            let (outcome, sealed) = self.encode_document_receipt(&outcome)?;
            if !sealed {
                return Ok(migrated);
            }
            migrated += self.conn.execute(
                "UPDATE reviewed_export_receipts SET outcome=?1,sealed=1 WHERE task_id=?2 AND sealed=0",
                params![outcome, id],
            )?;
        }
    }
}

fn conversion(error: impl std::error::Error + Send + Sync + 'static) -> StoreError {
    StoreError::ToSqlConversionFailure(Box::new(error))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn predecessor_migration_preserves_files_and_accepts_exact_receipts() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        for migration in &crate::MIGRATIONS[..72] {
            connection.execute_batch(migration).unwrap();
        }
        let pdf = b"%PDF-previous fictional file";
        connection
            .execute(
                "INSERT INTO documents(id,name,content,sealed,size,created_at)
             VALUES('old-pdf',?1,?2,0,?3,1)",
                params![b"Previous.pdf".as_slice(), pdf.as_slice(), pdf.len()],
            )
            .unwrap();
        let mut store = Store::migrate(connection).unwrap();
        assert_eq!(
            store.document_content("old-pdf").unwrap().as_deref(),
            Some(&pdf[..])
        );
        assert!(store.reviewed_export_receipt("old-pdf").unwrap().is_none());

        store.upsert_job(&crate::tests_support::job("job")).unwrap();
        let task = "reviewed-02020202020202020202020202020202";
        let hash = "2".repeat(64);
        store
            .add_reviewed_export_receipt(task, &hash, "job", "old-pdf", false, b"pending")
            .unwrap();
        assert!(store
            .finish_reviewed_export_receipt(task, &"0".repeat(64), b"wrong")
            .is_err());
        assert_eq!(
            store
                .reviewed_export_receipt(task)
                .unwrap()
                .unwrap()
                .outcome,
            b"pending"
        );
        store
            .finish_reviewed_export_receipt(task, &hash, b"complete")
            .unwrap();
        let saved = store.reviewed_export_receipt(task).unwrap().unwrap();
        assert_eq!(saved.request_hash, hash);
        assert_eq!(saved.document_id, "old-pdf");
        assert_eq!(saved.outcome, b"complete");
    }
}
