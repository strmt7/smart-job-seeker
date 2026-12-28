//! ATS discovery connectors (T014, gate G2) + safe URL policy (T015 support).
//!
//! Each adapter parses the provider's *documented public* JSON/HTML postings
//! format into domain `RawPosting`s with provenance. Network I/O itself goes
//! through a broker that enforces the permission registry (T015); these
//! adapters are pure parsers plus the URL/plan each source needs.

use waypoint_domain::posting_identity::{
    ashby_board_posting, is_board_name, is_requisition_reference_label, public_listing_url,
    GreenhousePostingIds,
};
use waypoint_policy::{Operation, PermissionRegistry};
use waypoint_search::identity_key;

mod description;
pub mod greenhouse_pay;
pub mod jobicy_location;
pub mod jobicy_status;
mod published_salary;
mod tiered_compensation;
pub use description::description_text;

/// A parsed posting, before dedup/constraint evaluation.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RawPosting {
    pub identity: String,
    pub source: String,
    pub source_url: String,
    /// Unverified application destination supplied by the source, if safe to display.
    #[serde(default)]
    pub application_url: Option<String>,
    /// Provider listing identifier used for stable identity when distinct from
    /// the employer's requisition number.
    #[serde(default)]
    pub identity_requisition_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub greenhouse_posting_ids: Option<GreenhousePostingIds>,
    pub requisition_id: Option<String>,
    pub employer_namespace: String,
    pub title: String,
    pub employer: String,
    /// Whether the publisher supplied this display name instead of a board slug.
    #[serde(default)]
    pub employer_from_source: bool,
    pub location: String,
    pub remote: bool,
    #[serde(default)]
    pub remote_evidence: Option<bool>,
    pub posted_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_salary: Option<waypoint_domain::PublishedSalaryRange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_compensation: Option<waypoint_domain::compensation::TieredCompensation>,
    /// Text supplied by the board, if the listing includes it.
    pub description: Option<String>,
    pub content_hash_source: String, // canonical string used for hashing upstream
}

impl RawPosting {
    /// Corroborate the board's post ID with an official hosted listing address.
    pub fn confirmed_greenhouse_posting(&self) -> Option<u64> {
        let reported = self.identity_requisition_id.as_deref()?.parse().ok()?;
        let listing = greenhouse_pay::Listing::from_saved(&self.source, &self.source_url)?;
        listing
            .matches_posting(&self.employer_namespace, reported)
            .then_some(reported)
    }

    /// Greenhouse attribution variants retain the existing listing address.
    /// All other parameters, including custom career-page posting IDs, identify the address.
    pub fn is_greenhouse_tracking_variant(&self, saved_url: &str) -> bool {
        self.source == "greenhouse" && greenhouse_pay::same_listing(saved_url, &self.source_url)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ConnectorError {
    /// The source is not permitted for this operation under the registry.
    NotPermitted(String),
    Parse(String),
}

impl std::fmt::Display for ConnectorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConnectorError::NotPermitted(m) => write!(f, "connector not permitted: {m}"),
            ConnectorError::Parse(m) => write!(f, "parse error: {m}"),
        }
    }
}

impl std::error::Error for ConnectorError {}

/// Greenhouse public job-board listing shape (boards.greenhouse.io/<board> and
/// <board>.greenhouse.io/api) — a subset we actually consume.
#[derive(serde::Deserialize)]
struct GreenhouseJob {
    #[serde(default)]
    id: Option<serde_json::Value>,
    #[serde(default)]
    internal_job_id: Option<serde_json::Value>,
    #[serde(default)]
    requisition_id: Option<serde_json::Value>,
    #[serde(default)]
    company_name: Option<serde_json::Value>,
    title: String,
    #[serde(default)]
    location: GreenhouseLocation,
    #[serde(default)]
    absolute_url: String,
    #[serde(default)]
    first_published: Option<String>,
    #[serde(default)]
    content: Option<String>,
}

#[derive(serde::Deserialize)]
struct GreenhouseBoard {
    jobs: Vec<GreenhouseJob>,
    meta: Option<GreenhouseMeta>,
}

#[derive(serde::Deserialize)]
struct GreenhouseMeta {
    total: Option<usize>,
}

#[derive(serde::Deserialize, Default)]
struct GreenhouseLocation {
    #[serde(default)]
    name: String,
}

/// Lever public postings shape (api.lever.co/v0/postings/<company>).
#[derive(serde::Deserialize)]
struct LeverPosting {
    id: String,
    text: String,
    #[serde(default)]
    categories: LeverCategories,
    #[serde(default, rename = "hostedUrl")]
    hosted_url: String,
    #[serde(default, rename = "applyUrl")]
    apply_url: Option<String>,
    #[serde(default, rename = "workplaceType")]
    workplace_type: Option<String>,
    #[serde(default, rename = "salaryRange")]
    salary_range: Option<Box<serde_json::value::RawValue>>,
    #[serde(default, rename = "salaryDescriptionPlain")]
    salary_description_plain: serde_json::Value,
    #[serde(default, rename = "salaryDescription")]
    salary_description: serde_json::Value,
    #[serde(default, rename = "createdAt")]
    created_at: Option<i64>,
    #[serde(default, rename = "descriptionPlain")]
    description_plain: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    lists: Option<Vec<LeverList>>,
    #[serde(default, rename = "additionalPlain")]
    additional_plain: Option<String>,
    #[serde(default)]
    additional: Option<String>,
}

#[derive(serde::Deserialize)]
struct LeverList {
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    content: Option<String>,
}

#[derive(serde::Deserialize, Default)]
struct LeverCategories {
    #[serde(default)]
    location: String,
    #[serde(default, rename = "allLocations")]
    all_locations: Option<Vec<String>>,
    #[serde(default, rename = "workplaceType")]
    workplace_type: String,
}

/// Ashby public postings. Some providers include an explicit posting ID.
#[derive(serde::Deserialize)]
struct AshbyPosting {
    compensation: Option<Box<serde_json::value::RawValue>>,
    #[serde(default)]
    id: Option<String>,
    title: String,
    #[serde(default, rename = "isListed")]
    is_listed: Option<bool>,
    #[serde(default)]
    location: Option<String>,
    #[serde(default, rename = "secondaryLocations")]
    secondary_locations: Option<Vec<AshbyLocation>>,
    #[serde(default, rename = "jobUrl")]
    job_url: Option<String>,
    #[serde(default, rename = "applyUrl")]
    apply_url: Option<String>,
    #[serde(default, rename = "publishedAt")]
    published_at: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    employment_type_sniffed: Option<String>,
    #[serde(default, rename = "isRemote")]
    is_remote: Option<bool>,
    #[serde(default, rename = "workplaceType")]
    workplace_type: Option<String>,
    #[serde(default, rename = "descriptionPlain")]
    description_plain: Option<String>,
}

#[derive(serde::Deserialize)]
struct AshbyLocation {
    #[serde(default)]
    location: Option<String>,
}

