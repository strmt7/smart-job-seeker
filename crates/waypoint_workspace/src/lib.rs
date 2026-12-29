//! End-to-end orchestration (the wire between the verified components).
//!
//! Before this crate the platform had correct parts that were never connected:
//! connectors could parse, the store could persist, search could filter — but
//! nothing ran discovery → dedup → store → ranked search as one operation.
//! This is that operation, and it is where the product's honesty rules become
//! observable behaviour:
//!
//! - A source that policy forbids, a fetch that fails, a parser that drifts and
//!   a budget that is exhausted are each reported as *degraded coverage with a
//!   reason* — never as "0 jobs found".
//! - URLs arriving inside third-party payloads are re-validated before storage.
//! - Re-discovery never regresses an application the user already advanced.
//! - Strict constraint results and the excluded bucket are returned separately,
//!   so relaxing filters never contaminates the strict search (D3).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub mod greenhouse_pay;
pub mod jobicy_status;
mod listing_identity;
mod public_discovery;
mod ranking;
mod shortlisting;

pub use ranking::{ExcludedJob, RankOrder, RankedEntry, RankedJob, RankedResults};
pub use shortlisting::{ListingActivity, ShortlistStatus};

use listing_identity::ImportIdentity;
use waypoint_connectors::{
    board_for_listing, discovery_plan, is_public_host_url, parse_ashby, parse_greenhouse,
    parse_jobicy, parse_lever_board, RawPosting,
};
use waypoint_domain::{sha256_hex, ApplicationState, DomainError, JobIdentityId, Sha256Digest};
use waypoint_inference::ResourceBudgets;
use waypoint_policy::PermissionRegistry;
use waypoint_search::coverage::{CoverageReport, SourceFetchState, SourceStatus};
use waypoint_search::{dedup_decision, DedupDecision};
use waypoint_store::job_visibility::{JobVisibility, JobVisibilityUpdate};
use waypoint_store::{Store, StoreError, StoredJob};

/// A source-level failure reason, kept as data so the UI can explain itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchFailure {
    /// HTTP 401/403/404 — the board is private, gone, or requires auth.
    AccessDenied(String),
    /// Transport/protocol failure, timeout, TLS, DNS.
    Network(String),
}

pub trait Fetcher: Send + Sync {
    fn get(&self, url: &str) -> Result<String, FetchFailure>;
}

/// Real fetcher: HTTPS with OS-native TLS, DNS-rebinding guard, size cap.
#[derive(Debug, Clone)]
pub struct LiveFetcher {
    pub timeout_ms: u64,
}

impl Default for LiveFetcher {
    fn default() -> Self {
        Self { timeout_ms: 20_000 }
    }
}

impl Fetcher for LiveFetcher {
    fn get(&self, url: &str) -> Result<String, FetchFailure> {
        self.get_with_limit(url, waypoint_net::DEFAULT_MAX_BYTES)
    }
}

impl LiveFetcher {
    /// Returns the bounded fetcher for sequential publisher feeds, including
    /// any required robots request in the same per-board deadline.
    pub fn for_board_discovery() -> Self {
        Self { timeout_ms: 30_000 }
    }

    /// Reads the supplied URL with this fetcher’s timeout in milliseconds and response byte limit.
    /// Returns text for successful HTTP status.
    /// # Errors
    /// Reports access denial (401/403/404), transport or other non-success status.
    pub fn get_with_limit(&self, url: &str, max_bytes: usize) -> Result<String, FetchFailure> {
        let response = match public_discovery::get_board(url, self.timeout_ms, max_bytes) {
            Some(response) => response?,
            None => waypoint_net::get_capped(url, self.timeout_ms, max_bytes)
                .map_err(|error| FetchFailure::Network(error.to_string()))?,
        };
        match response.status {
            200..=299 => Ok(response.text()),
            401 | 403 | 404 => Err(FetchFailure::AccessDenied(format!(
                "http {}",
                response.status
            ))),
            _ => Err(FetchFailure::Network(format!("http {}", response.status))),
        }
    }
}

/// Fixture fetcher for tests and offline demos: exact URL → body.
#[derive(Debug, Clone, Default)]
pub struct StaticFetcher {
    pub routes: HashMap<String, String>,
    /// URLs recorded as expected-but-absent, to prove degradation reporting.
    pub failures: HashMap<String, FetchFailure>,
}

impl StaticFetcher {
    /// Consumes the fixture fetcher, inserting or replacing the body for the exact URL, and
    /// returns it.
    pub fn route(mut self, url: &str, body: &str) -> Self {
        self.routes.insert(url.to_string(), body.to_string());
        self
    }

    /// Consumes the fixture fetcher, recording the failure for the exact URL, and returns it. This
    /// takes precedence over a fixture body.
    pub fn failing(mut self, url: &str, failure: FetchFailure) -> Self {
        self.failures.insert(url.to_string(), failure);
        self
    }
}

impl Fetcher for StaticFetcher {
    fn get(&self, url: &str) -> Result<String, FetchFailure> {
        if let Some(f) = self.failures.get(url) {
            return Err(f.clone());
        }
        self.routes
            .get(url)
            .cloned()
            .ok_or_else(|| FetchFailure::Network(format!("no fixture route for {url}")))
    }
}

/// What to discover, after the registry has been consulted.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct DiscoveryTarget {
    pub source: String,
    pub board: String,
}

impl DiscoveryTarget {
    /// Creates a discovery target by copying the supplied source and board identifiers. Does not
    /// consult permissions or fetch.
    pub fn new(source: &str, board: &str) -> Self {
        Self {
            source: source.to_string(),
            board: board.to_string(),
        }
    }

    /// Returns the recognized board target for the saved listing source and address, or None when
    /// unsupported. Does not fetch.
    pub fn for_listing(job: &StoredJob) -> Option<Self> {
        let (source, board) = board_for_listing(&job.source, job.canonical_url.as_deref()?)?;
        Some(Self::new(source, &board))
    }
}

/// Outcome of one discovery run. Every counter is a real measurement.
#[derive(Debug, Clone, Default)]
pub struct DiscoveryOutcome {
    pub coverage: CoverageReport,
    pub fetched: usize,
    pub parsed: usize,
    pub inserted: usize,
    pub updated: usize,
    pub unchanged: usize,
    /// Updated observations that retained different, previously saved description text.
    pub kept_saved_descriptions: usize,
    /// Responses received before the current saved observation for that job.
    pub superseded: usize,
    /// Postings dropped because their URL failed the public-host guard.
    pub rejected_urls: usize,
    /// Jobicy postings whose publisher ID and saved identity did not resolve.
    pub unresolved_postings: usize,
    /// Greenhouse postings with no unambiguous previously saved manual identity.
    pub unresolved_greenhouse_postings: usize,
    /// Sources whose payload did not match the pinned adapter (T034 drift).
    pub drift: usize,
    /// Sources whose fetch was refused by the bounded-worker budget.
    pub budget_refused: usize,
}

impl DiscoveryOutcome {
    /// One-line truth for the UI, always naming a denominator.
    pub fn summary(&self) -> String {
        let count = self.coverage.sources.len();
        let sources = if count == 1 { "source" } else { "sources" };
        let listings = if self.parsed == 1 {
            "listing"
        } else {
            "listings"
        };
        let incomplete = self.coverage.incomplete_count();
        let mut summary = if self.fetched == 0 {
            format!("No response from {count} {sources}")
        } else {
            format!(
                "{} new, {} updated, {} unchanged. Read {} {listings} from {count} {sources}",
                self.inserted, self.updated, self.unchanged, self.parsed
            )
        };
        if incomplete != 0 {
            summary.push_str(&format!(
                ". Incomplete results for {incomplete} of {count} {sources} ({} reached)",
                self.fetched
            ));
        }
        for (number, reason) in [
            (self.drift, "Responses in an unexpected format"),
            (self.budget_refused, "Searches skipped at the request limit"),
            (self.rejected_urls, "Unsafe links skipped"),
            (self.superseded, "Older results skipped"),
        ] {
            if number != 0 {
                summary.push_str(&format!(". {reason}: {number}"));
            }
        }
        if self.unresolved_postings > 0 {
            let count = self.unresolved_postings;
            let postings = if count == 1 { "posting" } else { "postings" };
            summary.push_str(&format!(
                ". Skipped {count} Jobicy {postings} with unresolved identity"
            ));
        }
        if self.unresolved_greenhouse_postings > 0 {
            let count = self.unresolved_greenhouse_postings;
            let postings = if count == 1 { "posting" } else { "postings" };
            summary.push_str(&format!(
                ". Skipped {count} Greenhouse {postings} while matching previously saved links"
            ));
        }
        if self.kept_saved_descriptions > 0 {
            let count = self.kept_saved_descriptions;
            let listings = if count == 1 { "listing" } else { "listings" };
            summary.push_str(&format!(
                ". Saved description text kept for {count} updated {listings}"
            ));
        }
        summary
    }
}

#[derive(Debug)]
pub enum WorkspaceError {
    Store(StoreError),
    /// The background duplicate indexer yielded to another database user.
    DuplicateIndexBusy,
    Domain(DomainError),
    Io(std::io::Error),
    /// The requested application-state change is not a legal transition.
    IllegalTransition {
        from: ApplicationState,
        to: ApplicationState,
    },
    /// No such job identity in the workspace.
    NotFound(String),
    /// A public source operation could not be planned or bound to its records.
    PublicSource(String),
    /// A fact must have text.
    EmptyFact,
    /// The referenced fact does not exist.
    UnknownFact(String),
    /// A correction was based on a superseded or changed source value.
    FactChanged,
    /// A packet must exist before it can be approved or exported.
    PacketRequired(String),
    /// The packet cited a fact that has since been corrected.
    PacketInvalidated(String),
    /// Approval was requested while spans remain unsupported.
    UnsupportedClaims(Vec<String>),
    /// An approval could not be created or spent.
    Approval(String),
    /// Export or document serialization failed.
    Export(String),
    /// The append-only submission journal refused a transition.
    Journal(String),
}

impl std::fmt::Display for WorkspaceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WorkspaceError::Store(e) => write!(f, "store: {e}"),
            WorkspaceError::DuplicateIndexBusy => write!(f, "duplicate index database is busy"),
            WorkspaceError::Domain(e) => write!(f, "domain: {e}"),
            WorkspaceError::Io(e) => write!(f, "io: {e}"),
            WorkspaceError::IllegalTransition { from, to } => {
                write!(
                    f,
                    "illegal application-state transition: {from:?} -> {to:?}"
                )
            }
            WorkspaceError::NotFound(id) => write!(f, "no such job: {id}"),
            WorkspaceError::PublicSource(message) => f.write_str(message),
            WorkspaceError::EmptyFact => write!(f, "a fact must have text"),
            WorkspaceError::UnknownFact(id) => write!(f, "no such fact: {id}"),
            WorkspaceError::FactChanged => write!(
                f,
                "Qualification changed or is no longer active; reload before correcting it"
            ),
            WorkspaceError::PacketRequired(id) => {
                write!(f, "no prepared packet exists for {id}")
            }
            WorkspaceError::PacketInvalidated(id) => write!(
                f,
                "packet for {id} cites a fact that changed; re-prepare before approving"
            ),
            WorkspaceError::UnsupportedClaims(reasons) => write!(
                f,
                "cannot approve: {} unsupported item(s): {}",
                reasons.len(),
                reasons.join("; ")
            ),
            WorkspaceError::Approval(m) => write!(f, "approval: {m}"),
            WorkspaceError::Export(m) => write!(f, "export: {m}"),
            WorkspaceError::Journal(m) => write!(f, "submission journal refused: {m}"),
        }
    }
}

impl std::error::Error for WorkspaceError {}

impl From<StoreError> for WorkspaceError {
    fn from(e: StoreError) -> Self {
        WorkspaceError::Store(e)
    }
}

impl From<DomainError> for WorkspaceError {
    fn from(e: DomainError) -> Self {
        WorkspaceError::Domain(e)
    }
}

