//! Evaluate saved jobs against one set of reviewed qualifications and search preferences.
use crate::{Workspace, WorkspaceError, STALE_AFTER_SECONDS};
use std::cmp::Ordering;
use waypoint_connectors::jobicy_location;
use waypoint_domain::Sha256Digest;
use waypoint_domain::{posting_identity::matching_jobicy_listing_id, JobIdentityId};
use waypoint_search::{
    check_constraints_with_remote_location, freshness, CampaignConstraints, ConstraintOutcome,
    EvidenceMatcher, Freshness,
};
use waypoint_store::StoredJob;
use waypoint_store::{
    ranked_pages::{RankFilter, RankPage, RankPosition, RankRevision},
    StoreError,
};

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

/// Rank within an eligibility bucket, with the same stable tie-breaks for
/// full rows and projections that discard their matched evidence.
#[derive(Clone, Copy)]
pub enum RankOrder {
    Eligible(f32),
    Excluded,
}

impl RankOrder {
    /// Orders the supplied jobs within their rank buckets: eligible first, descending comparable
    /// score (unordered scores tie), then employer/title/identity; excluded by descending last
    /// seen then identity.
    pub fn compare(self, job: &StoredJob, other: Self, other_job: &StoredJob) -> Ordering {
        match (self, other) {
            (Self::Eligible(score), Self::Eligible(other_score)) => other_score
                .partial_cmp(&score)
                .unwrap_or(Ordering::Equal)
                .then_with(|| job.employer.cmp(&other_job.employer))
                .then_with(|| job.title.cmp(&other_job.title))
                .then_with(|| job.id.as_str().cmp(other_job.id.as_str())),
            (Self::Excluded, Self::Excluded) => other_job
                .last_seen
                .as_deref()
                .unwrap_or_default()
                .cmp(job.last_seen.as_deref().unwrap_or_default())
                .then_with(|| job.id.as_str().cmp(other_job.id.as_str())),
            (Self::Eligible(_), Self::Excluded) => Ordering::Less,
            (Self::Excluded, Self::Eligible(_)) => Ordering::Greater,
        }
    }
}

impl RankedEntry {
    /// Consumes the entry, returning its saved job and ranking key without the detailed assessment
    /// evidence.
    pub fn into_job_with_order(self) -> (StoredJob, RankOrder) {
        match self {
            Self::Eligible(row) => (row.job, RankOrder::Eligible(row.score)),
            Self::Excluded(row) => (row.job, RankOrder::Excluded),
        }
    }

    /// Borrows the saved job from either ranking bucket.
    pub fn job(&self) -> &StoredJob {
        match self {
            Self::Eligible(row) => &row.job,
            Self::Excluded(row) => &row.job,
        }
    }

    /// Returns the ranking key (eligible score or excluded) without recomputing rank.
    pub fn order(&self) -> RankOrder {
        match self {
            Self::Eligible(row) => RankOrder::Eligible(row.score),
            Self::Excluded(_) => RankOrder::Excluded,
        }
    }
}

impl Workspace {
    /// Reads the current order and membership revisions with the last publication identity.
    ///
    /// # Errors
    /// Returns an error when the workspace cannot read the ranked generation.
    pub fn rank_revision(&self) -> Result<RankRevision, WorkspaceError> {
        Ok(self.store.rank_revision()?)
    }

    /// Publishes the ordered `positions` under `publication_id` if
    /// `order_revision`, `key` and `ranking_inputs_current` still describe
    /// the captured inputs. Returns false when those inputs became stale.
    ///
    /// # Errors
    /// Returns an error from the publication transaction or freshness check.
    pub fn publish_rank_positions<E: From<StoreError>>(
        &self,
        order_revision: u64,
        key: &Sha256Digest,
        publication_id: &str,
        positions: &[RankPosition],
        ranking_inputs_current: impl FnOnce() -> Result<bool, E>,
    ) -> Result<bool, E> {
        self.store.publish_rank_positions(
            order_revision,
            key,
            publication_id,
            positions,
            ranking_inputs_current,
        )
    }

    /// Reads saved ranked roles matching `filter` after the cursor ordinal.
    /// An absent `after` also returns the exact count. Callers bind the read
    /// to the current publication before interpreting its ordinal.
    ///
    /// # Errors
    /// Returns an error when the workspace cannot read the matching rows.
    pub fn ranked_position_page(
        &self,
        filter: &RankFilter<'_>,
        after: Option<u64>,
    ) -> Result<RankPage, WorkspaceError> {
        Ok(self.store.ranked_position_page(filter, after)?)
    }

    /// Returns strict-first ranking with a separate excluded bucket.
    /// `constraints` are the saved campaign rules, `profile_skills` are the
    /// reviewed phrases used as evidence, and `now_unix` is the observation
    /// reference in Unix seconds.
    ///
    /// # Errors
    /// Returns an error when the saved jobs cannot be scanned.
    pub fn ranked(
        &self,
        constraints: &CampaignConstraints,
        profile_skills: &[String],
        now_unix: i64,
    ) -> Result<RankedResults, WorkspaceError> {
        let mut results = RankedResults::default();
        self.visit_ranked(constraints, profile_skills, now_unix, |row| match row {
            RankedEntry::Eligible(row) => results.strict.push(row),
            RankedEntry::Excluded(row) => results.excluded.push(row),
        })?;
        results.strict.sort_by(|a, b| {
            RankOrder::Eligible(a.score).compare(&a.job, RankOrder::Eligible(b.score), &b.job)
        });
        results
            .excluded
            .sort_by(|a, b| RankOrder::Excluded.compare(&a.job, RankOrder::Excluded, &b.job));
        Ok(results)
    }

    /// Evaluates each saved listing against `constraints` and `profile_skills`,
    /// with freshness measured at `now_unix` in Unix seconds.
    /// Calls `visit` once for each row in storage scan order. The caller
    /// chooses its projection and applies the desired ranking.
    ///
    /// # Errors
    /// Returns an error when the saved jobs cannot be scanned.
    pub fn visit_ranked(
        &self,
        constraints: &CampaignConstraints,
        profile_skills: &[String],
        now_unix: i64,
        mut visit: impl FnMut(RankedEntry),
    ) -> Result<(), WorkspaceError> {
        let matcher = EvidenceMatcher::new(profile_skills);
        self.store
            .visit_rank_candidates(|job, description, remote| {
                visit(evaluate_job(
                    job,
                    description,
                    remote,
                    constraints,
                    &matcher,
                    now_unix,
                ));
            })?;
        Ok(())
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