fn greenhouse_remote_title_evidence(
    title: &str,
    location: &str,
    description: Option<&str>,
) -> Option<bool> {
    let title = title.trim().to_ascii_lowercase();
    let location = location.to_ascii_lowercase();
    let description = description.unwrap_or("").to_ascii_lowercase();
    if !title.ends_with("(remote)") {
        return None;
    }
    let conflicting = [
        "hybrid",
        "on-site",
        "onsite",
        "on site",
        "in-office",
        "in office",
        "not remote",
        "non-remote",
    ];
    if conflicting
        .iter()
        .any(|term| title.contains(term) || location.contains(term) || description.contains(term))
        || [&title, &location, &description]
            .iter()
            .any(|text| has_remote_negation(text))
    {
        return None;
    }
    Some(true)
}

// A title marker is not evidence of remote work when nearby text negates it.
// Restrict the window so unrelated negatives elsewhere do not hide the signal.
fn has_remote_negation(text: &str) -> bool {
    text.split(['.', '!', '?', ';', '\n']).any(|sentence| {
        let words: Vec<_> = sentence
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|word| !word.is_empty())
            .collect();
        words.iter().enumerate().any(|(index, word)| {
            *word == "remote"
                && words[index.saturating_sub(4)..(index + 5).min(words.len())]
                    .iter()
                    .any(|word| matches!(*word, "not" | "no" | "never" | "unavailable"))
        })
    })
}

/// Parse a Greenhouse board JSON payload into raw postings.
pub fn parse_greenhouse(board: &str, payload: &str) -> Result<Vec<RawPosting>, ConnectorError> {
    // Both the documented envelope and older bare lists use the same fields.
    let response: GreenhouseBoard = if payload.trim_start().starts_with('[') {
        serde_json::from_str(payload).map(|jobs| GreenhouseBoard { jobs, meta: None })
    } else {
        serde_json::from_str(payload)
    }
    .map_err(|error| ConnectorError::Parse(format!("greenhouse list: {error}")))?;
    let count = response.jobs.len();
    if let Some(total) = response
        .meta
        .and_then(|meta| meta.total)
        .filter(|&total| total != count)
    {
        return Err(ConnectorError::Parse(format!(
            "greenhouse reported {total} postings and returned {count}"
        )));
    }
    let postings: Vec<_> = response
        .jobs
        .into_iter()
        .map(|j| {
            let description = j.content.as_deref().map(description::greenhouse_text);
            // The normalizer truncates exceptionally long HTML/text. Do not
            // claim non-conflicting evidence when the rest was not checked.
            let complete = j
                .content
                .as_ref()
                .is_none_or(|text| text.chars().count() <= description::SOURCE_CHAR_LIMIT)
                && description
                    .as_ref()
                    .is_none_or(|text| text.chars().count() < description::TEXT_CHAR_LIMIT);
            let remote_evidence = if complete {
                greenhouse_remote_title_evidence(&j.title, &j.location.name, description.as_deref())
            } else {
                None
            };
            let req = match &j.id {
                Some(serde_json::Value::Number(n)) => Some(n.to_string()),
                Some(serde_json::Value::String(s)) => Some(s.clone()),
                _ => None,
            };
            let greenhouse_posting_ids = req
                .as_deref()
                .and_then(|value| value.parse().ok())
                .zip(
                    j.internal_job_id
                        .as_ref()
                        .and_then(|value| value.as_u64().and_then(std::num::NonZeroU64::new)),
                )
                .map(|(post, job)| GreenhousePostingIds { post, job });
            let requisition = match &j.requisition_id {
                Some(serde_json::Value::Number(n)) => Some(n.to_string()),
                Some(serde_json::Value::String(s))
                    if !s.trim().is_empty() && !is_requisition_reference_label("greenhouse", s) =>
                {
                    Some(s.trim().to_owned())
                }
                _ => None,
            };
            let employer = j
                .company_name
                .as_ref()
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|name| {
                    !name.is_empty() && name.len() <= 200 && !name.chars().any(char::is_control)
                });
            RawPosting {
                identity: identity_key("greenhouse", req.as_deref(), &j.absolute_url),
                source: "greenhouse".into(),
                source_url: j.absolute_url.clone(),
                application_url: None,
                identity_requisition_id: req.clone(),
                greenhouse_posting_ids,
                requisition_id: requisition,
                employer_namespace: board.to_string(),
                title: j.title,
                employer: employer.unwrap_or(board).to_owned(),
                employer_from_source: employer.is_some(),
                location: j.location.name,
                remote: remote_evidence == Some(true),
                remote_evidence,
                // An update is not evidence of the original publication date.
                posted_at: j.first_published,
                description,
                published_salary: None,
                published_compensation: None,
                content_hash_source: format!("gh://{board}/{}", req.unwrap_or_default()),
            }
        })
        .collect();
    let mut identities = std::collections::HashSet::new();
    let repeated = postings
        .iter()
        .filter(|posting| {
            !posting.source_url.is_empty()
                || posting
                    .identity_requisition_id
                    .as_deref()
                    .is_some_and(|id| !id.trim().is_empty())
        })
        .any(|posting| !identities.insert(posting.identity.as_str()));
    if repeated {
        return Err(ConnectorError::Parse(
            "Greenhouse returned repeated listing identities".into(),
        ));
    }
    Ok(postings)
}

/// Preserve literal characters in a provider's explicitly plain-text field.
fn plain_description_text(input: &str) -> String {
    let bounded: String = input.chars().take(200_000).collect();
    bounded
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
        .chars()
        .take(100_000)
        .collect()
}

/// Preserve list-item boundaries for downstream requirement extraction.
fn lever_list_text(input: &str) -> String {
    let bounded: String = input.chars().take(200_000).collect();
    let lower = bounded.to_ascii_lowercase();
    let mut result = Vec::new();
    let mut start = 0;
    for _ in 0..2000 {
        let Some(relative) = lower[start..].find("</li>") else {
            break;
        };
        let end = start + relative + 5;
        let item = description_text(&bounded[start..end]);
        if !item.is_empty() {
            result.push(item);
        }
        start = end;
    }
    let remainder = description_text(&bounded[start..]);
    if !remainder.is_empty() {
        result.push(remainder);
    }
    result.join("\n").chars().take(100_000).collect()
}

