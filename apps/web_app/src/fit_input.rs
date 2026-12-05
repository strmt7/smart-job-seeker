//! Saved job, candidate and source evidence inputs for local assessments and proposals.

use crate::{campaign_constraints, fit_task, request_error};
use serde_json::{json, Value};
use waypoint_domain::{JobIdentityId, Sha256Digest};
use waypoint_workspace::Workspace;

/// Combines saved campaign constraints and optional free-text instructions.
/// Returns the ordered instruction text, or an error for invalid constraints.
pub(crate) fn profile_fit_instructions(profile: &Value) -> Result<String, String> {
    let constraints = campaign_constraints(profile)?;
    let mut parts = Vec::new();
    if constraints.remote_only {
        parts.push("Remote work is required.".to_owned());
    }
    if !constraints.locations.is_empty() {
        parts.push(format!(
            "Allowed job locations (any one): {}.",
            constraints.locations.join("; ")
        ));
    }
    if let Some(text) = profile["instructions"]
        .as_str()
        .filter(|text| !text.trim().is_empty())
    {
        parts.push(text.to_owned());
    }
    Ok(parts.join("\n"))
}

/// Returns selected facts, bounded instructions, the listing excerpt and its
/// legacy digest for `job_id`. A missing job or unreadable source returns an error.
#[cfg(test)]
pub(crate) fn fit_inputs(
    ws: &Workspace,
    job_id: &JobIdentityId,
) -> Result<(Vec<String>, String, String, String), String> {
    let (facts, instructions) = fit_candidate_context(ws)?;
    let (facts, listing, digest) = fit_listing_digest(ws, job_id, &facts, &instructions)?;
    Ok((facts, instructions, listing, digest))
}

/// Candidate and listing inputs evaluated together for one saved assessment.
pub(crate) struct FitAssessmentInputs {
    pub(crate) pool: fit_task::FactPool,
    pub(crate) instructions: String,
    pub(crate) listing: FitListingRead,
    pub(crate) digest: String,
}

struct SavedFitInputs {
    facts: Vec<String>,
    full_instructions: String,
    facts_digest: String,
    listing: FitListingFields,
    coverage: Option<(usize, usize)>,
}

/// Reads the candidate and saved `job_id` in one SQLite snapshot. Returns
/// the bounded model inputs, citation source and the digest used for freshness.
/// The digest includes active facts omitted from the model's evidence pool.
///
/// # Errors
/// Returns an error if the job is missing or the workspace inputs cannot be read.
pub(crate) fn fit_assessment_inputs(
    ws: &Workspace,
    job_id: &JobIdentityId,
) -> Result<FitAssessmentInputs, request_error::RequestError> {
    Ok(read_fit_assessment_inputs(ws, job_id, false)?.0)
}

/// Captures all inputs for `job_id` and optional source coverage in one
/// workspace snapshot. Set `include_coverage` when collecting a new assessment.
/// Returns the model inputs and, when requested, the coverage for those inputs.
///
/// # Errors
/// Returns an error when the listing, profile or reviewed facts cannot be read.
pub(crate) fn read_fit_assessment_inputs(
    ws: &Workspace,
    job_id: &JobIdentityId,
    include_coverage: bool,
) -> Result<(FitAssessmentInputs, Option<Value>), request_error::RequestError> {
    let saved = ws.read_snapshot(|ws| capture_fit_inputs(ws, job_id, include_coverage))?;
    project_fit_inputs(saved)
}

/// Builds the inputs for `job_id` inside the caller's existing workspace
/// snapshot or writer reservation. Returns source coverage when requested.
///
/// # Errors
/// Returns an error when the listing, profile or reviewed facts cannot be read.
pub(crate) fn fit_assessment_inputs_in_snapshot(
    ws: &Workspace,
    job_id: &JobIdentityId,
    include_coverage: bool,
) -> Result<(FitAssessmentInputs, Option<Value>), request_error::RequestError> {
    project_fit_inputs(capture_fit_inputs(ws, job_id, include_coverage)?)
}

