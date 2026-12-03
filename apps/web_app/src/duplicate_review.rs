//! Duplicate-review commands and their bindings to current saved listings.
use crate::{answer_task, duplicate_compare, duplicate_search, model_preferences, random_id};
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

    pub(super) fn execute(self, ws: &mut Workspace, body: &Value) -> Result<Value, String> {
        match self {
            Self::SearchPending => duplicate_search::pending(),
            Self::SearchCancel => {
                let id = body["task_id"].as_str().ok_or("missing task id")?;
                Ok(json!({"requested":duplicate_search::cancel(id)?}))
            }
            Self::SearchStart => start_search(ws, body),
            Self::SearchStatus => search_status(ws, body),
            Self::CompareStart => {
                let first = JobIdentityId::new(body["first"].as_str().ok_or("missing first job")?)
                    .map_err(|e| e.to_string())?;
                let second =
                    JobIdentityId::new(body["second"].as_str().ok_or("missing second job")?)
                        .map_err(|e| e.to_string())?;
                let input = compare_inputs(ws, &first, &second)?;
                let model = model_preferences::ModelSelection::configured(ws)?;
                let task_id = random_id()?;
                duplicate_compare::start(task_id.clone(), model, input)?;
                Ok(json!({"task_id":task_id}))
            }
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
                Ok(json!({ "pair": PresentedPair { pair, other: Some(other.into()) } }))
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
        }
    }
}

#[derive(Serialize)]
pub(crate) struct PresentedPair {
    #[serde(flatten)]
    pair: PossibleDuplicate,
    other: Option<Counterpart>,
}

impl PresentedPair {
    pub(crate) fn from_saved(
        ws: &Workspace,
        current: &JobIdentityId,
        pair: PossibleDuplicate,
    ) -> Result<Self, crate::request_error::RequestError> {
        let counterpart = if pair.job_a == current.as_str() {
            &pair.job_b
        } else {
            &pair.job_a
        };
        let other_id = JobIdentityId::new(counterpart).map_err(|error| error.to_string())?;
        let other = ws.job(&other_id)?.map(Counterpart::from);
        Ok(Self { pair, other })
    }
}

fn start_search(ws: &Workspace, body: &Value) -> Result<Value, String> {
    let job =
        JobIdentityId::new(body["id"].as_str().ok_or("missing job")?).map_err(|e| e.to_string())?;
    let after = match body.get("after") {
        None | Some(Value::Null) => None,
        Some(Value::String(value)) if value.is_empty() => Some(""),
        Some(Value::String(value)) => {
            JobIdentityId::new(value).map_err(|e| e.to_string())?;
            Some(value.as_str())
        }
        _ => return Err("Invalid duplicate search cursor".into()),
    };
    let all_jobs = match body.get("all_jobs") {
        None | Some(Value::Bool(false)) => false,
        Some(Value::Bool(true)) => true,
        _ => return Err("Invalid duplicate search scope".into()),
    };
    let after = if all_jobs {
        Some(after.unwrap_or(""))
    } else {
        after
    };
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
    let task_id = random_id()?;
    duplicate_search::start(task_id.clone(), model, input)?;
    Ok(json!({"task_id":task_id}))
}

fn search_status(ws: &mut Workspace, body: &Value) -> Result<Value, String> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    let mut result = duplicate_search::poll(id)?;
    if result["status"] == "complete" && result["saved"] != true {
        let job = JobIdentityId::new(result["job_id"].as_str().ok_or("missing job")?)
            .map_err(|e| e.to_string())?;
        let input = search_inputs_scope(
            ws,
            &job,
            result["page_after"].as_str(),
            result["all_jobs"] == true,
        )?;
        if Some(input.digest.as_str()) != result["digest"].as_str() {
            result = json!({"status":"failed","error":"Listings or duplicate decisions changed; search again"});
        } else {
            let mut flagged = Vec::new();
            let target_job = ws
                .job(&job)
                .map_err(|e| e.to_string())?
                .ok_or("Job changed; search again")?;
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
        }
    }
    if result["status"] != "running" {
        duplicate_search::complete(id, result.clone())?;
    }
    Ok(result)
}

fn compare_status(ws: &Workspace, body: &Value) -> Result<Value, String> {
    let id = body["task_id"].as_str().ok_or("missing task id")?;
    let mut result = duplicate_compare::poll(id)?;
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
            result = json!({"status":"failed","error":"The listings or duplicate decision changed; compare again"});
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

pub(super) fn compare_inputs(
    ws: &Workspace,
    first: &JobIdentityId,
    second: &JobIdentityId,
) -> Result<duplicate_compare::Inputs, String> {
    if first == second {
        return Err("Choose two different listings".into());
    }
    if !ws
        .pending_duplicate_pair(first, second)
        .map_err(|e| e.to_string())?
    {
        return Err("This pair is no longer awaiting duplicate review".into());
    }
    let listing = |id: &JobIdentityId| -> Result<(String, String, bool), String> {
        let job = ws
            .job(id)
            .map_err(|e| e.to_string())?
            .ok_or("Job no longer exists")?;
        let description = ws
            .job_description(id)
            .map_err(|e| e.to_string())?
            .unwrap_or_default();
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
            &json!({"text":full,"url":job.canonical_url,"remote":job.remote}).to_string(),
        )
        .as_str()
        .to_owned();
        // Keep both descriptions and the response within the local model's
        // bounded context; count JSON escaping and preserve UTF-8 boundaries.
        let truncated = answer_task::json_prefix(&full, 2600).len() < full.len();
        let sample = duplicate_search::bounded_listing_sample(&full, 2600, [1100, 600, 700]);
        Ok((sample, full_digest, truncated))
    };
    let (first_text, first_digest, first_truncated) = listing(first)?;
    let (second_text, second_digest, second_truncated) = listing(second)?;
    let digest =
        Sha256Digest::of(&json!({"first":first_digest,"second":second_digest}).to_string())
            .as_str()
            .to_owned();
    Ok(duplicate_compare::Inputs {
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
