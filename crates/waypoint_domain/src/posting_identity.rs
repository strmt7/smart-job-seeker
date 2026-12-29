//! Identify publisher posting IDs from their exact public listing addresses.
use std::num::NonZeroU64;
use unicode_normalization::UnicodeNormalization;
use url::Url;

/// A board's public posting and the underlying job it advertises.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GreenhousePostingIds {
    pub post: NonZeroU64,
    pub job: NonZeroU64,
}

/// A board can supply an instruction to look up an identifier in another field.
pub fn is_requisition_reference_label(source: &str, value: &str) -> bool {
    source == "greenhouse" && value.trim().eq_ignore_ascii_case("see opening id")
}

/// Compare display wording without changing what the publisher supplied.
pub fn same_identity_text(a: &str, b: &str) -> bool {
    let normalize = |value: &str| {
        value
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .nfc()
            .collect::<String>()
            .to_lowercase()
    };
    a == b || normalize(a).nfc().eq(normalize(b).nfc())
}

#[derive(Debug, PartialEq, Eq)]
pub enum PostingNamespace {
    Lever(String),
    LeverEu(String),
    Ashby(String),
    Jobicy,
}

impl PostingNamespace {
    /// Reports whether this namespace belongs to either Lever region.
    pub fn is_lever(&self) -> bool {
        matches!(self, Self::Lever(_) | Self::LeverEu(_))
    }
}

/// Parses `raw` as HTTPS without user information or a nondefault port.
/// Returns None when invalid; retains query and fragment. This is a shape
/// check only, not a publisher identity or source-permission decision.
pub fn public_listing_url(raw: &str) -> Option<Url> {
    let url = Url::parse(raw).ok()?;
    (url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none())
    .then_some(url)
}

