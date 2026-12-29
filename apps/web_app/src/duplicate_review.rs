//! Duplicate-review commands and their bindings to current saved listings.
use crate::{duplicate_compare, duplicate_search, form_admission_id, model_preferences};
use serde::Serialize;
use serde_json::{json, Value};
use waypoint_domain::{JobIdentityId, Sha256Digest};
use waypoint_store::{duplicates::PossibleDuplicate, StoredJob};
use waypoint_workspace::Workspace;

pub(super) enum Route {
    SearchPending,
    SearchCancel,
    SearchStart,
    SearchStatus,
    CompareStart,
    CompareStatus,
    SelectPair,
    Decide,
    Coverage,
}

impl Route {
    /// Matches an exact duplicate-review request path to its controller operation, independently
    /// of request method.
    pub(super) fn select(path: &str) -> Option<Self> {
        Some(match path {
            "/api/duplicates/search-pending" => Self::SearchPending,
            "/api/duplicates/search-cancel" => Self::SearchCancel,
            "/api/duplicates/search-start" => Self::SearchStart,
            "/api/duplicates/search-status" => Self::SearchStatus,
            "/api/duplicates/compare-start" => Self::CompareStart,
            "/api/duplicates/compare-status" => Self::CompareStatus,
            "/api/duplicates/select-pair" => Self::SelectPair,
            "/api/duplicates/decide" => Self::Decide,
            "/api/duplicate-coverage" => Self::Coverage,
            _ => return None,
        })
    }

    /// Executes the selected duplicate-review operation in the supplied workspace using its
    /// request body. Returns operation-specific JSON, including review or task receipts.
    ///
    /// # Errors
    /// Reports invalid inputs, stale or missing scope, workspace or worker failure.
    pub(super) fn execute(self, ws: &mut Workspace, body: &Value) -> Result<Value, String> {
        match self {
            Self::SearchPending => duplicate_search::pending(),
            Self::SearchCancel => {
                let id = body["task_id"].as_str().ok_or("missing task id")?;
                let scope =
                    search_status_scope(body, id.starts_with(duplicate_search::ADMISSION_PREFIX))?;
                Ok(json!({"requested":duplicate_search::cancel_scoped(id, scope)?}))
            }
            Self::SearchStart => start_search(ws, body),
            Self::SearchStatus => search_status(ws, body),
            Self::CompareStart => start_comparison(ws, body),
            Self::CompareStatus => compare_status(ws, body),
            Self::SelectPair => {
                let first = JobIdentityId::new(body["id"].as_str().ok_or("Missing saved job")?)
                    .map_err(|error| error.to_string())?;
                let second = JobIdentityId::new(body["other"].as_str().ok_or("Missing other job")?)
                    .map_err(|error| error.to_string())?;
                if first == second {
                    return Err("Choose a different saved job".into());
                }
                let board_match = body["board_match"] == true;
                let result = if board_match {
                    ws.select_related_greenhouse_pair(&first, &second)
                } else {
                    ws.select_duplicate_pair_with_listing(&first, &second)
                };
                let (pair, other) = result.map_err(|error| error.to_string())?.ok_or(
                    if board_match {
                        "The board no longer links these two listings. Refresh duplicate review."
                    } else {
                        "One of the selected jobs is no longer saved"
                    },
                )?;
                Ok(
                    json!({ "pair": PresentedPair { pair, other: Some(other.into()), title_overlap: None } }),
                )
            }
            Self::Decide => decide(ws, body),
            Self::Coverage => {
                let (total, pending, bounded, missing_employer) =
                    ws.duplicate_coverage_counts().map_err(|e| e.to_string())?;
                let index_pending = ws.duplicate_index_pending().map_err(|e| e.to_string())?;
                Ok(json!({
                    "total": total,
                    "pending": pending,
                    "bounded": bounded,
                    "missing_employer": missing_employer,
                    "index_pending": index_pending,
                }))
            }
        }
    }
}

