//! Dashboard, listing and document reads from the active workspace.

use crate::http_server::{Request, RESPONSE};
use crate::request_error::RequestError;
use flate2::{write::GzEncoder, Compression};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io::{self, BufWriter, Write};
use waypoint_domain::{ApplicationState, JobIdentityId};
use waypoint_search::{freshness, Freshness};
use waypoint_store::document_roles::{DocumentRoleArchive, DocumentRoleCursor};
use waypoint_store::documents::DocumentInfo;
use waypoint_store::work::StoredClaim;
use waypoint_store::{
    job_visibility::JobVisibility, jobicy_observations::JobicyObservation, StoredJob,
};
use waypoint_workspace::{DiscoveryTarget, ListingActivity, RankOrder, RankedEntry, Workspace};

mod ranked_pages;

pub(crate) enum Route {
    State { gzip: bool },
    SharedState,
    Profile,
    Qualifications,
    DocumentLibrary,
    DocumentRoles,
    JobTracker,
    SelectedJob,
    RankedPage,
    ReviewQueue,
    ReviewList,
    ShortlistSelection,
    ListingDescription,
    DuplicateDescriptions,
    Document,
    Duplicates,
    RelatedGreenhousePostings,
    EmailDraft,
    EmailComposer,
}

impl Route {
    /// Selects the workspace read route matching the supplied request; returns None for requests
    /// outside this owner.
    pub(crate) fn select(request: &Request) -> Option<Self> {
        match (request.method.as_str(), request.path.as_str()) {
            ("GET", "/api/state") => Some(Self::State { gzip: false }),
            ("GET", "/api/state?encoding=gzip") => Some(Self::State { gzip: true }),
            ("GET", "/api/state?encoding=gzip&evidence=shared") => Some(Self::SharedState),
            ("GET", "/api/profile") => Some(Self::Profile),
            ("GET", "/api/facts") => Some(Self::Qualifications),
            ("GET", "/api/documents/library") => Some(Self::DocumentLibrary),
            ("POST", "/api/documents/roles") => Some(Self::DocumentRoles),
            ("GET", "/api/jobs/tracker-export") => Some(Self::JobTracker),
            ("POST", "/api/jobs/selected") => Some(Self::SelectedJob),
            ("POST", "/api/jobs/ranked-page") => Some(Self::RankedPage),
            ("POST", "/api/jobs/review-queue") => Some(Self::ReviewQueue),
            ("POST", "/api/jobs/review-list") => Some(Self::ReviewList),
            ("POST", "/api/jobs/shortlist-context") => Some(Self::ShortlistSelection),
            ("POST", "/api/listing-description") => Some(Self::ListingDescription),
            ("POST", "/api/documents/download") => Some(Self::Document),
            ("POST", "/api/duplicates/descriptions") => Some(Self::DuplicateDescriptions),
            ("POST", "/api/duplicates/review-page") => Some(Self::Duplicates),
            ("POST", "/api/duplicates/related") => Some(Self::RelatedGreenhousePostings),
            ("POST", "/api/email-draft/context") => Some(Self::EmailComposer),
            ("POST", "/api/attempts/email-draft") => Some(Self::EmailDraft),
            _ => None,
        }
    }

    /// Binds the selected route to its workspace and request inputs, returning the typed read
    /// operation.
    ///
    /// # Errors
    /// Reports invalid request or unavailable requested workspace evidence.
    pub(crate) fn bind(self, ws: &Workspace, request: &Request) -> Result<Read, RequestError> {
        Ok(match self {
            Self::State { gzip } => Read::State {
                sealing: ws.sealing_status(),
                gzip,
            },
            Self::SharedState => Read::SharedState {
                sealing: ws.sealing_status(),
            },
            Self::Profile => Read::Profile,
            Self::Qualifications => Read::Qualifications,
            Self::DocumentLibrary => Read::DocumentLibrary,
            Self::JobTracker => Read::JobTracker,
            Self::DocumentRoles => {
                if request.body.len() > 8192 {
                    return Err("Saved role search request is too large".into());
                }
                let search: DocumentRoleSearch = serde_json::from_slice(&request.body)
                    .map_err(|_| "Invalid saved role search")?;
                if search.query.chars().count() > 512 {
                    return Err("Saved role search exceeds 512 characters".into());
                }
                Read::DocumentRoles(search)
            }
            Self::SelectedJob => {
                let body: Value =
                    serde_json::from_slice(&request.body).map_err(|_| "invalid JSON")?;
                let job = JobIdentityId::new(body["id"].as_str().ok_or("Missing saved job")?)
                    .map_err(|error| error.to_string())?;
                Read::SelectedJob { job }
            }
            Self::RankedPage => Read::RankedPage(ranked_pages::Search::bind(&request.body)?),
            Self::ReviewList => Read::ReviewList,
            Self::ReviewQueue => Read::ReviewQueue {
                jobs: saved_job_ids(request, 20)?,
            },
            Self::ShortlistSelection => Read::ShortlistSelection {
                jobs: saved_job_ids(request, 50)?,
            },
            Self::ListingDescription => {
                let body: Value =
                    serde_json::from_slice(&request.body).map_err(|_| "invalid JSON")?;
                let job = JobIdentityId::new(body["id"].as_str().ok_or("Missing job ID")?)
                    .map_err(|error| error.to_string())?;
                let content_hash = listing_hash(&body, "content_hash")?;
                Read::ListingDescription { job, content_hash }
            }
            Self::DuplicateDescriptions => {
                let body: Value =
                    serde_json::from_slice(&request.body).map_err(|_| "invalid JSON")?;
                let id = |key: &str| {
                    JobIdentityId::new(body[key].as_str().ok_or("Missing job ID")?)
                        .map_err(|error| error.to_string())
                };
                let job = id("id")?;
                let other = id("other")?;
                let revision = body["revision"]
                    .as_i64()
                    .filter(|n| *n > 0)
                    .ok_or("Refresh the comparison before reading descriptions")?;
                if job == other {
                    return Err("Choose two different listings".into());
                }
                Read::DuplicateDescriptions {
                    job,
                    other,
                    revision,
                    content_hash: listing_hash(&body, "content_hash")?,
                    other_hash: listing_hash(&body, "other_hash")?,
                }
            }
            Self::Document => {
                let body: Value =
                    serde_json::from_slice(&request.body).map_err(|_| "invalid JSON")?;
                let id = body["id"].as_str().ok_or("missing document id")?;
                Read::Document { id: id.into() }
            }
            Self::Duplicates | Self::RelatedGreenhousePostings => {
                let body: Value =
                    serde_json::from_slice(&request.body).map_err(|_| "invalid JSON")?;
                let job = JobIdentityId::new(body["id"].as_str().ok_or("Missing job ID")?)
                    .map_err(|error| error.to_string())?;
                let after = match body.get("after") {
                    None | Some(Value::Null) => String::new(),
                    Some(Value::String(id)) if !id.trim().is_empty() && id != job.as_str() => {
                        id.clone()
                    }
                    _ => return Err("Invalid duplicate review cursor".into()),
                };
                Read::Duplicates {
                    job,
                    after,
                    related: matches!(self, Self::RelatedGreenhousePostings),
                }
            }
            Self::EmailComposer => {
                let body: Value =
                    serde_json::from_slice(&request.body).map_err(|_| "invalid JSON")?;
                let job = JobIdentityId::new(body["id"].as_str().ok_or("Missing job ID")?)
                    .map_err(|error| error.to_string())?;
                Read::EmailComposer { job }
            }
            Self::EmailDraft => {
                let body: Value =
                    serde_json::from_slice(&request.body).map_err(|_| "invalid JSON")?;
                let job = JobIdentityId::new(body["id"].as_str().ok_or("Missing job ID")?)
                    .map_err(|error| error.to_string())?;
                let attempt = body["attempt_id"].as_str().ok_or("Missing attempt ID")?;
                if attempt.len() != 32 || !attempt.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                    return Err("Invalid email draft attempt".into());
                }
                Read::EmailDraft {
                    job,
                    attempt: attempt.to_owned(),
                }
            }
        })
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) enum Read {
    State {
        sealing: String,
        gzip: bool,
    },
    SharedState {
        sealing: String,
    },
    Profile,
    Qualifications,
    DocumentLibrary,
    DocumentRoles(DocumentRoleSearch),
    JobTracker,
    SelectedJob {
        job: JobIdentityId,
    },
    RankedPage(ranked_pages::Search),
    ReviewList,
    ReviewQueue {
        jobs: Vec<JobIdentityId>,
    },
    ShortlistSelection {
        jobs: Vec<JobIdentityId>,
    },
    ListingDescription {
        job: JobIdentityId,
        content_hash: Option<String>,
    },
    Document {
        id: String,
    },
    DuplicateDescriptions {
        job: JobIdentityId,
        other: JobIdentityId,
        revision: i64,
        content_hash: Option<String>,
        other_hash: Option<String>,
    },
    Duplicates {
        job: JobIdentityId,
        after: String,
        related: bool,
    },
    EmailComposer {
        job: JobIdentityId,
    },
    EmailDraft {
        job: JobIdentityId,
        attempt: String,
    },
}