impl From<std::io::Error> for WorkspaceError {
    fn from(e: std::io::Error) -> Self {
        WorkspaceError::Io(e)
    }
}

/// Default freshness window for a job observation.
pub const STALE_AFTER_SECONDS: i64 = 72 * 3600;

mod source_runs;
pub use source_runs::SourceRunAccess;

pub struct Workspace {
    store: Store,
    registry: PermissionRegistry,
    budgets: ResourceBudgets,
    coverage: CoverageReport,
    last_outcome: Option<DiscoveryOutcome>,
    pub db_path: Option<PathBuf>,
    sealed_now: usize,
    database_encrypted: bool,
    legacy_plaintext: bool,
    _workspace_lock: Option<std::fs::File>,
}

#[cfg(feature = "sqlcipher")]
mod encrypted;

fn lock_workspace(dir: &Path) -> Result<std::fs::File, WorkspaceError> {
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join(".workspace.lock"))?;
    fs2::FileExt::try_lock_exclusive(&file).map_err(|_| {
        WorkspaceError::Export("Workspace is already open by another process".into())
    })?;
    Ok(file)
}

/// Restricted database handle for background duplicate indexing.
pub struct DuplicateIndexer {
    store: Store,
    _workspace_lock: std::fs::File,
}

impl DuplicateIndexer {
    /// Advances one bounded duplicate-indexing step after the supplied cursor and returns its
    /// cursor, if any.
    /// # Errors
    /// Reports database contention distinctly from other indexing failures.
    pub fn index_next(&self, after: &str) -> Result<Option<String>, WorkspaceError> {
        self.store.index_next_duplicate_job(after).map_err(|e| {
            if Store::duplicate_index_is_busy(&e) {
                WorkspaceError::DuplicateIndexBusy
            } else {
                WorkspaceError::Export(format!("Duplicate indexing: {e}"))
            }
        })
    }

    /// Advances one atomic bounded duplicate-indexing step and returns its cursor and progress.
    /// # Errors
    /// Reports database contention distinctly from other indexing failures.
    pub fn index_next_step(
        &self,
        after: &str,
    ) -> Result<waypoint_store::duplicates::DuplicateIndexStep, WorkspaceError> {
        self.store.index_next_duplicate_step(after).map_err(|e| {
            if Store::duplicate_index_is_busy(&e) {
                WorkspaceError::DuplicateIndexBusy
            } else {
                WorkspaceError::Export(format!("Duplicate indexing: {e}"))
            }
        })
    }
}

/// A search worker owns this connection and a lease on its workspace.
pub struct WebSearchWriter {
    store: Store,
    task_id: String,
    _workspace_lock: std::fs::File,
}

impl WebSearchWriter {
    /// Appends a sealed page to this writer’s exact task at the supplied previous committed-page
    /// count, advancing by one.
    /// # Errors
    /// Rejects changed or finished cursor, exhausted storage budget or failed seal/write.
    pub fn append(&self, previous: usize, content: &[u8]) -> Result<(), WorkspaceError> {
        Ok(self
            .store
            .append_web_search_page(&self.task_id, previous, content)?)
    }

    /// Publishes the sealed terminal outcome for the writer’s exact task and processed count.
    /// Committed pages remain available.
    /// # Errors
    /// Rejects stale/finished cursor, exhausted budget or failed seal/write.
    pub fn finish(&self, processed: usize, content: &[u8]) -> Result<(), WorkspaceError> {
        Ok(self
            .store
            .finish_web_search_run(&self.task_id, processed, content)?)
    }

    /// Retains a provider retry observation for the exact key, extending a still-active pause and
    /// removing expired pauses at `now` Unix seconds.
    /// # Errors
    /// Rejects invalid key/status/time or persistence failure.
    pub fn save_provider_pause(
        &self,
        key: &str,
        pause: waypoint_store::search_history::ProviderPause,
        now: i64,
    ) -> Result<(), WorkspaceError> {
        Ok(self.store.save_web_provider_pause(key, pause, now)?)
    }
}

impl Workspace {
    /// Keep SQLite contention waits within the budget of this workspace owner.
    pub fn set_store_busy_timeout(
        &self,
        timeout: std::time::Duration,
    ) -> Result<(), WorkspaceError> {
        Ok(self.store.set_busy_timeout(timeout)?)
    }

    // The owner already opened and migrated this database. Attaching a
    // worker must neither redo startup writes nor wait on their locks.
    fn background_store(
        &self,
        sealer: Option<std::sync::Arc<dyn waypoint_seal::Sealer>>,
    ) -> Result<(Store, std::fs::File), WorkspaceError> {
        let path = self.db_path.as_ref().ok_or_else(|| {
            WorkspaceError::Export("A background connection requires a disk workspace".into())
        })?;
        let lock = self
            ._workspace_lock
            .as_ref()
            .ok_or_else(|| WorkspaceError::Export("Workspace lock is unavailable".into()))?
            .try_clone()?;
        #[cfg(feature = "sqlcipher")]
        if self.database_encrypted {
            return Ok((Self::encrypted_background_store(path, sealer)?, lock));
        }
        Ok((Store::open_existing_nowait(path, sealer)?, lock))
    }

    /// Open an additional connection while the workspace lock is held.
    pub fn duplicate_indexer(&self) -> Result<DuplicateIndexer, WorkspaceError> {
        let (store, lock) = self.background_store(None)?;
        Ok(DuplicateIndexer {
            store,
            _workspace_lock: lock,
        })
    }

    /// Opens a background connection for `task_id` while the writer holds the
    /// workspace lock. Returns `None` without an on-disk DPAPI workspace.
    ///
    /// # Errors
    /// Returns an error if the workspace is eligible but the writer or lock
    /// cannot be opened.
    pub fn web_search_writer(
        &self,
        task_id: &str,
    ) -> Result<Option<WebSearchWriter>, WorkspaceError> {
        self.admit_web_search_writer(task_id, |_| Ok(()))
    }

    fn admit_web_search_writer(
        &self,
        task_id: &str,
        save_plan: impl FnOnce(&Store) -> Result<(), StoreError>,
    ) -> Result<Option<WebSearchWriter>, WorkspaceError> {
        if self.db_path.is_none()
            || self.store.sealing_kind() != Some(waypoint_seal::SealerKind::Dpapi)
        {
            return Ok(None);
        }
        let sealer = waypoint_seal::platform_sealer()
            .filter(|s| s.kind() == waypoint_seal::SealerKind::Dpapi)
            .ok_or_else(|| WorkspaceError::Export("Windows DPAPI is unavailable".into()))?;
        let (store, lock) = self.background_store(Some(sealer))?;
        save_plan(&store)?;
        // Restore the writer's bounded wait for background page and
        // provider-pause commits only after request-time admission.
        store.set_busy_timeout(std::time::Duration::from_secs(5))?;
        Ok(Some(WebSearchWriter {
            store,
            task_id: task_id.to_owned(),
            _workspace_lock: lock,
        }))
    }

    /// Opens the writer for `task_id` and publishes `plan` and `prior_pages`
    /// with `planned` expected pages before returning it. Returns `None`
    /// without an on-disk DPAPI workspace.
    ///
    /// # Errors
    /// Returns an error if writer admission or checkpoint publication fails.
    pub fn begin_web_search_run(
        &self,
        task_id: &str,
        planned: usize,
        plan: &[u8],
        prior_pages: &[Vec<u8>],
    ) -> Result<Option<WebSearchWriter>, WorkspaceError> {
        self.admit_web_search_writer(task_id, |store| {
            store.begin_web_search_run(task_id, planned, plan, prior_pages)
        })
    }

    /// Returns the retry pause for provider `key` at `now` in UTC seconds.
    /// Returns `None` if no pause applies, and an error if it cannot be read.
    pub fn web_provider_pause(
        &self,
        key: &str,
        now: i64,
    ) -> Result<Option<waypoint_store::search_history::ProviderPause>, WorkspaceError> {
        Ok(self.store.web_provider_pause(key, now)?)
    }

    /// Open (creating directories + migrating) a workspace on disk.
    ///
    /// The candidate's own material (facts and prepared documents) is sealed at
    /// rest with the best backend the platform offers — on Windows that is
    /// DPAPI, keyed to the logged-in user, so there is no password for anyone
    /// to manage or for us to store. With no backend, public records remain
    /// usable and writes that require sealed storage are refused. When a
    /// backend is available, this open also seals any legacy rows.
    pub fn open(dir: &Path) -> Result<Self, WorkspaceError> {
        std::fs::create_dir_all(dir)?;
        let workspace_lock = lock_workspace(dir)?;
        if dir.join("jobs.encrypted.sqlite3").exists() {
            return Err(WorkspaceError::Export(
                "An encrypted workspace already exists here; use a SQLCipher-enabled build".into(),
            ));
        }
        let db_path = dir.join("jobs.sqlite3");
        let mut store = Store::open(&db_path)?;
        let mut sealed_now = 0usize;
        if let Some(sealer) = waypoint_seal::platform_sealer() {
            store = store.with_sealer(sealer);
            sealed_now = store.seal_existing_rows()?;
        }
        Ok(Self {
            store,
            registry: default_registry(),
            budgets: ResourceBudgets::default(),
            coverage: CoverageReport::default(),
            last_outcome: None,
            db_path: Some(db_path),
            sealed_now,
            database_encrypted: false,
            legacy_plaintext: false,
            _workspace_lock: Some(workspace_lock),
        })
    }

    /// Attach a read-only process to the exact database selected by a live owner.
    /// The owner must retain its workspace lock and contain the reader for its lifetime.
    pub fn open_archive_reader(path: &Path) -> Result<Self, WorkspaceError> {
        Self::open_read_only(path, false)
    }

    /// Read an active workspace without waiting behind a competing SQLite writer.
    /// Like an archive reader, this connection belongs to a live workspace owner.
    pub fn open_workspace_reader_nowait(path: &Path) -> Result<Self, WorkspaceError> {
        Self::open_read_only(path, true)
    }

    /// Attach the contained ranking worker under the live owner's workspace lock.
    /// Only the derived order is published, in the same database as its inputs.
    #[cfg(windows)]
    pub fn open_workspace_rank_worker(path: &Path) -> Result<Self, WorkspaceError> {
        let sealer = waypoint_seal::platform_sealer();
        let (store, encrypted) = match path.file_name().and_then(|name| name.to_str()) {
            Some("jobs.sqlite3") => (Store::open_existing_nowait(path, sealer)?, false),
            #[cfg(feature = "sqlcipher")]
            Some("jobs.encrypted.sqlite3") => {
                (Self::encrypted_background_store(path, sealer)?, true)
            }
            _ => {
                return Err(WorkspaceError::Export(
                    "Invalid ranked workspace path".into(),
                ))
            }
        };
        Ok(Self::attached_workspace(path, store, encrypted))
    }

    fn open_read_only(path: &Path, nowait: bool) -> Result<Self, WorkspaceError> {
        let sealer = waypoint_seal::platform_sealer();
        let (store, database_encrypted) = match path.file_name().and_then(|name| name.to_str()) {
            Some("jobs.sqlite3") if nowait => {
                (Store::open_existing_read_only_nowait(path, sealer)?, false)
            }
            Some("jobs.sqlite3") => (Store::open_existing_read_only(path, sealer)?, false),
            #[cfg(feature = "sqlcipher")]
            Some("jobs.encrypted.sqlite3") => {
                (Self::read_archive_encrypted(path, sealer, nowait)?, true)
            }
            _ => {
                return Err(WorkspaceError::Export(
                    "Invalid archive database path".into(),
                ))
            }
        };
        Ok(Self::attached_workspace(path, store, database_encrypted))
    }

    fn attached_workspace(path: &Path, store: Store, database_encrypted: bool) -> Self {
        Self {
            store,
            registry: default_registry(),
            budgets: ResourceBudgets::default(),
            coverage: CoverageReport::default(),
            last_outcome: None,
            db_path: Some(path.to_owned()),
            sealed_now: 0,
            database_encrypted,
            legacy_plaintext: false,
            _workspace_lock: None,
        }
    }

