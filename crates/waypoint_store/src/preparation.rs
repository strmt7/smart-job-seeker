//! Durable document work. Store only identities, immutable input digests
//! and typed outcomes. Draft text belongs in the existing sealed draft store.
use crate::{Store, StoreError};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use waypoint_domain::{ApplicationState, JobIdentityId, Sha256Digest};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Running,
    Pausing,
    Paused,
    Stopping,
    Stopped,
    Finished,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Waiting,
    Drafting,
    Saved,
    Duplicate,
    CheckDuplicates,
    Unavailable,
    Changed,
    Failed,
    Interrupted,
    Historical,
    Cancelled,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DocumentWork {
    pub job: JobIdentityId,
    pub kind: String,
    pub task: String,
    pub binding: Option<Sha256Digest>,
    pub preferred: Option<JobIdentityId>,
    pub outcome: Outcome,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    pub request_id: String,
    pub command: Sha256Digest,
    pub candidate: Sha256Digest,
    pub phase: Phase,
    pub documents: Vec<DocumentWork>,
}

impl Batch {
    pub fn active(&self) -> bool {
        !matches!(self.phase, Phase::Stopped | Phase::Finished)
    }

    fn validate(&self) -> Result<(), StoreError> {
        let docs = &self.documents;
        if docs.is_empty()
            || docs.len() > 20
            || self.request_id.is_empty()
            || self.request_id.len() > 64
            || docs
                .iter()
                .filter(|d| d.outcome == Outcome::Drafting)
                .count()
                > 1
            || docs.iter().enumerate().any(|(i, d)| {
                !matches!(d.kind.as_str(), "cv" | "cover_letter")
                    || d.task.len() != 34
                    || !d.task.starts_with("b-")
                    || !d.task[2..].bytes().all(|b| b.is_ascii_hexdigit())
                    || docs[..i]
                        .iter()
                        .any(|r| r.task == d.task || (r.job == d.job && r.kind == d.kind))
                    || (matches!(d.outcome, Outcome::Drafting | Outcome::Waiting)
                        && (!self.active()
                            || d.binding.is_none()
                            || d.preferred.as_ref() != Some(&d.job)))
            })
        {
            return Err(StoreError::InvalidQuery);
        }
        Ok(())
    }
}

/// Latest explicitly reviewed PDF. Older exports stay accessible in history.
pub struct PreparedPdf {
    pub task: String,
    pub document: String,
    pub digest: String,
    pub text_matches: bool,
}

/// The PDF and its immutable job and candidate context at publication.
pub struct PublishedPdf<'a> {
    pub document: &'a str,
    pub job: &'a JobIdentityId,
    pub kind: &'a str,
    pub context: &'a str,
    pub digest: &'a str,
    pub text_matches: bool,
}

/// An original upload has no origin row. Pre-upgrade edits need the sealed receipt.
pub enum PdfOrigin {
    Reviewed {
        job: String,
        kind: String,
        context: String,
        digest: String,
        draft: Option<String>,
        template_task: Option<String>,
    },
    LegacyExport {
        job: String,
    },
    TemplateReceipt {
        task: String,
    },
}

impl Store {
    /// Resolve ownership even when the caller opened the saved draft library.
    pub fn preparation_for_draft(&self, draft: &str) -> Result<Option<String>, StoreError> {
        self.conn
            .query_row(
                "SELECT request_id FROM preparation_children WHERE draft_id=?1",
                [draft],
                |r| r.get(0),
            )
            .optional()
    }

    /// Return identifiers only. Reading the PDF or archived text requires a separate check.
    pub fn prepared_pdf(&self, draft: &str) -> Result<Option<PreparedPdf>, StoreError> {
        self.conn.query_row(
            "SELECT r.task_id,r.document_id,o.pdf_sha256,o.text_matches
             FROM preparation_children AS c JOIN reviewed_export_receipts AS r ON r.task_id=c.export_id
             JOIN job_pdf_origins AS o ON o.document_id=r.document_id AND o.job_id=r.job_id AND o.draft_id=c.draft_id
             WHERE c.draft_id=?1",
            [draft], |r| Ok(PreparedPdf {
                task: r.get(0)?, document: r.get(1)?, digest: r.get(2)?, text_matches: r.get(3)?
            }),
        ).optional()
    }