#[derive(Serialize)]
pub(crate) struct Counterpart {
    id: JobIdentityId,
    title: String,
    employer: String,
    location: String,
    requisition_id: Option<String>,
    canonical_url: Option<String>,
    content_hash: Option<String>,
    source: String,
    posted_at: Option<String>,
    first_seen: Option<String>,
    last_seen: Option<String>,
}

impl From<StoredJob> for Counterpart {
    fn from(job: StoredJob) -> Self {
        Self {
            id: job.id,
            title: job.title,
            employer: job.employer,
            location: job.location,
            requisition_id: job.requisition_id,
            canonical_url: job.canonical_url,
            content_hash: job.content_hash,
            source: job.source,
            posted_at: job.posted_at,
            first_seen: job.first_seen,
            last_seen: job.last_seen,
        }
    }
}

#[derive(Serialize)]
pub(crate) struct PresentedPair {
    #[serde(flatten)]
    pair: PossibleDuplicate,
    other: Option<Counterpart>,
    // Stored pair scores can reflect an identifier or a model decision.
    // Review ordering uses only the two current titles in the read snapshot.
    #[serde(skip_serializing_if = "Option::is_none")]
    title_overlap: Option<u32>,
}

impl PresentedPair {
    /// Builds a duplicate-pair view from the supplied saved pair and current job, with the
    /// counterpart record when present.
    ///
    /// # Errors
    /// Reports invalid counterpart identity or workspace read failure.
    pub(crate) fn from_saved(
        ws: &Workspace,
        current: &StoredJob,
        pair: PossibleDuplicate,
    ) -> Result<Self, crate::request_error::RequestError> {
        let counterpart = if pair.job_a == current.id.as_str() {
            &pair.job_b
        } else {
            &pair.job_a
        };
        let other_id = JobIdentityId::new(counterpart).map_err(|error| error.to_string())?;
        let other = ws.job(&other_id)?;
        let title_overlap = other
            .as_ref()
            .map(|job| waypoint_store::duplicates::job_title_score(current, job));
        Ok(Self {
            pair,
            other: other.map(Counterpart::from),
            title_overlap,
        })
    }
}

/// Decodes the optional cursor from `body`; an empty cursor is a first page,
/// distinct from an unpaged search.
/// # Errors
/// Rejects malformed cursor identifiers.
fn search_after(body: &Value) -> Result<Option<&str>, String> {
    match body.get("after") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) if value.is_empty() => Ok(Some("")),
        Some(Value::String(value)) => {
            JobIdentityId::new(value).map_err(|e| e.to_string())?;
            Ok(Some(value.as_str()))
        }
        _ => Err("Invalid duplicate search cursor".into()),
    }
}

/// Decodes related versus all-jobs search scope from `body`.
fn search_all_jobs(body: &Value) -> Result<bool, String> {
    match body.get("all_jobs") {
        None | Some(Value::Bool(false)) => Ok(false),
        Some(Value::Bool(true)) => Ok(true),
        _ => Err("Invalid duplicate search scope".into()),
    }
}

/// Validates the original job and optional legacy page scope for collection
/// or cancellation. Stable receipts must supply the full normalized scope.
fn search_status_scope(
    body: &Value,
    required: bool,
) -> Result<Option<duplicate_search::Scope<'_>>, String> {
    if !required
        && ["job_id", "after", "all_jobs"]
            .iter()
            .all(|key| body.get(*key).is_none())
    {
        return Ok(None);
    }
    let job = body["job_id"]
        .as_str()
        .ok_or("Duplicate search status requires its original job")?;
    JobIdentityId::new(job).map_err(|e| e.to_string())?;
    if required && (body.get("after").is_none() || body.get("all_jobs").is_none()) {
        return Err("Duplicate search status requires its original page scope".into());
    }
    let after = body.get("after").map(|_| search_after(body)).transpose()?;
    let all_jobs = body
        .get("all_jobs")
        .map(|_| search_all_jobs(body))
        .transpose()?;
    Ok(Some(duplicate_search::Scope {
        job,
        after,
        all_jobs,
    }))
}