fn capture_fit_inputs(
    ws: &Workspace,
    job_id: &JobIdentityId,
    include_coverage: bool,
) -> Result<SavedFitInputs, request_error::RequestError> {
    let facts = fit_reviewed_facts(ws).map_err(|error| error.to_string())?;
    let full_instructions = load_fit_instructions(ws)?;
    let facts_digest = ws
        .active_facts_digest()
        .map_err(|error| error.to_string())?;
    let listing = FitListingRead::saved_fields(ws, job_id)?;
    let coverage = include_coverage
        .then(|| ws.reviewed_fact_coverage(1000))
        .transpose()?;
    Ok(SavedFitInputs {
        facts,
        full_instructions,
        facts_digest,
        listing,
        coverage,
    })
}

fn project_fit_inputs(
    saved: SavedFitInputs,
) -> Result<(FitAssessmentInputs, Option<Value>), request_error::RequestError> {
    let SavedFitInputs {
        facts,
        full_instructions,
        facts_digest,
        listing,
        coverage,
    } = saved;
    let instructions = full_instructions.chars().take(2000).collect::<String>();
    let listing = FitListingRead::from_saved(listing);
    let coverage =
        coverage.map(|counts| listing.coverage(&instructions, &full_instructions, counts));
    let (pool, digest) =
        listing.digest(&facts, &instructions, &full_instructions, &facts_digest)?;
    let distinct = facts.iter().collect::<std::collections::HashSet<_>>().len();
    let pool = fit_task::FactPool {
        facts: pool,
        available: facts.len(),
        duplicate_texts: facts.len() - distinct,
    };
    Ok((
        FitAssessmentInputs {
            pool,
            instructions,
            listing,
            digest,
        },
        coverage,
    ))
}

pub(crate) struct FitListingFields {
    job: waypoint_store::StoredJob,
    pub(crate) description: String,
    remote: Option<bool>,
}

pub(crate) struct FitListingRead {
    job: waypoint_store::StoredJob,
    description: String,
    remote: Option<bool>,
    header_omitted: bool,
    pub(crate) excerpt: String,
    pub(crate) used_chars: usize,
    total_chars: usize,
}

// Serde emits these fields in declaration order. Preserve the v77 key order
// when the complete header is already present in the excerpt.
#[derive(serde::Serialize)]
struct FitDigestInputs<'a> {
    active_facts_digest: &'a str,
    facts: &'a [String],
    full_description: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    full_header: Option<FitDigestHeader<'a>>,
    full_instructions: &'a str,
    instructions: &'a str,
    listing: &'a str,
    pool: &'a [String],
    role: FitDigestRole<'a>,
    scoring_version: &'static str,
}

#[derive(serde::Serialize)]
struct FitDigestHeader<'a> {
    employer: &'a str,
    location: &'a str,
    remote: Option<bool>,
    title: &'a str,
}

impl<'a> FitDigestHeader<'a> {
    fn new(job: &'a waypoint_store::StoredJob, remote: Option<bool>) -> Self {
        Self {
            employer: &job.employer,
            location: &job.location,
            remote,
            title: &job.title,
        }
    }
}

#[derive(serde::Serialize)]
struct FitDigestRole<'a> {
    requisition: Option<&'a str>,
    source: &'a str,
    url: Option<&'a str>,
}

impl FitListingRead {
    /// Opens the saved listing for `job_id` and computes its bounded excerpt.
    /// A missing role or unavailable listing returns an error.
    pub(crate) fn load(ws: &Workspace, job_id: &JobIdentityId) -> Result<Self, String> {
        Ok(Self::from_saved(Self::saved_fields(ws, job_id)?))
    }

    /// Reads the saved fields needed to compare and cite the listing for `job_id`.
    pub(crate) fn saved_fields(
        ws: &Workspace,
        job_id: &JobIdentityId,
    ) -> Result<FitListingFields, String> {
        let job = ws
            .job(job_id)
            .map_err(|error| error.to_string())?
            .ok_or("Job not found")?;
        let description = ws
            .job_description(job_id)
            .map_err(|error| error.to_string())?
            .unwrap_or_default();
        let remote = ws
            .job_remote_status(job_id)
            .map_err(|error| error.to_string())?;
        Ok(FitListingFields {
            job,
            description,
            remote,
        })
    }