    /// Look up the exact saved ID. Older template receipts retain their job in sealed content.
    pub fn pdf_origin(&self, document: &str) -> Result<Option<PdfOrigin>, StoreError> {
        let origin = self
            .conn
            .query_row(
                "SELECT job_id,kind,context_sha256,pdf_sha256,draft_id,
                        CASE WHEN kind='template' THEN
                            (SELECT task_id FROM template_edit_receipts WHERE pdf_id=?1)
                        END
                 FROM job_pdf_origins WHERE document_id=?1",
                [document],
                |r| {
                    let job = r.get(0)?;
                    let kind: String = r.get(1)?;
                    if kind == "legacy" {
                        return Ok(PdfOrigin::LegacyExport { job });
                    }
                    Ok(PdfOrigin::Reviewed {
                        job,
                        kind,
                        context: r.get(2)?,
                        digest: r.get(3)?,
                        draft: r.get(4)?,
                        template_task: r.get(5)?,
                    })
                },
            )
            .optional()?;
        if origin.is_some() {
            return Ok(origin);
        }
        self.conn
            .query_row(
                "SELECT task_id FROM template_edit_receipts WHERE pdf_id=?1",
                [document],
                |r| Ok(PdfOrigin::TemplateReceipt { task: r.get(0)? }),
            )
            .optional()
    }

    /// Record every job-specific PDF inside its publication transaction. For a batch,
    /// advance its latest pointer only for the same draft, kind, job and keyed receipt.
    pub fn record_job_pdf(
        &self,
        pdf: PublishedPdf<'_>,
        batch: Option<(&str, &str, &str)>,
    ) -> Result<(), StoreError> {
        if self.conn.is_autocommit() {
            return Err(StoreError::InvalidQuery);
        }
        if let Some((request, draft, export)) = batch {
            let changed = self.conn.execute(
                "UPDATE preparation_children SET export_id=?3
                 WHERE request_id=?1 AND draft_id=?2 AND EXISTS (
                     SELECT 1 FROM generated_drafts AS d
                     JOIN reviewed_export_receipts AS r ON r.job_id=d.job_id
                     WHERE d.id=?2 AND r.task_id=?3 AND r.provenance_available=1
                       AND d.job_id=?4 AND d.kind=?5 AND r.document_id=?6
                 )",
                params![
                    request,
                    draft,
                    export,
                    pdf.job.as_str(),
                    pdf.kind,
                    pdf.document
                ],
            )?;
            if changed != 1 {
                return Err(StoreError::QueryReturnedNoRows);
            }
        }
        self.conn.execute(
            "INSERT INTO job_pdf_origins
             (document_id,job_id,kind,context_sha256,pdf_sha256,draft_id,text_matches)
             VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![
                pdf.document,
                pdf.job.as_str(),
                pdf.kind,
                pdf.context,
                pdf.digest,
                batch.map(|(_, draft, _)| draft),
                pdf.text_matches
            ],
        )?;
        Ok(())
    }

