//! Feature-gated Windows workspace encryption and non-destructive cutover.
use super::*;
use std::{io::Write, sync::Arc};
use waypoint_seal::{Sealer, SealerKind};
use zeroize::Zeroizing;

fn error(message: impl std::fmt::Display) -> WorkspaceError {
    WorkspaceError::Export(format!("Encrypted workspace: {message}"))
}

fn read_key(path: &Path, sealer: &dyn Sealer) -> Result<Zeroizing<[u8; 32]>, WorkspaceError> {
    let metadata = std::fs::symlink_metadata(path)?;
    if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > 16384 {
        return Err(error("key file is not a small regular file"));
    }
    let sealed = std::fs::read(path)?;
    let raw = Zeroizing::new(sealer.unseal(&sealed).map_err(error)?);
    let key: [u8; 32] = raw
        .as_slice()
        .try_into()
        .map_err(|_| error("invalid key length"))?;
    Ok(Zeroizing::new(key))
}

fn create_key(
    dir: &Path,
    target: &Path,
    sealer: &dyn Sealer,
) -> Result<Zeroizing<[u8; 32]>, WorkspaceError> {
    let mut key = Zeroizing::new([0u8; 32]);
    getrandom::fill(key.as_mut()).map_err(|_| error("random generation failed"))?;
    let sealed = sealer.seal(key.as_ref()).map_err(error)?;
    let mut staged = tempfile::Builder::new()
        .prefix(".workspace-key-")
        .tempfile_in(dir)?;
    staged.write_all(&sealed)?;
    staged.as_file().sync_all()?;
    staged
        .persist_noclobber(target)
        .map_err(|failure| failure.error)?;
    Ok(key)
}

impl Workspace {
    /// Opens the existing encrypted workspace for archive reads using its protected key. When
    /// `nowait` is true, uses the non-waiting reader.
    /// # Errors
    /// Reports missing/unavailable protected key, unsupported sealer or database open failure.
    pub(super) fn read_archive_encrypted(
        path: &Path,
        sealer: Option<Arc<dyn Sealer>>,
        nowait: bool,
    ) -> Result<Store, WorkspaceError> {
        let dir = path
            .parent()
            .ok_or_else(|| error("database has no parent directory"))?;
        let sealer = sealer
            .filter(|backend| backend.kind() == SealerKind::Dpapi)
            .ok_or_else(|| error("Windows DPAPI is required"))?;
        let key = read_key(&dir.join("workspace-key.dpapi"), sealer.as_ref())?;
        if nowait {
            Ok(Store::open_existing_encrypted_read_only_nowait(
                path, &key, sealer,
            )?)
        } else {
            Store::open_existing_encrypted_read_only(path, &key, sealer).map_err(error)
        }
    }

    /// Opens the existing protected workspace for the background owner using the supplied or
    /// platform sealer. Does not create a new database.
    /// # Errors
    /// Reports unavailable protection, key read or database open failure.
    pub(super) fn encrypted_background_store(
        path: &Path,
        sealer: Option<Arc<dyn Sealer>>,
    ) -> Result<Store, WorkspaceError> {
        let dir = path
            .parent()
            .ok_or_else(|| error("database has no parent directory"))?;
        let sealer = sealer
            .or_else(waypoint_seal::platform_sealer)
            .filter(|s| s.kind() == SealerKind::Dpapi)
            .ok_or_else(|| error("Windows DPAPI is required"))?;
        let key = read_key(&dir.join("workspace-key.dpapi"), sealer.as_ref())?;
        Ok(Store::open_existing_encrypted_nowait(path, &key, sealer)?)
    }