    /// Samples a bounded model excerpt from the already captured `fields`.
    pub(crate) fn from_saved(fields: FitListingFields) -> Self {
        let FitListingFields {
            job,
            description,
            remote,
        } = fields;
        let full = fit_listing_text(&job, &description, remote);
        let total_chars = full.chars().count();
        let header_omitted = listing_omits_header(&full, &description, total_chars);
        let (excerpt, used_chars) = fit_listing_excerpt_counted(&full, total_chars);
        Self {
            job,
            description,
            remote,
            header_omitted,
            excerpt,
            used_chars,
            total_chars,
        }
    }

    /// Returns exact source text for citation checks when it fits in 1 MiB.
    pub(crate) fn verification_text(&self) -> Option<String> {
        let source_bytes = [
            self.job.title.len(),
            self.job.employer.len(),
            self.job.location.len(),
            self.description.len(),
            "Title: \nEmployer: \nLocation: \nDescription: ".len(),
        ]
        .into_iter()
        .try_fold(0usize, usize::checked_add)?;
        (source_bytes <= 1_048_576).then(|| {
            format!(
                "Title: {}\nEmployer: {}\nLocation: {}\nDescription: {}",
                self.job.title, self.job.employer, self.job.location, self.description
            )
        })
    }

    /// Returns the selected qualification pool and freshness digest for this listing.
    /// The digest binds the reviewed `facts`, active `facts_digest`, bounded
    /// `instructions` and their complete source in `full_instructions`.
    /// When sampling omits part of the role header, also binds its exact fields.
    /// Returns an error if the digest inputs cannot be serialized.
    pub(crate) fn digest(
        &self,
        facts: &[String],
        instructions: &str,
        full_instructions: &str,
        facts_digest: &str,
    ) -> Result<(Vec<String>, String), String> {
        let pool = fit_semantic_pool(facts, &self.excerpt);
        let inputs = FitDigestInputs {
            active_facts_digest: facts_digest,
            facts,
            full_description: &self.description,
            full_header: self
                .header_omitted
                .then_some(FitDigestHeader::new(&self.job, self.remote)),
            full_instructions,
            instructions,
            listing: &self.excerpt,
            pool: &pool,
            role: FitDigestRole {
                requisition: self.job.requisition_id.as_deref(),
                source: &self.job.source,
                url: self.job.canonical_url.as_deref(),
            },
            scoring_version: if self.header_omitted {
                "criteria-v2-semantic-pool-v78"
            } else {
                "criteria-v2-semantic-pool-v77"
            },
        };
        let bytes = serde_json::to_string(&inputs).map_err(|error| error.to_string())?;
        Ok((pool, Sha256Digest::of(&bytes).as_str().to_owned()))
    }

    /// Describes this captured listing and how much of the candidate input was used.
    /// `instructions` is the model excerpt and `full_instructions` is its source.
    /// The two counts are the number of reviewed facts and how many exceeded the
    /// per-fact limit. Returns the coverage stored with an assessment.
    pub(crate) fn coverage(
        &self,
        instructions: &str,
        full_instructions: &str,
        (reviewed_total, oversized): (usize, usize),
    ) -> Value {
        let eligible = reviewed_total.saturating_sub(oversized);
        let bounded = eligible.min(500);
        let sampling = if self.used_chars < self.total_chars {
            "evenly_spaced"
        } else {
            "complete"
        };
        json!({
            "listing_used_chars":self.used_chars,"listing_total_chars":self.total_chars,"listing_sampling":sampling,
            "description_present":!self.description.trim().is_empty(),
            "instructions_used_chars":instructions.chars().count(),"instructions_total_chars":full_instructions.chars().count(),
            "reviewed_facts_total":reviewed_total,"reviewed_facts_bounded":bounded,"reviewed_facts_oversized":oversized,
            "reviewed_facts_over_limit":eligible.saturating_sub(bounded)
        })
    }
}

