//! Discovery foundation: hard constraints, identity/dedup, freshness,
//! lexical matching (T013, T016, T017, T018 — gate G2).
//!
//! Hard constraints are evaluated *before* ranking; unknown is neither pass
//! nor fail (MASTER_PLAN §6 D3). No silent relaxation.

pub mod coverage;

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};
use waypoint_domain::{Amount, AmountBasis, CompensationCategory, JobIdentityId, PayPeriod};

/// Hard vs soft constraint. Unknown facts never silently pass a hard check.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConstraintValue {
    Required,
    Excluded,
    Range { min: Option<i64>, max: Option<i64> },
    Unknown,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct CampaignConstraints {
    /// Required languages for the job itself (not ad language).
    pub language_required: Vec<String>,
    pub salary: Option<(i64, i64)>, // (min,max) in minor units
    #[serde(default)]
    pub salary_currency: Option<String>,
    #[serde(default)]
    pub salary_basis: Option<AmountBasis>,
    #[serde(default)]
    pub salary_period: Option<PayPeriod>,
    #[serde(default)]
    pub salary_category: Option<CompensationCategory>,
    pub allow_unknown_salary: bool,
    /// Whether the candidate needs employer sponsorship. False means no
    /// sponsorship constraint; it does not exclude employers that offer it.
    pub sponsorship_required: Option<bool>,
    pub remote_only: bool,
    pub locations: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConstraintOutcome {
    Pass,
    Fail(String),
    Unknown(String),
}

/// Evaluates the configured hard constraints against the supplied listing observations.
/// Returns named Pass/Fail/Unknown outcomes; `remote` is known and the generic
/// location is not independent remote-eligibility evidence. Does not rank.
pub fn check_constraints(
    c: &CampaignConstraints,
    job_languages: &[String],
    job_salary: Option<&Amount>,
    sponsorship_stated: Option<bool>,
    remote: bool,
    location: &str,
) -> Vec<(String, ConstraintOutcome)> {
    check_constraints_with_remote(
        c,
        job_languages,
        job_salary,
        sponsorship_stated,
        Some(remote),
        location,
    )
}

/// Evaluate remote status without interpreting an absent source value as false.
pub fn check_constraints_with_remote(
    c: &CampaignConstraints,
    job_languages: &[String],
    job_salary: Option<&Amount>,
    sponsorship_stated: Option<bool>,
    remote: Option<bool>,
    location: &str,
) -> Vec<(String, ConstraintOutcome)> {
    check_constraints_with_remote_location(
        c,
        job_languages,
        job_salary,
        sponsorship_stated,
        remote,
        location,
        false,
    )
}

/// A remote location match must come from the source's eligibility field.
/// The generic listing location alone cannot establish one for remote jobs.
pub fn check_constraints_with_remote_location(
    c: &CampaignConstraints,
    job_languages: &[String],
    job_salary: Option<&Amount>,
    sponsorship_stated: Option<bool>,
    remote: Option<bool>,
    location: &str,
    remote_location_matches: bool,
) -> Vec<(String, ConstraintOutcome)> {
    let mut out = Vec::new();

    let required_languages: Vec<_> = c
        .language_required
        .iter()
        .map(|language| language.trim())
        .filter(|language| !language.is_empty())
        .collect();
    let stated_languages: Vec<_> = job_languages
        .iter()
        .map(|language| language.trim())
        .filter(|language| !language.is_empty())
        .collect();
    if !required_languages.is_empty() {
        let missing: Vec<_> = required_languages
            .iter()
            .filter(|l| !stated_languages.iter().any(|j| j.eq_ignore_ascii_case(l)))
            .collect();
        if missing.is_empty() {
            out.push(("language".into(), ConstraintOutcome::Pass));
        } else if stated_languages.is_empty() {
            out.push((
                "language".into(),
                ConstraintOutcome::Unknown("job does not state a language".into()),
            ));
        } else {
            out.push((
                "language".into(),
                ConstraintOutcome::Fail(format!(
                    "requires {missing:?}; ad lists {job_languages:?}"
                )),
            ));
        }
    }

    if let Some((min, _)) = c.salary {
        match job_salary {
            None => out.push((
                "salary".into(),
                if c.allow_unknown_salary {
                    ConstraintOutcome::Unknown("no comparable salary evidence".into())
                } else {
                    ConstraintOutcome::Fail("no comparable salary evidence".into())
                },
            )),
            Some(a) => {
                if c.salary_currency.as_deref().is_none_or(|currency| {
                    let requested = currency.trim();
                    let stated = a.currency.trim();
                    requested.len() != 3
                        || stated.len() != 3
                        || !requested.bytes().all(|byte| byte.is_ascii_alphabetic())
                        || !stated.bytes().all(|byte| byte.is_ascii_alphabetic())
                        || !requested.eq_ignore_ascii_case(stated)
                }) || c.salary_basis != Some(a.basis)
                    || c.salary_period != Some(a.period)
                    || c.salary_category != Some(a.category)
                {
                    out.push((
                        "salary".into(),
                        ConstraintOutcome::Unknown(
                            "salary currency, basis, period or category is missing or differs"
                                .into(),
                        ),
                    ));
                } else if a
                    .min_minor_units
                    .zip(a.max_minor_units)
                    .is_some_and(|(low, high)| low > high)
                {
                    out.push((
                        "salary".into(),
                        ConstraintOutcome::Unknown("employer salary range is invalid".into()),
                    ));
                } else if a.max_minor_units.is_some_and(|maximum| maximum < min) {
                    out.push((
                        "salary".into(),
                        ConstraintOutcome::Fail("stated max below required minimum".into()),
                    ));
                } else if a.min_minor_units.is_some_and(|minimum| minimum >= min) {
                    out.push(("salary".into(), ConstraintOutcome::Pass));
                } else {
                    out.push((
                        "salary".into(),
                        ConstraintOutcome::Unknown(
                            "stated salary does not establish the required minimum".into(),
                        ),
                    ));
                }
            }
        }
    }

    if c.sponsorship_required == Some(true) {
        match sponsorship_stated {
            None => out.push((
                "sponsorship".into(),
                ConstraintOutcome::Unknown(
                    "sponsorship not stated; history is not a promise".into(),
                ),
            )),
            Some(true) => out.push(("sponsorship".into(), ConstraintOutcome::Pass)),
            Some(false) => out.push((
                "sponsorship".into(),
                ConstraintOutcome::Fail("sponsorship stated as not offered".into()),
            )),
        }
    }

    if c.remote_only {
        match remote {
            Some(false) => out.push((
                "remote".into(),
                ConstraintOutcome::Fail("hybrid or on-site work stated".into()),
            )),
            None => out.push((
                "remote".into(),
                ConstraintOutcome::Unknown("remote status not established".into()),
            )),
            Some(true) => {}
        }
    }
    if c.locations.iter().any(|value| !value.trim().is_empty()) {
        if remote == Some(true) {
            if !remote_location_matches {
                out.push((
                    "location".into(),
                    ConstraintOutcome::Unknown(
                        "remote eligibility for the requested location is not established".into(),
                    ),
                ));
            }
            return out;
        }
        let observed = location.trim();
        let listed_match = c
            .locations
            .iter()
            .filter(|allowed| !allowed.trim().is_empty())
            .any(|allowed| {
                observed
                    .split(['\n', ';'])
                    .any(|candidate| candidate.trim().eq_ignore_ascii_case(allowed.trim()))
            });
        let partial_location =
            c.locations
                .iter()
                .map(|value| value.trim())
                .filter(|value| !value.is_empty())
                .any(|allowed| {
                    observed.split(['\n', ';']).any(|candidate| {
                        let candidate = candidate.trim();
                        candidate
                            .split(',')
                            .map(str::trim)
                            .any(|part| !part.is_empty() && part.eq_ignore_ascii_case(allowed))
                            || allowed.split(',').map(str::trim).any(|part| {
                                !part.is_empty() && part.eq_ignore_ascii_case(candidate)
                            })
                    })
                });
        if observed
            .split(['\n', ';'])
            .all(|part| part.trim().is_empty())
        {
            out.push((
                "location".into(),
                ConstraintOutcome::Unknown("job does not state a location".into()),
            ));
        } else if !listed_match {
            let outcome = if partial_location {
                ConstraintOutcome::Unknown(
                    "a location component matches, but the full location is ambiguous".into(),
                )
            } else if remote.is_none() {
                ConstraintOutcome::Unknown(format!("location '{location}' is outside the allowed set and remote status is not established"))
            } else {
                ConstraintOutcome::Fail(format!("location '{location}' not in allowed set"))
            };
            out.push(("location".into(), outcome));
        }
    }

    out
}

/* ------------------------------ identity/dedup ------------------------------ */

/// Identity key: employer namespace + requisition id when present.
/// A different URL alone must not imply a new opportunity.
pub fn identity_key(
    employer_namespace: &str,
    requisition_id: Option<&str>,
    canonical_url: &str,
) -> String {
    match requisition_id {
        Some(r) if !r.trim().is_empty() => format!("{employer_namespace}::req::{r}"),
        _ => format!("{employer_namespace}::url::{canonical_url}"),
    }
}

/// Repost detection: same identity + unchanged content hash is the same
/// observation; changed location/contract/requirements create a new one.
#[derive(Debug, PartialEq, Eq)]
pub enum DedupDecision {
    SameObservation,
    NewObservation { reason: String },
    DifferentJob,
}

/// Compares exact existing and incoming job IDs and their content hashes.
/// A matching ID with a missing/different prior hash is a new observation;
/// different IDs are different jobs. Does not discover near duplicates.
pub fn dedup_decision(
    existing: &JobIdentityId,
    incoming: &JobIdentityId,
    existing_hash: Option<&str>,
    incoming_hash: &str,
) -> DedupDecision {
    if existing == incoming {
        if existing_hash == Some(incoming_hash) {
            DedupDecision::SameObservation
        } else {
            DedupDecision::NewObservation {
                reason: "identity matches but content hash changed".into(),
            }
        }
    } else {
        DedupDecision::DifferentJob
    }
}

/* -------------------------------- freshness --------------------------------- */

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Freshness {
    Fresh { age_seconds: i64 },
    Stale { age_seconds: i64 },
    Unknown,
}

/// Classifies the observation age in seconds using the supplied Unix times
/// and staleness window. Missing/future times or a negative window are Unknown.
pub fn freshness(observed_at_unix: i64, now_unix: i64, stale_after_seconds: i64) -> Freshness {
    if observed_at_unix <= 0
        || now_unix <= 0
        || observed_at_unix > now_unix
        || stale_after_seconds < 0
    {
        // Missing timestamps, clock skew and invalid windows cannot establish
        // that a listing was observed recently.
        return Freshness::Unknown;
    }
    let age = now_unix - observed_at_unix;
    if age <= stale_after_seconds {
        Freshness::Fresh { age_seconds: age }
    } else {
        Freshness::Stale { age_seconds: age }
    }
}

/// Evidence overlap the other way round: which of the *candidate's* skills are
/// actually evidenced in a posting's text. This is what the UI shows as
/// "matched: Rust, SQLite" — interpretable, deterministic, no ML (§6).
///
/// Token-aware so short skills ("C", "R") cannot match inside unrelated words,
/// while real-world tokens ("c++", "c#", ".net", "node.js") still match.
/// Index the first token of each qualification once when scoring many listings.
pub struct EvidenceMatcher<'a> {
    skills: Vec<(&'a str, Vec<String>)>,
    by_first_token: HashMap<String, Vec<usize>>,
}

fn literal_text(text: &str) -> Cow<'_, str> {
    if !text.is_ascii() {
        return Cow::Owned(text.to_lowercase().nfc().collect());
    }
    if text.bytes().any(|byte| byte.is_ascii_uppercase()) {
        return Cow::Owned(text.to_ascii_lowercase());
    }
    Cow::Borrowed(text)
}