    /// Open or create an encrypted database. Existing plaintext is copied to a
    /// separate file and retained; an incomplete export is never selected.
    pub fn open_encrypted(dir: &Path) -> Result<Self, WorkspaceError> {
        std::fs::create_dir_all(dir)?;
        let workspace_lock = lock_workspace(dir)?;
        let sealer = waypoint_seal::platform_sealer()
            .filter(|s| s.kind() == SealerKind::Dpapi)
            .ok_or_else(|| error("Windows DPAPI is required"))?;
        let plain = dir.join("jobs.sqlite3");
        let encrypted = dir.join("jobs.encrypted.sqlite3");
        let key_path = dir.join("workspace-key.dpapi");
        if encrypted.exists() && !key_path.exists() {
            return Err(error("database key file is missing"));
        }
        let key = if key_path.exists() {
            read_key(&key_path, sealer.as_ref())?
        } else {
            create_key(dir, &key_path, sealer.as_ref())?
        };
        if !encrypted.exists() && plain.exists() {
            let staging = tempfile::Builder::new()
                .prefix(".workspace-migration-")
                .tempdir_in(dir)?;
            let database = staging.path().join("jobs.encrypted.sqlite3");
            Store::export_plaintext_to_encrypted(&plain, &database, &key).map_err(error)?;
            // Validate schema and migrations before publishing the new path.
            drop(Store::open_encrypted(&database, &key)?);
            std::fs::hard_link(&database, &encrypted)?;
        }
        let mut store = Store::open_encrypted(&encrypted, &key)?.with_sealer(sealer);
        let sealed_now = store.seal_existing_rows()?;
        Ok(Self {
            store,
            registry: default_registry(),
            budgets: ResourceBudgets::default(),
            coverage: CoverageReport::default(),
            last_outcome: None,
            db_path: Some(encrypted),
            sealed_now,
            database_encrypted: true,
            legacy_plaintext: plain.exists(),
            _workspace_lock: Some(workspace_lock),
        })
    }
}

