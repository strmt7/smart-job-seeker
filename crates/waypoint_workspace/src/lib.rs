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

use listing_identity::ImportIdentity;
use waypoint_connectors::{
    board_for_listing, discovery_plan, is_public_host_url, jobicy_location, parse_ashby,
    parse_greenhouse, parse_jobicy, parse_lever_board, RawPosting,
};
use waypoint_domain::{
    posting_identity::matching_jobicy_listing_id, sha256_hex, ApplicationState, DomainError,
    JobIdentityId, Sha256Digest,
};
use waypoint_inference::ResourceBudgets;
use waypoint_policy::PermissionRegistry;
use waypoint_search::coverage::{CoverageReport, SourceFetchState, SourceStatus};
use waypoint_search::{
    check_constraints_with_remote_location, dedup_decision, freshness, CampaignConstraints,
    ConstraintOutcome, DedupDecision, EvidenceMatcher, Freshness,
};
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
    pub fn route(mut self, url: &str, body: &str) -> Self {
        self.routes.insert(url.to_string(), body.to_string());
        self
    }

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
    pub fn new(source: &str, board: &str) -> Self {
        Self {
            source: source.to_string(),
            board: board.to_string(),
        }
    }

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
    /// Sources whose payload did not match the pinned adapter (T034 drift).
    pub drift: usize,
    /// Sources whose fetch was refused by the bounded-worker budget.
    pub budget_refused: usize,
}