fn literal_terms(text: &str) -> impl Iterator<Item = &str> + Clone {
    text.split(|c: char| {
        !(c.is_alphanumeric()
            || matches!(c, '+' | '#' | '.' | '-')
            || (!c.is_ascii() && is_combining_mark(c)))
    })
    .filter(|token| !token.is_empty())
}

impl<'a> EvidenceMatcher<'a> {
    /// Builds a reusable literal matcher from `profile_skills`, retaining the
    /// first original spelling for each distinct normalized nonempty phrase.
    pub fn new(profile_skills: &'a [String]) -> Self {
        let mut skills = Vec::new();
        let mut by_first_token: HashMap<String, Vec<usize>> = HashMap::new();
        let mut seen = HashSet::new();
        for skill in profile_skills {
            let normalized = literal_text(skill);
            let terms: Vec<_> = literal_terms(&normalized).collect();
            let Some((first, suffix)) = terms.split_first() else {
                continue;
            };
            if !seen.insert(terms.join(" ")) {
                continue;
            }
            by_first_token
                .entry((*first).to_owned())
                .or_default()
                .push(skills.len());
            skills.push((
                skill.as_str(),
                suffix.iter().map(|term| (*term).to_owned()).collect(),
            ));
        }
        Self {
            skills,
            by_first_token,
        }
    }
    /// Returns the fraction of distinct candidate phrases found in `text` and
    /// their original spellings in profile order. An empty matcher returns zero;
    /// this is not semantic fit, evidence of qualifications or a probability.
    pub fn score(&self, text: &str) -> (f32, Vec<String>) {
        self.score_fields([text])
    }