/// Starts or replays the exact search requested in `body` for saved jobs in
/// `ws`; an identical admission does not sample or assess candidates again.
/// # Errors
/// Reports malformed scope, unavailable candidates or occupied worker state.
fn start_search(ws: &Workspace, body: &Value) -> Result<Value, String> {
    let job =
        JobIdentityId::new(body["id"].as_str().ok_or("missing job")?).map_err(|e| e.to_string())?;
    let after = search_after(body)?;
    let all_jobs = search_all_jobs(body)?;
    let after = if all_jobs {
        Some(after.unwrap_or(""))
    } else {
        after
    };
    let stable = body.get("request_id").is_some();
    let task_id = form_admission_id(
        body,
        duplicate_search::ADMISSION_PREFIX,
        "Invalid duplicate search request ID",
    )?;
    if stable {
        let scope = duplicate_search::Scope {
            job: job.as_str(),
            after: Some(after),
            all_jobs: Some(all_jobs),
        };
        if let Some(receipt) = duplicate_search::replay_admission(&task_id, &scope)? {
            return Ok(receipt);
        }
    }
    let input = search_inputs_scope(ws, &job, after, all_jobs)?;
    if input.candidates.is_empty() && input.next_cursor.is_none() {
        return Err(if all_jobs {
            "No further unreviewed saved jobs were found"
        } else {
            "No unreviewed employer or requisition candidates were found"
        }
        .into());
    }
    let model = model_preferences::ModelSelection::configured(ws)?;
    duplicate_search::start(task_id.clone(), model, input)?;
    Ok(json!({"task_id":task_id}))
}

/// Collects the exact search in `body` and publishes its candidates once
/// after rebuilding the original input scope in `ws`.
/// # Errors
/// Rejects mismatched tasks and leaves unsaved results available on transient
/// workspace failures. Confirmed changed inputs become a failed result.
fn search_status(ws: &mut Workspace, body: &Value) -> Result<Value, String> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    let scope = search_status_scope(body, id.starts_with(duplicate_search::ADMISSION_PREFIX))?;
    let mut result = duplicate_search::poll_scoped(id, scope)?;
    if result["status"] == "complete" && result["saved"] != true {
        let job = JobIdentityId::new(result["job_id"].as_str().ok_or("missing job")?)
            .map_err(|e| e.to_string())?;
        let target_job = ws.job(&job).map_err(|e| e.to_string())?;
        let current = target_job
            .map(|target| {
                search_inputs_scope(
                    ws,
                    &job,
                    result["page_after"].as_str(),
                    result["all_jobs"] == true,
                )
                .map(|input| (target, input))
            })
            .transpose()?;
        if let Some((target_job, input)) =
            current.filter(|(_, input)| Some(input.digest.as_str()) == result["digest"].as_str())
        {
            let mut flagged = Vec::new();
            for item in result["matches"].as_array().ok_or("invalid results")? {
                let candidate = item["id"].as_str().ok_or("missing candidate")?;
                if !input.candidates.iter().any(|(id, _)| id == candidate) {
                    return Err("Candidate changed; search again".into());
                }
                let candidate_id = JobIdentityId::new(candidate).map_err(|e| e.to_string())?;
                let candidate_job = ws
                    .job(&candidate_id)
                    .map_err(|e| e.to_string())?
                    .ok_or("Candidate changed; search again")?;
                let comparison =
                    duplicate_search::saved_field_comparison(&target_job, &candidate_job);
                let reason = duplicate_search::candidate_reason(&comparison, item);
                flagged.push((candidate.to_owned(), reason));
            }
            let added = ws.add_ai_duplicates(&job, &flagged).map_err(|e| {
                format!("Could not save duplicate candidates; retry this search result: {e}")
            })?;
            result["added"] = json!(added);
            result["saved"] = json!(true);
        } else {
            result = json!({"status":"failed","error":"Listings or duplicate decisions changed; search again","job_id":result["job_id"],"page_after":result["page_after"],"all_jobs":result["all_jobs"]});
        }
    }
    if result["status"] != "running" {
        duplicate_search::complete(id, result.clone())?;
    }
    Ok(result)
}