#[derive(Serialize, Deserialize)]
pub(crate) struct DocumentRoleSearch {
    query: String,
    cursor: Option<DocumentRoleCursor>,
    selected: Option<JobIdentityId>,
    #[serde(default)]
    archive: DocumentRoleArchive,
}

#[derive(Deserialize)]
struct SavedJobSearch {
    ids: Vec<String>,
}

fn saved_job_ids(request: &Request, limit: usize) -> Result<Vec<JobIdentityId>, RequestError> {
    if request.body.len() > limit * 1200 + 1_000 {
        return Err("Saved job request is too large".into());
    }
    let search: SavedJobSearch =
        serde_json::from_slice(&request.body).map_err(|_| "Invalid saved job selection")?;
    let distinct: HashSet<_> = search.ids.iter().collect();
    if search.ids.len() > limit || distinct.len() != search.ids.len() {
        return Err(format!("Select up to {limit} distinct saved jobs").into());
    }
    search
        .ids
        .into_iter()
        .map(|id| {
            if id.encode_utf16().count() > 200 {
                return Err(RequestError::from("Invalid selected job ID"));
            }
            JobIdentityId::new(id).map_err(|error| error.to_string().into())
        })
        .collect()
}

fn listing_hash(body: &Value, key: &str) -> Result<Option<String>, RequestError> {
    match body.get(key) {
        Some(Value::String(hash)) => Ok(Some(hash.clone())),
        Some(Value::Null) => Ok(None),
        _ => Err("Missing listing content revision".into()),
    }
}

// Call within the same read snapshot as any pair or selection checks.
fn saved_description(
    ws: &Workspace,
    job: &JobIdentityId,
    hash: Option<&str>,
    include_checks: bool,
) -> Result<Value, RequestError> {
    let saved = ws.job(job)?.ok_or("This listing is no longer saved")?;
    if saved.content_hash.as_deref() != hash {
        return Err("The listing changed. Refresh saved jobs before reading it.".into());
    }
    let description = ws.job_description(job)?;
    let text = description.as_deref().unwrap_or_default();
    let end = text.floor_char_boundary(text.len().min(crate::manual_job::DESCRIPTION_BYTES));
    let mut value = json!({"job_id":job,"description":&text[..end],"truncated":end<text.len()});
    if include_checks {
        value["link_checks"] = json!(crate::saved_listing_binding::check_history(
            ws,
            &saved,
            description.as_deref()
        )?);
    }
    Ok(value)
}

impl Read {
    /// Executes the bound workspace read and writes the route-specific response to the supplied
    /// stream.
    ///
    /// # Errors
    /// Reports workspace read, encoding or response failure where propagated.
    pub(crate) fn reply(self, ws: &Workspace, stream: &mut impl Write) -> Result<(), RequestError> {
        match self {
            Self::State { sealing, gzip } => {
                let snapshot = ws.read_snapshot(|ws| project(ws, sealing, |list| list))?;
                write_snapshot(stream, &snapshot, gzip)?;
            }
            Self::SharedState { sealing } => {
                let snapshot = ws.read_snapshot(|ws| shared_snapshot(ws, sealing))?;
                write_snapshot(stream, &snapshot, true)?;
            }
            Self::JobTracker => write_job_tracker(ws, stream)?,
            Self::Profile => {
                let profile = read_profile(ws)?;
                let body = serde_json::to_string(&profile).map_err(|error| error.to_string())?;
                crate::reply(stream, "200 OK", "application/json; charset=utf-8", &body);
            }
            Self::Qualifications => {
                let facts = qualification_entries(ws.facts()?);
                write_snapshot(stream, &facts, true)?;
            }
            Self::DocumentLibrary => {
                let library = ws.read_snapshot(|ws| {
                    let profile = read_profile(ws)?.profile;
                    Ok::<_, RequestError>(ScopedDocumentLibrary {
                        library: read_library_metadata(ws)?,
                        templates: json!({
                            "cv_template_id": profile["cv_template_id"],
                            "cover_template_id": profile["cover_template_id"],
                        }),
                    })
                })?;
                write_snapshot(stream, &library, true)?;
            }
            Self::DocumentRoles(search) => {
                let page = ws.filtered_document_roles(
                    &search.query,
                    search.cursor.as_ref(),
                    search.selected.as_ref(),
                    search.archive,
                )?;
                write_snapshot(stream, &page, false)?;
            }
            Self::SelectedJob { job } => {
                let context = ws.read_snapshot(|ws| selected_job(ws, &job))?;
                write_snapshot(stream, &context, false)?;
            }
            Self::RankedPage(search) => write_snapshot(stream, &search.read(ws)?, true)?,
            Self::ReviewList => write_snapshot(stream, &crate::review_list::read(ws)?, false)?,
            Self::ReviewQueue { jobs } => {
                let entries =
                    ws.read_snapshot(|ws| selected_job_entries(ws, jobs, review_queue_status))?;
                write_snapshot(stream, &json!({"jobs":entries}), false)?;
            }
            Self::ShortlistSelection { jobs } => {
                let entries = ws.read_snapshot(|ws| {
                    selected_job_entries(ws, jobs, shortlist_selection_status)
                })?;
                write_snapshot(stream, &json!({"jobs":entries}), false)?;
            }
            Self::ListingDescription { job, content_hash } => {
                let value = ws.read_snapshot(|workspace| {
                    saved_description(workspace, &job, content_hash.as_deref(), true)
                })?;
                crate::json_reply(stream, "200 OK", value);
            }
            Self::DuplicateDescriptions {
                job,
                other,
                revision,
                content_hash,
                other_hash,
            } => {
                let value = ws.read_snapshot(|workspace| {
                    let pending = workspace.pending_duplicate_review(&job, &other)?;
                    if pending.map(|pair| pair.revision) != Some(revision) {
                        return Err(RequestError::from(
                            "This comparison changed. Refresh the list and try again.",
                        ));
                    }
                    let first = saved_description(workspace, &job, content_hash.as_deref(), false)?;
                    let second =
                        saved_description(workspace, &other, other_hash.as_deref(), false)?;
                    Ok(json!({"revision":revision, "first":first, "second":second}))
                })?;
                crate::json_reply(stream, "200 OK", value);
            }
            Self::Document { id } => {
                let bytes = ws.document_content(&id)?.ok_or("document not found")?;
                crate::document_reply(stream, &bytes);
            }
            Self::Duplicates {
                job,
                after,
                related,
            } => {
                let page = ws.read_snapshot(|workspace| {
                    let Some(current) = workspace.job(&job)? else {
                        return Err(RequestError::from("This listing is no longer saved"));
                    };
                    if related {
                        let page = workspace.greenhouse_related_postings(&job, &after)?;
                        let jobs: Vec<_> = page.jobs.into_iter().map(crate::duplicate_review::Counterpart::from).collect();
                        return Ok(json!({"job_id": job, "jobs": jobs, "next_cursor": page.next_cursor}));
                    }
                    let page = workspace.duplicate_review_page(&job, &after)?;
                    let pairs = page.pairs.into_iter().map(|pair| {
                        crate::duplicate_review::PresentedPair::from_saved(workspace, &current, pair)
                    }).collect::<Result<Vec<_>, _>>()?;
                    Ok(json!({"pairs": pairs, "total": page.total, "next_cursor": page.next_cursor}))
                })?;
                crate::json_reply(stream, "200 OK", page);
            }
            Self::EmailComposer { job } => {
                crate::json_reply(
                    stream,
                    "200 OK",
                    crate::email_answer::composer_context(ws, &job)?,
                );
            }
            Self::EmailDraft { job, attempt } => {
                if ws.job(&job)?.is_none() {
                    return Err("Job not found".into());
                }
                let root = crate::attempt_record::archive_root(ws)?;
                let bytes = crate::attempt_record::email_draft_at(root, &job, &attempt)?;
                crate::document_reply(stream, &bytes);
            }
        }
        Ok(())
    }
}

