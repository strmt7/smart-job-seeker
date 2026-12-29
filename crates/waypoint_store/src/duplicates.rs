//! Candidate discovery only: never merge two jobs without user review.
use crate::{normalize_job_search, Store, StoredJob};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use unicode_normalization::UnicodeNormalization;
use waypoint_domain::{
    posting_identity::{
        is_requisition_reference_label, GreenhousePostingIds, GreenhouseReviewPost,
    },
    JobIdentityId,
};

const DUPLICATE_REVIEW_PAGE_SIZE: usize = 15;

// A legacy comparison can uncover another listing after ordinary indexing
// has settled. Keep the indexer and transaction-time approval checks aligned.
pub(super) const RECHECK_CURSORS: [&str; 3] = [
    "duplicate_cross_employer_cursor",
    "duplicate_title_level_cursor",
    "duplicate_unicode_location_cursor",
];

const GREENHOUSE_RELATED_POSTINGS: &str = "FROM greenhouse_posting_ids focus
    JOIN jobs f ON f.id=focus.job_id AND f.source='greenhouse' AND f.canonical_url=focus.listing_url
    JOIN greenhouse_posting_ids related ON related.board=focus.board AND related.internal_job_id=focus.internal_job_id
         AND related.posting_id<>focus.posting_id
    JOIN jobs j ON j.id=related.job_id AND j.source='greenhouse' AND j.canonical_url=related.listing_url
    WHERE focus.job_id=?1";

/// Relationship between two saved listings supported by board or URL evidence.
/// This describes publisher records, not whether one application covers both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PublisherRelationship {
    SharedJob,
    DistinctJobs,
    ApplicationLink,
    SharedApplicationLink,
    SamePosting,
}

#[derive(Debug, Clone, Serialize)]
pub struct PossibleDuplicate {
    pub job_a: String,
    pub job_b: String,
    pub score: u32,
    pub revision: i64,
    pub reason: String,
    pub status: String,
    pub preferred_job: Option<String>,
    pub previous_decision: Option<PreviousDuplicateDecision>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publisher_relationship: Option<PublisherRelationship>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PreviousDuplicateDecision {
    pub status: String,
    pub preferred_job: Option<String>,
    pub changed_job: String,
    pub change_kind: String,
    pub recorded_at: String,
}

#[derive(Debug, Serialize)]
pub struct DuplicateReviewPage {
    pub pairs: Vec<PossibleDuplicate>,
    pub total: u64,
    pub next_cursor: Option<String>,
}

pub struct RelatedGreenhousePostings {
    pub jobs: Vec<StoredJob>,
    pub next_cursor: Option<JobIdentityId>,
}

impl PossibleDuplicate {
    fn counterpart(&self, job: &str) -> &str {
        if self.job_a == job {
            &self.job_b
        } else {
            &self.job_a
        }
    }
}

/// One bounded indexing operation, distinguishing a cheap page scan from a
/// job comparison so the caller can schedule them at different rates.
pub struct DuplicateIndexStep {
    pub cursor: Option<String>,
    pub compared: bool,
    pub more_pending: bool,
}

fn decision_needs_recovery(status: &str, preferred: Option<&str>, a: &str, b: &str) -> bool {
    match status {
        "pending" | "different" => false,
        "same" => !matches!(preferred, Some(id) if id == a || id == b),
        _ => true,
    }
}

fn expose_recoverable_decision(pair: &mut PossibleDuplicate) {
    if decision_needs_recovery(
        &pair.status,
        pair.preferred_job.as_deref(),
        &pair.job_a,
        &pair.job_b,
    ) {
        pair.status = "pending".into();
        pair.preferred_job = None;
        pair.reason = format!(
            "The previous duplicate decision is incomplete or unrecognized; review it again. {}",
            pair.reason
        );
    }
}

#[derive(Clone, Copy)]
struct Requisition<'a> {
    id: Option<&'a str>,
    source: Option<&'a str>,
    url: Option<&'a str>,
}

impl<'a> From<&'a StoredJob> for Requisition<'a> {
    fn from(job: &'a StoredJob) -> Self {
        Self {
            id: job.requisition_id.as_deref(),
            source: Some(&job.source),
            url: job.canonical_url.as_deref(),
        }
    }
}

impl<'a> Requisition<'a> {
    fn is_reference_label(self) -> bool {
        self.source
            .zip(self.id)
            .is_some_and(|(source, id)| is_requisition_reference_label(source, id))
    }

    fn value(self) -> Option<&'a str> {
        self.id
            .map(str::trim)
            .filter(|id| id.len() >= 3 && !self.is_reference_label())
    }

    fn publisher(
        self,
        identifier: &str,
    ) -> Option<waypoint_domain::posting_identity::PostingNamespace> {
        waypoint_domain::posting_identity::posting_namespace(self.url?, self.source?, identifier)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RequisitionEvidence {
    Missing,
    ReferenceLabel,
    Different,
    Matching,
    MatchingPosting,
    SeparateLeverBoards,
    SeparatePostingNamespaces,
}

impl RequisitionEvidence {
    fn matches(self) -> bool {
        matches!(self, Self::Matching | Self::MatchingPosting)
    }
}

fn compare_requisitions(first: Requisition<'_>, second: Requisition<'_>) -> RequisitionEvidence {
    if first.is_reference_label() || second.is_reference_label() {
        return RequisitionEvidence::ReferenceLabel;
    }
    let Some((a, b)) = first.value().zip(second.value()) else {
        return RequisitionEvidence::Missing;
    };
    if !a.eq_ignore_ascii_case(b) {
        return RequisitionEvidence::Different;
    }
    match (first.publisher(a), second.publisher(b)) {
        (Some(first), Some(second)) if first == second => RequisitionEvidence::MatchingPosting,
        (Some(first), Some(second)) if first.is_lever() && second.is_lever() => {
            RequisitionEvidence::SeparateLeverBoards
        }
        (Some(_), Some(_)) => RequisitionEvidence::SeparatePostingNamespaces,
        _ => RequisitionEvidence::Matching,
    }
}

fn note_requisition_evidence(pair: &mut PossibleDuplicate, evidence: RequisitionEvidence) {
    let note = match evidence {
        RequisitionEvidence::Different => {
            pair.reason.push_str(
                " Requisition identifiers differ. Other sites may use different identifiers.",
            );
            return;
        }
        RequisitionEvidence::MatchingPosting => " Matching posting ID on the same job board.",
        RequisitionEvidence::ReferenceLabel => {
            " A saved requisition field refers to a separate opening ID."
        }
        RequisitionEvidence::SeparateLeverBoards => {
            " The same posting ID appears on distinct Lever boards."
        }
        RequisitionEvidence::SeparatePostingNamespaces => {
            " The same posting ID appears on distinct job boards."
        }
        _ => return,
    };
    if pair.reason.contains(" Matching requisition identifiers.") {
        pair.reason = pair
            .reason
            .replace(" Matching requisition identifiers.", "");
    }
    if !pair.reason.contains(note) {
        pair.reason.push_str(note);
    }
}

fn words(s: &str) -> BTreeSet<String> {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|v| !v.is_empty())
        .map(|v| match v.to_lowercase().as_str() {
            "sr" => "senior".into(),
            "jr" => "junior".into(),
            "dev" | "developer" => "engineer".into(),
            other => other.to_owned(),
        })
        .collect()
}

fn normalized_description_words(description: &str) -> BTreeSet<String> {
    words(&description.chars().take(30_000).nfc().collect::<String>())
}

/// Reuse tokenization during one board import. The actual saved text is the key.
/// A user edit can leave the publisher's content hash and listing ID unchanged.
#[derive(Default)]
pub struct DuplicateBatch {
    descriptions: HashMap<String, BTreeSet<String>>,
    estimated_bytes: usize,
}

impl DuplicateBatch {
    fn description_score(&mut self, source: &BTreeSet<String>, text: String) -> Option<u32> {
        let score = |words: &BTreeSet<String>| (words.len() >= 20).then(|| overlap(source, words));
        if let Some(words) = self.descriptions.get(&text) {
            return score(words);
        }
        let words = normalized_description_words(&text);
        let result = score(&words);
        // Account for keys, strings and approximate tree storage. Once full,
        // compare remaining descriptions normally without retaining more data.
        let cost = 128 + text.capacity() + words.iter().map(|w| 64 + w.capacity()).sum::<usize>();
        if self.estimated_bytes + cost <= 16 * 1024 * 1024 {
            self.descriptions.insert(text, words);
            self.estimated_bytes += cost;
        }
        result
    }
}

fn overlap(a: &BTreeSet<String>, b: &BTreeSet<String>) -> u32 {
    if a.is_empty() || b.is_empty() {
        return 0;
    }
    (200 * a.intersection(b).count() / (a.len() + b.len())) as u32
}

fn title_score(a: &str, b: &str) -> u32 {
    overlap(&title_words(a), &title_words(b))
}

/// Remove an exact, explicitly separated location suffix for candidate
/// comparison only. Keep the original title for display and identity.
fn title_without_location<'a>(title: &'a str, location: &str) -> &'a str {
    let location = location.trim();
    if location.is_empty() {
        return title;
    }
    let trimmed = title.trim_end();
    let (content, separators): (&str, &[char]) = if let Some(content) = trimmed.strip_suffix(')') {
        (content, &['('])
    } else if let Some(content) = trimmed.strip_suffix(']') {
        (content, &['['])
    } else {
        (trimmed, &['-', '|', '–', '—'])
    };
    let mut boundaries = content.rmatch_indices(separators).peekable();
    if boundaries.peek().is_none() {
        return title;
    }
    let location = normalize_job_search(location);
    // Keep offsets in the original title. Composition and case mapping can
    // change the length of the saved location and of its matching suffix.
    for (index, separator) in boundaries {
        let suffix = content[index + separator.len()..].trim_start();
        if normalize_job_search(suffix) == location {
            let core = content[..index].trim_end();
            return if title_words(core).len() >= 2 {
                core
            } else {
                title
            };
        }
    }
    title
}

/// Symmetric title word overlap (0–100) for suggesting a review order.
/// Includes the alternative that strips a separately stated location suffix.
/// This is neither a vacancy identity nor a probability of a match.
pub fn job_title_score(a: &StoredJob, b: &StoredJob) -> u32 {
    title_score(&a.title, &b.title).max(title_score(
        title_without_location(&a.title, &a.location),
        title_without_location(&b.title, &b.location),
    ))
}

fn title_terms(title: &str) -> BTreeSet<String> {
    // Normalize the common R&D abbreviation only when it stands alone;
    // this is a candidate signal, not evidence that two roles are identical.
    let chars: Vec<char> = title.nfc().collect();
    let mut normalized = String::with_capacity(title.len());
    let mut index = 0;
    while index < chars.len() {
        if chars[index].eq_ignore_ascii_case(&'r')
            && (index == 0 || !chars[index - 1].is_alphanumeric())
        {
            let mut next = index + 1;
            while chars.get(next).is_some_and(|c| matches!(c, ' ' | '\t')) {
                next += 1;
            }
            if chars.get(next) == Some(&'&') {
                next += 1;
                while chars.get(next).is_some_and(|c| matches!(c, ' ' | '\t')) {
                    next += 1;
                }
                if chars
                    .get(next)
                    .is_some_and(|c| c.eq_ignore_ascii_case(&'d'))
                    && chars.get(next + 1).is_none_or(|c| !c.is_alphanumeric())
                {
                    normalized.push_str("research development");
                    index = next + 1;
                    continue;
                }
            }
        }
        normalized.push(chars[index]);
        index += 1;
    }
    normalized
        .split(|c: char| !c.is_alphanumeric() && c != '+' && c != '#')
        .map(|word| word.trim_start_matches(['+', '#']))
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .map(|word| match word {
            // Uppercase Roman levels are common in job titles. Only use this
            // for candidate comparison; a shared level does not prove identity.
            "I" => "1".into(),
            "II" => "2".into(),
            "III" => "3".into(),
            "IV" => "4".into(),
            "V" => "5".into(),
            _ => match word.to_lowercase().as_str() {
                "sr" => "senior".into(),
                "jr" => "junior".into(),
                "dev" | "developer" | "engineering" => "engineer".into(),
                other => other.to_owned(),
            },
        })
        .collect()
}

/// Remove only a standalone, bracketed or trailing gender notation such as
/// (m/w/d). The remaining words, including single-letter skills, are retained.
fn title_words(title: &str) -> BTreeSet<String> {
    fn gender_marker(value: &str) -> bool {
        let mut count = 0;
        let mut separator = false;
        for ch in value.chars() {
            if matches!(ch.to_ascii_lowercase(), 'm' | 'f' | 'w' | 'd' | 'x') {
                count += 1;
            } else if matches!(ch, '/' | '-' | ',' | ' ' | '\t') {
                separator = true;
            } else {
                return false;
            }
        }
        separator && (2..=5).contains(&count)
    }
    let mut cleaned = String::with_capacity(title.len());
    let mut pending = title;
    while let Some(start) = pending.find(['(', '[']) {
        cleaned.push_str(&pending[..start]);
        let opening = pending[start..].chars().next().unwrap();
        let closing = if opening == '(' { ')' } else { ']' };
        let rest = &pending[start + 1..];
        let Some(end) = rest.find(closing) else {
            cleaned.push_str(&pending[start..]);
            pending = "";
            break;
        };
        if gender_marker(&rest[..end]) {
            cleaned.push(' ');
        } else {
            cleaned.push(opening);
            cleaned.push_str(&rest[..end]);
            cleaned.push(closing);
        }
        pending = &rest[end + 1..];
    }
    cleaned.push_str(pending);
    let trimmed = cleaned.trim_end();
    if let Some((prefix, last)) = trimmed.rsplit_once(char::is_whitespace) {
        if gender_marker(last) {
            return title_terms(prefix);
        }
    }
    title_terms(trimmed)
}

