use std::sync::Mutex;
use std::time::{Duration, Instant};

use waypoint_net::{BodyFraming, CapturedResponse, HttpResponse, RetryAfter};

use crate::FetchFailure;

const ROBOTS_BYTES: usize = 512 * 1024;
// Both regional API origins publish a one-second crawl delay.
const REQUEST_GAP: Duration = Duration::from_secs(1);
static GLOBAL_REQUEST: Mutex<Option<Instant>> = Mutex::new(None);
static EUROPEAN_REQUEST: Mutex<Option<Instant>> = Mutex::new(None);

/// Handles the recognized public Lever feed URL under the supplied millisecond deadline and byte
/// cap. Returns None for a URL outside these feed adapters.
/// # Errors
/// Reports concurrent feed work, unavailable/denied robots policy, timeout or transport failure.
pub(super) fn get_board(
    url: &str,
    timeout_ms: u64,
    max_bytes: usize,
) -> Option<Result<HttpResponse, FetchFailure>> {
    let (robots_url, requests) = if url.starts_with("https://api.lever.co/v0/postings/") {
        ("https://api.lever.co/robots.txt", &GLOBAL_REQUEST)
    } else if url.starts_with("https://api.eu.lever.co/v0/postings/") {
        ("https://api.eu.lever.co/robots.txt", &EUROPEAN_REQUEST)
    } else {
        return None;
    };
    Some((|| {
        let mut last_request = requests.try_lock().map_err(|_| {
            FetchFailure::Network("Another request is active on this Lever feed".into())
        })?;
        let deadline = Instant::now()
            .checked_add(Duration::from_millis(timeout_ms))
            .ok_or_else(|| FetchFailure::Network("Invalid Lever feed deadline".into()))?;
        let robots = get(robots_url, ROBOTS_BYTES, deadline, &mut last_request)?;
        check_robots(&robots, url, "Lever")?;
        get(url, max_bytes, deadline, &mut last_request).map(HttpResponse::from)
    })())
}

fn get(
    url: &str,
    max_bytes: usize,
    deadline: Instant,
    last_request: &mut Option<Instant>,
) -> Result<CapturedResponse, FetchFailure> {
    let delay = last_request
        .and_then(|last| REQUEST_GAP.checked_sub(last.elapsed()))
        .unwrap_or_default();
    if delay >= deadline.saturating_duration_since(Instant::now()) {
        return Err(FetchFailure::Network("Lever feed timed out".into()));
    }
    if !delay.is_zero() {
        std::thread::sleep(delay);
    }
    let remaining_ms = deadline
        .saturating_duration_since(Instant::now())
        .as_millis();
    if remaining_ms == 0 {
        return Err(FetchFailure::Network("Lever feed timed out".into()));
    }
    let response = waypoint_net::get_asset_capped(url, remaining_ms as u64, max_bytes);
    *last_request = Some(Instant::now());
    response.map_err(|error| FetchFailure::Network(error.to_string()))
}

/// Reads the planned public Greenhouse compensation response under its bounded request and robots
/// checks. Returns response bytes, not a parsed salary.
/// # Errors
/// Reports refused or unavailable public response.
pub(super) fn get_greenhouse_pay(url: &str) -> Result<Vec<u8>, String> {
    let deadline = Instant::now() + Duration::from_secs(15);
    let fetch = |address, bytes| {
        let remaining = deadline
            .saturating_duration_since(Instant::now())
            .as_millis() as u64;
        if remaining == 0 {
            return Err("Greenhouse pay check timed out");
        }
        waypoint_net::get_asset_capped(address, remaining, bytes)
            .map_err(|_| "Could not reach Greenhouse for this posting's pay details")
    };
    let robots = fetch("https://boards-api.greenhouse.io/robots.txt", ROBOTS_BYTES)?;
    check_robots(&robots, url, "Greenhouse")
        .map_err(|_| "Greenhouse's public access rules could not authorize this check")?;
    let response = fetch(url, 2 * 1024 * 1024)?;
    match response.status {
        200 => Ok(response.body),
        404 | 410 => Err("Greenhouse could not find this posting".into()),
        429 | 503 => Err("Greenhouse is temporarily unavailable. Try again later.".into()),
        _ => Err(format!(
            "Greenhouse returned HTTP {} for the posting",
            response.status
        )),
    }
}

