//! Bounded, user-initiated SearXNG-compatible search. Results are candidates,
//! not verified jobs, and are never opened or submitted by this module.
use crate::request_error::RequestError;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{hash_map::Entry, HashMap};
use std::sync::{mpsc, Mutex};
use std::thread::JoinHandle;
use std::time::{SystemTime, UNIX_EPOCH};
use url::Url;
use waypoint_net::{HttpResponse, RetryAfter};
use waypoint_store::search_history::ProviderPause;
use waypoint_workspace::{WebSearchWriter, Workspace};

const SEARCH_PAGE_BYTES: usize = 2 * 1024 * 1024;
const DEFAULT_RETRY_DELAY_SECONDS: u64 = 60;

/// Original provider, query, freshness and optional generated-plan attachment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Admission {
    pub(crate) provider: String,
    pub(crate) query: String,
    pub(crate) prefer_fresh: bool,
    pub(crate) plan_digest: Option<String>,
}
impl Admission {
    /// Normalizes the original request without contacting the provider.
    /// # Errors
    /// Rejects invalid URL syntax or an empty, oversized or control-bearing query.
    pub(crate) fn new(
        provider: &str,
        query: &str,
        prefer_fresh: bool,
        plan_digest: Option<&str>,
    ) -> Result<Self, String> {
        if query.trim().is_empty() || query.len() > 500 || query.chars().any(char::is_control) {
            return Err("Enter a search query of at most 500 bytes".into());
        }
        let provider = Url::parse(provider.trim())
            .map_err(|_| "Enter a valid search provider URL")?
            .to_string();
        Ok(Self {
            provider,
            query: query.trim().to_owned(),
            prefer_fresh,
            plan_digest: plan_digest.map(str::to_owned),
        })
    }
    fn receipt(&self, id: &str) -> Value {
        json!({"task_id":id,"provider":self.provider,"query":self.query,
            "prefer_fresh":self.prefer_fresh,"plan_digest":self.plan_digest})
    }
    /// Adds the retained request receipt to an admission-scoped result; ordinary task IDs return
    /// the result unchanged.
    /// # Panics
    /// Panics if an admission-scoped result is not an object.
    pub(crate) fn scoped_result(&self, id: &str, mut result: Value) -> Value {
        if id.starts_with(ADMISSION_PREFIX) {
            result
                .as_object_mut()
                .expect("search result object")
                .extend(
                    self.receipt(id)
                        .as_object()
                        .expect("receipt object")
                        .clone(),
                );
        }
        result
    }
}

struct Task {
    id: String,
    admission: Admission,
    rx: mpsc::Receiver<Value>,
    worker: JoinHandle<()>,
}
// Keep one bounded terminal result so a lost response can be read again.
struct Completed {
    id: String,
    admission: Admission,
    result: Value,
    awaiting_client: bool,
}
// Retain a deferred admission separately: a pause must not evict the last
// actual search result, and a lost pause acknowledgement needs no new fetch.
struct Deferred {
    id: String,
    admission: Admission,
    pause: ProviderPause,
}
struct State {
    active: Option<Task>,
    completed: Option<Completed>,
    deferred: Option<Deferred>,
}
static STATE: Mutex<State> = Mutex::new(State {
    active: None,
    completed: None,
    deferred: None,
});
pub(crate) const ADMISSION_PREFIX: &str = "web-search-";

/// Replays the exact original admission before rechecking a mutable plan or
/// issuing another provider request.
/// # Errors
/// Refuses changed request inputs and an occupied worker.
pub(crate) fn replay_admission(id: &str, admission: &Admission) -> Result<Option<Value>, String> {
    let state = STATE.lock().map_err(|_| "Web search unavailable")?;
    let matching = state
        .active
        .as_ref()
        .filter(|task| task.id == id)
        .map(|task| &task.admission)
        .or_else(|| {
            state
                .completed
                .as_ref()
                .filter(|task| task.id == id)
                .map(|task| &task.admission)
        });
    if let Some(original) = matching {
        if original != admission {
            return Err("Web search request ID belongs to a different query or provider".into());
        }
        return Ok(Some(
            SearchStart::Started {
                checkpoint_saved: None,
            }
            .response(id.to_owned()),
        ));
    }
    if let Some(deferred) = state.deferred.as_ref().filter(|task| task.id == id) {
        if &deferred.admission != admission {
            return Err("Web search request ID belongs to a different query or provider".into());
        }
        return Ok(Some(
            SearchStart::Deferred(deferred.pause).response(id.to_owned()),
        ));
    }
    if state.active.is_some() {
        return Err("A web search is running or awaiting its result".into());
    }
    Ok(None)
}

/// Builds the supported provider request URL from the supplied instance and query, including
/// operation-specific provider selection. Does not fetch.
/// # Errors
/// Rejects invalid query, unsupported URL shape or denied provider route.
pub(crate) fn request_url(instance: &str, query: &str) -> Result<Url, String> {
    if query.trim().is_empty() || query.len() > 500 || query.chars().any(char::is_control) {
        return Err("Enter a search query of at most 500 bytes".into());
    }
    let mut url = Url::parse(instance.trim()).map_err(|_| "Enter a valid search provider URL")?;
    if !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err("Provider URL must not contain credentials, query or fragment".into());
    }
    let local = url.scheme() == "http" && url.host_str() == Some("127.0.0.1");
    if !local && (url.scheme() != "https" || !waypoint_connectors::is_public_host_url(url.as_str()))
    {
        return Err("Use HTTPS or an explicit http://127.0.0.1 local provider".into());
    }
    if !url.path().ends_with('/') {
        let path = format!("{}/", url.path());
        url.set_path(&path);
    }
    if local && url.path() == "/mega/" && url.port().is_some() {
        return openserp_request(&url, query, &waypoint_workspace::default_registry());
    }
    if is_wiby(&url) {
        let mut search = url.join("json/").map_err(|_| "Invalid provider path")?;
        search.query_pairs_mut().append_pair("q", query.trim());
        return Ok(search);
    }
    if is_freeserp_base(&url) {
        let mut search = url.join("api.php").map_err(|_| "Invalid provider path")?;
        search
            .query_pairs_mut()
            .append_pair("index", "web")
            .append_pair("size", "10")
            .append_pair("q", query.trim());
        return Ok(search);
    }
    let mut search = url.join("search").map_err(|_| "Invalid provider path")?;
    search
        .query_pairs_mut()
        .append_pair("q", query.trim())
        .append_pair("format", "json");
    Ok(search)
}

/// Builds the provider request and adds the supported freshness preference when requested. Does
/// not fetch.
/// # Errors
/// Rejects invalid request or unsupported freshness option.
pub(crate) fn request_url_with_freshness(
    instance: &str,
    query: &str,
    prefer_fresh: bool,
) -> Result<Url, String> {
    let mut url = request_url(instance, query)?;
    if prefer_fresh {
        if !is_freeserp_request(&url) {
            return Err("Freshness ranking is available only for FreeSerp".into());
        }
        url.query_pairs_mut().append_pair("fresh", "1");
    }
    Ok(url)
}

fn openserp_request(
    base: &Url,
    query: &str,
    registry: &waypoint_policy::PermissionRegistry,
) -> Result<Url, String> {
    let engines: Vec<&str> = ["google", "bing", "yandex", "baidu", "duckduckgo", "ecosia"]
        .into_iter()
        .filter(|engine| {
            registry
                .check_public_route(
                    &format!("openserp_{engine}"),
                    waypoint_policy::Operation::Discover,
                )
                .is_ok()
        })
        .collect();
    if engines.is_empty() {
        return Err("Local OpenSERP has no search engines approved in the source permission registry; use another provider until its engines are reviewed".into());
    }
    let mut search = base.join("search").map_err(|_| "Invalid provider path")?;
    search
        .query_pairs_mut()
        .append_pair("text", query.trim())
        .append_pair("mode", "fast")
        .append_pair("limit", "10")
        .append_pair("engines", &engines.join(","));
    Ok(search)
}

fn is_freeserp_base(url: &Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some("freeserp.ai")
        && url.port().is_none()
        && url.path() == "/"
}

fn is_freeserp_request(url: &Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some("freeserp.ai")
        && url.port().is_none()
        && url.path() == "/api.php"
}

fn is_local_openserp_request(url: &Url) -> bool {
    url.scheme() == "http"
        && url.host_str() == Some("127.0.0.1")
        && url.port().is_some()
        && url.path() == "/mega/search"
}

fn is_wiby(url: &Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some("wiby.me")
        && url.port().is_none()
        && url.path() == "/"
}

fn is_wiby_request(url: &Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some("wiby.me")
        && url.port().is_none()
        && url.path() == "/json/"
}

/// Returns the page parameter name for the supplied provider request.
pub(crate) fn page_parameter(url: &Url) -> &'static str {
    if is_wiby_request(url) {
        "p"
    } else {
        "pageno"
    }
}