/// Combine the board's introduction, titled requirement lists and additional
/// text. Prefer plaintext representations where provided; cap stored text.
fn lever_description(job: &LeverPosting) -> Option<String> {
    const LIMIT: usize = 100_000;
    let mut text = String::new();
    let mut used = 0;
    let mut append = |part: Option<&str>, list: bool, plain: bool| {
        if used >= LIMIT {
            return;
        }
        let Some(part) = part.filter(|part| !part.trim().is_empty()) else {
            return;
        };
        let clean = if list {
            lever_list_text(part)
        } else if plain {
            plain_description_text(part)
        } else {
            description_text(part)
        };
        if clean.is_empty() {
            return;
        }
        if !text.is_empty() && used < LIMIT {
            text.push('\n');
            used += 1;
        }
        let excerpt: String = clean.chars().take(LIMIT - used).collect();
        used += excerpt.chars().count();
        text.push_str(&excerpt);
    };
    let introduction = job
        .description_plain
        .as_deref()
        .filter(|s| !s.trim().is_empty());
    append(
        introduction.or(job.description.as_deref()),
        false,
        introduction.is_some(),
    );
    for list in job.lists.as_deref().unwrap_or(&[]).iter().take(100) {
        append(list.text.as_deref(), false, true);
        append(list.content.as_deref(), true, false);
    }
    let additional = job
        .additional_plain
        .as_deref()
        .filter(|s| !s.trim().is_empty());
    append(
        additional.or(job.additional.as_deref()),
        false,
        additional.is_some(),
    );
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn lever_locations(categories: &LeverCategories) -> String {
    normalized_locations(
        std::iter::once(categories.location.as_str()).chain(
            categories
                .all_locations
                .iter()
                .flatten()
                .map(String::as_str),
        ),
    )
}

fn normalized_locations<'a>(values: impl Iterator<Item = &'a str>) -> String {
    let mut locations = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for value in values {
        // Preserve each source location as one line; whitespace in a source
        // value cannot manufacture an additional alternative.
        let normalized = value.split_whitespace().collect::<Vec<_>>().join(" ");
        if !normalized.is_empty() && seen.insert(normalized.to_lowercase()) {
            locations.push(normalized);
        }
    }
    locations.join("\n")
}

fn safe_application_url(listing: &str, application: &str) -> Option<String> {
    if !is_public_host_url(listing) || !is_public_host_url(application) {
        return None;
    }
    waypoint_domain::posting_identity::bound_application_url(listing, application).map(String::from)
}

fn fully_remote(workplace_type: &str) -> Option<bool> {
    match workplace_type.to_ascii_lowercase().as_str() {
        "remote" => Some(true),
        "hybrid" | "onsite" | "on-site" => Some(false),
        _ => None,
    }
}

/// Parse a Lever postings payload.
pub fn parse_lever(company: &str, payload: &str) -> Result<Vec<RawPosting>, ConnectorError> {
    let jobs: Vec<LeverPosting> = serde_json::from_str(payload)
        .map_err(|e| ConnectorError::Parse(format!("lever list: {e}")))?;
    Ok(jobs
        .into_iter()
        .map(|j| {
            let top = j
                .workplace_type
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty());
            let nested = Some(j.categories.workplace_type.trim()).filter(|value| !value.is_empty());
            let workplace = match (top, nested) {
                (Some(a), Some(b)) if !a.eq_ignore_ascii_case(b) => None,
                (Some(value), _) | (None, Some(value)) => Some(value),
                _ => None,
            };
            let evidence = workplace.and_then(fully_remote);
            let description = lever_description(&j);
            let location = lever_locations(&j.categories);
            let published_salary = published_salary::lever(&j);
            RawPosting {
                identity: identity_key("lever", Some(&j.id), &j.hosted_url),
                source: "lever".into(),
                application_url: j
                    .apply_url
                    .as_deref()
                    .and_then(|application| safe_application_url(&j.hosted_url, application)),
                source_url: j.hosted_url,
                identity_requisition_id: None,
                greenhouse_posting_ids: None,
                requisition_id: Some(j.id.clone()),
                employer_namespace: company.to_string(),
                title: j.text,
                employer: company.to_string(),
                employer_from_source: false,
                location,
                remote: evidence == Some(true),
                remote_evidence: evidence,
                posted_at: j.created_at.map(|ms| format!("unix:{ms}")),
                description,
                published_salary,
                published_compensation: None,
                content_hash_source: format!("lv://{company}/{}", j.id),
            }
        })
        .collect())
}

/// Parses a Lever `payload` for the requested regional `feed` and `company`.
/// Requires each returned listing to match its feed and posting identity.
/// # Errors
/// Rejects unknown feeds, malformed payloads or mismatched listing identity.
pub fn parse_lever_board(
    feed: &str,
    company: &str,
    payload: &str,
) -> Result<Vec<RawPosting>, ConnectorError> {
    let host = match feed {
        "lever" => "jobs.lever.co",
        "lever-eu" => "jobs.eu.lever.co",
        _ => return Err(ConnectorError::Parse("unknown Lever feed".into())),
    };
    let mut jobs = parse_lever(company, payload)?;
    let namespace = format!("lever-eu:{company}");
    for job in &mut jobs {
        let listing = public_listing_url(&job.source_url).filter(|url| {
            let mut segments = url.path_segments().into_iter().flatten();
            url.host_str() == Some(host)
                && segments.next() == Some(company)
                && segments
                    .next()
                    .is_some_and(|id| !id.is_empty() && Some(id) == job.requisition_id.as_deref())
                && segments.next().is_none()
        });
        if listing.is_none() {
            return Err(ConnectorError::Parse(
                "Lever returned a listing outside the requested feed or posting ID".into(),
            ));
        }
        if feed == "lever-eu" {
            job.identity = identity_key(&namespace, job.requisition_id.as_deref(), &job.source_url);
            job.employer_namespace.clone_from(&namespace);
        }
    }
    Ok(jobs)
}

fn ashby_listing_id(board: &str, listing: &str) -> Option<String> {
    let url = public_listing_url(listing)?;
    let (namespace, key) = ashby_board_posting(&url)?;
    namespace
        .eq_ignore_ascii_case(board)
        .then(|| key.to_owned())
}

fn ashby_remote_evidence(job: &AshbyPosting) -> Option<bool> {
    let workplace = job
        .workplace_type
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    match workplace {
        Some(kind) if kind.eq_ignore_ascii_case("remote") && job.is_remote == Some(false) => None,
        Some(kind)
            if (kind.eq_ignore_ascii_case("onsite") || kind.eq_ignore_ascii_case("on-site"))
                && job.is_remote == Some(true) =>
        {
            None
        }
        Some(kind) => fully_remote(kind),
        // The summary bit is also true for hybrid work.
        None => job.is_remote.filter(|remote| !remote),
    }
}

