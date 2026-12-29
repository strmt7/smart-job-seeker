//! Read-only qualification of a frozen publisher sample. No browser, script
//! execution, credentials, form entry or employer writes.
mod saved_text;
mod syndication;

use crate::saved_listing_binding::SavedListingBinding;
use scraper::{ElementRef, Html, Selector};
use serde_json::{json, Value};
use std::{
    fs,
    io::{Read, Write},
    path::PathBuf,
    time::Duration,
};
use waypoint_browser::capture_session::{public_read::PublicReader, CaptureBudget};
use waypoint_domain::{
    posting_identity::{is_board_name, same_identity_text},
    sha256_hex,
};
use waypoint_workspace::{default_registry, DiscoveryTarget, StaticFetcher, Workspace};

fn read(ws: &Workspace, operation: crate::workspace_read::Read) -> Value {
    let mut response = Vec::new();
    operation.reply(ws, &mut response).unwrap();
    let raw = std::str::from_utf8(&response).unwrap();
    let (headers, body) = raw.split_once("\r\n\r\n").unwrap();
    assert!(headers.starts_with("HTTP/1.1 200 OK"));
    serde_json::from_str(body).unwrap()
}

// Only static evidence. A script, CSS or later question can still prevent entry.
fn eligible(node: ElementRef<'_>) -> bool {
    std::iter::once(node)
        .chain(node.ancestors().filter_map(ElementRef::wrap))
        .all(|e| {
            !matches!(
                e.value().name(),
                "template" | "noscript" | "script" | "style"
            ) && ["hidden", "disabled", "inert"]
                .iter()
                .all(|a| e.attr(a).is_none())
                && !e
                    .attr("aria-hidden")
                    .is_some_and(|s| s.eq_ignore_ascii_case("true"))
        })
}

fn signals(body: &str, title: &str) -> Value {
    let doc = Html::parse_document(body);
    let headings = Selector::parse("h1, h2").unwrap();
    let forms = Selector::parse("form").unwrap();
    let inputs = Selector::parse("input").unwrap();
    let title_match = doc
        .select(&headings)
        .any(|h| eligible(h) && same_identity_text(title, &h.text().collect::<String>()));
    let mut matching_forms = 0;
    for form in doc.select(&forms).filter(|e| eligible(*e)) {
        let (mut mail, mut upload) = (false, false);
        for field in form
            .select(&inputs)
            .filter(|e| eligible(*e) && e.attr("form").is_none())
        {
            let kind = field.attr("type").unwrap_or("text");
            mail |= kind.eq_ignore_ascii_case("email")
                || (kind.eq_ignore_ascii_case("text")
                    && crate::application_check::autocomplete_purpose(field.attr("autocomplete"))
                        .is_some_and(|token| token.eq_ignore_ascii_case("email")));
            upload |= kind.eq_ignore_ascii_case("file");
        }
        matching_forms += usize::from(mail && upload);
    }
    json!({"title_match": title_match, "contact_and_file_forms": matching_forms})
}

#[test]
fn static_route_signals_require_one_form_and_an_independent_heading() {
    let contact = "<input type=email>";
    let upload = "<input type=file>";
    let page = format!("<h1>     Μηχανικός </h1><form>{contact}{upload}</form>");
    assert_eq!(
        signals(&page, "ΜΗΧΑΝΙΚΌΣ"),
        json!({"title_match":true,"contact_and_file_forms":1})
    );
    assert_eq!(signals(&page, "Designer")["title_match"], false);
    for hint in ["email", "section-1 home EMAIL", "email webauthn"] {
        let html = format!("<form><input type=text autocomplete='{hint}'>{upload}</form>");
        assert_eq!(signals(&html, "Designer")["contact_and_file_forms"], 1);
    }
    for html in [
        format!("<form><input type=hidden autocomplete=email>{upload}</form>"),
        format!("<form><input type=text autocomplete='email name'>{upload}</form>"),
        format!("<form>{contact}</form><form>{upload}</form>"),
        format!("<form hidden>{contact}{upload}</form>"),
        format!("<form>{contact}<fieldset disabled>{upload}</fieldset></form>"),
        format!("<form>{contact}<input type=file form=another></form>"),
        format!("<template><form>{contact}{upload}</form></template>"),
    ] {
        assert_eq!(signals(&html, "Designer")["contact_and_file_forms"], 0);
    }
}