/// Returns a cloned request URL with its provider-specific page or offset parameter appended. Does
/// not fetch.
pub(crate) fn page_url(url: &Url, page: u8) -> Url {
    let mut result = url.clone();
    if is_local_openserp_request(url) {
        result.query_pairs_mut().append_pair(
            "start",
            &(u16::from(page.saturating_sub(1)) * 10).to_string(),
        );
    } else if is_freeserp_request(url) {
        result.query_pairs_mut().append_pair(
            "from",
            &(u16::from(page.saturating_sub(1)) * 10).to_string(),
        );
    } else {
        result
            .query_pairs_mut()
            .append_pair(page_parameter(url), &page.to_string());
    }
    result
}

/// Parses the supplied provider response for the request URL, normalizing supported results and
/// applying the excluded-URL set. Does not fetch or import.
/// # Errors
/// Rejects invalid response, missing results or unqualified provider provenance.
pub(crate) fn parse_provider(
    payload: &str,
    url: &Url,
    excluded: &std::collections::HashSet<String>,
) -> Result<Value, String> {
    if is_local_openserp_request(url) {
        let data: Value =
            serde_json::from_str(payload).map_err(|_| "Provider returned invalid JSON")?;
        let entries = data["results"]
            .as_array()
            .ok_or("Provider returned no results array")?;
        let approved: Vec<String> = url
            .query_pairs()
            .filter(|(key, _)| key == "engines")
            .flat_map(|(_, value)| value.split(',').map(str::to_owned).collect::<Vec<_>>())
            .collect();
        if approved.is_empty() {
            return Err("Local OpenSERP request has no approved engines".into());
        }
        if entries.iter().any(|item| {
            item["type"] == "organic"
                && !item["engine"].as_str().is_some_and(|engine| {
                    approved
                        .iter()
                        .any(|allowed| allowed.eq_ignore_ascii_case(engine))
                })
        }) {
            return Err("Local OpenSERP returned an organic result from an unapproved or unidentified engine".into());
        }
        let mut omitted = 0usize;
        let results: Vec<Value> = entries.iter().filter_map(|item| {
            if item["type"] != "organic" { omitted += 1; return None; }
            Some(json!({"url":item.get("url"),"title":item.get("title"),"content":item.get("snippet"),"engine":item.get("engine")}))
        }).collect();
        let failures = data
            .pointer("/meta/engines_failed")
            .cloned()
            .unwrap_or(Value::Null);
        if !failures.is_null() && !failures.is_array() {
            return Err("Provider returned invalid engine failure metadata".into());
        }
        if results.is_empty() && failures.as_array().is_some_and(|items| !items.is_empty()) {
            return Err("Local OpenSERP reported engine failures and returned no organic results; the search could not be established".into());
        }
        let mut parsed = parse_result_set(
            &json!({"results":results,"unresponsive_engines":failures}),
            excluded,
        )?;
        parsed["provider"] = json!("local_openserp");
        parsed["non_organic_omitted"] = json!(omitted);
        return Ok(parsed);
    }
    if is_freeserp_request(url) {
        let data: Value =
            serde_json::from_str(payload).map_err(|_| "Provider returned invalid JSON")?;
        if data["ok"] != true {
            return Err("FreeSerp did not report a successful search".into());
        }
        if data["index"] != "web" || data["engine_fallback"] == true {
            return Err("FreeSerp's general web index was unavailable; fallback results were not treated as web search".into());
        }
        let entries = data["results"]
            .as_array()
            .ok_or("Provider returned no results array")?;
        let results: Vec<Value> = entries.iter().map(|item| json!({"url":item.get("url"),"title":item.get("title"),"content":item.get("snippet"),"publishedDate":item.get("published_at"),"indexedDate":item.get("crawled_at"),"type":item.get("type"),"is_ad":item.get("is_ad"),"sponsored":item.get("sponsored"),"engine":"FreeSerp Global"})).collect();
        let mut parsed = parse_result_set(&json!({"results":results}), excluded)?;
        parsed["provider"] = json!("freeserp");
        parsed["freshness_preferred"] = json!(url
            .query_pairs()
            .any(|(key, value)| key == "fresh" && value == "1"));
        return Ok(parsed);
    }
    if !is_wiby_request(url) {
        return parse_excluding(payload, excluded);
    }
    let data: Value =
        serde_json::from_str(payload).map_err(|_| "Provider returned invalid JSON")?;
    let entries = data
        .as_array()
        .ok_or("Provider returned no results array")?;
    let decode = |value: Option<&Value>| {
        value.and_then(Value::as_str).map(|text| {
            quick_xml::escape::unescape(text)
                .unwrap_or(std::borrow::Cow::Borrowed(text))
                .into_owned()
        })
    };
    let results: Vec<Value> = entries.iter().map(|item| json!({"url":item.get("URL"),"title":decode(item.get("Title")),"content":decode(item.get("Snippet").or_else(|| item.get("Description"))),"engine":"Wiby"})).collect();
    let mut parsed = parse_result_set(&json!({"results":results}), excluded)?;
    parsed["provider"] = json!("wiby");
    Ok(parsed)
}

#[derive(Debug)]
pub(crate) struct FetchError {
    pub message: String,
    pub stop_batch: bool,
    pub provider_stop: Option<ProviderStop>,
}