/// Parse an Ashby postings payload.
pub fn parse_ashby(org: &str, payload: &str) -> Result<Vec<RawPosting>, ConnectorError> {
    #[derive(serde::Deserialize)]
    struct Board<'a> {
        #[serde(borrow)]
        jobs: Option<&'a serde_json::value::RawValue>,
        #[serde(borrow)]
        results: Option<&'a serde_json::value::RawValue>,
    }
    // Read the original array so decimal compensation values never pass through a float.
    let items = if payload.trim_start().starts_with('[') {
        payload
    } else {
        let board: Board = serde_json::from_str(payload)
            .map_err(|e| ConnectorError::Parse(format!("ashby list: {e}")))?;
        board
            .jobs
            .or(board.results)
            .ok_or_else(|| ConnectorError::Parse("ashby posting list is missing".into()))?
            .get()
    };
    let jobs: Vec<AshbyPosting> = serde_json::from_str(items)
        .map_err(|e| ConnectorError::Parse(format!("ashby items: {e}")))?;
    jobs.into_iter()
        .filter(|j| j.is_listed != Some(false))
        .map(|j| {
            let remote_evidence = ashby_remote_evidence(&j);
            let source_url = j.job_url.unwrap_or_default();
            let requisition_id =
                j.id.filter(|key| !key.trim().is_empty())
                    .or_else(|| ashby_listing_id(org, &source_url));
            if requisition_id.is_none()
                && (!is_public_host_url(&source_url)
                    || !url::Url::parse(&source_url).is_ok_and(|url| {
                        url.scheme() == "https"
                            && url.username().is_empty()
                            && url.password().is_none()
                    }))
            {
                return Err(ConnectorError::Parse(
                    "ashby posting has neither an ID nor a public listing URL".into(),
                ));
            }
            let content_hash_source = format!(
                "ab://{org}/{}",
                requisition_id.as_deref().unwrap_or(&source_url)
            );
            Ok(RawPosting {
                identity: identity_key("ashby", requisition_id.as_deref(), &source_url),
                source: "ashby".into(),
                application_url: j
                    .apply_url
                    .as_deref()
                    .and_then(|application| safe_application_url(&source_url, application)),
                source_url,
                identity_requisition_id: None,
                greenhouse_posting_ids: None,
                requisition_id,
                employer_namespace: org.to_string(),
                title: j.title,
                employer: org.to_string(),
                employer_from_source: false,
                location: normalized_locations(
                    j.location.as_deref().into_iter().chain(
                        j.secondary_locations
                            .iter()
                            .flatten()
                            .filter_map(|location| location.location.as_deref()),
                    ),
                ),
                remote: remote_evidence == Some(true),
                remote_evidence,
                posted_at: j.published_at,
                description: j.description_plain.as_deref().map(plain_description_text),
                published_salary: None,
                published_compensation: j
                    .compensation
                    .as_deref()
                    .and_then(tiered_compensation::parse),
                content_hash_source,
            })
        })
        .collect()
}

/// Parse Jobicy's public feed. URLs are Jobicy listings, not direct employer forms.
pub fn parse_jobicy(payload: &str) -> Result<Vec<RawPosting>, ConnectorError> {
    #[derive(serde::Deserialize)]
    struct Feed<'a> {
        #[serde(default)]
        success: serde_json::Value,
        #[serde(default, borrow)]
        jobs: Option<&'a serde_json::value::RawValue>,
    }
    let feed: Feed = serde_json::from_str(payload)
        .map_err(|e| ConnectorError::Parse(format!("jobicy list: {e}")))?;
    if feed.success.as_bool() != Some(true) {
        return Err(ConnectorError::Parse(
            "jobicy returned an unsuccessful response".into(),
        ));
    }
    let jobs = feed
        .jobs
        .filter(|raw| raw.get().starts_with('['))
        .ok_or_else(|| ConnectorError::Parse("jobicy: no job array found".into()))?;
    let jobs: Vec<published_salary::JobicyPosting> = serde_json::from_str(jobs.get())
        .map_err(|e| ConnectorError::Parse(format!("jobicy items: {e}")))?;
    let mut out = Vec::with_capacity(jobs.len());
    for item in jobs {
        let published_salary = item.salary();
        let job = item.fields;
        let id = job
            .get("id")
            .and_then(|v| v.as_u64())
            .filter(|id| *id > 0)
            .ok_or_else(|| ConnectorError::Parse("jobicy: invalid id".into()))?
            .to_string();
        let title = job
            .get("jobTitle")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| ConnectorError::Parse("jobicy: missing title".into()))?;
        let employer = job
            .get("companyName")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| ConnectorError::Parse("jobicy: missing company".into()))?;
        let url = job
            .get("url")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ConnectorError::Parse("jobicy: missing URL".into()))?;
        let parsed = url::Url::parse(url)
            .map_err(|_| ConnectorError::Parse("jobicy: invalid URL".into()))?;
        if parsed.scheme() != "https"
            || parsed.host_str() != Some("jobicy.com")
            || !parsed.username().is_empty()
            || parsed.password().is_some()
        {
            return Err(ConnectorError::Parse(
                "jobicy: URL is not a canonical Jobicy listing".into(),
            ));
        }
        let description = job
            .get("jobDescription")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .or_else(|| job.get("jobExcerpt").and_then(|v| v.as_str()))
            .map(description_text);
        out.push(RawPosting {
            identity: identity_key("jobicy", Some(&id), url),
            source: "jobicy".into(),
            source_url: url.into(),
            application_url: None,
            identity_requisition_id: None,
            greenhouse_posting_ids: None,
            requisition_id: Some(id.clone()),
            employer_namespace: employer.into(),
            title: title.into(),
            employer: employer.into(),
            employer_from_source: true,
            location: job
                .get("jobGeo")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .into(),
            remote: true,
            remote_evidence: Some(true),
            posted_at: job
                .get("pubDate")
                .and_then(|v| v.as_str())
                .map(str::to_owned),
            description,
            published_salary,
            published_compensation: None,
            content_hash_source: format!("jobicy://{id}"),
        });
    }
    Ok(out)
}

/// The discovery plan for a permitted source. Fetching is done by the network
/// broker; this only records what to request, after permission checks.
pub struct DiscoveryRequest {
    pub source: &'static str,
    pub url: String,
}

/// A feed selector can identify a regional endpoint of the same provider.
pub fn discovery_provider(source: &str) -> &str {
    match source {
        "lever-eu" => "lever",
        _ => source,
    }
}

/// Returns whether `source` is a supported employer-board provider and
/// `board` has a valid name shape. Does not establish that the board exists.
pub fn is_employer_board(source: &str, board: &str) -> bool {
    matches!(source, "greenhouse" | "lever" | "lever-eu" | "ashby") && is_board_name(board)
}

/// Resolve the feed for a saved, provider-hosted listing.
pub fn board_for_listing(source: &str, listing: &str) -> Option<(&'static str, String)> {
    let url = public_listing_url(listing)?;
    board_for_url(source, &url)
}

/// Extracts the board and positive public post ID from a hosted Greenhouse
/// URL. Rejects conflicting gh_jid values. Does not verify availability.
pub fn greenhouse_posting(address: &str) -> Option<(String, u64)> {
    let url = public_listing_url(address)?;
    let (_, board) = board_for_url("greenhouse", &url)?;
    let (_, resource) = url.path().strip_prefix('/')?.split_once('/')?;
    let id = resource.strip_prefix("jobs/")?.trim_end_matches('/');
    if id.is_empty()
        || !id.bytes().all(|byte| byte.is_ascii_digit())
        || url
            .query_pairs()
            .any(|(key, value)| key == "gh_jid" && value != id)
    {
        return None;
    }
    let posting = id.parse::<u64>().ok().filter(|id| *id > 0)?;
    Some((board, posting))
}