/// Decodes the ordered saved job pair and optional review revision from `body`.
/// A stable admission or status requires the revision as well as both jobs.
/// # Errors
/// Rejects missing or invalid pair identities and revisions.
fn comparison_scope(
    body: &Value,
    required: bool,
) -> Result<Option<duplicate_compare::Scope<'_>>, String> {
    if !required
        && ["first", "second", "revision"]
            .iter()
            .all(|key| body.get(*key).is_none())
    {
        return Ok(None);
    }
    let first = body["first"].as_str().ok_or("missing first job")?;
    let second = body["second"].as_str().ok_or("missing second job")?;
    JobIdentityId::new(first).map_err(|e| e.to_string())?;
    JobIdentityId::new(second).map_err(|e| e.to_string())?;
    if first == second {
        return Err("Choose two different listings".into());
    }
    let revision = match body.get("revision") {
        Some(value) => Some(
            value
                .as_i64()
                .filter(|revision| *revision > 0)
                .ok_or("Refresh the duplicate pair before comparing")?,
        ),
        None if required => return Err("Refresh the duplicate pair before comparing".into()),
        None => None,
    };
    Ok(Some(duplicate_compare::Scope {
        first,
        second,
        revision,
    }))
}

/// Starts or replays the ordered comparison in `body` for the current pair in
/// `ws`. Returns a receipt without performing another inference on exact replay.
/// # Errors
/// Rejects stale revisions, changed request identity and unavailable worker state.
fn start_comparison(ws: &Workspace, body: &Value) -> Result<Value, String> {
    let stable = body.get("request_id").is_some();
    let scope = comparison_scope(body, stable)?.ok_or("missing first job")?;
    let task_id = form_admission_id(
        body,
        duplicate_compare::ADMISSION_PREFIX,
        "Invalid duplicate comparison request ID",
    )?;
    if stable {
        if let Some(receipt) = duplicate_compare::replay_admission(&task_id, &scope)? {
            return Ok(receipt);
        }
    }
    let first = JobIdentityId::new(scope.first).map_err(|e| e.to_string())?;
    let second = JobIdentityId::new(scope.second).map_err(|e| e.to_string())?;
    let input = compare_inputs(ws, &first, &second)?;
    if scope
        .revision
        .is_some_and(|revision| revision != input.pair_revision)
    {
        return Err("Duplicate pair changed; refresh and compare again".into());
    }
    let model = model_preferences::ModelSelection::configured(ws)?;
    duplicate_compare::start(task_id.clone(), model, input)?;
    Ok(json!({"task_id":task_id}))
}

/// Collects the comparison in `body` after matching its original scope and
/// rechecking the full saved listing digest and review revision in `ws`.
/// # Errors
/// Rejects unknown or mismatched receipts; changed inputs become a failed result.
fn compare_status(ws: &Workspace, body: &Value) -> Result<Value, String> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    let scope = comparison_scope(body, id.starts_with(duplicate_compare::ADMISSION_PREFIX))?;
    let mut result = duplicate_compare::poll_scoped(id, scope)?;
    if result["status"] == "complete" {
        let first = result["first_id"]
            .as_str()
            .and_then(|s| JobIdentityId::new(s).ok());
        let second = result["second_id"]
            .as_str()
            .and_then(|s| JobIdentityId::new(s).ok());
        let current = first
            .zip(second)
            .and_then(|(first, second)| compare_inputs(ws, &first, &second).ok());
        if current.as_ref().map(|input| input.digest.as_str()) != result["digest"].as_str() {
            result = json!({"status":"failed","error":"The listings or duplicate decision changed; compare again","first_id":result["first_id"],"second_id":result["second_id"],"pair_revision":result["pair_revision"]});
        }
    }
    if result["status"] != "running" {
        result = duplicate_compare::complete(id, result)?;
    }
    Ok(result)
}