/// Reports whether `board` is 1–100 ASCII bytes of letters, digits, hyphens
/// or underscores. Does not check that a publisher board exists.
pub fn is_board_name(board: &str) -> bool {
    (1..=100).contains(&board.len())
        && board
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

fn board_listing(url: &Url) -> Option<(&str, &str)> {
    let (board, posting) = url
        .path()
        .strip_prefix('/')?
        .trim_end_matches('/')
        .split_once('/')?;
    (!board.is_empty() && !posting.is_empty() && !posting.contains('/')).then_some((board, posting))
}

/// Checks a publisher-supplied application link against its saved listing.
/// On shared posting hosts the organization and posting path must both
/// survive. The suffix is provider-defined. This does not establish that
/// the route is live or authorize a network request.
pub fn bound_application_url(listing: &str, application: &str) -> Option<Url> {
    if application.len() > 2048 {
        return None;
    }
    let listing = public_listing_url(listing)?;
    let application = public_listing_url(application)?;
    if listing.origin() != application.origin()
        || application.query().is_some()
        || application.fragment().is_some()
    {
        return None;
    }
    if matches!(
        listing.host_str()?,
        "jobs.ashbyhq.com" | "jobs.lever.co" | "jobs.eu.lever.co"
    ) {
        let (board, posting) = board_listing(&listing)?;
        if !is_board_name(board)
            || !posting
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        {
            return None;
        }
        let suffix = application
            .path()
            .strip_prefix(listing.path().trim_end_matches('/'))?
            .strip_prefix('/')?;
        if suffix.trim_end_matches('/').is_empty()
            || suffix.contains('%')
            || application.path().contains("//")
        {
            return None;
        }
    }
    Some(application)
}

const GLOBAL_GREENHOUSE: [&str; 2] = ["boards.greenhouse.io", "job-boards.greenhouse.io"];
const EU_GREENHOUSE: &str = "job-boards.eu.greenhouse.io";

fn greenhouse_id(url: &Url) -> Option<(&str, u64)> {
    let host = url.host_str()?;
    if !GLOBAL_GREENHOUSE.contains(&host) && host != EU_GREENHOUSE {
        return None;
    }
    let (board, resource) = url.path().strip_prefix('/')?.split_once('/')?;
    let id = resource.strip_prefix("jobs/")?.trim_end_matches('/');
    if !is_board_name(board)
        || url
            .query_pairs()
            .any(|(key, value)| key == "gh_jid" && value != id)
    {
        return None;
    }
    Some((board, positive_posting_number(id)?))
}

/// Extracts a hosted Greenhouse board and public posting ID. A conflicting
/// gh_jid invalidates the association. This does not verify availability.
pub fn greenhouse_posting(address: &str) -> Option<(String, u64)> {
    let url = public_listing_url(address)?;
    let (board, posting) = greenhouse_id(&url)?;
    Some((board.to_owned(), posting))
}

/// Recognize a single literal source token without interpreting it as a job ID.
pub fn greenhouse_source_token(token: &str) -> bool {
    !token.is_empty()
        && token
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

/// Local review identity only. Never use an alternate host to fetch, open,
/// or rewrite an address. Distinguish regions, tenants and exact post paths.
#[derive(Debug, PartialEq, Eq)]
pub struct GreenhouseReviewPost {
    hosts: &'static [&'static str],
    path: String,
}

impl GreenhouseReviewPost {
    /// Accept only an unambiguous hosted post with optional matching gh_jid
    /// and one source tag. Unknown query keys and fragments can change roles.
    pub fn from_address(address: &str) -> Option<Self> {
        let url = public_listing_url(address)?;
        let (board, id) = greenhouse_id(&url)?;
        if url.as_str() != address
            || url.fragment().is_some()
            || url.path() != format!("/{board}/jobs/{id}")
        {
            return None;
        }
        let (mut source, mut posting) = (false, false);
        if let Some(query) = url.query() {
            for field in query.split('&') {
                match field.split_once('=')? {
                    ("gh_src", token) if !source && greenhouse_source_token(token) => source = true,
                    ("gh_jid", value) if !posting && value == id.to_string() => posting = true,
                    _ => return None,
                }
            }
        }
        let hosts: &'static [&str] = if url.host_str()? == EU_GREENHOUSE {
            &[EU_GREENHOUSE]
        } else {
            &GLOBAL_GREENHOUSE
        };
        Some(Self {
            hosts,
            path: url.path().to_owned(),
        })
    }

    /// Base addresses for the saved-URL index, with no trailing query.
    pub fn lookup_paths(&self) -> impl Iterator<Item = String> + '_ {
        self.hosts
            .iter()
            .map(|host| format!("https://{host}{}", self.path))
    }
}

/// Returns the board and UUID-shaped posting segments of an Ashby jobs URL,
/// or None for a different host/path shape. Does not independently check
/// URL scheme or board-name validity.
pub fn ashby_board_posting(url: &Url) -> Option<(&str, &str)> {
    if url.host_str() != Some("jobs.ashbyhq.com") {
        return None;
    }
    let (board, id) = board_listing(url)?;
    let uuid = id.len() == 36
        && id.bytes().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        });
    uuid.then_some((board, id))
}

fn positive_posting_number(id: &str) -> Option<u64> {
    if !id.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    id.parse().ok().filter(|id| *id > 0)
}

fn jobicy_posting_number(url: &Url) -> Option<u64> {
    if url.host_str() != Some("jobicy.com") {
        return None;
    }
    let (directory, listing) = board_listing(url)?;
    let (id, slug) = listing.split_once('-')?;
    if directory != "jobs" || slug.is_empty() {
        return None;
    }
    positive_posting_number(id)
}

/// Returns the positive numeric Jobicy listing ID from a matching public
/// HTTPS `/jobs/<id>-<slug>` address, or None for a different shape.
pub fn jobicy_listing_id(raw: &str) -> Option<u64> {
    jobicy_posting_number(&public_listing_url(raw)?)
}

/// Returns the Jobicy ID only when `reported` is a positive decimal number
/// equal to the ID parsed from `raw`; otherwise returns None.
pub fn matching_jobicy_listing_id(raw: &str, reported: &str) -> Option<u64> {
    let listing = jobicy_listing_id(raw)?;
    (positive_posting_number(reported) == Some(listing)).then_some(listing)
}