    /// Runs `project` against one consistent workspace read snapshot and returns its result.
    /// Do not open another transaction, perform writes or wait for workers in `project`.
    /// # Errors
    /// Returns snapshot or callback errors.
    pub fn read_snapshot<T, E: From<StoreError>>(
        &self,
        project: impl FnOnce(&Self) -> Result<T, E>,
    ) -> Result<T, E> {
        self.store.read_snapshot(|| project(self))
    }

    /// Applies `update` with one workspace database writer reservation.
    /// Use operations that do not start nested transactions.
    pub fn write_transaction<T, E: From<StoreError>>(
        &self,
        update: impl FnOnce(&Self) -> Result<T, E>,
    ) -> Result<T, E> {
        self.store.write_transaction(|| update(self))
    }

    /// Reads the last complete application history revision published for `job`.
    pub fn history_snapshot_revision(
        &self,
        job: &JobIdentityId,
    ) -> Result<Option<Sha256Digest>, StoreError> {
        self.store.history_snapshot_revision(job)
    }

    /// Publishes the scanned history order if `baseline` still matches the
    /// published revision, or the same order is already stored.
    /// See [`Store::save_history_snapshot`] for errors and replacement behavior.
    pub fn save_history_snapshot(
        &self,
        job: &JobIdentityId,
        snapshot: &waypoint_store::archive_history::HistorySnapshot,
        baseline: Option<&Sha256Digest>,
    ) -> Result<bool, StoreError> {
        self.store.save_history_snapshot(job, snapshot, baseline)
    }

    /// Reads the requested slice and coverage of the published order for `job`.
    ///
    /// # Errors
    /// See [`Store::history_snapshot_page`] for read and consistency failures.
    pub fn history_snapshot_page(
        &self,
        job: &JobIdentityId,
        revision: &Sha256Digest,
        start: usize,
        limit: usize,
    ) -> Result<Option<waypoint_store::archive_history::HistorySlice>, StoreError> {
        self.store
            .history_snapshot_page(job, revision, start, limit)
    }

    /// Reads the staged history checkpoint or finished receipt for `job`.
    ///
    /// # Errors
    /// See [`Store::history_rebuild_progress`] for read and consistency failures.
    pub fn history_rebuild_progress(
        &self,
        job: &JobIdentityId,
    ) -> Result<Option<waypoint_store::archive_rebuild::HistoryRebuildProgress>, StoreError> {
        self.store.history_rebuild_progress(job)
    }

    /// Saves one verified `batch` for `job` against the observed checkpoint.
    ///
    /// # Errors
    /// See [`Store::apply_history_rebuild`] for batch and write failures.
    pub fn apply_history_rebuild(
        &self,
        job: &JobIdentityId,
        batch: &waypoint_store::archive_rebuild::HistoryRebuildBatch,
    ) -> Result<Option<waypoint_store::archive_rebuild::HistoryRebuildProgress>, StoreError> {
        self.store.apply_history_rebuild(job, batch)
    }

    /// How the candidate's own material is protected at rest, in words they can
    /// act on. Never overstated: with no backend it says so.
    pub fn sealing_status(&self) -> String {
        if self.database_encrypted {
            return if self.legacy_plaintext {
                "Active database encrypted with SQLCipher; an older plaintext database remains in this folder.".into()
            } else {
                "Database encrypted with SQLCipher; key protected by Windows DPAPI".into()
            };
        }
        match self.store.sealing_kind() {
            Some(kind) => kind.label().to_string(),
            None => "NOT encrypted: no sealing backend is available on this platform".to_string(),
        }
    }

    /// How many rows were migrated to sealed storage the last time this
    /// workspace was opened (0 when nothing needed it).
    pub fn rows_sealed_on_open(&self) -> usize {
        self.sealed_now
    }

    /// In-memory workspace for tests and dry runs.
    pub fn in_memory() -> Result<Self, WorkspaceError> {
        Ok(Self {
            store: Store::in_memory()?,
            registry: default_registry(),
            budgets: ResourceBudgets::default(),
            coverage: CoverageReport::default(),
            last_outcome: None,
            db_path: None,
            sealed_now: 0,
            database_encrypted: false,
            legacy_plaintext: false,
            _workspace_lock: None,
        })
    }

    /// Override the bounded-worker budgets (used by the budget-refusal test).
    pub fn with_budgets(mut self, budgets: ResourceBudgets) -> Self {
        self.budgets = budgets;
        self
    }

    /// Returns the in-memory discovery coverage report for this workspace session.
    pub fn coverage(&self) -> &CoverageReport {
        &self.coverage
    }

    /// Returns the last discovery outcome in this session, or None before any run.
    pub fn last_outcome(&self) -> Option<&DiscoveryOutcome> {
        self.last_outcome.as_ref()
    }

    /// Returns all saved jobs, including archived entries, newest last sighting first
    /// with ascending ID for equal sightings. No jobs returns an empty vector.
    /// # Errors
    /// Returns stored-job read failures.
    pub fn jobs(&self) -> Result<Vec<StoredJob>, WorkspaceError> {
        Ok(self.store.all_jobs()?)
    }

    /// Returns the first matching saved job identity for exact canonical `url`,
    /// in the same order as [`Self::jobs`], or None when absent.
    /// # Errors
    /// Returns workspace read failures.
    pub fn job_id_by_canonical_url(&self, url: &str) -> Result<Option<String>, WorkspaceError> {
        Ok(self.store.job_id_by_canonical_url(url)?)
    }

    /// Store an applicant-supplied document using the workspace sealer.
    pub fn add_document(
        &self,
        id: &str,
        name: &str,
        data: &[u8],
        timestamp: i64,
    ) -> Result<(), WorkspaceError> {
        self.store.add_document(id, name, data, timestamp)?;
        Ok(())
    }

    /// Commit a local upload on a ready database under its live owner's lock.
    /// The contained worker can insert the supplied document without opening or
    /// migrating the workspace as a second owner.
    pub fn commit_document_upload(
        database: &Path,
        id: &str,
        name: &str,
        data: &[u8],
        timestamp: i64,
    ) -> Result<(), WorkspaceError> {
        let sealer = waypoint_seal::platform_sealer();
        let store = match database.file_name().and_then(|name| name.to_str()) {
            Some("jobs.sqlite3") => Store::open_existing_nowait(database, sealer)?,
            #[cfg(feature = "sqlcipher")]
            Some("jobs.encrypted.sqlite3") => Self::encrypted_background_store(database, sealer)?,
            _ => {
                return Err(WorkspaceError::Export(
                    "Invalid document database path".into(),
                ))
            }
        };
        store.add_documents_atomic(&[(id, name, data, timestamp)])?;
        Ok(())
    }

    /// Returns all saved document metadata, newest first, with descending ID for
    /// equal creation times. Use [`Self::document_library`] for partial readback.
    /// # Errors
    /// Returns the first metadata read or decoding failure.
    pub fn documents(
        &self,
    ) -> Result<Vec<waypoint_store::documents::DocumentInfo>, WorkspaceError> {
        Ok(self.store.documents()?)
    }

    /// Reads the library metadata, including the number of unreadable rows.
    /// See [`Store::document_library`] for the read and error contract.
    pub fn document_library(
        &self,
    ) -> Result<waypoint_store::documents::DocumentLibrary, WorkspaceError> {
        Ok(self.store.document_library()?)
    }

    /// Returns a bounded role-selection page for `query`, optional `cursor` and
    /// independent `selected` job; includes active and archived roles. See
    /// [`Store::document_roles`] for the page/revision contract.
    /// # Errors
    /// Returns workspace read failures.
    pub fn document_roles(
        &self,
        query: &str,
        cursor: Option<&waypoint_store::document_roles::DocumentRoleCursor>,
        selected: Option<&JobIdentityId>,
    ) -> Result<waypoint_store::document_roles::DocumentRolePage, WorkspaceError> {
        Ok(self.store.document_roles(query, cursor, selected)?)
    }

    /// Returns the role-selection page for `query`, `cursor` and `selected`,
    /// restricted by `archive`. Cursor revision and filter must still match;
    /// see [`Store::filtered_document_roles`] for changed-page outcomes.
    /// # Errors
    /// Returns workspace read failures.
    pub fn filtered_document_roles(
        &self,
        query: &str,
        cursor: Option<&waypoint_store::document_roles::DocumentRoleCursor>,
        selected: Option<&JobIdentityId>,
        archive: waypoint_store::document_roles::DocumentRoleArchive,
    ) -> Result<waypoint_store::document_roles::DocumentRolePage, WorkspaceError> {
        Ok(self
            .store
            .filtered_document_roles(query, cursor, selected, archive)?)
    }

    /// Returns the original bytes of document `id`, unsealing when needed, or None
    /// if absent. Does not write or convert the document.
    /// # Errors
    /// Returns read or decoding failure.
    pub fn document_content(&self, id: &str) -> Result<Option<Vec<u8>>, WorkspaceError> {
        Ok(self.store.document_content(id)?)
    }

    /// Returns metadata for document `id` (name, byte size and creation time),
    /// or None if absent. Does not read the document body.
    /// # Errors
    /// Returns database, name decoding or size conversion failure.
    pub fn document_info(
        &self,
        id: &str,
    ) -> Result<Option<waypoint_store::documents::DocumentInfo>, WorkspaceError> {
        Ok(self.store.document_info(id)?)
    }

    /// Inserts all `documents` as `(id, name, bytes, created_at)` tuples inside
    /// one transaction. Creation times are the supplied Unix seconds and the
    /// original bytes are preserved. No existing document is replaced.
    /// # Errors
    /// Returns transaction, sealing, duplicate ID or write failure; the batch rolls back.
    pub fn add_documents_atomic(
        &self,
        documents: &[(&str, &str, &[u8], i64)],
    ) -> Result<(), WorkspaceError> {
        Ok(self.store.add_documents_atomic(documents)?)
    }

    /// Records a keyed reviewed export while the caller owns the PDF's writer transaction.
    pub fn add_reviewed_export_receipt(
        &self,
        task_id: &str,
        request_hash: &str,
        job_id: &JobIdentityId,
        document_id: &str,
        provenance_available: bool,
        outcome: &[u8],
    ) -> Result<(), WorkspaceError> {
        self.store.add_reviewed_export_receipt(
            task_id,
            request_hash,
            job_id.as_str(),
            document_id,
            provenance_available,
            outcome,
        )?;
        Ok(())
    }

    /// Records the archive outcome for the exact published request.
    pub fn finish_reviewed_export_receipt(
        &self,
        task_id: &str,
        request_hash: &str,
        outcome: &[u8],
    ) -> Result<(), WorkspaceError> {
        self.store
            .finish_reviewed_export_receipt(task_id, request_hash, outcome)?;
        Ok(())
    }

    /// Reads the durable receipt for the exact reviewed export `task_id`.
    pub fn reviewed_export_receipt(
        &self,
        task_id: &str,
    ) -> Result<
        Option<waypoint_store::reviewed_export_receipts::ReviewedExportReceipt>,
        WorkspaceError,
    > {
        Ok(self.store.reviewed_export_receipt(task_id)?)
    }

    /// Stores the conversion result for `task_id`, `source_document_id` and
    /// `pdf_id` in the transaction that publishes the converted PDF.
    pub fn add_conversion_receipt(
        &self,
        task_id: &str,
        source_document_id: &str,
        pdf_id: &str,
        outcome: &[u8],
    ) -> Result<(), WorkspaceError> {
        Ok(self
            .store
            .add_conversion_receipt(task_id, source_document_id, pdf_id, outcome)?)
    }

    /// Reads the exact source and published PDF receipt for `task_id`.
    /// Returns None if no saved PDF remains for the task.
    pub fn conversion_receipt(
        &self,
        task_id: &str,
    ) -> Result<Option<waypoint_store::conversion_receipts::ConversionReceipt>, WorkspaceError>
    {
        Ok(self.store.conversion_receipt(task_id)?)
    }