impl SourceRunAccess {
    /// Opens the existing encrypted store bound to this workspace access using its retained path
    /// and supplied sealer.
    /// # Errors
    /// Reports key read/unsealing or database open failure.
    pub(super) fn open_encrypted_store(
        &self,
        sealer: Arc<dyn Sealer>,
    ) -> Result<Store, WorkspaceError> {
        let dir = self
            .path
            .parent()
            .ok_or_else(|| error("database has no parent directory"))?;
        let key = read_key(&dir.join("workspace-key.dpapi"), sealer.as_ref())?;
        Store::open_existing_encrypted(&self.path, &key, sealer).map_err(error)
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn failed_plaintext_migration_can_retry_with_the_sealed_key() {
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path();
        let plain = dir.join("jobs.sqlite3");
        let encrypted = dir.join("jobs.encrypted.sqlite3");
        let key = dir.join("workspace-key.dpapi");
        {
            let mut workspace = Workspace::open(dir).unwrap();
            workspace
                .add_fact("fictional retained experience", FactOrigin::UserAttested)
                .unwrap();
        }
        let original = std::fs::read(&plain).unwrap();
        let incomplete = b"SQLite format 3\0incomplete fictional fixture";
        std::fs::write(&plain, incomplete).unwrap();
        assert!(Workspace::open_encrypted(dir).is_err());
        assert_eq!(std::fs::read(&plain).unwrap(), incomplete);
        assert!(!encrypted.exists());
        assert_eq!(std::fs::read_dir(dir).unwrap().count(), 3);
        let sealed = std::fs::read(&key).unwrap();

        std::fs::write(&plain, &original).unwrap();
        let workspace = Workspace::open_encrypted(dir).unwrap();
        assert_eq!(std::fs::read(&key).unwrap(), sealed);
        assert_eq!(std::fs::read(&plain).unwrap(), original);
        assert_eq!(
            workspace.facts().unwrap()[0].text,
            "fictional retained experience"
        );
        drop(workspace);
        assert_eq!(std::fs::read_dir(dir).unwrap().count(), 4);
    }

    #[test]
    fn encrypted_workspace_preserves_plaintext_source_and_reopens() {
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path();
        let original = dir.join("jobs.sqlite3");
        {
            let mut ws = Workspace::open(dir).unwrap();
            ws.add_fact("fictional migrated qualification", FactOrigin::UserAttested)
                .unwrap();
            let job_id = JobIdentityId::new("fictional-migrated-job").unwrap();
            ws.import_manual_job(
                StoredJob {
                    id: job_id,
                    title: "fictional-position-private".into(),
                    employer: "Example".into(),
                    location: "Remote".into(),
                    state: ApplicationState::Discovered,
                    canonical_url: Some("https://example.org/job".into()),
                    content_hash: None,
                    first_seen: None,
                    last_seen: None,
                    remote: true,
                    source: "user_supplied_url".into(),
                    requisition_id: None,
                    posted_at: None,
                },
                Some("fictional-private-position-description"),
            )
            .unwrap();
            assert!(
                Workspace::open_encrypted(dir).is_err(),
                "second workspace must be refused"
            );
        }
        let mut ws = Workspace::open_encrypted(dir).unwrap();
        assert!(ws.sealing_status().contains("plaintext"));
        assert_eq!(
            ws.facts().unwrap()[0].text,
            "fictional migrated qualification"
        );
        assert!(original.exists());
        assert!(Workspace::open(dir).is_err());
        let encrypted_bytes = std::fs::read(ws.db_path.as_ref().unwrap()).unwrap();
        assert!(!encrypted_bytes.starts_with(b"SQLite format 3"));
        let position = b"fictional-private-position-description";
        assert!(!encrypted_bytes
            .windows(position.len())
            .any(|w| w == position));
        assert_eq!(ws.jobs().unwrap()[0].title, "fictional-position-private");
        let id = JobIdentityId::new("fictional-migrated-job").unwrap();
        let archive = Workspace::open_archive_reader(ws.db_path.as_deref().unwrap()).unwrap();
        assert_eq!(
            archive.facts().unwrap()[0].text,
            ws.facts().unwrap()[0].text
        );
        assert!(archive
            .store
            .set_job_description(&id, Some("forbidden archive write"))
            .is_err());
        assert_eq!(
            ws.job_description(&id).unwrap().as_deref(),
            Some("fictional-private-position-description")
        );
        drop(archive);
        let missing = dir.join("missing").join("jobs.encrypted.sqlite3");
        assert!(Workspace::open_archive_reader(&missing).is_err());
        assert!(!missing.exists());
        ws.store
            .set_job_description(&id, Some("updated fictional description"))
            .unwrap();
        assert!(ws.duplicate_index_pending().unwrap());
        let indexer = ws.duplicate_indexer().unwrap();
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let worker_barrier = barrier.clone();
        let worker = std::thread::spawn(move || {
            worker_barrier.wait();
            indexer.index_next("")
        });
        barrier.wait();
        ws.add_fact("fictional concurrent update", FactOrigin::UserAttested)
            .unwrap();
        let indexed = worker
            .join()
            .unwrap()
            .or_else(|_| ws.index_next_duplicate_job(""))
            .unwrap();
        assert_eq!(indexed.as_deref(), Some("fictional-migrated-job"));
        assert!(!ws.duplicate_index_pending().unwrap());
        let indexer = ws.duplicate_indexer().unwrap();
        drop(ws);
        assert!(
            Workspace::open_encrypted(dir).is_err(),
            "indexer must keep the workspace locked"
        );
        drop(indexer);
        assert!(
            Workspace::open(dir).is_err(),
            "plaintext build must not reopen the retained old database"
        );
        let reopened = Workspace::open_encrypted(dir).unwrap();
        let facts = reopened.facts().unwrap();
        assert!(facts
            .iter()
            .any(|f| f.text == "fictional migrated qualification"));
        assert!(facts
            .iter()
            .any(|f| f.text == "fictional concurrent update"));
    }
}