    fn score_fields<'text>(
        &self,
        fields: impl IntoIterator<Item = &'text str>,
    ) -> (f32, Vec<String>) {
        if self.skills.is_empty() {
            return (0.0, vec![]);
        }
        let mut found = vec![false; self.skills.len()];
        let mut count = 0;
        'fields: for text in fields {
            let hay = literal_text(text);
            let mut tokens = literal_terms(&hay);
            while let Some(token) = tokens.next() {
                let spellings = [
                    Some(token),
                    token.ends_with('.').then(|| token.trim_end_matches('.')),
                    token
                        .starts_with('.')
                        .then(|| token.trim_start_matches('.')),
                ];
                for first in spellings.into_iter().flatten() {
                    let Some(indices) = self.by_first_token.get(first) else {
                        continue;
                    };
                    for &index in indices {
                        if found[index] {
                            continue;
                        }
                        let mut remaining = tokens.clone();
                        let (_, suffix) = &self.skills[index];
                        if suffix.iter().all(|word| {
                            remaining.next().is_some_and(|term| {
                                term == word
                                    || term.trim_end_matches('.') == word
                                    || term.trim_start_matches('.') == word
                            })
                        }) {
                            found[index] = true;
                            count += 1;
                        }
                    }
                }
                if count == self.skills.len() {
                    break 'fields;
                }
            }
        }
        let matched = self
            .skills
            .iter()
            .zip(found)
            .filter(|(_, found)| *found)
            .map(|((original, _), _)| (*original).to_owned())
            .collect();
        (count as f32 / self.skills.len() as f32, matched)
    }

    /// Returns the literal match fraction and original candidate phrases found wholly
    /// within `title` or `description`; a phrase cannot span the two fields.
    pub fn score_listing(&self, title: &str, description: &str) -> (f32, Vec<String>) {
        self.score_fields([title, description])
    }
}