// Allow only the exact public listing path and its matching host migration.
fn approved_route(board: &str, post: u64, url: &str) -> bool {
    if post == 0 || !is_board_name(board) {
        return false;
    }
    ["boards.greenhouse.io", "job-boards.greenhouse.io"]
        .iter()
        .any(|host| {
            let path = format!("https://{host}/{board}/jobs/{post}");
            url == path || url == format!("{path}?gh_jid={post}")
        })
}

#[test]
fn a_redirect_cannot_change_publisher_post_or_add_a_query() {
    let base = "https://job-boards.greenhouse.io/example/jobs/12";
    assert!(approved_route("example", 12, base));
    assert!(!approved_route("example", 1, base));
    assert!(!approved_route("other", 12, base));
    assert!(!approved_route("example", 12, &format!("{base}?other=13")));
    assert!(!approved_route("example", 12, &format!("{base}?gh_jid=13")));
}

// Derive the permitted address independently of the importer. A hosted
// listing and a provider-supplied application link are different evidence.
struct Destination<'a> {
    listing: &'a str,
    title: &'a str,
    application: Option<&'a str>,
}

fn destination<'a>(provider: &str, board: &str, row: &'a Value) -> Option<Destination<'a>> {
    if !is_board_name(board) {
        return None;
    }
    if provider == "greenhouse" {
        let listing = row["absolute_url"].as_str()?;
        return approved_route(board, row["id"].as_u64()?, listing).then_some(Destination {
            listing,
            title: row["title"].as_str()?,
            application: None,
        });
    }
    let host = match provider {
        "lever" => "jobs.lever.co",
        "lever-eu" => "jobs.eu.lever.co",
        _ => return None,
    };
    let id = row["id"].as_str()?;
    let listing = row["hostedUrl"].as_str()?;
    let application = row["applyUrl"].as_str()?;
    if !is_board_name(id)
        || listing != format!("https://{host}/{board}/{id}")
        || application != format!("{listing}/apply")
    {
        return None;
    }
    Some(Destination {
        listing,
        title: row["text"].as_str()?,
        application: Some(application),
    })
}

#[test]
fn sample_requires_published_application_link_on_the_right_regional_post() {
    let listing = "https://jobs.eu.lever.co/sample/post-1";
    let mut row = json!({"id":"post-1","text":"Developer","hostedUrl":listing,
        "applyUrl":format!("{listing}/apply")});
    assert!(destination("lever-eu", "sample", &row).is_some());
    assert!(destination("lever", "sample", &row).is_none());
    assert!(destination("lever-eu", "other", &row).is_none());
    for bad in [
        "https://jobs.eu.lever.co/sample/post-2/apply",
        "https://jobs.lever.co/sample/post-1/apply",
        "https://jobs.eu.lever.co/sample/post-1/apply?submit=1",
        listing,
        "",
    ] {
        row["applyUrl"] = json!(bad);
        assert!(destination("lever-eu", "sample", &row).is_none());
    }
}

/// Load one explicitly selected feed from the private, hash-bound sample.
pub(crate) fn frozen_board(provider: &str, board: &str) -> (PathBuf, String, Value) {
    assert!(matches!(provider, "greenhouse" | "lever" | "lever-eu"));
    let root = PathBuf::from(std::env::var_os("WAYPOINT_SAMPLE_DIR").unwrap())
        .canonicalize()
        .unwrap();
    let target = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .unwrap();
    assert!(root != target && root.starts_with(target) && is_board_name(board));
    let path = root.join(format!("{provider}-{board}.private.json"));
    assert!(fs::symlink_metadata(&path).unwrap().is_file());
    let limit = waypoint_net::DEFAULT_MAX_BYTES;
    let mut bytes = vec![];
    fs::File::open(path)
        .unwrap()
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .unwrap();
    let digest = sha256_hex(&bytes);
    assert!(bytes.len() <= limit);
    assert_eq!(digest, std::env::var("WAYPOINT_SAMPLE_SHA256").unwrap());
    let raw: Value = serde_json::from_slice(&bytes).unwrap();
    (root, digest, raw)
}