    /// Stores the template edit receipt in the same transaction as the file at `pdf_id`.
    pub fn add_template_edit_receipt(
        &self,
        task_id: &str,
        pdf_id: &str,
        pending_archive: bool,
        outcome: &[u8],
    ) -> Result<(), WorkspaceError> {
        Ok(self
            .store
            .add_template_edit_receipt(task_id, pdf_id, pending_archive, outcome)?)
    }

    /// Reads the bound PDF identity and serialized edit receipt for `task_id`.
    pub fn template_edit_receipt(
        &self,
        task_id: &str,
    ) -> Result<Option<waypoint_store::template_edit_receipts::TemplateEditReceipt>, WorkspaceError>
    {
        Ok(self.store.template_edit_receipt(task_id)?)
    }

    /// Updates the exact pending `task_id` and `pdf_id` receipt after the archive check.
    pub fn finish_template_edit_receipt(
        &self,
        task_id: &str,
        pdf_id: &str,
        outcome: &[u8],
    ) -> Result<(), WorkspaceError> {
        Ok(self
            .store
            .finish_template_edit_receipt(task_id, pdf_id, outcome)?)
    }

    /// Finds the latest published edit that still needs a job archive.
    pub fn pending_template_edit_archive(&self) -> Result<Option<String>, WorkspaceError> {
        Ok(self.store.pending_template_edit_archive()?)
    }

    /// Returns the original saved UTF-8 candidate profile, unsealed if necessary,
    /// or None when no profile exists. The returned text is not parsed as JSON.
    /// # Errors
    /// Returns workspace, decoding or unsealing failure.
    pub fn candidate_profile(&self) -> Result<Option<String>, WorkspaceError> {
        Ok(self.store.candidate_profile()?)
    }

    /// Returns `(revision, choice_bytes)` for the earlier reviewed model choice.
    /// No row returns `(0, None)`; a cleared choice retains its nonzero revision.
    /// # Errors
    /// Returns settings read or unsealing failure.
    pub fn model_preferences(&self) -> Result<(u64, Option<Vec<u8>>), WorkspaceError> {
        Ok(self.store.model_preferences()?)
    }

    /// Changes the earlier model choice only at revision `expected`; `content` is
    /// the optional settings bytes (None clears the choice). Returns the new
    /// revision or None on stale comparison. Does not change candidate facts.
    /// # Errors
    /// Returns bounds, unavailable sealing or database write failure.
    pub fn save_model_preferences(
        &self,
        expected: u64,
        content: Option<&[u8]>,
    ) -> Result<Option<u64>, WorkspaceError> {
        Ok(self.store.save_model_preferences(expected, content)?)
    }

    /// Returns `(revision, choice_bytes)` for the independent native model setting.
    /// No row returns `(0, None)`; a cleared choice retains its revision.
    /// # Errors
    /// Returns settings read or unsealing failure.
    pub fn native_model_preferences(&self) -> Result<(u64, Option<Vec<u8>>), WorkspaceError> {
        Ok(self.store.native_model_preferences()?)
    }

    /// Returns the saved native-check receipt bytes or None when absent. The
    /// caller checks receipt applicability to the current selection.
    /// # Errors
    /// Returns settings read or unsealing failure.
    pub fn native_model_check(&self) -> Result<Option<Vec<u8>>, WorkspaceError> {
        Ok(self.store.native_model_check()?)
    }

    /// Replaces the stored native check receipt with `content`. This stores the
    /// receipt, not an execution of the model check.
    /// # Errors
    /// Returns bounds, sealing or database write failure.
    pub fn save_native_model_check(&self, content: &[u8]) -> Result<(), WorkspaceError> {
        Ok(self.store.save_native_model_check(content)?)
    }

    /// Saves `choice` and its `check` receipt together only at revision `expected`.
    /// Returns the new revision or None if the observed setting changed. The
    /// caller owns native receipt validation before this transaction.
    /// # Errors
    /// Returns settings bounds, sealing or database transaction failure.
    pub fn save_checked_native_model_preferences(
        &self,
        expected: u64,
        choice: &[u8],
        check: &[u8],
    ) -> Result<Option<u64>, WorkspaceError> {
        Ok(self
            .store
            .save_checked_native_model_preferences(expected, choice, check)?)
    }

    /// Saves or clears native choice `content` at revision `expected`. Returns
    /// the incremented revision or None for a stale revision; None content is a
    /// clear that retains the revision, not removal of the settings row.
    /// # Errors
    /// Returns bounds, sealing or write failure.
    pub fn save_native_model_preferences(
        &self,
        expected: u64,
        content: Option<&[u8]>,
    ) -> Result<Option<u64>, WorkspaceError> {
        Ok(self
            .store
            .save_native_model_preferences(expected, content)?)
    }

    /// Replaces the saved profile with the exact UTF-8 `content` without parsing
    /// it. Use [`Self::save_candidate_profile_if_current`] for a compared edit.
    /// # Errors
    /// Returns profile sealing or database write failure.
    pub fn save_candidate_profile(&self, content: &str) -> Result<(), WorkspaceError> {
        self.store.save_candidate_profile(content)?;
        Ok(())
    }

    /// Replaces the profile with `content` only if the SHA-256 of its current
    /// UTF-8 text equals `expected_digest` (absence hashes empty bytes). Returns
    /// true on committed write, false when the observed content changed.
    /// # Errors
    /// Returns a read, sealing or transaction failure.
    pub fn save_candidate_profile_if_current(
        &self,
        expected_digest: &str,
        content: &str,
    ) -> Result<bool, WorkspaceError> {
        Ok(self
            .store
            .save_candidate_profile_if_current(expected_digest, content)?)
    }

    /// Stores sealed `content` for task `id` in the legacy whole-result slot.
    /// Returns an error for invalid inputs or a failed seal or write.
    pub fn save_latest_web_search(&self, id: &str, content: &[u8]) -> Result<(), WorkspaceError> {
        Ok(self.store.save_latest_web_search(id, content)?)
    }

    /// Atomically stores the serialized discovery checkpoint with an optional Jobicy reservation
    /// at the supplied Unix time. False means the reservation was refused.
    /// # Errors
    /// Rejects invalid checkpoint or database transaction failure.
    pub fn begin_board_discovery_checkpoint(
        &mut self,
        content: &str,
        jobicy_at: Option<i64>,
    ) -> Result<bool, WorkspaceError> {
        Ok(self
            .store
            .begin_board_discovery_checkpoint(content, jobicy_at)?)
    }

    /// Stores bounded serialized discovery progress as the latest checkpoint.
    /// # Errors
    /// Rejects invalid checkpoint size or database write failure.
    pub fn save_board_discovery_checkpoint(&self, content: &str) -> Result<(), WorkspaceError> {
        Ok(self.store.save_board_discovery_checkpoint(content)?)
    }

    /// Returns the latest saved discovery checkpoint text, or None if absent; does not decode its
    /// content.
    /// # Errors
    /// Reports invalid stored type/size or database read failure.
    pub fn latest_board_discovery_checkpoint(&self) -> Result<Option<String>, WorkspaceError> {
        Ok(self.store.latest_board_discovery_checkpoint()?)
    }

    /// Returns the task ID and original bytes in the legacy result slot, or
    /// `None` if it is empty. Returns an error if it cannot be read or unsealed.
    pub fn latest_web_search(&self) -> Result<Option<(String, Vec<u8>)>, WorkspaceError> {
        Ok(self.store.latest_web_search()?)
    }

    /// Returns only the current exact batch's sealed plan for `task_id`.
    /// # Errors
    /// Propagates a workspace read or unseal failure for that plan.
    pub fn web_search_run_plan(&self, task_id: &str) -> Result<Option<Vec<u8>>, WorkspaceError> {
        Ok(self.store.web_search_run_plan(task_id)?)
    }

    /// Returns the current validated batch checkpoint, or `None` before the
    /// first batch. An interrupted run still returns its committed pages.
    /// Returns an error if the saved checkpoint cannot be read or verified.
    pub fn latest_web_search_run(
        &self,
    ) -> Result<Option<waypoint_store::search_history::SavedWebSearchRun>, WorkspaceError> {
        Ok(self.store.latest_web_search_run()?)
    }

    /// Replaces the sealed selection at the `expected` revision with `content`
    /// and returns its resulting revision. A stale revision or failed storage
    /// operation returns an error.
    pub fn save_selected_web_candidates(
        &self,
        expected: u64,
        content: &[u8],
    ) -> Result<u64, WorkspaceError> {
        Ok(self.store.save_selected_web_candidates(expected, content)?)
    }

    /// Returns the current selection revision and original bytes, or `None`
    /// before the first save. Returns an error if the selection cannot be read.
    pub fn selected_web_candidates(&self) -> Result<Option<(u64, Vec<u8>)>, WorkspaceError> {
        Ok(self.store.selected_web_candidates()?)
    }

    /// Seals `content` for the saved job `id` and advances the fit revision
    /// atomically. Returns an error before publishing a failed write.
    pub fn save_fit_assessment(
        &self,
        id: &JobIdentityId,
        content: &[u8],
    ) -> Result<(), WorkspaceError> {
        Ok(self.store.save_fit_assessment(id.as_str(), content)?)
    }

    /// Seals `content` for `id` and advances the fit revision under the current
    /// writer reservation. Propagate failures to roll back the transaction.
    pub fn save_fit_assessment_in_transaction(
        &self,
        id: &JobIdentityId,
        content: &[u8],
    ) -> Result<(), WorkspaceError> {
        Ok(self
            .store
            .save_fit_assessment_in_transaction(id.as_str(), content)?)
    }

    /// Returns the original assessment bytes for `id`, or `None` when absent.
    pub fn fit_assessment(&self, id: &JobIdentityId) -> Result<Option<Vec<u8>>, WorkspaceError> {
        Ok(self.store.fit_assessment(id.as_str())?)
    }

    /// Returns the current persisted fit-assessment revision (zero before any).
    /// # Errors
    /// Returns workspace metadata read failure.
    pub fn fit_assessment_revision(&self) -> Result<u64, WorkspaceError> {
        Ok(self.store.fit_assessment_revision()?)
    }

    /// Stores generated draft `content` with exact `id`, `job`, `kind` and
    /// `created_at` Unix seconds. An exact replay of identity/job/kind/content
    /// keeps the original timestamp; a conflicting identity is refused.
    /// # Errors
    /// Returns invalid/conflicting draft, sealing or workspace write failure.
    pub fn save_generated_draft(
        &self,
        id: &str,
        job: &JobIdentityId,
        kind: &str,
        created_at: i64,
        content: &[u8],
    ) -> Result<(), WorkspaceError> {
        Ok(self
            .store
            .save_generated_draft(id, job.as_str(), kind, created_at, content)?)
    }
    /// Returns original generated draft bytes for exact `id` and `job`, or None
    /// when no matching draft exists.
    /// # Errors
    /// Returns stored-draft read or unsealing failure.
    pub fn generated_draft(
        &self,
        id: &str,
        job: &JobIdentityId,
    ) -> Result<Option<Vec<u8>>, WorkspaceError> {
        Ok(self.store.generated_draft(id, job.as_str())?)
    }
    /// Returns up to 51 metadata rows for `job` as `(id, kind, created_at)` in
    /// descending creation time and ID order. The extra row supports paging.
    /// # Errors
    /// Returns workspace query failure.
    pub fn generated_drafts(
        &self,
        job: &JobIdentityId,
    ) -> Result<Vec<(String, String, i64)>, WorkspaceError> {
        Ok(self.store.generated_drafts(job.as_str())?)
    }

    /// Returns up to 51 metadata rows for `job` starting inclusively at draft
    /// `start`, in the same order as [`Self::generated_drafts`].
    /// # Errors
    /// Returns missing start draft or workspace query failure.
    pub fn generated_drafts_from(
        &self,
        job: &JobIdentityId,
        start: &str,
    ) -> Result<Vec<(String, String, i64)>, WorkspaceError> {
        Ok(self.store.generated_drafts_from(job.as_str(), start)?)
    }