/// A saved identifier is a publisher ID only if the stored source and the
/// exact listing address both corroborate it. Employer requisitions can be
/// shared across publishers and need their own comparison.
pub fn posting_namespace(raw: &str, source: &str, identifier: &str) -> Option<PostingNamespace> {
    if source == "jobicy" {
        return matching_jobicy_listing_id(raw, identifier).map(|_| PostingNamespace::Jobicy);
    }
    if !matches!(source, "lever" | "lever-eu" | "ashby") {
        return None;
    }
    let url = public_listing_url(raw)?;
    match (source, url.host_str()?) {
        ("lever" | "lever-eu", host @ ("jobs.lever.co" | "jobs.eu.lever.co")) => {
            let (board, posting) = board_listing(&url)?;
            if !is_board_name(board) || !posting.eq_ignore_ascii_case(identifier) {
                return None;
            }
            let board = board.to_ascii_lowercase();
            Some(if host == "jobs.lever.co" {
                PostingNamespace::Lever(board)
            } else {
                PostingNamespace::LeverEu(board)
            })
        }
        ("ashby", "jobs.ashbyhq.com") => {
            let (board, posting) = ashby_board_posting(&url)?;
            (is_board_name(board) && posting.eq_ignore_ascii_case(identifier))
                .then(|| PostingNamespace::Ashby(board.to_ascii_lowercase()))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{bound_application_url, same_identity_text, GreenhouseReviewPost};

    #[test]
    fn shared_application_hosts_bind_both_path_segments() {
        for host in ["jobs.ashbyhq.com", "jobs.lever.co", "jobs.eu.lever.co"] {
            let listing = format!("https://{host}/example/12");
            let valid = format!("{listing}/steps/start");
            assert!(bound_application_url(&format!("{listing}/"), &valid).is_some());
            for path in [
                "example/123/apply",
                "other/12/apply",
                "example/12/",
                "example/12/../13/apply",
                "example/12/%2F..%2F13",
                "example/12//start",
            ] {
                assert!(
                    bound_application_url(&listing, &format!("https://{host}/{path}")).is_none()
                );
            }
        }
    }

    #[test]
    fn greenhouse_review_post_preserves_region_board_and_post() {
        let base = "https://boards.greenhouse.io/team/jobs/42";
        let parse = GreenhouseReviewPost::from_address;
        let post = parse(base).unwrap();
        let new = "https://job-boards.greenhouse.io/team/jobs/42";
        assert_eq!(post.lookup_paths().collect::<Vec<_>>(), [base, new]);
        for suffix in [
            "",
            "?gh_jid=42",
            "?gh_src=AbC-1_2",
            "?gh_src=x&gh_jid=42",
            "?gh_jid=42&gh_src=y",
        ] {
            assert_eq!(parse(&format!("{new}{suffix}")).as_ref(), Some(&post));
        }
        for suffix in [
            "1",
            "?gh_jid=43",
            "?gh_jid=42&gh_jid=42",
            "?gh_src=x&gh_src=x",
            "?gh_src=",
            "?gh_src=abc%26x",
            "?role=2",
            "#apply",
            "/apply",
            "?",
        ] {
            assert_ne!(parse(&format!("{new}{suffix}")).as_ref(), Some(&post));
        }
        for candidate in [
            base.replace("team", "Team"),
            base.replace("42", "042"),
            base.replace("boards.", "job-boards.eu."),
            base.replace("boards.", "other."),
            base.replace("https:", "http:"),
        ] {
            assert_ne!(parse(&candidate).as_ref(), Some(&post));
        }
    }

    #[test]
    fn identity_text_accepts_canonical_spellings_and_preserves_distinct_wording() {
        assert!(same_identity_text(
            " Inge\u{301}nieur\u{a0}R&D ",
            "INGÉNIEUR R&D"
        ));
        assert!(same_identity_text("ΕΛΛΗΝΙΚΌΣ", "ελληνικο\u{301}ς"));
        assert!(!same_identity_text("Ingénieur", "Ingenieur"));
        assert!(!same_identity_text("Engineer Ⅲ", "Engineer III"));
    }
}