/// Replay an independently recorded redirect. The expected pair comes from
/// the two HTTP responses, never from the application's URL comparison.
#[test]
#[ignore = "requires frozen board and redirect receipts, no network requests"]
fn replay_redirected_copies() {
    use std::collections::{BTreeMap, BTreeSet};

    let board = std::env::var("WAYPOINT_BOARD").unwrap();
    let (root, digest, raw) = frozen_board("greenhouse", &board);
    let path = root.join(format!("{board}.destinations.private.jsonl"));
    assert!(fs::symlink_metadata(&path).unwrap().is_file());
    let mut bytes = vec![];
    fs::File::open(path)
        .unwrap()
        .take(waypoint_net::DEFAULT_MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(bytes.len() <= waypoint_net::DEFAULT_MAX_BYTES);
    assert_eq!(
        sha256_hex(&bytes),
        std::env::var("WAYPOINT_REDIRECT_SHA256").unwrap()
    );
    let mut expected = BTreeMap::new();
    let mut rows = vec![];
    for line in std::str::from_utf8(&bytes).unwrap().lines() {
        let receipt: Value = serde_json::from_str(line).unwrap();
        assert_eq!(receipt["source_sha256"], digest);
        let [first, last] = receipt["responses"].as_array().unwrap().as_slice() else {
            panic!("expected exactly two recorded responses");
        };
        assert_eq!(first["status"], 301);
        assert_eq!(last["status"], 200);
        assert_eq!(receipt["signals"]["title_match"], true);
        let original = first["url"].as_str().unwrap();
        let final_url = last["url"].as_str().unwrap();
        assert_ne!(original, final_url);
        assert_eq!(sha256_hex(original.as_bytes()), receipt["url_sha256"]);
        let row = raw["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|job| job["id"] == receipt["posting"] && job["absolute_url"] == original)
            .unwrap();
        rows.push(row);
        assert!(expected
            .insert(final_url.to_owned(), original.to_owned())
            .is_none());
    }
    let count = rows.len();
    assert!(count > 0);
    assert_eq!(expected.values().collect::<BTreeSet<_>>().len(), count);
    let plan =
        waypoint_connectors::discovery_plan(&default_registry(), "greenhouse", &board).unwrap();
    let fixture = StaticFetcher::default().route(&plan.url, &json!({"jobs":rows}).to_string());
    let targets = [DiscoveryTarget::new("greenhouse", &board)];
    let mut matched = [0; 2];
    for (run, links_first) in [false, true].into_iter().enumerate() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::open_encrypted(dir.path()).unwrap();
        if !links_first {
            assert_eq!(ws.discover(&targets, &fixture, 1).inserted, count);
        }
        for (index, address) in expected.keys().enumerate() {
            let input = json!({"url":address, "title":format!("Title{index}"),"employer":format!("Masked{index}")});
            assert_eq!(
                crate::manual_job::add(&mut ws, &input, 2).unwrap()["existing"],
                false
            );
        }
        if links_first {
            assert_eq!(ws.discover(&targets, &fixture, 3).inserted, count);
        }
        drop(ws);
        let mut ws = Workspace::open_encrypted(dir.path()).unwrap();
        assert_eq!(ws.discover(&targets, &fixture, 4).unchanged, count);
        let saved: BTreeMap<_, _> = ws
            .jobs()
            .unwrap()
            .into_iter()
            .map(|job| (job.canonical_url.unwrap(), job.id))
            .collect();
        assert_eq!(saved.len(), 2 * count);
        for (address, original) in &expected {
            let page = ws.duplicate_review_page(&saved[address], "").unwrap();
            assert!(page.next_cursor.is_none());
            assert!(page.pairs.len() <= 1);
            if let Some(pair) = page.pairs.first() {
                let other = saved[original].as_str();
                assert!(pair.job_a == other || pair.job_b == other);
                assert_eq!(pair.status, "pending");
                assert_eq!(
                    serde_json::to_value(pair.publisher_relationship).unwrap(),
                    "same_posting"
                );
                matched[run] += 1;
            }
        }
        println!(
            "links_first={links_first} matched={} expected={count}",
            matched[run]
        );
    }
    assert_eq!(matched, [count, count]);
}

#[test]
#[ignore = "anonymous GETs for a preselected public posting sample, no application actions"]
fn observe_saved_destinations() {
    let board = std::env::var("WAYPOINT_BOARD").unwrap();
    let provider = match std::env::var("WAYPOINT_PROVIDER") {
        Ok(provider) => provider,
        Err(std::env::VarError::NotPresent) => "greenhouse".into(),
        Err(e) => panic!("{e}"),
    };
    let greenhouse = provider == "greenhouse";
    assert!(matches!(
        provider.as_str(),
        "greenhouse" | "lever" | "lever-eu"
    ));
    let registry = default_registry();
    let plan = waypoint_connectors::discovery_plan(&registry, &provider, &board).unwrap();
    let (root, digest, raw) = frozen_board(&provider, &board);
    let source = if greenhouse { &raw["jobs"] } else { &raw };
    let mut rows = source.as_array().unwrap().iter().collect::<Vec<_>>();
    // Sample by source URL digest before seeing any responses or parser results.
    let url_key = if greenhouse {
        "absolute_url"
    } else {
        "hostedUrl"
    };
    rows.sort_by_cached_key(|r| sha256_hex(r[url_key].as_str().unwrap().as_bytes()));
    let limit: usize = std::env::var("WAYPOINT_ROUTE_COUNT")
        .unwrap()
        .parse()
        .unwrap();
    assert!((1..=20).contains(&limit) && rows.len() >= limit);
    rows.truncate(limit);
    let subset = if greenhouse {
        json!({"jobs":rows, "meta":{"total":limit}})
    } else {
        json!(rows)
    }
    .to_string();
    let fixture = StaticFetcher::default().route(&plan.url, &subset);
    let scratch = tempfile::tempdir_in(&root).unwrap();
    let mut ws = Workspace::open_encrypted(scratch.path()).unwrap();
    let report = ws.discover(
        &[DiscoveryTarget::new(&provider, &board)],
        &fixture,
        crate::now(),
    );
    assert_eq!(report.inserted, limit);
    let mut cases = vec![];
    let jobs = ws.jobs().unwrap();
    for row in rows {
        let expected = destination(&provider, &board, row).unwrap();
        let job = jobs
            .iter()
            .find(|j| j.canonical_url.as_deref() == Some(expected.listing))
            .unwrap();
        assert_eq!(job.title, expected.title);
        let binding = SavedListingBinding::capture(
            job,
            ws.job_description(&job.id).unwrap().as_deref(),
            expected.application.is_some(),
        )
        .unwrap();
        cases.push((
            job.id.clone(),
            &row["id"],
            binding,
            expected.application.unwrap_or(expected.listing),
        ));
    }
    drop(ws);
    let ws = Workspace::open_encrypted(scratch.path()).unwrap();
    let key = if greenhouse {
        board.clone()
    } else {
        format!("{provider}-{board}")
    };
    let mut out =
        fs::File::create_new(root.join(format!("{key}.destinations.private.jsonl"))).unwrap();
    let mut reader = PublicReader::start(
        &scratch.path().join("anonymous"),
        cases[0].3,
        registry,
        CaptureBudget {
            resources: 60,
            requests: 66,
            body_bytes: 2 * 1024 * 1024,
            received_bytes: 48 * 1024 * 1024,
            seconds: 115,
        },
        Default::default(),
    )
    .unwrap();
    let mut stopped = false;
    for (id, post, binding, url) in cases {
        let job = ws.job(&id).unwrap().unwrap();
        assert_eq!(
            job.canonical_url.as_deref(),
            Some(binding.listing_url.as_str())
        );
        assert!(binding.matches_destination(&ws, &job, url).unwrap());
        let mut row = json!({"posting":post,"source_sha256":digest,"revision":binding.revision().as_str(),
            "provider":provider, "listing_sha256":sha256_hex(binding.listing_url.as_bytes()),
            "url_sha256":sha256_hex(url.as_bytes()), "time":crate::now()});
        if stopped {
            row["gap"] = json!("deferred");
        } else {
            std::thread::sleep(Duration::from_secs(1));
            let before = reader.report()["responses"].as_array().unwrap().len();
            let result = reader.read(url, &|u| {
                u == url
                    || (greenhouse
                        && approved_route(&board, post.as_u64().unwrap(), u)
                        && crate::application_check::eligible_external_redirect(url, u, true))
            });
            let report = reader.report();
            let hops = &report["responses"].as_array().unwrap()[before..];
            row["responses"] = json!(hops);
            stopped = hops
                .iter()
                .any(|h| matches!(h["status"].as_u64(), Some(403 | 429 | 503)));
            match result {
                Ok(doc) if doc.receipt.mime.as_deref() == Some("text/html") => {
                    if let Ok(html) = std::str::from_utf8(&doc.body) {
                        row["signals"] = signals(html, &job.title);
                    } else {
                        row["gap"] = json!("encoding");
                    }
                }
                Ok(_) => row["gap"] = json!("unexpected_type"),
                Err(gap) => {
                    stopped |= matches!(
                        gap,
                        waypoint_browser::capture_session::CaptureGap::RobotsUnavailable
                            | waypoint_browser::capture_session::CaptureGap::BudgetExceeded
                    );
                    row["gap"] = json!(gap);
                }
            }
        }
        writeln!(out, "{row}").unwrap();
    }
    let report = reader.report();
    println!(
        "selected={limit} requests={} bytes={}",
        report["requests"], report["received_body_bytes"]
    );
    drop(reader);
    drop(ws);
    scratch.close().unwrap();
}