    /// Persist a consumed prefill record before any browser field writes.
    pub fn record_consumed_prefill_grant(
        &mut self,
        grant: &waypoint_store::prefill_grants::PrefillGrantRecord,
    ) -> Result<(), WorkspaceError> {
        self.store.record_consumed_prefill_grant(grant)?;
        Ok(())
    }

    /// Records nonblank `reason` for saved job `id` at `timestamp` Unix seconds.
    /// This queues manual review separately from application state.
    /// # Errors
    /// Rejects missing job, blank reason or workspace write failure.
    pub fn mark_manual_review(
        &self,
        id: &JobIdentityId,
        reason: &str,
        timestamp: i64,
    ) -> Result<(), WorkspaceError> {
        if self.store.get_job(id)?.is_none() {
            return Err(WorkspaceError::NotFound(id.as_str().to_string()));
        }
        if reason.trim().is_empty() {
            return Err(WorkspaceError::Export(
                "Review reason must not be empty".into(),
            ));
        }
        self.store
            .mark_manual_review(id.as_str(), reason, timestamp)?;
        Ok(())
    }

    /// Save a browser observation inside the same transaction as the review reason.
    /// Returns false for a retry of the latest receipt.
    /// # Errors
    /// Reports missing jobs and storage errors.
    pub fn save_link_check(
        &self,
        job: &JobIdentityId,
        source_route: bool,
        binding: &Sha256Digest,
        receipt: &Sha256Digest,
        check: &waypoint_store::review::LinkCheck,
    ) -> Result<bool, WorkspaceError> {
        Ok(self
            .store
            .save_link_check(job, source_route, binding, receipt, check)?)
    }

    /// Read the last listing and application checks separately, even after review dismissal.
    /// # Errors
    /// Reports storage or decoding failures.
    pub fn link_checks(
        &self,
        job: &JobIdentityId,
    ) -> Result<Vec<waypoint_store::review::StoredLinkCheck>, WorkspaceError> {
        Ok(self.store.link_checks(job)?)
    }

    /// Bind one visual review to its attempt before starting the worker.
    pub fn begin_visual_attempt(
        &self,
        job: &JobIdentityId,
        reason: &str,
        attempt: &str,
        now: i64,
    ) -> Result<i64, WorkspaceError> {
        Ok(self
            .store
            .begin_visual_attempt(job.as_str(), reason, attempt, now)?)
    }

    /// Return the next page of pending visual archive bindings at startup.
    pub fn pending_visual_attempts(
        &self,
        after: i64,
    ) -> Result<Vec<waypoint_store::review::PendingVisual>, WorkspaceError> {
        Ok(self.store.pending_visual_attempts(after)?)
    }

    /// Replace a matching interrupted visual review with a manual outcome.
    pub fn recover_visual_attempt(
        &self,
        receipt: &waypoint_store::review::PendingVisual,
        outcome: &str,
        now: i64,
    ) -> Result<bool, WorkspaceError> {
        Ok(self.store.recover_visual_attempt(receipt, outcome, now)?)
    }

    /// Record a terminal reason for this job and replace the exact pending revision.
    /// A newer occurrence is retained. The caller owns deduplication of terminal results.
    /// # Errors
    /// Rejects missing jobs, empty reasons and failed atomic updates.
    pub fn replace_pending_review(
        &self,
        id: &JobIdentityId,
        pending: &str,
        revision: i64,
        outcome: &str,
        timestamp: i64,
    ) -> Result<(), WorkspaceError> {
        if self.store.get_job(id)?.is_none() {
            return Err(WorkspaceError::NotFound(id.as_str().to_string()));
        }
        if pending.trim().is_empty() || outcome.trim().is_empty() || pending == outcome {
            return Err(WorkspaceError::Export(
                "Expected distinct review reasons".into(),
            ));
        }
        Ok(self
            .store
            .replace_pending_review(id.as_str(), pending, revision, outcome, timestamp)?)
    }

    /// Returns every saved manual-review summary, latest update first and job ID
    /// as tiebreaker, including the current reason revision and count.
    /// # Errors
    /// Returns workspace read failures.
    pub fn manual_reviews(
        &self,
    ) -> Result<Vec<waypoint_store::review::ManualReview>, WorkspaceError> {
        Ok(self.store.manual_reviews()?)
    }

    /// Returns the current manual-review summary for job `id`, or None if absent.
    /// # Errors
    /// Returns workspace read failure.
    pub fn manual_review(
        &self,
        id: &JobIdentityId,
    ) -> Result<Option<waypoint_store::review::ManualReview>, WorkspaceError> {
        Ok(self.store.manual_review(id.as_str())?)
    }

    /// Returns up to 20 saved reasons with individual revisions for job `id`,
    /// latest update first with reason text as tiebreaker.
    /// # Errors
    /// Returns workspace read failure.
    pub fn manual_review_reasons(
        &self,
        id: &JobIdentityId,
    ) -> Result<Vec<waypoint_store::review::ReviewReason>, WorkspaceError> {
        Ok(self.store.manual_review_reasons(id.as_str())?)
    }

    /// Clears exactly `reason` on job `id` if its observed `revision` still
    /// matches. Returns true when removed; preserves other reasons.
    /// # Errors
    /// Returns workspace transaction failure.
    pub fn clear_manual_review_reason(
        &self,
        id: &JobIdentityId,
        reason: &str,
        revision: i64,
    ) -> Result<bool, WorkspaceError> {
        Ok(self
            .store
            .clear_manual_review_reason(id.as_str(), reason, revision)?)
    }

    /// Clears the complete review for `id` only at its observed maximum reason
    /// `revision`. Returns true when removed, false if absent or changed.
    /// # Errors
    /// Returns workspace write failure.
    pub fn clear_manual_review_if_current(
        &self,
        id: &JobIdentityId,
        revision: i64,
    ) -> Result<bool, WorkspaceError> {
        Ok(self
            .store
            .clear_manual_review_if_current(id.as_str(), revision)?)
    }

    /// Removes the manual-review queue for job `id` without a revision check.
    /// For a reviewed UI action use [`Self::clear_manual_review_if_current`].
    /// # Errors
    /// Returns workspace write failure.
    pub fn clear_manual_review(&self, id: &JobIdentityId) -> Result<(), WorkspaceError> {
        self.store.clear_manual_review(id.as_str())?;
        Ok(())
    }

    /// Returns the saved job for typed `id`, or None when absent. Does not filter
    /// visibility or update source evidence.
    /// # Errors
    /// Returns workspace read failure.
    pub fn job(&self, id: &JobIdentityId) -> Result<Option<StoredJob>, WorkspaceError> {
        Ok(self.store.get_job(id)?)
    }

    /// Returns stored archive/restore revisions keyed by saved job ID. Jobs
    /// without a visibility row default to active, not missing.
    /// # Errors
    /// Returns workspace read failure.
    pub fn job_visibility_overrides(
        &self,
    ) -> Result<HashMap<String, JobVisibility>, WorkspaceError> {
        Ok(self.store.job_visibility_overrides()?)
    }

    /// Returns the stored visibility override and archive revision for `id`, or
    /// None when there is no override row (including an unchanged or missing job).
    /// # Errors
    /// Returns workspace read failure.
    pub fn job_visibility(
        &self,
        id: &JobIdentityId,
    ) -> Result<Option<waypoint_store::job_visibility::JobVisibility>, WorkspaceError> {
        Ok(self.store.job_visibility(id)?)
    }

    /// Applies `archived` for job `id` only at `observed_revision`. Returns
    /// Saved, Missing, Stale or RevisionLimit; repeated identical selection
    /// keeps its revision. Changes visibility, not the application stage.
    /// # Errors
    /// Returns workspace transaction failure.
    pub fn set_job_visibility(
        &mut self,
        id: &JobIdentityId,
        archived: bool,
        observed_revision: u64,
    ) -> Result<JobVisibilityUpdate, WorkspaceError> {
        Ok(self
            .store
            .set_job_visibility(id, archived, observed_revision)?)
    }

    /// Returns saved application URLs keyed by job identity only while their listing source and
    /// URL still match.
    /// # Errors
    /// Reports a workspace read or stored-row decoding failure.
    pub fn job_application_routes(
        &self,
    ) -> Result<std::collections::HashMap<String, String>, WorkspaceError> {
        Ok(self.store.job_application_routes()?)
    }

    /// Returns the saved application URL for this job only while its listing binding matches,
    /// otherwise None.
    /// # Errors
    /// Reports a workspace read or stored-row decoding failure.
    pub fn job_application_route(
        &self,
        id: &JobIdentityId,
    ) -> Result<Option<String>, WorkspaceError> {
        Ok(self.store.job_application_route(id)?)
    }

    /// Reports whether multiple saved publisher records use this exact application link.
    /// # Errors
    /// Reports a workspace read or stored-row decoding failure.
    pub fn shared_application_route(&self, destination: &str) -> Result<bool, WorkspaceError> {
        Ok(self.store.shared_application_route(destination)?)
    }

    /// Returns the retained published salary observation only while the job’s source, listing URL
    /// and content hash match; None means no matching observation.
    /// # Errors
    /// Reports a workspace read or stored-row decoding failure.
    pub fn published_salary(
        &self,
        id: &JobIdentityId,
    ) -> Result<Option<waypoint_store::published_salary::SalaryObservation>, WorkspaceError> {
        Ok(self.store.published_salary(id)?)
    }

    /// Returns retained published compensation tiers only while the saved source, listing URL and
    /// content hash match; otherwise None.
    /// # Errors
    /// Reports a workspace read or stored-row decoding failure.
    pub fn published_compensation(
        &self,
        id: &JobIdentityId,
    ) -> Result<Option<waypoint_store::published_salary::TierObservation>, WorkspaceError> {
        Ok(self.store.published_compensation(id)?)
    }

    /// Returns the saved description of `id`, retaining absent (None) versus
    /// present-empty content.
    /// # Errors
    /// Returns workspace read failure.
    pub fn job_description(&self, id: &JobIdentityId) -> Result<Option<String>, WorkspaceError> {
        Ok(self.store.job_description(id)?)
    }

    /// Atomically replaces the expected saved description when still editable, returning the
    /// explicit updated/unchanged/stale/missing/stage outcome. An update invalidates prior packets
    /// and grants and returns approved jobs to prepared.
    /// # Errors
    /// Reports description, duplicate indexing or transaction failure.
    pub fn replace_reviewed_description(
        &self,
        id: &JobIdentityId,
        expected: Option<&str>,
        replacement: &str,
        at: &str,
    ) -> Result<waypoint_store::ReviewedDescriptionResult, WorkspaceError> {
        Ok(self
            .store
            .replace_reviewed_description(id, expected, replacement, at)?)
    }

    /// Stores the first bounded sealed listing metadata and ordered image segments for the job.
    /// False means a first capture already exists.
    /// # Errors
    /// Rejects invalid capture payload, unavailable protected storage or persistence failure.
    pub fn save_job_capture(
        &self,
        id: &JobIdentityId,
        metadata: &[u8],
        segments: &[Vec<u8>],
    ) -> Result<bool, WorkspaceError> {
        Ok(self
            .store
            .save_job_capture(id.as_str(), metadata, segments)?)
    }

    /// Returns the retained first metadata and image sequence, or None if absent. This is
    /// historical evidence, not a live-page check.
    /// # Errors
    /// Reports database read or unsealing failure.
    pub fn job_capture(
        &self,
        id: &JobIdentityId,
    ) -> Result<Option<waypoint_store::job_capture::JobCapture>, WorkspaceError> {
        Ok(self.store.job_capture(id.as_str())?)
    }

    /// Stores one complete sealed follow-up for the same listing addresses as the retained
    /// incomplete first capture. False means no qualifying first/follow-up binding or an existing
    /// follow-up.
    /// # Errors
    /// Rejects invalid payload, malformed stored metadata, unavailable protection or persistence
    /// failure.
    pub fn save_job_capture_followup(
        &self,
        id: &JobIdentityId,
        metadata: &[u8],
        segments: &[Vec<u8>],
    ) -> Result<bool, WorkspaceError> {
        Ok(self
            .store
            .save_job_capture_followup(id.as_str(), metadata, segments)?)
    }