fn employer_words(s: &str) -> BTreeSet<String> {
    // Preserve the sequence of dotted initials before word-set sorting.
    let normalized = s
        .split_whitespace()
        .map(|token| {
            let parts: Vec<_> = token.trim_end_matches('.').split('.').collect();
            if (2..=10).contains(&parts.len())
                && parts.iter().all(|part| {
                    part.chars().count() == 1 && part.chars().all(char::is_alphanumeric)
                })
            {
                parts.concat()
            } else {
                token.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    words(&normalized)
        .into_iter()
        .filter(|w| {
            ![
                "inc",
                "incorporated",
                "ltd",
                "limited",
                "llc",
                "gmbh",
                "corp",
                "corporation",
                "company",
                "plc",
                "ag",
                "bv",
                "nv",
                "sa",
                "sas",
                "sarl",
                "srl",
                "spa",
                "pty",
                "oy",
                "ab",
                "kg",
            ]
            .contains(&w.as_str())
        })
        .collect()
}

// Use the scorer's Unicode, abbreviation and location rules. Never use a
// key match for identity or a decision. A collision still faces normal scoring.
fn role_key(employer: &BTreeSet<String>, title: &BTreeSet<String>) -> Option<String> {
    if employer.is_empty() || title.is_empty() {
        return None;
    }
    // Both sets contain only word tokens. Spaces and the newline are separators.
    let join = |words: &BTreeSet<String>| {
        words
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" ")
    };
    Some(waypoint_domain::sha256_hex(
        format!("{}\n{}", join(employer), join(title)).as_bytes(),
    ))
}

/// Some publishers put the city before the role. Only use it to find
/// candidates when the listing itself separately supplies the same place.
/// Preserve the primary key and score the original titles as usual.
fn prefixed_role(title: &str, location: &str) -> Option<BTreeSet<String>> {
    let title = title.trim_start();
    let (index, separator) = title.match_indices(['–', '—', '-', '|']).find(|(i, sep)| {
        title[..*i].ends_with(char::is_whitespace)
            && title[*i + sep.len()..].starts_with(char::is_whitespace)
    })?;
    let (place, role) = (
        title[..index].trim(),
        title[index + separator.len()..].trim(),
    );
    let location = location.trim();
    if place.is_empty() || location.is_empty() || role.is_empty() {
        return None;
    }
    let place = normalize_job_search(place);
    let first = location.split([',', ';']).next()?.trim();
    if place != normalize_job_search(first) && place != normalize_job_search(location) {
        return None;
    }
    let words = title_words(title_without_location(role, location));
    (words.len() >= 2).then_some(words)
}

/// Revisit only rows that can acquire the new key. The regular indexer
/// then compares them to existing peers and respects saved decisions.
/// Read bounded pages before changing the table being scanned.
pub(super) fn requeue_location_prefixes(tx: &rusqlite::Transaction<'_>) -> rusqlite::Result<()> {
    let mut page = tx.prepare(
        "SELECT i.job_id,j.title,j.location FROM job_employer_indexed i
         JOIN jobs j ON j.id=i.job_id WHERE i.job_id>?1 AND j.location<>''
         AND j.title GLOB '*[-–—|]*' ORDER BY i.job_id LIMIT 64",
    )?;
    let mut invalidate = tx.prepare("DELETE FROM job_employer_indexed WHERE job_id=?1")?;
    let mut cursor = String::new();
    loop {
        let rows = page
            .query_map([&cursor], |row| {
                let title: String = row.get(1)?;
                let location: String = row.get(2)?;
                Ok((
                    row.get::<_, String>(0)?,
                    prefixed_role(&title, &location).is_some(),
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        if rows.is_empty() {
            return Ok(());
        }
        for (id, changed) in rows {
            if changed {
                invalidate.execute([&id])?;
            }
            cursor = id;
        }
    }
}

/// Populate the v77 lookup from indexed rows in bounded pages. Previously
/// crowded records with a peer are reconsidered by the normal idle worker.
/// The caller owns the migration transaction, including coverage invalidation.
pub(super) fn backfill_role_keys(tx: &rusqlite::Transaction<'_>) -> rusqlite::Result<()> {
    let mut page = tx.prepare(
        "SELECT i.job_id,j.employer,j.title,j.location FROM job_employer_indexed i
         JOIN jobs j ON j.id=i.job_id WHERE i.job_id>?1 ORDER BY i.job_id LIMIT 64",
    )?;
    let mut save = tx.prepare("UPDATE job_employer_indexed SET role_key=?2 WHERE job_id=?1")?;
    let mut cursor = String::new();
    loop {
        let rows = page
            .query_map([&cursor], |row| {
                let employer: String = row.get(1)?;
                let title: String = row.get(2)?;
                let location: String = row.get(3)?;
                let words = title_words(title_without_location(&title, &location));
                Ok((
                    row.get::<_, String>(0)?,
                    role_key(&employer_words(&employer), &words),
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        if rows.is_empty() {
            break;
        }
        for (id, key) in rows {
            save.execute(params![id, key])?;
            cursor = id;
        }
    }
    tx.execute_batch(
        "DELETE FROM job_employer_indexed WHERE job_id IN (
           SELECT i.job_id FROM job_employer_indexed i
           JOIN job_duplicate_coverage c ON c.job_id=i.job_id
           WHERE c.status='bounded' AND EXISTS (
             SELECT 1 FROM job_employer_indexed peer
             WHERE peer.role_key=i.role_key AND peer.job_id<>i.job_id
           )
         );",
    )
}

/// A candidate key only: unrelated employers can share initials. Keep the
/// original word order, and reject long or non-ASCII abbreviations instead of
/// inventing transliterations.
fn employer_acronym(s: &str) -> Option<String> {
    let raw: Vec<String> = s
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .filter(|word| {
            !matches!(
                word.as_str(),
                "inc"
                    | "incorporated"
                    | "ltd"
                    | "limited"
                    | "llc"
                    | "gmbh"
                    | "corp"
                    | "corporation"
                    | "company"
                    | "plc"
                    | "ag"
                    | "bv"
                    | "nv"
                    | "sa"
                    | "sas"
                    | "sarl"
                    | "srl"
                    | "spa"
                    | "pty"
                    | "oy"
                    | "ab"
                    | "kg"
            )
        })
        .collect();
    let acronym = if raw.len() == 1 {
        raw[0].clone()
    } else if (2..=6).contains(&raw.len()) {
        raw.iter().filter_map(|word| word.chars().next()).collect()
    } else {
        return None;
    };
    (acronym.len() >= 2
        && acronym.len() <= 6
        && acronym.bytes().all(|byte| byte.is_ascii_lowercase()))
    .then_some(acronym)
}

impl Store {
    /// Record the current identity from a fetched Greenhouse board in the listing transaction.
    pub fn set_greenhouse_posting_ids(
        &self,
        job: &JobIdentityId,
        board: &str,
        ids: Option<GreenhousePostingIds>,
    ) -> rusqlite::Result<()> {
        match ids {
            Some(ids) => {
                self.conn.execute(
                    "INSERT INTO greenhouse_posting_ids(job_id,listing_url,board,posting_id,internal_job_id)
                     SELECT id,canonical_url,?2,?3,?4 FROM jobs
                     WHERE id=?1 AND source='greenhouse' AND canonical_url IS NOT NULL
                     ON CONFLICT(job_id) DO UPDATE SET listing_url=excluded.listing_url,board=excluded.board,
                       posting_id=excluded.posting_id,internal_job_id=excluded.internal_job_id
                     WHERE listing_url<>excluded.listing_url OR board<>excluded.board
                       OR posting_id<>excluded.posting_id OR internal_job_id<>excluded.internal_job_id",
                    params![job.as_str(), board, ids.post.to_string(), ids.job.to_string()],
                )?;
            }
            None => {
                self.conn.execute(
                    "DELETE FROM greenhouse_posting_ids WHERE job_id=?1",
                    [job.as_str()],
                )?;
            }
        }
        Ok(())
    }

    /// Add a usable identifier and refresh its review candidates atomically.
    pub fn add_requisition_and_refresh(&self, job: &StoredJob) -> rusqlite::Result<bool> {
        let transaction = self.conn.unchecked_transaction()?;
        let Some(mut current) = self.get_job(&job.id)? else {
            return Ok(false);
        };
        let Some(identifier) =
            job.requisition_id.as_deref().map(str::trim).filter(|id| {
                !id.is_empty() && !is_requisition_reference_label(&current.source, id)
            })
        else {
            return Ok(false);
        };
        if current.title != job.title
            || current.employer != job.employer
            || current.canonical_url != job.canonical_url
            || current.source != job.source
            || current.requisition_id.as_deref().is_some_and(|id| {
                !id.trim().is_empty() && !is_requisition_reference_label(&current.source, id)
            })
        {
            return Ok(false);
        }
        transaction.execute(
            "UPDATE jobs SET requisition_id=?2 WHERE id=?1",
            params![current.id.as_str(), identifier],
        )?;
        current.requisition_id = Some(identifier.to_owned());
        self.find_possible_duplicates(&current)?;
        transaction.commit()?;
        Ok(true)
    }

    /// Compares the supplied job against bounded employer, title and requisition candidates and
    /// records review suggestions. Exact application links are recorded independently of
    /// the text candidate budget. The return value covers scored pairs. Use
    /// [Self::duplicate_review_page] for all saved suggestions.
    /// # Errors
    /// Reports lookup, comparison-state or persistence failure.
    pub fn find_possible_duplicates(
        &self,
        job: &StoredJob,
    ) -> rusqlite::Result<Vec<PossibleDuplicate>> {
        self.find_possible_duplicates_in_batch(job, &mut DuplicateBatch::default())
    }

    /// Index `job` as in [Self::find_possible_duplicates], sharing only derived
    /// description words in the caller's short-lived `batch`.
    /// # Errors
    /// Reports lookup, comparison-state or persistence failure.
    pub fn find_possible_duplicates_in_batch(
        &self,
        job: &StoredJob,
        batch: &mut DuplicateBatch,
    ) -> rusqlite::Result<Vec<PossibleDuplicate>> {
        let employer_tokens = employer_words(&job.employer);
        let mut tokens: Vec<String> = employer_tokens
            .iter()
            .filter(|word| word.chars().count() >= 2 && word.len() <= 64)
            .cloned()
            .collect();
        tokens.sort_by(|a, b| {
            b.chars()
                .count()
                .cmp(&a.chars().count())
                .then_with(|| a.cmp(b))
        });
        let acronym = employer_acronym(&job.employer);
        let token_limit = if acronym.is_some() { 7 } else { 8 };
        let mut bounded = tokens.len() > token_limit;
        tokens.truncate(token_limit);
        if let Some(key) = &acronym {
            tokens.push(format!("@acr:{key}"));
        }
        // Mark complete only after comparisons finish, so interrupted indexing is retried.
        self.conn.execute(
            "DELETE FROM job_employer_indexed WHERE job_id=?1",
            [job.id.as_str()],
        )?;
        self.conn.execute(
            "DELETE FROM job_duplicate_coverage WHERE job_id=?1",
            [job.id.as_str()],
        )?;
        self.conn.execute(
            "DELETE FROM job_employer_tokens WHERE job_id=?1",
            [job.id.as_str()],
        )?;
        for token in &tokens {
            self.conn.execute(
                "INSERT INTO job_employer_tokens(job_id,token) VALUES(?1,?2)",
                params![job.id.as_str(), token],
            )?;
        }
        let missing_employer = tokens.is_empty();
        let usable_requisition = Requisition::from(job).value();
        let canonical_url = job
            .canonical_url
            .as_deref()
            .filter(|url| !url.trim().is_empty());
        if missing_employer && usable_requisition.is_none() && canonical_url.is_none() {
            self.conn.execute("INSERT INTO job_duplicate_coverage(job_id,status,candidates) VALUES(?1,'missing_employer',0)", [job.id.as_str()])?;
            self.conn.execute(
                "INSERT INTO job_employer_indexed(job_id) VALUES(?1)",
                [job.id.as_str()],
            )?;
            return Ok(Vec::new());
        }
        // Load and tokenize descriptions only when the title alone does not
        // already make the pair a review candidate. This keeps routine index
        // work bounded without losing the different-title comparison path.
        let mut description_words: Option<BTreeSet<String>> = None;
        let mut candidates = Vec::new();
        let mut seen = BTreeSet::new();
        // The exact saved URL is a candidate signal, not proof of identity:
        // some sites reuse a generic application URL for multiple positions.
        if let Some(url) = canonical_url {
            if job.source == "greenhouse" {
                record_post_pairs(&self.conn, job.id.as_str(), url)?;
            }
            record_link_pairs(
                &self.conn,
                "WHERE r.application_url=?1 AND copy.id=?2",
                params![url, job.id.as_str()],
            )?;
            let mut stmt = self.conn.prepare("SELECT j.id,j.title,j.employer,j.location,j.state,j.canonical_url,j.content_hash,j.first_seen,j.last_seen,j.remote,j.source,j.requisition_id,j.posted_at FROM jobs j INDEXED BY jobs_canonical_url_lookup WHERE j.canonical_url=?1 AND j.id<>?2 ORDER BY COALESCE(j.last_seen,'') DESC,j.id ASC LIMIT 200")?;
            for row in stmt.query_map(params![url, job.id.as_str()], Self::row_to_job)? {
                let other = row?;
                if seen.insert(other.id.as_str().to_owned()) {
                    candidates.push(other);
                }
                if candidates.len() >= 200 {
                    bounded = true;
                    break;
                }
            }
        }
        // An exact requisition is a stronger review signal than arbitrary ID
        // order. Reserve candidate slots for it across all employer tokens
        // before spending the shared 200-candidate budget on general matches.
        if let Some(requisition) = usable_requisition.filter(|_| candidates.len() < 200) {
            let normalized = requisition.to_ascii_lowercase();
            let mut exact = self.conn.prepare("SELECT j.id,j.title,j.employer,j.location,j.state,j.canonical_url,j.content_hash,j.first_seen,j.last_seen,j.remote,j.source,j.requisition_id,j.posted_at FROM jobs j INDEXED BY jobs_requisition_lookup JOIN job_employer_tokens t ON t.job_id=j.id WHERE lower(trim(j.requisition_id))=?1 AND t.token=?2 AND j.id<>?3 ORDER BY j.id LIMIT 200")?;
            for token in &tokens {
                for row in exact.query_map(
                    params![normalized, token, job.id.as_str()],
                    Self::row_to_job,
                )? {
                    let other = row?;
                    if seen.insert(other.id.as_str().to_owned()) {
                        candidates.push(other);
                    }
                    if candidates.len() >= 200 {
                        bounded = true;
                        break;
                    }
                }
                if candidates.len() >= 200 {
                    break;
                }
            }
        }
        // Also consider the same requisition under different employer names.
        // The shared candidate cap applies; dissimilar employers need strong
        // description corroboration below and are never merged automatically.
        if let Some(requisition) = usable_requisition.filter(|_| candidates.len() < 200) {
            let mut stmt = self.conn.prepare("SELECT j.id,j.title,j.employer,j.location,j.state,j.canonical_url,j.content_hash,j.first_seen,j.last_seen,j.remote,j.source,j.requisition_id,j.posted_at FROM jobs j INDEXED BY jobs_requisition_lookup WHERE lower(trim(j.requisition_id))=?1 AND j.id<>?2 ORDER BY j.id LIMIT 200")?;
            let mut count = 0usize;
            let mut additional = 0usize;
            for row in stmt.query_map(
                params![requisition.to_ascii_lowercase(), job.id.as_str()],
                Self::row_to_job,
            )? {
                count += 1;
                let other = row?;
                if !seen.contains(other.id.as_str()) {
                    // Do not let a widely reused identifier consume the
                    // entire budget before ordinary employer comparisons.
                    if !missing_employer && additional >= 50 {
                        bounded = true;
                        break;
                    }
                    seen.insert(other.id.as_str().to_owned());
                    candidates.push(other);
                    additional += 1;
                }
                if candidates.len() >= 200 {
                    bounded = true;
                    break;
                }
            }
            if count >= 200 {
                bounded = true;
            }
        }
        let mut stmt = self.conn.prepare("SELECT j.id,j.title,j.employer,j.location,j.state,j.canonical_url,j.content_hash,j.first_seen,j.last_seen,j.remote,j.source,j.requisition_id,j.posted_at FROM job_employer_tokens t JOIN jobs j ON j.id=t.job_id WHERE t.token=?1 AND j.id<>?2 ORDER BY j.id LIMIT 200")?;
        for token in &tokens {
            if candidates.len() >= 200 {
                break;
            }
            let rows = stmt.query_map(params![token, job.id.as_str()], Self::row_to_job)?;
            let mut token_count = 0usize;
            for row in rows {
                token_count += 1;
                let other = row?;
                if seen.insert(other.id.as_str().to_owned()) {
                    candidates.push(other);
                }
                if candidates.len() >= 200 {
                    bounded = true;
                    break;
                }
            }
            if token_count >= 200 {
                bounded = true;
            }
            if candidates.len() >= 200 {
                break;
            }
        }
        // Older dotted-initial-only employers were marked missing because each
        // indexed token was one character. Scan that bounded bucket when a
        // single compact acronym could correspond to one of those records.
        if tokens
            .iter()
            .filter(|token| !token.starts_with("@acr:"))
            .count()
            == 1
            && tokens[0].chars().count() <= 10
            && candidates.len() < 200
        {
            let mut stmt = self.conn.prepare("SELECT j.id,j.title,j.employer,j.location,j.state,j.canonical_url,j.content_hash,j.first_seen,j.last_seen,j.remote,j.source,j.requisition_id,j.posted_at FROM job_duplicate_coverage c JOIN jobs j ON j.id=c.job_id WHERE c.status='missing_employer' AND j.id<>?1 ORDER BY j.id LIMIT 200")?;
            let mut count = 0usize;
            for row in stmt.query_map([job.id.as_str()], Self::row_to_job)? {
                count += 1;
                let other = row?;
                if seen.insert(other.id.as_str().to_owned()) {
                    candidates.push(other);
                }
                if candidates.len() >= 200 {
                    bounded = true;
                    break;
                }
            }
            if count >= 200 {
                bounded = true;
            }
        }
        let source_title_words = title_words(&job.title);
        let source_core_words = title_words(title_without_location(&job.title, &job.location));
        let role = role_key(&employer_tokens, &source_core_words);
        let prefixed = prefixed_role(&job.title, &job.location)
            .and_then(|terms| role_key(&employer_tokens, &terms))
            .filter(|key| Some(key) != role.as_ref());
        // A busy employer can exhaust the general pass before a related role
        // appears in ID order. Keep every earlier candidate and probe one
        // additional indexed page, without reading unrelated descriptions.
        if let Some(key) = role.as_deref().filter(|_| bounded && !missing_employer) {
            let mut peers = self.conn.prepare(
                "SELECT j.id,j.title,j.employer,j.location,j.state,j.canonical_url,j.content_hash,
                        j.first_seen,j.last_seen,j.remote,j.source,j.requisition_id,j.posted_at
                 FROM job_employer_indexed i INDEXED BY duplicate_role_lookup
                 JOIN jobs j ON j.id=i.job_id
                 WHERE i.role_key=?1 AND i.job_id<>?2 ORDER BY i.job_id LIMIT 200",
            )?;
            for other in peers.query_map(params![key, job.id.as_str()], Self::row_to_job)? {
                let other = other?;
                if seen.insert(other.id.as_str().to_owned()) {
                    candidates.push(other);
                }
            }

            // One additional page for the two directions of a prefix match.
            // A plain title only needs the sparse index. A prefixed title
            // also looks up plain peers. Never displace primary candidates.
            let mut variants = self.conn.prepare(
                "SELECT j.id,j.title,j.employer,j.location,j.state,j.canonical_url,j.content_hash,
                        j.first_seen,j.last_seen,j.remote,j.source,j.requisition_id,j.posted_at
                 FROM (
                    SELECT job_id FROM job_employer_indexed INDEXED BY duplicate_prefixed_role_lookup
                    WHERE prefixed_role_key=?1 AND job_id<>?3
                    UNION ALL
                    SELECT job_id FROM job_employer_indexed INDEXED BY duplicate_role_lookup
                    WHERE role_key=?2 AND job_id<>?3
                    ORDER BY job_id LIMIT 200
                 ) peer JOIN jobs j ON j.id=peer.job_id",
            )?;
            let lookup = prefixed.as_deref().unwrap_or(key);
            for row in
                variants.query_map(params![lookup, prefixed, job.id.as_str()], Self::row_to_job)?
            {
                let other = row?;
                if seen.insert(other.id.as_str().to_owned()) {
                    candidates.push(other);
                }
            }
        }
        let candidate_count = candidates.len();
        let mut result = Vec::new();
        for other in candidates {
            let other_employer = employer_words(&other.employer);
            let employer_score = overlap(&employer_tokens, &other_employer);
            let same_acronym = acronym
                .as_ref()
                .is_some_and(|key| employer_acronym(&other.employer).as_ref() == Some(key));
            let requisitions = compare_requisitions(job.into(), (&other).into());
            let same_requisition = requisitions.matches();
            let same_url =
                canonical_url.is_some_and(|url| other.canonical_url.as_deref() == Some(url));
            // An exact identifier with a related employer is a review signal,
            // not proof: different employers may reuse identifiers.
            let missing_employer_pair = employer_tokens.is_empty() || other_employer.is_empty();
            let dissimilar_employers =
                !missing_employer_pair && employer_score < 40 && !same_acronym;
            if employer_score < 65
                && !(same_requisition && employer_score >= 40)
                && !same_acronym
                && !same_requisition
                && !same_url
            {
                continue;
            }
            let raw_score = overlap(&source_title_words, &title_words(&other.title));
            let core_score = overlap(
                &source_core_words,
                &title_words(title_without_location(&other.title, &other.location)),
            );
            let score = raw_score.max(core_score);
            let description_score = if score < 65 || dissimilar_employers {
                if description_words.is_none() {
                    let description = self.job_description(&job.id)?.unwrap_or_default();
                    description_words = Some(normalized_description_words(&description));
                }
                let source_words = description_words.as_ref().expect("description was loaded");
                if source_words.len() >= 20 {
                    let other_description = self.job_description(&other.id)?.unwrap_or_default();
                    batch.description_score(source_words, other_description)
                } else {
                    None
                }
            } else {
                None
            };
            let description_overlap = description_score.unwrap_or(0);
            if dissimilar_employers && description_overlap < 85 && !same_url {
                continue;
            }
            // Requisition identifiers can be reused across unrelated employers;
            // missing employer data requires independent textual corroboration.
            if missing_employer_pair
                && same_requisition
                && score < 65
                && description_overlap < 85
                && !same_url
            {
                continue;
            }
            if score < 65
                && !(score >= 30 && description_overlap >= 75)
                && description_overlap < 85
                && !same_requisition
                && !same_url
            {
                continue;
            }
            let (job_a, job_b) = if job.id.as_str() < other.id.as_str() {
                (job.id.as_str(), other.id.as_str())
            } else {
                (other.id.as_str(), job.id.as_str())
            };
            let description_evidence = description_score
                .map(|value| format!("description overlap {value}%"))
                .unwrap_or_else(|| {
                    if score >= 65 {
                        "description not compared".into()
                    } else {
                        "description unavailable or too short".into()
                    }
                });
            let mut reason = format!("Employer token overlap {employer_score}%. Title overlap {score}%, {description_evidence}.");
            if core_score > raw_score {
                reason
                    .push_str(" Title comparison omitted an explicitly matching location suffix.");
            }
            if same_url {
                reason
                    .push_str(" Exact application URL matches. One URL may serve different jobs.");
            }
            if requisitions == RequisitionEvidence::Matching {
                reason.push_str(" Matching requisition identifiers.");
            }
            if same_acronym && employer_score < 65 {
                reason.push_str(" Matching initials can belong to different employers.");
            }
            if missing_employer_pair {
                reason.push_str(" Employer missing. Unrelated employers can reuse identifiers.");
            }
            if dissimilar_employers {
                reason.push_str(" Employer names differ. Review both listings.");
            }
            reason.push_str(" Review location, duties and identifiers.");
            self.conn.execute("INSERT INTO possible_duplicates(job_a,job_b,score,reason,status) VALUES(?1,?2,?3,?4,'pending') ON CONFLICT(job_a,job_b) DO UPDATE SET score=excluded.score,reason=CASE WHEN possible_duplicates.status='pending' AND possible_duplicates.reason LIKE 'Listing changed after duplicate review; review again.%' THEN 'Listing changed after duplicate review; review again. ' || excluded.reason ELSE excluded.reason END", params![job_a,job_b,score,reason])?;
            let (status, preferred_job, stored_reason, revision) = self.conn.query_row(
                "SELECT status,preferred_job,reason,revision FROM possible_duplicates WHERE job_a=?1 AND job_b=?2",
                params![job_a, job_b],
                |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?, r.get(3)?)),
            )?;
            let previous_decision = if status == "pending"
                && stored_reason.starts_with("Listing changed after duplicate review;")
            {
                self.latest_duplicate_reopen(job_a, job_b)?
            } else {
                None
            };
            let mut pair = PossibleDuplicate {
                job_a: job_a.into(),
                job_b: job_b.into(),
                score,
                revision,
                reason: stored_reason,
                publisher_relationship: None,
                status,
                preferred_job,
                previous_decision,
            };
            expose_recoverable_decision(&mut pair);
            note_requisition_evidence(&mut pair, requisitions);
            result.push(pair);
        }
        self.conn.execute(
            "INSERT INTO job_duplicate_coverage(job_id,status,candidates) VALUES(?1,?2,?3)",
            params![
                job.id.as_str(),
                if missing_employer {
                    "missing_employer"
                } else if bounded {
                    "bounded"
                } else {
                    "complete"
                },
                candidate_count as i64
            ],
        )?;
        self.conn.execute(
            "INSERT INTO job_employer_indexed(job_id,role_key,prefixed_role_key) VALUES(?1,?2,?3)",
            params![job.id.as_str(), role, prefixed],
        )?;
        Ok(result)
    }

    /// Make a dedicated background index connection yield immediately to another writer.
    pub fn configure_nonblocking_duplicate_indexer(&self) -> rusqlite::Result<()> {
        self.set_busy_timeout(std::time::Duration::ZERO)
    }

    /// Returns whether the supplied database error represents busy/locked contention.
    pub fn duplicate_index_is_busy(error: &rusqlite::Error) -> bool {
        crate::is_database_busy(error)
    }

    /// Index one job or advance one bounded legacy-recheck page.
    pub fn index_next_duplicate_job(&self, after: &str) -> rusqlite::Result<Option<String>> {
        Ok(self.index_next_duplicate_step(after)?.cursor)
    }

    /// Atomically indexes one job or advances one bounded legacy-recheck page after the cursor.
    /// Returns next cursor, comparison and pending-work flags.
    /// # Errors
    /// Reports lookup, comparison-state or transaction failure.
    pub fn index_next_duplicate_step(&self, after: &str) -> rusqlite::Result<DuplicateIndexStep> {
        // A periodic idle poll must not reserve the writer while the user is
        // saving a job. New work committed after this read remains pending for
        // the next poll. All actual changes still recheck inside the transaction.
        if after.is_empty() && !self.duplicate_index_pending()? {
            return Ok(DuplicateIndexStep {
                cursor: None,
                compared: false,
                more_pending: false,
            });
        }
        // One idle indexing step is atomic: partial pair updates and index
        // markers roll back together if any comparison or write fails.
        let transaction = rusqlite::Transaction::new_unchecked(
            &self.conn,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        let cursor: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM meta WHERE key='duplicate_cross_employer_cursor'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        let mut next = None;
        let mut progressed = None;
        if let Some(cursor) = cursor {
            let mut page = self
                .conn
                .prepare("SELECT id FROM jobs WHERE id>?1 ORDER BY id LIMIT 64")?;
            let ids = page
                .query_map([&cursor], |row| row.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            if let Some(last) = ids.last() {
                next = self.conn.query_row("SELECT j.id,j.title,j.employer,j.location,j.state,j.canonical_url,j.content_hash,j.first_seen,j.last_seen,j.remote,j.source,j.requisition_id,j.posted_at FROM jobs j LEFT JOIN job_descriptions d ON d.job_id=j.id WHERE j.id>?1 AND j.id<=?2 AND (NOT EXISTS (SELECT 1 FROM job_employer_indexed i WHERE i.job_id=j.id) OR (length(CAST(trim(j.requisition_id) AS BLOB))>=3 AND trim(j.employer)<>'' AND d.content IS NOT NULL AND d.content<>'')) ORDER BY j.id LIMIT 1", params![cursor, last], Self::row_to_job).optional()?;
                let advanced = next.as_ref().map(|job| job.id.as_str()).unwrap_or(last);
                self.conn.execute(
                    "UPDATE meta SET value=?1 WHERE key='duplicate_cross_employer_cursor'",
                    [advanced],
                )?;
                if next.is_none() {
                    progressed = Some(last.clone());
                }
            } else {
                self.conn.execute(
                    "DELETE FROM meta WHERE key='duplicate_cross_employer_cursor'",
                    [],
                )?;
            }
        } else if let Some(job) = self.conn.query_row("SELECT j.id,j.title,j.employer,j.location,j.state,j.canonical_url,j.content_hash,j.first_seen,j.last_seen,j.remote,j.source,j.requisition_id,j.posted_at FROM jobs j WHERE j.id>?1 AND NOT EXISTS (SELECT 1 FROM job_employer_indexed i WHERE i.job_id=j.id) ORDER BY j.id LIMIT 1", [after], Self::row_to_job).optional()? {
            next = Some(job);
        } else if let Some(cursor) = self
            .conn
            .query_row(
                "SELECT value FROM meta WHERE key='duplicate_title_level_cursor'",
                [],
                |row| row.get::<_, String>(0),
            )
            .optional()?
        {
            let mut page = self
                .conn
                .prepare("SELECT id,title FROM jobs WHERE id>?1 ORDER BY id LIMIT 64")?;
            let jobs = page
                .query_map([&cursor], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            if let Some((last, _)) = jobs.last() {
                let candidate = jobs.iter().find(|(_, title)| {
                    title_words(title)
                        .iter()
                        .any(|term| matches!(term.as_str(), "1" | "2" | "3" | "4" | "5"))
                });
                let advanced = candidate.map(|(id, _)| id).unwrap_or(last);
                self.conn.execute(
                    "UPDATE meta SET value=?1 WHERE key='duplicate_title_level_cursor'",
                    [advanced],
                )?;
                if candidate.is_some() {
                    next = self.conn.query_row("SELECT id,title,employer,location,state,canonical_url,content_hash,first_seen,last_seen,remote,source,requisition_id,posted_at FROM jobs WHERE id=?1", [advanced], Self::row_to_job).optional()?;
                } else {
                    progressed = Some(last.clone());
                }
            } else {
                self.conn.execute(
                    "DELETE FROM meta WHERE key='duplicate_title_level_cursor'",
                    [],
                )?;
            }
        } else if let Some(cursor) = self
            .conn
            .query_row(
                "SELECT value FROM meta WHERE key='duplicate_unicode_location_cursor'",
                [],
                |row| row.get::<_, String>(0),
            )
            .optional()?
        {
            let mut page = self.conn.prepare(
                "SELECT id,location FROM jobs WHERE id>?1 ORDER BY id LIMIT 64",
            )?;
            let jobs = page
                .query_map([&cursor], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            if let Some((last, _)) = jobs.last() {
                let candidate = jobs.iter().find(|(_, location)| !location.is_ascii());
                let advanced = candidate.map(|(id, _)| id).unwrap_or(last);
                self.conn.execute(
                    "UPDATE meta SET value=?1 WHERE key='duplicate_unicode_location_cursor'",
                    [advanced],
                )?;
                if candidate.is_some() {
                    next = self.conn.query_row("SELECT id,title,employer,location,state,canonical_url,content_hash,first_seen,last_seen,remote,source,requisition_id,posted_at FROM jobs WHERE id=?1", [advanced], Self::row_to_job).optional()?;
                } else {
                    progressed = Some(last.clone());
                }
            } else {
                self.conn.execute(
                    "DELETE FROM meta WHERE key='duplicate_unicode_location_cursor'",
                    [],
                )?;
            }
        }
        let compared = next.is_some();
        let indexed = if let Some(job) = next {
            let id = job.id.as_str().to_owned();
            self.find_possible_duplicates(&job)?;
            Some(id)
        } else {
            progressed
        };
        let more_pending = if indexed.is_none() {
            self.duplicate_index_pending()?
        } else {
            true
        };
        transaction.commit()?;
        Ok(DuplicateIndexStep {
            cursor: indexed,
            compared,
            more_pending,
        })
    }

    /// Returns whether any saved indexing marker is missing or a legacy comparison cursor remains.
    /// # Errors
    /// Reports a database query or row decoding failure.
    pub fn duplicate_index_pending(&self) -> rusqlite::Result<bool> {
        self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM meta WHERE key IN (?1,?2,?3)) OR EXISTS (
               SELECT 1 FROM jobs j WHERE NOT EXISTS (
                 SELECT 1 FROM job_employer_indexed i WHERE i.job_id=j.id
               )
             )",
            RECHECK_CURSORS,
            |row| row.get(0),
        )
    }

    /// Counts are about bounded comparison work, not proof that every duplicate
    /// was identified. Missing rows represent pending indexing.
    pub fn duplicate_coverage_counts(&self) -> rusqlite::Result<(u64, u64, u64, u64)> {
        self.conn.query_row(DUPLICATE_COVERAGE, [], coverage_counts)
    }

    /// Read the displayed counts and the revision they describe in one statement.
    pub fn duplicate_coverage_snapshot(&self) -> rusqlite::Result<DuplicateCoverageSnapshot> {
        self.conn.query_row(DUPLICATE_COVERAGE, [], |row| {
            Ok(DuplicateCoverageSnapshot {
                counts: coverage_counts(row)?,
                revision: row.get(4)?,
            })
        })
    }
    /// Returns the persisted revision for duplicate comparison coverage.
    /// # Errors
    /// Reports a database query or row decoding failure.
    pub fn duplicate_coverage_revision(&self) -> rusqlite::Result<i64> {
        self.conn.query_row(
            "SELECT CAST(value AS INTEGER) FROM meta WHERE key='duplicate_coverage_revision'",
            [],
            |row| row.get(0),
        )
    }

    /// Gather bounded, undecided employer or requisition neighbors for review.
    /// A shared requisition alone is only a candidate, never a duplicate decision.
    pub fn duplicate_neighbors(&self, id: &str) -> rusqlite::Result<(Vec<StoredJob>, bool)> {
        let source = match waypoint_domain::JobIdentityId::new(id) {
            Ok(id) => self.get_job(&id)?,
            Err(_) => None,
        };
        let source_requisition = source
            .as_ref()
            .and_then(|job| Requisition::from(job).value());
        let mut tokens = self.conn.prepare("SELECT token FROM job_employer_tokens WHERE job_id=?1 ORDER BY length(token) DESC,token LIMIT 8")?;
        let tokens = tokens
            .query_map([id], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut counts = BTreeMap::<String, usize>::new();
        let mut truncated = false;
        for token in tokens {
            let mut stmt = self.conn.prepare("SELECT t.job_id FROM job_employer_tokens t WHERE t.token=?1 AND t.job_id<>?2 AND NOT EXISTS (SELECT 1 FROM possible_duplicates p WHERE (p.job_a=?2 AND p.job_b=t.job_id) OR (p.job_b=?2 AND p.job_a=t.job_id)) ORDER BY t.job_id LIMIT 101")?;
            let rows = stmt.query_map(params![token, id], |r| r.get::<_, String>(0))?;
            for (index, row) in rows.enumerate() {
                let other = row?;
                if index == 100 {
                    truncated = true;
                    break;
                }
                *counts.entry(other).or_default() += 1;
            }
        }
        if let Some(requisition) = source_requisition {
            let mut stmt = self.conn.prepare("SELECT j.id FROM jobs j INDEXED BY jobs_requisition_lookup WHERE lower(trim(j.requisition_id))=?1 AND j.id<>?2 AND NOT EXISTS (SELECT 1 FROM possible_duplicates p WHERE (p.job_a=?2 AND p.job_b=j.id) OR (p.job_b=?2 AND p.job_a=j.id)) ORDER BY j.id LIMIT 101")?;
            for (index, row) in stmt
                .query_map(params![requisition.to_ascii_lowercase(), id], |r| {
                    r.get::<_, String>(0)
                })?
                .enumerate()
            {
                if index == 100 {
                    truncated = true;
                    break;
                }
                counts.entry(row?).or_default();
            }
        }
        let mut ranked: Vec<_> = counts.into_iter().collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        truncated |= ranked.len() > 12;
        let prioritize = ranked.len() > 12;
        let mut result = Vec::new();
        let mut candidates = Vec::new();
        for (candidate, count) in ranked {
            if let Ok(id) = waypoint_domain::JobIdentityId::new(&candidate) {
                if let Some(job) = self.get_job(&id)? {
                    if !prioritize || result.len() < 4 {
                        result.push(job);
                        continue;
                    }
                    let title = source
                        .as_ref()
                        .map_or(0, |source| job_title_score(source, &job));
                    let requisition = source.as_ref().is_some_and(|source| {
                        compare_requisitions(source.into(), (&job).into()).matches()
                    });
                    candidates.push((job, count, title, requisition));
                    candidates.sort_by(
                        |(a, a_count, a_title, a_req), (b, b_count, b_title, b_req)| {
                            b_req
                                .cmp(a_req)
                                .then_with(|| b_title.cmp(a_title))
                                .then_with(|| b_count.cmp(a_count))
                                .then_with(|| a.id.as_str().cmp(b.id.as_str()))
                        },
                    );
                    candidates.truncate(8);
                }
            }
        }
        // Preserve a small set selected only by employer evidence, so title
        // changes cannot exclude all semantically equivalent roles.
        result.extend(candidates.into_iter().map(|(job, _, _, _)| job));
        Ok((result, truncated))
    }

    /// Keyset page over employer and requisition neighbors, bounded per index.
    pub fn duplicate_neighbors_page(
        &self,
        id: &str,
        after: &str,
    ) -> rusqlite::Result<(Vec<StoredJob>, Option<String>)> {
        let mut stmt = self.conn.prepare("SELECT token FROM job_employer_tokens WHERE job_id=?1 ORDER BY length(token) DESC,token LIMIT 8")?;
        let tokens = stmt
            .query_map([id], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut ids = BTreeSet::new();
        let mut candidates = self.conn.prepare("SELECT t.job_id FROM job_employer_tokens t WHERE t.token=?1 AND t.job_id<>?2 AND t.job_id>?3 ORDER BY t.job_id LIMIT 13")?;
        for token in tokens {
            for candidate in
                candidates.query_map(params![token, id, after], |row| row.get::<_, String>(0))?
            {
                ids.insert(candidate?);
            }
        }
        let requisition: Option<(Option<String>, String)> = self
            .conn
            .query_row(
                "SELECT requisition_id,source FROM jobs WHERE id=?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        if let Some(requisition) = requisition.as_ref().and_then(|(id, source)| {
            Requisition {
                id: id.as_deref(),
                source: Some(source),
                url: None,
            }
            .value()
        }) {
            let mut exact = self.conn.prepare("SELECT j.id FROM jobs j INDEXED BY jobs_requisition_lookup WHERE lower(trim(j.requisition_id))=?1 AND j.id<>?2 AND j.id>?3 ORDER BY j.id LIMIT 13")?;
            for candidate in exact.query_map(
                params![requisition.to_ascii_lowercase(), id, after],
                |row| row.get::<_, String>(0),
            )? {
                ids.insert(candidate?);
            }
        }
        let more = ids.len() > 12;
        let mut jobs = Vec::new();
        let mut last = None;
        for candidate in ids.into_iter().take(12) {
            last = Some(candidate.clone());
            let decided: bool = self.conn.query_row("SELECT EXISTS(SELECT 1 FROM possible_duplicates WHERE (job_a=?1 AND job_b=?2) OR (job_a=?2 AND job_b=?1))", params![id, candidate], |row| row.get(0))?;
            if !decided {
                if let Ok(candidate_id) = waypoint_domain::JobIdentityId::new(&candidate) {
                    if let Some(job) = self.get_job(&candidate_id)? {
                        jobs.push(job);
                    }
                }
            }
        }
        let next = if more { last } else { None };
        Ok((jobs, next))
    }

    /// Scan one primary-key page without relying on employer or requisition
    /// similarity. Returned records are candidates only, not duplicate claims.
    pub fn duplicate_all_jobs_page(
        &self,
        id: &str,
        after: &str,
    ) -> rusqlite::Result<(Vec<StoredJob>, Option<String>)> {
        let mut stmt = self
            .conn
            .prepare("SELECT id FROM jobs WHERE id>?1 AND id<>?2 ORDER BY id LIMIT 13")?;
        let ids = stmt
            .query_map(params![after, id], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let more = ids.len() > 12;
        let mut jobs = Vec::new();
        let mut last = None;
        for candidate in ids.into_iter().take(12) {
            last = Some(candidate.clone());
            let decided: bool = self.conn.query_row("SELECT EXISTS(SELECT 1 FROM possible_duplicates WHERE (job_a=?1 AND job_b=?2) OR (job_a=?2 AND job_b=?1))", params![id, candidate], |row| row.get(0))?;
            if !decided {
                if let Ok(candidate_id) = waypoint_domain::JobIdentityId::new(&candidate) {
                    if let Some(job) = self.get_job(&candidate_id)? {
                        jobs.push(job);
                    }
                }
            }
        }
        Ok((jobs, if more { last } else { None }))
    }

    /// Atomically attempts to add the supplied counterpart IDs and reasons as possible pairs,
    /// excluding self. Returns the number inserted, not decisions.
    /// # Errors
    /// Reports a database write or transaction failure.
    pub fn add_ai_duplicates(
        &self,
        first: &str,
        matches: &[(String, String)],
    ) -> rusqlite::Result<usize> {
        let transaction = self.conn.unchecked_transaction()?;
        let mut added = 0;
        for (second, reason) in matches {
            if first != second {
                added += insert_duplicate_candidate(&transaction, first, second, reason)?;
            }
        }
        transaction.commit()?;
        Ok(added)
    }

    /// Open a user-selected pair for review and return its current decision.
    pub fn select_duplicate_pair(
        &self,
        first: &str,
        second: &str,
    ) -> rusqlite::Result<Option<PossibleDuplicate>> {
        Ok(self
            .select_duplicate_pair_with_listing(first, second)?
            .map(|(pair, _)| pair))
    }

    /// Resolve the counterpart's display data in the same transaction as the decision revision.
    pub fn select_duplicate_pair_with_listing(
        &self,
        first: &str,
        second: &str,
    ) -> rusqlite::Result<Option<(PossibleDuplicate, StoredJob)>> {
        self.open_duplicate_pair(first, second, false)
    }

    /// Opens a qualifying related Greenhouse pair for review, returning the review record and
    /// counterpart listing together, or None if unavailable.
    /// # Errors
    /// Reports lookup or review-state persistence failure.
    pub fn select_related_greenhouse_pair(
        &self,
        first: &str,
        second: &str,
    ) -> rusqlite::Result<Option<(PossibleDuplicate, StoredJob)>> {
        self.open_duplicate_pair(first, second, true)
    }

    fn open_duplicate_pair(
        &self,
        first: &str,
        second: &str,
        require_shared_board_job: bool,
    ) -> rusqlite::Result<Option<(PossibleDuplicate, StoredJob)>> {
        if first == second {
            return Ok(None);
        }
        let Ok(other_id) = waypoint_domain::JobIdentityId::new(second) else {
            return Ok(None);
        };
        let transaction = self.conn.unchecked_transaction()?;
        if require_shared_board_job
            && !transaction.query_row(
                &format!(
                    "SELECT EXISTS(SELECT 1 {GREENHOUSE_RELATED_POSTINGS} AND related.job_id=?2)"
                ),
                params![first, second],
                |row| row.get::<_, bool>(0),
            )?
        {
            return Ok(None);
        }
        insert_duplicate_candidate(
            &transaction,
            first,
            second,
            "Selected for duplicate review.",
        )?;
        let pair = self.saved_duplicate_pair(first, second)?;
        let pair = match pair {
            Some(pair) => self.get_job(&other_id)?.map(|other| (pair, other)),
            None => None,
        };
        transaction.commit()?;
        Ok(pair)
    }

    /// Returns a bounded page of related saved Greenhouse postings without an existing pair, after
    /// the counterpart cursor. Includes a next cursor when more remain.
    /// # Errors
    /// Reports a database query or row decoding failure.
    pub fn greenhouse_related_postings(
        &self,
        job: &JobIdentityId,
        after: &str,
    ) -> rusqlite::Result<RelatedGreenhousePostings> {
        let mut statement = self.conn.prepare(&format!(
            "SELECT j.id,j.title,j.employer,j.location,j.state,j.canonical_url,j.content_hash,
                    j.first_seen,j.last_seen,j.remote,j.source,j.requisition_id,j.posted_at
             {GREENHOUSE_RELATED_POSTINGS} AND related.job_id>?2
             AND NOT EXISTS(SELECT 1 FROM possible_duplicates
                 WHERE job_a=min(?1,related.job_id) AND job_b=max(?1,related.job_id))
             ORDER BY related.job_id LIMIT ?3"
        ))?;
        let mut jobs = statement
            .query_map(
                params![job.as_str(), after, DUPLICATE_REVIEW_PAGE_SIZE + 1],
                Self::row_to_job,
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let next_cursor = if jobs.len() > DUPLICATE_REVIEW_PAGE_SIZE {
            jobs.pop();
            jobs.last().map(|listing| listing.id.clone())
        } else {
            None
        };
        Ok(RelatedGreenhousePostings { jobs, next_cursor })
    }

    fn latest_duplicate_reopen(
        &self,
        a: &str,
        b: &str,
    ) -> rusqlite::Result<Option<PreviousDuplicateDecision>> {
        self.conn.query_row("SELECT previous_status,previous_preferred,changed_job,change_kind,recorded_at FROM duplicate_reopen_log WHERE job_a=?1 AND job_b=?2 ORDER BY id DESC LIMIT 1", params![a,b], |row| Ok(PreviousDuplicateDecision {status:row.get(0)?, preferred_job:row.get(1)?, changed_job:row.get(2)?, change_kind:row.get(3)?, recorded_at:row.get(4)?})).optional()
    }

    /// Returns retained possible pairs except those decided different, ordered by pair identity.
    /// # Errors
    /// Reports a database query or row decoding failure.
    pub fn possible_duplicates(&self) -> rusqlite::Result<Vec<PossibleDuplicate>> {
        self.read_review_pairs(
            "possible_duplicates d",
            "WHERE d.status <> 'different' ORDER BY d.job_a,d.job_b",
            [],
        )
    }

    /// Returns a bounded page of the job’s not-different pairs ordered by counterpart, with the
    /// total and optional next cursor.
    /// # Errors
    /// Reports a database query or row decoding failure.
    pub fn duplicate_review_page(
        &self,
        job: &str,
        after: &str,
    ) -> rusqlite::Result<DuplicateReviewPage> {
        let total: u64 = self.conn.query_row(
            "SELECT (SELECT COUNT(*) FROM possible_duplicates WHERE job_a=?1 AND status <> 'different')
                  + (SELECT COUNT(*) FROM possible_duplicates WHERE job_b=?1 AND status <> 'different')",
            [job],
            |row| row.get(0),
        )?;
        let mut pairs = self.read_review_pairs(
            "(SELECT job_a,job_b,job_b AS counterpart FROM possible_duplicates
                WHERE job_a=?1 AND job_b>?2 AND status <> 'different'
              UNION ALL
              SELECT job_a,job_b,job_a AS counterpart FROM possible_duplicates
                WHERE job_b=?1 AND job_a>?2 AND status <> 'different'
              ORDER BY counterpart LIMIT ?3) page
             JOIN possible_duplicates d ON d.job_a=page.job_a AND d.job_b=page.job_b",
            "ORDER BY page.counterpart",
            params![job, after, DUPLICATE_REVIEW_PAGE_SIZE + 1],
        )?;
        let has_more = pairs.len() > DUPLICATE_REVIEW_PAGE_SIZE;
        if has_more {
            pairs.pop();
        }
        let next_cursor = pairs
            .last()
            .filter(|_| has_more)
            .map(|pair| pair.counterpart(job).to_owned());
        Ok(DuplicateReviewPage {
            pairs,
            total,
            next_cursor,
        })
    }

    /// Reads an existing comparison with current publisher evidence in either order.
    /// No pair is opened and a previous decision stays intact.
    /// # Errors
    /// Reports query or stored record decoding failures.
    pub fn saved_duplicate_pair(
        &self,
        first: &str,
        second: &str,
    ) -> rusqlite::Result<Option<PossibleDuplicate>> {
        let (a, b) = ordered_pair(first, second);
        Ok(self
            .read_review_pairs(
                "possible_duplicates d",
                "WHERE d.job_a=?1 AND d.job_b=?2 AND a.id IS NOT NULL AND b.id IS NOT NULL",
                params![a, b],
            )?
            .pop())
    }

    fn read_review_pairs(
        &self,
        table: &str,
        suffix: &str,
        params: impl rusqlite::Params,
    ) -> rusqlite::Result<Vec<PossibleDuplicate>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT d.job_a,d.job_b,d.score,d.reason,d.status,d.preferred_job,d.revision,
                    a.requisition_id,a.source,a.canonical_url,b.requisition_id,b.source,b.canonical_url,
                    CASE WHEN ga.board=gb.board AND ga.posting_id<>gb.posting_id
                         THEN ga.internal_job_id=gb.internal_job_id END, ra.application_url,rb.application_url
             FROM {table} LEFT JOIN jobs a ON a.id=d.job_a LEFT JOIN jobs b ON b.id=d.job_b
             LEFT JOIN job_application_routes ra ON ra.job_id=d.job_a AND ra.source=a.source AND ra.listing_url=a.canonical_url AND ra.application_url=b.canonical_url
             LEFT JOIN job_application_routes rb ON rb.job_id=d.job_b AND rb.source=b.source AND rb.listing_url=b.canonical_url AND rb.application_url=a.canonical_url
             LEFT JOIN greenhouse_posting_ids ga ON ga.job_id=d.job_a AND a.source='greenhouse' AND ga.listing_url=a.canonical_url
             LEFT JOIN greenhouse_posting_ids gb ON gb.job_id=d.job_b AND b.source='greenhouse' AND gb.listing_url=b.canonical_url
             {suffix}"
        ))?;
        let rows = stmt.query_map(params, |row| {
            let a_id: Option<String> = row.get(7)?;
            let a_source: Option<String> = row.get(8)?;
            let a_url: Option<String> = row.get(9)?;
            let b_id: Option<String> = row.get(10)?;
            let b_source: Option<String> = row.get(11)?;
            let b_url: Option<String> = row.get(12)?;
            let shared_job = row.get::<_, Option<bool>>(13)?;
            let relationship = match shared_job {
                Some(true) => Some(PublisherRelationship::SharedJob),
                Some(false) => Some(PublisherRelationship::DistinctJobs),
                None if a_source.as_deref() == Some("greenhouse")
                    && b_source.as_deref() == Some("greenhouse")
                    && a_url
                        .as_deref()
                        .zip(b_url.as_deref())
                        .is_some_and(|(a, b)| same_post(a, b)) =>
                {
                    Some(PublisherRelationship::SamePosting)
                }
                None => {
                    let from_a: Option<String> = row.get(14)?;
                    let from_b: Option<String> = row.get(15)?;
                    let linked = [
                        (a_url.as_deref(), from_a.as_deref()),
                        (b_url.as_deref(), from_b.as_deref()),
                    ]
                    .into_iter()
                    .find_map(|(listing, route)| {
                        let (listing, route) = (listing?, route?);
                        application_copy(listing, route).then_some(route)
                    });
                    match linked {
                        Some(route) if self.shared_application_route(route)? => {
                            Some(PublisherRelationship::SharedApplicationLink)
                        }
                        Some(_) => Some(PublisherRelationship::ApplicationLink),
                        None => None,
                    }
                }
            };
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get(5)?,
                row.get(6)?,
                compare_requisitions(
                    Requisition {
                        id: a_id.as_deref(),
                        source: a_source.as_deref(),
                        url: a_url.as_deref(),
                    },
                    Requisition {
                        id: b_id.as_deref(),
                        source: b_source.as_deref(),
                        url: b_url.as_deref(),
                    },
                ),
                relationship,
            ))
        })?;
        let mut result = Vec::new();
        for row in rows {
            let (
                job_a,
                job_b,
                score,
                reason,
                status,
                preferred_job,
                revision,
                requisitions,
                relationship,
            ) = row?;
            let previous_decision = if status == "pending"
                && reason.starts_with("Listing changed after duplicate review;")
            {
                self.latest_duplicate_reopen(&job_a, &job_b)?
            } else {
                None
            };
            let mut pair = PossibleDuplicate {
                job_a,
                job_b,
                score,
                revision,
                reason,
                status,
                preferred_job,
                publisher_relationship: relationship,
                previous_decision,
            };
            expose_recoverable_decision(&mut pair);
            note_requisition_evidence(&mut pair, requisitions);
            match relationship {
                Some(PublisherRelationship::SharedJob) => pair.reason.push_str(
                    " The Greenhouse board links these separate postings to the same job.",
                ),
                Some(PublisherRelationship::DistinctJobs) => pair
                    .reason
                    .push_str(" The Greenhouse board links these postings to different jobs."),
                _ => {}
            }
            result.push(pair);
        }
        Ok(result)
    }

    /// Returns whether unresolved or non-preferred same-role evidence currently holds this job.
    /// # Errors
    /// Reports a database query or row decoding failure.
    pub fn has_duplicate_hold(&self, id: &str) -> rusqlite::Result<bool> {
        self.conn.query_row("SELECT 1 FROM possible_duplicates WHERE (job_a=?1 OR job_b=?1) AND status<>'different' AND (status<>'same' OR preferred_job IS NULL OR preferred_job<>?1) LIMIT 1", [id], |_| Ok(())).optional().map(|v|v.is_some())
    }

    /// Returns whether the saved pair `first` and `second` still needs review.
    pub fn pending_duplicate_pair(&self, first: &str, second: &str) -> rusqlite::Result<bool> {
        Ok(self
            .pending_duplicate_pair_revision(first, second)?
            .is_some())
    }

    /// Returns the current review revision for the pair, independent of input
    /// order. A missing or already resolved pair returns `None`.
    /// # Errors
    /// Propagates a database read failure.
    pub fn pending_duplicate_pair_revision(
        &self,
        first: &str,
        second: &str,
    ) -> rusqlite::Result<Option<i64>> {
        let (a, b) = if first < second {
            (first, second)
        } else {
            (second, first)
        };
        self.conn.query_row("SELECT revision FROM possible_duplicates WHERE job_a=?1 AND job_b=?2 AND (status='pending' OR (status='same' AND (preferred_job IS NULL OR preferred_job NOT IN (job_a,job_b))) OR status NOT IN ('pending','same','different'))", params![a,b], |row| row.get(0)).optional()
    }

    /// Updates an unresolved or recovery-needed pair at the exact review revision. When same is
    /// true, stores the first supplied job as preferred. Returns false when no matching row was
    /// updated.
    /// # Errors
    /// Reports a database write or transaction failure.
    pub fn decide_duplicate_at_revision(
        &self,
        a: &str,
        b: &str,
        same: bool,
        revision: i64,
    ) -> rusqlite::Result<bool> {
        let preferred = a;
        let (a, b) = if a < b { (a, b) } else { (b, a) };
        Ok(self.conn.execute("UPDATE possible_duplicates SET status=?3,preferred_job=?4 WHERE job_a=?1 AND job_b=?2 AND revision=?5 AND (status='pending' OR (status='same' AND (preferred_job IS NULL OR preferred_job NOT IN (job_a,job_b))) OR status NOT IN ('pending','same','different'))", params![a,b,if same {"same"} else {"different"},if same {Some(preferred)} else {None},revision])? == 1)
    }

    /// Updates an existing pair decision without checking a review revision. When same is true,
    /// stores the first supplied job as preferred. Returns whether a row was updated.
    /// # Errors
    /// Reports a database write or transaction failure.
    pub fn decide_duplicate(&self, a: &str, b: &str, same: bool) -> rusqlite::Result<bool> {
        let preferred = a;
        let (a, b) = if a < b { (a, b) } else { (b, a) };
        Ok(self.conn.execute(
            "UPDATE possible_duplicates SET status=?3,preferred_job=?4 WHERE job_a=?1 AND job_b=?2",
            params![
                a,
                b,
                if same { "same" } else { "different" },
                if same { Some(preferred) } else { None }
            ],
        )? == 1)
    }
}

fn same_post(first: &str, second: &str) -> bool {
    first != second
        && GreenhouseReviewPost::from_address(first)
            .zip(GreenhouseReviewPost::from_address(second))
            .is_some_and(|(a, b)| a == b)
}

// Seek only exact paths and their query strings. The half-open range
// excludes numeric siblings (42 versus 420) and unrelated subpaths.
fn record_post_pairs(conn: &rusqlite::Connection, id: &str, address: &str) -> rusqlite::Result<()> {
    let Some(post) = GreenhouseReviewPost::from_address(address) else {
        return Ok(());
    };
    let mut peers = conn.prepare_cached(
        "SELECT id,canonical_url FROM jobs INDEXED BY jobs_canonical_url_lookup
         WHERE (canonical_url=?1 OR (canonical_url>=?2 AND canonical_url<?3))
           AND source='greenhouse' AND id<>?4 AND canonical_url<>?5",
    )?;
    for path in post.lookup_paths() {
        let mut rows = peers.query(params![
            path,
            format!("{path}?"),
            format!("{path}@"),
            id,
            address
        ])?;
        while let Some(row) = rows.next()? {
            let other: String = row.get(1)?;
            if GreenhouseReviewPost::from_address(&other).as_ref() == Some(&post) {
                insert_duplicate_candidate(
                    conn,
                    id,
                    &row.get::<_, String>(0)?,
                    "The saved links had the same board and posting number. Check both versions.",
                )?;
            }
        }
    }
    Ok(())
}

/// Reconcile existing addresses without replacing explicit user decisions.
pub(super) fn backfill_post_pairs(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
    let mut query = conn.prepare(
        "SELECT id,canonical_url FROM jobs WHERE source='greenhouse' AND canonical_url IS NOT NULL",
    )?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        record_post_pairs(conn, &row.get::<_, String>(0)?, &row.get::<_, String>(1)?)?;
    }
    Ok(())
}

// Match only the exact, still-current link supplied by the publisher. Never
// synthesize an application path, remove parameters or follow a destination.
fn application_copy(listing: &str, application: &str) -> bool {
    listing != application
        && waypoint_domain::posting_identity::bound_application_url(listing, application)
            .is_some_and(|url| url.as_str() == application)
}

const LINK_REASON: &str =
    "One listing was saved at an application address published for the other. Check the current links.";

// This query reads jobs and routes only. Writing pair rows while streaming
// does not mutate either input table. The migration and new saves share it.
fn record_link_pairs(
    conn: &rusqlite::Connection,
    filter: &str,
    params: impl rusqlite::Params,
) -> rusqlite::Result<()> {
    let mut query = conn.prepare_cached(&format!(
        "SELECT r.job_id, copy.id, r.listing_url, r.application_url
         FROM job_application_routes r
         JOIN jobs original ON original.id=r.job_id AND original.source=r.source
              AND original.canonical_url=r.listing_url
         JOIN jobs copy ON copy.canonical_url=r.application_url AND copy.id<>r.job_id
         {filter}"
    ))?;
    let mut rows = query.query(params)?;
    while let Some(row) = rows.next()? {
        if application_copy(&row.get::<_, String>(2)?, &row.get::<_, String>(3)?) {
            insert_duplicate_candidate(
                conn,
                &row.get::<_, String>(0)?,
                &row.get::<_, String>(1)?,
                LINK_REASON,
            )?;
        }
    }
    Ok(())
}

pub(super) fn backfill_application_pairs(tx: &rusqlite::Transaction<'_>) -> rusqlite::Result<()> {
    record_link_pairs(tx, "", [])
}

impl Store {
    // When the link changes without a new listing revision, invalidate only
    // pairs involving the old or new target. Keep the prior choice for audit.
    pub(super) fn application_route_changed(
        &self,
        id: &JobIdentityId,
        before: Option<&str>,
        after: Option<&str>,
    ) -> rusqlite::Result<()> {
        if before == after {
            return Ok(());
        }
        let mut query = self
            .conn
            .prepare_cached("SELECT id FROM jobs WHERE canonical_url=?1 AND id<>?2")?;
        for address in [before, after].into_iter().flatten() {
            let mut rows = query.query(params![address, id.as_str()])?;
            while let Some(row) = rows.next()? {
                let other: String = row.get(0)?;
                let (a, b) = ordered_pair(id.as_str(), &other);
                self.conn.execute(
                    "INSERT INTO duplicate_reopen_log(job_a,job_b,changed_job,change_kind,previous_status,previous_preferred,recorded_at)
                     SELECT job_a,job_b,?3,'application_route',status,preferred_job,CURRENT_TIMESTAMP FROM possible_duplicates
                     WHERE job_a=?1 AND job_b=?2 AND status IN ('different','same')",
                    params![a,b,id.as_str()])?;
                self.conn.execute(
                    "UPDATE possible_duplicates SET revision=revision+1,
                     reason=CASE WHEN status IN ('different','same') THEN 'Listing changed after duplicate review; review again. ' || reason ELSE reason END,
                     status='pending',preferred_job=NULL WHERE job_a=?1 AND job_b=?2",
                    params![a,b])?;
                if after == Some(address) {
                    insert_duplicate_candidate(&self.conn, a, b, LINK_REASON)?;
                }
            }
        }
        Ok(())
    }
}

fn ordered_pair<'a>(first: &'a str, second: &'a str) -> (&'a str, &'a str) {
    if first < second {
        (first, second)
    } else {
        (second, first)
    }
}

fn insert_duplicate_candidate(
    connection: &rusqlite::Connection,
    first: &str,
    second: &str,
    reason: &str,
) -> rusqlite::Result<usize> {
    let (a, b) = ordered_pair(first, second);
    connection.execute(
        "INSERT INTO possible_duplicates(job_a,job_b,score,reason,status)
         SELECT ?1,?2,0,?3,'pending'
         WHERE EXISTS(SELECT 1 FROM jobs WHERE id=?1) AND EXISTS(SELECT 1 FROM jobs WHERE id=?2)
         ON CONFLICT(job_a,job_b) DO NOTHING",
        params![a, b, reason],
    )
}

const DUPLICATE_COVERAGE: &str = "SELECT COUNT(*),
    SUM(CASE WHEN c.job_id IS NULL OR i.job_id IS NULL THEN 1 ELSE 0 END),
    SUM(CASE WHEN c.status='bounded' AND i.job_id IS NOT NULL THEN 1 ELSE 0 END),
    SUM(CASE WHEN c.status='missing_employer' AND i.job_id IS NOT NULL THEN 1 ELSE 0 END),
    (SELECT CAST(value AS INTEGER) FROM meta WHERE key='duplicate_coverage_revision')
    FROM jobs j LEFT JOIN job_duplicate_coverage c ON c.job_id=j.id
    LEFT JOIN job_employer_indexed i ON i.job_id=j.id";

pub struct DuplicateCoverageSnapshot {
    pub counts: (u64, u64, u64, u64),
    pub revision: i64,
}

fn coverage_counts(row: &rusqlite::Row<'_>) -> rusqlite::Result<(u64, u64, u64, u64)> {
    Ok((
        row.get(0)?,
        row.get::<_, Option<u64>>(1)?.unwrap_or(0),
        row.get::<_, Option<u64>>(2)?.unwrap_or(0),
        row.get::<_, Option<u64>>(3)?.unwrap_or(0),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use waypoint_domain::{ApplicationState, JobIdentityId};

    #[test]
    fn batch_reuses_exact_text_and_preserves_scores_when_full_or_edited() {
        let first = (0..35).map(|i| format!("λέξη{i} ")).collect::<String>();
        let edited = first.replace("λέξη", "word");
        let words = normalized_description_words(&first);
        let mut batch = DuplicateBatch::default();
        assert_eq!(batch.description_score(&words, first.clone()), Some(100));
        let size = batch.estimated_bytes;
        assert!(size > 0);
        assert_eq!(batch.description_score(&words, first.clone()), Some(100));
        assert_eq!(batch.estimated_bytes, size);
        assert_eq!(batch.description_score(&words, edited.clone()), Some(0));
        batch.estimated_bytes = 16 * 1024 * 1024;
        let mixed = format!("{first}{edited}");
        assert_eq!(batch.description_score(&words, mixed), Some(66));
        assert_eq!(batch.description_score(&words, "short".into()), None);
        assert_eq!(batch.descriptions.len(), 2);
    }

    fn job(id: &str, title: &str, employer: &str, requisition: Option<&str>) -> StoredJob {
        StoredJob {
            id: JobIdentityId::new(id).unwrap(),
            title: title.into(),
            employer: employer.into(),
            location: "Berlin".into(),
            state: ApplicationState::Discovered,
            canonical_url: None,
            content_hash: None,
            first_seen: None,
            last_seen: None,
            remote: false,
            source: "fixture".into(),
            requisition_id: requisition.map(str::to_owned),
            posted_at: None,
        }
    }

    #[test]
    #[cfg(feature = "sqlcipher")]
    #[ignore = "requires the pinned, private 28 December title projection under target"]
    fn measure_encrypted_prefix_upgrade() {
        // Pin only a digest. The source rows and disposable database stay local.
        const DIGEST: &str = "a908704ebffc9b333fd15a45a64b793ca99d2be7a44109343878241bb2399b96";
        let target = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
        let input = target.join(format!("titles-{DIGEST}.private.json"));
        let metadata = input.symlink_metadata().unwrap();
        assert!(metadata.is_file() && metadata.len() == 596626);
        let bytes = std::fs::read(input).unwrap();
        assert_eq!(waypoint_domain::sha256_hex(&bytes), DIGEST);
        let mut rows: Vec<[String; 3]> = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(rows.len(), 6567);
        // Independent scan found no literal prefixes in the original sample.
        // Add both controls at each point to exercise multiple migration pages.
        for n in 0..256 {
            for place in ["Αθήνα", "Berlin"] {
                rows.push([
                    format!("Studio {n}"),
                    format!("{place} – Design Engineer"),
                    "Αθήνα, Ελλάδα".into(),
                ]);
            }
        }
        let scratch = tempfile::tempdir_in(target).unwrap();
        let db = scratch.path().join("upgrade.sqlite3");
        let open = || {
            let conn = rusqlite::Connection::open(&db).unwrap();
            conn.execute_batch("PRAGMA key = 'fictional-test-key'; PRAGMA foreign_keys=ON;")
                .unwrap();
            conn
        };
        {
            let mut conn = open();
            let tx = conn.transaction().unwrap();
            for migration in &crate::MIGRATIONS[..79] {
                tx.execute_batch(migration).unwrap();
            }
            {
                let mut insert = tx
                    .prepare(
                        r#"INSERT INTO jobs(id,employer,title,location,state)
                  VALUES(?1,?2,?3,?4,'"discovered"')"#,
                    )
                    .unwrap();
                let mut index = tx
                    .prepare("INSERT INTO job_employer_indexed(job_id,role_key) VALUES(?1,?2)")
                    .unwrap();
                for (i, [company, title, location]) in rows.iter().enumerate() {
                    let id = format!("j{i:05}");
                    insert
                        .execute(params![id, company, title, location])
                        .unwrap();
                    let words = title_words(title_without_location(title, location));
                    index
                        .execute(params![id, role_key(&employer_words(company), &words)])
                        .unwrap();
                }
            }
            tx.execute_batch(
                "INSERT INTO manual_reviews(job_id,reason,updated_at)
              VALUES('j06567','Review the original',1);",
            )
            .unwrap();
            tx.commit().unwrap();
        }
        let before = db.metadata().unwrap().len();
        let conn = open();
        let start = std::time::Instant::now();
        let store = Store::migrate(conn).unwrap();
        let elapsed = start.elapsed();
        let verify = |store: &Store| {
            let mut query = store
                .conn
                .prepare(
                    "SELECT j.id FROM jobs j LEFT JOIN job_employer_indexed i
                ON j.id=i.job_id WHERE i.job_id IS NULL ORDER BY j.id",
                )
                .unwrap();
            let changed = query
                .query_map([], |row| row.get::<_, String>(0))
                .unwrap()
                .collect::<Result<Vec<_>, _>>()
                .unwrap();
            let expected: Vec<_> = (6567..rows.len())
                .step_by(2)
                .map(|i| format!("j{i:05}"))
                .collect();
            assert_eq!(changed, expected);
            assert_eq!(
                store.manual_reviews().unwrap()[0].reason,
                "Review the original"
            );
            let counts: (usize, usize) = store
                .conn
                .query_row(
                    "SELECT (SELECT COUNT(*) FROM jobs), (SELECT COUNT(*) FROM link_checks)",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .unwrap();
            assert_eq!(counts, (rows.len(), 0));
        };
        verify(&store);
        drop(store);
        verify(&Store::migrate(open()).unwrap());
        println!(
            "v79 upgrade {elapsed:?}, {} rows, 256 requeued, {before} to {} bytes",
            rows.len(),
            db.metadata().unwrap().len()
        );
        scratch.close().unwrap();
    }

    #[test]
    #[ignore = "file-backed schema upgrade with 30,000 synthetic saved records"]
    fn measure_hosted_post_upgrade() {
        let root = tempfile::tempdir().unwrap();
        let db = root.path().join("saved.sqlite3");
        let open = || {
            let conn = rusqlite::Connection::open(&db).unwrap();
            #[cfg(feature = "sqlcipher")]
            conn.execute_batch("PRAGMA key = 'fictional-test-key';")
                .unwrap();
            conn
        };
        {
            let conn = open();
            for migration in &crate::MIGRATIONS[..78] {
                conn.execute_batch(migration).unwrap();
            }
            conn.execute_batch(r#"
              WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<10000),
              urls(id,url) AS (
                SELECT 'a'||i,'https://boards.greenhouse.io/team/jobs/'||i||'?gh_jid='||i FROM n
                UNION ALL
                SELECT 'b'||i,'https://job-boards.greenhouse.io/team/jobs/'||i||'?gh_src=test' FROM n
                UNION ALL
                SELECT 'c'||i,'https://job-boards.greenhouse.io/team/jobs/'||i||'?gh_jid='||(i+1) FROM n
              )
              INSERT INTO jobs(id,title,employer,location,state,canonical_url,source)
              SELECT id,id,id,'','"discovered"',url,'greenhouse' FROM urls;
            "#).unwrap();
        }
        let bytes = || db.metadata().unwrap().len();
        let before = bytes();
        let conn = open();
        let start = std::time::Instant::now();
        let store = Store::migrate(conn).unwrap();
        let elapsed = start.elapsed();
        let after = bytes();
        let validate = |store: &Store| {
            let result: (u64, u64) = store.conn.query_row(
                "SELECT COUNT(*),SUM(job_a GLOB 'a*' AND job_b='b'||substr(job_a,2) AND status='pending')
                 FROM possible_duplicates", [],|row|Ok((row.get(0)?,row.get(1)?))).unwrap();
            assert_eq!(result, (10000, 10000));
            assert!(store.has_duplicate_hold("a42").unwrap());
            assert!(store.has_duplicate_hold("b42").unwrap());
        };
        validate(&store);
        drop(store);
        validate(&Store::migrate(open()).unwrap());
        println!("migration={elapsed:?} bytes_before={before} bytes_after={after}");
    }

    #[test]
    fn greenhouse_review_post_reconciles_old_links_and_preserves_a_decision() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        for sql in &crate::MIGRATIONS[..78] {
            conn.execute_batch(sql).unwrap();
        }
        conn.execute_batch(r#"
        INSERT INTO jobs(id,title,employer,location,state,canonical_url,source) VALUES
          ('original','Engineer','One','','"discovered"','https://boards.greenhouse.io/team/jobs/42','greenhouse'),
          ('copy','Σχεδιαστής','Two','','"discovered"','https://job-boards.greenhouse.io/team/jobs/42?gh_jid=42','greenhouse'),
          ('tracked','Former','Three','','"discovered"','https://boards.greenhouse.io/team/jobs/42?gh_src=one','greenhouse'),
          ('unrelated','Manager','Four','','"discovered"','https://boards.greenhouse.io/team/jobs/420','greenhouse'),
          ('unknown','Manager','Five','','"discovered"','https://boards.greenhouse.io/team/jobs/42?role=unrelated','greenhouse');
        INSERT INTO possible_duplicates(job_a,job_b,score,reason,status,revision)
        VALUES ('copy','original',93,'Reviewed','different',7);
        "#).unwrap();
        let store = Store::migrate(conn).unwrap();
        let pair = store
            .saved_duplicate_pair("copy", "original")
            .unwrap()
            .unwrap();
        assert_eq!((pair.status.as_str(), pair.revision), ("different", 7));
        assert_eq!(
            pair.publisher_relationship,
            Some(PublisherRelationship::SamePosting)
        );
        for other in ["original", "copy"] {
            assert!(store.pending_duplicate_pair("tracked", other).unwrap());
        }
        for other in ["unrelated", "unknown"] {
            assert!(store
                .saved_duplicate_pair("original", other)
                .unwrap()
                .is_none());
        }
    }

    #[test]
    fn application_link_changes_reopen_only_the_affected_pairs() {
        let mut store = Store::in_memory().unwrap();
        let base = "https://jobs.ashbyhq.com/board/one";
        let old = format!("{base}/apply");
        let new = format!("{base}/application");
        let wrong = "https://jobs.ashbyhq.com/board/two/application";
        let mut listing = job("listing", "Architect", "Example", None);
        listing.source = "ashby".into();
        listing.canonical_url = Some(base.into());
        store.upsert_job(&listing).unwrap();
        for (id, url) in [("a", &*old), ("b", &*new), ("c", wrong)] {
            let mut other = job(id, id, id, None);
            other.canonical_url = Some(url.into());
            store.insert_manual_job(&other, None).unwrap();
        }
        let update = |url| {
            store
                .set_job_application_route(&listing.id, "ashby", base, url)
                .unwrap()
        };
        let pair = |id| store.saved_duplicate_pair("listing", id).unwrap();
        update(Some(wrong));
        assert!(pair("c").is_none());
        update(Some(&old));
        let initial = pair("a").unwrap();
        assert_eq!(
            initial.publisher_relationship,
            Some(PublisherRelationship::ApplicationLink)
        );
        assert!(store.has_duplicate_hold("a").unwrap());
        assert!(store
            .decide_duplicate_at_revision("listing", "a", false, initial.revision)
            .unwrap());
        update(Some(&old));
        assert_eq!(pair("a").unwrap().status, "different");
        update(Some(&new));
        let reopened = pair("a").unwrap();
        assert_eq!(reopened.status, "pending");
        assert!(reopened.publisher_relationship.is_none());
        assert_eq!(
            reopened.previous_decision.unwrap().change_kind,
            "application_route"
        );
        assert!(!store
            .decide_duplicate_at_revision("a", "listing", true, initial.revision)
            .unwrap());
        let next = pair("b").unwrap();
        assert_eq!(
            next.publisher_relationship,
            Some(PublisherRelationship::ApplicationLink)
        );
        update(None);
        assert!(pair("b").unwrap().publisher_relationship.is_none());
        assert_eq!(pair("a").unwrap().revision, reopened.revision);
        assert!(!store
            .decide_duplicate_at_revision("listing", "b", true, next.revision)
            .unwrap());
        assert!(pair("c").is_none());
    }

    #[test]
    fn application_link_migration_only_proposes_current_valid_links() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        for sql in &crate::MIGRATIONS[..77] {
            conn.execute_batch(sql).unwrap();
        }
        conn.execute_batch(r#"
        INSERT INTO jobs(id,title,employer,location,state,canonical_url,source) VALUES
          ('original','Engineer','First','','"discovered"','https://jobs.lever.co/board/a','lever'),
          ('copy','Another','Second','','"discovered"','https://jobs.lever.co/board/a/apply','manual'),
          ('other','Analyst','Third','','"discovered"','https://jobs.lever.co/board/b','lever'),
          ('moved','Designer','Fourth','','"discovered"','https://jobs.lever.co/board/c','lever');
        INSERT INTO job_application_routes VALUES
          ('original','lever','https://jobs.lever.co/board/a','https://jobs.lever.co/board/a/apply'),
          ('other','lever','https://jobs.lever.co/board/b','https://jobs.lever.co/board/a/apply'),
          ('moved','lever','https://jobs.lever.co/board/a','https://jobs.lever.co/board/a/apply');
        "#).unwrap();
        let store = Store::migrate(conn).unwrap();
        assert!(store.pending_duplicate_pair("original", "copy").unwrap());
        assert_eq!(store.possible_duplicates().unwrap().len(), 1);
    }

    #[test]
    fn review_pages_keep_pair_order_and_decisions_from_both_sides() {
        let mut store = Store::in_memory().unwrap();
        let focus = "job-20";
        for number in 0..40 {
            let id = format!("job-{number:02}");
            store
                .upsert_job(&job(&id, "Fixture role", &id, Some(&id)))
                .unwrap();
        }
        for number in 0..40 {
            let id = format!("job-{number:02}");
            if id == focus {
                continue;
            }
            let (first, second) = if id.as_str() < focus {
                (id.as_str(), focus)
            } else {
                (focus, id.as_str())
            };
            store.conn.execute(
                "INSERT INTO possible_duplicates(job_a,job_b,score,reason,revision) VALUES(?1,?2,83,'Fictional evidence',4)",
                params![first, second],
            ).unwrap();
        }
        assert!(store
            .decide_duplicate_at_revision(focus, "job-01", true, 4)
            .unwrap());
        assert!(store
            .decide_duplicate_at_revision(focus, "job-24", false, 4)
            .unwrap());

        let expected = store.possible_duplicates().unwrap();
        let first = store.duplicate_review_page(focus, "").unwrap();
        assert_eq!(first.total, 38);
        assert_eq!(first.pairs.len(), DUPLICATE_REVIEW_PAGE_SIZE);
        let same = first
            .pairs
            .iter()
            .find(|pair| pair.counterpart(focus) == "job-01")
            .unwrap();
        assert_eq!(same.status, "same");
        assert_eq!(same.preferred_job.as_deref(), Some(focus));
        assert_eq!(same.revision, 4);

        let mut collected = first.pairs;
        let mut cursor = first.next_cursor;
        let anchor = cursor.clone().unwrap();
        while let Some(after) = cursor {
            let page = store.duplicate_review_page(focus, &after).unwrap();
            assert_eq!(page.total, 38);
            assert!(page.pairs.len() <= DUPLICATE_REVIEW_PAGE_SIZE);
            collected.extend(page.pairs);
            cursor = page.next_cursor;
        }
        assert_eq!(
            serde_json::to_value(collected).unwrap(),
            serde_json::to_value(expected).unwrap()
        );

        let next_expected = store.duplicate_review_page(focus, &anchor).unwrap().pairs;
        assert!(store
            .decide_duplicate_at_revision(focus, &anchor, false, 4)
            .unwrap());
        let next = store.duplicate_review_page(focus, &anchor).unwrap();
        assert_eq!(next.total, 37);
        assert_eq!(
            serde_json::to_value(next.pairs).unwrap(),
            serde_json::to_value(next_expected).unwrap()
        );
    }

    #[test]
    fn similar_titles_with_different_requisitions_surface_the_conflict() {
        let mut store = Store::in_memory().unwrap();
        let mut first = job(
            "a",
            "Software Engineer (Remote)",
            "Example Labs",
            Some("JOB-100"),
        );
        let mut second = job(
            "b",
            "Software Engineer (Remote)",
            "Example Labs",
            Some("JOB-200"),
        );
        first.location = "Austin".into();
        second.location = "Boston".into();
        store.upsert_job(&first).unwrap();
        store.find_possible_duplicates(&first).unwrap();
        store.upsert_job(&second).unwrap();
        let immediate = store.find_possible_duplicates(&second).unwrap();
        assert_eq!(immediate.len(), 1);
        assert!(immediate[0]
            .reason
            .contains("Requisition identifiers differ"));
        let stored = store.possible_duplicates().unwrap();
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].status, "pending");
        assert!(stored[0]
            .reason
            .contains("sites may use different identifiers"));
        assert!(store.has_duplicate_hold("a").unwrap());
        assert!(store.has_duplicate_hold("b").unwrap());
        store.decide_duplicate("a", "b", false).unwrap();
        assert!(!store.has_duplicate_hold("a").unwrap());
        assert!(!store.has_duplicate_hold("b").unwrap());
    }

    #[test]
    fn selected_pairs_reopen_for_review_without_overwriting_a_saved_decision() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("jobs.sqlite3");
        let mut store = Store::open(&path).unwrap();
        for item in [
            job("a", "Electromechanical Technician", "Fixture A", None),
            job("b", "Support Associate", "Fixture B", None),
        ] {
            store.upsert_job(&item).unwrap();
            store.find_possible_duplicates(&item).unwrap();
        }
        assert!(store.possible_duplicates().unwrap().is_empty());
        assert!(store
            .select_duplicate_pair("a", "missing")
            .unwrap()
            .is_none());
        assert!(store.select_duplicate_pair("a", "a").unwrap().is_none());

        let pair = store.select_duplicate_pair("b", "a").unwrap().unwrap();
        assert_eq!((pair.job_a.as_str(), pair.job_b.as_str()), ("a", "b"));
        assert_eq!(pair.reason, "Selected for duplicate review.");
        assert_eq!(pair.status, "pending");
        assert!(store.has_duplicate_hold("a").unwrap());
        assert!(store.has_duplicate_hold("b").unwrap());
        let (repeated, other) = store
            .select_duplicate_pair_with_listing("a", "b")
            .unwrap()
            .unwrap();
        assert_eq!(repeated.revision, pair.revision);
        assert_eq!(other.id.as_str(), "b");
        assert_eq!(other.title, "Support Associate");
        assert!(store
            .decide_duplicate_at_revision("a", "b", false, pair.revision)
            .unwrap());
        drop(store);

        let store = Store::open(&path).unwrap();
        assert!(store.possible_duplicates().unwrap().is_empty());
        let reviewed = store.select_duplicate_pair("b", "a").unwrap().unwrap();
        assert_eq!(reviewed.status, "different");
        assert_eq!(reviewed.revision, pair.revision);
        assert!(!store
            .decide_duplicate_at_revision("a", "b", true, pair.revision)
            .unwrap());
        assert!(!store.has_duplicate_hold("a").unwrap());
        assert!(!store.has_duplicate_hold("b").unwrap());
    }

    #[test]
    fn exact_application_url_prompts_review_even_with_different_or_missing_employers() {
        let mut store = Store::in_memory().unwrap();
        let mut first = job("a", "Software Engineer", "Example", None);
        let mut second = job("b", "Platform Lead", "", None);
        first.canonical_url = Some("https://example.org/jobs/42".into());
        second.canonical_url = first.canonical_url.clone();
        for item in [&first, &second] {
            store.upsert_job(item).unwrap();
            store.find_possible_duplicates(item).unwrap();
        }
        let pairs = store.possible_duplicates().unwrap();
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].status, "pending");
        assert!(pairs[0].reason.contains("Exact application URL matches"));
        assert!(store.has_duplicate_hold("a").unwrap());
        assert!(store.has_duplicate_hold("b").unwrap());
        store.decide_duplicate("a", "b", false).unwrap();
        store.find_possible_duplicates(&second).unwrap();
        assert!(!store.has_duplicate_hold("a").unwrap());
        second.canonical_url = Some("https://example.org/jobs/43".into());
        store.upsert_job(&second).unwrap();
        assert!(store.duplicate_index_pending().unwrap());
    }

    #[test]
    fn migration_rechecks_existing_shared_urls() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        for migration in &crate::MIGRATIONS[..39] {
            conn.execute_batch(migration).unwrap();
        }
        for id in ["a", "b"] {
            conn.execute("INSERT INTO jobs(id,title,employer,location,state,canonical_url) VALUES(?1,'Role','','','\"discovered\"','https://example.org/jobs/42')", [id]).unwrap();
            conn.execute("INSERT INTO job_employer_indexed(job_id) VALUES(?1)", [id])
                .unwrap();
        }
        let store = Store::migrate(conn).unwrap();
        assert!(store.duplicate_index_pending().unwrap());
        store.index_next_duplicate_job("").unwrap();
        assert_eq!(store.possible_duplicates().unwrap().len(), 1);
    }

    #[test]
    fn rechecks_jobs_with_explicit_location_suffix_without_merging() {
        let long = "Senior Data Scientist - Berlin, Germany, Central Europe";
        let location = "Berlin, Germany, Central Europe";
        let short = "Senior Data Scientist";
        assert!(title_score(long, short) < 65);
        assert_eq!(title_without_location(long, location), short);
        assert_eq!(
            title_without_location("Data Scientist (Berlin)", "Berlin"),
            "Data Scientist"
        );
        assert_eq!(
            title_without_location("Berlin Specialist", "Berlin"),
            "Berlin Specialist"
        );
        assert_eq!(
            title_without_location("Director - Berlin", "Berlin"),
            "Director - Berlin"
        );
        assert_eq!(
            title_without_location("Data Scientist - Berlin", "Paris"),
            "Data Scientist - Berlin"
        );

        let conn = rusqlite::Connection::open_in_memory().unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        for migration in &crate::MIGRATIONS[..45] {
            conn.execute_batch(migration).unwrap();
        }
        for (id, title, place) in [("a", long, location), ("b", short, "Berlin")] {
            conn.execute("INSERT INTO jobs(id,title,employer,location,state) VALUES(?1,?2,'Example Labs',?3,'\"discovered\"')", params![id,title,place]).unwrap();
            conn.execute(
                "INSERT INTO job_employer_tokens(job_id,token) VALUES(?1,'example'),(?1,'labs')",
                [id],
            )
            .unwrap();
            conn.execute("INSERT INTO job_employer_indexed(job_id) VALUES(?1)", [id])
                .unwrap();
        }
        let store = Store::migrate(conn).unwrap();
        assert!(store.duplicate_index_pending().unwrap());
        assert_eq!(
            store.index_next_duplicate_job("").unwrap().as_deref(),
            Some("a")
        );
        let pairs = store.possible_duplicates().unwrap();
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].status, "pending");
        assert!(pairs[0].reason.contains("matching location suffix"));
        assert!(store.has_duplicate_hold("a").unwrap());
        assert!(store.has_duplicate_hold("b").unwrap());
    }

    #[test]
    fn unicode_location_suffix_rechecks_existing_index_without_merging() {
        let title = "Senior Data Scientist – ZÜRICH, SCHWEIZ, EUROPA";
        let location = "Zürich, Schweiz, Europa";
        let short = "Senior Data Scientist";
        assert_eq!(title_without_location(title, location), short);
        assert_eq!(
            title_without_location(
                "Senior Data Scientist – ZU\u{308}RICH, SCHWEIZ, EUROPA",
                location
            ),
            short
        );
        assert_eq!(
            title_without_location("Data Scientist - Le Puy-en-Velay", "Le Puy-en-Velay"),
            "Data Scientist"
        );
        assert_eq!(
            title_without_location("Data Scientist (İSTANBUL)", "İstanbul"),
            "Data Scientist"
        );
        // Locale-sensitive Turkish casing is not inferred by Unicode lowercase.
        assert_eq!(
            title_without_location("Data Scientist (İZMİR)", "İzmir"),
            "Data Scientist (İZMİR)"
        );
        assert_eq!(
            title_without_location("Data Scientist – ZÜRICH", "Genève"),
            "Data Scientist – ZÜRICH"
        );
        assert_eq!(
            title_without_location("ZÜRICH Specialist", "Zürich"),
            "ZÜRICH Specialist"
        );
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        for migration in &crate::MIGRATIONS[..46] {
            conn.execute_batch(migration).unwrap();
        }
        for (id, role) in [("a", title), ("b", short)] {
            conn.execute("INSERT INTO jobs(id,title,employer,location,state) VALUES(?1,?2,'Example Labs',?3,'\"discovered\"')", params![id, role, location]).unwrap();
            conn.execute(
                "INSERT INTO job_employer_tokens(job_id,token) VALUES(?1,'example'),(?1,'labs')",
                [id],
            )
            .unwrap();
            conn.execute("INSERT INTO job_employer_indexed(job_id) VALUES(?1)", [id])
                .unwrap();
        }
        let store = Store::migrate(conn).unwrap();
        assert!(store.duplicate_index_pending().unwrap());
        store.index_next_duplicate_job("").unwrap();
        let pairs = store.possible_duplicates().unwrap();
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].status, "pending");
        assert!(pairs[0].reason.contains("matching location suffix"));
        assert!(store.has_duplicate_hold("a").unwrap());
        assert!(store.has_duplicate_hold("b").unwrap());
    }

    #[test]
    fn unicode_location_recheck_advances_in_bounded_pages() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        for migration in &crate::MIGRATIONS[..46] {
            conn.execute_batch(migration).unwrap();
        }
        for n in 0..130 {
            let id = format!("a{n:03}");
            conn.execute("INSERT INTO jobs(id,title,employer,location,state) VALUES(?1,'Engineer','Example','Berlin','\"discovered\"')", [&id]).unwrap();
            conn.execute("INSERT INTO job_employer_indexed(job_id) VALUES(?1)", [&id])
                .unwrap();
        }
        conn.execute("INSERT INTO jobs(id,title,employer,location,state) VALUES('z','Data Engineer – ZÜRICH','Example','Zürich','\"discovered\"')", []).unwrap();
        conn.execute("INSERT INTO job_employer_indexed(job_id) VALUES('z')", [])
            .unwrap();
        let store = Store::migrate(conn).unwrap();
        let first = store.index_next_duplicate_step("").unwrap();
        assert_eq!(first.cursor.as_deref(), Some("a063"));
        assert!(!first.compared && first.more_pending);
        let second = store.index_next_duplicate_step("").unwrap();
        assert_eq!(second.cursor.as_deref(), Some("a127"));
        assert!(!second.compared && second.more_pending);
        let third = store.index_next_duplicate_step("").unwrap();
        assert_eq!(third.cursor.as_deref(), Some("z"));
        assert!(third.compared && third.more_pending);
        let finished = store.index_next_duplicate_step("").unwrap();
        assert!(finished.cursor.is_none() && !finished.more_pending);
        assert!(!store.duplicate_index_pending().unwrap());
    }

    #[test]
    fn unicode_location_recheck_resumes_and_preserves_decisions() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .join(format!(
                "fictional-unicode-recheck-{}-{nonce}.db",
                std::process::id()
            ));
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .unwrap();
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = std::fs::remove_file(&self.0);
            }
        }
        let _cleanup = Cleanup(path.clone());
        let conn = rusqlite::Connection::open(&path).unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        for migration in &crate::MIGRATIONS[..46] {
            conn.execute_batch(migration).unwrap();
        }
        conn.execute_batch(r#"INSERT INTO jobs(id,title,employer,location,state) VALUES
            ('a','Senior Data Scientist – ZÜRICH, SCHWEIZ, EUROPA','Example Labs','Zürich, Schweiz, Europa','"discovered"'),
            ('b','Senior Data Scientist','Example Labs','Zürich, Schweiz, Europa','"discovered"'),
            ('c','Senior Data Scientist','Example Labs','Zürich, Schweiz, Europa','"discovered"');
            INSERT INTO job_employer_indexed(job_id) SELECT id FROM jobs;
            INSERT INTO job_employer_tokens(job_id,token) SELECT id,'example' FROM jobs;
            INSERT INTO job_employer_tokens(job_id,token) SELECT id,'labs' FROM jobs;
            INSERT INTO possible_duplicates(job_a,job_b,score,reason,status) VALUES('a','c',50,'prior decision','different');"#).unwrap();
        let store = Store::migrate(conn).unwrap();
        store.conn.execute_batch("CREATE TRIGGER fail_unicode_recheck BEFORE INSERT ON job_employer_tokens BEGIN SELECT RAISE(ABORT, 'fixture failure'); END;").unwrap();
        assert!(store.index_next_duplicate_step("").is_err());
        let cursor: String = store
            .conn
            .query_row(
                "SELECT value FROM meta WHERE key='duplicate_unicode_location_cursor'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(cursor.is_empty());
        store
            .conn
            .execute_batch("DROP TRIGGER fail_unicode_recheck;")
            .unwrap();
        assert_eq!(
            store
                .index_next_duplicate_step("")
                .unwrap()
                .cursor
                .as_deref(),
            Some("a")
        );
        drop(store);
        let conn = rusqlite::Connection::open(&path).unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        let store = Store::migrate(conn).unwrap();
        assert_eq!(
            store
                .index_next_duplicate_step("")
                .unwrap()
                .cursor
                .as_deref(),
            Some("b")
        );
        for _ in 0..10 {
            if !store.duplicate_index_pending().unwrap() {
                break;
            }
            store.index_next_duplicate_step("").unwrap();
        }
        assert!(!store.duplicate_index_pending().unwrap());
        let pairs = store.possible_duplicates().unwrap();
        assert!(pairs
            .iter()
            .any(|pair| pair.job_a == "a" && pair.job_b == "b" && pair.status == "pending"));
        let prior: String = store
            .conn
            .query_row(
                "SELECT status FROM possible_duplicates WHERE job_a='a' AND job_b='c'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(prior, "different");
        drop(store);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn engineering_title_variants_are_rechecked_without_merging() {
        assert_eq!(
            title_score("Software Engineering", "Software Engineer"),
            100
        );
        assert!(title_score("Software Engineering", "Marketing Director") < 65);
        assert!(title_score("C++ Engineering", "C# Engineer") < 65);
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        for migration in &crate::MIGRATIONS[..40] {
            conn.execute_batch(migration).unwrap();
        }
        for (id, title) in [("a", "Software Engineering"), ("b", "Software Engineer")] {
            conn.execute("INSERT INTO jobs(id,title,employer,location,state) VALUES(?1,?2,'Example Labs','','\"discovered\"')", params![id,title]).unwrap();
            conn.execute(
                "INSERT INTO job_employer_tokens(job_id,token) VALUES(?1,'example'),(?1,'labs')",
                [id],
            )
            .unwrap();
            conn.execute("INSERT INTO job_employer_indexed(job_id) VALUES(?1)", [id])
                .unwrap();
        }
        let store = Store::migrate(conn).unwrap();
        assert!(store.duplicate_index_pending().unwrap());
        assert_eq!(
            store.index_next_duplicate_job("").unwrap().as_deref(),
            Some("a")
        );
        let pairs = store.possible_duplicates().unwrap();
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].status, "pending");
        assert!(store.has_duplicate_hold("a").unwrap());
        assert!(store.has_duplicate_hold("b").unwrap());
    }

    #[test]
    fn crowded_employer_retrieves_reworded_roles_without_displacing_existing_candidates() {
        let mut store = Store::in_memory().unwrap();
        let mut outside = job(
            "z-old",
            "Sr. Software Developer II – Berlin",
            "Λύση GmbH",
            None,
        );
        outside.source = "lever".into();
        store.upsert_job(&outside).unwrap();
        store.find_possible_duplicates(&outside).unwrap();
        let mut focus = job("focus", "Software Engineer 2, Senior", "ΛΎΣΗ", None);
        focus.source = "user_supplied_url".into();
        store.upsert_job(&focus).unwrap();
        // Fill the ordinary employer page. The last row has a qualifying
        // partial title that must not be crowded out by the additional lookup.
        for n in 0..200 {
            let id = format!("a-{n:03}");
            let title = if n == 199 {
                "Senior Software Engineer 2 Platform"
            } else {
                "Administrator"
            };
            store.upsert_job(&job(&id, title, "Λύση", None)).unwrap();
            store
                .conn
                .execute(
                    "INSERT INTO job_employer_tokens(job_id,token) VALUES(?1,'λύση')",
                    [&id],
                )
                .unwrap();
        }
        let ordinary: i64 = store
            .conn
            .query_row(
                "SELECT count(*) FROM job_employer_tokens WHERE token='λύση' AND job_id<'z-old'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(ordinary, 200);
        let pairs = store.find_possible_duplicates(&focus).unwrap();
        assert!(pairs
            .iter()
            .all(|p| p.status == "pending" && p.preferred_job.is_none()));
        assert_eq!(
            pairs
                .iter()
                .map(|p| p.counterpart("focus"))
                .collect::<BTreeSet<_>>(),
            BTreeSet::from(["a-199", "z-old"])
        );
        assert_eq!(store.duplicate_coverage_counts().unwrap().2, 1);
        outside.title = "Marketing Director".into();
        store.upsert_job(&outside).unwrap();
        assert!(!store
            .find_possible_duplicates(&focus)
            .unwrap()
            .iter()
            .any(|p| p.counterpart("focus") == "z-old"));
    }

    #[test]
    fn place_prefix_requires_a_separate_location_and_substantial_title() {
        for title in ["Αθήνα – Software Developer", "ΑΘΉΝΑ | Software Engineer"] {
            assert_eq!(
                super::prefixed_role(title, "Αθήνα, Ελλάδα; Berlin"),
                Some(super::title_words("Software Engineer"))
            );
            assert!(super::prefixed_role(title, "Berlin").is_none());
        }
        for title in [
            "Austin – Engineer",
            "Austin-Software Developer",
            "Austin – ",
            "Austinville – Software Engineer",
        ] {
            assert!(super::prefixed_role(title, "Austin, TX").is_none());
        }
    }

    #[test]
    fn crowded_place_prefix_retrieval_works_both_ways_and_invalidates_on_edit() {
        for reverse in [false, true] {
            let mut store = Store::in_memory().unwrap();
            let mut first = job("z-old", "Software Engineer", "Example", None);
            let mut focus = job("z-new", "Austin – Software Engineer", "Example", None);
            first.location = "Austin, TX".into();
            focus.location = first.location.clone();
            if reverse {
                std::mem::swap(&mut first.title, &mut focus.title);
            }
            store.upsert_job(&first).unwrap();
            store.find_possible_duplicates(&first).unwrap();
            store.upsert_job(&focus).unwrap();
            store
                .conn
                .execute_batch(
                    r#"
                WITH RECURSIVE items(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM items WHERE n<200)
                INSERT INTO jobs(id,title,employer,location,state)
                    SELECT 'a-'||n,'Contracts Manager','Example','Paris','"discovered"' FROM items;
                INSERT INTO job_employer_tokens(job_id,token)
                    SELECT id,'example' FROM jobs WHERE id LIKE 'a-%';
            "#,
                )
                .unwrap();
            let pairs = store.find_possible_duplicates(&focus).unwrap();
            assert_eq!(pairs.len(), 1);
            assert_eq!(pairs[0].counterpart("z-new"), "z-old");
            assert_eq!(pairs[0].status, "pending");
            assert_eq!(pairs[0].score, 80);
            if reverse {
                first.location = "Paris".into();
                store.upsert_job(&first).unwrap();
                store.find_possible_duplicates(&first).unwrap();
            } else {
                focus.location = "Paris".into();
                store.upsert_job(&focus).unwrap();
            }
            assert!(store.find_possible_duplicates(&focus).unwrap().is_empty());
        }
    }

    #[test]
    fn prefix_upgrade_requeues_only_matching_rows_and_keeps_decisions() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        for sql in &crate::MIGRATIONS[..79] {
            conn.execute_batch(sql).unwrap();
        }
        conn.execute_batch(r#"
            WITH RECURSIVE items(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM items WHERE n<70)
            INSERT INTO jobs(id,title,employer,location,state)
                SELECT 'a-'||n,'Αθήνα – Software Engineer','Example','Αθήνα, Ελλάδα','"discovered"' FROM items;
            INSERT INTO jobs(id,title,employer,location,state)
                VALUES('b','Sales - Account Executive','Example','London','"discovered"');
            INSERT INTO job_employer_indexed(job_id) SELECT id FROM jobs;
            INSERT INTO possible_duplicates(job_a,job_b,score,reason,status)
                VALUES('a-1','b',90,'prior decision','different');
        "#).unwrap();
        let store = Store::migrate(conn).unwrap();
        let remaining: String = store
            .conn
            .query_row(
                "SELECT group_concat(job_id) FROM job_employer_indexed",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(remaining, "b");
        let status: String = store
            .conn
            .query_row(
                "SELECT status FROM possible_duplicates WHERE job_a='a-1' AND job_b='b'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(status, "different");
    }

    #[test]
    fn role_key_migration_requeues_crowded_peers_and_preserves_decisions() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        for sql in &crate::MIGRATIONS[..76] {
            conn.execute_batch(sql).unwrap();
        }
        conn.execute_batch(r#"
          INSERT INTO jobs(id,title,employer,location,state) VALUES
            ('a','Sr Engineer','Example','Berlin','"discovered"'),
            ('b','Senior Developer','Example Ltd','Berlin','"discovered"'),
            ('c','Senior Developer','Unrelated','Berlin','"discovered"');
          INSERT INTO job_employer_indexed(job_id) SELECT id FROM jobs;
          INSERT INTO job_employer_tokens(job_id,token) VALUES('a','example'),('b','example'),('c','unrelated');
          INSERT INTO job_duplicate_coverage(job_id,status,candidates) VALUES
            ('a','bounded',200),('b','complete',1),('c','bounded',200);
          INSERT INTO possible_duplicates(job_a,job_b,score,reason,status) VALUES('a','b',90,'prior decision','different');
        "#).unwrap();
        let store = Store::migrate(conn).unwrap();
        assert_eq!(store.duplicate_coverage_counts().unwrap(), (3, 1, 1, 0));
        assert_eq!(
            store.index_next_duplicate_job("").unwrap().as_deref(),
            Some("a")
        );
        assert!(!store.duplicate_index_pending().unwrap());
        let status: String = store
            .conn
            .query_row(
                "SELECT status FROM possible_duplicates WHERE job_a='a' AND job_b='b'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(status, "different");
    }

    #[test]
    fn crowded_shared_url_is_bounded_and_reports_incomplete_coverage() {
        let mut store = Store::in_memory().unwrap();
        for n in 0..201 {
            let mut item = job(&format!("job-{n:03}"), "Role", "Example", None);
            item.canonical_url = Some("https://example.org/apply".into());
            store.upsert_job(&item).unwrap();
        }
        let mut target = job("target", "Role", "Example", None);
        target.canonical_url = Some("https://example.org/apply".into());
        store.upsert_job(&target).unwrap();
        assert_eq!(store.find_possible_duplicates(&target).unwrap().len(), 200);
        let status: String = store
            .conn
            .query_row(
                "SELECT status FROM job_duplicate_coverage WHERE job_id='target'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(status, "bounded");
    }

    #[test]
    fn incomplete_duplicate_decisions_hold_both_listings() {
        let mut store = Store::in_memory().unwrap();
        let first = job("a", "Engineer", "Example", None);
        let second = job("b", "Engineer", "Example", None);
        for item in [&first, &second] {
            store.upsert_job(item).unwrap();
            store.find_possible_duplicates(item).unwrap();
        }
        for (status, preferred) in [
            ("same", None),
            ("same", Some("other")),
            ("unrecognized", None),
        ] {
            store.conn.execute("UPDATE possible_duplicates SET status=?1, preferred_job=?2 WHERE job_a='a' AND job_b='b'", params![status, preferred]).unwrap();
            assert!(store.has_duplicate_hold("a").unwrap());
            assert!(store.has_duplicate_hold("b").unwrap());
            let pair = store.possible_duplicates().unwrap().remove(0);
            assert_eq!(pair.status, "pending");
            assert!(pair.preferred_job.is_none());
            assert!(pair.reason.contains("review it again"));
            assert!(store.pending_duplicate_pair("a", "b").unwrap());
            assert!(!store
                .decide_duplicate_at_revision("a", "b", true, pair.revision + 1)
                .unwrap());
            assert!(store
                .decide_duplicate_at_revision("a", "b", true, pair.revision)
                .unwrap());
            assert!(!store
                .decide_duplicate_at_revision("a", "b", true, pair.revision)
                .unwrap());
            assert!(!store.has_duplicate_hold("a").unwrap());
            assert!(store.has_duplicate_hold("b").unwrap());
        }
        store.conn.execute("UPDATE possible_duplicates SET status='same', preferred_job='a' WHERE job_a='a' AND job_b='b'", []).unwrap();
        assert!(!store.has_duplicate_hold("a").unwrap());
        assert!(store.has_duplicate_hold("b").unwrap());
        store.conn.execute("UPDATE possible_duplicates SET status='different', preferred_job=NULL WHERE job_a='a' AND job_b='b'", []).unwrap();
        assert!(!store.has_duplicate_hold("a").unwrap());
        assert!(!store.has_duplicate_hold("b").unwrap());
    }

    #[test]
    fn duplicate_decision_rejects_stale_pending_revision_and_replay() {
        let mut store = Store::in_memory().unwrap();
        let mut first = job("a", "Engineer", "Example", None);
        let second = job("b", "Engineer", "Example", None);
        for item in [&first, &second] {
            store.upsert_job(item).unwrap();
            store.find_possible_duplicates(item).unwrap();
        }
        let initial = store.possible_duplicates().unwrap()[0].revision;
        first.title = "Senior Engineer".into();
        store.upsert_job(&first).unwrap();
        let fresh = store.possible_duplicates().unwrap()[0].revision;
        assert!(fresh > initial);
        assert!(!store
            .decide_duplicate_at_revision("a", "b", false, initial)
            .unwrap());
        assert!(store.pending_duplicate_pair("a", "b").unwrap());
        store
            .set_job_description(&first.id, Some("New fictional duties"))
            .unwrap();
        assert!(!store
            .decide_duplicate_at_revision("a", "b", false, fresh)
            .unwrap());
        let current = store.possible_duplicates().unwrap()[0].revision;
        assert!(store
            .decide_duplicate_at_revision("a", "b", false, current)
            .unwrap());
        assert!(!store
            .decide_duplicate_at_revision("a", "b", true, current)
            .unwrap());
    }

    #[test]
    fn changed_listing_reopens_different_decision_atomically() {
        let mut store = Store::in_memory().unwrap();
        let mut first = job("a", "Engineer", "Example", None);
        let second = job("b", "Engineer", "Example", None);
        for item in [&first, &second] {
            store.upsert_job(item).unwrap();
            store.find_possible_duplicates(item).unwrap();
        }
        assert!(store.decide_duplicate("a", "b", false).unwrap());
        assert!(!store.has_duplicate_hold("a").unwrap());
        first.last_seen = Some("2".into());
        store.upsert_job(&first).unwrap();
        assert!(!store.has_duplicate_hold("a").unwrap());
        first.title = "Senior Engineer".into();
        store.upsert_job(&first).unwrap();
        assert!(store.has_duplicate_hold("a").unwrap());
        assert!(store.pending_duplicate_pair("a", "b").unwrap());
        let previous = store
            .possible_duplicates()
            .unwrap()
            .remove(0)
            .previous_decision
            .unwrap();
        assert_eq!(previous.status, "different");
        assert_eq!(previous.changed_job, "a");
        assert!(store.possible_duplicates().unwrap()[0]
            .reason
            .contains("after duplicate review"));
        store.find_possible_duplicates(&first).unwrap();
        assert!(store.possible_duplicates().unwrap()[0]
            .reason
            .contains("after duplicate review"));
        let count: i64 = store
            .conn
            .query_row("SELECT count(*) FROM duplicate_reopen_log", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(count, 1);
        assert!(store.decide_duplicate("a", "b", false).unwrap());
        store
            .set_job_description(&first.id, Some("New duties"))
            .unwrap();
        assert!(store.pending_duplicate_pair("a", "b").unwrap());
        assert!(store.decide_duplicate("a", "b", false).unwrap());
        store
            .set_job_description(&first.id, Some("New duties"))
            .unwrap();
        assert!(!store.has_duplicate_hold("a").unwrap());
        store.conn.execute_batch("CREATE TRIGGER fail_reopen BEFORE INSERT ON duplicate_reopen_log BEGIN SELECT RAISE(ABORT, 'fixture'); END;").unwrap();
        first.title = "Changed again".into();
        assert!(store.upsert_job(&first).is_err());
        assert_eq!(
            store.get_job(&first.id).unwrap().unwrap().title,
            "Senior Engineer"
        );
        assert!(!store.has_duplicate_hold("a").unwrap());
        store
            .conn
            .execute_batch("DROP TRIGGER fail_reopen;")
            .unwrap();
        assert!(store.decide_duplicate("a", "b", true).unwrap());
        assert!(!store.has_duplicate_hold("a").unwrap());
        assert!(store.has_duplicate_hold("b").unwrap());
        first.title = "Senior Engineer".into();
        first.remote = true;
        store.upsert_job(&first).unwrap();
        assert!(store.has_duplicate_hold("a").unwrap());
        assert!(store.has_duplicate_hold("b").unwrap());
        let prior: (String, Option<String>) = store.conn.query_row("SELECT previous_status,previous_preferred FROM duplicate_reopen_log ORDER BY id DESC LIMIT 1", [], |row| Ok((row.get(0)?,row.get(1)?))).unwrap();
        assert_eq!(prior, ("same".into(), Some("a".into())));
        let previous = store
            .possible_duplicates()
            .unwrap()
            .remove(0)
            .previous_decision
            .unwrap();
        assert_eq!(previous.status, "same");
        assert_eq!(previous.preferred_job.as_deref(), Some("a"));
    }

    fn check_background_indexer_yields(writer: &mut Store, indexer: &Store) {
        let candidate = job("pending", "Engineer", "Example", None);
        writer.upsert_job(&candidate).unwrap();
        indexer.configure_nonblocking_duplicate_indexer().unwrap();
        let timeout: i64 = indexer
            .conn
            .query_row("PRAGMA busy_timeout", [], |r| r.get(0))
            .unwrap();
        assert_eq!(timeout, 0);
        writer.conn.execute_batch("BEGIN IMMEDIATE").unwrap();
        let error = indexer.index_next_duplicate_job("").unwrap_err();
        assert!(Store::duplicate_index_is_busy(&error));
        writer.conn.execute_batch("ROLLBACK").unwrap();
        assert!(indexer.duplicate_index_pending().unwrap());
        assert_eq!(
            indexer.index_next_duplicate_job("").unwrap().as_deref(),
            Some("pending")
        );
        assert!(!writer.duplicate_index_pending().unwrap());
        writer.conn.execute_batch("BEGIN IMMEDIATE").unwrap();
        let idle = indexer.index_next_duplicate_step("").unwrap();
        assert!(idle.cursor.is_none() && !idle.compared && !idle.more_pending);
        writer.conn.execute_batch("ROLLBACK").unwrap();
    }

    #[test]
    fn background_indexer_yields_to_writer_and_retries() {
        let path = std::env::temp_dir().join(format!(
            "waypoint-index-lock-{}-{}.sqlite",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        {
            let mut writer = Store::open(&path).unwrap();
            let indexer = Store::open(&path).unwrap();
            check_background_indexer_yields(&mut writer, &indexer);
        }
        std::fs::remove_file(path).unwrap();
    }

    #[cfg(feature = "sqlcipher")]
    #[test]
    fn encrypted_background_indexer_yields_to_writer_and_retries() {
        let path = std::env::temp_dir().join(format!(
            "waypoint-index-cipher-lock-{}-{}.sqlite",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        {
            let mut writer = Store::open_encrypted(&path, &[19; 32]).unwrap();
            let indexer = Store::open_encrypted(&path, &[19; 32]).unwrap();
            check_background_indexer_yields(&mut writer, &indexer);
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn missing_employer_with_matching_requisition_and_role_is_reviewed_in_either_order() {
        for reverse in [false, true] {
            let mut store = Store::in_memory().unwrap();
            let known = job(
                "known",
                "Senior Software Engineer",
                "Example Labs",
                Some("REQ-481"),
            );
            let missing = job("missing", "Software Engineer", "", Some("req-481"));
            for item in if reverse {
                [&missing, &known]
            } else {
                [&known, &missing]
            } {
                store.upsert_job(item).unwrap();
                store.find_possible_duplicates(item).unwrap();
            }
            let matches = store.possible_duplicates().unwrap();
            assert_eq!(matches.len(), 1);
            assert_eq!(matches[0].status, "pending");
            assert!(matches[0].reason.contains("Employer missing"));
            assert!(store.has_duplicate_hold("known").unwrap());
            assert!(store.has_duplicate_hold("missing").unwrap());
            assert_eq!(store.all_jobs().unwrap().len(), 2);
            assert_eq!(store.duplicate_coverage_counts().unwrap().3, 1);
        }
    }

    #[test]
    fn rechecking_missing_employer_does_not_reverse_a_user_decision() {
        let mut store = Store::in_memory().unwrap();
        let known = job(
            "known",
            "Senior Software Engineer",
            "Example Labs",
            Some("REQ-481"),
        );
        let missing = job("missing", "Software Engineer", "", Some("REQ-481"));
        for item in [&known, &missing] {
            store.upsert_job(item).unwrap();
            store.find_possible_duplicates(item).unwrap();
        }
        assert!(store.decide_duplicate("known", "missing", false).unwrap());
        store.find_possible_duplicates(&missing).unwrap();
        assert!(store.possible_duplicates().unwrap().is_empty());
        assert!(!store.has_duplicate_hold("known").unwrap());
        let status: String = store
            .conn
            .query_row(
                "SELECT status FROM possible_duplicates WHERE job_a='known' AND job_b='missing'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(status, "different");
    }

    #[test]
    fn missing_employer_allows_distinct_titles_with_strong_description_evidence() {
        let mut store = Store::in_memory().unwrap();
        let known = job(
            "known",
            "Computational biologist",
            "Example Institute",
            Some("REQ-481"),
        );
        let missing = job("missing", "Genomics specialist", "", Some("REQ-481"));
        let description = "Analyze genomic sequencing data using Python and statistical methods collaborate with research teams prepare reproducible results manage experiments communicate findings across interdisciplinary scientific projects and maintain accurate documentation daily";
        for item in [&known, &missing] {
            store.upsert_job(item).unwrap();
            store
                .set_job_description(&item.id, Some(description))
                .unwrap();
            store.find_possible_duplicates(item).unwrap();
        }
        let matches = store.possible_duplicates().unwrap();
        assert_eq!(matches.len(), 1);
        assert!(matches[0].reason.contains("description overlap 100%"));
        assert_eq!(matches[0].status, "pending");
    }

    #[test]
    fn index_step_distinguishes_scans_comparisons_and_pending_phases() {
        let mut store = Store::in_memory().unwrap();
        let plain = job("a", "Nurse", "Example Hospital", None);
        let numeric = job("b", "Nurse II", "Example Hospital", None);
        for item in [&plain, &numeric] {
            store.upsert_job(item).unwrap();
            store.find_possible_duplicates(item).unwrap();
        }
        store.conn.execute("INSERT INTO meta(key,value) VALUES('duplicate_cross_employer_cursor','z'),('duplicate_title_level_cursor','')", []).unwrap();
        let transition = store.index_next_duplicate_step("").unwrap();
        assert!(transition.cursor.is_none() && !transition.compared && transition.more_pending);
        let compared = store.index_next_duplicate_step("").unwrap();
        assert_eq!(compared.cursor.as_deref(), Some("b"));
        assert!(compared.compared && compared.more_pending);
        let done = store.index_next_duplicate_step("b").unwrap();
        assert!(done.cursor.is_none() && !done.compared && !done.more_pending);
        let mut empty = Store::in_memory().unwrap();
        empty.upsert_job(&plain).unwrap();
        empty.find_possible_duplicates(&plain).unwrap();
        empty
            .conn
            .execute(
                "INSERT INTO meta(key,value) VALUES('duplicate_title_level_cursor','')",
                [],
            )
            .unwrap();
        let scanned = empty.index_next_duplicate_step("").unwrap();
        assert_eq!(scanned.cursor.as_deref(), Some("a"));
        assert!(!scanned.compared && scanned.more_pending);
    }

    #[test]
    #[ignore = "bounded fictional workspace timing fixture"]
    fn measure_title_level_recheck_over_indexed_jobs() {
        let store = Store::in_memory().unwrap();
        measure_title_level_recheck(&store);
    }

    fn measure_title_level_recheck(store: &Store) {
        store.conn.execute_batch("BEGIN").unwrap();
        for index in 0..10_000 {
            let id = format!("job-{index:05}");
            let title = if index % 1000 == 0 {
                "Engineer II"
            } else {
                "Software Engineer"
            };
            let employer = format!("company{index}");
            store.conn.execute("INSERT INTO jobs(id,title,employer,location,state) VALUES(?1,?2,?3,'','\"discovered\"')", params![id,title,employer]).unwrap();
            store
                .conn
                .execute("INSERT INTO job_employer_indexed(job_id) VALUES(?1)", [&id])
                .unwrap();
            store
                .conn
                .execute(
                    "INSERT INTO job_employer_tokens(job_id,token) VALUES(?1,?2)",
                    params![id, employer],
                )
                .unwrap();
        }
        store
            .conn
            .execute(
                "INSERT INTO meta(key,value) VALUES('duplicate_title_level_cursor','')",
                [],
            )
            .unwrap();
        store.conn.execute_batch("COMMIT").unwrap();
        let start = std::time::Instant::now();
        let mut max_step = std::time::Duration::ZERO;
        let mut steps = 0;
        let mut after = String::new();
        while store.duplicate_index_pending().unwrap() {
            let step = std::time::Instant::now();
            after = store
                .index_next_duplicate_job(&after)
                .unwrap()
                .unwrap_or_default();
            max_step = max_step.max(step.elapsed());
            steps += 1;
            assert!(steps <= 170);
        }
        println!("10,000 fictional indexed jobs, 10 affected titles: {steps} bounded steps, total {:?}, slowest {:?}; distinct employers, no descriptions or production delays", start.elapsed(), max_step);
    }

    #[cfg(feature = "sqlcipher")]
    #[test]
    #[ignore = "bounded encrypted disk workspace timing fixture"]
    fn measure_encrypted_title_level_recheck_over_indexed_jobs() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .canonicalize()
            .unwrap();
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = root.join(format!(
            "waypoint-title-timing-{}-{nonce}.sqlite",
            std::process::id()
        ));
        assert!(!path.exists() && path.starts_with(&root));
        {
            let store = Store::open_encrypted(&path, &[17; 32]).unwrap();
            measure_title_level_recheck(&store);
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    #[ignore = "bounded in-memory duplicate-index timing fixture"]
    fn measure_duplicate_index_on_distinct_titles_and_long_descriptions() {
        let mut store = Store::in_memory().unwrap();
        let description = (0..2500)
            .map(|i| format!("skill{i:04} "))
            .collect::<String>();
        for index in 0..200 {
            let item = job(
                &format!("candidate-{index:03}"),
                "Software Engineer",
                "Example Labs",
                None,
            );
            store.upsert_job(&item).unwrap();
            store
                .set_job_description(&item.id, Some(&description))
                .unwrap();
            store.find_possible_duplicates(&item).unwrap();
        }
        let target = job("target", "Computational Scientist", "Example Labs", None);
        store.upsert_job(&target).unwrap();
        store
            .set_job_description(&target.id, Some(&description))
            .unwrap();
        let start = std::time::Instant::now();
        let matches = store.find_possible_duplicates(&target).unwrap();
        println!(
            "Fictional duplicate index: {} candidates, description bytes {}, elapsed {:?}",
            matches.len(),
            description.len(),
            start.elapsed()
        );
        assert_eq!(matches.len(), 200);
    }

    #[cfg(feature = "sqlcipher")]
    #[test]
    #[ignore = "bounded encrypted disk duplicate-index timing fixture"]
    fn measure_encrypted_duplicate_index_on_distinct_titles_and_long_descriptions() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .canonicalize()
            .unwrap();
        let path = root.join(format!(
            "waypoint-index-timing-{}-{}.sqlite",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        assert!(!path.exists() && path.starts_with(&root));
        {
            let mut store = Store::open_encrypted(&path, &[17; 32]).unwrap();
            let description = (0..2500)
                .map(|i| format!("skill{i:04} "))
                .collect::<String>();
            store.conn.execute_batch("BEGIN").unwrap();
            for index in 0..200 {
                let item = job(
                    &format!("candidate-{index:03}"),
                    "Software Engineer",
                    "Example Labs",
                    None,
                );
                store.upsert_job(&item).unwrap();
                store
                    .set_job_description(&item.id, Some(&description))
                    .unwrap();
                store
                    .conn
                    .execute(
                        "INSERT INTO job_employer_tokens(job_id,token) VALUES(?1,'example')",
                        [item.id.as_str()],
                    )
                    .unwrap();
                store
                    .conn
                    .execute(
                        "INSERT INTO job_employer_indexed(job_id) VALUES(?1)",
                        [item.id.as_str()],
                    )
                    .unwrap();
                store.conn.execute("INSERT INTO job_duplicate_coverage(job_id,status,candidates) VALUES(?1,'complete',0)", [item.id.as_str()]).unwrap();
            }
            store.conn.execute_batch("COMMIT").unwrap();
            let target = job("target", "Computational Scientist", "Example Labs", None);
            store.upsert_job(&target).unwrap();
            store
                .set_job_description(&target.id, Some(&description))
                .unwrap();
            let start = std::time::Instant::now();
            assert_eq!(
                store.index_next_duplicate_job("").unwrap().as_deref(),
                Some("target")
            );
            let matches = store.possible_duplicates().unwrap();
            println!("Fictional SQLCipher disk duplicate index: {} candidates, description bytes {}, elapsed {:?}", matches.len(), description.len(), start.elapsed());
            assert_eq!(matches.len(), 200);
        }
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn strong_title_candidate_does_not_load_descriptions_but_different_titles_do() {
        let mut store = Store::in_memory().unwrap();
        let first = job("first", "Software Engineer", "Example Labs", None);
        let mut second = job("second", "Software Engineer", "Example Labs", None);
        store.upsert_job(&first).unwrap();
        store.find_possible_duplicates(&first).unwrap();
        store.upsert_job(&second).unwrap();
        store
            .set_job_description(&second.id, Some("temporary"))
            .unwrap();
        store
            .conn
            .execute(
                "UPDATE job_descriptions SET content=X'ff' WHERE job_id='second'",
                [],
            )
            .unwrap();
        let candidates = store.find_possible_duplicates(&second).unwrap();
        assert_eq!(candidates.len(), 1);
        assert!(candidates[0].reason.contains("description not compared"));
        second.title = "Different position".into();
        store.upsert_job(&second).unwrap();
        assert!(store.find_possible_duplicates(&second).is_err());
    }

    #[test]
    fn missing_employer_requisition_alone_is_not_sufficient() {
        let mut store = Store::in_memory().unwrap();
        let known = job(
            "known",
            "Research Scientist",
            "Example Labs",
            Some("REQ-481"),
        );
        let unrelated = job("other", "Restaurant Manager", "", Some("REQ-481"));
        let other_id = job("other-id", "Research Scientist", "", Some("REQ-999"));
        let no_id = job("no-id", "Research Scientist", "", None);
        for item in [&known, &unrelated, &other_id, &no_id] {
            store.upsert_job(item).unwrap();
            store.find_possible_duplicates(item).unwrap();
        }
        assert!(store.possible_duplicates().unwrap().is_empty());
    }

    #[test]
    fn employer_initials_find_expanded_names_without_merging() {
        assert_eq!(
            employer_acronym("International Business Machines Corporation").as_deref(),
            Some("ibm")
        );
        assert_eq!(employer_acronym("I.B.M. Ltd").as_deref(), Some("ibm"));
        for reverse in [false, true] {
            let mut store = Store::in_memory().unwrap();
            let a = job("a", "Senior Software Engineer", "IBM Ltd", None);
            let b = job(
                "b",
                "Senior Software Developer",
                "International Business Machines Corporation",
                None,
            );
            let order = if reverse { [&b, &a] } else { [&a, &b] };
            for item in order {
                store.upsert_job(item).unwrap();
                store.find_possible_duplicates(item).unwrap();
            }
            let matches = store.possible_duplicates().unwrap();
            assert_eq!(matches.len(), 1);
            assert_eq!(matches[0].status, "pending");
            assert!(matches[0]
                .reason
                .contains("initials can belong to different employers"));
            assert_eq!(store.all_jobs().unwrap().len(), 2);
            assert!(store.has_duplicate_hold("a").unwrap());
            assert!(store.has_duplicate_hold("b").unwrap());
            let other = job("other", "Restaurant Manager", "IBM", None);
            store.upsert_job(&other).unwrap();
            assert!(store.find_possible_duplicates(&other).unwrap().is_empty());
        }
    }

    #[test]
    fn idle_index_rolls_back_partial_pairs_after_a_write_failure() {
        let mut store = Store::in_memory().unwrap();
        let a = job("a", "Engineer", "Example Labs", None);
        let b = job("b", "Engineer", "Example Labs", None);
        let target = job("target", "Engineer", "Example Labs", None);
        for item in [&a, &b] {
            store.upsert_job(item).unwrap();
            store.find_possible_duplicates(item).unwrap();
        }
        store.upsert_job(&target).unwrap();
        store.conn.execute_batch("CREATE TRIGGER fixture_fail_second_pair BEFORE INSERT ON possible_duplicates WHEN NEW.job_a='b' AND NEW.job_b='target' BEGIN SELECT RAISE(ABORT, 'fixture failure'); END;").unwrap();
        assert!(store.index_next_duplicate_job("").is_err());
        assert!(store.duplicate_index_pending().unwrap());
        let count: u64 = store
            .conn
            .query_row(
                "SELECT COUNT(*) FROM possible_duplicates WHERE job_b='target'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
        store
            .conn
            .execute_batch("DROP TRIGGER fixture_fail_second_pair")
            .unwrap();
        assert_eq!(
            store.index_next_duplicate_job("").unwrap().as_deref(),
            Some("target")
        );
        assert_eq!(
            store
                .possible_duplicates()
                .unwrap()
                .iter()
                .filter(|pair| pair.job_b == "target")
                .count(),
            2
        );
    }

    #[test]
    fn requisition_update_rolls_back_when_duplicate_indexing_fails() {
        let mut store = Store::in_memory().unwrap();
        let original = job("rollback", "Engineer", "Example", None);
        store.upsert_job(&original).unwrap();
        store.find_possible_duplicates(&original).unwrap();
        store.conn.execute_batch("CREATE TRIGGER fail_duplicate_refresh BEFORE INSERT ON job_employer_tokens BEGIN SELECT RAISE(ABORT, 'fixture failure'); END;").unwrap();
        let mut changed = original.clone();
        changed.requisition_id = Some("REQ-123".into());
        assert!(store.add_requisition_and_refresh(&changed).is_err());
        let stored: Option<String> = store
            .conn
            .query_row(
                "SELECT requisition_id FROM jobs WHERE id='rollback'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(stored, None);
        assert_eq!(store.duplicate_coverage_counts().unwrap().1, 0);
    }

    #[test]
    fn manual_job_insert_rolls_back_when_duplicate_indexing_fails() {
        let mut store = Store::in_memory().unwrap();
        store.conn.execute_batch("CREATE TRIGGER fail_new_job_index BEFORE INSERT ON job_employer_tokens BEGIN SELECT RAISE(ABORT, 'fixture failure'); END;").unwrap();
        let candidate = job("new-job", "Engineer", "Example", Some("REQ-123"));
        assert!(store
            .insert_manual_job(&candidate, Some("Fictional description"))
            .is_err());
        let count: i64 = store
            .conn
            .query_row("SELECT count(*) FROM jobs WHERE id='new-job'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(count, 0);
        let descriptions: i64 = store
            .conn
            .query_row(
                "SELECT count(*) FROM job_descriptions WHERE job_id='new-job'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(descriptions, 0);
    }

    #[test]
    fn reports_comparison_caps_and_missing_employers_as_incomplete() {
        let mut store = Store::in_memory().unwrap();
        let target = job("target", "Engineer", "Example", None);
        store.upsert_job(&target).unwrap();
        for index in 0..200 {
            let candidate = job(
                &format!("candidate-{index:03}"),
                "Engineer",
                "Example",
                None,
            );
            store.upsert_job(&candidate).unwrap();
            store
                .conn
                .execute(
                    "INSERT INTO job_employer_tokens(job_id,token) VALUES(?1,'example')",
                    [candidate.id.as_str()],
                )
                .unwrap();
        }
        store.find_possible_duplicates(&target).unwrap();
        let missing = job("missing", "Role", "X", None);
        store.upsert_job(&missing).unwrap();
        store.find_possible_duplicates(&missing).unwrap();
        assert_eq!(store.duplicate_coverage_counts().unwrap(), (202, 200, 1, 1));
        let mut changed = target.clone();
        changed.title = "Changed role".into();
        store.upsert_job(&changed).unwrap();
        assert_eq!(store.duplicate_coverage_counts().unwrap(), (202, 201, 0, 1));
    }

    #[test]
    fn matching_requisition_is_considered_before_a_crowded_employer_cap() {
        let mut store = Store::in_memory().unwrap();
        for index in 0..205 {
            let candidate = job(&format!("a-{index:03}"), "Engineer", "Example", None);
            store.upsert_job(&candidate).unwrap();
            store
                .conn
                .execute(
                    "INSERT INTO job_employer_tokens(job_id,token) VALUES(?1,'example')",
                    [candidate.id.as_str()],
                )
                .unwrap();
        }
        let matching = job(
            "z-matching",
            "Different role wording",
            "Example",
            Some(" req-42 "),
        );
        store.upsert_job(&matching).unwrap();
        store
            .conn
            .execute(
                "INSERT INTO job_employer_tokens(job_id,token) VALUES(?1,'example')",
                [matching.id.as_str()],
            )
            .unwrap();
        let unrelated = job(
            "unrelated",
            "Research specialist",
            "Other Company",
            Some("REQ-42"),
        );
        store.upsert_job(&unrelated).unwrap();
        store
            .conn
            .execute(
                "INSERT INTO job_employer_tokens(job_id,token) VALUES(?1,'other')",
                [unrelated.id.as_str()],
            )
            .unwrap();
        let target = job("target", "Research specialist", "Example", Some("REQ-42"));
        store.upsert_job(&target).unwrap();
        let pairs = store.find_possible_duplicates(&target).unwrap();
        assert!(pairs.iter().any(|pair| pair.job_a == "target"
            && pair.job_b == "z-matching"
            && pair.status == "pending"));
        assert!(!pairs
            .iter()
            .any(|pair| pair.job_a == "unrelated" || pair.job_b == "unrelated"));
        assert!(store.has_duplicate_hold("target").unwrap());
        let coverage: String = store
            .conn
            .query_row(
                "SELECT status FROM job_duplicate_coverage WHERE job_id='target'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(coverage, "bounded");
    }

    #[test]
    fn reindexes_older_jobs_and_finds_reordered_unicode_employers_with_requisition() {
        let mut store = Store::in_memory().unwrap();
        let a = job(
            "a",
            "Research scientist",
            "Müller Global GmbH",
            Some("REQ-42"),
        );
        let b = job(
            "b",
            "Laboratory specialist",
            "Global Müller Ltd",
            Some("req-42"),
        );
        store.upsert_job(&a).unwrap();
        store.upsert_job(&b).unwrap();
        assert!(store.duplicate_index_pending().unwrap());
        assert_eq!(
            store.index_next_duplicate_job("").unwrap().as_deref(),
            Some("a")
        );
        assert_eq!(
            store.index_next_duplicate_job("a").unwrap().as_deref(),
            Some("b")
        );
        assert!(!store.duplicate_index_pending().unwrap());
        let pairs = store.possible_duplicates().unwrap();
        assert_eq!(pairs.len(), 1);
        assert!(pairs[0].reason.contains("Matching requisition"));
        assert!(store.has_duplicate_hold("a").unwrap());
    }

    #[test]
    fn shared_lever_posting_ids_leave_corroborated_and_saved_reviews_available() {
        let mut store = Store::in_memory().unwrap();
        let mut global = job(
            "global",
            "Research scientist",
            "Fixture",
            Some("posting-17"),
        );
        global.source = "lever".into();
        global.canonical_url = Some("https://jobs.lever.co/fixture/posting-17".into());
        let mut european = job(
            "european",
            "Research scientist",
            "Fixture",
            Some("posting-17"),
        );
        european.source = "lever".into();
        european.canonical_url = Some("https://jobs.eu.lever.co/fixture/posting-17".into());
        store.upsert_job(&global).unwrap();
        store.find_possible_duplicates(&global).unwrap();
        store.upsert_job(&european).unwrap();
        let pairs = store.find_possible_duplicates(&european).unwrap();
        assert_eq!(pairs.len(), 1);
        assert!(pairs[0].reason.contains("distinct Lever boards"));
        assert!(!pairs[0].reason.contains("Matching requisition identifiers"));

        store.conn.execute("UPDATE possible_duplicates SET reason='Title overlap 100%. Matching requisition identifiers.'", []).unwrap();
        let old = store.possible_duplicates().unwrap().remove(0);
        assert_eq!(old.status, "pending");
        assert!(old.reason.contains("distinct Lever boards"));
        assert!(!old.reason.contains("Matching requisition identifiers"));
        assert!(store
            .decide_duplicate_at_revision("european", "global", false, old.revision)
            .unwrap());
        assert!(store.possible_duplicates().unwrap().is_empty());
        let status: String = store
            .conn
            .query_row("SELECT status FROM possible_duplicates", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(status, "different");
    }

    #[test]
    fn only_a_source_bound_lever_posting_identifies_its_board() {
        let global = Requisition {
            id: Some("shared-1"),
            source: Some("lever"),
            url: Some("https://jobs.lever.co:443/fixture/shared-1?source=career"),
        };
        let european = Requisition {
            url: Some("https://jobs.eu.lever.co/fixture/shared-1"),
            ..global
        };
        assert!(compare_requisitions(global, european) == RequisitionEvidence::SeparateLeverBoards);
        let another_board = Requisition {
            url: Some("https://jobs.lever.co/subsidiary/shared-1"),
            ..global
        };
        assert!(
            compare_requisitions(global, another_board) == RequisitionEvidence::SeparateLeverBoards
        );
        for uncertain in [
            Requisition {
                source: Some("manual"),
                ..european
            },
            Requisition {
                url: Some("https://jobs.eu.lever.co/fixture/different-id"),
                ..european
            },
            Requisition {
                url: Some("https://jobs.eu.lever.co.example.org/fixture/shared-1"),
                ..european
            },
        ] {
            assert!(compare_requisitions(global, uncertain) == RequisitionEvidence::Matching);
        }
        let board_alias = Requisition {
            url: Some("https://jobs.lever.co/FIXTURE/shared-1"),
            ..global
        };
        assert_eq!(
            compare_requisitions(global, board_alias),
            RequisitionEvidence::MatchingPosting
        );
    }

    #[test]
    fn publisher_posting_ids_require_the_same_board_to_support_a_match() {
        const ID: &str = "757b906f-8367-46b9-9f4f-94e1dc129937";
        let mut store = Store::in_memory().unwrap();
        let listing = |id, source: &str, host, board, title| {
            let mut job = job(id, title, "Fictional employer", Some(ID));
            job.source = source.into();
            job.canonical_url = Some(format!("https://{host}/{board}/{ID}"));
            job
        };
        let lever = listing(
            "lever",
            "lever",
            "jobs.lever.co",
            "fixture",
            "Plant Supervisor",
        );
        let ashby = listing(
            "ashby",
            "ashby",
            "jobs.ashbyhq.com",
            "fixture",
            "Library Curator",
        );
        for item in [&lever, &ashby] {
            store.upsert_job(item).unwrap();
            assert!(store.find_possible_duplicates(item).unwrap().is_empty());
        }

        let mut same_board = listing(
            "same",
            "ashby",
            "jobs.ashbyhq.com",
            "FIXTURE",
            "Collections Manager",
        );
        same_board
            .canonical_url
            .as_mut()
            .unwrap()
            .push_str("?utm_source=fixture");
        store.upsert_job(&same_board).unwrap();
        let pairs = store.find_possible_duplicates(&same_board).unwrap();
        assert_eq!(pairs.len(), 1);
        assert!(pairs[0]
            .reason
            .contains("Matching posting ID on the same job board"));
        assert!(!pairs[0].reason.contains("Matching requisition identifiers"));

        let other_board = listing(
            "other",
            "ashby",
            "jobs.ashbyhq.com",
            "fixture-two",
            "Library Curator",
        );
        store.upsert_job(&other_board).unwrap();
        let pairs = store.find_possible_duplicates(&other_board).unwrap();
        assert_eq!(pairs.len(), 1);
        assert!(pairs[0].reason.contains("distinct job boards"));

        // A pre-upgrade proposal retains its decision and uses the corrected
        // source explanation even if stored text still names a requisition.
        store
            .add_ai_duplicates(
                "ashby",
                &[(
                    "lever".into(),
                    "Existing suggestion. Matching requisition identifiers.".into(),
                )],
            )
            .unwrap();
        let legacy = store
            .select_duplicate_pair("lever", "ashby")
            .unwrap()
            .unwrap();
        assert!(legacy.reason.contains("distinct job boards"));
        assert!(!legacy.reason.contains("Matching requisition identifiers"));
        assert!(store
            .decide_duplicate_at_revision("ashby", "lever", false, legacy.revision)
            .unwrap());
        let kept = store
            .select_duplicate_pair("ashby", "lever")
            .unwrap()
            .unwrap();
        assert_eq!(kept.status, "different");
        assert_eq!(kept.revision, legacy.revision);
    }

    #[test]
    fn research_abbreviation_rechecks_existing_jobs_for_review_without_merging() {
        assert!(title_score("R & D Engineer", "Research and Development Engineer") >= 65);
        assert!(title_score("r&d engineer", "Research Development Engineer") >= 65);
        assert!(!title_words("BR&D Engineer").contains("research"));
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        #[cfg(feature = "sqlcipher")]
        conn.execute_batch("PRAGMA key = 'fictional-test-key';")
            .unwrap();
        for migration in &crate::MIGRATIONS[..47] {
            conn.execute_batch(migration).unwrap();
        }
        for (id, title) in [
            ("a", "R & D Engineer"),
            ("b", "Research and Development Engineer"),
        ] {
            conn.execute("INSERT INTO jobs(id,title,employer,location,state) VALUES(?1,?2,'Example Labs','','\"discovered\"')", params![id,title]).unwrap();
            conn.execute(
                "INSERT INTO job_employer_tokens(job_id,token) VALUES(?1,'example'),(?1,'labs')",
                [id],
            )
            .unwrap();
            conn.execute("INSERT INTO job_employer_indexed(job_id) VALUES(?1)", [id])
                .unwrap();
        }
        let store = Store::migrate(conn).unwrap();
        assert!(store.duplicate_index_pending().unwrap());
        assert_eq!(
            store.index_next_duplicate_job("").unwrap().as_deref(),
            Some("a")
        );
        let pairs = store.possible_duplicates().unwrap();
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].status, "pending");
        assert!(store.has_duplicate_hold("a").unwrap());
        assert!(store.has_duplicate_hold("b").unwrap());
    }

    #[test]
    fn equivalent_roman_and_numeric_levels_are_reviewed_without_merging() {
        assert_eq!(title_score("Nurse II", "Nurse 2"), 100);
        assert_eq!(title_score("Nurse III", "Nurse 3"), 100);
        assert!(title_score("Nurse II", "Nurse 3") < 65);
        assert!(title_words("C++ Developer").contains("c++"));
        let mut store = Store::in_memory().unwrap();
        let first = job("roman", "Nurse II", "Example Hospital", None);
        let second = job("digit", "Nurse 2", "Example Hospital", None);
        for item in [&first, &second] {
            store.upsert_job(item).unwrap();
            store.find_possible_duplicates(item).unwrap();
        }
        let pairs = store.possible_duplicates().unwrap();
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].status, "pending");
        assert!(store.has_duplicate_hold("roman").unwrap());
        assert!(store.has_duplicate_hold("digit").unwrap());
    }

    #[test]
    fn canonically_equal_titles_find_an_older_saved_duplicate_candidate() {
        let mut store = Store::in_memory().unwrap();
        let first = job(
            "first",
            "Inge\u{301}nieur e\u{301}lectronique",
            "Fictional employer",
            None,
        );
        let second = job(
            "second",
            "Ingénieur électronique",
            "Fictional employer",
            None,
        );
        store.upsert_job(&first).unwrap();
        assert!(store.find_possible_duplicates(&first).unwrap().is_empty());
        store.upsert_job(&second).unwrap();
        let pairs = store.find_possible_duplicates(&second).unwrap();
        let [pair] = pairs.as_slice() else {
            panic!("expected one duplicate proposal")
        };
        assert_eq!(
            (pair.job_a.as_str(), pair.job_b.as_str()),
            ("first", "second")
        );
        assert_eq!(pair.score, 100);
        assert_eq!(pair.status, "pending");
        assert!(pair.preferred_job.is_none());
        assert_ne!(
            title_words("Ingénieur électronique"),
            title_words("Ingenieur electronique")
        );
        assert_eq!(
            normalized_description_words("Résumé en électronique"),
            normalized_description_words("Re\u{301}sume\u{301} en e\u{301}lectronique")
        );
    }

    #[test]
    fn gender_notation_does_not_hide_title_candidates_or_merge_jobs() {
        assert!(
            title_score(
                "Senior ML Software Engineer (m/f/d)",
                "ML Software Developer"
            ) >= 65
        );
        assert!(
            title_score(
                "Senior ML Software Engineer [w/m/x]",
                "ML Software Developer"
            ) >= 65
        );
        assert!(title_score("Senior ML Software Engineer m/f/d", "ML Software Developer") >= 65);
        assert!(title_words("C Developer (C++)").contains("c"));
        assert!(title_words("Developer (Remote)").contains("remote"));
        assert!(title_score("Senior ML Software Engineer (m/f/d)", "Marketing Director") < 65);
        let mut store = Store::in_memory().unwrap();
        let a = job(
            "a",
            "Senior ML Software Engineer (m/f/d)",
            "Example Research",
            None,
        );
        let b = job("b", "ML Software Developer", "Example Research", None);
        for item in [&a, &b] {
            store.upsert_job(item).unwrap();
            store.find_possible_duplicates(item).unwrap();
        }
        let pairs = store.possible_duplicates().unwrap();
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].status, "pending");
        assert!(store.has_duplicate_hold("a").unwrap());
    }

    #[test]
    fn near_identical_descriptions_can_link_different_titles_without_requisition() {
        let mut store = Store::in_memory().unwrap();
        let a = job("a", "Computational biologist", "Example Institute", None);
        let b = job("b", "Genomics specialist", "Institute Example", None);
        let description = "Analyze genomic sequencing data using Python and statistical methods collaborate with research teams prepare reproducible results manage experiments communicate findings across interdisciplinary scientific projects and maintain accurate documentation daily";
        for item in [&a, &b] {
            store.upsert_job(item).unwrap();
            store
                .set_job_description(&item.id, Some(description))
                .unwrap();
            store.find_possible_duplicates(item).unwrap();
        }
        assert_eq!(store.possible_duplicates().unwrap().len(), 1);
    }

    #[test]
    fn matching_requisition_and_descriptions_flag_cross_employer_reposts() {
        let description = "Analyze genomic sequencing data using Python and statistical methods collaborate with research teams prepare reproducible results manage experiments communicate findings across interdisciplinary scientific projects and maintain accurate documentation daily";
        for reverse in [false, true] {
            let mut store = Store::in_memory().unwrap();
            let first = job(
                "first",
                "Computational biologist",
                "Alpha Institute",
                Some("REQ-481"),
            );
            let second = job(
                "second",
                "Genomics specialist",
                "Beta Staffing",
                Some("req-481"),
            );
            for item in if reverse {
                [&second, &first]
            } else {
                [&first, &second]
            } {
                store.upsert_job(item).unwrap();
                store
                    .set_job_description(&item.id, Some(description))
                    .unwrap();
                store.find_possible_duplicates(item).unwrap();
            }
            let pairs = store.possible_duplicates().unwrap();
            assert_eq!(pairs.len(), 1);
            assert_eq!(pairs[0].status, "pending");
            assert!(pairs[0].reason.contains("Employer names differ"));
            assert!(pairs[0].reason.contains("description overlap 100%"));
            assert_eq!(store.all_jobs().unwrap().len(), 2);
            assert!(store.decide_duplicate("first", "second", false).unwrap());
            store.find_possible_duplicates(&second).unwrap();
            assert!(store.possible_duplicates().unwrap().is_empty());
        }
    }

    #[test]
    fn cross_employer_requisition_and_title_without_matching_description_is_not_a_hold() {
        let mut store = Store::in_memory().unwrap();
        let first = job(
            "first",
            "Software engineer",
            "Alpha Systems",
            Some("REQ-481"),
        );
        let second = job(
            "second",
            "Software engineer",
            "Beta Staffing",
            Some("REQ-481"),
        );
        for item in [&first, &second] {
            store.upsert_job(item).unwrap();
            store.find_possible_duplicates(item).unwrap();
        }
        assert!(store.possible_duplicates().unwrap().is_empty());
        assert!(!store.has_duplicate_hold("first").unwrap());
    }

    #[test]
    fn crowded_requisition_keeps_capacity_for_same_employer_candidates() {
        let mut store = Store::in_memory().unwrap();
        for index in 0..210 {
            let candidate = job(
                &format!("other-{index:03}"),
                "Unrelated role",
                "Beta Staffing",
                Some("REQ-481"),
            );
            store.upsert_job(&candidate).unwrap();
        }
        let neighbor = job(
            "same-employer",
            "Software engineer",
            "Alpha Systems",
            Some("OTHER-REQ"),
        );
        store.upsert_job(&neighbor).unwrap();
        store.find_possible_duplicates(&neighbor).unwrap();
        let source = job(
            "source",
            "Software engineer",
            "Alpha Systems",
            Some("REQ-481"),
        );
        store.upsert_job(&source).unwrap();
        let pairs = store.find_possible_duplicates(&source).unwrap();
        assert!(pairs
            .iter()
            .any(|pair| pair.job_a == "same-employer" || pair.job_b == "same-employer"));
        assert!(store.has_duplicate_hold("source").unwrap());
        assert!(store.duplicate_coverage_counts().unwrap().2 > 0);
    }

    #[test]
    fn greenhouse_opening_reference_does_not_link_saved_roles_by_requisition() {
        let mut store = Store::in_memory().unwrap();
        for (id, title, employer) in [
            ("a", "Investigator", "Fictional employer"),
            ("b", "Account Executive", "Fictional employer"),
            ("c", "Unrelated Role", "Other company"),
        ] {
            let mut item = job(id, title, employer, Some("See Opening ID"));
            item.source = "greenhouse".into();
            store.upsert_job(&item).unwrap();
            assert!(store.find_possible_duplicates(&item).unwrap().is_empty());
        }
        for neighbors in [
            store.duplicate_neighbors("a").unwrap().0,
            store.duplicate_neighbors_page("a", "").unwrap().0,
        ] {
            let [neighbor] = neighbors.as_slice() else {
                panic!("expected one employer neighbor")
            };
            assert_eq!(neighbor.id.as_str(), "b");
        }
        store.conn.execute("INSERT INTO possible_duplicates(job_a,job_b,score,reason,status) VALUES('a','b',0,'Title overlap 0%. Matching requisition identifiers.','pending')", []).unwrap();
        let pair = store.select_duplicate_pair("a", "b").unwrap().unwrap();
        assert!(!pair.reason.contains("Matching requisition identifiers"));
        assert!(pair.reason.contains("refers to a separate opening ID"));
        assert_eq!(pair.status, "pending");
        assert!(store.decide_duplicate("a", "b", false).unwrap());
        let reviewed = store.select_duplicate_pair("b", "a").unwrap().unwrap();
        assert_eq!(reviewed.status, "different");
        assert!(reviewed.reason.contains("refers to a separate opening ID"));
    }

    #[test]
    fn matching_requisition_with_related_employer_is_reviewed_not_merged() {
        let mut store = Store::in_memory().unwrap();
        let first = job(
            "first",
            "Research Scientist",
            "Example Research",
            Some("REQ-42"),
        );
        let second = job(
            "second",
            "Lab Specialist",
            "Example Holdings",
            Some("req-42"),
        );
        for item in [&first, &second] {
            store.upsert_job(item).unwrap();
            store.find_possible_duplicates(item).unwrap();
        }
        let pairs = store.possible_duplicates().unwrap();
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].status, "pending");
        assert!(pairs[0].reason.contains("Employer token overlap 50%"));
        assert!(pairs[0].reason.contains("Matching requisition"));
        assert_eq!(store.all_jobs().unwrap().len(), 2);
        assert!(store.has_duplicate_hold("first").unwrap());
        assert!(store.has_duplicate_hold("second").unwrap());
        let third = job(
            "third",
            "Lab Specialist",
            "Example Ventures",
            Some("OTHER-9"),
        );
        store.upsert_job(&third).unwrap();
        assert!(store.find_possible_duplicates(&third).unwrap().is_empty());
    }
    #[test]
    fn dotted_employer_acronyms_match_without_merging_and_include_older_missing_index() {
        assert_eq!(
            employer_words("I.B.M. Corporation"),
            employer_words("IBM Ltd")
        );
        assert_eq!(
            employer_words("A.B. Research"),
            employer_words("AB Research")
        );
        assert_ne!(
            employer_words("A B Research"),
            employer_words("AB Research")
        );
        let mut store = Store::in_memory().unwrap();
        let older = job("old", "Senior Software Engineer", "I.B.M. Inc", None);
        store.upsert_job(&older).unwrap();
        // Simulate an older release which could not index single-letter tokens.
        store.conn.execute("INSERT INTO job_duplicate_coverage(job_id,status,candidates) VALUES(?1,'missing_employer',0)",[older.id.as_str()]).unwrap();
        store
            .conn
            .execute(
                "INSERT INTO job_employer_indexed(job_id) VALUES(?1)",
                [older.id.as_str()],
            )
            .unwrap();
        let newer = job("new", "Sr Software Developer", "IBM Ltd", None);
        store.upsert_job(&newer).unwrap();
        let matches = store.find_possible_duplicates(&newer).unwrap();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].status, "pending");
        assert!(store.has_duplicate_hold("old").unwrap());
        assert!(store.has_duplicate_hold("new").unwrap());
        assert_eq!(store.all_jobs().unwrap().len(), 2);
    }
    #[test]
    fn international_legal_suffixes_do_not_hide_a_possible_duplicate() {
        let mut store = Store::in_memory().unwrap();
        let first = job("a", "Senior Software Engineer", "Example BV", None);
        let second = job("b", "Sr Software Developer", "Example PLC", None);
        for item in [&first, &second] {
            store.upsert_job(item).unwrap();
            store.find_possible_duplicates(item).unwrap();
        }
        assert_eq!(store.possible_duplicates().unwrap().len(), 1);
        assert!(store.has_duplicate_hold("a").unwrap());
        assert!(store.has_duplicate_hold("b").unwrap());
    }

    #[test]
    fn related_employer_neighbors_can_be_flagged_without_overriding_decisions() {
        let mut store = Store::in_memory().unwrap();
        let first = job("a", "Research scientist", "Acme Research", None);
        let second = job("b", "Laboratory lead", "Research Acme", None);
        for item in [&first, &second] {
            store.upsert_job(item).unwrap();
            store.find_possible_duplicates(item).unwrap();
        }
        assert!(store.possible_duplicates().unwrap().is_empty());
        let (neighbors, truncated) = store.duplicate_neighbors("a").unwrap();
        assert_eq!(neighbors.len(), 1);
        assert!(!truncated);
        assert_eq!(neighbors[0].id.as_str(), "b");
        assert_eq!(
            store
                .add_ai_duplicates("a", &[("b".into(), "AI suggestion".into())])
                .unwrap(),
            1
        );
        assert!(store.has_duplicate_hold("a").unwrap());
        assert!(store.decide_duplicate("a", "b", false).unwrap());
        assert!(store.duplicate_neighbors("a").unwrap().0.is_empty());
        assert_eq!(
            store
                .add_ai_duplicates("a", &[("b".into(), "Should not overwrite".into())])
                .unwrap(),
            0
        );
        assert!(!store.has_duplicate_hold("a").unwrap());
    }
    #[test]
    fn requisition_neighbors_include_other_employer_names_without_automatic_decisions() {
        let mut store = Store::in_memory().unwrap();
        let source = job(
            "source",
            "Software engineer",
            "Alpha Systems",
            Some("REQ-42"),
        );
        store.upsert_job(&source).unwrap();
        for index in 0..16 {
            let candidate = job(
                &format!("candidate-{index:02}"),
                "Infrastructure specialist",
                "Beta Staffing",
                Some(" req-42 "),
            );
            store.upsert_job(&candidate).unwrap();
        }
        let unrelated = job("other", "Different role", "Gamma", Some("REQ-99"));
        store.upsert_job(&unrelated).unwrap();
        let (first, truncated) = store.duplicate_neighbors("source").unwrap();
        assert_eq!(first.len(), 12);
        assert!(truncated);
        assert!(store.possible_duplicates().unwrap().is_empty());
        let (page, next) = store.duplicate_neighbors_page("source", "").unwrap();
        assert_eq!(page.len(), 12);
        let (next_page, end) = store
            .duplicate_neighbors_page("source", &next.unwrap())
            .unwrap();
        assert_eq!(next_page.len(), 4);
        assert!(end.is_none());
        assert!(page.iter().all(|a| next_page.iter().all(|b| a.id != b.id)));
        assert!(page
            .iter()
            .chain(&next_page)
            .all(|job| job.id.as_str() != "other"));
        store
            .add_ai_duplicates("source", &[("candidate-00".into(), "Review".into())])
            .unwrap();
        let (after_decision, _) = store.duplicate_neighbors("source").unwrap();
        assert!(after_decision
            .iter()
            .all(|job| job.id.as_str() != "candidate-00"));
        let short = job("short", "Engineer", "Delta", Some("42"));
        let short_other = job("short-other", "Engineer", "Omega", Some("42"));
        store.upsert_job(&short).unwrap();
        store.upsert_job(&short_other).unwrap();
        assert!(store.duplicate_neighbors("short").unwrap().0.is_empty());
        assert!(store
            .duplicate_neighbors_page("short", "")
            .unwrap()
            .0
            .is_empty());
    }
    #[test]
    fn all_jobs_scan_advances_through_an_entirely_reviewed_page() {
        let mut store = Store::in_memory().unwrap();
        store
            .upsert_job(&job("source", "Engineer", "Alpha", None))
            .unwrap();
        for index in 0..13 {
            let id = format!("candidate-{index:02}");
            store
                .upsert_job(&job(&id, "Engineer", &format!("Other {index}"), None))
                .unwrap();
            if index < 12 {
                store
                    .add_ai_duplicates("source", &[(id, "Review".into())])
                    .unwrap();
            }
        }
        let (first, next) = store.duplicate_all_jobs_page("source", "").unwrap();
        assert!(first.is_empty());
        let (second, end) = store
            .duplicate_all_jobs_page("source", &next.unwrap())
            .unwrap();
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].id.as_str(), "candidate-12");
        assert!(end.is_none());
    }
    #[test]
    fn bounded_neighbors_prioritize_similar_titles_and_keep_employer_only_slots() {
        let mut store = Store::in_memory().unwrap();
        let source = job("source", "Senior Platform Engineer", "Acme Research", None);
        store.upsert_job(&source).unwrap();
        store
            .conn
            .execute(
                "INSERT INTO job_employer_tokens(job_id,token) VALUES(?1,'acme')",
                [source.id.as_str()],
            )
            .unwrap();
        for index in 0..20 {
            let id = format!("candidate-{index:02}");
            let title = if index == 19 {
                "Sr Platform Developer"
            } else {
                "Unrelated vacancy"
            };
            let candidate = job(&id, title, "Acme Research", None);
            store.upsert_job(&candidate).unwrap();
            store
                .conn
                .execute(
                    "INSERT INTO job_employer_tokens(job_id,token) VALUES(?1,'acme')",
                    [candidate.id.as_str()],
                )
                .unwrap();
        }
        let (neighbors, truncated) = store.duplicate_neighbors("source").unwrap();
        assert!(truncated);
        assert_eq!(neighbors.len(), 12);
        assert!(neighbors
            .iter()
            .any(|job| job.id.as_str() == "candidate-19"));
        for index in 0..4 {
            assert!(neighbors
                .iter()
                .any(|job| job.id.as_str() == format!("candidate-{index:02}")));
        }
        assert!(store.possible_duplicates().unwrap().is_empty());
    }
    #[test]
    fn crowded_neighbors_prioritize_title_with_matching_location_suffix() {
        let mut store = Store::in_memory().unwrap();
        let source = job("source", "Senior Platform Engineer", "Acme Research", None);
        store.upsert_job(&source).unwrap();
        store
            .conn
            .execute(
                "INSERT INTO job_employer_tokens(job_id,token) VALUES(?1,'acme')",
                [source.id.as_str()],
            )
            .unwrap();
        for index in 0..20 {
            let id = format!("candidate-{index:02}");
            let mut candidate = job(&id, "Platform Engineer", "Acme Research", None);
            if index == 19 {
                candidate.title =
                    "Senior Platform Engineer - Berlin, Germany, Central Europe".into();
                candidate.location = "Berlin, Germany, Central Europe".into();
                assert!(title_score(&source.title, &candidate.title) < 80);
                assert_eq!(job_title_score(&source, &candidate), 100);
            }
            store.upsert_job(&candidate).unwrap();
            store
                .conn
                .execute(
                    "INSERT INTO job_employer_tokens(job_id,token) VALUES(?1,'acme')",
                    [candidate.id.as_str()],
                )
                .unwrap();
        }
        let (neighbors, truncated) = store.duplicate_neighbors("source").unwrap();
        assert!(truncated);
        assert_eq!(neighbors.len(), 12);
        assert!(neighbors
            .iter()
            .any(|item| item.id.as_str() == "candidate-19"));
        assert!(store.possible_duplicates().unwrap().is_empty());
    }

    #[test]
    fn crowded_employer_keeps_matching_requisition_despite_changed_title() {
        let mut store = Store::in_memory().unwrap();
        let source = job(
            "source",
            "Senior Platform Engineer",
            "Acme Research",
            Some("REQ-42"),
        );
        store.upsert_job(&source).unwrap();
        store
            .conn
            .execute(
                "INSERT INTO job_employer_tokens(job_id,token) VALUES(?1,'acme')",
                [source.id.as_str()],
            )
            .unwrap();
        for index in 0..20 {
            let id = format!("candidate-{index:02}");
            let candidate = job(
                &id,
                if index == 19 {
                    "Infrastructure Specialist"
                } else {
                    "Senior Platform Engineer"
                },
                "Acme Research",
                if index == 19 {
                    Some(" req-42 ")
                } else {
                    Some("OTHER")
                },
            );
            store.upsert_job(&candidate).unwrap();
            store
                .conn
                .execute(
                    "INSERT INTO job_employer_tokens(job_id,token) VALUES(?1,'acme')",
                    [candidate.id.as_str()],
                )
                .unwrap();
        }
        let (neighbors, truncated) = store.duplicate_neighbors("source").unwrap();
        assert!(truncated);
        assert_eq!(neighbors.len(), 12);
        assert!(neighbors
            .iter()
            .any(|job| job.id.as_str() == "candidate-19"));
        assert!(store.possible_duplicates().unwrap().is_empty());
    }
    #[test]
    fn neighbor_pages_cover_bounded_candidates_without_repeating_ids() {
        let mut store = Store::in_memory().unwrap();
        let source = job("source", "Engineer", "Acme", None);
        store.upsert_job(&source).unwrap();
        store
            .conn
            .execute(
                "INSERT INTO job_employer_tokens(job_id,token) VALUES(?1,'acme')",
                [source.id.as_str()],
            )
            .unwrap();
        store
            .conn
            .execute(
                "INSERT INTO job_employer_tokens(job_id,token) VALUES(?1,'research')",
                [source.id.as_str()],
            )
            .unwrap();
        for index in 0..29 {
            let candidate = job(&format!("candidate-{index:02}"), "Role", "Acme", None);
            store.upsert_job(&candidate).unwrap();
            store
                .conn
                .execute(
                    "INSERT INTO job_employer_tokens(job_id,token) VALUES(?1,'acme')",
                    [candidate.id.as_str()],
                )
                .unwrap();
            if index % 2 == 0 {
                store
                    .conn
                    .execute(
                        "INSERT INTO job_employer_tokens(job_id,token) VALUES(?1,'research')",
                        [candidate.id.as_str()],
                    )
                    .unwrap();
            }
        }
        let mut after = String::new();
        let mut seen = BTreeSet::new();
        loop {
            let (page, next) = store.duplicate_neighbors_page("source", &after).unwrap();
            assert!(page.len() <= 12);
            for job in &page {
                assert!(seen.insert(job.id.as_str().to_owned()));
            }
            match next {
                Some(cursor) => {
                    assert!(cursor > after);
                    after = cursor;
                }
                None => break,
            }
        }
        assert_eq!(seen.len(), 29);
        let decided: Vec<_> = (0..12)
            .map(|index| (format!("candidate-{index:02}"), "Reviewed".into()))
            .collect();
        assert_eq!(store.add_ai_duplicates("source", &decided).unwrap(), 12);
        let (empty, cursor) = store.duplicate_neighbors_page("source", "").unwrap();
        assert!(empty.is_empty());
        let cursor = cursor.expect("a page of already reviewed jobs must still advance");
        assert_eq!(cursor, "candidate-11");
        let (next, _) = store.duplicate_neighbors_page("source", &cursor).unwrap();
        assert_eq!(next.len(), 12);
    }
    #[test]
    fn fuzzy_title_overlap_is_bounded() {
        assert_eq!(
            title_score("Senior Rust Engineer", "Rust Engineer Senior"),
            100
        );
        assert!(title_score("Senior Rust Engineer", "Rust Engineer") >= 70);
        assert!(title_score("Senior Rust Engineer", "Marketing Director") < 70);
    }

    #[test]
    fn technology_punctuation_distinguishes_titles_without_overriding_requisition() {
        assert_eq!(title_score("C++ Developer", "C# Engineer"), 50);
        assert_eq!(title_score("C++ Developer", "C++ Engineer"), 100);
        assert_eq!(title_score("Engineer #42", "Developer 42"), 100);
        let mut store = Store::in_memory().unwrap();
        let cpp = job("cpp", "C++ Developer", "Acme", None);
        let csharp = job("csharp", "C# Developer", "Acme", None);
        for item in [&cpp, &csharp] {
            store.upsert_job(item).unwrap();
            store.find_possible_duplicates(item).unwrap();
        }
        assert!(store.possible_duplicates().unwrap().is_empty());
        let same_requisition = job("same", "C# Developer", "Acme", Some("REQ-42"));
        let mut identified_cpp = cpp.clone();
        identified_cpp.requisition_id = Some("REQ-42".into());
        store.upsert_job(&identified_cpp).unwrap();
        store.upsert_job(&same_requisition).unwrap();
        store.find_possible_duplicates(&same_requisition).unwrap();
        assert!(store
            .possible_duplicates()
            .unwrap()
            .iter()
            .any(|pair| pair.job_a == "cpp" && pair.job_b == "same"));
    }
}
