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

    pub fn source_run(&self, id: &str) -> Result<Option<SourceRun>, WorkspaceError> {
        Ok(self.store.source_run(id)?)
    }

    pub fn source_run_for_key(&self, key: &str) -> Result<Option<SourceRun>, WorkspaceError> {
        Ok(self.store.source_run_for_key(key)?)
    }

    pub fn latest_source_run(&self) -> Result<Option<SourceRun>, WorkspaceError> {
        Ok(self.store.latest_source_run()?)
    }

    pub fn latest_finished_source_run(
        &self,
        job: &JobIdentityId,
        completed_copy: bool,
    ) -> Result<Option<SourceRun>, WorkspaceError> {
        Ok(self.store.latest_finished_source_run(job, completed_copy)?)
    }

    pub fn bind_source_run(
        &self,
        id: &str,
        request: &Sha256Digest,
    ) -> Result<bool, WorkspaceError> {
        Ok(self.store.bind_source_run(id, request)?)
    }

    pub fn stop_source_run(&self, id: &str) -> Result<bool, WorkspaceError> {
        Ok(self.store.stop_source_run(id)?)
    }

    pub fn finish_source_run(
        &self,
        id: &str,
        request: Option<&Sha256Digest>,
        outcome: &SourceRunOutcome,
        at: i64,
    ) -> Result<bool, WorkspaceError> {
        Ok(self.store.finish_source_run(id, request, outcome, at)?)
    }

    /// Startup reconciliation runs under the same lock used for job and attempt writes.
    pub fn interrupt_source_runs(&self, at: i64) -> Result<usize, WorkspaceError> {
        if self._workspace_lock.is_none() {
            return Err(WorkspaceError::Export(
                "Capture recovery requires the workspace lock".into(),
            ));
        }
        Ok(self.store.interrupt_source_runs(at)?)
    }

    pub fn source_run_needing_cleanup(&self) -> Result<Option<SourceRun>, WorkspaceError> {
        Ok(self.store.source_run_needing_cleanup()?)
    }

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