    /// Returns the retained follow-up metadata and image sequence, or None if absent. Does not
    /// replace or recheck the first observation.
    /// # Errors
    /// Reports database read or unsealing failure.
    pub fn job_capture_followup(
        &self,
        id: &JobIdentityId,
    ) -> Result<Option<waypoint_store::job_capture::JobCapture>, WorkspaceError> {
        Ok(self.store.job_capture_followup(id.as_str())?)
    }

    /// Returns only the retained first capture metadata bytes, or None if absent; no image
    /// segments are read.
    /// # Errors
    /// Reports database read or unsealing failure.
    pub fn job_capture_metadata(
        &self,
        id: &JobIdentityId,
    ) -> Result<Option<Vec<u8>>, WorkspaceError> {
        Ok(self.store.job_capture_metadata(id.as_str())?)
    }

    /// Returns only the retained follow-up metadata bytes, or None if absent; no images are read.
    /// # Errors
    /// Reports database read or unsealing failure.
    pub fn job_capture_followup_metadata(
        &self,
        id: &JobIdentityId,
    ) -> Result<Option<Vec<u8>>, WorkspaceError> {
        Ok(self.store.job_capture_followup_metadata(id.as_str())?)
    }

    /// Stores bounded sealed source-only metadata when no first capture or prior source-only row
    /// exists. Returns whether a row was inserted.
    /// # Errors
    /// Rejects invalid metadata, unavailable protection or persistence failure.
    pub fn save_job_source_only(
        &self,
        id: &JobIdentityId,
        metadata: &[u8],
    ) -> Result<bool, WorkspaceError> {
        Ok(self.store.save_job_source_only(id.as_str(), metadata)?)
    }

    /// Returns the retained source-only metadata bytes, or None if absent.
    /// # Errors
    /// Reports database read or unsealing failure.
    pub fn job_source_only(&self, id: &JobIdentityId) -> Result<Option<Vec<u8>>, WorkspaceError> {
        Ok(self.store.job_source_only(id.as_str())?)
    }

    /// Replaces the saved Gmail credential bytes using the existing protected storage. Does not
    /// connect to the provider.
    /// # Errors
    /// Reports unavailable protection, seal or database write failure.
    pub fn save_gmail_credentials(&self, value: &[u8]) -> Result<(), WorkspaceError> {
        Ok(self.store.save_gmail_credentials(value)?)
    }

    /// Returns whether the configured store supports the required protected Gmail credential
    /// storage. Does not establish connection state.
    pub fn can_store_gmail_credentials(&self) -> bool {
        self.store.can_store_gmail_credentials()
    }

    /// Returns the saved protected Gmail credential bytes, or None if absent. Does not test a
    /// provider connection.
    /// # Errors
    /// Reports unavailable protection, unsealing or database read failure.
    pub fn gmail_credentials(&self) -> Result<Option<Vec<u8>>, WorkspaceError> {
        Ok(self.store.gmail_credentials()?)
    }

    /// Removes the saved Gmail credential entry; absence is also success. Does not revoke
    /// provider-side credentials.
    /// # Errors
    /// Reports a workspace persistence failure.
    pub fn clear_gmail_credentials(&self) -> Result<(), WorkspaceError> {
        Ok(self.store.clear_gmail_credentials()?)
    }

    /// Reserve one conservative Jobicy fetch per hour across application restarts.
    pub fn reserve_jobicy_fetch(&mut self, timestamp: i64) -> Result<bool, WorkspaceError> {
        Ok(self.store.reserve_jobicy_fetch(timestamp)?)
    }

    /// Return current source evidence, retaining legacy confirmed-remote values.
    pub fn job_remote_status(&self, id: &JobIdentityId) -> Result<Option<bool>, WorkspaceError> {
        let evidence = self.store.job_remote_evidence(id)?;
        if evidence.is_some() {
            return Ok(evidence);
        }
        Ok(self
            .store
            .get_job(id)?
            .and_then(|job| job.remote.then_some(true)))
    }

    /// Counts all saved jobs in the workspace, including archived jobs.
    /// # Errors
    /// Returns workspace query failure.
    pub fn job_count(&self) -> Result<u64, WorkspaceError> {
        Ok(self.store.job_count()?)
    }

    /// Visits saved tracker projections in ascending job identity order, including archived
    /// entries. Stops on the first callback error.
    /// # Errors
    /// Propagates database/decoding or visitor failure.
    pub fn visit_tracker_jobs<E: From<StoreError>>(
        &self,
        visit: impl FnMut(waypoint_store::job_tracker::TrackerJob) -> Result<(), E>,
    ) -> Result<(), E> {
        self.store.visit_tracker_jobs(visit)
    }

    /// Resolve a known mirror URL back to its canonical job identity. The UI
    /// uses this so a pasted/duplicated posting URL finds the tracked job.
    pub fn resolve_alias(&self, url: &str) -> Result<Option<String>, WorkspaceError> {
        Ok(self.store.resolve_alias(url)?)
    }

    /// Track a job the candidate already knows about: their own research, a
    /// pasted URL, or a saved local page. This is real product surface (it is
    /// how "I found this myself" enters the pipeline, and how scripts import
    /// jobs), not a test hook.
    ///
    /// The URL is stored exactly as supplied — all *fetches* remain guarded by
    /// the permission registry and the network layer's public-host checks.
    pub fn import_job(&mut self, job: StoredJob) -> Result<(), WorkspaceError> {
        self.store.upsert_job(&job)?;
        Ok(())
    }

    /// Add a manually described posting and its description atomically.
    pub fn import_manual_job(
        &mut self,
        job: StoredJob,
        description: Option<&str>,
    ) -> Result<(), WorkspaceError> {
        self.store.insert_manual_job(&job, description)?;
        Ok(())
    }

    /// Refresh a listing observation only if the saved snapshot is unchanged.
    pub fn refresh_job_observation(
        &self,
        job: &StoredJob,
        description: &str,
        observed_at: i64,
    ) -> Result<bool, WorkspaceError> {
        Ok(self
            .store
            .refresh_job_observation(job, description, observed_at)?)
    }

    /// Returns retained possible duplicate pairs other than those decided different, ordered by
    /// pair identity. Does not assert that the jobs are identical.
    /// # Errors
    /// Reports a workspace read or stored-row decoding failure.
    pub fn possible_duplicates(
        &self,
    ) -> Result<Vec<waypoint_store::duplicates::PossibleDuplicate>, WorkspaceError> {
        Ok(self.store.possible_duplicates()?)
    }

    /// Returns a bounded page of retained review pairs for the supplied job and counterpart
    /// cursor, with the current total.
    /// # Errors
    /// Reports a workspace read or stored-row decoding failure.
    pub fn duplicate_review_page(
        &self,
        job: &JobIdentityId,
        after: &str,
    ) -> Result<waypoint_store::duplicates::DuplicateReviewPage, WorkspaceError> {
        Ok(self.store.duplicate_review_page(job.as_str(), after)?)
    }

    /// Add a missing source identifier together with its duplicate evidence.
    pub fn add_requisition_and_refresh(&self, job: &StoredJob) -> Result<bool, WorkspaceError> {
        Ok(self.store.add_requisition_and_refresh(job)?)
    }

    /// Advances one bounded duplicate-indexing step and returns its cursor, if any.
    /// # Errors
    /// Reports a workspace persistence failure.
    pub fn index_next_duplicate_job(&self, after: &str) -> Result<Option<String>, WorkspaceError> {
        Ok(self.store.index_next_duplicate_job(after)?)
    }

    /// Advances one atomic bounded duplicate-indexing step, returning its cursor and reported
    /// progress.
    /// # Errors
    /// Reports a workspace persistence failure.
    pub fn index_next_duplicate_step(
        &self,
        after: &str,
    ) -> Result<waypoint_store::duplicates::DuplicateIndexStep, WorkspaceError> {
        Ok(self.store.index_next_duplicate_step(after)?)
    }

    /// Returns whether a saved indexing marker or legacy comparison cursor still requires work.
    /// Does not prove complete duplicate detection.
    /// # Errors
    /// Reports a workspace read or stored-row decoding failure.
    pub fn duplicate_index_pending(&self) -> Result<bool, WorkspaceError> {
        Ok(self.store.duplicate_index_pending()?)
    }

    /// Returns counts of total jobs, pending index work, bounded comparisons and missing employer
    /// evidence, in that order. These are work measurements, not proof of deduplication.
    /// # Errors
    /// Reports a workspace read or stored-row decoding failure.
    pub fn duplicate_coverage_counts(&self) -> Result<(u64, u64, u64, u64), WorkspaceError> {
        Ok(self.store.duplicate_coverage_counts()?)
    }

    /// Returns bounded undecided employer/requisition neighbor candidates for the job with a
    /// truncation flag. The candidates are not duplicate decisions.
    /// # Errors
    /// Reports a workspace read or stored-row decoding failure.
    pub fn duplicate_neighbors(
        &self,
        id: &JobIdentityId,
    ) -> Result<(Vec<StoredJob>, bool), WorkspaceError> {
        Ok(self.store.duplicate_neighbors(id.as_str())?)
    }

    /// Returns a bounded page of undecided neighbor candidates for the job after the supplied
    /// cursor, with the next cursor if any.
    /// # Errors
    /// Reports a workspace read or stored-row decoding failure.
    pub fn duplicate_neighbors_page(
        &self,
        id: &JobIdentityId,
        after: &str,
    ) -> Result<(Vec<StoredJob>, Option<String>), WorkspaceError> {
        Ok(self.store.duplicate_neighbors_page(id.as_str(), after)?)
    }

    /// Returns a primary-key page of other saved jobs after the cursor, plus the next cursor if
    /// any; no similarity claim is made.
    /// # Errors
    /// Reports a workspace read or stored-row decoding failure.
    pub fn duplicate_all_jobs_page(
        &self,
        id: &JobIdentityId,
        after: &str,
    ) -> Result<(Vec<StoredJob>, Option<String>), WorkspaceError> {
        Ok(self.store.duplicate_all_jobs_page(id.as_str(), after)?)
    }

    /// Atomically records the supplied counterpart IDs and reasons as candidate pairs (excluding
    /// self), returning the number inserted. Does not decide equivalence.
    /// # Errors
    /// Reports a workspace persistence failure.
    pub fn add_ai_duplicates(
        &self,
        first: &JobIdentityId,
        matches: &[(String, String)],
    ) -> Result<usize, WorkspaceError> {
        Ok(self.store.add_ai_duplicates(first.as_str(), matches)?)
    }

    /// Opens the user-selected saved pair for review and returns its decision record, or None if
    /// unavailable.
    /// # Errors
    /// Reports lookup or review-state persistence failure.
    pub fn select_duplicate_pair(
        &self,
        first: &JobIdentityId,
        second: &JobIdentityId,
    ) -> Result<Option<waypoint_store::duplicates::PossibleDuplicate>, WorkspaceError> {
        Ok(self
            .store
            .select_duplicate_pair(first.as_str(), second.as_str())?)
    }

    /// Opens the selected saved pair and returns the review record and counterpart listing in one
    /// transaction, or None if unavailable.
    /// # Errors
    /// Reports lookup or review-state persistence failure.
    pub fn select_duplicate_pair_with_listing(
        &self,
        first: &JobIdentityId,
        second: &JobIdentityId,
    ) -> Result<Option<(waypoint_store::duplicates::PossibleDuplicate, StoredJob)>, WorkspaceError>
    {
        Ok(self
            .store
            .select_duplicate_pair_with_listing(first.as_str(), second.as_str())?)
    }