impl DiscoveryOutcome {
    /// One-line truth for the UI, always naming a denominator.
    pub fn summary(&self) -> String {
        let mut summary = format!(
            "{} new, {} updated, {} unchanged from {} sources ({} fetched, {} parsed); {} degraded, {} drift, {} budget-refused, {} untrusted URLs dropped",
            self.inserted,
            self.updated,
            self.unchanged,
            self.coverage.sources.len(),
            self.fetched,
            self.parsed,
            self.coverage
                .sources
                .iter()
                .filter(|s| !matches!(s.state, SourceFetchState::Ok | SourceFetchState::Empty))
                .count(),
            self.drift,
            self.budget_refused,
            self.rejected_urls
        );
        if self.superseded > 0 {
            summary.push_str(&format!(". {} older observations skipped", self.superseded));
        }
        if self.unresolved_postings > 0 {
            let count = self.unresolved_postings;
            let postings = if count == 1 { "posting" } else { "postings" };
            summary.push_str(&format!(
                ". Skipped {count} Jobicy {postings} with unresolved identity"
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

/// Strict results and the excluded bucket, returned separately (D3).
#[derive(Debug, Clone, Default)]
pub struct RankedResults {
    /// Jobs with no failed hard constraint, best first. Unknown outcomes are
    /// explicitly recorded on each row and are not confirmed passes.
    pub strict: Vec<RankedJob>,
    /// Jobs failing at least one hard constraint, with the reasons, so the
    /// candidate can choose to relax a filter without rewriting it.
    pub excluded: Vec<ExcludedJob>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RankedJob {
    pub job: StoredJob,
    pub description_available: bool,
    /// Source-supported remote status; legacy false values are unknown.
    pub remote_status: Option<bool>,
    /// A requested location appears in the listing's remote eligibility.
    pub remote_location_matches: bool,
    /// Hard constraints that could not be verified from the posting.
    pub unknown_constraints: Vec<String>,
    /// Fraction of the candidate's skills evidenced in the posting text.
    pub score: f32,
    pub matched_skills: Vec<String>,
    pub freshness: Freshness,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExcludedJob {
    pub job: StoredJob,
    pub reasons: Vec<String>,
    pub description_available: bool,
    pub remote_status: Option<bool>,
    pub remote_location_matches: bool,
    pub unknown_constraints: Vec<String>,
    pub score: f32,
    pub matched_skills: Vec<String>,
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
    pub fn index_next(&self, after: &str) -> Result<Option<String>, WorkspaceError> {
        self.store.index_next_duplicate_job(after).map_err(|e| {
            if Store::duplicate_index_is_busy(&e) {
                WorkspaceError::DuplicateIndexBusy
            } else {
                WorkspaceError::Export(format!("Duplicate indexing: {e}"))
            }
        })
    }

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
    pub fn append(&self, previous: usize, content: &[u8]) -> Result<(), WorkspaceError> {
        Ok(self
            .store
            .append_web_search_page(&self.task_id, previous, content)?)
    }

    pub fn finish(&self, processed: usize, content: &[u8]) -> Result<(), WorkspaceError> {
        Ok(self
            .store
            .finish_web_search_run(&self.task_id, processed, content)?)
    }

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
        Ok(Self {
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
        })
    }

    pub fn read_snapshot<T, E: From<StoreError>>(
        &self,
        project: impl FnOnce(&Self) -> Result<T, E>,
    ) -> Result<T, E> {
        self.store.read_snapshot(|| project(self))
    }

    pub fn save_history_snapshot(
        &self,
        job: &JobIdentityId,
        snapshot: &waypoint_store::archive_history::HistorySnapshot,
    ) -> Result<(), StoreError> {
        self.store.save_history_snapshot(job, snapshot)
    }

    pub fn history_snapshot_page(
        &self,
        job: &JobIdentityId,
        revision: &Sha256Digest,
        start: usize,
        limit: usize,
    ) -> Result<Option<(usize, Vec<waypoint_store::archive_history::ArchivedAttempt>)>, StoreError>
    {
        self.store
            .history_snapshot_page(job, revision, start, limit)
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

    pub fn coverage(&self) -> &CoverageReport {
        &self.coverage
    }

    pub fn last_outcome(&self) -> Option<&DiscoveryOutcome> {
        self.last_outcome.as_ref()
    }

    pub fn jobs(&self) -> Result<Vec<StoredJob>, WorkspaceError> {
        Ok(self.store.all_jobs()?)
    }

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

    pub fn documents(
        &self,
    ) -> Result<Vec<waypoint_store::documents::DocumentInfo>, WorkspaceError> {
        Ok(self.store.documents()?)
    }

    pub fn document_roles(
        &self,
        query: &str,
        cursor: Option<&waypoint_store::document_roles::DocumentRoleCursor>,
        selected: Option<&JobIdentityId>,
    ) -> Result<waypoint_store::document_roles::DocumentRolePage, WorkspaceError> {
        Ok(self.store.document_roles(query, cursor, selected)?)
    }

    pub fn document_content(&self, id: &str) -> Result<Option<Vec<u8>>, WorkspaceError> {
        Ok(self.store.document_content(id)?)
    }

    pub fn document_info(
        &self,
        id: &str,
    ) -> Result<Option<waypoint_store::documents::DocumentInfo>, WorkspaceError> {
        Ok(self.store.document_info(id)?)
    }

    pub fn add_documents_atomic(
        &self,
        documents: &[(&str, &str, &[u8], i64)],
    ) -> Result<(), WorkspaceError> {
        Ok(self.store.add_documents_atomic(documents)?)
    }

    pub fn candidate_profile(&self) -> Result<Option<String>, WorkspaceError> {
        Ok(self.store.candidate_profile()?)
    }

    pub fn model_preferences(&self) -> Result<(u64, Option<Vec<u8>>), WorkspaceError> {
        Ok(self.store.model_preferences()?)
    }

    pub fn save_model_preferences(
        &self,
        expected: u64,
        content: Option<&[u8]>,
    ) -> Result<Option<u64>, WorkspaceError> {
        Ok(self.store.save_model_preferences(expected, content)?)
    }

    pub fn native_model_preferences(&self) -> Result<(u64, Option<Vec<u8>>), WorkspaceError> {
        Ok(self.store.native_model_preferences()?)
    }

    pub fn native_model_check(&self) -> Result<Option<Vec<u8>>, WorkspaceError> {
        Ok(self.store.native_model_check()?)
    }

    pub fn save_native_model_check(&self, content: &[u8]) -> Result<(), WorkspaceError> {
        Ok(self.store.save_native_model_check(content)?)
    }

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

    pub fn save_native_model_preferences(
        &self,
        expected: u64,
        content: Option<&[u8]>,
    ) -> Result<Option<u64>, WorkspaceError> {
        Ok(self
            .store
            .save_native_model_preferences(expected, content)?)
    }

    pub fn save_candidate_profile(&self, content: &str) -> Result<(), WorkspaceError> {
        self.store.save_candidate_profile(content)?;
        Ok(())
    }

    pub fn save_candidate_profile_if_current(
        &self,
        expected_digest: &str,
        content: &str,
    ) -> Result<bool, WorkspaceError> {
        Ok(self
            .store
            .save_candidate_profile_if_current(expected_digest, content)?)
    }

    pub fn save_latest_web_search(&self, id: &str, content: &[u8]) -> Result<(), WorkspaceError> {
        Ok(self.store.save_latest_web_search(id, content)?)
    }

    pub fn begin_board_discovery_checkpoint(
        &mut self,
        content: &str,
        jobicy_at: Option<i64>,
    ) -> Result<bool, WorkspaceError> {
        Ok(self
            .store
            .begin_board_discovery_checkpoint(content, jobicy_at)?)
    }

    pub fn save_board_discovery_checkpoint(&self, content: &str) -> Result<(), WorkspaceError> {
        Ok(self.store.save_board_discovery_checkpoint(content)?)
    }

    pub fn latest_board_discovery_checkpoint(&self) -> Result<Option<String>, WorkspaceError> {
        Ok(self.store.latest_board_discovery_checkpoint()?)
    }

    pub fn latest_web_search(&self) -> Result<Option<(String, Vec<u8>)>, WorkspaceError> {
        Ok(self.store.latest_web_search()?)
    }

    pub fn latest_web_search_run(
        &self,
    ) -> Result<Option<waypoint_store::search_history::SavedWebSearchRun>, WorkspaceError> {
        Ok(self.store.latest_web_search_run()?)
    }

    pub fn save_selected_web_candidates(
        &self,
        expected: u64,
        content: &[u8],
    ) -> Result<u64, WorkspaceError> {
        Ok(self.store.save_selected_web_candidates(expected, content)?)
    }

    pub fn selected_web_candidates(&self) -> Result<Option<(u64, Vec<u8>)>, WorkspaceError> {
        Ok(self.store.selected_web_candidates()?)
    }

    pub fn save_fit_assessment(
        &self,
        id: &JobIdentityId,
        content: &[u8],
    ) -> Result<(), WorkspaceError> {
        Ok(self.store.save_fit_assessment(id.as_str(), content)?)
    }

    pub fn fit_assessment(&self, id: &JobIdentityId) -> Result<Option<Vec<u8>>, WorkspaceError> {
        Ok(self.store.fit_assessment(id.as_str())?)
    }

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
    pub fn generated_draft(
        &self,
        id: &str,
        job: &JobIdentityId,
    ) -> Result<Option<Vec<u8>>, WorkspaceError> {
        Ok(self.store.generated_draft(id, job.as_str())?)
    }
    pub fn generated_drafts(
        &self,
        job: &JobIdentityId,
    ) -> Result<Vec<(String, String, i64)>, WorkspaceError> {
        Ok(self.store.generated_drafts(job.as_str())?)
    }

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

    pub fn manual_reviews(
        &self,
    ) -> Result<Vec<waypoint_store::review::ManualReview>, WorkspaceError> {
        Ok(self.store.manual_reviews()?)
    }

    pub fn manual_review_reasons(
        &self,
        id: &JobIdentityId,
    ) -> Result<Vec<waypoint_store::review::ReviewReason>, WorkspaceError> {
        Ok(self.store.manual_review_reasons(id.as_str())?)
    }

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

    pub fn clear_manual_review_if_current(
        &self,
        id: &JobIdentityId,
        revision: i64,
    ) -> Result<bool, WorkspaceError> {
        Ok(self
            .store
            .clear_manual_review_if_current(id.as_str(), revision)?)
    }

    pub fn clear_manual_review(&self, id: &JobIdentityId) -> Result<(), WorkspaceError> {
        self.store.clear_manual_review(id.as_str())?;
        Ok(())
    }

    pub fn job(&self, id: &JobIdentityId) -> Result<Option<StoredJob>, WorkspaceError> {
        Ok(self.store.get_job(id)?)
    }

    pub fn job_visibility_overrides(
        &self,
    ) -> Result<HashMap<String, JobVisibility>, WorkspaceError> {
        Ok(self.store.job_visibility_overrides()?)
    }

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

    pub fn job_application_routes(
        &self,
    ) -> Result<std::collections::HashMap<String, String>, WorkspaceError> {
        Ok(self.store.job_application_routes()?)
    }

    pub fn job_application_route(
        &self,
        id: &JobIdentityId,
    ) -> Result<Option<String>, WorkspaceError> {
        Ok(self.store.job_application_route(id)?)
    }

    pub fn published_salary(
        &self,
        id: &JobIdentityId,
    ) -> Result<Option<waypoint_store::published_salary::SalaryObservation>, WorkspaceError> {
        Ok(self.store.published_salary(id)?)
    }

    pub fn published_compensation(
        &self,
        id: &JobIdentityId,
    ) -> Result<Option<waypoint_store::published_salary::TierObservation>, WorkspaceError> {
        Ok(self.store.published_compensation(id)?)
    }

    pub fn job_description(&self, id: &JobIdentityId) -> Result<Option<String>, WorkspaceError> {
        Ok(self.store.job_description(id)?)
    }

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

    pub fn job_capture(
        &self,
        id: &JobIdentityId,
    ) -> Result<Option<waypoint_store::job_capture::JobCapture>, WorkspaceError> {
        Ok(self.store.job_capture(id.as_str())?)
    }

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

    pub fn job_capture_followup(
        &self,
        id: &JobIdentityId,
    ) -> Result<Option<waypoint_store::job_capture::JobCapture>, WorkspaceError> {
        Ok(self.store.job_capture_followup(id.as_str())?)
    }

    pub fn job_capture_metadata(
        &self,
        id: &JobIdentityId,
    ) -> Result<Option<Vec<u8>>, WorkspaceError> {
        Ok(self.store.job_capture_metadata(id.as_str())?)
    }

    pub fn job_capture_followup_metadata(
        &self,
        id: &JobIdentityId,
    ) -> Result<Option<Vec<u8>>, WorkspaceError> {
        Ok(self.store.job_capture_followup_metadata(id.as_str())?)
    }

    pub fn save_job_source_only(
        &self,
        id: &JobIdentityId,
        metadata: &[u8],
    ) -> Result<bool, WorkspaceError> {
        Ok(self.store.save_job_source_only(id.as_str(), metadata)?)
    }

    pub fn job_source_only(&self, id: &JobIdentityId) -> Result<Option<Vec<u8>>, WorkspaceError> {
        Ok(self.store.job_source_only(id.as_str())?)
    }

    pub fn save_gmail_credentials(&self, value: &[u8]) -> Result<(), WorkspaceError> {
        Ok(self.store.save_gmail_credentials(value)?)
    }

    pub fn can_store_gmail_credentials(&self) -> bool {
        self.store.can_store_gmail_credentials()
    }

    pub fn gmail_credentials(&self) -> Result<Option<Vec<u8>>, WorkspaceError> {
        Ok(self.store.gmail_credentials()?)
    }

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

    pub fn job_count(&self) -> Result<u64, WorkspaceError> {
        Ok(self.store.job_count()?)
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

    pub fn possible_duplicates(
        &self,
    ) -> Result<Vec<waypoint_store::duplicates::PossibleDuplicate>, WorkspaceError> {
        Ok(self.store.possible_duplicates()?)
    }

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

    pub fn index_next_duplicate_job(&self, after: &str) -> Result<Option<String>, WorkspaceError> {
        Ok(self.store.index_next_duplicate_job(after)?)
    }

    pub fn index_next_duplicate_step(
        &self,
        after: &str,
    ) -> Result<waypoint_store::duplicates::DuplicateIndexStep, WorkspaceError> {
        Ok(self.store.index_next_duplicate_step(after)?)
    }

    pub fn duplicate_index_pending(&self) -> Result<bool, WorkspaceError> {
        Ok(self.store.duplicate_index_pending()?)
    }

    pub fn duplicate_coverage_counts(&self) -> Result<(u64, u64, u64, u64), WorkspaceError> {
        Ok(self.store.duplicate_coverage_counts()?)
    }

    pub fn duplicate_neighbors(
        &self,
        id: &JobIdentityId,
    ) -> Result<(Vec<StoredJob>, bool), WorkspaceError> {
        Ok(self.store.duplicate_neighbors(id.as_str())?)
    }

    pub fn duplicate_neighbors_page(
        &self,
        id: &JobIdentityId,
        after: &str,
    ) -> Result<(Vec<StoredJob>, Option<String>), WorkspaceError> {
        Ok(self.store.duplicate_neighbors_page(id.as_str(), after)?)
    }

    pub fn duplicate_all_jobs_page(
        &self,
        id: &JobIdentityId,
        after: &str,
    ) -> Result<(Vec<StoredJob>, Option<String>), WorkspaceError> {
        Ok(self.store.duplicate_all_jobs_page(id.as_str(), after)?)
    }

    pub fn add_ai_duplicates(
        &self,
        first: &JobIdentityId,
        matches: &[(String, String)],
    ) -> Result<usize, WorkspaceError> {
        Ok(self.store.add_ai_duplicates(first.as_str(), matches)?)
    }

    pub fn select_duplicate_pair(
        &self,
        first: &JobIdentityId,
        second: &JobIdentityId,
    ) -> Result<Option<waypoint_store::duplicates::PossibleDuplicate>, WorkspaceError> {
        Ok(self
            .store
            .select_duplicate_pair(first.as_str(), second.as_str())?)
    }

    pub fn has_duplicate_hold(&self, id: &JobIdentityId) -> Result<bool, WorkspaceError> {
        Ok(self.store.has_duplicate_hold(id.as_str())?)
    }

    pub fn pending_duplicate_pair(
        &self,
        a: &JobIdentityId,
        b: &JobIdentityId,
    ) -> Result<bool, WorkspaceError> {
        Ok(self.store.pending_duplicate_pair(a.as_str(), b.as_str())?)
    }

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
                    Self::persist_board(store, postings, now_unix, &mut status, &mut outcome)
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
                Self::persist_board(store, postings, observed_at, &mut status, &mut outcome)?;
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
    ) -> Result<(), WorkspaceError> {
        for posting in postings {
            status.record_posting(Self::persist_posting(
                store,
                &posting,
                observed_at,
                outcome,
            )?);
        }
        Ok(())
    }

    /// Persist one parsed posting. Returns whether it is now visible as a job.
    fn persist_posting(
        store: &mut Store,
        posting: &RawPosting,
        now_unix: i64,
        outcome: &mut DiscoveryOutcome,
    ) -> Result<bool, WorkspaceError> {
        // Never trust a URL that arrived inside a third-party payload.
        if !is_public_host_url(&posting.source_url) {
            outcome.rejected_urls += 1;
            return Ok(false);
        }
        let (id, existing) = match listing_identity::resolve(store, posting)? {
            ImportIdentity::Existing(job) => (job.id.clone(), Some(*job)),
            ImportIdentity::New(id) => (id, None),
            ImportIdentity::UnresolvedJobicy => {
                outcome.unresolved_postings += 1;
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
                store.find_possible_duplicates(&job)?;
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
                let previous_url = existing.canonical_url.as_deref();
                let url_changed = previous_url != Some(posting.source_url.as_str());
                let moved = url_changed
                    && !previous_url.is_some_and(|url| posting.is_greenhouse_tracking_variant(url));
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
                                || existing.requisition_id != posting.requisition_id);
                        if metadata_changed {
                            corrected.posted_at = posting.posted_at.clone();
                            corrected.requisition_id = posting.requisition_id.clone();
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
                            store.find_possible_duplicates(&corrected)?;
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
                        merged.requisition_id = posting.requisition_id.clone();
                        merged.posted_at = posting.posted_at.clone();
                        if retain_description {
                            store.upsert_job(&merged)?;
                            outcome.kept_saved_descriptions += 1;
                        } else {
                            store.upsert_observed_job(&merged, posting.description.as_deref())?;
                        }
                        store.find_possible_duplicates(&merged)?;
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

    /// Strict-first ranking with a separate excluded bucket (D3).
    pub fn ranked(
        &self,
        constraints: &CampaignConstraints,
        profile_skills: &[String],
        now_unix: i64,
    ) -> Result<RankedResults, WorkspaceError> {
        let mut results = RankedResults::default();
        let matcher = EvidenceMatcher::new(profile_skills);
        self.store
            .visit_rank_candidates(|job, description, remote_evidence| {
                let remote_status = remote_evidence.or_else(|| job.remote.then_some(true));
                let remote_location_matches = !constraints.locations.is_empty()
                    && remote_evidence == Some(true)
                    && job.source == "jobicy"
                    && job
                        .canonical_url
                        .as_deref()
                        .zip(job.requisition_id.as_deref())
                        .is_some_and(|(address, id)| {
                            matching_jobicy_listing_id(address, id).is_some()
                        })
                    && jobicy_location::matches(&job.location, &constraints.locations);
                let outcomes = check_constraints_with_remote_location(
                    constraints,
                    &[],  // adapters do not claim languages the payload never states
                    None, // public ranges do not establish comparable gross/net basis and category
                    None, // nor sponsorship promises
                    remote_status,
                    &job.location,
                    remote_location_matches,
                );
                let reasons: Vec<String> = outcomes
                    .iter()
                    .filter_map(|(name, o)| match o {
                        ConstraintOutcome::Fail(m) => Some(format!("{name}: {m}")),
                        _ => None,
                    })
                    .collect();
                let unknown_constraints: Vec<String> = outcomes
                    .iter()
                    .filter_map(|(name, outcome)| match outcome {
                        ConstraintOutcome::Unknown(message) => Some(format!("{name}: {message}")),
                        _ => None,
                    })
                    .collect();
                let description = description.unwrap_or_default();
                // Employer and location metadata are not evidence of the
                // qualifications the role asks for. They remain available to
                // constraints and model-assisted assessment separately.
                let (score, matched_skills) = matcher.score_listing(&job.title, description);
                let description_available = !description.trim().is_empty();
                if reasons.is_empty() {
                    let observed_at = job
                        .last_seen
                        .as_deref()
                        .and_then(|s| s.parse::<i64>().ok())
                        .unwrap_or(0);
                    results.strict.push(RankedJob {
                        job,
                        description_available,
                        remote_status,
                        remote_location_matches,
                        unknown_constraints,
                        score,
                        matched_skills,
                        freshness: freshness(observed_at, now_unix, STALE_AFTER_SECONDS),
                    });
                } else {
                    results.excluded.push(ExcludedJob {
                        job,
                        reasons,
                        description_available,
                        remote_status,
                        remote_location_matches,
                        unknown_constraints,
                        score,
                        matched_skills,
                    });
                }
            })?;
        results.strict.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.job.employer.cmp(&b.job.employer))
                .then_with(|| a.job.title.cmp(&b.job.title))
                .then_with(|| a.job.id.as_str().cmp(b.job.id.as_str()))
        });
        results.excluded.sort_by(|a, b| {
            b.job
                .last_seen
                .as_deref()
                .unwrap_or_default()
                .cmp(a.job.last_seen.as_deref().unwrap_or_default())
                .then_with(|| a.job.id.as_str().cmp(b.job.id.as_str()))
        });
        Ok(results)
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
