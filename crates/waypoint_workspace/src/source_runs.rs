use super::{default_registry, CoverageReport, ResourceBudgets, Store, Workspace, WorkspaceError};
use std::{fs::File, path::PathBuf};
use waypoint_domain::{JobIdentityId, Sha256Digest};
use waypoint_seal::SealerKind;
use waypoint_store::source_runs::{SourceRun, SourceRunKind, SourceRunOutcome, SourceRunReceipt};

/// A worker attachment holds the owner's existing workspace lock across its
/// work. Opening the database and unsealing its key can run on the worker.
pub struct SourceRunAccess {
    pub(super) path: PathBuf,
    lock: File,
    encrypted: bool,
    sealing: Option<SealerKind>,
}

impl SourceRunAccess {
    /// Consumes this worker access and opens the existing saved workspace with its
    /// protection mode and cloned owner lock. Does not reserve a new source run.
    /// # Errors
    /// Reports unavailable platform protection, encryption support or database opening failure.
    pub fn open(self) -> Result<Workspace, WorkspaceError> {
        let sealer = self
            .sealing
            .map(|kind| {
                waypoint_seal::platform_sealer()
                    .filter(|backend| backend.kind() == kind)
                    .ok_or_else(|| {
                        WorkspaceError::Export("Capture workspace protection is unavailable".into())
                    })
            })
            .transpose()?;
        let store = if self.encrypted {
            #[cfg(feature = "sqlcipher")]
            {
                let sealer = sealer.ok_or_else(|| {
                    WorkspaceError::Export(
                        "Capture workspace encryption requires its platform protection".into(),
                    )
                })?;
                self.open_encrypted_store(sealer)?
            }
            #[cfg(not(feature = "sqlcipher"))]
            return Err(WorkspaceError::Export(
                "Capture worker cannot open an encrypted workspace with this build".into(),
            ));
        } else {
            Store::open_existing(&self.path, sealer)?
        };
        Ok(Workspace {
            store,
            registry: default_registry(),
            budgets: ResourceBudgets::default(),
            coverage: CoverageReport::default(),
            last_outcome: None,
            db_path: Some(self.path),
            sealed_now: 0,
            database_encrypted: self.encrypted,
            legacy_plaintext: false,
            _workspace_lock: Some(self.lock),
        })
    }
}

impl Workspace {
    /// Returns a worker attachment with the saved database path, protection mode
    /// and a cloned owner lock. Does not open a new database connection yet.
    /// # Errors
    /// Rejects unsaved workspaces, missing lock or lock-handle cloning failure.
    pub fn source_run_access(&self) -> Result<SourceRunAccess, WorkspaceError> {
        let path = self.db_path.clone().ok_or_else(|| {
            WorkspaceError::Export("Page copies require a saved workspace".into())
        })?;
        let lock = self
            ._workspace_lock
            .as_ref()
            .ok_or_else(|| WorkspaceError::Export("Capture workspace lock is unavailable".into()))?
            .try_clone()?;
        Ok(SourceRunAccess {
            path,
            lock,
            encrypted: self.database_encrypted,
            sealing: self.store.sealing_kind(),
        })
    }

    /// Reserves the exact never-reused `id`, operation `key`, saved job, kind and
    /// command digest at `at` Unix seconds. False means an existing constraint conflict.
    /// # Errors
    /// Reports stored reservation failure; reservation does not start a worker.
    pub fn reserve_source_run(
        &self,
        id: &str,
        key: &str,
        job: &JobIdentityId,
        kind: SourceRunKind,
        command: &Sha256Digest,
        at: i64,
    ) -> Result<bool, WorkspaceError> {
        Ok(self
            .store
            .reserve_source_run(id, key, job, kind, command, at)?)
    }

    /// Returns the retained run with the exact task identity, or None when absent.
    /// # Errors
    /// Reports stored-row read or decoding failure.
    pub fn source_run(&self, id: &str) -> Result<Option<SourceRun>, WorkspaceError> {
        Ok(self.store.source_run(id)?)
    }

    /// Returns the retained run for the exact operation key, or None when absent.
    /// # Errors
    /// Reports stored-row read or decoding failure.
    pub fn source_run_for_key(&self, key: &str) -> Result<Option<SourceRun>, WorkspaceError> {
        Ok(self.store.source_run_for_key(key)?)
    }

    /// Returns the newest run by durable sequence, not wall-clock time.
    /// # Errors
    /// Reports stored-row read or decoding failure.
    pub fn latest_source_run(&self) -> Result<Option<SourceRun>, WorkspaceError> {
        Ok(self.store.latest_source_run()?)
    }

    /// Returns the newest finished run for `job` by durable sequence. When
    /// `completed_copy` is true, only completed page copies qualify.
    /// # Errors
    /// Reports stored-row read or decoding failure.
    pub fn latest_finished_source_run(
        &self,
        job: &JobIdentityId,
        completed_copy: bool,
    ) -> Result<Option<SourceRun>, WorkspaceError> {
        Ok(self.store.latest_finished_source_run(job, completed_copy)?)
    }

    /// Binds the request digest to the exact reserved run, sets it running and
    /// marks cleanup pending. Returns false if that reservation no longer matches.
    /// # Errors
    /// Reports a database update failure; this does not start the worker.
    pub fn bind_source_run(
        &self,
        id: &str,
        request: &Sha256Digest,
    ) -> Result<bool, WorkspaceError> {
        Ok(self.store.bind_source_run(id, request)?)
    }

    /// Marks the exact reserved, running or stopping run as stopping. Returns
    /// false when no active matching run exists; does not terminate a worker.
    /// # Errors
    /// Reports a database update failure.
    pub fn stop_source_run(&self, id: &str) -> Result<bool, WorkspaceError> {
        Ok(self.store.stop_source_run(id)?)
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
    ) -> Result<bool, WorkspaceError> {
        Ok(self.store.finish_source_run(id, request, outcome, at)?)
    }

    /// Marks unfinished persisted runs interrupted at `at` Unix seconds under
    /// the existing workspace owner lock, returning the number marked.
    /// Does not stop or clean up a runtime.
    /// # Errors
    /// Rejects absent owner lock or database update failure.
    pub fn interrupt_source_runs(&self, at: i64) -> Result<usize, WorkspaceError> {
        if self._workspace_lock.is_none() {
            return Err(WorkspaceError::Export(
                "Capture recovery requires the workspace lock".into(),
            ));
        }
        Ok(self.store.interrupt_source_runs(at)?)
    }

    /// Returns a retained run marked cleanup pending, or None if no run needs it.
    /// Does not establish that the runtime is still alive.
    /// # Errors
    /// Reports stored-row read or decoding failure.
    pub fn source_run_needing_cleanup(&self) -> Result<Option<SourceRun>, WorkspaceError> {
        Ok(self.store.source_run_needing_cleanup()?)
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
    ) -> Result<bool, WorkspaceError> {
        Ok(self
            .store
            .confirm_source_run_cleanup(id, request, recovery)?)
    }
}
