use super::{Workspace, WorkspaceError};
use waypoint_domain::{JobIdentityId, Sha256Digest};
use waypoint_store::source_runs::{SourceRun, SourceRunKind, SourceRunOutcome};

impl Workspace {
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
}