#[cfg(test)]
pub(crate) fn fit_assessment_digest(
    ws: &Workspace,
    job_id: &JobIdentityId,
    facts: &[String],
    instructions: &str,
    facts_digest: &str,
) -> Result<(Vec<String>, String, String), String> {
    let source = FitListingRead::load(ws, job_id)?;
    let full_instructions = load_fit_instructions(ws)?;
    let (pool, digest) = source.digest(facts, instructions, &full_instructions, facts_digest)?;
    Ok((pool, source.excerpt, digest))
}

/// Returns the advisory wording for the optional structured remote flag, distinguishing unknown
/// from false without inferring eligible locations.
pub(crate) fn fit_remote_status_text(status: Option<bool>) -> &'static str {
    match status {
        Some(true) => "Source indicates remote work; eligible locations are not established by this flag",
        Some(false) => "Structured remote flag is false; some remote work may still be possible in a hybrid arrangement, which this flag does not confirm or exclude",
        None => "Remote status is not established by structured source data",
    }
}

/// Keep strong lexical candidates, then sample across the bounded inventory
/// so the model can identify semantic relationships without a word match.
pub(crate) fn fit_semantic_pool(facts: &[String], listing: &str) -> Vec<String> {
    let mut pool = select_fit_facts(facts, listing);
    if facts.len() <= 20 {
        return pool;
    }
    for i in 0..40 {
        let index = i * (facts.len() - 1) / 39;
        if let Some(fact) = facts.get(index) {
            if !pool.contains(fact) {
                pool.push(fact.clone());
            }
        }
    }
    pool
}

/// Reads up to 500 reviewed qualification texts of at most 1,000 bytes
/// from `ws`, newest profile revision first and ties by claim ID. Returns a
/// storage error if the facts cannot be read.
pub(crate) fn fit_reviewed_facts(
    ws: &Workspace,
) -> Result<Vec<String>, waypoint_workspace::WorkspaceError> {
    Ok(ws
        .reviewed_facts_bounded(500, 1000)?
        .into_iter()
        .map(|fact| fact.text)
        .collect())
}

/// Reads the saved candidate profile in `ws`, or an empty profile before setup.
/// Returns an error when the stored profile cannot be read or decoded.
pub(crate) fn load_fit_profile(ws: &Workspace) -> Result<Value, request_error::RequestError> {
    match ws.candidate_profile()? {
        Some(text) => serde_json::from_str(&text).map_err(|_| "stored profile is invalid".into()),
        None => Ok(json!({})),
    }
}

/// Reads the full assessment instructions from the saved profile in `ws`.
/// Returns an error for an unreadable profile or invalid campaign constraints.
pub(crate) fn load_fit_instructions(ws: &Workspace) -> Result<String, String> {
    profile_fit_instructions(&load_fit_profile(ws)?)
}

/// Returns the reviewed facts and first 2,000 instruction characters from `ws`.
/// Returns an error if either input cannot be read.
pub(crate) fn fit_candidate_context(ws: &Workspace) -> Result<(Vec<String>, String), String> {
    let facts = fit_reviewed_facts(ws).map_err(|error| error.to_string())?;
    let instructions = load_fit_instructions(ws)?.chars().take(2000).collect();
    Ok((facts, instructions))
}

const FIT_LISTING_LIMIT: usize = 8000;
const FIT_LISTING_EDGE: usize = 1600;
pub(crate) const FIT_LISTING_GAP: &str = "\n[Listing text omitted; inspect the full original.]\n";

/// Checks whether sampling `full`, formatted with `description` at its end,
/// omits part of the role header. `total` is the full character count.
fn listing_omits_header(full: &str, description: &str, total: usize) -> bool {
    total > FIT_LISTING_LIMIT
        && full[..full.len() - description.len()]
            .chars()
            .nth(FIT_LISTING_EDGE)
            .is_some()
}

/// Sample four evenly spaced passages without presenting gaps as source text.
pub(crate) fn fit_listing_excerpt(full: &str) -> (String, usize) {
    fit_listing_excerpt_counted(full, full.chars().count())
}

