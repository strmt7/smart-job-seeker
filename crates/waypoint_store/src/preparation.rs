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

impl Store {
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