// The encoded body must leave space for the HTTP frame within the transport
// allowance. Bound decoded JSON separately to limit browser parsing memory.
const MAX_COMPRESSED_STATE: usize = RESPONSE - 1024;
const MAX_DECODED_STATE: usize = 2 * RESPONSE;

fn write_snapshot(
    stream: &mut impl Write,
    snapshot: &impl Serialize,
    gzip: bool,
) -> Result<(), RequestError> {
    let body = if gzip {
        compress_snapshot(snapshot)?
    } else {
        let mut output = ByteBudget::new(Vec::new(), RESPONSE);
        serde_json::to_writer(&mut output, snapshot)
            .map_err(|error| snapshot_error(error.io_error_kind(), error))?;
        output.inner
    };
    crate::reply_bytes(
        stream,
        "200 OK",
        "application/json; charset=utf-8",
        gzip,
        &body,
    );
    Ok(())
}

fn compress_snapshot(snapshot: &impl Serialize) -> Result<Vec<u8>, RequestError> {
    compress_workspace_read(|output| {
        serde_json::to_writer(output, snapshot)
            .map_err(|error| snapshot_error(error.io_error_kind(), error))
    })
}

fn compress_workspace_read(
    write: impl FnOnce(&mut dyn Write) -> Result<(), RequestError>,
) -> Result<Vec<u8>, RequestError> {
    let buffer = ByteBudget::new(Vec::new(), MAX_COMPRESSED_STATE);
    let encoder = GzEncoder::new(buffer, Compression::fast());
    let mut output = ByteBudget::new(
        BufWriter::with_capacity(32 * 1024, encoder),
        MAX_DECODED_STATE,
    );
    write(&mut output)?;
    let encoder = output
        .inner
        .into_inner()
        .map_err(|error| snapshot_error(Some(error.error().kind()), error))?;
    let compressed = encoder
        .finish()
        .map_err(|error| snapshot_error(Some(error.kind()), error))?;
    Ok(compressed.inner)
}