/// Samples the complete text using its already measured character `total`.
/// Returns the excerpt and the number of source characters it contains.
fn fit_listing_excerpt_counted(full: &str, total: usize) -> (String, usize) {
    const GAP: &str = FIT_LISTING_GAP;
    if total <= FIT_LISTING_LIMIT {
        return (full.to_owned(), total);
    }
    let edge = FIT_LISTING_EDGE;
    let middle_budget = FIT_LISTING_LIMIT - 2 * edge - 3 * GAP.chars().count();
    let first_middle = middle_budget / 2;
    let second_middle = middle_budget - first_middle;
    let used = 2 * edge + middle_budget;
    let omitted = total - used;
    let gap = omitted / 3;
    let first_start = edge + gap;
    let second_start = first_start + first_middle + gap;
    let mut ranges = [
        (0, edge),
        (first_start, first_start + first_middle),
        (second_start, second_start + second_middle),
        (total - edge, total),
    ];
    if total != full.len() {
        // The ranges are disjoint and ordered. Convert character positions
        // to UTF-8 byte positions by advancing one iterator through the text.
        let mut remaining = full.chars();
        let mut consumed = 0;
        for (start, end) in &mut ranges {
            let skip = *start - consumed;
            let length = *end - *start;
            consumed = *end;
            if skip > 0 {
                let _ = remaining.nth(skip - 1);
            }
            *start = full.len() - remaining.as_str().len();
            let _ = remaining.nth(length - 1);
            *end = full.len() - remaining.as_str().len();
        }
    }
    (ranges.map(|(start, end)| &full[start..end]).join(GAP), used)
}

/// Loads the complete saved listing and structured remote evidence for `job_id`.
/// Returns an error for an absent role or unreadable listing.
#[cfg(test)]
pub(crate) fn full_job_listing(ws: &Workspace, job_id: &JobIdentityId) -> Result<String, String> {
    let job = ws
        .job(job_id)
        .map_err(|e| e.to_string())?
        .ok_or("Job not found")?;
    stored_job_listing(ws, &job).map_err(|error| error.to_string())
}

/// Formats an already loaded `job` with its exact description and structured
/// remote status from `ws`. Returns a storage error if either read fails.
pub(crate) fn stored_job_listing(
    ws: &Workspace,
    job: &waypoint_store::StoredJob,
) -> Result<String, waypoint_workspace::WorkspaceError> {
    let description = ws.job_description(&job.id)?.unwrap_or_default();
    let remote = ws.job_remote_status(&job.id)?;
    Ok(fit_listing_text(job, &description, remote))
}

/// Formats the saved fields and `description` for `job` with its structured
/// `remote` evidence. An absent remote flag remains unknown in the resulting text.
pub(crate) fn fit_listing_text(
    job: &waypoint_store::StoredJob,
    description: &str,
    remote: Option<bool>,
) -> String {
    format!(
        "Title: {}\nEmployer: {}\nLocation: {}\nRemote status: {}\nDescription: {}",
        job.title,
        job.employer,
        job.location,
        fit_remote_status_text(remote),
        description
    )
}

#[cfg(test)]
fn fit_listing_digest(
    ws: &Workspace,
    job_id: &JobIdentityId,
    facts: &[String],
    instructions: &str,
) -> Result<(Vec<String>, String, String), String> {
    let full_listing = full_job_listing(ws, job_id)?;
    Ok(legacy_fit_for_listing(&full_listing, facts, instructions))
}

/// Projects selected facts, the sampled listing and the original criteria-v1
/// digest from an already captured full listing and bounded candidate inputs.
/// This legacy binding remains distinct from current assessment scoring.
pub(crate) fn legacy_fit_for_listing(
    full_listing: &str,
    facts: &[String],
    instructions: &str,
) -> (Vec<String>, String, String) {
    let (listing, _) = fit_listing_excerpt(full_listing);
    fit_listing_projection(listing, facts, instructions, None)
}