    /// Resolve the entire confirmed component using the same evidence as
    /// delivery. Conflicting preferences, cycles and uncertain prior attempts
    /// require review. Never infer identity from title or employer alone.
    pub fn preparation_owner(
        &self,
        job: &JobIdentityId,
    ) -> Result<Option<(JobIdentityId, Sha256Digest)>, StoreError> {
        let Some(row) = self.get_job(job)? else {
            return Ok(None);
        };
        if !matches!(
            row.state,
            ApplicationState::Shortlisted | ApplicationState::Prepared
        ) {
            return Ok(None);
        }
        let Ok(group) = crate::email_handoff::related_jobs(&self.conn, job.as_str(), row.state)
        else {
            return Ok(None);
        };
        // A chain of "same" decisions must not erase a conflicting
        // "different" decision inside that component.
        let mut members = group.iter().collect::<Vec<_>>();
        members.sort_unstable();
        let ids = serde_json::to_string(&members)
            .map_err(|e| StoreError::ToSqlConversionFailure(Box::new(e)))?;
        if group.len() > 1
            && self.conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM possible_duplicates
             WHERE job_a IN (SELECT value FROM json_each(?1))
               AND job_b IN (SELECT value FROM json_each(?1)) AND status='different')",
                [&ids],
                |r| r.get::<_, bool>(0),
            )?
        {
            return Ok(None);
        }
        let mut preferred = None;
        for id in &group {
            if !self.has_duplicate_hold(id)? {
                if preferred.is_some() {
                    return Ok(None);
                }
                preferred = Some(JobIdentityId::new(id).map_err(|_| StoreError::InvalidQuery)?);
            }
        }
        Ok(preferred.map(|id| (id, Sha256Digest::of(&ids))))
    }

    /// The latest receipt remains visible when its initiating tab closes.
    pub fn latest_preparation_id(&self) -> Result<Option<String>, StoreError> {
        self.conn
            .query_row(
                "SELECT request_id FROM preparation_batches ORDER BY rowid DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()
    }

    /// Read by original request, or return the single unfinished batch.
    pub fn preparation_batch(
        &self,
        request: Option<&str>,
    ) -> Result<Option<(i64, Batch)>, StoreError> {
        let decode = |row: &rusqlite::Row<'_>| -> rusqlite::Result<_> {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, bool>(2)?,
                row.get::<_, Vec<u8>>(3)?,
            ))
        };
        let row = match request {
            Some(id) => self.conn.query_row(
                "SELECT request_id,revision,active,contents FROM preparation_batches WHERE request_id=?1",
                [id], decode,
            ),
            None => self.conn.query_row(
                "SELECT request_id,revision,active,contents FROM preparation_batches WHERE active=1",
                [], decode,
            ),
        }.optional()?;
        let Some((id, revision, active, bytes)) = row else {
            return Ok(None);
        };
        let batch: Batch = serde_json::from_slice(&bytes).map_err(|e| {
            StoreError::FromSqlConversionFailure(3, rusqlite::types::Type::Blob, Box::new(e))
        })?;
        batch.validate()?;
        if batch.request_id != id || batch.active() != active {
            return Err(StoreError::InvalidQuery);
        }
        Ok(Some((revision, batch)))
    }

    /// Version zero admits one new request. Only an active request at its
    /// exact version can advance. No replacement can revive a terminal row.
    pub fn save_preparation(&self, expected: i64, batch: &Batch) -> Result<bool, StoreError> {
        batch.validate()?;
        let bytes = serde_json::to_vec(batch)
            .map_err(|e| StoreError::ToSqlConversionFailure(Box::new(e)))?;
        let changed = if expected == 0 {
            self.conn.execute("INSERT INTO preparation_batches(request_id,revision,active,contents) VALUES(?1,1,?2,?3) ON CONFLICT DO NOTHING",params![batch.request_id,batch.active(),bytes])?
        } else {
            self.conn.execute("UPDATE preparation_batches SET revision=revision+1,active=?2,contents=?3 WHERE request_id=?1 AND revision=?4 AND active=1",params![batch.request_id,batch.active(),bytes,expected])?
        };
        Ok(changed == 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;
    use serde_json::json;

    #[test]
    fn upgrading_preserves_draft_ownership_and_never_steals_a_child() {
        let conn = Connection::open_in_memory().unwrap();
        for migration in &crate::MIGRATIONS[..83] {
            conn.execute_batch(migration).unwrap();
        }
        let parent = format!("b-{}", "a".repeat(32));
        let draft = format!("b-{}", "b".repeat(32));
        let bytes = serde_json::to_vec(&json!({"documents":[{"task":draft}]})).unwrap();
        conn.execute(
            "INSERT INTO preparation_batches VALUES(?1,4,0,?2)",
            params![parent, bytes],
        )
        .unwrap();
        conn.execute_batch(
            "INSERT INTO jobs(id,title,employer,location,state)
                 VALUES('old-job','Analyst','Example','Remote','Shortlisted');
             INSERT INTO documents(id,name,content,sealed,size,created_at)
                 VALUES('old-pdf',X'41',X'42',0,1,1);
             INSERT INTO reviewed_export_receipts
                 (task_id,request_hash,job_id,document_id,provenance_available,outcome,sealed)
                 VALUES('reviewed-02020202020202020202020202020202',hex(zeroblob(32)),
                        'old-job','old-pdf',1,X'01',0);",
        )
        .unwrap();
        let db = Store::migrate(conn).unwrap();
        assert!(matches!(db.pdf_origin("old-pdf").unwrap(),
            Some(PdfOrigin::LegacyExport { job }) if job == "old-job"));
        assert!(db.pdf_origin("user-pdf").unwrap().is_none());
        assert_eq!(
            db.preparation_for_draft(&draft).unwrap().as_ref(),
            Some(&parent)
        );
        assert!(db.prepared_pdf(&draft).unwrap().is_none());
        assert!(db
            .conn
            .execute(
                "INSERT INTO preparation_batches VALUES('other',1,0,?1) ON CONFLICT DO NOTHING",
                [&bytes],
            )
            .is_err());
        assert_eq!(db.latest_preparation_id().unwrap(), Some(parent));
        assert!(db.preparation_for_draft("outside").unwrap().is_none());
    }

    #[test]
    fn only_a_matching_publication_can_replace_a_prepared_pdf() {
        let mut db = Store::in_memory().unwrap();
        db.upsert_job(&crate::tests_support::job("job")).unwrap();
        db.upsert_job(&crate::tests_support::job("other")).unwrap();
        let job = JobIdentityId::new("job").unwrap();
        let other = JobIdentityId::new("other").unwrap();
        let draft = format!("b-{}", "c".repeat(32));
        let bytes = serde_json::to_vec(&json!({"documents":[{"task":draft}]})).unwrap();
        db.conn
            .execute(
                "INSERT INTO preparation_batches VALUES('request',1,0,?1)",
                [&bytes],
            )
            .unwrap();
        db.conn
            .execute(
                "INSERT INTO generated_drafts(id,job_id,kind,created_at,sealed_content)
            VALUES(?1,'job','cv',1,X'01')",
                [&draft],
            )
            .unwrap();
        let hash = "1".repeat(64);
        let task = "reviewed-02020202020202020202020202020202";
        db.add_document("pdf", "output.pdf", b"%PDF-1", 1).unwrap();
        db.add_document("another", "output.pdf", b"%PDF-1", 1)
            .unwrap();
        db.add_reviewed_export_receipt(task, &hash, "job", "pdf", true, b"saved")
            .unwrap();
        let publish = |parent, owner, kind, document, digest| {
            db.write_transaction(|| {
                db.record_job_pdf(
                    PublishedPdf {
                        document,
                        job: owner,
                        kind,
                        context: &hash,
                        digest,
                        text_matches: true,
                    },
                    Some((parent, &draft, task)),
                )
            })
        };
        assert!(publish("other", &job, "cv", "pdf", &hash).is_err());
        assert!(publish("request", &other, "cv", "pdf", &hash).is_err());
        assert!(publish("request", &job, "cover_letter", "pdf", &hash).is_err());
        assert!(publish("request", &job, "cv", "another", &hash).is_err());
        assert!(publish("request", &job, "cv", "pdf", "short").is_err());
        assert!(db.pdf_origin("pdf").unwrap().is_none());
        let attached: Option<String> = db
            .conn
            .query_row(
                "SELECT export_id FROM preparation_children WHERE draft_id=?1",
                [&draft],
                |r| r.get(0),
            )
            .unwrap();
        assert!(attached.is_none());
        publish("request", &job, "cv", "pdf", &hash).unwrap();
        assert_eq!(db.prepared_pdf(&draft).unwrap().unwrap().document, "pdf");
        assert!(db.pdf_origin("another").unwrap().is_none());
        assert!(matches!(db.pdf_origin("pdf").unwrap(),
            Some(PdfOrigin::Reviewed { draft: Some(owner), .. }) if owner == draft));
    }
}