fn decide(ws: &mut Workspace, body: &Value) -> Result<Value, String> {
    let first = JobIdentityId::new(body["keep_or_first"].as_str().ok_or("missing job")?)
        .map_err(|e| e.to_string())?;
    let second = JobIdentityId::new(body["other"].as_str().ok_or("missing other job")?)
        .map_err(|e| e.to_string())?;
    let same = body["same"].as_bool().ok_or("missing decision")?;
    let revision = body["revision"]
        .as_i64()
        .filter(|revision| *revision > 0)
        .ok_or("Refresh the duplicate pair before deciding")?;
    if !ws
        .decide_duplicate_at_revision(&first, &second, same, revision)
        .map_err(|e| e.to_string())?
    {
        return Err(
            "Duplicate pair changed or was already decided; refresh and review it again".into(),
        );
    }
    Ok(json!({"ok":true}))
}

/// Returns bounded listing samples, truncation indicators and a digest bound to both full listing
/// contexts and the pending pair revision.
///
/// # Errors
/// Reports identical jobs, missing pending pair or listings, or workspace errors.
pub(super) fn compare_inputs(
    ws: &Workspace,
    first: &JobIdentityId,
    second: &JobIdentityId,
) -> Result<duplicate_compare::Inputs, String> {
    if first == second {
        return Err("Choose two different listings".into());
    }
    // A feed refresh can change publisher identity without changing either
    // title. Read the relationship, revision and both descriptions together.
    ws.read_snapshot(|snapshot| comparison_snapshot(snapshot, first, second))
        .map_err(|error| error.to_string())
}

fn comparison_snapshot(
    ws: &Workspace,
    first: &JobIdentityId,
    second: &JobIdentityId,
) -> Result<duplicate_compare::Inputs, crate::request_error::RequestError> {
    let pair = ws
        .pending_duplicate_review(first, second)?
        .ok_or("This pair is no longer awaiting duplicate review")?;
    let pair_revision = pair.revision;
    let publisher_relationship = pair.publisher_relationship;
    let listing = |id: &JobIdentityId| -> Result<_, crate::request_error::RequestError> {
        let job = ws.job(id)?.ok_or("Job no longer exists")?;
        let description = ws.job_description(id)?.unwrap_or_default();
        let full = format!(
            "Title: {}\nEmployer: {}\nLocation: {}\nRequisition: {}\nPosted: {}\nDescription: {}",
            job.title,
            job.employer,
            job.location,
            job.requisition_id.unwrap_or_default(),
            job.posted_at.unwrap_or_default(),
            description
        );
        let full_digest = Sha256Digest::of(
            &json!({"text":full,"url":job.canonical_url,"remote":job.remote,"source":job.source})
                .to_string(),
        )
        .as_str()
        .to_owned();
        // A comparison has just two listings. Keep the whole ordinary
        // posting rather than reusing the short multi-result search budget.
        // Count JSON escaping and keep omissions visible on oversized input.
        let sample =
            duplicate_search::bounded_listing_sample(&full, 32_000, [14_000, 8_000, 9_800]);
        let truncated = sample != full;
        Ok((sample, full_digest, truncated))
    };
    let (first_text, first_digest, first_truncated) = listing(first)?;
    let (second_text, second_digest, second_truncated) = listing(second)?;
    let digest = Sha256Digest::of(
        &json!({"first":first_digest,"second":second_digest,"pair_revision":pair_revision,"publisher_relationship":publisher_relationship})
            .to_string(),
    )
    .as_str()
    .to_owned();
    Ok(duplicate_compare::Inputs {
        pair_revision,
        publisher_relationship,
        first_id: first.as_str().to_owned(),
        second_id: second.as_str().to_owned(),
        first: first_text,
        second: second_text,
        digest,
        first_truncated,
        second_truncated,
    })
}

