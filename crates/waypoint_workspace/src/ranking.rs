//! Evaluate saved jobs against one set of reviewed qualifications and search preferences.
use crate::{Workspace, WorkspaceError, STALE_AFTER_SECONDS};
use waypoint_connectors::jobicy_location;
use waypoint_domain::{posting_identity::matching_jobicy_listing_id, JobIdentityId};
use waypoint_search::{
    check_constraints_with_remote_location, freshness, CampaignConstraints, ConstraintOutcome,
    EvidenceMatcher, Freshness,
};
use waypoint_store::StoredJob;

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

/// A saved role evaluated with the same rules as the ranked dashboard.
#[derive(Debug, Clone, PartialEq)]
pub enum RankedEntry {
    Eligible(RankedJob),
    Excluded(ExcludedJob),
}

impl RankedEntry {
    pub fn job(&self) -> &StoredJob {
        match self {
            Self::Eligible(row) => &row.job,
            Self::Excluded(row) => &row.job,
        }
    }
}

impl Workspace {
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
            .visit_rank_candidates(|job, description, remote| {
                match evaluate_job(job, description, remote, constraints, &matcher, now_unix) {
                    RankedEntry::Eligible(row) => results.strict.push(row),
                    RankedEntry::Excluded(row) => results.excluded.push(row),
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

    /// Evaluate only the requested saved role with the dashboard's ranking rules.
    pub fn ranked_job(
        &self,
        id: &JobIdentityId,
        constraints: &CampaignConstraints,
        profile_skills: &[String],
        now_unix: i64,
    ) -> Result<Option<RankedEntry>, WorkspaceError> {
        let matcher = EvidenceMatcher::new(profile_skills);
        let mut result = None;
        self.store
            .visit_rank_candidate(id, |job, description, remote| {
                result = Some(evaluate_job(
                    job,
                    description,
                    remote,
                    constraints,
                    &matcher,
                    now_unix,
                ));
            })?;
        Ok(result)
    }
}

fn evaluate_job(
    job: StoredJob,
    description: Option<&str>,
    remote_evidence: Option<bool>,
    constraints: &CampaignConstraints,
    matcher: &EvidenceMatcher<'_>,
    now_unix: i64,
) -> RankedEntry {
    let remote_status = remote_evidence.or_else(|| job.remote.then_some(true));
    let remote_location_matches = !constraints.locations.is_empty()
        && remote_evidence == Some(true)
        && job.source == "jobicy"
        && job
            .canonical_url
            .as_deref()
            .zip(job.requisition_id.as_deref())
            .is_some_and(|(address, id)| matching_jobicy_listing_id(address, id).is_some())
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
        RankedEntry::Eligible(RankedJob {
            job,
            description_available,
            remote_status,
            remote_location_matches,
            unknown_constraints,
            score,
            matched_skills,
            freshness: freshness(observed_at, now_unix, STALE_AFTER_SECONDS),
        })
    } else {
        RankedEntry::Excluded(ExcludedJob {
            job,
            reasons,
            description_available,
            remote_status,
            remote_location_matches,
            unknown_constraints,
            score,
            matched_skills,
        })
    }
}