/// Reads the planned public Jobicy status response under its bounded request and robots checks.
/// Does not record a workspace observation.
/// # Errors
/// Reports failed or unavailable response, retaining provider retry advice when present.
pub(super) fn get_jobicy_status(url: &str) -> Result<HttpResponse, JobicyResponseError> {
    let deadline = Instant::now() + Duration::from_secs(15);
    let fetch = |url, bytes| {
        let remaining = deadline
            .saturating_duration_since(Instant::now())
            .as_millis() as u64;
        waypoint_net::get_asset_capped(url, remaining, bytes)
            .map_err(|_| JobicyResponseError::new("Could not reach Jobicy for a status check"))
    };
    let robots = fetch("https://jobicy.com/robots.txt", ROBOTS_BYTES)?;
    if matches!(robots.status, 429 | 503) {
        return Err(JobicyResponseError::unavailable(HttpResponse::from(robots)));
    }
    check_robots(&robots, url, "Jobicy").map_err(|_| {
        JobicyResponseError::new("Jobicy's public access rules could not authorize this check")
    })?;
    let response = HttpResponse::from(fetch(url, 64 * 1024)?);
    if response.status == 200 {
        Ok(response)
    } else {
        Err(JobicyResponseError::unavailable(response))
    }
}

#[derive(Debug)]
pub struct JobicyResponseError {
    pub message: &'static str,
    pub retry_after: Option<RetryAfter>,
}

impl JobicyResponseError {
    /// Creates a public status error from the supplied message with no retry advice.
    pub(super) fn new(message: &'static str) -> Self {
        Self {
            message,
            retry_after: None,
        }
    }

    fn unavailable(response: HttpResponse) -> Self {
        Self {
            message: match response.status {
                429 => "Jobicy paused status requests because of its rate limit",
                503 => "Jobicy is temporarily unavailable",
                _ => "Jobicy did not return a status report",
            },
            retry_after: response
                .retry_after
                .filter(|_| matches!(response.status, 429 | 503)),
        }
    }
}

fn check_robots(
    response: &CapturedResponse,
    url: &str,
    provider: &str,
) -> Result<(), FetchFailure> {
    match response.status {
        200..=299 => {
            let mut types = response
                .headers
                .iter()
                .filter(|header| header.name.eq_ignore_ascii_case("content-type"));
            let is_text = types.next().is_some_and(|header| {
                std::str::from_utf8(&header.value).is_ok_and(|value| {
                    value.split(';').next().is_some_and(|media_type| {
                        media_type.trim().eq_ignore_ascii_case("text/plain")
                    })
                })
            });
            if !is_text
                || types.next().is_some()
                || response.framing == BodyFraming::ConnectionClose
            {
                return Err(FetchFailure::AccessDenied(format!(
                    "{provider} robots policy has an unsupported response format"
                )));
            }
            let rules = std::str::from_utf8(&response.body).map_err(|_| {
                FetchFailure::AccessDenied(format!("{provider} robots policy is unreadable"))
            })?;
            if robotstxt::DefaultMatcher::default()
                .one_agent_allowed_by_robots(rules, "waypoint", url)
            {
                Ok(())
            } else {
                Err(FetchFailure::AccessDenied(format!(
                    "{provider} robots policy disallows this feed"
                )))
            }
        }
        404 | 410 => Ok(()),
        429 => Err(FetchFailure::Network("http 429".into())),
        status => Err(FetchFailure::AccessDenied(format!(
            "{provider} robots policy unavailable (HTTP {status})"
        ))),
    }
}

#[cfg(test)]
mod posting_replay;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn denies_robots_exclusions_and_keeps_rate_limit_signal() {
        let url = "https://api.eu.lever.co/v0/postings/example?mode=json";
        let body = "User-agent: *\nDisallow: /v0/postings/";
        let wire = format!("HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=UTF-8\r\nContent-Length: {}\r\n\r\n{body}", body.len());
        let mut response =
            waypoint_net::read_asset_response(&mut wire.as_bytes(), "GET", 512).unwrap();
        assert!(matches!(
            check_robots(&response, url, "Lever"),
            Err(FetchFailure::AccessDenied(_))
        ));
        response.body = b"User-agent: *\nAllow: /\nCrawl-delay: 1".to_vec();
        assert!(check_robots(&response, url, "Lever").is_ok());
        response.headers[0].value = b"text/html".to_vec();
        assert!(matches!(
            check_robots(&response, url, "Lever"),
            Err(FetchFailure::AccessDenied(_))
        ));
        response.status = 401;
        assert!(matches!(
            check_robots(&response, url, "Lever"),
            Err(FetchFailure::AccessDenied(_))
        ));
        response.status = 429;
        assert!(
            matches!(check_robots(&response, url, "Lever"), Err(FetchFailure::Network(reason)) if reason == "http 429")
        );
    }
}
