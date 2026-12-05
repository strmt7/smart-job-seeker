//! Durable ownership and terminal evidence for source-copy and replay tasks.
use crate::{Store, StoreError};
use rusqlite::{params, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use waypoint_domain::{JobIdentityId, Sha256Digest};

#[derive(Copy, Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum SourceRunKind {
    Copy,
    Preview,
    Rehearsal,
}

impl SourceRunKind {
    fn name(self) -> &'static str {
        match self {
            Self::Copy => "copy",
            Self::Preview => "preview",
            Self::Rehearsal => "rehearsal",
        }
    }
}

#[derive(Copy, Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum SourceRunState {
    Reserved,
    Running,
    Stopping,
    Complete,
    Cancelled,
    Failed,
    Interrupted,
}

impl SourceRunState {
    /// Returns the stable stored source-run state label.
    pub fn name(self) -> &'static str {
        match self {
            Self::Reserved => "reserved",
            Self::Running => "running",
            Self::Stopping => "stopping",
            Self::Complete => "complete",
            Self::Cancelled => "cancelled",
            Self::Failed => "failed",
            Self::Interrupted => "interrupted",
        }
    }

    /// Returns whether the state is reserved, running or stopping.
    pub fn active(self) -> bool {
        matches!(self, Self::Reserved | Self::Running | Self::Stopping)
    }
}