    /// Opens a qualifying related Greenhouse pair and returns its review record and counterpart
    /// listing, or None when unsupported.
    /// # Errors
    /// Reports lookup or review-state persistence failure.
    pub fn select_related_greenhouse_pair(
        &self,
        first: &JobIdentityId,
        second: &JobIdentityId,
    ) -> Result<Option<(waypoint_store::duplicates::PossibleDuplicate, StoredJob)>, WorkspaceError>
    {
        Ok(self
            .store
            .select_related_greenhouse_pair(first.as_str(), second.as_str())?)
    }

    /// Returns the bounded related Greenhouse listing observations for the saved job after the
    /// cursor; these are review candidates.
    /// # Errors
    /// Reports a workspace read or stored-row decoding failure.
    pub fn greenhouse_related_postings(
        &self,
        job: &JobIdentityId,
        after: &str,
    ) -> Result<waypoint_store::duplicates::RelatedGreenhousePostings, WorkspaceError> {
        Ok(self.store.greenhouse_related_postings(job, after)?)
    }

    /// Returns whether unresolved or non-preferred same-role review evidence currently holds the
    /// job.
    /// # Errors
    /// Reports a workspace read or stored-row decoding failure.
    pub fn has_duplicate_hold(&self, id: &JobIdentityId) -> Result<bool, WorkspaceError> {
        Ok(self.store.has_duplicate_hold(id.as_str())?)
    }

    /// Returns whether the exact pair still has a pending review revision.
    /// # Errors
    /// Reports a workspace read or stored-row decoding failure.
    pub fn pending_duplicate_pair(
        &self,
        a: &JobIdentityId,
        b: &JobIdentityId,
    ) -> Result<bool, WorkspaceError> {
        Ok(self.store.pending_duplicate_pair(a.as_str(), b.as_str())?)
    }

    /// Reads the current unresolved comparison and publisher relationship without
    /// opening a pair. Resolved or missing comparisons return None.
    /// # Errors
    /// Propagates unavailable workspace or stored data errors.
    pub fn pending_duplicate_review(
        &self,
        a: &JobIdentityId,
        b: &JobIdentityId,
    ) -> Result<Option<waypoint_store::duplicates::PossibleDuplicate>, WorkspaceError> {
        Ok(self
            .store
            .saved_duplicate_pair(a.as_str(), b.as_str())?
            .filter(|pair| pair.status == "pending"))
    }

    /// Returns the pending review revision for saved jobs `a` and `b`, or
    /// `None` when the pair is absent or resolved.
    /// # Errors
    /// Propagates unavailable workspace state.
    pub fn pending_duplicate_pair_revision(
        &self,
        a: &JobIdentityId,
        b: &JobIdentityId,
    ) -> Result<Option<i64>, WorkspaceError> {
        Ok(self
            .store
            .pending_duplicate_pair_revision(a.as_str(), b.as_str())?)
    }

    /// Records same/different for the pending pair only at the supplied review revision,
    /// preferring `a` if same. False means no matching update.
    /// # Errors
    /// Reports a workspace persistence failure.
    pub fn decide_duplicate_at_revision(
        &self,
        a: &JobIdentityId,
        b: &JobIdentityId,
        same: bool,
        revision: i64,
    ) -> Result<bool, WorkspaceError> {
        Ok(self
            .store
            .decide_duplicate_at_revision(a.as_str(), b.as_str(), same, revision)?)
    }

    /// Updates the existing pair decision without a revision precondition, preferring `a` if same.
    /// Returns whether a saved pair was updated.
    /// # Errors
    /// Reports a workspace persistence failure.
    pub fn decide_duplicate(
        &self,
        a: &JobIdentityId,
        b: &JobIdentityId,
        same: bool,
    ) -> Result<bool, WorkspaceError> {
        Ok(self.store.decide_duplicate(a.as_str(), b.as_str(), same)?)
    }

    /// Drive an application-state change. Illegal transitions are refused with
    /// an error rather than silently applied — the state machine is a product
    /// invariant, not a UI suggestion.
    pub fn set_state(
        &mut self,
        id: &JobIdentityId,
        next: ApplicationState,
    ) -> Result<bool, WorkspaceError> {
        Self::set_state_in_store(&mut self.store, id, next)
    }

    fn set_state_in_store(
        store: &mut Store,
        id: &JobIdentityId,
        next: ApplicationState,
    ) -> Result<bool, WorkspaceError> {
        let mut job = store
            .get_job(id)?
            .ok_or_else(|| WorkspaceError::NotFound(id.as_str().to_string()))?;
        if job.state == next {
            return Ok(true);
        }
        if !job.state.may_transition_to(next) {
            return Err(WorkspaceError::IllegalTransition {
                from: job.state,
                to: next,
            });
        }
        job.state = next;
        store.upsert_job(&job)?;
        Ok(true)
    }

    /// The whole pipeline: permission gate → bounded fetch → parse → identity →
    /// dedup → persist → observation → alias. Degradation is always reported.
    pub fn discover(
        &mut self,
        targets: &[DiscoveryTarget],
        fetcher: &dyn Fetcher,
        now_unix: i64,
    ) -> DiscoveryOutcome {
        let mut outcome = DiscoveryOutcome::default();
        let mut scheduled = Scheduler::new(self.budgets);
        for target in targets {
            let (mut status, postings) = self.discovery_postings(
                target,
                |url| fetcher.get(url),
                now_unix,
                &mut scheduled,
                &mut outcome,
            );
            if !postings.is_empty() {
                let before_import = outcome.clone();
                let import = self.store.atomic_write(|store| {
                    Self::persist_board(store, postings, now_unix, &mut status, &mut outcome, || {})
                });
                if let Err(error) = import {
                    outcome = before_import;
                    status.state = SourceFetchState::NetworkError;
                    status.results = 0;
                    status.detail = Some(format!("store error: {error}"));
                }
            }
            outcome.coverage.sources.push(status);
        }
        self.remember_discovery(&outcome);
        outcome
    }

    fn remember_discovery(&mut self, outcome: &DiscoveryOutcome) {
        self.coverage = outcome.coverage.clone();
        self.last_outcome = Some(outcome.clone());
    }

    /// Commit a previously fetched board and its optional durable progress receipt
    /// together. Only the exact registered request can supply the board response.
    pub fn import_fetched_board<T>(
        &mut self,
        target: &DiscoveryTarget,
        request_url: &str,
        response: Result<String, FetchFailure>,
        observed_at: i64,
        report: impl FnOnce(&DiscoveryOutcome) -> Result<(T, Option<String>), WorkspaceError>,
    ) -> Result<T, WorkspaceError> {
        self.import_fetched_board_with_progress(
            target,
            request_url,
            response,
            observed_at,
            || {},
            report,
        )
    }

    /// Like [Self::import_fetched_board], calling `on_row` after processing each
    /// posting. This is a liveness signal inside the transaction. Only the
    /// committed checkpoint proves that the board was saved.
    /// # Errors
    /// Rolls back the complete board on persistence or checkpoint failure.
    pub fn import_fetched_board_with_progress<T>(
        &mut self,
        target: &DiscoveryTarget,
        request_url: &str,
        response: Result<String, FetchFailure>,
        observed_at: i64,
        on_row: impl FnMut(),
        report: impl FnOnce(&DiscoveryOutcome) -> Result<(T, Option<String>), WorkspaceError>,
    ) -> Result<T, WorkspaceError> {
        let mut outcome = DiscoveryOutcome::default();
        let (mut status, postings) = self.discovery_postings(
            target,
            |permitted_url| {
                if permitted_url == request_url {
                    response
                } else {
                    Err(FetchFailure::Network(
                        "Board response belongs to a different request".into(),
                    ))
                }
            },
            observed_at,
            &mut Scheduler::new(self.budgets),
            &mut outcome,
        );
        let value = self
            .store
            .atomic_write(|store| -> Result<T, WorkspaceError> {
                Self::persist_board(
                    store,
                    postings,
                    observed_at,
                    &mut status,
                    &mut outcome,
                    on_row,
                )?;
                outcome.coverage.sources.push(status);
                let (value, checkpoint) = report(&outcome)?;
                if let Some(content) = checkpoint {
                    store.save_board_discovery_checkpoint(&content)?;
                }
                Ok(value)
            })?;
        self.remember_discovery(&outcome);
        Ok(value)
    }

    fn discovery_postings(
        &self,
        target: &DiscoveryTarget,
        fetch: impl FnOnce(&str) -> Result<String, FetchFailure>,
        now_unix: i64,
        scheduled: &mut Scheduler,
        outcome: &mut DiscoveryOutcome,
    ) -> (SourceStatus, Vec<RawPosting>) {
        let status = |state, detail| SourceStatus {
            source: target.source.clone(),
            state,
            results: 0,
            last_checked: Some(now_unix.to_string()),
            detail,
        };
        let failed = |state, detail| (status(state, Some(detail)), Vec::new());
        let request = match discovery_plan(&self.registry, &target.source, &target.board) {
            Ok(request) => request,
            Err(error) => {
                return failed(
                    SourceFetchState::Unsupported,
                    format!("not permitted by the source registry: {error}"),
                )
            }
        };
        if !scheduled.acquire_fetch() {
            outcome.budget_refused += 1;
            return failed(
                SourceFetchState::NetworkError,
                "fetch refused: bounded-worker budget exhausted".into(),
            );
        }
        let body = fetch(&request.url);
        scheduled.release_fetch();
        let body = match body {
            Ok(body) => body,
            Err(FetchFailure::AccessDenied(error)) => {
                return failed(SourceFetchState::AccessDenied, error)
            }
            Err(FetchFailure::Network(error)) => {
                return failed(SourceFetchState::NetworkError, error)
            }
        };
        outcome.fetched += 1;
        match parse_discovery_payload(&target.source, &target.board, &body) {
            Ok(postings) => {
                outcome.parsed += postings.len();
                let state = if postings.is_empty() {
                    SourceFetchState::Empty
                } else {
                    SourceFetchState::Ok
                };
                (status(state, None), postings)
            }
            Err(error) => {
                outcome.drift += 1;
                failed(SourceFetchState::ParserDrift, error)
            }
        }
    }

    fn persist_board(
        store: &mut Store,
        postings: Vec<RawPosting>,
        observed_at: i64,
        status: &mut SourceStatus,
        outcome: &mut DiscoveryOutcome,
        mut on_row: impl FnMut(),
    ) -> Result<(), WorkspaceError> {
        let mut batch = waypoint_store::duplicates::DuplicateBatch::default();
        for posting in postings {
            status.record_posting(Self::persist_posting(
                store,
                &posting,
                &mut batch,
                observed_at,
                outcome,
            )?);
            on_row();
        }
        Ok(())
    }