fn write_job_tracker(ws: &Workspace, stream: &mut impl Write) -> Result<(), RequestError> {
    let body = compress_workspace_read(|mut output| {
        let io_error = |error: io::Error| snapshot_error(Some(error.kind()), error);
        output
            .write_all(br#"{"schema_version":1,"jobs":["#)
            .map_err(io_error)?;
        let mut first = true;
        ws.read_snapshot(|ws| {
            ws.visit_tracker_jobs(|job| {
                if !first {
                    output.write_all(b",").map_err(io_error)?;
                }
                first = false;
                serde_json::to_writer(&mut output, &job)
                    .map_err(|error| snapshot_error(error.io_error_kind(), error))
            })
        })?;
        output.write_all(b"]}").map_err(io_error)
    })?;
    crate::reply_bytes(
        stream,
        "200 OK",
        "application/json; charset=utf-8",
        true,
        &body,
    );
    Ok(())
}

fn snapshot_error(kind: Option<io::ErrorKind>, error: impl ToString) -> RequestError {
    if kind == Some(io::ErrorKind::FileTooLarge) {
        RequestError::WorkspaceSnapshotLimit
    } else {
        error.to_string().into()
    }
}

struct ByteBudget<W> {
    inner: W,
    left: usize,
}

impl<W> ByteBudget<W> {
    fn new(inner: W, limit: usize) -> Self {
        Self { inner, left: limit }
    }
}

impl<W: Write> Write for ByteBudget<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() > self.left {
            return Err(io::Error::new(
                io::ErrorKind::FileTooLarge,
                "The workspace snapshot exceeds its size limit",
            ));
        }
        let written = self.inner.write(bytes)?;
        self.left -= written;
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

#[derive(Serialize)]
struct SavedProfile {
    profile: Value,
    profile_revision: String,
}

fn read_profile(ws: &Workspace) -> Result<SavedProfile, RequestError> {
    let stored_profile = ws.candidate_profile()?;
    let profile_revision =
        waypoint_domain::sha256_hex(stored_profile.as_deref().unwrap_or("").as_bytes());
    let profile = match stored_profile {
        Some(content) => serde_json::from_str(&content).map_err(|_| "stored profile is invalid")?,
        None => json!({}),
    };
    Ok(SavedProfile {
        profile,
        profile_revision,
    })
}

#[derive(Serialize)]
struct LibraryMetadata {
    documents: Vec<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unreadable_documents: Option<usize>,
}

#[derive(Serialize)]
struct ScopedDocumentLibrary {
    #[serde(flatten)]
    library: LibraryMetadata,
    templates: Value,
}

/// Projects displayable metadata with an unreadable count for either library read.
fn read_library_metadata(ws: &Workspace) -> Result<LibraryMetadata, RequestError> {
    let library = ws.document_library()?;
    Ok(LibraryMetadata {
        documents: document_entries(library.documents),
        unreadable_documents: (library.unreadable != 0).then_some(library.unreadable),
    })
}

#[derive(Serialize)]
struct Snapshot<E> {
    jobs: Vec<SavedJob<E>>,
    facts: Vec<Value>,
    #[serde(flatten)]
    library: LibraryMetadata,
    reviews: Vec<Value>,
    duplicate_index_pending: bool,
    duplicate_coverage: Value,
    profile: Value,
    profile_revision: String,
    sealing: String,
}

#[derive(Serialize)]
struct SavedJob<E> {
    job: StoredJob,
    #[serde(skip)]
    order: RankOrder,
    score: Option<f64>,
    matched: E,
    match_basis: &'static str,
    remote_status: Option<bool>,
    remote_location_matches: bool,
    observation: ListingObservation,
    source_board: Option<DiscoveryTarget>,
    unknown_constraints: E,
    #[serde(skip_serializing_if = "Option::is_none")]
    excluded_reasons: Option<E>,
    #[serde(skip_serializing_if = "Option::is_none")]
    jobicy_status_supported: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    jobicy_status: Option<JobicyObservation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source_application_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source_application_shared: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    archived: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    archive_revision: Option<u64>,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum ListingObservation {
    Recent { age_seconds: i64 },
    Old { age_seconds: i64 },
    Unknown,
}

fn listing_observation(job: &StoredJob, timestamp: i64) -> ListingObservation {
    let observed = job
        .last_seen
        .as_deref()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    match freshness(observed, timestamp, waypoint_workspace::STALE_AFTER_SECONDS) {
        Freshness::Fresh { age_seconds } => ListingObservation::Recent { age_seconds },
        Freshness::Stale { age_seconds } => ListingObservation::Old { age_seconds },
        Freshness::Unknown => ListingObservation::Unknown,
    }
}

#[derive(Serialize)]
struct SharedSnapshot {
    #[serde(flatten)]
    state: Snapshot<usize>,
    evidence_lists: Vec<Vec<String>>,
}

/// Preserve each list verbatim, including order and duplicates. Responses
/// carry their own dictionary so indices never refer to a previous refresh.
fn shared_snapshot(ws: &Workspace, sealing: String) -> Result<SharedSnapshot, RequestError> {
    let mut groups = HashMap::new();
    let state = project(ws, sealing, |list| {
        let next = groups.len();
        *groups.entry(list).or_insert(next)
    })?;
    let mut evidence_lists = vec![Vec::new(); groups.len()];
    for (list, id) in groups {
        evidence_lists[id] = list;
    }
    Ok(SharedSnapshot {
        state,
        evidence_lists,
    })
}

fn project<E>(
    ws: &Workspace,
    sealing: String,
    mut evidence: impl FnMut(Vec<String>) -> E,
) -> Result<Snapshot<E>, RequestError> {
    let facts = ws.facts()?;
    let skills = ranking_skills(&facts);
    let SavedProfile {
        profile,
        profile_revision,
    } = read_profile(ws)?;
    let constraints = crate::campaign_constraints(&profile)?;
    let observed_now = crate::now();
    let mut routes = ws.job_application_routes()?;
    // The full snapshot already has validated links. Count their use in one
    // pass instead of issuing a query for every saved job.
    let shared = {
        let mut seen = HashSet::new();
        let mut shared = HashSet::new();
        for url in routes.values() {
            if !seen.insert(url) {
                shared.insert(url.clone());
            }
        }
        shared
    };
    let visibility = ws.job_visibility_overrides()?;
    let jobicy = ws.jobicy_observations()?;
    let mut jobs = Vec::new();
    ws.visit_ranked(&constraints, &skills, observed_now, |entry| {
        let id = entry.job().id.as_str();
        let metadata = JobRowMetadata {
            shared_route: routes.get(id).is_some_and(|url| shared.contains(url)),
            route: routes.remove(id),
            visibility: visibility.get(id).copied(),
            jobicy: jobicy.get(id).copied(),
        };
        jobs.push(project_job(
            entry,
            metadata,
            &skills,
            observed_now,
            &mut evidence,
        ));
    })?;
    jobs.sort_unstable_by(|a, b| a.order.compare(&a.job, b.order, &b.job));
    let facts = qualification_entries(facts);
    let library = read_library_metadata(ws)?;
    let reviews = ws
        .manual_reviews()?
        .into_iter()
        .map(project_review)
        .collect();
    let (total, pending, bounded, missing_employer) = ws.duplicate_coverage_counts()?;
    Ok(Snapshot {
        jobs,
        facts,
        library,
        reviews,
        duplicate_index_pending: ws.duplicate_index_pending()?,
        duplicate_coverage: json!({"total":total,"pending":pending,"bounded":bounded,"missing_employer":missing_employer}),
        profile,
        profile_revision,
        sealing,
    })
}

struct JobRowMetadata {
    shared_route: bool,
    route: Option<String>,
    visibility: Option<JobVisibility>,
    jobicy: Option<JobicyObservation>,
}

fn project_job<E>(
    entry: RankedEntry,
    metadata: JobRowMetadata,
    skills: &[String],
    observed_now: i64,
    mut evidence: impl FnMut(Vec<String>) -> E,
) -> SavedJob<E> {
    let order = entry.order();
    let (
        job,
        description_available,
        score,
        matched,
        remote_status,
        remote_location_matches,
        unknown_constraints,
        excluded_reasons,
    ) = match entry {
        RankedEntry::Eligible(row) => (
            row.job,
            row.description_available,
            row.score,
            row.matched_skills,
            row.remote_status,
            row.remote_location_matches,
            row.unknown_constraints,
            None,
        ),
        RankedEntry::Excluded(row) => (
            row.job,
            row.description_available,
            row.score,
            row.matched_skills,
            row.remote_status,
            row.remote_location_matches,
            row.unknown_constraints,
            Some(row.reasons),
        ),
    };
    let basis = match_basis(skills, description_available);
    let has_overlap = basis == "text_overlap";
    SavedJob {
        observation: listing_observation(&job, observed_now),
        source_board: DiscoveryTarget::for_listing(&job),
        jobicy_status_supported: waypoint_workspace::jobicy_status::supported(&job).then_some(true),
        jobicy_status: metadata.jobicy,
        source_application_url: metadata.route,
        source_application_shared: metadata.shared_route.then_some(true),
        archived: metadata.visibility.map(|value| value.archived),
        archive_revision: metadata.visibility.map(|value| value.archive_revision),
        job,
        order,
        // Preserve the number emitted by the previous JSON value projection.
        score: has_overlap.then(|| f64::from(score)),
        matched: evidence(if has_overlap { matched } else { Vec::new() }),
        match_basis: basis,
        remote_status,
        remote_location_matches,
        unknown_constraints: evidence(unknown_constraints),
        excluded_reasons: excluded_reasons.map(evidence),
    }
}

fn project_review(review: waypoint_store::review::ManualReview) -> Value {
    json!({
        "job_id":review.job_id, "reason":review.reason,
        "revision":review.revision, "reason_count":review.reason_count,
    })
}

fn qualification_entries(facts: Vec<StoredClaim>) -> Vec<Value> {
    facts
        .into_iter()
        .map(|fact| json!({"id":fact.id,"text":fact.text,"requires_review":fact.requires_review}))
        .collect()
}

fn ranking_skills(facts: &[StoredClaim]) -> Vec<String> {
    facts
        .iter()
        .filter(|fact| !fact.requires_review && !fact.text.trim().is_empty())
        .map(|fact| fact.text.clone())
        .collect()
}

fn selected_job(ws: &Workspace, job: &JobIdentityId) -> Result<Value, RequestError> {
    let facts = ws.facts()?;
    let skills = ranking_skills(&facts);
    let profile = read_profile(ws)?.profile;
    let constraints = crate::campaign_constraints(&profile)?;
    let observed_now = crate::now();
    let Some(entry) = ws.ranked_job(job, &constraints, &skills, observed_now)? else {
        return Ok(json!({"row":null,"review":null}));
    };
    let route = ws.job_application_route(job)?;
    let metadata = JobRowMetadata {
        shared_route: match &route {
            Some(url) => ws.shared_application_route(url)?,
            None => false,
        },
        route,
        visibility: ws.job_visibility(job)?,
        jobicy: ws.jobicy_observation(job)?,
    };
    let row = project_job(entry, metadata, &skills, observed_now, |list| list);
    Ok(json!({"row":row,"review":ws.manual_review(job)?.map(project_review)}))
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ReviewQueueStatus {
    Ready,
    Archived,
    Unavailable,
    NotShortlisted,
}

impl ReviewQueueStatus {
    /// Returns the reason this job cannot start inspection, with queue-specific wording when `queued`.
    pub(crate) fn blocker(self, queued: bool) -> Option<&'static str> {
        match (self, queued) {
            (Self::Ready, _) => None,
            (Self::Archived, true) => Some("This queued job is archived. Restore it before inspecting its application."),
            (Self::Archived, false) => Some("Restore the archived job before inspecting its application."),
            (Self::Unavailable, true) => Some("This queued job has a closed or unverified posting. Check the listing before inspecting its application."),
            (Self::Unavailable, false) => Some("Check this listing's availability before inspecting its application."),
            (Self::NotShortlisted, _) => Some("Shortlist the job before inspecting its application"),
        }
    }
}

/// Returns preparation eligibility for the saved `job` and its current listing activity.
/// Read both in the same workspace snapshot when admitting a new operation.
///
/// # Errors
/// Returns the workspace error if the job's listing activity cannot be read.
pub(crate) fn review_queue_status(
    ws: &Workspace,
    job: &StoredJob,
) -> Result<ReviewQueueStatus, RequestError> {
    match ws.listing_activity(&job.id)? {
        ListingActivity::Archived => return Ok(ReviewQueueStatus::Archived),
        ListingActivity::Unavailable => return Ok(ReviewQueueStatus::Unavailable),
        ListingActivity::Active => {}
    }
    if matches!(
        job.state,
        ApplicationState::Shortlisted | ApplicationState::Prepared
    ) {
        Ok(ReviewQueueStatus::Ready)
    } else {
        Ok(ReviewQueueStatus::NotShortlisted)
    }
}

fn shortlist_selection_status(
    ws: &Workspace,
    job: &StoredJob,
) -> Result<&'static str, RequestError> {
    Ok(match ws.listing_activity(&job.id)? {
        ListingActivity::Archived => "archived",
        ListingActivity::Unavailable => "unavailable",
        ListingActivity::Active => match job.state {
            ApplicationState::Discovered => "ready",
            ApplicationState::Shortlisted => "already_shortlisted",
            _ => "other_stage",
        },
    })
}

fn selected_job_entries<S: Serialize>(
    ws: &Workspace,
    ids: Vec<JobIdentityId>,
    status: impl Fn(&Workspace, &StoredJob) -> Result<S, RequestError>,
) -> Result<Vec<Value>, RequestError> {
    ids.into_iter()
        .map(|id| {
            let Some(job) = ws.job(&id)? else {
                return Ok(json!({"id":id,"status":"missing"}));
            };
            Ok(json!({"id":id,"title":job.title,"employer":job.employer,"status":status(ws, &job)?}))
        })
        .collect()
}

/// Returns display metadata for each supplied document, including its attachment filename, byte
/// size and creation timestamp; does not load document content.
pub(crate) fn document_entries(documents: impl IntoIterator<Item = DocumentInfo>) -> Vec<Value> {
    documents
        .into_iter()
        .map(|doc| {
            json!({
                "id": doc.id,
                "name": doc.name,
                "attachment_name": crate::attempt_record::attachment_filename(&doc.name),
                "size": doc.size,
                "created_at": doc.created_at,
            })
        })
        .collect()
}

fn match_basis(skills: &[String], description_available: bool) -> &'static str {
    if skills.is_empty() {
        "no_reviewed_qualifications"
    } else if !description_available {
        "no_description"
    } else {
        "text_overlap"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read as _;
    use waypoint_domain::ObservationStatus;

    #[test]
    fn shared_application_link_follows_current_jobs_without_losing_saved_copies() {
        use waypoint_store::duplicates::PublisherRelationship;
        use waypoint_workspace::StaticFetcher;

        let mut ws = Workspace::in_memory().unwrap();
        let form = "https://careers.example.org/apply";
        let listing = "https://careers.example.org/jobs/a";
        let other = "https://careers.example.org/jobs/b";
        let add = crate::manual_job::add(
            &mut ws,
            &json!({"url":form,"title":"Saved form","employer":"Independent"}),
            1,
        )
        .unwrap();
        let manual = JobIdentityId::new(add["id"].as_str().unwrap()).unwrap();
        let import = |ws: &mut Workspace, second: Option<&str>, time| {
            let payload = json!({"jobs":[
                {"id":"a","title":"Designer","jobUrl":listing,"applyUrl":form},
                {"id":"b","title":"Scientist","jobUrl":other,"applyUrl":second}
            ]});
            let fetcher = StaticFetcher::default().route(
                "https://api.ashbyhq.com/posting-api/job-board/ashby?includeCompensation=true",
                &payload.to_string(),
            );
            ws.discover(&[DiscoveryTarget::new("ashby", "ashby")], &fetcher, time)
        };
        assert_eq!(import(&mut ws, None, 2).inserted, 2);
        let id = JobIdentityId::new(ws.job_id_by_canonical_url(listing).unwrap().unwrap()).unwrap();
        let job = ws.job(&id).unwrap().unwrap();
        let digest = waypoint_domain::sha256_hex(form.as_bytes());
        for (time, second, shared) in [
            (3, Some(form), true),
            (4, Some("https://careers.example.org/different"), false),
            (5, Some(form), true),
            (6, None, false),
        ] {
            assert_eq!(import(&mut ws, second, time).unchanged, 2);
            let all = project(&ws, "fixture".into(), |list| list).unwrap();
            let row = all.jobs.iter().find(|row| row.job.id == id).unwrap();
            assert_eq!(row.source_application_shared, shared.then_some(true));
            let selected = selected_job(&ws, &id).unwrap();
            assert_eq!(
                selected["row"]["source_application_shared"],
                json!(shared.then_some(true))
            );
            assert_eq!(selected["row"]["source_application_url"], form);
            assert_eq!(
                crate::job_capture::capture_url(&ws, &job, None)
                    .unwrap()
                    .as_deref(),
                Some(if shared { listing } else { form })
            );
            assert_eq!(
                crate::job_capture::capture_url(&ws, &job, Some(&digest))
                    .unwrap()
                    .as_deref(),
                Some(form)
            );
            let page = ws.duplicate_review_page(&manual, "").unwrap();
            let pair = page
                .pairs
                .iter()
                .find(|pair| pair.job_a == id.as_str() || pair.job_b == id.as_str())
                .unwrap();
            assert_eq!(
                pair.publisher_relationship,
                Some(if shared {
                    PublisherRelationship::SharedApplicationLink
                } else {
                    PublisherRelationship::ApplicationLink
                })
            );
        }
    }

    #[test]
    fn tracker_export_preserves_exact_job_identity_and_archive_state() {
        let mut ws = Workspace::in_memory().unwrap();
        let mut expected = Vec::new();
        for (index, title) in ["Rôle de contrôle · 東京", "Fictional engineer"]
            .into_iter()
            .enumerate()
        {
            let url = format!("https://example.invalid/job/{index}");
            let saved = crate::manual_job::add(&mut ws, &json!({"url":url,"title":title,"employer":"Example",
                "location":"Berlin","requisition_id":"REQ-3","description":"Fictional listing body"}), 10).unwrap();
            let id = JobIdentityId::new(saved["id"].as_str().unwrap()).unwrap();
            let archived = index == 0;
            let stage = if archived {
                ApplicationState::Shortlisted
            } else {
                ApplicationState::Discovered
            };
            if archived {
                ws.set_state(&id, stage).unwrap();
                ws.set_job_visibility(&id, true, 0).unwrap();
            }
            expected.push(json!({"id":id,"title":title,"employer":"Example","location":"Berlin","listing_url":url,
                "source":ws.job(&id).unwrap().unwrap().source,"stage":stage,"archived":archived,"requisition_id":"REQ-3"}));
        }
        expected.sort_by(|left, right| left["id"].as_str().cmp(&right["id"].as_str()));
        let request = Request {
            method: "GET".into(),
            path: "/api/jobs/tracker-export".into(),
            filename: String::new(),
            body: Vec::new(),
        };
        let mut response = Vec::new();
        crate::serve_request(&mut response, request, &mut ws, &mut None, None).unwrap();
        let body_start = response
            .windows(4)
            .position(|bytes| bytes == b"\r\n\r\n")
            .unwrap()
            + 4;
        let head = std::str::from_utf8(&response[..body_start]).unwrap();
        assert!(head.starts_with("HTTP/1.1 200 OK"));
        assert!(head.contains("Content-Encoding: gzip"));
        let data: Value =
            serde_json::from_reader(flate2::read::GzDecoder::new(&response[body_start..])).unwrap();
        assert_eq!(data, json!({"schema_version":1,"jobs":expected}));
    }

    #[test]
    fn bulk_shortlist_rechecks_visibility_and_returns_each_saved_stage() {
        let mut ws = Workspace::in_memory().unwrap();
        let mut fixture = |title: &str| {
            let result = crate::manual_job::add(
                &mut ws,
                &json!({"url":format!("https://example.invalid/{title}"),"title":title,"employer":"Fixture"}),
                100,
            ).unwrap();
            JobIdentityId::new(result["id"].as_str().unwrap()).unwrap()
        };
        let active = fixture("Active");
        let archived = fixture("Archived");
        let prepared = fixture("Prepared");
        ws.set_job_visibility(&archived, true, 0).unwrap();
        ws.set_state(&prepared, ApplicationState::Shortlisted)
            .unwrap();
        ws.set_state(&prepared, ApplicationState::Prepared).unwrap();
        let request = |ids| Request {
            method: "POST".into(),
            path: "/api/jobs/shortlist-selection".into(),
            filename: String::new(),
            body: serde_json::to_vec(&json!({"ids":ids})).unwrap(),
        };
        let mut preview = request(json!([archived, active, "missing", prepared]));
        preview.path = "/api/jobs/shortlist-context".into();
        let mut preview_response = Vec::new();
        crate::serve_request(&mut preview_response, preview, &mut ws, &mut None, None).unwrap();
        let preview_response = String::from_utf8(preview_response).unwrap();
        let preview: Value =
            serde_json::from_str(preview_response.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(
            preview["jobs"],
            json!([
                {"id":archived,"title":"Archived","employer":"Fixture","status":"archived"},
                {"id":active,"title":"Active","employer":"Fixture","status":"ready"},
                {"id":"missing","status":"missing"},
                {"id":prepared,"title":"Prepared","employer":"Fixture","status":"other_stage"},
            ])
        );
        for invalid in [json!([active, active]), json!([active, " "]), json!([])] {
            assert!(crate::serve_request(
                &mut Vec::new(),
                request(invalid),
                &mut ws,
                &mut None,
                None
            )
            .is_err());
            assert_eq!(
                ws.job(&active).unwrap().unwrap().state,
                ApplicationState::Discovered
            );
        }
        let send = |ws: &mut Workspace| -> Value {
            let mut response = Vec::new();
            let ids = json!([archived, active, "missing", prepared]);
            crate::serve_request(&mut response, request(ids), ws, &mut None, None).unwrap();
            let response = String::from_utf8(response).unwrap();
            assert!(response.starts_with("HTTP/1.1 200 OK"));
            serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap()
        };
        assert_eq!(
            send(&mut ws)["jobs"],
            json!([
                {"id":archived,"status":"archived"}, {"id":active,"status":"shortlisted"},
                {"id":"missing","status":"missing"}, {"id":prepared,"status":"other_stage"},
            ])
        );
        assert_eq!(send(&mut ws)["jobs"][1]["status"], "already_shortlisted");
        let mut response = Vec::new();
        crate::serve_request(
            &mut response,
            Request {
                method: "POST".into(),
                path: "/api/shortlist".into(),
                filename: String::new(),
                body: serde_json::to_vec(&json!({"id":archived})).unwrap(),
            },
            &mut ws,
            &mut None,
            None,
        )
        .unwrap();
        let response = String::from_utf8(response).unwrap();
        assert!(response.starts_with("HTTP/1.1 409 Conflict"));
        let value: Value =
            serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(value["code"], "shortlist_inactive");
        assert_eq!(
            ws.job(&archived).unwrap().unwrap().state,
            ApplicationState::Discovered
        );
        assert_eq!(
            ws.job(&active).unwrap().unwrap().state,
            ApplicationState::Shortlisted
        );
        assert_eq!(
            ws.job(&prepared).unwrap().unwrap().state,
            ApplicationState::Prepared
        );
    }

    #[test]
    fn review_queue_keeps_order_and_reports_eligibility_without_listing_contents() {
        let mut ws = Workspace::in_memory().unwrap();
        let mut fixture = |id: &str, state, source: &str, url: &str| {
            let id = JobIdentityId::new(id).unwrap();
            let job = StoredJob {
                id: id.clone(),
                title: format!("Role {id:?}"),
                employer: "Fixture".into(),
                location: String::new(),
                state,
                canonical_url: Some(url.into()),
                content_hash: None,
                first_seen: None,
                last_seen: None,
                remote: false,
                source: source.into(),
                requisition_id: None,
                posted_at: None,
            };
            ws.import_manual_job(job, Some("unneeded description"))
                .unwrap();
            id
        };
        let archived = fixture(
            "old",
            ApplicationState::Shortlisted,
            "manual",
            "https://example.invalid/old",
        );
        let closed = fixture(
            "closed",
            ApplicationState::Shortlisted,
            "jobicy",
            "https://jobicy.com/jobs/17-fictional",
        );
        fixture(
            "active",
            ApplicationState::Prepared,
            "manual",
            "https://example.invalid/active",
        );
        fixture(
            "new",
            ApplicationState::Discovered,
            "manual",
            "https://example.invalid/new",
        );
        ws.set_job_visibility(&archived, true, 0).unwrap();
        let check = ws.plan_jobicy_check(&closed).unwrap();
        ws.record_jobicy_check(
            &check,
            &waypoint_connectors::jobicy_status::Report {
                checked_at: "2026-12-03T08:13:00Z".into(),
                statuses: [(17, ObservationStatus::Unknown)].into(),
            },
        )
        .unwrap();
        let request = |ids| Request {
            method: "POST".into(),
            path: "/api/jobs/review-queue".into(),
            filename: String::new(),
            body: serde_json::to_vec(&json!({"ids":ids})).unwrap(),
        };
        let mut response = Vec::new();
        let valid = request(json!(["missing", "new", "active", "closed", "old"]));
        Route::select(&valid)
            .unwrap()
            .bind(&ws, &valid)
            .unwrap()
            .reply(&ws, &mut response)
            .unwrap();
        let response = String::from_utf8(response).unwrap();
        let value: Value =
            serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
        let list = value["jobs"].as_array().unwrap();
        assert_eq!(
            list.iter()
                .map(|job| job["status"].as_str().unwrap())
                .collect::<Vec<_>>(),
            [
                "missing",
                "not_shortlisted",
                "ready",
                "unavailable",
                "archived"
            ]
        );
        assert_eq!(list[0], json!({"id":"missing", "status":"missing"}));
        assert_eq!(list[2]["id"], "active");
        assert_eq!(list[2]["employer"], "Fixture");
        assert!(!response.contains("https://"));
        assert!(!response.contains("unneeded description"));
        for invalid in [
            json!([" "]),
            json!(["active", "active"]),
            json!([1]),
            json!(["x".repeat(201)]),
            json!((0..21).map(|id| id.to_string()).collect::<Vec<_>>()),
        ] {
            assert!(Route::ReviewQueue.bind(&ws, &request(invalid)).is_err());
        }
    }

    #[test]
    fn document_library_exposes_only_metadata_and_saved_template_choices() {
        let mut ws = Workspace::in_memory().unwrap();
        ws.add_document("sample-pdf", "Résumé.pdf", b"private document bytes", 40)
            .unwrap();
        ws.save_candidate_profile(
            r#"{"cv_template_id":"sample-pdf","email":"private@example.invalid"}"#,
        )
        .unwrap();
        crate::manual_job::add(
            &mut ws,
            &json!({
                "url":"https://example.invalid/job","title":"Fictional role","employer":"Example"
            }),
            39,
        )
        .unwrap();
        let request = Request {
            method: "GET".into(),
            path: "/api/documents/library".into(),
            filename: String::new(),
            body: Vec::new(),
        };
        let mut response = Vec::new();
        Route::select(&request)
            .unwrap()
            .bind(&ws, &request)
            .unwrap()
            .reply(&ws, &mut response)
            .unwrap();
        let header_end = response.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
        let mut decoded = String::new();
        flate2::read::GzDecoder::new(&response[header_end..])
            .read_to_string(&mut decoded)
            .unwrap();
        let library: Value = serde_json::from_str(&decoded).unwrap();
        assert_eq!(
            library["templates"],
            json!({"cv_template_id":"sample-pdf","cover_template_id":null})
        );
        assert_eq!(
            library["documents"],
            json!(document_entries(ws.documents().unwrap()))
        );
        assert_eq!(library["documents"][0]["id"], "sample-pdf");
        assert_eq!(library.as_object().unwrap().len(), 2);
        for unrelated in [
            "Fictional role",
            "private@example.invalid",
            "private document bytes",
        ] {
            assert!(!decoded.contains(unrelated));
        }
    }

    #[test]
    fn workspace_reads_keep_healthy_documents_when_metadata_is_unreadable() {
        let folder = tempfile::tempdir().unwrap();
        let ws = Workspace::open(folder.path()).unwrap();
        ws.add_document("readable", "Fictional text.txt", b"Fictional text", 41)
            .unwrap();
        ws.add_document(
            "unreadable",
            "Fictional template.pdf",
            b"Fictional broken filename fixture",
            42,
        )
        .unwrap();
        ws.save_candidate_profile(r#"{"cv_template_id":"unreadable"}"#)
            .unwrap();
        let database = rusqlite::Connection::open(folder.path().join("jobs.sqlite3")).unwrap();
        database
            .execute(
                "UPDATE documents SET name=?1 WHERE id='unreadable'",
                [&[0xffu8][..]],
            )
            .unwrap();

        for (path, gzip) in [
            ("/api/documents/library", true),
            ("/api/state", false),
            ("/api/state?encoding=gzip&evidence=shared", true),
        ] {
            let request = Request {
                method: "GET".into(),
                path: path.into(),
                filename: String::new(),
                body: Vec::new(),
            };
            let mut response = Vec::new();
            Route::select(&request)
                .unwrap()
                .bind(&ws, &request)
                .unwrap()
                .reply(&ws, &mut response)
                .unwrap();
            let header_end = response
                .windows(4)
                .position(|part| part == b"\r\n\r\n")
                .unwrap()
                + 4;
            let body = &response[header_end..];
            let value: Value = if gzip {
                serde_json::from_reader(flate2::read::GzDecoder::new(body)).unwrap()
            } else {
                serde_json::from_slice(body).unwrap()
            };
            assert_eq!(value["unreadable_documents"], 1);
            let documents = value["documents"].as_array().unwrap();
            assert_eq!(documents.len(), 1);
            assert_eq!(documents[0]["id"], "readable");
            let profile = if path == "/api/documents/library" {
                &value["templates"]
            } else {
                &value["profile"]
            };
            assert_eq!(profile["cv_template_id"], "unreadable");
        }
        assert_eq!(
            ws.document_content("readable").unwrap().unwrap(),
            b"Fictional text"
        );
    }

    #[test]
    fn compressed_workspace_has_the_same_json_as_the_plain_read() {
        let mut ws = Workspace::in_memory().unwrap();
        crate::manual_job::add(
            &mut ws,
            &json!({"url":"https://example.invalid/role","title":"Ingénieure","employer":"Fictional Énergie"}),
            0,
        )
        .unwrap();
        let read = |path: &str| {
            let request = Request {
                method: "GET".into(),
                path: path.into(),
                filename: String::new(),
                body: Vec::new(),
            };
            let mut response = Vec::new();
            Route::select(&request)
                .unwrap()
                .bind(&ws, &request)
                .unwrap()
                .reply(&ws, &mut response)
                .unwrap();
            response
        };
        let uncompressed = read("/api/state");
        let compressed = read("/api/state?encoding=gzip");
        let end = |response: &[u8]| response.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
        let header = std::str::from_utf8(&compressed[..end(&compressed)]).unwrap();
        assert!(header.contains("Content-Encoding: gzip\r\n"));
        assert!(header.contains(&format!(
            "Content-Length: {}\r\n",
            compressed.len() - end(&compressed)
        )));
        let mut data = Vec::new();
        flate2::read::GzDecoder::new(&compressed[end(&compressed)..])
            .read_to_end(&mut data)
            .unwrap();
        assert_eq!(data, uncompressed[end(&uncompressed)..]);
    }

    #[test]
    fn qualifications_read_preserves_the_dashboard_order_and_review_state() {
        use waypoint_workspace::FactOrigin;

        let mut ws = Workspace::in_memory().unwrap();
        ws.add_fact("Reviewed calibration evidence", FactOrigin::UserAttested)
            .unwrap();
        ws.add_fact("Unreviewed source claim", FactOrigin::ModelInferred)
            .unwrap();
        let request = Request {
            method: "GET".into(),
            path: "/api/facts".into(),
            filename: String::new(),
            body: Vec::new(),
        };
        let mut response = Vec::new();
        Route::select(&request)
            .unwrap()
            .bind(&ws, &request)
            .unwrap()
            .reply(&ws, &mut response)
            .unwrap();
        let body = response.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
        let decoded: Value =
            serde_json::from_reader(flate2::read::GzDecoder::new(&response[body..])).unwrap();
        let dashboard = project(&ws, String::from("fixture"), |list| list).unwrap();
        assert_eq!(decoded, json!(dashboard.facts));
        let facts = decoded.as_array().unwrap();
        assert_eq!(facts.len(), 2);
        assert!(facts
            .iter()
            .all(|fact| fact.as_object().unwrap().len() == 3));
        assert!(facts.iter().any(|fact| {
            fact["text"] == "Unreviewed source claim" && fact["requires_review"] == true
        }));
        assert!(facts.iter().any(|fact| {
            fact["text"] == "Reviewed calibration evidence" && fact["requires_review"] == false
        }));
    }

    #[test]
    fn snapshot_byte_budget_refuses_overflow_before_writing() {
        let mut writer = ByteBudget::new(Vec::new(), 3);
        writer.write_all(b"ab").unwrap();
        assert!(writer.write_all(b"cd").is_err());
        writer.write_all(b"c").unwrap();
        assert!(writer.write_all(b"d").is_err());
        assert_eq!(writer.inner, b"abc");
    }

    #[test]
    fn shared_evidence_expands_to_the_same_ranked_rows_and_workspace_metadata() {
        let mut ws = Workspace::in_memory().unwrap();
        ws.add_fact(
            "precision calibration",
            waypoint_workspace::FactOrigin::UserAttested,
        )
        .unwrap();
        ws.save_candidate_profile(r#"{"search_remote_only":"on","auto_assess_ai":"off"}"#)
            .unwrap();
        for index in 0..5 {
            let item = crate::manual_job::add(&mut ws, &json!({
                "url":format!("https://example.invalid/{index}"),"title":"Calibration engineer",
                "employer":format!("Fictional group {index}"),"description":"Precision calibration and verification",
            }),1).unwrap();
            assert!(item["id"].is_string());
            let id = JobIdentityId::new(item["id"].as_str().unwrap()).unwrap();
            if index == 1 {
                ws.set_job_visibility(&id, true, 0).unwrap();
            }
            if index == 2 {
                ws.mark_manual_review(&id, "Fictional review reason", 2)
                    .unwrap();
            }
        }
        let plain = project(&ws, String::from("fixture"), |list| list).unwrap();
        let shared = shared_snapshot(&ws, String::from("fixture")).unwrap();
        let mut expanded = serde_json::to_value(shared).unwrap();
        let lists = expanded
            .as_object_mut()
            .unwrap()
            .remove("evidence_lists")
            .unwrap();
        assert!(lists.as_array().unwrap().len() < plain.jobs.len());
        for row in expanded["jobs"].as_array_mut().unwrap() {
            for field in ["matched", "unknown_constraints", "excluded_reasons"] {
                if let Some(value) = row.get_mut(field) {
                    *value = lists[value.as_u64().unwrap() as usize].clone();
                }
            }
        }
        let mut expected = serde_json::to_value(plain).unwrap();
        for state in [&mut expanded, &mut expected] {
            for row in state["jobs"].as_array_mut().unwrap() {
                row["observation"]
                    .as_object_mut()
                    .unwrap()
                    .remove("age_seconds");
            }
        }
        assert_eq!(expanded, expected);
        for row in expected["jobs"].as_array().unwrap() {
            let id = row["job"]["id"].as_str().unwrap();
            let job = JobIdentityId::new(id).unwrap();
            let mut selected = ws.read_snapshot(|ws| selected_job(ws, &job)).unwrap();
            selected["row"]["observation"]
                .as_object_mut()
                .unwrap()
                .remove("age_seconds");
            assert_eq!(selected["row"], *row);
            let review = expected["reviews"]
                .as_array()
                .unwrap()
                .iter()
                .find(|item| item["job_id"] == id);
            assert_eq!(&selected["review"], review.unwrap_or(&Value::Null));
        }
    }

    #[test]
    fn listing_observation_preserves_unknown_and_age_boundaries() {
        let mut ws = Workspace::in_memory().unwrap();
        let added = crate::manual_job::add(
            &mut ws,
            &json!({"url":"https://example.org/role","title":"Engineer","employer":"Example"}),
            1,
        )
        .unwrap();
        let id = JobIdentityId::new(added["id"].as_str().unwrap()).unwrap();
        let mut job = ws.job(&id).unwrap().unwrap();
        let serialized =
            |job: &StoredJob, time| serde_json::to_value(listing_observation(job, time)).unwrap();
        assert_eq!(serialized(&job, 100), json!({"status":"unknown"}));
        job.last_seen = Some("100".into());
        let cutoff = waypoint_workspace::STALE_AFTER_SECONDS;
        assert_eq!(
            serialized(&job, 100 + cutoff),
            json!({"status":"recent","age_seconds":cutoff})
        );
        assert_eq!(
            serialized(&job, 101 + cutoff),
            json!({"status":"old","age_seconds":cutoff + 1})
        );
        assert_eq!(serialized(&job, 99), json!({"status":"unknown"}));
    }

    #[test]
    fn archived_job_visibility_preserves_the_saved_role_and_its_review_history() {
        let (_directory, mut ws, job, _) = crate::source_answer::tests::fixture();
        let preparation = crate::email_prepare::Preparation::admit(
            &ws,
            &json!({
                "id":job, "recipient":"hiring@example.invalid", "subject":"Fictional role",
                "message":"Fictional saved draft", "documents":[],
            }),
            false,
        )
        .unwrap();
        let draft = preparation.save(&ws).unwrap();
        let other = crate::manual_job::add(
            &mut ws,
            &json!({"url":"https://example.invalid/another","title":"Another role","employer":"Example"}),
            1,
        )
        .unwrap();
        let other = other["id"].as_str().unwrap();
        assert_eq!(
            ws.add_ai_duplicates(&job, &[(other.into(), "Fictional candidate match".into())])
                .unwrap(),
            1
        );

        let call = |ws: &mut Workspace, method: &str, path: &str, body: Value, status: &str| {
            let request = Request {
                method: method.into(),
                path: path.into(),
                filename: String::new(),
                body: serde_json::to_vec(&body).unwrap(),
            };
            let mut response = Vec::new();
            if let Err(error) = crate::serve_request(&mut response, request, ws, &mut None, None) {
                assert!(response.is_empty());
                error.reply(&mut response);
            }
            assert!(response.starts_with(format!("HTTP/1.1 {status}\r\n").as_bytes()));
            let split = response
                .windows(4)
                .position(|part| part == b"\r\n\r\n")
                .unwrap();
            response.split_off(split + 4)
        };
        let state = |ws: &mut Workspace| -> Value {
            serde_json::from_slice(&call(ws, "GET", "/api/state", Value::Null, "200 OK")).unwrap()
        };
        let attempts = |ws: &mut Workspace| -> Value {
            serde_json::from_slice(&call(
                ws,
                "POST",
                "/api/attempts/list",
                json!({"id":job}),
                "200 OK",
            ))
            .unwrap()
        };
        let duplicates = |ws: &mut Workspace| -> Value {
            serde_json::from_slice(&call(
                ws,
                "POST",
                "/api/duplicates/review-page",
                json!({"id":job}),
                "200 OK",
            ))
            .unwrap()
        };
        let visibility =
            |ws: &mut Workspace, archived: bool, revision: u64, status: &str| -> Value {
                serde_json::from_slice(&call(
                    ws,
                    "POST",
                    "/api/jobs/visibility",
                    json!({"id":job,"archived":archived,"archive_revision":revision}),
                    status,
                ))
                .unwrap()
            };
        let row = |state: &Value, id: &str| {
            state["jobs"]
                .as_array()
                .unwrap()
                .iter()
                .find(|row| row["job"]["id"] == id)
                .unwrap()
                .clone()
        };
        let observed_attempts = attempts(&mut ws);
        let attempt = observed_attempts["attempts"][0]["attempt_id"]
            .as_str()
            .unwrap();
        let pending_pairs = duplicates(&mut ws);
        assert_eq!(pending_pairs["pairs"].as_array().unwrap().len(), 1);
        let before = row(&state(&mut ws), job.as_str());
        assert!(before.get("archived").is_none());
        assert!(before.get("archive_revision").is_none());

        assert_eq!(
            visibility(&mut ws, true, 0, "200 OK"),
            json!({"archived":true,"archive_revision":1})
        );
        assert_eq!(
            visibility(&mut ws, true, 0, "409 Conflict")["error"],
            "Saved job visibility changed. Refresh saved jobs and try again."
        );
        assert_eq!(
            visibility(&mut ws, false, 1 << 53, "400 Bad Request")["error"],
            "Invalid archive revision"
        );
        let updated_state = state(&mut ws);
        let archived = row(&updated_state, job.as_str());
        assert_eq!(archived["archived"], true);
        assert_eq!(archived["archive_revision"], 1);
        assert_eq!(archived["job"], before["job"]);
        assert_eq!(
            archived["source_application_url"],
            before["source_application_url"]
        );
        assert!(row(&updated_state, other).get("archived").is_none());
        assert!(row(&updated_state, other).get("archive_revision").is_none());
        assert_eq!(attempts(&mut ws), observed_attempts);
        assert_eq!(duplicates(&mut ws), pending_pairs);
        assert_eq!(
            call(
                &mut ws,
                "POST",
                "/api/attempts/email-draft",
                json!({"id":job,"attempt_id":attempt}),
                "200 OK",
            ),
            draft.mime
        );

        assert_eq!(
            visibility(&mut ws, false, 1, "200 OK"),
            json!({"archived":false,"archive_revision":2})
        );
        let restored = row(&state(&mut ws), job.as_str());
        assert_eq!(restored["archived"], false);
        assert_eq!(restored["archive_revision"], 2);
        assert_eq!(restored["job"], before["job"]);
    }

    #[test]
    fn duplicate_descriptions_require_both_current_listings_and_an_open_pair() {
        let mut ws = Workspace::in_memory().unwrap();
        let mut save = |suffix: &str, description: &str| {
            let result = crate::manual_job::add(&mut ws, &json!({
                "url":format!("https://example.test/{suffix}"),"title":"Engineer","employer":"Fixture",
                "description":description
            }),1).unwrap();
            let id = JobIdentityId::new(result["id"].as_str().unwrap()).unwrap();
            ws.job(&id).unwrap().unwrap()
        };
        let a = save("first", "Office in Athens.");
        let b = save("second", "Γραφείο στην Πάτρα.");
        let rev = ws
            .pending_duplicate_pair_revision(&a.id, &b.id)
            .unwrap()
            .unwrap();
        let read = |ws: &Workspace, body: Value| -> Result<Value, RequestError> {
            let request = Request {
                method: "POST".into(),
                path: "/api/duplicates/descriptions".into(),
                filename: String::new(),
                body: serde_json::to_vec(&body).unwrap(),
            };
            let bound = Route::select(&request).unwrap().bind(ws, &request)?;
            let mut response = Vec::new();
            if let Err(error) = bound.reply(ws, &mut response) {
                assert!(response.is_empty());
                return Err(error);
            }
            let raw = String::from_utf8(response).unwrap();
            Ok(serde_json::from_str(raw.split_once("\r\n\r\n").unwrap().1).unwrap())
        };
        let input = json!({"id":a.id,"other":b.id,"revision":rev,"content_hash":a.content_hash,"other_hash":b.content_hash});
        let result = read(&ws, input.clone()).unwrap();
        assert_eq!(result["revision"], rev);
        assert_eq!(result["first"]["description"], "Office in Athens.");
        assert_eq!(result["second"]["description"], "Γραφείο στην Πάτρα.");
        assert_eq!(result["second"]["job_id"], b.id.as_str());
        for (key, value) in [
            ("other", json!(a.id)),
            ("revision", json!(rev + 1)),
            ("content_hash", json!("old")),
            ("other_hash", json!("old")),
        ] {
            let mut changed = input.clone();
            changed[key] = value;
            assert!(read(&ws, changed).is_err());
        }
        let mut missing = input.clone();
        missing.as_object_mut().unwrap().remove("other_hash");
        assert!(read(&ws, missing).is_err());
        assert!(ws
            .decide_duplicate_at_revision(&a.id, &b.id, false, rev)
            .unwrap());
        assert!(read(&ws, input).is_err());
    }

    #[test]
    fn listing_description_reads_current_role_without_splitting_utf8() {
        let mut ws = Workspace::in_memory().unwrap();
        let result = crate::manual_job::add(
            &mut ws,
            &json!({"url":"https://example.test/role","title":"Engineer","employer":"Fixture"}),
            1,
        )
        .unwrap();
        let id = JobIdentityId::new(result["id"].as_str().unwrap()).unwrap();
        let saved = ws.job(&id).unwrap().unwrap();
        let current = Read::ListingDescription {
            job: id.clone(),
            content_hash: saved.content_hash.clone(),
        };
        let mut response = Vec::new();
        current.reply(&ws, &mut response).unwrap();
        let empty = String::from_utf8(response).unwrap();
        let empty: Value = serde_json::from_str(empty.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(empty["description"], "");
        assert_eq!(empty["truncated"], false);

        let prefix = "a".repeat(29_999);
        let body = format!("{prefix}é onward");
        let imported = waypoint_store::StoredJob {
            id: JobIdentityId::new("fixture-import").unwrap(),
            canonical_url: Some("https://example.test/imported".into()),
            ..saved
        };
        ws.import_manual_job(imported.clone(), Some(&body)).unwrap();
        let mut response = Vec::new();
        Read::ListingDescription {
            job: imported.id.clone(),
            content_hash: imported.content_hash,
        }
        .reply(&ws, &mut response)
        .unwrap();
        let response = String::from_utf8(response).unwrap();
        let value: Value =
            serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(value["job_id"], imported.id.as_str());
        assert_eq!(value["description"], prefix);
        assert_eq!(value["truncated"], true);

        for (job, reason) in [
            (id, "listing changed"),
            (JobIdentityId::new("missing").unwrap(), "no longer saved"),
        ] {
            let mut response = Vec::new();
            let error = Read::ListingDescription {
                job,
                content_hash: Some("older-revision".into()),
            }
            .reply(&ws, &mut response)
            .unwrap_err();
            assert!(String::from(error).contains(reason));
            assert!(response.is_empty());
        }
    }
}