/// Returns the saved question's excerpt and freshness digest for `job`,
/// its `description`, structured `remote` evidence, `facts` and `instructions`.
/// If the excerpt omits role header fields, the digest binds their exact values.
pub(crate) fn saved_question_listing(
    job: &waypoint_store::StoredJob,
    description: &str,
    remote: Option<bool>,
    facts: &[String],
    instructions: &str,
) -> (String, String) {
    let full = fit_listing_text(job, description, remote);
    let total = full.chars().count();
    let (listing, _) = fit_listing_excerpt_counted(&full, total);
    let full_header = listing_omits_header(&full, description, total)
        .then_some(FitDigestHeader::new(job, remote));
    let (_, listing, digest) = fit_listing_projection(listing, facts, instructions, full_header);
    (listing, digest)
}

/// Binds the sampled `listing` and selected `facts` with the `instructions`,
/// including `full_header` when supplied. Returns selected facts, the excerpt
/// and the digest with the existing key order.
fn fit_listing_projection(
    listing: String,
    facts: &[String],
    instructions: &str,
    full_header: Option<FitDigestHeader<'_>>,
) -> (Vec<String>, String, String) {
    let selected = select_fit_facts(facts, &listing);
    let mut binding = json!({"scoring_version":"criteria-v1","facts":selected,
        "instructions":instructions,"listing":listing});
    if let Some(header) = full_header {
        binding["full_header"] = json!(header);
    }
    let digest = Sha256Digest::of(&binding.to_string()).as_str().to_owned();
    (selected, listing, digest)
}