    /// Persist one parsed posting. Returns whether it is now visible as a job.
    fn persist_posting(
        store: &mut Store,
        posting: &RawPosting,
        batch: &mut waypoint_store::duplicates::DuplicateBatch,
        now_unix: i64,
        outcome: &mut DiscoveryOutcome,
    ) -> Result<bool, WorkspaceError> {
        // Never trust a URL that arrived inside a third-party payload.
        if !is_public_host_url(&posting.source_url) {
            outcome.rejected_urls += 1;
            return Ok(false);
        }
        let (id, existing, adopt_post) = match listing_identity::resolve(store, posting)? {
            ImportIdentity::Existing(job) => (job.id.clone(), Some(*job), None),
            ImportIdentity::AdoptGreenhouseManual { job, posting } => {
                (job.id.clone(), Some(*job), Some(posting))
            }
            ImportIdentity::New(id) => (id, None, None),
            ImportIdentity::UnresolvedJobicy => {
                outcome.unresolved_postings += 1;
                return Ok(false);
            }
            ImportIdentity::UnresolvedGreenhouse => {
                outcome.unresolved_greenhouse_postings += 1;
                return Ok(false);
            }
            ImportIdentity::Invalid => {
                outcome.rejected_urls += 1;
                return Ok(false);
            }
        };
        let employer = match existing.as_ref() {
            Some(job)
                if posting.source == "greenhouse"
                    && job.source == posting.source
                    && !posting.employer_from_source =>
            {
                job.employer.clone()
            }
            _ => posting.employer.clone(),
        };
        // Content hash covers the posting's *content* (with the source ref for
        // provenance), so "same requisition, changed title/location" is
        // detected as a new observation rather than a silent no-op.
        let hash = board_content_hash(
            &posting.title,
            &employer,
            &posting.location,
            &posting.content_hash_source,
            posting.description.as_deref(),
            posting.remote_evidence,
            BoardPay {
                range: posting.published_salary.as_ref(),
                tiers: posting.published_compensation.as_ref(),
            },
        );
        let now = now_unix.to_string();

        match existing {
            None => {
                let job = StoredJob {
                    id: id.clone(),
                    title: posting.title.clone(),
                    employer,
                    location: posting.location.clone(),
                    state: ApplicationState::Discovered,
                    canonical_url: Some(posting.source_url.clone()),
                    content_hash: Some(hash.clone()),
                    first_seen: Some(now.clone()),
                    last_seen: Some(now.clone()),
                    remote: posting.remote,
                    source: posting.source.clone(),
                    requisition_id: posting.requisition_id.clone(),
                    posted_at: posting.posted_at.clone(),
                };
                store.upsert_observed_job(&job, posting.description.as_deref())?;
                store.set_job_remote_evidence(&id, &hash, posting.remote_evidence)?;
                store.find_possible_duplicates_in_batch(&job, batch)?;
                store.record_observation(
                    &id,
                    &now,
                    &format!("discover:{}", posting.source),
                    ApplicationState::Discovered,
                    &hash,
                )?;
                outcome.inserted += 1;
            }
            Some(existing) => {
                if existing
                    .last_seen
                    .as_deref()
                    .and_then(|time| time.parse::<i64>().ok())
                    .is_some_and(|time| time > 0 && time > now_unix)
                {
                    outcome.superseded += 1;
                    return Ok(true);
                }
                if let Some(post) = adopt_post {
                    store.bind_greenhouse_manual_posting(
                        &posting.employer_namespace,
                        post,
                        &existing.id,
                    )?;
                }
                let previous_url = existing.canonical_url.as_deref();
                let url_changed = previous_url != Some(posting.source_url.as_str());
                let moved = url_changed
                    && !previous_url.is_some_and(|url| posting.is_greenhouse_tracking_variant(url));
                let requisition =
                    listing_identity::refreshed_requisition(&existing, posting, &employer);
                match dedup_decision(&existing.id, &id, existing.content_hash.as_deref(), &hash) {
                    DedupDecision::SameObservation => {
                        // Older Greenhouse imports mislabeled update time and
                        // listing ID as publication date and requisition number.
                        // Correct these even when listing content is unchanged.
                        let mut corrected = existing.clone();
                        corrected.last_seen = latest_seen(existing.last_seen.as_deref(), now_unix);
                        let remote_changed =
                            existing.source == posting.source && existing.remote != posting.remote;
                        if remote_changed {
                            corrected.remote = posting.remote;
                        }
                        let metadata_changed = existing.source == "greenhouse"
                            && posting.source == "greenhouse"
                            && (existing.posted_at != posting.posted_at
                                || existing.requisition_id != requisition);
                        if metadata_changed {
                            corrected.posted_at = posting.posted_at.clone();
                            corrected.requisition_id = requisition;
                        }
                        if moved {
                            corrected.canonical_url = Some(posting.source_url.clone());
                        }
                        if corrected.last_seen != existing.last_seen
                            || metadata_changed
                            || moved
                            || remote_changed
                        {
                            store.upsert_job(&corrected)?;
                        }
                        if metadata_changed || moved {
                            store.find_possible_duplicates_in_batch(&corrected, batch)?;
                        }
                        if let Some(description) = posting.description.as_deref() {
                            store.restore_missing_job_description(&id, description)?;
                        }
                        if moved || remote_changed {
                            store.record_observation(
                                &id,
                                &now,
                                &format!("discover:{}", posting.source),
                                corrected.state,
                                &hash,
                            )?;
                            outcome.updated += 1;
                        } else {
                            outcome.unchanged += 1;
                        }
                    }
                    DedupDecision::NewObservation { .. } | DedupDecision::DifferentJob => {
                        outcome.updated += 1;
                        let saved_description = store.job_description(&id)?;
                        let retain_description = match (
                            existing.content_hash.as_deref(),
                            saved_description.as_deref(),
                        ) {
                            (_, Some(_)) if adopt_post.is_some() => true,
                            (Some(previous), Some(saved))
                                if existing.source == posting.source
                                    && posting.description.as_deref() != Some(saved) =>
                            {
                                // If saved text no longer reproduces the previous publisher
                                // revision, keep it for the user's explicit reinspection choice.
                                let salary = store.published_salary(&id)?;
                                let tiered = if posting.source == "ashby" {
                                    store.published_compensation(&id)?
                                } else {
                                    None
                                };
                                previous
                                    != board_content_hash(
                                        &existing.title,
                                        &existing.employer,
                                        &existing.location,
                                        &posting.content_hash_source,
                                        Some(saved),
                                        store.job_remote_observation(&id)?,
                                        BoardPay {
                                            range: salary.as_ref().map(|value| &value.range),
                                            tiers: tiered.as_ref().map(|value| &value.compensation),
                                        },
                                    )
                            }
                            _ => false,
                        };
                        let mut merged = existing.clone();
                        // Re-discovery refreshes posting facts but must never
                        // regress an application state the user already drove.
                        merged.title = posting.title.clone();
                        merged.employer = employer;
                        merged.location = posting.location.clone();
                        if moved {
                            merged.canonical_url = Some(posting.source_url.clone());
                        }
                        merged.content_hash = Some(hash.clone());
                        merged.last_seen = latest_seen(existing.last_seen.as_deref(), now_unix);
                        merged.remote = posting.remote;
                        merged.source = posting.source.clone();
                        merged.requisition_id = requisition;
                        merged.posted_at = posting.posted_at.clone();
                        if retain_description {
                            store.upsert_job(&merged)?;
                            outcome.kept_saved_descriptions += 1;
                        } else {
                            store.upsert_observed_job(&merged, posting.description.as_deref())?;
                        }
                        store.find_possible_duplicates_in_batch(&merged, batch)?;
                        store.record_observation(
                            &id,
                            &now,
                            &format!("discover:{}", posting.source),
                            merged.state,
                            &hash,
                        )?;
                    }
                }
                let alias = if moved {
                    previous_url
                } else {
                    url_changed.then_some(posting.source_url.as_str())
                };
                if let Some(url) = alias {
                    store.add_alias(&id, url)?;
                }
                store.set_job_remote_evidence(&id, &hash, posting.remote_evidence)?;
            }
        }
        if posting.source == "greenhouse" {
            store.set_greenhouse_posting_ids(
                &id,
                &posting.employer_namespace,
                posting.greenhouse_posting_ids,
            )?;
        }
        if matches!(posting.source.as_str(), "jobicy" | "lever") {
            store.set_published_salary(
                &id,
                &posting.source,
                &posting.source_url,
                &hash,
                now_unix,
                posting.published_salary.as_ref(),
            )?;
        }
        if posting.source == "ashby" {
            store.set_published_compensation(
                &id,
                &posting.source,
                &posting.source_url,
                &hash,
                now_unix,
                posting.published_compensation.as_ref(),
            )?;
        }
        if matches!(posting.source.as_str(), "ashby" | "lever") {
            store.set_job_application_route(
                &id,
                &posting.source,
                &posting.source_url,
                posting.application_url.as_deref(),
            )?;
        }
        Ok(true)
    }
}

/// The registry is the shipped policy file — one source of truth.
pub fn default_registry() -> PermissionRegistry {
    PermissionRegistry::from_json(waypoint_policy::INITIAL_REGISTRY_JSON)
        .expect("shipped source registry must always parse")
}

struct BoardPay<'a> {
    range: Option<&'a waypoint_domain::PublishedSalaryRange>,
    tiers: Option<&'a waypoint_domain::compensation::TieredCompensation>,
}

fn board_content_hash(
    title: &str,
    employer: &str,
    location: &str,
    source: &str,
    description: Option<&str>,
    remote: Option<bool>,
    pay: BoardPay<'_>,
) -> String {
    let mut content = format!("{title}|{employer}|{location}|{source}|{description:?}|{remote:?}");
    // Keep the historical digest for postings with no salary evidence.
    if let Some(salary) = pay.range {
        content.push_str("|salary=");
        content.push_str(&serde_json::to_string(salary).expect("salary contains only strings"));
    }
    if let Some(tiers) = pay.tiers {
        content.push_str("|tiers=");
        content.push_str(&serde_json::to_string(tiers).expect("compensation contains JSON fields"));
    }
    sha256_hex(content.as_bytes())
}

fn latest_seen(previous: Option<&str>, observed_at: i64) -> Option<String> {
    if observed_at <= 0 {
        return previous.map(str::to_owned);
    }
    match previous.and_then(|value| value.parse::<i64>().ok()) {
        Some(value) if value >= observed_at => previous.map(str::to_owned),
        _ => Some(observed_at.to_string()),
    }
}

/// Parses the supplied board response text with the selected source adapter and returns raw
/// posting observations. Does not fetch or import.
/// # Errors
/// Rejects unsupported source or adapter parse failure.
pub fn parse_discovery_payload(
    source: &str,
    board: &str,
    body: &str,
) -> Result<Vec<RawPosting>, String> {
    let parsed = match source {
        "greenhouse" => parse_greenhouse(board, body),
        "lever" | "lever-eu" => parse_lever_board(source, board, body),
        "ashby" => parse_ashby(board, body),
        "jobicy" => parse_jobicy(body),
        other => return Err(format!("no adapter registered for source '{other}'")),
    };
    parsed.map_err(|e| e.to_string())
}

/// Bounded-worker accounting, kept local to a single discovery run.
struct Scheduler {
    global_fetch: u8,
    active: u8,
}

impl Scheduler {
    fn new(budgets: ResourceBudgets) -> Self {
        Self {
            global_fetch: budgets.global_fetch,
            active: 0,
        }
    }

    fn acquire_fetch(&mut self) -> bool {
        if self.active < self.global_fetch {
            self.active += 1;
            true
        } else {
            false
        }
    }

    fn release_fetch(&mut self) {
        self.active = self.active.saturating_sub(1);
    }
}

pub mod email_handoff;
pub mod form_experience;
pub mod submit;
pub mod work;

pub use submit::{
    live_form_schema_digest, plan_fill, BrowserDriver, DriverError, FillPlan, LiveForm, SiteAck,
    SubmitOutcome,
};
pub use work::{CorrectionReport, FactOrigin, PacketReadiness, PreparedPacket};

/// Test-only fixture helpers (kept out of the product surface).
#[cfg(test)]
impl Workspace {
    /// Insert a tracked job directly, for suites that exercise the work layer
    /// rather than discovery.
    pub(crate) fn test_insert_job(&mut self, id: &str, title: &str, employer: &str) {
        self.test_insert_job_at(id, title, employer, "1758900000");
    }

    /// Insert a job with an explicit last-observed timestamp (freshness tests).
    pub(crate) fn test_insert_job_at(
        &mut self,
        id: &str,
        title: &str,
        employer: &str,
        last_seen: &str,
    ) {
        let job = StoredJob {
            id: JobIdentityId::new(id).expect("valid test id"),
            title: title.into(),
            employer: employer.into(),
            location: "Remote".into(),
            state: ApplicationState::Discovered,
            canonical_url: Some(format!("https://boards.greenhouse.io/{id}")),
            content_hash: Some(sha256_hex(id.as_bytes())),
            first_seen: Some(last_seen.to_string()),
            last_seen: Some(last_seen.to_string()),
            remote: true,
            source: "greenhouse".into(),
            requisition_id: Some(id.rsplit("::").next().unwrap_or(id).to_string()),
            posted_at: None,
        };
        self.store.upsert_job(&job).expect("insert test job");
    }
}

#[cfg(test)]
mod submit_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod work_tests;