impl FetchError {
    /// Creates a search failure that stops the current batch, with no provider retry receipt.
    pub(crate) fn unusable_response(message: String) -> Self {
        Self {
            message,
            stop_batch: true,
            provider_stop: None,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct ProviderStop {
    pub http_status: u16,
    pub pause: Option<ProviderPause>,
}

#[derive(Debug)]
pub(crate) enum SearchStart {
    Started { checkpoint_saved: Option<bool> },
    Deferred(ProviderPause),
}

impl SearchStart {
    /// Consumes the admission outcome and returns the started task receipt or deferred provider
    /// pause. Includes checkpoint status when supplied.
    pub fn response(self, id: String) -> Value {
        match self {
            Self::Started { checkpoint_saved } => {
                let mut response = json!({"status":"started","task_id":id});
                if let Some(saved) = checkpoint_saved {
                    response["checkpoint_saved"] = json!(saved);
                }
                response
            }
            Self::Deferred(pause) => json!({"status":"deferred","provider_pause":pause}),
        }
    }
}

fn unix_seconds(now: SystemTime) -> i64 {
    let seconds = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    i64::try_from(seconds).unwrap_or(i64::MAX)
}

fn provider_key(url: &Url) -> String {
    Sha256::digest(url.origin().ascii_serialization())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Reads the currently applicable persisted retry pause for the request’s provider, or None
/// without a workspace or active pause.
/// # Errors
/// Reports unavailable saved retry schedule.
pub(crate) fn provider_pause(
    ws: Option<&Workspace>,
    url: &Url,
) -> Result<Option<ProviderPause>, RequestError> {
    let Some(ws) = ws else {
        return Ok(None);
    };
    ws.web_provider_pause(&provider_key(url), unix_seconds(SystemTime::now()))
        .map_err(|error| {
            RequestError::workspace(
                "Could not check the search provider's retry schedule",
                error,
            )
        })
}

/// Records the provider retry advice when both a writer and pause are supplied. Otherwise performs
/// no write.
/// # Errors
/// Reports failed retry schedule persistence.
pub(crate) fn save_provider_pause(
    writer: Option<&WebSearchWriter>,
    url: &Url,
    stop: Option<&ProviderStop>,
) -> Result<(), String> {
    if let Some((writer, pause)) = writer.zip(stop.and_then(|stop| stop.pause)) {
        writer
            .save_provider_pause(&provider_key(url), pause, unix_seconds(SystemTime::now()))
            .map_err(|error| format!("Could not save the provider's retry schedule: {error}"))?;
    }
    Ok(())
}

/// Converts absolute or relative retry advice to Unix seconds, using the default delay when absent
/// and rounding a positive relative delay up to avoid early retry.
pub(crate) fn retry_deadline(advice: Option<RetryAfter>, now: SystemTime) -> i64 {
    match advice.unwrap_or(RetryAfter::DelaySeconds(DEFAULT_RETRY_DELAY_SECONDS)) {
        RetryAfter::Date(date) => unix_seconds(date),
        RetryAfter::DelaySeconds(0) => unix_seconds(now),
        RetryAfter::DelaySeconds(seconds) => {
            let elapsed = now.duration_since(UNIX_EPOCH).unwrap_or_default();
            // Round up so a delay in whole seconds never permits an early retry.
            let deadline = elapsed
                .as_secs()
                .saturating_add(u64::from(elapsed.subsec_nanos() > 0))
                .saturating_add(seconds);
            i64::try_from(deadline).unwrap_or(i64::MAX)
        }
    }
}

impl From<String> for FetchError {
    fn from(message: String) -> Self {
        Self {
            message,
            stop_batch: false,
            provider_stop: None,
        }
    }
}

/// Performs the bounded read for the previously planned local or public provider URL, returning
/// classified response text.
/// # Errors
/// Reports unavailable transport, non-success response or provider stop/retry advice.
pub(crate) fn fetch(url: &Url) -> Result<String, FetchError> {
    let response = if url.scheme() == "http" {
        let port = url
            .port_or_known_default()
            .ok_or_else(|| FetchError::from("Missing local provider port".to_owned()))?;
        let address = std::net::SocketAddr::from(([127, 0, 0, 1], port));
        let target = format!(
            "{}{}",
            url.path(),
            url.query().map(|q| format!("?{q}")).unwrap_or_default()
        );
        waypoint_net::request_loopback(address, "GET", &target, None, 15000, SEARCH_PAGE_BYTES)
    } else {
        waypoint_net::get_capped(url.as_str(), 15000, SEARCH_PAGE_BYTES)
    }
    .map_err(|e| FetchError::from(e.to_string()))?;
    classify_response(response, SystemTime::now())
}

fn classify_response(response: HttpResponse, now: SystemTime) -> Result<String, FetchError> {
    if matches!(response.status, 429 | 503) {
        let message = if response.status == 429 {
            "Search provider rate limited this request (HTTP 429)"
        } else {
            "Search provider is temporarily unavailable (HTTP 503)"
        };
        return Err(FetchError {
            message: message.into(),
            stop_batch: true,
            provider_stop: Some(ProviderStop {
                http_status: response.status,
                pause: Some(ProviderPause {
                    http_status: response.status,
                    retry_at: retry_deadline(response.retry_after, now),
                    from_retry_after: response.retry_after.is_some(),
                }),
            }),
        });
    }
    if matches!(response.status, 401 | 403) {
        return Err(FetchError {
            message: format!("Provider refused the search (HTTP {}). JSON search may be disabled or access restricted. Check the provider configuration or choose another provider.", response.status),
            stop_batch: true,
            provider_stop: Some(ProviderStop {
                http_status: response.status,
                pause: None,
            }),
        });
    }
    if !(200..300).contains(&response.status) {
        return Err(FetchError::from(format!(
            "Search provider returned HTTP {}",
            response.status
        )));
    }
    String::from_utf8(response.body)
        .map_err(|_| FetchError::from("Provider returned non-UTF-8 output".to_owned()))
}

#[cfg(test)]
pub(crate) fn parse(payload: &str) -> Result<Value, String> {
    parse_excluding(payload, &std::collections::HashSet::new())
}

fn merge_result_provenance(
    entry: &mut Value,
    title: &str,
    title_missing: bool,
    snippet: &str,
    engines: &[String],
    engines_limited: bool,
    date: &str,
) {
    if entry["title_missing"] == true && !title_missing {
        entry["title"] = json!(title);
        entry["title_missing"] = json!(false);
    }
    if entry
        .get("snippet")
        .and_then(Value::as_str)
        .is_some_and(|current| current.trim().is_empty())
        && !snippet.trim().is_empty()
    {
        entry["snippet"] = json!(snippet);
    }
    let mut truncated = engines_limited || entry["engines_limited"] == true;
    if let Some(existing) = entry["engines"].as_array_mut() {
        for engine in engines {
            if !existing
                .iter()
                .any(|item| item.as_str() == Some(engine.as_str()))
            {
                if existing.len() < 8 {
                    existing.push(json!(engine));
                } else {
                    truncated = true;
                }
            }
        }
    }
    entry["engines_limited"] = json!(truncated);
    let previous_date = entry["published_date"].as_str().unwrap_or("");
    if previous_date.is_empty() && !date.is_empty() {
        entry["published_date"] = json!(date);
    } else if !date.is_empty() && date != previous_date {
        if let Some(dates) = entry["alternative_published_dates"].as_array_mut() {
            if !dates.iter().any(|item| item.as_str() == Some(date)) {
                if dates.len() < 4 {
                    dates.push(json!(date));
                } else {
                    entry["dates_limited"] = json!(true);
                }
            }
        }
    }
}

/// Parses the supplied JSON result payload and applies the excluded-URL set. Does not perform a
/// fetch.
/// # Errors
/// Rejects HTML, invalid JSON or unsupported result shape.
pub(crate) fn parse_excluding(
    payload: &str,
    excluded: &std::collections::HashSet<String>,
) -> Result<Value, String> {
    let prefix: String = payload
        .trim_start_matches('\u{feff}')
        .trim_start()
        .chars()
        .take(32)
        .collect::<String>()
        .to_ascii_lowercase();
    if prefix.starts_with("<!doctype html") || prefix.starts_with("<html") {
        return Err("Provider returned an HTML page instead of JSON; check whether its JSON search API is enabled or choose another provider".into());
    }
    let data: Value =
        serde_json::from_str(payload).map_err(|_| "Provider returned invalid JSON")?;
    parse_result_set(&data, excluded)
}

fn parse_result_set(
    data: &Value,
    excluded: &std::collections::HashSet<String>,
) -> Result<Value, String> {
    let results = data
        .get("results")
        .and_then(Value::as_array)
        .ok_or("Provider returned no results array")?;
    let mut links: Vec<Value> = Vec::new();
    let mut repeated: Vec<Value> = Vec::new();
    enum ResultSlot {
        Candidate(usize),
        Repeated(usize),
        Omitted,
    }
    let mut seen = HashMap::new();
    let mut remaining = SEARCH_PAGE_BYTES;
    let examined = results.len();
    let mut previously_seen = 0;
    let mut within_page_duplicates = 0usize;
    let mut result_limit_omitted = 0usize;
    let mut advertisements_omitted = 0usize;
    // The network caps the response at 2 MiB. Scan it completely: earlier
    // repeated or rejected entries can precede the first useful posting.
    for item in results {
        let explicitly_advertised = item["is_ad"] == true
            || item["type"].as_str().is_some_and(|kind| {
                matches!(
                    kind.trim().to_ascii_lowercase().as_str(),
                    "ad" | "advertisement"
                )
            });
        if explicitly_advertised {
            advertisements_omitted += 1;
            continue;
        }
        // The provider's generic marker can mean a sponsored listing or visa
        // sponsorship. Retain it as ambiguous evidence rather than dropping it.
        let sponsored_marker = item["sponsored"] == true
            || item["type"]
                .as_str()
                .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("sponsored"));
        let Some(raw) = item.get("url").and_then(Value::as_str) else {
            continue;
        };
        if raw.len() > 2048 {
            continue;
        }
        let Ok(url) = Url::parse(raw) else { continue };
        if url.scheme() != "https"
            || !url.username().is_empty()
            || url.password().is_some()
            || !waypoint_connectors::is_public_host_url(url.as_str())
        {
            continue;
        }
        let cleaned_title: String = item
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .chars()
            .filter_map(|c| {
                if c.is_control() && c.is_whitespace() {
                    Some(' ')
                } else if c.is_control() {
                    None
                } else {
                    Some(c)
                }
            })
            .take(200)
            .collect();
        let cleaned_title = cleaned_title
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let title_missing = cleaned_title.trim().is_empty();
        let title = if title_missing {
            format!(
                "Untitled result from {}",
                url.host_str().unwrap_or("unknown host")
            )
        } else {
            cleaned_title
        };
        let snippet: String = item
            .get("content")
            .and_then(Value::as_str)
            .unwrap_or("")
            .replace("\r\n", "\n")
            .chars()
            .filter_map(|c| match c {
                '\n' => Some('\n'),
                _ if c.is_control() && c.is_whitespace() => Some(' '),
                _ if c.is_control() => None,
                _ => Some(c),
            })
            .take(1000)
            .collect();
        let mut engines = Vec::new();
        let mut engines_limited = false;
        if let Some(values) = item.get("engines").and_then(Value::as_array) {
            engines_limited = values.len() > 32;
            for value in values.iter().take(32).filter_map(Value::as_str) {
                let cleaned: String = value.chars().filter(|c| !c.is_control()).take(80).collect();
                let cleaned = cleaned.trim().to_owned();
                if !cleaned.is_empty() && !engines.contains(&cleaned) {
                    if engines.len() < 8 {
                        engines.push(cleaned);
                    } else {
                        engines_limited = true;
                    }
                }
            }
        }
        if let Some(value) = item.get("engine").and_then(Value::as_str) {
            let cleaned: String = value.chars().filter(|c| !c.is_control()).take(80).collect();
            let cleaned = cleaned.trim();
            if !cleaned.is_empty() && !engines.iter().any(|engine| engine == cleaned) {
                if engines.len() < 8 {
                    engines.push(cleaned.to_owned());
                } else {
                    engines_limited = true;
                }
            }
        }
        let published_date: String = item
            .get("publishedDate")
            .and_then(Value::as_str)
            .unwrap_or("")
            .chars()
            .filter(|c| !c.is_control())
            .take(80)
            .collect();
        let indexed_date: String = item
            .get("indexedDate")
            .and_then(Value::as_str)
            .unwrap_or("")
            .chars()
            .filter(|c| !c.is_control())
            .take(80)
            .collect();
        let slot = match seen.entry(url.to_string()) {
            Entry::Vacant(slot) => slot,
            Entry::Occupied(slot) => {
                within_page_duplicates += 1;
                let earlier = match *slot.get() {
                    ResultSlot::Candidate(index) => links.get_mut(index),
                    ResultSlot::Repeated(index) => repeated.get_mut(index),
                    ResultSlot::Omitted => None,
                };
                if let Some(earlier) = earlier {
                    if sponsored_marker {
                        earlier["provider_sponsored_marker"] = json!(true);
                    }
                    merge_result_provenance(
                        earlier,
                        &title,
                        title_missing,
                        &snippet,
                        &engines,
                        engines_limited,
                        published_date.trim(),
                    );
                    if earlier["indexed_date"] == "" && !indexed_date.trim().is_empty() {
                        earlier["indexed_date"] = json!(indexed_date.trim());
                    } else if !indexed_date.trim().is_empty()
                        && earlier["indexed_date"].as_str() != Some(indexed_date.trim())
                    {
                        let dates = earlier["alternative_indexed_dates"]
                            .as_array_mut()
                            .expect("search result index dates");
                        if !dates
                            .iter()
                            .any(|date| date.as_str() == Some(indexed_date.trim()))
                        {
                            if dates.len() < 4 {
                                dates.push(json!(indexed_date.trim()));
                            } else {
                                earlier["dates_limited"] = json!(true);
                            }
                        }
                    }
                }
                continue;
            }
        };
        let candidate = json!({"url":url.as_str(),"title":title,"title_missing":title_missing,"snippet":snippet,"engines":engines,"engines_limited":engines_limited,"provider_sponsored_marker":sponsored_marker,"published_date":published_date.trim(),"indexed_date":indexed_date.trim(),"alternative_published_dates":[],"alternative_indexed_dates":[],"dates_limited":false});
        if excluded.contains(url.as_str()) {
            previously_seen += 1;
            if repeated.len() < 10 {
                slot.insert(ResultSlot::Repeated(repeated.len()));
                repeated.push(candidate);
            } else {
                slot.insert(ResultSlot::Omitted);
            }
            continue;
        }
        let size = candidate.to_string().len() + 1;
        if size <= remaining {
            remaining -= size;
            slot.insert(ResultSlot::Candidate(links.len()));
            links.push(candidate);
        } else {
            slot.insert(ResultSlot::Omitted);
            result_limit_omitted += 1;
        }
    }
    // Merging another engine's report can add information to an admitted row.
    // Account for the final size of the retained rows before handing them off.
    if within_page_duplicates > 0 {
        let mut remaining = SEARCH_PAGE_BYTES;
        links.retain(|candidate| {
            let size = candidate.to_string().len() + 1;
            if size > remaining {
                result_limit_omitted += 1;
                return false;
            }
            remaining -= size;
            true
        });
    }
    let unavailable = data.get("unresponsive_engines").and_then(Value::as_array);
    let mut unavailable_names = Vec::new();
    if let Some(entries) = unavailable {
        // Provider output is untrusted. Keep only bounded labels, not error
        // messages or URLs, and report when the list was not fully named.
        for entry in entries.iter().take(50) {
            let raw = entry
                .as_str()
                .or_else(|| {
                    entry
                        .as_array()
                        .and_then(|a| a.first())
                        .and_then(Value::as_str)
                })
                .or_else(|| entry.get("engine").and_then(Value::as_str));
            if let Some(raw) = raw {
                let name: String = raw.chars().filter(|c| !c.is_control()).take(80).collect();
                let name = name.trim();
                if !name.is_empty()
                    && !unavailable_names.iter().any(|prior: &String| prior == name)
                    && unavailable_names.len() < 8
                {
                    unavailable_names.push(name.to_owned());
                }
            }
        }
    }
    Ok(
        json!({"results":links,"results_examined":examined,"results_reported":results.len(),"unresponsive_engines":unavailable.map(Vec::len),"unresponsive_engine_names":unavailable_names,"limited":result_limit_omitted > 0,"result_limit_omitted":result_limit_omitted,"advertisements_omitted":advertisements_omitted,"results_rejected":examined-links.len()-previously_seen-within_page_duplicates-result_limit_omitted-advertisements_omitted,"within_page_duplicates":within_page_duplicates,"previously_seen":previously_seen,"repeated_references":repeated,"repeated_references_omitted":previously_seen-repeated.len()}),
    )
}

#[cfg(test)]
pub fn start(id: String, instance: String, query: String) -> Result<(), String> {
    let admission = Admission::new(&instance, &query, false, None)?;
    start_with_freshness(None, id, admission)?;
    Ok(())
}

/// Starts the original `admission` using `ws` for provider pause persistence.
/// A stable deferred request retains its pause without evicting real results.
/// # Errors
/// Rejects an occupied worker, invalid provider or unavailable workspace.
pub(crate) fn start_with_freshness(
    ws: Option<&Workspace>,
    id: String,
    admission: Admission,
) -> Result<SearchStart, RequestError> {
    if crate::web_search_batch::busy() {
        return Err("A batch web search is active".into());
    }
    let url = request_url_with_freshness(
        &admission.provider,
        &admission.query,
        admission.prefer_fresh,
    )?;
    let mut state = STATE.lock().map_err(|_| "Web search unavailable")?;
    if state.active.is_some() {
        return Err("A web search is running or awaiting its result".into());
    }
    if let Some(pause) = provider_pause(ws, &url)? {
        if id.starts_with(ADMISSION_PREFIX) {
            state.deferred = Some(Deferred {
                id,
                admission,
                pause,
            });
        }
        return Ok(SearchStart::Deferred(pause));
    }
    let writer = ws
        .map(|ws| ws.web_search_writer(&id))
        .transpose()
        .map_err(|error| RequestError::workspace("Could not open the search workspace", error))?
        .flatten();
    let (tx, rx) = mpsc::channel();
    let worker = std::thread::Builder::new()
        .name("quick-web-search".into())
        .spawn(move || {
            let result = std::panic::catch_unwind(|| {
                fetch(&url).and_then(|body| {
                    parse_provider(&body, &url, &std::collections::HashSet::new())
                        .map_err(FetchError::unusable_response)
                })
            })
            .unwrap_or_else(|_| {
                Err(FetchError::unusable_response("Web search stopped unexpectedly".into()))
            });
            let terminal = match result {
                Ok(data) => json!({"status":"complete","data":data}),
                Err(error) => {
                    let mut terminal =
                        json!({"status":"failed","error":error.message,"provider_stop":error.provider_stop});
                    if let Err(storage_error) = save_provider_pause(writer.as_ref(), &url, error.provider_stop.as_ref()) {
                        terminal["provider_pause_storage_error"] = json!(storage_error);
                    }
                    terminal
                }
            };
            let _ = tx.send(terminal);
        })
        .map_err(|error| format!("Could not start web search worker: {error}"))?;
    state.active = Some(Task {
        id,
        admission,
        rx,
        worker,
    });
    Ok(SearchStart::Started {
        checkpoint_saved: None,
    })
}

/// Returns whether a search task is active; unavailable task state is conservatively busy.
pub fn busy() -> bool {
    STATE
        .lock()
        .map(|state| state.active.is_some())
        .unwrap_or(true)
}

/// Returns an active or unread result with its original request scope.
pub(crate) fn pending_receipt() -> Result<Value, String> {
    let state = STATE.lock().map_err(|_| "Web search unavailable")?;
    let receipt = |id: &str, admission: &Admission| {
        if id.starts_with(ADMISSION_PREFIX) {
            admission.receipt(id)
        } else {
            json!({"task_id":id})
        }
    };
    Ok(state
        .active
        .as_ref()
        .map(|task| receipt(&task.id, &task.admission))
        .or_else(|| {
            state
                .completed
                .as_ref()
                .filter(|task| task.awaiting_client)
                .map(|task| receipt(&task.id, &task.admission))
        })
        .unwrap_or_else(|| json!({"task_id":null})))
}

#[cfg(test)]
pub fn pending() -> Result<Option<String>, String> {
    Ok(pending_receipt()?["task_id"].as_str().map(str::to_owned))
}

/// Collects the named task only after checking its original admission.
/// # Errors
/// Refuses a missing or mismatched task before consuming its result.
pub(crate) fn poll_scoped(id: &str, scope: Option<&Admission>) -> Result<Value, String> {
    poll_task(id, true, scope)
}

#[cfg(test)]
pub fn poll(id: &str) -> Result<Value, String> {
    poll_scoped(id, None)
}

fn poll_task(id: &str, client: bool, scope: Option<&Admission>) -> Result<Value, String> {
    let mut state = STATE.lock().map_err(|_| "Web search unavailable")?;
    let matches = |admission: &Admission| -> Result<(), String> {
        if scope.is_some_and(|scope| scope != admission) {
            Err("Web search belongs to a different query or provider".into())
        } else {
            Ok(())
        }
    };
    let Some(task) = state.active.as_ref().filter(|task| task.id == id) else {
        if let Some(entry) = state.completed.as_mut().filter(|entry| entry.id == id) {
            matches(&entry.admission)?;
            entry.awaiting_client &= !client;
            return Ok(entry.admission.scoped_result(id, entry.result.clone()));
        }
        if let Some(entry) = state.deferred.as_ref().filter(|entry| entry.id == id) {
            matches(&entry.admission)?;
            return Ok(entry.admission.scoped_result(
                id,
                SearchStart::Deferred(entry.pause).response(id.to_owned()),
            ));
        }
        return Err("Web search not found".into());
    };
    matches(&task.admission)?;
    let mut result = match task.rx.try_recv() {
        Ok(result) => result,
        Err(mpsc::TryRecvError::Empty) => {
            return Ok(task
                .admission
                .scoped_result(id, json!({"status":"running"})))
        }
        Err(mpsc::TryRecvError::Disconnected) => {
            json!({"status":"failed","error":"Web search stopped unexpectedly"})
        }
    };
    let task = state.active.take().expect("matched quick search task");
    if task.worker.join().is_err() {
        result = json!({"status":"failed","error":"Web search stopped unexpectedly"});
    }
    let scoped = task.admission.scoped_result(id, result.clone());
    state.completed = Some(Completed {
        id: task.id,
        admission: task.admission,
        result,
        awaiting_client: !client,
    });
    Ok(scoped)
}

/// Collects a finished active search into its retained outcome without acknowledging the result.
/// Does nothing while the worker is still running.
/// # Errors
/// Reports unavailable task or result state.
pub fn collect_background() -> Result<(), String> {
    let id = STATE
        .lock()
        .map_err(|_| "Web search unavailable")?
        .active
        .as_ref()
        .filter(|task| task.worker.is_finished())
        .map(|task| task.id.clone());
    if let Some(id) = id {
        poll_task(&id, false, None)?;
    }
    Ok(())
}

/// Takes the active search task, drops its result receiver and joins the worker. Does not start a
/// new search.
/// # Errors
/// Reports unavailable state or worker panic.
pub fn shutdown() -> Result<(), String> {
    let task = STATE
        .lock()
        .map_err(|_| "Web search unavailable")?
        .active
        .take();
    if let Some(task) = task {
        drop(task.rx);
        task.worker
            .join()
            .map_err(|_| "Web search stopped unexpectedly")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scheduling_distinguishes_overload_rate_limits_and_access_refusal() {
        let now = UNIX_EPOCH + std::time::Duration::from_millis(100_500);
        let stop = |status, hint| {
            classify_response(
                HttpResponse {
                    status,
                    body: Vec::new(),
                    retry_after: hint,
                },
                now,
            )
            .unwrap_err()
            .provider_stop
            .unwrap()
        };
        assert_eq!(
            stop(429, Some(RetryAfter::DelaySeconds(20))).pause.unwrap(),
            ProviderPause {
                http_status: 429,
                retry_at: 121,
                from_retry_after: true
            }
        );
        assert_eq!(
            stop(
                503,
                Some(RetryAfter::Date(
                    UNIX_EPOCH + std::time::Duration::from_secs(240)
                ))
            )
            .pause
            .unwrap()
            .retry_at,
            240
        );
        let fallback = stop(503, None).pause.unwrap();
        assert!(!fallback.from_retry_after);
        assert_eq!(fallback.retry_at, 101 + DEFAULT_RETRY_DELAY_SECONDS as i64);
        assert!(stop(403, Some(RetryAfter::DelaySeconds(20)))
            .pause
            .is_none());
        assert_eq!(
            retry_deadline(Some(RetryAfter::DelaySeconds(u64::MAX)), now),
            i64::MAX
        );
        assert_eq!(retry_deadline(Some(RetryAfter::DelaySeconds(0)), now), 100);
    }

    #[test]
    fn provider_identity_ignores_search_paths_and_queries_and_preserves_independent_ports() {
        let key = |url| provider_key(&Url::parse(url).unwrap());
        assert_eq!(
            key("https://Example.org/search?q=one"),
            key("https://example.org:443/other?q=two")
        );
        assert_ne!(
            key("http://127.0.0.1:12345/"),
            key("http://127.0.0.1:12346/")
        );
    }
    #[test]
    fn explicitly_labelled_ads_are_counted_without_hiding_organic_results() {
        let data = json!({"results":[
            {"url":"https://example.org/job","title":"Sponsored","type":" Ad "},
            {"url":"https://example.org/job","title":"Role"},
            {"url":"https://example.org/ad2","title":"Ad","is_ad":true},
            {"url":"https://example.org/sponsorship","title":"Role","sponsored":true},
            {"url":"https://example.org/sponsorship2","title":"Role","type":"sponsored"},
            {"url":"https://example.org/research","title":"Sponsored research role"},
            {"url":"http://example.org/no","title":"Unsupported"}
        ]});
        let result = parse_excluding(&data.to_string(), &Default::default()).unwrap();
        assert_eq!(result["advertisements_omitted"], 2);
        assert_eq!(result["results_rejected"], 1);
        assert_eq!(result["results"].as_array().unwrap().len(), 4);
        assert_eq!(result["results"][0]["title"], "Role");
        assert_eq!(result["results"][1]["provider_sponsored_marker"], true);
        assert_eq!(result["results"][2]["provider_sponsored_marker"], true);
        assert_eq!(result["results"][3]["provider_sponsored_marker"], false);
    }
    #[test]
    fn local_openserp_search_preserves_limits_and_excludes_ads() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let worker = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0; 4096];
            let size = stream.read(&mut request).unwrap();
            let request = String::from_utf8_lossy(&request[..size]);
            assert!(request.starts_with("GET /mega/search?"), "{request}");
            assert!(request.contains("start=10"), "{request}");
            let body = json!({"meta":{"engines_failed":["bing"]},"results":[
                {"type":"organic","url":"https://example.org/job","title":"Engineer","snippet":"Fictional role","engine":"google"},
                {"type":"ad","url":"https://example.org/ad","title":"Advertisement"},
                {"url":"https://example.org/unknown","title":"Untyped"}
            ]}).to_string();
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        });
        let base = format!("http://127.0.0.1:{}/mega/", addr.port());
        assert!(request_url(&base, "fictional role")
            .unwrap_err()
            .contains("no search engines approved"));
        let fixture_policy = waypoint_policy::PermissionRegistry::from_json(r#"[{"source":"openserp_google","discover":"allowed_public","read":"forbidden","prefill":"forbidden","upload":"forbidden","submit":"forbidden","confirm":"forbidden"}]"#).unwrap();
        let base = Url::parse(&base).unwrap();
        let url = page_url(
            &openserp_request(&base, "fictional role", &fixture_policy).unwrap(),
            2,
        );
        let pairs: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
        assert_eq!(pairs["text"], "fictional role");
        assert_eq!(pairs["mode"], "fast");
        assert_eq!(pairs["limit"], "10");
        assert_eq!(pairs["engines"], "google");
        let body = fetch(&url).map_err(|e| e.message).unwrap();
        worker.join().unwrap();
        let result = parse_provider(&body, &url, &Default::default()).unwrap();
        assert_eq!(result["provider"], "local_openserp");
        assert_eq!(result["non_organic_omitted"], 2);
        assert_eq!(result["results_reported"], 1);
        assert_eq!(result["results"][0]["url"], "https://example.org/job");
        assert_eq!(result["results"][0]["engines"], json!(["google"]));
        assert_eq!(result["unresponsive_engines"], 1);
        assert_eq!(result["unresponsive_engine_names"], json!(["bing"]));
        assert!(parse_provider(&json!({"results":[{"type":"organic","engine":"bing","url":"https://example.org/job"}]}).to_string(), &url, &Default::default()).is_err());
        assert!(parse_provider(
            &json!({"results":[{"type":"organic","url":"https://example.org/job"}]}).to_string(),
            &url,
            &Default::default()
        )
        .is_err());
        assert!(parse_provider(
            &json!({"meta":{"engines_failed":["google"]},"results":[]}).to_string(),
            &url,
            &Default::default()
        )
        .is_err());
        assert!(parse_provider(
            &json!({"meta":{"engines_failed":"broken"},"results":[]}).to_string(),
            &url,
            &Default::default()
        )
        .is_err());
        assert!(!is_local_openserp_request(
            &request_url("https://example.org/mega/", "role").unwrap()
        ));
    }

    #[test]
    fn search_text_preserves_word_boundaries_when_controls_are_removed() {
        let payload = json!({"results":[
            {"url":"https://example.org/job","title":" Senior\nStaff\tEngineer\r\n Berlin ","content":"Build\tplatforms\r\nacross teams\u{0000}"},
            {"url":"https://example.org/empty","title":"\n\t"}
        ]}).to_string();
        let result = parse(&payload).unwrap();
        assert_eq!(
            result["results"][0]["title"],
            "Senior Staff Engineer Berlin"
        );
        assert_eq!(
            result["results"][0]["snippet"],
            "Build platforms\nacross teams"
        );
        assert_eq!(result["results"][1]["title_missing"], true);
    }
    #[test]
    fn forbidden_provider_stops_batch_and_explains_possible_configuration() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let worker = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0; 4096];
            let _ = stream.read(&mut request);
            stream
                .write_all(
                    b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .unwrap();
        });
        let url = request_url(
            &format!("http://127.0.0.1:{}/", addr.port()),
            "fictional role",
        )
        .unwrap();
        let error = fetch(&url).expect_err("403 must be reported");
        worker.join().unwrap();
        assert!(error.stop_batch);
        assert!(error.message.contains("JSON search may be disabled"));
        assert!(error.message.contains("access restricted"));
    }
    #[test]
    #[ignore = "requires live Wiby network access"]
    fn live_wiby_search_returns_unverified_candidates() {
        for query in [
            "software engineer jobs",
            "laboratory scientist vacancies",
            "electrical engineer jobs switzerland",
        ] {
            let url = request_url("https://wiby.me/", query).unwrap();
            let payload = fetch(&url).map_err(|error| error.message).unwrap();
            let result = parse_provider(&payload, &url, &std::collections::HashSet::new()).unwrap();
            assert_eq!(result["provider"], "wiby");
            let results = result["results"].as_array().unwrap();
            let titles_mentioning_jobs = results
                .iter()
                .filter(|item| {
                    item["title"].as_str().is_some_and(|title| {
                        let title = title.to_ascii_lowercase();
                        ["job", "career", "vacanc", "hiring"]
                            .iter()
                            .any(|word| title.contains(word))
                    })
                })
                .count();
            println!("query={query:?}: provider results={}, usable https candidates={}, titles mentioning jobs={titles_mentioning_jobs}", result["results_reported"], results.len());
        }
    }
    #[test]
    fn wiby_search_normalizes_results_and_uses_its_page_parameter() {
        let url = request_url("https://wiby.me/", "software engineer jobs").unwrap();
        assert_eq!(url.path(), "/json/");
        assert_eq!(page_parameter(&url), "p");
        let raw = json!([
            {"URL":"https://example.org/careers", "Title":"Engineer&#39;s &amp; Analyst", "Snippet":"Apply &lt;here&gt;"},
            {"URL":"http://example.org/old", "Title":"Untrusted HTTP"},
            {"URL":"https://127.0.0.1/private", "Title":"Private host"}
        ]).to_string();
        let result = parse_provider(&raw, &url, &std::collections::HashSet::new()).unwrap();
        assert_eq!(result["provider"], "wiby");
        assert_eq!(result["results"].as_array().unwrap().len(), 1);
        assert_eq!(result["results_rejected"], 2);
        assert_eq!(result["results"][0]["engines"][0], "Wiby");
        assert_eq!(result["results"][0]["title"], "Engineer's & Analyst");
        assert_eq!(result["results"][0]["snippet"], "Apply <here>");
        assert!(parse_provider("{}", &url, &std::collections::HashSet::new()).is_err());
        assert_eq!(
            page_parameter(&request_url("https://example.org/", "role").unwrap()),
            "pageno"
        );
    }

    #[test]
    fn freshness_preference_is_free_serp_only_and_retained_in_page_result() {
        let url = request_url_with_freshness("https://freeserp.ai/", "engineer", true).unwrap();
        assert!(url
            .query_pairs()
            .any(|(name, value)| name == "fresh" && value == "1"));
        let result = parse_provider(
            &json!({"ok":true,"index":"web","results":[]}).to_string(),
            &url,
            &Default::default(),
        )
        .unwrap();
        assert_eq!(result["freshness_preferred"], true);
        let page = page_url(&url, 2);
        assert!(page
            .query_pairs()
            .any(|(key, value)| key == "fresh" && value == "1"));
        let default_url =
            request_url_with_freshness("https://freeserp.ai/", "engineer", false).unwrap();
        let default_result = parse_provider(
            &json!({"ok":true,"index":"web","results":[]}).to_string(),
            &default_url,
            &Default::default(),
        )
        .unwrap();
        assert_eq!(default_result["freshness_preferred"], false);
        assert!(request_url_with_freshness("https://wiby.me/", "engineer", true).is_err());
        assert!(request_url_with_freshness("https://example.org/", "engineer", true).is_err());
        assert!(
            !request_url_with_freshness("https://freeserp.ai/", "engineer", false)
                .unwrap()
                .query_pairs()
                .any(|(name, _)| name == "fresh")
        );
    }

    #[test]
    fn freeserp_uses_web_index_offsets_and_rejects_fallback() {
        let url = request_url("https://freeserp.ai/", "fictional engineer").unwrap();
        assert_eq!(url.path(), "/api.php");
        let pairs: std::collections::HashMap<_, _> =
            page_url(&url, 5).query_pairs().into_owned().collect();
        assert_eq!(pairs.get("index").map(String::as_str), Some("web"));
        assert_eq!(pairs.get("from").map(String::as_str), Some("40"));
        let payload = json!({"ok":true,"index":"web","results":[{"url":"https://example.org/job","title":"Fictional role","snippet":"A role","published_at":"2026-10-01","crawled_at":"2026-10-03"}]}).to_string();
        let result = parse_provider(&payload, &url, &Default::default()).unwrap();
        assert_eq!(result["provider"], "freeserp");
        assert_eq!(result["results"][0]["published_date"], "2026-10-01");
        assert_eq!(result["results"][0]["indexed_date"], "2026-10-03");
        let labelled = json!({"ok":true,"index":"web","results":[{"url":"https://example.org/ad","type":"ad"},{"url":"https://example.org/job","title":"Role"}]}).to_string();
        let result = parse_provider(&labelled, &url, &Default::default()).unwrap();
        assert_eq!(result["advertisements_omitted"], 1);
        assert_eq!(result["results"].as_array().unwrap().len(), 1);
        for payload in [
            json!({"ok":true,"index":"sites","results":[]}),
            json!({"ok":true,"index":"web","engine_fallback":true,"results":[]}),
            json!({"ok":false,"index":"web","results":[]}),
        ] {
            assert!(parse_provider(&payload.to_string(), &url, &Default::default()).is_err());
        }
        assert_eq!(
            request_url("https://freeserp.ai.example/", "role")
                .unwrap()
                .path(),
            "/search"
        );
    }

    #[test]
    #[ignore = "requires live FreeSerp network access"]
    fn live_freesp_search_returns_unverified_candidates() {
        let url = request_url("https://freeserp.ai/", "microscopy technician careers").unwrap();
        let body = fetch(&url).map_err(|error| error.message).unwrap();
        let parsed = parse_provider(&body, &url, &Default::default()).unwrap();
        assert_eq!(parsed["provider"], "freeserp");
        assert!(parsed["results"].is_array());
    }
    #[test]
    fn html_provider_response_reports_actionable_failure_without_page_contents() {
        let error = parse(" \n<!DOCTYPE html><html><body>private provider response</body></html>")
            .unwrap_err();
        assert!(error.contains("HTML page instead of JSON"));
        assert!(!error.contains("private provider response"));
        assert_eq!(
            parse("not json").unwrap_err(),
            "Provider returned invalid JSON"
        );
    }
    #[test]
    fn query_and_results_are_bounded_and_untrusted_urls_rejected() {
        let url = request_url("http://127.0.0.1:8080/", "\"engineer\" remote").unwrap();
        assert_eq!(url.path(), "/search");
        assert!(url.as_str().contains("format=json"));
        assert!(request_url("http://192.168.1.2:8080/", "engineer").is_err());
        assert!(request_url("https://user:secret@example.org/", "engineer").is_err());
        let data=parse(&json!({"results":[{"title":"Role","url":"https://example.org/job","content":"Fictional"},{"title":"private","url":"https://127.0.0.1/job"},{"title":"duplicate","url":"https://example.org/job"}]}).to_string()).unwrap();
        assert_eq!(data["results"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn result_coverage_distinguishes_rejected_and_repeated_entries() {
        let payload = json!({"results":[
            {"url":"https://example.org/new","title":"Role"},
            {"url":"https://example.org/new","title":"Duplicate"},
            {"url":"https://example.org/previous","title":"Earlier"},
            {"url":"http://example.org/job","title":"Insecure"},
            {"url":"https://example.org/no-title"},
            {"title":"Missing URL"}
        ]})
        .to_string();
        let excluded = ["https://example.org/previous".to_owned()]
            .into_iter()
            .collect();
        let result = parse_excluding(&payload, &excluded).unwrap();
        assert_eq!(result["results_examined"], 6);
        assert_eq!(result["results"].as_array().unwrap().len(), 2);
        assert_eq!(result["results"][1]["title_missing"], true);
        assert_eq!(
            result["results"][1]["title"],
            "Untitled result from example.org"
        );
        assert_eq!(result["within_page_duplicates"], 1);
        assert_eq!(result["previously_seen"], 1);
        assert_eq!(result["results_rejected"], 2);
    }

    #[test]
    fn provider_engine_failures_retain_bounded_names_without_error_messages() {
        let data = parse(&json!({"results":[],"unresponsive_engines":[["engine-one","private detail"], ["engine-one","duplicate"], {"engine":"engine\ntwo"}, [42,"invalid"], "engine-three"]}).to_string()).unwrap();
        assert_eq!(data["unresponsive_engines"], 5);
        assert_eq!(
            data["unresponsive_engine_names"],
            json!(["engine-one", "enginetwo", "engine-three"])
        );
        assert!(!data.to_string().contains("private detail"));
        let failures: Vec<Value> = (0..12)
            .map(|i| json!([format!("engine-{i}"), "error"]))
            .collect();
        let limited =
            parse(&json!({"results":[],"unresponsive_engines":failures}).to_string()).unwrap();
        assert_eq!(limited["unresponsive_engines"], 12);
        assert_eq!(
            limited["unresponsive_engine_names"]
                .as_array()
                .unwrap()
                .len(),
            8
        );
        assert_eq!(
            parse(&json!({"results":[]}).to_string()).unwrap()["unresponsive_engines"],
            Value::Null
        );
    }

    #[test]
    fn provider_metadata_is_optional_bounded_and_cleaned() {
        let data = parse(&json!({"results":[
            {"title":"Role", "url":"https://example.org/one", "engines":["search\nengine", "search\nengine", 4], "engine":"another", "publishedDate":"2026-10-28\n"},
            {"title":"Other", "url":"https://example.org/two", "engine":"fallback", "publishedDate":null},
            {"title":"Plain", "url":"https://example.org/three"}
        ]}).to_string()).unwrap();
        assert_eq!(
            data["results"][0]["engines"],
            json!(["searchengine", "another"])
        );
        assert_eq!(data["results"][0]["published_date"], "2026-10-28");
        assert_eq!(data["results"][1]["engines"], json!(["fallback"]));
        assert_eq!(data["results"][2]["engines"], json!([]));
        assert_eq!(data["results"][2]["published_date"], "");
        assert!(data["unresponsive_engines"].is_null());
        assert_eq!(data["results_reported"], 3);
        let healthy = parse(&json!({"results":[],"unresponsive_engines":[]}).to_string()).unwrap();
        assert_eq!(healthy["unresponsive_engines"], 0);
        let degraded =
            parse(&json!({"results":[],"unresponsive_engines":[["engine","timeout"]]}).to_string())
                .unwrap();
        assert_eq!(degraded["unresponsive_engines"], 1);
        let engines: Vec<String> = (0..10).map(|i| format!("{i}{}", "x".repeat(100))).collect();
        let long = parse(&json!({"results":[{"title":"Role", "url":"https://example.org/long", "engines":engines, "publishedDate":"x".repeat(100)}]}).to_string()).unwrap();
        let engines = long["results"][0]["engines"].as_array().unwrap();
        assert_eq!(engines.len(), 8);
        assert_eq!(engines[0].as_str().unwrap().chars().count(), 80);
        let full = parse(&json!({"results":[{"url":"https://example.org/full", "engines":["a","b","c","d","e","f","g","h"],"engine":"i"}]}).to_string()).unwrap();
        assert_eq!(full["results"][0]["engines"].as_array().unwrap().len(), 8);
        assert_eq!(full["results"][0]["engines_limited"], true);
        assert_eq!(
            long["results"][0]["published_date"]
                .as_str()
                .unwrap()
                .chars()
                .count(),
            80
        );
    }

    #[test]
    fn result_limits_and_duplicate_validation_reflect_actual_work() {
        let duplicate = parse(
            &json!({"results":[
                {"title":"\u{0001}", "url":"https://example.org/job"},
                {"title":"Fictional role", "url":"https://example.org/job"}
            ]})
            .to_string(),
        )
        .unwrap();
        assert_eq!(duplicate["results"][0]["title"], "Fictional role");
        assert_eq!(duplicate["results"][0]["title_missing"], false);
        assert_eq!(duplicate["within_page_duplicates"], 1);
        assert_eq!(duplicate["results_examined"], 2);
        assert_eq!(duplicate["limited"], false);

        let valid: Vec<Value> = (0..100)
            .map(|i| json!({"title":"Role","url":format!("https://example.org/{i}")}))
            .collect();
        let complete_page = parse(&json!({"results":valid}).to_string()).unwrap();
        assert_eq!(complete_page["results"].as_array().unwrap().len(), 100);
        assert_eq!(complete_page["results_examined"], 100);
        assert_eq!(complete_page["limited"], false);

        let valid: Vec<Value> = (0..620)
            .map(|i| json!({"title":"Role","url":format!("https://example.org/{i}")}))
            .collect();
        let complete_page = parse(&json!({"results":valid}).to_string()).unwrap();
        assert_eq!(complete_page["results"].as_array().unwrap().len(), 620);
        assert_eq!(complete_page["results_examined"], 620);
        assert_eq!(complete_page["result_limit_omitted"], 0);
        assert_eq!(complete_page["results_rejected"], 0);
        assert_eq!(complete_page["limited"], false);

        let mut rows: Vec<Value> = (0..10_000)
            .map(|i| json!({"url":format!("https://example.org/{i}")}))
            .collect();
        rows.push(json!({"url":"https://example.org/0", "title":"Updated title", "engine":"second engine"}));
        rows.push(json!({"url":"https://example.org/9999"}));
        let provider_response = json!({"results":rows}).to_string();
        assert!(provider_response.len() < SEARCH_PAGE_BYTES);
        let after_cap = parse(&provider_response).unwrap();
        assert_eq!(after_cap["results"][0]["title"], "Updated title");
        assert_eq!(after_cap["results"][0]["engines"], json!(["second engine"]));
        let result_count = after_cap["results"].as_array().unwrap().len();
        assert!(result_count > 620 && result_count < 10_000);
        assert!(after_cap["results"].to_string().len() <= SEARCH_PAGE_BYTES + 1);
        assert_eq!(after_cap["result_limit_omitted"], 10_000 - result_count);
        assert_eq!(after_cap["within_page_duplicates"], 2);
        assert_eq!(after_cap["results_rejected"], 0);
        assert_eq!(after_cap["limited"], true);

        let invalid = vec![json!({"title":"No URL"}); 35];
        let complete = parse(&json!({"results":invalid}).to_string()).unwrap();
        assert_eq!(complete["results_examined"], 35);
        assert_eq!(complete["limited"], false);
        let mut rows = vec![json!({"title":"No URL"}); 501];
        rows.push(json!({"title":"Late role","url":"https://example.org/late"}));
        let complete = parse(&json!({"results":rows}).to_string()).unwrap();
        assert_eq!(complete["results_examined"], 502);
        assert_eq!(complete["results"][0]["url"], "https://example.org/late");
        assert_eq!(complete["results_rejected"], 501);
        assert_eq!(complete["limited"], false);
    }

    #[test]
    fn identical_urls_keep_bounded_engine_and_conflicting_date_evidence() {
        let rows = json!([
            {"url":"https://example.org/job", "title":"", "engines":["alpha"], "publishedDate":"2026-10-01"},
            {"url":"https://example.org/job", "title":"Fictional role", "content":"Fictional description", "sponsored":true, "engines":["alpha","beta","gamma","delta","epsilon","zeta","eta","theta","iota"], "publishedDate":"2026-10-02"},
            {"url":"https://example.org/job", "engines":["beta"], "publishedDate":"2026-10-02"}
        ]);
        let data = parse(&json!({"results":rows}).to_string()).unwrap();
        let item = &data["results"][0];
        assert_eq!(data["within_page_duplicates"], 2);
        assert_eq!(data["results_rejected"], 0);
        assert_eq!(item["title"], "Fictional role");
        assert_eq!(item["provider_sponsored_marker"], true);
        assert_eq!(item["snippet"], "Fictional description");
        assert_eq!(item["engines"].as_array().unwrap().len(), 8);
        assert_eq!(item["engines_limited"], true);
        assert_eq!(item["published_date"], "2026-10-01");
        assert_eq!(item["alternative_published_dates"], json!(["2026-10-02"]));
        let excluded = std::collections::HashSet::from(["https://example.org/job".to_owned()]);
        let repeated = parse_excluding(&json!({"results":rows}).to_string(), &excluded).unwrap();
        assert_eq!(repeated["previously_seen"], 1);
        assert_eq!(repeated["within_page_duplicates"], 2);
        assert_eq!(
            repeated["repeated_references"][0]["provider_sponsored_marker"],
            true
        );
        assert_eq!(
            repeated["repeated_references"][0]["title"],
            "Fictional role"
        );
        assert_eq!(
            repeated["repeated_references"][0]["snippet"],
            "Fictional description"
        );
        assert_eq!(
            repeated["repeated_references"][0]["alternative_published_dates"],
            json!(["2026-10-02"])
        );
        let many: Vec<_> = (1..=7).map(|day| json!({"url":"https://example.org/job","publishedDate":format!("2026-10-{day:02}")})).collect();
        let bounded = parse(&json!({"results":many}).to_string()).unwrap();
        assert_eq!(
            bounded["results"][0]["alternative_published_dates"]
                .as_array()
                .unwrap()
                .len(),
            4
        );
        assert_eq!(bounded["results"][0]["dates_limited"], true);
    }

    #[test]
    fn repeated_urls_keep_bounded_search_provenance_without_new_candidates() {
        let excluded: std::collections::HashSet<String> = (0..15)
            .map(|index| format!("https://example.org/job/{index}"))
            .collect();
        let rows: Vec<Value> = (0..15)
            .map(|index| {
                json!({
                    "title":format!("Fictional role {index}"),
                    "url":format!("https://example.org/job/{index}"),
                    "engines":["fictional engine"],
                    "publishedDate":"2026-10-30"
                })
            })
            .collect();
        let result = parse_excluding(&json!({"results":rows}).to_string(), &excluded).unwrap();
        assert_eq!(result["results"].as_array().unwrap().len(), 0);
        assert_eq!(result["previously_seen"], 15);
        assert_eq!(result["repeated_references"].as_array().unwrap().len(), 10);
        assert_eq!(result["repeated_references_omitted"], 5);
        assert_eq!(
            result["repeated_references"][0]["engines"],
            json!(["fictional engine"])
        );
        assert_eq!(
            result["repeated_references"][0]["url"],
            "https://example.org/job/0"
        );
    }

    #[test]
    fn repeated_index_dates_are_preserved_with_a_limit() {
        let rows = json!([
            {"url":"https://example.org/job", "indexedDate":"2026-10-01"},
            {"url":"https://example.org/job", "indexedDate":"2026-10-02"}
        ]);
        let data = parse(&json!({"results": rows}).to_string()).unwrap();
        assert_eq!(data["results"][0]["indexed_date"], "2026-10-01");
        assert_eq!(
            data["results"][0]["alternative_indexed_dates"],
            json!(["2026-10-02"])
        );
        assert_eq!(data["results"][0]["dates_limited"], false);
        let excluded = std::collections::HashSet::from(["https://example.org/job".to_owned()]);
        let repeated = parse_excluding(&json!({"results": rows}).to_string(), &excluded).unwrap();
        assert_eq!(
            repeated["repeated_references"][0]["alternative_indexed_dates"],
            json!(["2026-10-02"])
        );
        let same = json!({"results": [
            {"url":"https://example.org/job", "indexedDate":"2026-10-01"},
            {"url":"https://example.org/job", "indexedDate":"2026-10-01"}
        ]});
        assert_eq!(
            parse(&same.to_string()).unwrap()["results"][0]["dates_limited"],
            false
        );
        let many: Vec<_> = (1..=7).map(|day| json!({"url":"https://example.org/job", "indexedDate":format!("2026-10-{day:02}")})).collect();
        let bounded = parse(&json!({"results":many}).to_string()).unwrap();
        assert_eq!(
            bounded["results"][0]["alternative_indexed_dates"]
                .as_array()
                .unwrap()
                .len(),
            4
        );
        assert_eq!(bounded["results"][0]["dates_limited"], true);
    }

    #[test]
    fn stable_quick_search_scope_replay_and_deferred_result_keep_original_query() {
        use std::io::{Read, Write};
        use std::net::{TcpListener, TcpStream};
        let _lock = crate::web_search_batch::TEST_LOCK.lock().unwrap();
        let mut ws = Workspace::in_memory().unwrap();
        let call = |ws: &mut Workspace, route: &str, body: Value| -> Result<Value, String> {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
            let body = body.to_string();
            write!(client,"POST /api/web-search/{route} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
            let (mut server, _) = listener.accept().unwrap();
            let served = crate::serve(&mut server, ws, &mut None, "fixture-token", port);
            drop(server);
            served?;
            let mut response = String::new();
            client.read_to_string(&mut response).unwrap();
            serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1)
                .map_err(|e| e.to_string())
        };
        let provider = "https://freeserp.ai/";
        let query = "fictional role";
        let plan = "previous-plan-digest";
        let nonce = "b-0123456789abcdef0123456789abcdef";
        let id = format!("web-search-{nonce}");
        let admission = Admission::new(provider, query, true, Some(plan)).unwrap();
        let (tx, rx) = mpsc::channel();
        STATE.lock().unwrap().active = Some(Task {
            id: id.clone(),
            admission: admission.clone(),
            rx,
            worker: std::thread::spawn(|| {}),
        });
        let start = json!({"provider":provider,"query":" fictional role ","prefer_fresh":true,"plan_digest":plan,"request_id":nonce});
        let scope = json!({"task_id":id,"provider":provider,"query":query,"prefer_fresh":true,"plan_digest":plan});
        // The earlier plan is no longer current; exact replay must precede
        // checking it, rather than issuing another query.
        assert_eq!(
            call(&mut ws, "start", start.clone()).unwrap()["task_id"],
            id
        );
        let mut changed = start.clone();
        changed["query"] = json!("other role");
        assert!(call(&mut ws, "start", changed)
            .unwrap_err()
            .contains("different query or provider"));
        assert_eq!(
            call(&mut ws, "status", scope.clone()).unwrap()["status"],
            "running"
        );
        tx.send(json!({"status":"complete","data":{"results":[]}}))
            .unwrap();
        for (key, value) in [
            ("provider", json!("https://other.example/")),
            ("query", json!("other role")),
            ("prefer_fresh", json!(false)),
            ("plan_digest", Value::Null),
        ] {
            let mut wrong = scope.clone();
            wrong[key] = value;
            assert!(call(&mut ws, "status", wrong)
                .unwrap_err()
                .contains("different query or provider"));
        }
        assert!(call(&mut ws, "status", json!({"task_id":id}))
            .unwrap_err()
            .contains("original query"));
        assert!(STATE.lock().unwrap().active.is_some());
        let finished = poll_task(&id, false, None).unwrap();
        assert_eq!(finished["status"], "complete");
        assert_eq!(call(&mut ws, "pending", json!({})).unwrap()["task_id"], id);
        let mut wrong = scope.clone();
        wrong["query"] = json!("other role");
        assert!(call(&mut ws, "status", wrong).is_err());
        assert_eq!(call(&mut ws, "pending", json!({})).unwrap()["task_id"], id);
        assert_eq!(call(&mut ws, "status", scope.clone()).unwrap(), finished);
        assert!(call(&mut ws, "pending", json!({})).unwrap()["task_id"].is_null());
        assert_eq!(call(&mut ws, "start", start).unwrap()["task_id"], id);

        let deferred_nonce = "b-fedcba9876543210fedcba9876543210";
        let deferred_id = format!("web-search-{deferred_nonce}");
        let pause = ProviderPause {
            http_status: 429,
            retry_at: unix_seconds(SystemTime::now()) + 60,
            from_retry_after: true,
        };
        let deferred = Admission::new(provider, "another role", false, None).unwrap();
        STATE.lock().unwrap().deferred = Some(Deferred {
            id: deferred_id.clone(),
            admission: deferred,
            pause,
        });
        let response=call(&mut ws,"start",json!({"provider":provider,"query":"another role","prefer_fresh":false,"plan_digest":null,"request_id":deferred_nonce})).unwrap();
        let deferred_scope = json!({"task_id":deferred_id,"provider":provider,"query":"another role","prefer_fresh":false,"plan_digest":null});
        assert_eq!(response["status"], "deferred");
        assert_eq!(response["provider_pause"]["http_status"], 429);
        assert_eq!(call(&mut ws, "status", deferred_scope).unwrap(), response);
        assert_eq!(call(&mut ws, "status", scope).unwrap(), finished);
    }

    #[test]
    fn local_provider_search_runs_in_background_and_returns_candidates() {
        let _lock = crate::web_search_batch::TEST_LOCK.lock().unwrap();
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let provider = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut request = [0u8; 4096];
            let n = socket.read(&mut request).unwrap();
            let text = std::str::from_utf8(&request[..n]).unwrap();
            assert!(text.starts_with("GET /search?"));
            assert!(text.contains("format=json"));
            let body = r#"{"results":[{"title":"Fictional role","url":"https://example.org/role","content":"A fictional listing","engines":["one"],"publishedDate":"2026-10-01"},{"title":"Fictional role","url":"https://example.org/role","engines":["two"],"publishedDate":"2026-10-02"}]}"#;
            write!(
                socket,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        });
        start(
            "fixture-search".into(),
            format!("http://127.0.0.1:{port}/"),
            "materials engineer".into(),
        )
        .unwrap();
        assert_eq!(pending().unwrap().as_deref(), Some("fixture-search"));
        let api_listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let api_port = api_listener.local_addr().unwrap().port();
        let mut client = std::net::TcpStream::connect(("127.0.0.1", api_port)).unwrap();
        let body = "{}";
        write!(client, "POST /api/web-search/pending HTTP/1.1\r\nHost: 127.0.0.1:{api_port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        let (mut server, _) = api_listener.accept().unwrap();
        let mut workspace = waypoint_workspace::Workspace::in_memory().unwrap();
        crate::serve(
            &mut server,
            &mut workspace,
            &mut None,
            "fixture-token",
            api_port,
        )
        .unwrap();
        drop(server);
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        let result: Value =
            serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(result["task_id"], "fixture-search");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            let result = poll("fixture-search").unwrap();
            if result["status"] == "complete" {
                assert_eq!(result["data"]["results"][0]["title"], "Fictional role");
                assert_eq!(
                    result["data"]["results"][0]["engines"],
                    json!(["one", "two"])
                );
                assert_eq!(
                    result["data"]["results"][0]["alternative_published_dates"],
                    json!(["2026-10-02"])
                );
                assert_eq!(poll("fixture-search").unwrap(), result);
                assert!(!busy());
                assert!(pending().unwrap().is_none());
                break;
            }
            assert_eq!(result["status"], "running", "{result}");
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        provider.join().unwrap();
        let (tx, rx) = mpsc::channel();
        drop(tx);
        STATE.lock().unwrap().active = Some(Task {
            id: "stopped-fixture".into(),
            admission: Admission::default(),
            rx,
            worker: std::thread::spawn(|| {}),
        });
        let failed = poll("stopped-fixture").unwrap();
        assert_eq!(failed["status"], "failed");
        assert_eq!(poll("stopped-fixture").unwrap(), failed);
        assert!(poll("fixture-search").is_err());
        assert!(!busy());
    }
}