/// Selects up to 20 distinct fact texts by their exact word overlap with `listing`.
/// Tied facts retain their saved input order.
pub(crate) fn select_fit_facts(facts: &[String], listing: &str) -> Vec<String> {
    use std::collections::HashSet;
    fn words(text: &str) -> HashSet<String> {
        text.split(|c: char| !c.is_alphanumeric() && c != '+' && c != '#')
            .map(str::to_lowercase)
            .filter(|word| {
                word.chars().count() >= 3 || ["c", "c#", "f#", "go", "r"].contains(&word.as_str())
            })
            .filter(|word| {
                ![
                    "the", "and", "for", "with", "from", "that", "this", "have", "was", "are",
                    "our", "your",
                ]
                .contains(&word.as_str())
            })
            .collect()
    }
    let terms = words(listing);
    let mut selected: Vec<(usize, usize)> = Vec::new();
    let mut seen = HashSet::new();
    for (index, fact) in facts.iter().enumerate() {
        // The model receives text. Equal claims from separate profile
        // revisions still retain their own identity and history in storage.
        if !seen.insert(fact.as_str()) {
            continue;
        }
        let score = words(fact).intersection(&terms).count();
        let at = selected
            .iter()
            .position(|(other, _)| score > *other)
            .unwrap_or(selected.len());
        if at < 20 {
            selected.insert(at, (score, index));
            selected.truncate(20);
        }
    }
    selected
        .into_iter()
        .map(|(_, index)| facts[index].clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use waypoint_domain::ApplicationState;
    use waypoint_store::StoredJob;

    fn saved_role() -> StoredJob {
        StoredJob {
            id: JobIdentityId::new("fictional-provider-role").unwrap(),
            title: "Calibration engineer".into(),
            employer: "Fictional employer".into(),
            location: "Europe".into(),
            state: ApplicationState::Discovered,
            canonical_url: Some("https://jobicy.com/jobs/42-calibration".into()),
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: true,
            source: "jobicy".into(),
            requisition_id: Some("42".into()),
            posted_at: None,
        }
    }

    fn legacy_digest(listing: &FitListingRead) -> String {
        Sha256Digest::of(&json!({
            "active_facts_digest":"facts", "facts":[], "full_description":listing.description,
            "full_instructions":"", "instructions":"", "listing":listing.excerpt, "pool":[],
            "role":{"requisition":listing.job.requisition_id,"source":listing.job.source,"url":listing.job.canonical_url},
            "scoring_version":"criteria-v2-semantic-pool-v77"
        }).to_string()).as_str().to_owned()
    }

    #[test]
    fn assessment_binds_listing_header_fields_outside_the_model_excerpt() {
        let job = saved_role();
        let description = "d".repeat(48_000);
        let read = |job, remote| {
            FitListingRead::from_saved(FitListingFields {
                job,
                remote,
                description: description.clone(),
            })
        };
        let digest = |listing: &FitListingRead| listing.digest(&[], "", "", "facts").unwrap().1;

        for field in ["title", "employer", "location"] {
            let with_field = |letter| {
                let mut posting = job.clone();
                let text = format!("{}{letter}{}", "a".repeat(1_750), "b".repeat(1_450));
                match field {
                    "title" => posting.title = text,
                    "employer" => posting.employer = text,
                    "location" => posting.location = text,
                    _ => unreachable!(),
                }
                read(posting, Some(true))
            };
            let original = with_field('c');
            let changed = with_field('d');
            assert_eq!(original.excerpt, changed.excerpt, "{field}");
            assert_ne!(
                original.verification_text(),
                changed.verification_text(),
                "{field}"
            );
            assert_ne!(digest(&original), digest(&changed), "{field}");
            assert_ne!(digest(&original), legacy_digest(&original), "{field}");
        }

        let mut long_title = job;
        long_title.title = "a".repeat(3_200);
        let original = read(long_title.clone(), Some(true));
        let changed = read(long_title, Some(false));
        assert_eq!(original.excerpt, changed.excerpt, "remote status");
        assert_ne!(digest(&original), digest(&changed), "remote status");
    }

    #[test]
    fn complete_listing_headers_keep_the_legacy_assessment_and_advisory_digests() {
        let remote = Some(true);
        let mut job = saved_role();
        job.title.clear();
        let labels_and_fields = fit_listing_text(&job, "", remote).chars().count();
        let complete_header = "λ".repeat(FIT_LISTING_EDGE - labels_and_fields);
        for (title, description) in [
            (complete_header, "d".repeat(48_000)),
            ("a".repeat(3_200), "Fictional provider description".into()),
        ] {
            job.title = title;
            let (advisory_excerpt, advisory_digest) =
                saved_question_listing(&job, &description, remote, &[], "");
            let listing = FitListingRead::from_saved(FitListingFields {
                job: job.clone(),
                description,
                remote,
            });
            assert_eq!(
                listing.digest(&[], "", "", "facts").unwrap().1,
                legacy_digest(&listing)
            );
            let legacy_advisory = json!({"scoring_version":"criteria-v1","facts":[],
                "instructions":"","listing":advisory_excerpt});
            assert_eq!(advisory_excerpt, listing.excerpt);
            assert_eq!(
                advisory_digest,
                Sha256Digest::of(&legacy_advisory.to_string()).as_str()
            );
        }
    }

    #[cfg(all(windows, feature = "sqlcipher"))]
    #[test]
    fn saved_assessment_becomes_stale_after_an_omitted_title_edit() {
        let target = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
        let folder = tempfile::tempdir_in(target).unwrap();
        let mut ws = Workspace::open_encrypted(folder.path()).unwrap();
        let mut job = saved_role();
        job.title = "a".repeat(3_200);
        let id = job.id.clone();
        ws.import_manual_job(job.clone(), Some(&"d".repeat(48_000)))
            .unwrap();
        let original = fit_assessment_inputs(&ws, &id).unwrap();
        let saved = json!({"job_id":id,"input_digest":original.digest,
            "assessment":{"score":75},"model":"fixture"})
        .to_string();
        ws.save_fit_assessment(&id, saved.as_bytes()).unwrap();
        let revision = ws.fit_assessment_revision().unwrap();
        assert_eq!(crate::read_fit(&ws, &id).unwrap()["status"], "current");

        job.title.replace_range(1_750..1_751, "b");
        ws.import_job(job).unwrap();
        let refreshed = fit_assessment_inputs(&ws, &id).unwrap();
        assert_eq!(original.listing.excerpt, refreshed.listing.excerpt);
        assert_eq!(crate::read_fit(&ws, &id).unwrap()["status"], "stale");
        assert_eq!(
            ws.fit_assessment(&id).unwrap().as_deref(),
            Some(saved.as_bytes())
        );
        assert_eq!(ws.fit_assessment_revision().unwrap(), revision);
    }
}