/// Computes the one-shot literal overlap from candidate `profile_skills` and
/// posting `text`, returning the match fraction and original matched phrases.
/// Use a reusable matcher when scoring multiple observations.
pub fn evidence_overlap(profile_skills: &[String], text: &str) -> (f32, Vec<String>) {
    EvidenceMatcher::new(profile_skills).score(text)
}

/* ------------------------------ lexical matching ----------------------------- */

/// Returns the fraction of `required` skills matched by case-insensitive
/// substring in `profile_skills`, followed by the missing entries in input
/// order. An empty requirement list returns a score of `1.0` and no missing skills.
pub fn lexical_overlap(required: &[String], profile_skills: &[String]) -> (f32, Vec<String>) {
    if required.is_empty() {
        return (1.0, vec![]);
    }
    let missing: Vec<String> = required
        .iter()
        .filter(|r| {
            !profile_skills
                .iter()
                .any(|p| p.to_lowercase().contains(&r.to_lowercase()))
        })
        .cloned()
        .collect();
    let score = (required.len() - missing.len()) as f32 / required.len() as f32;
    (score, missing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use waypoint_domain::{AmountBasis, CompensationCategory, PayPeriod};

    fn job_salary_chf(min: i64, max: i64) -> Amount {
        Amount {
            currency: "CHF".into(),
            basis: AmountBasis::Gross,
            period: PayPeriod::Annual,
            category: CompensationCategory::Base,
            min_minor_units: Some(min),
            max_minor_units: Some(max),
            source: "employer_published".into(),
        }
    }

    #[test]
    fn sponsorship_constraint_applies_only_when_the_candidate_needs_it() {
        for stated in [Some(true), Some(false), None] {
            for required in [None, Some(false)] {
                let constraints = CampaignConstraints {
                    sponsorship_required: required,
                    ..Default::default()
                };
                assert!(check_constraints(&constraints, &[], None, stated, false, "").is_empty());
            }
        }
        let constraints = CampaignConstraints {
            sponsorship_required: Some(true),
            ..Default::default()
        };
        assert!(matches!(
            check_constraints(&constraints, &[], None, Some(true), false, "")[0].1,
            ConstraintOutcome::Pass
        ));
        assert!(matches!(
            check_constraints(&constraints, &[], None, Some(false), false, "")[0].1,
            ConstraintOutcome::Fail(_)
        ));
        assert!(matches!(
            check_constraints(&constraints, &[], None, None, false, "")[0].1,
            ConstraintOutcome::Unknown(_)
        ));
    }

    #[test]
    fn unknown_salary_is_failable_or_unknown_but_never_silent_pass() {
        // Default policy: unknown salary FAILs a stated minimum (the user did
        // not opt into including unknown-salary roles). Unknown is never a
        // silent pass either way.
        let c = CampaignConstraints {
            salary: Some((9_000_000, 15_000_000)),
            ..Default::default()
        };
        let r = check_constraints(&c, &[], None, None, false, "Zurich");
        assert!(r
            .iter()
            .any(|(_, o)| matches!(o, ConstraintOutcome::Fail(_))));
        assert!(!r.iter().any(|(_, o)| matches!(o, ConstraintOutcome::Pass)));

        // Opt-in: unknown salary becomes Unknown, still never a silent Pass.
        let c2 = CampaignConstraints {
            salary: Some((9_000_000, 15_000_000)),
            allow_unknown_salary: true,
            ..Default::default()
        };
        let r = check_constraints(&c2, &[], None, None, false, "Zurich");
        assert!(r
            .iter()
            .any(|(_, o)| matches!(o, ConstraintOutcome::Unknown(_))));
        assert!(!r.iter().any(|(_, o)| matches!(o, ConstraintOutcome::Pass)));
    }

    #[test]
    fn unknown_remote_status_is_not_a_known_mismatch() {
        let remote_only = CampaignConstraints {
            remote_only: true,
            ..Default::default()
        };
        assert!(matches!(
            check_constraints_with_remote(&remote_only, &[], None, None, None, "")[0].1,
            ConstraintOutcome::Unknown(_)
        ));
        assert!(matches!(
            check_constraints_with_remote(&remote_only, &[], None, None, Some(false), "")[0].1,
            ConstraintOutcome::Fail(_)
        ));
        assert!(
            check_constraints_with_remote(&remote_only, &[], None, None, Some(true), "").is_empty()
        );
        let locations = CampaignConstraints {
            locations: vec!["Zurich".into()],
            ..Default::default()
        };
        assert!(matches!(
            check_constraints_with_remote(&locations, &[], None, None, None, "Geneva")[0].1,
            ConstraintOutcome::Unknown(_)
        ));
        assert!(matches!(
            check_constraints_with_remote(&locations, &[], None, None, Some(false), "Geneva")[0].1,
            ConstraintOutcome::Fail(_)
        ));
        assert!(
            check_constraints_with_remote(&locations, &[], None, None, None, "Zurich").is_empty()
        );
    }

    #[test]
    fn remote_status_does_not_prove_geographic_eligibility() {
        for remote_only in [false, true] {
            let constraints = CampaignConstraints {
                remote_only,
                locations: vec!["Germany".into()],
                ..Default::default()
            };
            for location in ["", "Remote", "United States", "Germany"] {
                let outcomes = check_constraints_with_remote(
                    &constraints,
                    &[],
                    None,
                    None,
                    Some(true),
                    location,
                );
                assert!(
                    outcomes.iter().any(|(name, value)| name == "location"
                        && matches!(value, ConstraintOutcome::Unknown(_))),
                    "{location:?}"
                );
                assert!(!outcomes.iter().any(|(name, value)| name == "location"
                    && matches!(value, ConstraintOutcome::Pass | ConstraintOutcome::Fail(_))));
            }
        }
    }

    #[test]
    fn partial_location_components_require_review() {
        for (allowed, advertised) in [
            ("Berlin", "Berlin, Germany"),
            ("Berlin, Germany", "Berlin"),
            ("Germany", "Berlin, Germany"),
            ("Paris", "Paris, Texas"),
        ] {
            let c = CampaignConstraints {
                locations: vec![allowed.into()],
                ..Default::default()
            };
            let outcomes =
                check_constraints_with_remote(&c, &[], None, None, Some(false), advertised);
            assert!(
                matches!(&outcomes[..], [(name, ConstraintOutcome::Unknown(_))] if name == "location"),
                "{allowed:?} {advertised:?}"
            );
        }
        let c = CampaignConstraints {
            locations: vec!["York".into()],
            ..Default::default()
        };
        assert!(matches!(
            check_constraints_with_remote(&c, &[], None, None, Some(false), "New York, NY")[0].1,
            ConstraintOutcome::Fail(_)
        ));
    }

    #[test]
    fn location_constraints_accept_any_stated_location() {
        let constraints = CampaignConstraints {
            locations: vec!["San Francisco, CA".into()],
            ..Default::default()
        };
        let listed = "New York, NY\nSan Francisco, CA";
        assert!(
            check_constraints_with_remote(&constraints, &[], None, None, Some(false), listed)
                .is_empty()
        );
        let separated = "New York, NY; San Francisco, CA";
        assert!(check_constraints_with_remote(
            &constraints,
            &[],
            None,
            None,
            Some(false),
            separated
        )
        .is_empty());
        let partial = CampaignConstraints {
            locations: vec!["San Francisco".into()],
            ..Default::default()
        };
        assert!(matches!(
            check_constraints_with_remote(&partial, &[], None, None, Some(false), separated)[0].1,
            ConstraintOutcome::Unknown(_)
        ));
        assert!(matches!(
            check_constraints_with_remote(&constraints, &[], None, None, Some(true), separated)[0]
                .1,
            ConstraintOutcome::Unknown(_)
        ));
        assert!(matches!(
            check_constraints_with_remote(&constraints, &[], None, None, Some(false), " ; \n ; ")
                [0]
            .1,
            ConstraintOutcome::Unknown(_)
        ));
        let different = CampaignConstraints {
            locations: vec!["London".into()],
            ..Default::default()
        };
        assert!(matches!(
            check_constraints_with_remote(&different, &[], None, None, Some(false), listed)[0].1,
            ConstraintOutcome::Fail(_)
        ));
        assert!(matches!(
            check_constraints_with_remote(&different, &[], None, None, None, listed)[0].1,
            ConstraintOutcome::Unknown(_)
        ));
    }

    #[test]
    fn missing_location_remains_unknown_and_known_mismatch_fails() {
        let constraints = CampaignConstraints {
            locations: vec![" Zurich ".into()],
            ..Default::default()
        };
        for location in ["", "  "] {
            let result = check_constraints(&constraints, &[], None, None, false, location);
            assert!(
                matches!(&result[..], [(name, ConstraintOutcome::Unknown(_))] if name == "location")
            );
        }
        let result = check_constraints(&constraints, &[], None, None, false, " Geneva ");
        assert!(matches!(&result[..], [(name, ConstraintOutcome::Fail(_))] if name == "location"));
        assert!(check_constraints(&constraints, &[], None, None, false, " zurich ").is_empty());
        assert!(matches!(
            check_constraints(&constraints, &[], None, None, true, "")[0].1,
            ConstraintOutcome::Unknown(_)
        ));
    }

    #[test]
    fn hard_language_never_silently_relaxed() {
        let c = CampaignConstraints {
            language_required: vec!["de".into()],
            ..Default::default()
        };
        let r = check_constraints(&c, &["en".into()], None, None, false, "");
        assert!(r
            .iter()
            .any(|(_, o)| matches!(o, ConstraintOutcome::Fail(_))));
    }

    #[test]
    fn blank_constraints_do_not_exclude_and_blank_source_language_is_unknown() {
        let blank = CampaignConstraints {
            language_required: vec![" ".into(), "".into()],
            locations: vec![" ".into(), "".into()],
            ..Default::default()
        };
        assert!(check_constraints(&blank, &[], None, None, false, "Zurich").is_empty());

        let german = CampaignConstraints {
            language_required: vec![" ".into(), " de ".into()],
            ..Default::default()
        };
        assert!(matches!(
            check_constraints(&german, &[" ".into()], None, None, false, "")[0].1,
            ConstraintOutcome::Unknown(_)
        ));
        assert!(matches!(
            check_constraints(&german, &[" DE ".into()], None, None, false, "")[0].1,
            ConstraintOutcome::Pass
        ));
        assert!(matches!(
            check_constraints(&german, &[" en ".into()], None, None, false, "")[0].1,
            ConstraintOutcome::Fail(_)
        ));
    }

    #[test]
    fn blank_requisition_ids_fall_back_to_distinct_listing_urls() {
        let first = "https://jobs.example.org/first";
        let second = "https://jobs.example.org/second";
        for blank in [None, Some(""), Some(" \t\n"), Some("\u{a0}")] {
            let a = identity_key("example", blank, first);
            let b = identity_key("example", blank, second);
            assert_eq!(a, format!("example::url::{first}"));
            assert_ne!(a, b);
            assert_eq!(
                dedup_decision(
                    &JobIdentityId::new(a).unwrap(),
                    &JobIdentityId::new(b).unwrap(),
                    Some("same"),
                    "same"
                ),
                DedupDecision::DifferentJob
            );
        }
        assert_eq!(
            identity_key("example", Some(" 123 "), first),
            "example::req:: 123 "
        );
    }

    #[test]
    fn repost_same_id_same_hash_is_same_observation() {
        let id = JobIdentityId::new("greenhouse::req::123").unwrap();
        assert_eq!(
            dedup_decision(&id, &id, Some("h"), "h"),
            DedupDecision::SameObservation
        );
        assert!(matches!(
            dedup_decision(&id, &id, Some("h"), "h2"),
            DedupDecision::NewObservation { .. }
        ));
        let other = JobIdentityId::new("greenhouse::req::124").unwrap();
        assert_eq!(
            dedup_decision(&id, &other, Some("h"), "h"),
            DedupDecision::DifferentJob
        );
    }

    #[test]
    fn freshness_respects_stale_after() {
        assert!(matches!(freshness(100, 200, 300), Freshness::Fresh { .. }));
        // Zero/negative timestamps are unrecorded observations, never Fresh.
        assert!(matches!(freshness(0, 200, 300), Freshness::Unknown));
        assert!(matches!(freshness(-1, 200, 300), Freshness::Unknown));
        assert_eq!(freshness(201, 200, 300), Freshness::Unknown);
        assert_eq!(freshness(1, 0, 300), Freshness::Unknown);
        assert_eq!(freshness(1, 200, -1), Freshness::Unknown);
        assert_eq!(freshness(i64::MAX, i64::MIN, 300), Freshness::Unknown);
        assert_eq!(freshness(200, 200, 0), Freshness::Fresh { age_seconds: 0 });
        // A real observation past its stale window is Stale.
        assert!(matches!(
            freshness(100, 10_000, 300),
            Freshness::Stale { .. }
        ));
    }

    #[test]
    fn reusable_evidence_matcher_deduplicates_and_ignores_empty_skills() {
        let skills: Vec<String> = [
            "C",
            "R",
            "C++",
            "C#",
            ".NET",
            "Rust",
            "  Rust  ",
            "",
            "élève",
            "research engineer",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        let matcher = EvidenceMatcher::new(&skills);
        let (score, matched) =
            matcher.score("Seeking an élève research engineer with C++, C#, .NET and Rust.");
        assert_eq!(
            matched,
            ["C++", "C#", ".NET", "Rust", "élève", "research engineer"]
        );
        assert_eq!(score, 6.0 / 8.0);
        assert_eq!(matcher.score("Customer relations"), (0.0, vec![]));
        assert_eq!(EvidenceMatcher::new(&[]).score("anything"), (0.0, vec![]));
    }
    #[test]
    fn phrase_matching_respects_token_boundaries_and_whitespace() {
        let skills = vec!["data science".into(), "machine   learning".into()];
        let matcher = EvidenceMatcher::new(&skills);
        assert_eq!(matcher.score("metadata science fictional"), (0.0, vec![]));
        assert_eq!(matcher.score("data science and machine learning.").0, 1.0);
    }

    #[test]
    fn qualifications_and_listings_share_punctuation_and_unicode_rules() {
        let skills: Vec<String> = [
            "Java (Spring Boot)",
            "Paie / rapports",
            "Université de Montréal",
            "Universite\u{301} de Montre\u{301}al",
            "कला",
            "C++ and .NET",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        let matcher = EvidenceMatcher::new(&skills);
        let (score, matched) = matcher.score_listing(
            "Java [Spring Boot] at UNIVERSITE\u{301} DE MONTRE\u{301}AL",
            "Paie, rapports. C++ and .NET. कली",
        );
        assert_eq!(
            matched,
            [
                "Java (Spring Boot)",
                "Paie / rapports",
                "Université de Montréal",
                "C++ and .NET"
            ]
        );
        assert_eq!(score, 4.0 / 5.0);
        assert_eq!(matcher.score("कला"), (1.0 / 5.0, vec!["कला".into()]));
        assert_eq!(
            matcher.score_listing("Java (Spring", "Boot)"),
            (0.0, Vec::new())
        );
    }
    #[test]
    fn indexed_qualification_matches_keep_original_order_and_token_rules() {
        let skills: Vec<String> = [
            ".NET",
            "C",
            "node.js",
            "rust",
            "data science",
            "Élève",
            "ΟΣ",
            "C++",
            "C# .NET",
            " Data  Science ",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        let matcher = EvidenceMatcher::new(&skills);
        let (score, matched) = matcher.score_listing(
            "Data SCIENCE",
            "élève ΟΣ, C++ and C# .NET.; node.js. ..rust..",
        );
        assert_eq!(
            matched,
            [
                ".NET",
                "node.js",
                "data science",
                "Élève",
                "ΟΣ",
                "C++",
                "C# .NET"
            ]
        );
        assert_eq!(score, 7.0 / 9.0);
        assert_eq!(
            matcher.score_listing("Junior Data", "Science role"),
            (0.0, vec![])
        );
        assert_eq!(
            matcher.score_listing("Data science", "data science"),
            (1.0 / 9.0, vec!["data science".into()])
        );
        assert_eq!(
            matcher.score("rust. .rust Rust"),
            (1.0 / 9.0, vec!["rust".into()])
        );
    }
    #[test]
    fn lexical_overlap_reports_missing() {
        let (score, missing) = lexical_overlap(
            &["rust".into(), "sqlite".into(), "llm".into()],
            &["rust".into(), "sqlite".into()],
        );
        assert_eq!(score, 2.0 / 3.0);
        assert_eq!(missing, vec!["llm".to_string()]);
    }

    #[test]
    fn salary_threshold_compares_like_units_only() {
        let c = CampaignConstraints {
            salary: Some((9_000_000, 0)),
            salary_currency: Some("CHF".into()),
            salary_basis: Some(AmountBasis::Gross),
            salary_period: Some(PayPeriod::Annual),
            salary_category: Some(CompensationCategory::Base),
            allow_unknown_salary: false,
            ..Default::default()
        };
        let ok = job_salary_chf(9_500_000, 11_000_000);
        let r = check_constraints(&c, &[], Some(&ok), None, true, "Remote");
        assert!(r.iter().any(|(_, o)| matches!(o, ConstraintOutcome::Pass)));
        let mut equivalent = ok.clone();
        equivalent.currency = " chf ".into();
        assert!(matches!(
            check_constraints(&c, &[], Some(&equivalent), None, false, "")[0].1,
            ConstraintOutcome::Pass
        ));
        let mut invalid = c.clone();
        invalid.salary_currency = Some("  ".into());
        assert!(matches!(
            check_constraints(&invalid, &[], Some(&ok), None, false, "")[0].1,
            ConstraintOutcome::Unknown(_)
        ));
        let low = job_salary_chf(7_000_000, 8_000_000);
        let r = check_constraints(&c, &[], Some(&low), None, true, "Remote");
        assert!(r
            .iter()
            .any(|(_, o)| matches!(o, ConstraintOutcome::Fail(_))));
        let overlaps = job_salary_chf(7_000_000, 9_000_000);
        assert!(matches!(
            check_constraints(&c, &[], Some(&overlaps), None, false, "")[0].1,
            ConstraintOutcome::Unknown(_)
        ));
        let mut upper_only = overlaps.clone();
        upper_only.min_minor_units = None;
        assert!(matches!(
            check_constraints(&c, &[], Some(&upper_only), None, false, "")[0].1,
            ConstraintOutcome::Unknown(_)
        ));
        let equal = job_salary_chf(9_000_000, 9_000_000);
        assert!(matches!(
            check_constraints(&c, &[], Some(&equal), None, false, "")[0].1,
            ConstraintOutcome::Pass
        ));
        let mut incomparable = ok.clone();
        incomparable.period = PayPeriod::Monthly;
        assert!(matches!(
            check_constraints(&c, &[], Some(&incomparable), None, false, "")[0].1,
            ConstraintOutcome::Unknown(_)
        ));
        incomparable = ok.clone();
        incomparable.currency = "USD".into();
        assert!(matches!(
            check_constraints(&c, &[], Some(&incomparable), None, false, "")[0].1,
            ConstraintOutcome::Unknown(_)
        ));
        incomparable = ok.clone();
        incomparable.basis = AmountBasis::Net;
        assert!(matches!(
            check_constraints(&c, &[], Some(&incomparable), None, false, "")[0].1,
            ConstraintOutcome::Unknown(_)
        ));
        incomparable = ok.clone();
        incomparable.category = CompensationCategory::Variable;
        assert!(matches!(
            check_constraints(&c, &[], Some(&incomparable), None, false, "")[0].1,
            ConstraintOutcome::Unknown(_)
        ));
        let mut incomplete = low.clone();
        incomplete.max_minor_units = None;
        assert!(matches!(
            check_constraints(&c, &[], Some(&incomplete), None, false, "")[0].1,
            ConstraintOutcome::Unknown(_)
        ));
        let mut minimum_only = ok.clone();
        minimum_only.max_minor_units = None;
        assert!(matches!(
            check_constraints(&c, &[], Some(&minimum_only), None, false, "")[0].1,
            ConstraintOutcome::Pass
        ));
        let unspecified = CampaignConstraints {
            salary: c.salary,
            ..Default::default()
        };
        assert!(matches!(
            check_constraints(&unspecified, &[], Some(&ok), None, false, "")[0].1,
            ConstraintOutcome::Unknown(_)
        ));
        let mut inverted = ok.clone();
        inverted.min_minor_units = Some(12_000_000);
        assert!(matches!(
            check_constraints(&c, &[], Some(&inverted), None, false, "")[0].1,
            ConstraintOutcome::Unknown(_)
        ));
    }

    #[test]
    fn legacy_constraints_without_salary_units_remain_readable_but_unverified() {
        let constraints: CampaignConstraints = serde_json::from_str(
            r#"{"language_required":[],"salary":[9000000,15000000],"allow_unknown_salary":true,"sponsorship_required":null,"remote_only":false,"locations":[]}"#,
        ).unwrap();
        let result = check_constraints(
            &constraints,
            &[],
            Some(&job_salary_chf(9_500_000, 11_000_000)),
            None,
            false,
            "",
        );
        assert!(matches!(result[0].1, ConstraintOutcome::Unknown(_)));
    }

    #[test]
    fn salary_range_requires_a_sufficient_lower_bound_to_pass() {
        let c = CampaignConstraints {
            salary: Some((9_000_000, 0)),
            salary_currency: Some("CHF".into()),
            salary_basis: Some(AmountBasis::Gross),
            salary_period: Some(PayPeriod::Annual),
            salary_category: Some(CompensationCategory::Base),
            ..Default::default()
        };
        for (lower, upper, expected) in [
            (Some(8_000_000), Some(8_999_999), "fail"),
            (Some(8_000_000), Some(9_000_000), "unknown"),
            (Some(8_000_000), Some(10_000_000), "unknown"),
            (None, Some(10_000_000), "unknown"),
            (Some(8_000_000), None, "unknown"),
            (None, None, "unknown"),
            (Some(9_000_000), Some(10_000_000), "pass"),
            (Some(9_000_000), None, "pass"),
            (Some(10_000_000), Some(9_000_000), "unknown"),
        ] {
            let mut salary = job_salary_chf(9_000_000, 10_000_000);
            salary.min_minor_units = lower;
            salary.max_minor_units = upper;
            let result = check_constraints(&c, &[], Some(&salary), None, false, "");
            let actual = match &result[0].1 {
                ConstraintOutcome::Pass => "pass",
                ConstraintOutcome::Fail(_) => "fail",
                ConstraintOutcome::Unknown(_) => "unknown",
            };
            assert_eq!(actual, expected, "lower={lower:?}, upper={upper:?}");
        }
    }
}