fn board_for_url(source: &str, url: &url::Url) -> Option<(&'static str, String)> {
    let mut parts = url.path_segments()?;
    let board = parts.next()?;
    let entry = parts.next().filter(|entry| !entry.is_empty())?;
    let feed = match (source, url.host_str()?) {
        (
            "greenhouse",
            "boards.greenhouse.io" | "job-boards.greenhouse.io" | "job-boards.eu.greenhouse.io",
        ) if entry == "jobs" && parts.next().is_some_and(|id| !id.is_empty()) => "greenhouse",
        ("lever", "jobs.lever.co") => "lever",
        ("lever", "jobs.eu.lever.co") => "lever-eu",
        ("ashby", "jobs.ashbyhq.com") => "ashby",
        _ => return None,
    };
    is_employer_board(feed, board).then(|| (feed, board.to_owned()))
}

/// Build a discovery request for `board`, or an error if the registry forbids
/// discovery for that source. T015's broker re-checks at fetch time.
pub fn discovery_plan(
    registry: &PermissionRegistry,
    source: &str,
    board: &str,
) -> Result<DiscoveryRequest, ConnectorError> {
    if let Err(e) = registry.check_public_route(discovery_provider(source), Operation::Discover) {
        return Err(ConnectorError::NotPermitted(e.to_string()));
    }
    if source != "jobicy" && !is_employer_board(source, board) {
        return Err(ConnectorError::NotPermitted(
            "invalid employer board".into(),
        ));
    }
    let url = match source {
        "greenhouse" => {
            format!("https://boards-api.greenhouse.io/v1/boards/{board}/jobs?content=true")
        }
        "lever" => format!("https://api.lever.co/v0/postings/{board}?mode=json"),
        "lever-eu" => format!("https://api.eu.lever.co/v0/postings/{board}?mode=json"),
        "ashby" => format!(
            "https://api.ashbyhq.com/posting-api/job-board/{board}?includeCompensation=true"
        ),
        "jobicy" => {
            if board.trim().chars().count() < 3
                || board.chars().count() > 50
                || board.chars().any(char::is_control)
            {
                return Err(ConnectorError::NotPermitted(
                    "invalid Jobicy keyword".into(),
                ));
            }
            let mut url = url::Url::parse("https://jobicy.com/api/jobs").expect("static URL");
            url.query_pairs_mut()
                .append_pair("count", "50")
                .append_pair("tag", board.trim());
            url.to_string()
        }
        _ => {
            return Err(ConnectorError::NotPermitted(format!(
                "no discovery URL template for source '{source}'"
            )))
        }
    };
    Ok(DiscoveryRequest {
        source: match source {
            "greenhouse" => "greenhouse",
            "lever" | "lever-eu" => "lever",
            "jobicy" => "jobicy",
            _ => "ashby",
        },
        url,
    })
}