#[cfg(test)]
pub(super) fn search_inputs(
    ws: &Workspace,
    id: &JobIdentityId,
) -> Result<duplicate_search::Inputs, String> {
    search_page_inputs(ws, id, None)
}
#[cfg(test)]
pub(super) fn search_page_inputs(
    ws: &Workspace,
    id: &JobIdentityId,
    after: Option<&str>,
) -> Result<duplicate_search::Inputs, String> {
    search_inputs_scope(ws, id, after, false)
}
/// Returns bounded duplicate-search inputs for the saved job, neighbor or all-job scope and
/// optional page cursor, including coverage and source digests. An absent cursor differs from an
/// empty first-page cursor.
///
/// # Errors
/// Reports missing listing, incomplete neighbor index or workspace read failure.
pub(super) fn search_inputs_scope(
    ws: &Workspace,
    id: &JobIdentityId,
    after: Option<&str>,
    all_jobs: bool,
) -> Result<duplicate_search::Inputs, String> {
    if !all_jobs && ws.duplicate_index_pending().map_err(|e| e.to_string())? {
        return Err(
            "Older jobs are still being indexed; try duplicate search after indexing finishes"
                .into(),
        );
    }
    let listing = |job: &waypoint_store::StoredJob| -> Result<(String, String, bool), String> {
        let description = ws
            .job_description(&job.id)
            .map_err(|e| e.to_string())?
            .unwrap_or_default();
        let full = format!(
            "Title: {}\nEmployer: {}\nLocation: {}\nRequisition: {}\nDescription: {}",
            job.title,
            job.employer,
            job.location,
            job.requisition_id.as_deref().unwrap_or(""),
            description
        );
        let short = duplicate_search::sample_listing(&full);
        let shortened = short != full;
        Ok((
            short,
            Sha256Digest::of(
                &json!({"text":full,"url":job.canonical_url,"remote":job.remote}).to_string(),
            )
            .as_str()
            .to_owned(),
            shortened,
        ))
    };
    let job = ws
        .job(id)
        .map_err(|e| e.to_string())?
        .ok_or("Job not found")?;
    let (target, target_digest, target_shortened) = listing(&job)?;
    let (neighbors, truncated, next_cursor) = if all_jobs {
        let (neighbors, next) = ws
            .duplicate_all_jobs_page(id, after.unwrap_or(""))
            .map_err(|e| e.to_string())?;
        (neighbors, next.is_some(), next)
    } else if let Some(after) = after {
        let (neighbors, next) = ws
            .duplicate_neighbors_page(id, after)
            .map_err(|e| e.to_string())?;
        (neighbors, next.is_some(), next)
    } else {
        let (neighbors, truncated) = ws.duplicate_neighbors(id).map_err(|e| e.to_string())?;
        (neighbors, truncated, None)
    };
    let mut candidates = Vec::with_capacity(neighbors.len());
    let mut source_digests = Vec::with_capacity(neighbors.len());
    let mut source_texts_shortened = usize::from(target_shortened);
    for job in neighbors {
        let (text, digest, shortened) = listing(&job)?;
        source_texts_shortened += usize::from(shortened);
        source_digests.push((job.id.as_str().to_owned(), digest));
        candidates.push((job.id.as_str().to_owned(), text));
    }
    let digest = Sha256Digest::of(
        &json!({"target":target,"target_digest":target_digest,"candidates":candidates,"source_digests":source_digests,"truncated":truncated,"all_jobs":all_jobs,"page_after":after,"next_cursor":next_cursor}).to_string(),
    )
    .as_str()
    .to_owned();
    Ok(duplicate_search::Inputs {
        job_id: id.as_str().to_owned(),
        target,
        candidates,
        digest,
        truncated,
        source_texts_shortened,
        all_jobs,
        page_after: after.map(str::to_owned),
        next_cursor,
    })
}

#[cfg(test)]
mod pair_evidence_tests {
    use super::*;
    use waypoint_domain::ApplicationState;