pub const SOURCE_SUMMARY_BYTES: usize = 8 * 1024 * 1024 + 16 * 1024;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SourceRunReceipt {
    pub sha256: Sha256Digest,
    pub bytes: usize,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SourceRun {
    pub task_id: String,
    pub job_id: JobIdentityId,
    pub kind: SourceRunKind,
    pub command_sha256: Sha256Digest,
    pub request_sha256: Option<Sha256Digest>,
    pub state: SourceRunState,
    pub receipt: Option<SourceRunReceipt>,
    pub error: Option<String>,
    pub cleanup_pending: bool,
}

#[derive(Debug)]
pub struct SourceRunOutcome {
    pub state: SourceRunState,
    pub receipt: Option<SourceRunReceipt>,
    pub error: Option<String>,
    pub runtime_drained: bool,
}

const COLUMNS: &str =
    "task_id,job_id,kind,command_sha256,request_sha256,state,summary_sha256,summary_bytes,error,cleanup_pending";

fn digest(row: &Row<'_>, column: usize) -> Result<Option<Sha256Digest>, StoreError> {
    row.get::<_, Option<String>>(column)?
        .map(Sha256Digest::new)
        .transpose()
        .map_err(|_| rusqlite::Error::InvalidQuery)
}

fn read_run(row: &Row<'_>) -> Result<SourceRun, StoreError> {
    let kind = match row.get::<_, String>(2)?.as_str() {
        "copy" => SourceRunKind::Copy,
        "preview" => SourceRunKind::Preview,
        "rehearsal" => SourceRunKind::Rehearsal,
        _ => return Err(rusqlite::Error::InvalidQuery),
    };
    let state = match row.get::<_, String>(5)?.as_str() {
        "reserved" => SourceRunState::Reserved,
        "running" => SourceRunState::Running,
        "stopping" => SourceRunState::Stopping,
        "complete" => SourceRunState::Complete,
        "cancelled" => SourceRunState::Cancelled,
        "failed" => SourceRunState::Failed,
        "interrupted" => SourceRunState::Interrupted,
        _ => return Err(rusqlite::Error::InvalidQuery),
    };
    let receipt = match (digest(row, 6)?, row.get::<_, Option<usize>>(7)?) {
        (None, None) => None,
        (Some(sha256), Some(bytes)) if (1..=SOURCE_SUMMARY_BYTES).contains(&bytes) => {
            Some(SourceRunReceipt { sha256, bytes })
        }
        _ => return Err(rusqlite::Error::InvalidQuery),
    };
    Ok(SourceRun {
        task_id: row.get(0)?,
        job_id: JobIdentityId::new(row.get::<_, String>(1)?)
            .map_err(|_| rusqlite::Error::InvalidQuery)?,
        kind,
        command_sha256: digest(row, 3)?.ok_or(rusqlite::Error::InvalidQuery)?,
        request_sha256: digest(row, 4)?,
        state,
        receipt,
        error: row.get(8)?,
        cleanup_pending: row.get(9)?,
    })
}

impl Store {
    // Cap waits without raising the control connection's shorter allowance.
    // The report worker can retry on its own connection.
    fn write_source_run(
        &self,
        sql: &str,
        args: impl rusqlite::Params,
    ) -> Result<usize, StoreError> {
        use std::time::Duration;
        let timeout: u64 = self
            .conn
            .pragma_query_value(None, "busy_timeout", |row| row.get(0))?;
        if timeout <= 50 {
            return self.conn.execute(sql, args);
        }
        self.set_busy_timeout(Duration::from_millis(50))?;
        let result = self.conn.execute(sql, args);
        self.set_busy_timeout(Duration::from_millis(timeout))?;
        result
    }

    /// Reserves the never-reused task ID (also the generation token), operation
    /// key, job, kind and command digest at `at` Unix seconds. Returns false on
    /// an existing storage conflict; does not start a worker.
    /// # Errors
    /// Reports database reservation failure.
    pub fn reserve_source_run(
        &self,
        task_id: &str,
        operation_key: &str,
        job: &JobIdentityId,
        kind: SourceRunKind,
        command: &Sha256Digest,
        at: i64,
    ) -> Result<bool, StoreError> {
        Ok(self.write_source_run(
            "INSERT INTO source_runs(task_id,operation_key,job_id,kind,command_sha256,started_at)
             VALUES(?1,?2,?3,?4,?5,?6) ON CONFLICT DO NOTHING",
            params![
                task_id,
                operation_key,
                job.as_str(),
                kind.name(),
                command.as_str(),
                at
            ],
        )? == 1)
    }

    /// Returns the retained run with the exact task identity, or None when absent.
    /// # Errors
    /// Reports stored-row read or decoding failure.
    pub fn source_run(&self, task_id: &str) -> Result<Option<SourceRun>, StoreError> {
        self.conn
            .query_row(
                &format!("SELECT {COLUMNS} FROM source_runs WHERE task_id=?1"),
                [task_id],
                read_run,
            )
            .optional()
    }

    /// Returns the retained run for the exact operation key, or None when absent.
    /// # Errors
    /// Reports stored-row read or decoding failure.
    pub fn source_run_for_key(&self, key: &str) -> Result<Option<SourceRun>, StoreError> {
        self.conn
            .query_row(
                &format!("SELECT {COLUMNS} FROM source_runs WHERE operation_key=?1"),
                [key],
                read_run,
            )
            .optional()
    }

    /// Returns the newest run by durable sequence, not wall-clock time.
    /// # Errors
    /// Reports stored-row read or decoding failure.
    pub fn latest_source_run(&self) -> Result<Option<SourceRun>, StoreError> {
        self.conn
            .query_row(
                &format!("SELECT {COLUMNS} FROM source_runs ORDER BY sequence DESC LIMIT 1"),
                [],
                read_run,
            )
            .optional()
    }

    /// Returns the newest finished run for `job` by durable sequence. When
    /// `completed_copy` is true, only completed page copies qualify.
    /// # Errors
    /// Reports stored-row read or decoding failure.
    pub fn latest_finished_source_run(
        &self,
        job: &JobIdentityId,
        completed_copy: bool,
    ) -> Result<Option<SourceRun>, StoreError> {
        self.conn
            .query_row(
                &format!(
                    "SELECT {COLUMNS} FROM source_runs
                     WHERE job_id=?1 AND finished_at IS NOT NULL
                       AND (NOT ?2 OR (kind='copy' AND state='complete'))
                     ORDER BY sequence DESC LIMIT 1"
                ),
                params![job.as_str(), completed_copy],
                read_run,
            )
            .optional()
    }

    /// Binds the request digest to the exact reserved run, sets it running and
    /// marks cleanup pending. Returns false if that reservation no longer matches.
    /// # Errors
    /// Reports a database update failure; this does not start the worker.
    pub fn bind_source_run(&self, id: &str, request: &Sha256Digest) -> Result<bool, StoreError> {
        // Binding runs on the worker connection and can wait for the usual
        // SQLite write timeout without delaying workspace controls.
        Ok(self.conn.execute(
            "UPDATE source_runs SET state='running',request_sha256=?2,cleanup_pending=1
             WHERE task_id=?1 AND state='reserved'",
            params![id, request.as_str()],
        )? == 1)
    }

    /// Marks the exact reserved, running or stopping run as stopping. Returns
    /// false when no active matching run exists; does not terminate a worker.
    /// # Errors
    /// Reports a database update failure.
    pub fn stop_source_run(&self, id: &str) -> Result<bool, StoreError> {
        Ok(self.write_source_run(
            "UPDATE source_runs SET state='stopping' WHERE task_id=?1
             AND state IN ('reserved','running','stopping')",
            [id],
        )? == 1)
    }

    /// Publishes `outcome` at `at` Unix seconds for the exact unfinished run and
    /// request binding. Returns false when the original task/state no longer matches.
    /// The supplied drained flag describes cleanup; the write itself does not drain it.
    /// # Errors
    /// Rejects unsupported terminal outcomes/drain combinations or database update failure.
    pub fn finish_source_run(
        &self,
        id: &str,
        request: Option<&Sha256Digest>,
        outcome: &SourceRunOutcome,
        at: i64,
    ) -> Result<bool, StoreError> {
        if !matches!(
            outcome.state,
            SourceRunState::Complete | SourceRunState::Cancelled | SourceRunState::Failed
        ) || (!outcome.runtime_drained && outcome.state != SourceRunState::Failed)
        {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let receipt = outcome.receipt.as_ref();
        Ok(self.write_source_run(
            "UPDATE source_runs SET state=?3,finished_at=?4,summary_sha256=?5,summary_bytes=?6,error=?7,
               cleanup_pending=CASE WHEN ?8 THEN 0 ELSE cleanup_pending END
             WHERE task_id=?1 AND request_sha256 IS ?2 AND finished_at IS NULL AND (
               ?3='failed' OR (?3='complete' AND state='running') OR (?3='cancelled' AND state='stopping')
             )",
            params![id, request.map(Sha256Digest::as_str), outcome.state.name(), at,
                receipt.map(|value| value.sha256.as_str()), receipt.map(|value| value.bytes), outcome.error,
                outcome.runtime_drained],
        )? == 1)
    }

    /// Marks all unfinished run rows interrupted at `at` Unix seconds,
    /// returning the number changed. The caller must hold the exclusive owner lock.
    /// This update does not establish that workers have stopped.
    /// # Errors
    /// Reports a database update failure.
    pub fn interrupt_source_runs(&self, at: i64) -> Result<usize, StoreError> {
        self.write_source_run(
            "UPDATE source_runs SET state='interrupted',finished_at=?1 WHERE finished_at IS NULL",
            [at],
        )
    }

    /// Returns a retained run marked cleanup pending, or None if no run needs it.
    /// Does not establish that the runtime is still alive.
    /// # Errors
    /// Reports stored-row read or decoding failure.
    pub fn source_run_needing_cleanup(&self) -> Result<Option<SourceRun>, StoreError> {
        self.conn
            .query_row(
                &format!("SELECT {COLUMNS} FROM source_runs WHERE cleanup_pending=1"),
                [],
                read_run,
            )
            .optional()
    }

    /// Records cleanup for the exact finished run and request digest. An optional
    /// recovery receipt or error is accepted only for an interrupted rehearsal with
    /// no existing summary. Returns false when the retained binding does not match.
    /// # Errors
    /// Reports a database update failure; the caller establishes actual cleanup.
    pub fn confirm_source_run_cleanup(
        &self,
        id: &str,
        request: &Sha256Digest,
        recovery: Option<Result<SourceRunReceipt, String>>,
    ) -> Result<bool, StoreError> {
        // The recovery worker owns its connection and can wait for the normal
        // SQLite writer timeout without holding the workspace control loop.
        let recovered = recovery.is_some();
        let (receipt, error) = match recovery {
            Some(Ok(receipt)) => (Some(receipt), None),
            Some(Err(error)) => (None, Some(error)),
            None => (None, None),
        };
        Ok(self.conn.execute(
            "UPDATE source_runs SET cleanup_pending=0,
                summary_sha256=COALESCE(?3,summary_sha256),
                summary_bytes=COALESCE(?4,summary_bytes),
                error=COALESCE(?5,error)
             WHERE task_id=?1 AND request_sha256=?2 AND finished_at IS NOT NULL AND cleanup_pending=1
               AND (NOT ?6 OR (kind='rehearsal' AND state='interrupted' AND summary_sha256 IS NULL))",
            params![id, request.as_str(), receipt.as_ref().map(|value| value.sha256.as_str()),
                receipt.as_ref().map(|value| value.bytes), error, recovered],
        )? == 1)
    }
}