/// Private-address guard for the network broker (T015). Denies private,
/// loopback and link-local targets for untrusted fetches.
pub fn is_public_host_url(url: &str) -> bool {
    let Some((_, rest)) = url.split_once("://") else {
        return false;
    };
    let host_port = rest.split(['/', '?', '#']).next().unwrap_or("");
    // IPv6 literals carry their own colons: only strip a trailing :port when
    // the remainder is not an IPv6 literal itself.
    let host = if host_port.starts_with('[') {
        host_port
            .split_once(']')
            .map(|(h, _)| &h[1..])
            .unwrap_or(host_port)
    } else {
        host_port
            .rsplit_once(':')
            .map(|(h, _)| h)
            .unwrap_or(host_port)
    };
    let host = host.trim_matches(['[', ']']);
    let lower = host.to_lowercase();
    if lower.is_empty() {
        return false;
    }
    if lower == "localhost" || lower.ends_with(".localhost") || lower.ends_with(".local") {
        return false;
    }
    // IPv4 literals
    if let Ok(v4) = lower.parse::<std::net::IpAddr>() {
        return !v4.is_loopback()
            && !matches!(
                v4,
                std::net::IpAddr::V4(v)
                    if v.is_private() || v.is_link_local() || v.is_unspecified()
            );
    }
    // common private v4 text forms
    if lower.starts_with("10.")
        || lower.starts_with("192.168.")
        || lower.starts_with("169.254.")
        || lower.starts_with("0.")
        || (lower.starts_with("172.")
            && lower
                .split('.')
                .nth(1)
                .and_then(|o| o.parse::<u8>().ok())
                .is_some_and(|o| (16..=31).contains(&o)))
    {
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn greenhouse_remote_title_is_evidence_only_when_unambiguous() {
        let payload = serde_json::json!({"jobs":[
            {"id":1,"title":"Data Engineer (Remote)","location":{"name":"Berlin, Germany"},"absolute_url":"https://example.org/1"},
            {"id":2,"title":"Remote Sensing Engineer","location":{"name":"Berlin"},"absolute_url":"https://example.org/2"},
            {"id":3,"title":"Engineer - Hybrid (Remote)","location":{"name":"Berlin"},"absolute_url":"https://example.org/3"},
            {"id":4,"title":"Engineer (REMOTE)","location":{"name":"On-site"},"absolute_url":"https://example.org/4"},
            {"id":5,"title":"Engineer (Remote)","location":{"name":"Berlin"},"absolute_url":"https://example.org/5"},
            {"id":6,"title":"Engineer (Remote)","location":{"name":"Berlin"},"content":"<p>This position is on-site.</p>","absolute_url":"https://example.org/6"}
        ]}).to_string();
        let jobs = super::parse_greenhouse("fictional", &payload).unwrap();
        assert_eq!(
            jobs.iter()
                .map(|job| job.remote_evidence)
                .collect::<Vec<_>>(),
            vec![Some(true), None, None, None, Some(true), None]
        );
        assert!(jobs[0].remote);
        assert!(!jobs[2].remote);
        let truncated = serde_json::json!({"jobs":[{
            "id":7,"title":"Engineer (Remote)","location":{"name":"Berlin"},
            "content":"x".repeat(200_001),"absolute_url":"https://example.org/7"
        }]})
        .to_string();
        assert_eq!(
            super::parse_greenhouse("fictional", &truncated).unwrap()[0].remote_evidence,
            None
        );
    }

    #[test]
    fn greenhouse_remote_marker_with_nearby_negation_is_unknown() {
        for description in [
            "This is not a fully remote position.",
            "Remote work is not available.",
            "There is no option to work remote.",
        ] {
            assert_eq!(
                super::greenhouse_remote_title_evidence(
                    "Engineer (Remote)",
                    "Berlin",
                    Some(description)
                ),
                None,
                "{description}"
            );
        }
        assert_eq!(
            super::greenhouse_remote_title_evidence(
                "Engineer (Remote)",
                "Berlin",
                Some("Remote work is available. No prior management experience is required.")
            ),
            Some(true)
        );
        assert_eq!(
            super::greenhouse_remote_title_evidence("Engineer - not (Remote)", "Berlin", None),
            None
        );
    }

    #[test]
    fn ashby_uses_the_workplace_type_to_distinguish_hybrid_from_fully_remote() {
        let inputs = [
            (Some("Remote"), Some(true), Some(true)),
            (Some("Hybrid"), Some(true), Some(false)),
            (Some("OnSite"), Some(false), Some(false)),
            (None, Some(true), None),
            (None, Some(false), Some(false)),
            (Some("Remote"), Some(false), None),
            (Some("UnknownType"), Some(true), None),
        ];
        let jobs: Vec<_> = inputs.iter().enumerate().map(|(index, (workplace, summary, _))| {
            serde_json::json!({"id":format!("fixture-{index}"),"title":"Engineer","jobUrl":format!("https://jobs.ashbyhq.com/fixture/job-{index}"),
                "workplaceType":workplace,"isRemote":summary})
        }).collect();
        let source = serde_json::json!({"jobs":jobs}).to_string();
        let parsed = super::parse_ashby("fixture", &source).unwrap();
        assert_eq!(parsed.len(), inputs.len());
        for (row, (_, _, expected)) in parsed.iter().zip(inputs) {
            assert_eq!(row.remote_evidence, expected);
            assert_eq!(row.remote, expected == Some(true));
        }
    }

    #[test]
    fn technical_comparisons_in_board_descriptions_keep_the_following_terms() {
        let content = "<p data-test='a > b'>Use <b>C++</b> &lt;class&gt; and verify pressure < 5. Remote work is not available.</p><script>hidden</script>";
        let expected = "Use C++ <class> and verify pressure < 5. Remote work is not available.";
        assert_eq!(super::description_text(content), expected);
        let exported = content
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let fixture = serde_json::json!({"jobs":[{"id":1,"title":"Engineer (Remote)",
            "absolute_url":"https://boards.greenhouse.io/fixture/jobs/1",
            "location":{"name":"Berlin"},"content":format!("Role details. {exported}")}]})
        .to_string();
        let jobs = super::parse_greenhouse("fixture", &fixture).unwrap();
        assert_eq!(
            jobs[0].description.as_deref(),
            Some(format!("Role details. {expected}").as_str())
        );
        assert_eq!(jobs[0].remote_evidence, None);
    }

    use super::*;
    use waypoint_policy::INITIAL_REGISTRY_JSON;

    const GH_FIXTURE: &str = r#"[
      {"id": 482731, "title": "Senior Rust Engineer",
       "location": {"name": "Zurich"},
       "absolute_url": "https://boards.greenhouse.io/acme/jobs/482731",
       "updated_at": "2026-09-20T08:00:00Z"}
    ]"#;

    const LEVER_FIXTURE: &str = r#"[
      {"id": "abc-123", "text": "Platform Engineer",
       "categories": {"location": "Berlin", "workplaceType": "remote"},
       "hostedUrl": "https://jobs.lever.co/acme/abc-123",
       "createdAt": 1758800000000}
    ]"#;

    const ASHBY_FIXTURE: &str = r#"{"results": [
      {"id": "ash-9", "title": "Firmware Developer", "location": "Remote (EU)",
       "jobUrl": "https://jobs.ashbyhq.com/acme/ash-9", "publishedAt": "2026-09-18",
       "isRemote": true}
    ]}"#;

    fn registry() -> PermissionRegistry {
        PermissionRegistry::from_json(INITIAL_REGISTRY_JSON).unwrap()
    }

    #[test]
    fn greenhouse_fixture_parses_with_provenance() {
        let out = parse_greenhouse("acme", GH_FIXTURE).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].identity, "greenhouse::req::482731");
        assert_eq!(out[0].identity_requisition_id.as_deref(), Some("482731"));
        assert_eq!(out[0].requisition_id, None);
        assert_eq!(out[0].posted_at, None);
        assert_eq!(
            out[0].source_url,
            "https://boards.greenhouse.io/acme/jobs/482731"
        );
    }

    #[test]
    fn greenhouse_distinguishes_publication_from_update() {
        let payload = r#"{"jobs":[{"id":1,"title":"Engineer","first_published":"2025-01-01T00:00:00Z","updated_at":"2026-11-01T00:00:00Z"}]}"#;
        let out = parse_greenhouse("acme", payload).unwrap();
        assert_eq!(out[0].posted_at.as_deref(), Some("2025-01-01T00:00:00Z"));
    }

    #[test]
    fn greenhouse_retains_posting_ids_without_a_requisition_reference_label() {
        let payload = r#"{"jobs":[
            {"id":401,"internal_job_id":987,"title":"Investigator","requisition_id":"See Opening ID"},
            {"id":"402","internal_job_id":987,"title":"Account Executive","requisition_id":" see opening id "},
            {"id":403,"internal_job_id":null,"title":"Engineer","requisition_id":"OPEN-42"}
        ],"meta":{"total":3}}"#;
        let rows = parse_greenhouse("fixture", payload).unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].identity_requisition_id.as_deref(), Some("401"));
        assert_eq!(rows[1].identity_requisition_id.as_deref(), Some("402"));
        assert_eq!(rows[0].requisition_id, None);
        assert_eq!(rows[1].requisition_id, None);
        assert_eq!(rows[2].requisition_id.as_deref(), Some("OPEN-42"));
        assert_eq!(rows[0].greenhouse_posting_ids.unwrap().post.get(), 401);
        assert_eq!(rows[1].greenhouse_posting_ids.unwrap().post.get(), 402);
        assert_eq!(rows[0].greenhouse_posting_ids.unwrap().job.get(), 987);
        assert_eq!(rows[1].greenhouse_posting_ids.unwrap().job.get(), 987);
        assert_eq!(rows[2].greenhouse_posting_ids, None);
    }

    #[test]
    fn greenhouse_display_name_is_independent_of_board_identity() {
        let payload = serde_json::json!({"jobs":[
            {"id": 401, "title": "Engineer", "company_name": "  Fictional Énergie  ",
             "absolute_url": "https://job-boards.eu.greenhouse.io/fixture/jobs/401"},
            {"id": 402, "title": "Engineer", "company_name": " \t "},
            {"id": 403, "title": "Engineer", "company_name": 52},
            {"id": 404, "title": "Engineer", "company_name": "Invalid\nCompany"},
            {"id": 405, "title": "Engineer", "company_name": "x".repeat(201)}
        ],"meta":{"total":5}});
        let rows = parse_greenhouse("fixture", &payload.to_string()).unwrap();
        assert_eq!(rows[0].employer, "Fictional Énergie");
        assert!(rows[0].employer_from_source);
        assert_eq!(rows[0].identity_requisition_id.as_deref(), Some("401"));
        assert_eq!(
            board_for_listing(&rows[0].source, &rows[0].source_url),
            Some(("greenhouse", "fixture".into()))
        );
        assert!(rows.iter().all(|row| row.employer_namespace == "fixture"));
        assert!(rows[1..]
            .iter()
            .all(|row| row.employer == "fixture" && !row.employer_from_source));
        assert_eq!(parse_greenhouse("fixture", "[]").unwrap().len(), 0);
        assert_eq!(
            parse_greenhouse("fixture", r#"{"jobs":[]}"#).unwrap().len(),
            0
        );
        assert!(parse_greenhouse("fixture", r#"{"jobs":{},"meta":{"total":8}}"#).is_err());
        let incomplete =
            parse_greenhouse("fixture", r#"{"jobs":[],"meta":{"total":2}}"#).unwrap_err();
        assert!(incomplete
            .to_string()
            .contains("reported 2 postings and returned 0"));
    }

    #[test]
    fn greenhouse_rejects_repeated_listing_identities_before_import() {
        let payload = r#"{"jobs":[{"id":401,"title":"Engineer","absolute_url":"https://example.invalid/401"},{"id":"401","title":"Different title","absolute_url":"https://example.invalid/402"}],"meta":{"total":2}}"#;
        assert!(parse_greenhouse("fixture", payload)
            .unwrap_err()
            .to_string()
            .contains("repeated listing identities"));
        let legacy = r#"[{"title":"Engineer","absolute_url":"https://example.invalid/401"},{"title":"Different title","absolute_url":"https://example.invalid/401"}]"#;
        assert!(parse_greenhouse("fixture", legacy).is_err());
    }

    #[test]
    fn lever_fixture_parses_remote_flag() {
        let out = parse_lever("acme", LEVER_FIXTURE).unwrap();
        assert_eq!(out.len(), 1);
        assert!(out[0].remote);
        assert_eq!(out[0].identity, "lever::req::abc-123");
    }

    #[test]
    fn lever_preserves_all_location_alternatives() {
        let payload = r#"[{"id":"a","text":"Engineer","categories":{"location":"New York, NY","allLocations":["New York, NY","San Francisco, CA","  san francisco, CA "]}}]"#;
        let rows = parse_lever("example", payload).unwrap();
        assert_eq!(rows[0].location, "New York, NY\nSan Francisco, CA");
    }

    #[test]
    fn ashby_documented_payload_preserves_identity_and_excludes_unlisted_jobs() {
        let id = "ea111111-ad22-4cc3-8324-111111111111";
        let listing = format!("https://jobs.ashbyhq.com/example/{id}");
        let application = format!("{listing}/application");
        let mut public = serde_json::json!({
            "title":"Calibration technician", "isListed":true, "jobUrl":listing, "applyUrl":application,
            "location":"Berlin", "secondaryLocations":[{"location":"Paris"}]
        });
        let unlisted = serde_json::json!({
            "id":"different", "title":"Direct link posting", "isListed":false,
            "jobUrl":"https://jobs.ashbyhq.com/example/different"
        });
        let rows = parse_ashby(
            "example",
            &serde_json::json!({"jobs":[public.clone(),unlisted]}).to_string(),
        )
        .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].requisition_id.as_deref(), Some(id));
        assert_eq!(
            rows[0].application_url.as_deref(),
            Some(application.as_str())
        );
        assert_eq!(rows[0].location, "Berlin\nParis");
        public["id"] = serde_json::json!(id);
        assert_eq!(
            parse_ashby("example", &serde_json::json!({"jobs":[public]}).to_string()).unwrap(),
            rows
        );
        let nonmatching = parse_ashby(
            "example",
            &serde_json::json!({"jobs":[{
                "title":"Calibration technician",
                "jobUrl":format!("https://jobs.ashbyhq.com/another/{id}")
            }]})
            .to_string(),
        )
        .unwrap();
        assert_eq!(nonmatching[0].requisition_id, None);
        assert!(nonmatching[0].identity.starts_with("ashby::url::"));
        assert!(parse_ashby("example", r#"{"jobs":[{"title":"Missing identity"}]}"#).is_err());
    }

    #[test]
    fn ashby_preserves_distinct_secondary_locations() {
        let payload = r#"{"jobs":[{"id":"a","title":"Engineer","location":"Berlin","secondaryLocations":[{"location":"Paris"},{"location":"  paris  "},{"location":"New\nYork"},{"location":null},{}]}]}"#;
        let rows = parse_ashby("example", payload).unwrap();
        assert_eq!(rows[0].location, "Berlin\nParis\nNew York");
    }

    #[test]
    fn source_application_url_requires_safe_same_origin_without_tokens() {
        let listing = "https://jobs.ashbyhq.com/example/123";
        assert_eq!(
            safe_application_url(listing, "https://jobs.ashbyhq.com/example/123/application")
                .as_deref(),
            Some("https://jobs.ashbyhq.com/example/123/application")
        );
        for invalid in [
            "https://jobs.ashbyhq.com/example/1234/application",
            "https://jobs.ashbyhq.com/other/123/application",
            "http://jobs.ashbyhq.com/example/123/application",
            "https://other.example/application",
            "https://jobs.ashbyhq.com/application?token=secret",
            "https://jobs.ashbyhq.com/application#fragment",
            "https://person@jobs.ashbyhq.com/application",
        ] {
            assert_eq!(safe_application_url(listing, invalid), None);
        }
    }

    #[test]
    fn provider_plain_text_keeps_angle_brackets_and_ampersands() {
        let lever = r#"[{"id":"a","text":"Engineer","descriptionPlain":"Use Vec<T> and R&D.\nLatency < 5 ms","additionalPlain":"Review A & B"}]"#;
        let rows = parse_lever("example", lever).unwrap();
        assert_eq!(
            rows[0].description.as_deref(),
            Some("Use Vec<T> and R&D.\nLatency < 5 ms\nReview A & B")
        );
        let ashby =
            r#"{"jobs":[{"id":"a","title":"Engineer","descriptionPlain":"Use Vec<T> and R&D."}]}"#;
        assert_eq!(
            parse_ashby("example", ashby).unwrap()[0]
                .description
                .as_deref(),
            Some("Use Vec<T> and R&D.")
        );
    }

    #[test]
    fn lever_description_includes_requirements_and_additional_sections() {
        let data = r#"[{"id":"a","text":"Engineer","hostedUrl":"https://jobs.lever.co/example/a","descriptionPlain":"Build tools.","description":"<p>duplicate intro</p>","lists":[{"text":"Requirements","content":"<ul><li>Rust experience</li><li>SQL knowledge</li></ul>"}],"additionalPlain":"Apply in English.","additional":"<p>duplicate footer</p>"},{"id":"b","text":"Engineer","description":"<p>HTML fallback</p>","lists":null}]"#;
        let rows = parse_lever("example", data).unwrap();
        assert_eq!(
            rows[0].description.as_deref(),
            Some("Build tools.\nRequirements\nRust experience\nSQL knowledge\nApply in English.")
        );
        assert_eq!(rows[1].description.as_deref(), Some("HTML fallback"));
    }

    #[test]
    fn lever_top_level_workplace_type_is_preserved_without_guessing() {
        let data = r#"[
          {"id":"a","text":"Engineer","hostedUrl":"https://jobs.lever.co/example/a","workplaceType":"remote"},
          {"id":"b","text":"Engineer","hostedUrl":"https://jobs.lever.co/example/b","workplaceType":"on-site"},
          {"id":"c","text":"Engineer","hostedUrl":"https://jobs.lever.co/example/c","workplaceType":"hybrid"},
          {"id":"d","text":"Engineer","hostedUrl":"https://jobs.lever.co/example/d"},
          {"id":"e","text":"Engineer","hostedUrl":"https://jobs.lever.co/example/e","workplaceType":"remote","categories":{"workplaceType":"on-site"}}
        ]"#;
        let rows = parse_lever("example", data).unwrap();
        assert_eq!(
            rows.iter()
                .map(|row| row.remote_evidence)
                .collect::<Vec<_>>(),
            vec![Some(true), Some(false), Some(false), None, None]
        );
        assert_eq!(
            rows.iter().map(|row| row.remote).collect::<Vec<_>>(),
            vec![true, false, false, false, false]
        );
    }

    #[test]
    fn ashby_fixture_parses_wrapped_and_bare_shapes() {
        let wrapped = parse_ashby("acme", ASHBY_FIXTURE).unwrap();
        assert_eq!(wrapped.len(), 1);
        assert_eq!(wrapped[0].identity, "ashby::req::ash-9");
        let bare = parse_ashby(
            "acme",
            r#"[{"id":"ash-1","title":"T","jobUrl":"https://jobs.ashbyhq.com/acme/ash-1"}]"#,
        )
        .unwrap();
        assert_eq!(bare.len(), 1);
    }

    #[test]
    fn bad_payload_is_parse_error_not_panic() {
        assert!(matches!(
            parse_greenhouse("acme", "{not json"),
            Err(ConnectorError::Parse(_))
        ));
    }

    #[test]
    fn jobicy_feed_preserves_source_and_rejects_untrusted_urls() {
        let payload = r#"{"success":true,"hasMore":false,"jobs":[{"id":123,"url":"https://jobicy.com/jobs/123-role","jobTitle":"Materials Engineer","companyName":"Example","jobGeo":"Europe","jobDescription":"<p>Rust &amp; materials</p>","pubDate":"2026-10-28T00:00:00Z"}]}"#;
        let jobs = parse_jobicy(payload).unwrap();
        assert_eq!(jobs[0].source, "jobicy");
        assert_eq!(jobs[0].source_url, "https://jobicy.com/jobs/123-role");
        assert_eq!(jobs[0].description.as_deref(), Some("Rust & materials"));
        assert!(parse_jobicy(&payload.replace(
            "https://jobicy.com/jobs/123-role",
            "https://example.com/job"
        ))
        .is_err());
        assert!(parse_jobicy(r#"{"success":false,"jobs":[]}"#).is_err());
        let plan = discovery_plan(&registry(), "jobicy", "materials engineer").unwrap();
        assert!(plan.url.contains("tag=materials+engineer"));
    }

    #[test]
    fn discovery_plan_respects_permission_registry() {
        let r = registry();
        let plan = discovery_plan(&r, "greenhouse", "acme").unwrap();
        assert!(plan.url.starts_with("https://boards-api.greenhouse.io/"));
        // LinkedIn is forbidden in the registry -> refused before any fetch.
        assert!(matches!(
            discovery_plan(&r, "linkedin", "anything"),
            Err(ConnectorError::NotPermitted(_))
        ));
        // Unknown source -> refused.
        assert!(matches!(
            discovery_plan(&r, "mystery", "x"),
            Err(ConnectorError::NotPermitted(_))
        ));
        let plan = discovery_plan(&r, "lever-eu", "example").unwrap();
        assert_eq!(plan.source, "lever");
        assert_eq!(
            plan.url,
            "https://api.eu.lever.co/v0/postings/example?mode=json"
        );
        let no_lever = PermissionRegistry::from_json("[]").unwrap();
        assert!(discovery_plan(&no_lever, "lever-eu", "example").is_err());
        assert!(discovery_plan(&r, "lever-eu", "example?mode=xml").is_err());
    }

    #[test]
    fn hosted_listings_resolve_to_their_own_feed() {
        for (source, url, expected) in [
            (
                "greenhouse",
                "https://job-boards.eu.greenhouse.io/example/jobs/123",
                "greenhouse",
            ),
            ("lever", "https://jobs.lever.co/example/fictional", "lever"),
            (
                "lever",
                "https://jobs.eu.lever.co/example/fictional",
                "lever-eu",
            ),
            (
                "ashby",
                "https://jobs.ashbyhq.com/example/fictional",
                "ashby",
            ),
        ] {
            assert_eq!(
                board_for_listing(source, url),
                Some((expected, "example".into()))
            );
        }
        for (source, url) in [
            (
                "greenhouse",
                "https://job-boards.greenhouse.io.evil.test/example/jobs/1",
            ),
            (
                "greenhouse",
                "https://job-boards.greenhouse.io/example/jobs/",
            ),
            ("lever", "https://user@jobs.eu.lever.co/example/role"),
            ("lever", "https://jobs.eu.lever.co:8443/example/role"),
            ("lever", "https://jobs.eu.lever.co/example/"),
            ("ashby", "https://jobs.ashbyhq.com/a%20b/role"),
            ("user_supplied_url", "https://jobs.eu.lever.co/example/role"),
        ] {
            assert_eq!(board_for_listing(source, url), None, "{url}");
        }
    }

    #[test]
    fn lever_payload_is_bound_to_the_requested_region_board_and_posting() {
        let body = r#"[{"id":"fictional","text":"Engineer","hostedUrl":"https://jobs.eu.lever.co/example/fictional","applyUrl":"https://jobs.eu.lever.co/example/other/apply"}]"#;
        assert!(parse_lever_board("lever", "example", body).is_err());
        assert!(parse_lever_board("lever-eu", "other", body).is_err());
        assert!(parse_lever_board(
            "lever-eu",
            "example",
            &body.replace("/example/fictional", "/example/other")
        )
        .is_err());
        let results = parse_lever_board("lever-eu", "example", body).unwrap();
        assert_eq!(results[0].source, "lever");
        assert_eq!(results[0].application_url, None);
    }

    #[test]
    fn public_host_guard_blocks_private_targets() {
        for blocked in [
            "http://localhost/x",
            "http://127.0.0.1/x",
            "http://10.0.0.5/x",
            "http://192.168.1.4/x",
            "http://172.16.3.3/x",
            "http://169.254.9.9/x",
            "http://[::1]/x",
            "https://foo.local/x",
        ] {
            assert!(!is_public_host_url(blocked), "should block {blocked}");
        }
        for allowed in [
            "https://boards-api.greenhouse.io/v1/boards/acme/jobs?content=true",
            "https://api.lever.co/v0/postings/acme",
            "https://api.ashbyhq.com/posting-api/job-board/acme",
            "http://8.8.8.8/x",
        ] {
            assert!(is_public_host_url(allowed), "should allow {allowed}");
        }
        assert!(!is_public_host_url("notaurl"));
    }
}