    #[test]
    fn recycled_and_syndicated_pair_dates_remain_review_evidence_after_reopen() {
        // The relationship labels are authored inputs, not classifications
        // inferred from the product's duplicate proposal or date fields.
        let cases = [
            (
                "recycled",
                false,
                "ashby",
                "ashby",
                "SAME-REQ",
                "SAME-REQ",
                "1704067200",
                "1711929600",
            ),
            (
                "syndicated",
                true,
                "ashby",
                "lever",
                "ASHBY-REQ",
                "LEVER-REQ",
                "1704067200",
                "1704153600",
            ),
            (
                "cross-board-collision",
                false,
                "jobicy",
                "ashby",
                "SHARED-REQ",
                "SHARED-REQ",
                "1704067200",
                "1704067200",
            ),
            (
                "date-correction",
                true,
                "lever",
                "lever",
                "SAME-REQ",
                "SAME-REQ",
                "1704067200",
                "1704153600",
            ),
        ];
        let directory = tempfile::tempdir().unwrap();
        let mut ws = Workspace::open(directory.path()).unwrap();
        let mut decisions = Vec::new();
        for (
            case,
            same,
            first_source,
            second_source,
            first_req,
            second_req,
            first_posted,
            second_posted,
        ) in cases
        {
            let first = JobIdentityId::new(format!("{case}-first")).unwrap();
            let second = JobIdentityId::new(format!("{case}-second")).unwrap();
            for (id, source, req, posted, suffix) in [
                (&first, first_source, first_req, first_posted, "first"),
                (&second, second_source, second_req, second_posted, "second"),
            ] {
                ws.import_job(StoredJob {
                    id: id.clone(),
                    title: "Fictional calibration engineer".into(),
                    employer: match case {
                        "recycled" => "Asterfield",
                        "syndicated" => "Birchvale",
                        "cross-board-collision" => "Cedarworks",
                        _ => "Dunewood",
                    }
                    .into(),
                    location: "Fixture city".into(),
                    state: ApplicationState::Shortlisted,
                    canonical_url: Some(format!("https://example.invalid/{case}/{suffix}")),
                    content_hash: None,
                    first_seen: Some("1714521600".into()),
                    last_seen: Some("1714608000".into()),
                    remote: false,
                    source: source.into(),
                    requisition_id: Some(req.into()),
                    posted_at: Some(posted.into()),
                })
                .unwrap();
            }
            let selected = Route::SelectPair
                .execute(
                    &mut ws,
                    &json!({"id":first.as_str(),"other":second.as_str()}),
                )
                .unwrap();
            assert_eq!(selected["pair"]["status"], "pending");
            let revision = selected["pair"]["revision"].as_i64().unwrap();
            let other = &selected["pair"]["other"];
            assert_eq!(other["source"], second_source);
            assert_eq!(other["posted_at"], second_posted);
            assert_eq!(other["first_seen"], "1714521600");
            assert_eq!(other["last_seen"], "1714608000");
            let reversed = Route::SelectPair
                .execute(
                    &mut ws,
                    &json!({"id":second.as_str(),"other":first.as_str()}),
                )
                .unwrap();
            assert_eq!(reversed["pair"]["revision"], revision);
            assert_eq!(reversed["pair"]["other"]["posted_at"], first_posted);
            assert_eq!(
                ws.pending_duplicate_pair_revision(&first, &second).unwrap(),
                Some(revision)
            );
            Route::Decide.execute(&mut ws,&json!({"keep_or_first":first.as_str(),"other":second.as_str(),"same":same,"revision":revision})).unwrap();
            assert_eq!(
                ws.pending_duplicate_pair_revision(&first, &second).unwrap(),
                None
            );
            assert!(!ws.has_duplicate_hold(&first).unwrap());
            assert_eq!(ws.has_duplicate_hold(&second).unwrap(), same);
            decisions.push((first, second, same, second_source, second_posted));
        }
        drop(ws);
        let mut ws = Workspace::open(directory.path()).unwrap();
        for (first, second, same, source, posted) in decisions {
            let restored = Route::SelectPair
                .execute(
                    &mut ws,
                    &json!({"id":first.as_str(),"other":second.as_str()}),
                )
                .unwrap();
            assert_eq!(
                restored["pair"]["status"],
                if same { "same" } else { "different" }
            );
            assert_eq!(restored["pair"]["other"]["source"], source);
            assert_eq!(restored["pair"]["other"]["posted_at"], posted);
            assert!(!ws.has_duplicate_hold(&first).unwrap());
            assert_eq!(ws.has_duplicate_hold(&second).unwrap(), same);
        }
    }
}
