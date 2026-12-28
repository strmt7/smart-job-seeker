//! Read-only qualification of a frozen publisher sample. No browser, script
//! execution, credentials, form entry or employer writes.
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

#[test]
#[ignore = "anonymous GETs for a preselected public Greenhouse sample, no application actions"]
fn observe_saved_destinations() {
    let board = std::env::var("WAYPOINT_BOARD").unwrap();
    let registry = default_registry();
    let plan = waypoint_connectors::discovery_plan(&registry, "greenhouse", &board).unwrap();
    let root = PathBuf::from(std::env::var_os("WAYPOINT_SAMPLE_DIR").unwrap())
        .canonicalize()
        .unwrap();
    let target = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .unwrap();
    assert!(root != target && root.starts_with(target) && is_board_name(&board));
    let path = root.join(format!("greenhouse-{board}.private.json"));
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
    let mut rows = raw["jobs"].as_array().unwrap().iter().collect::<Vec<_>>();
    // Sample by source URL digest before seeing any responses or parser results.
    rows.sort_by_cached_key(|r| sha256_hex(r["absolute_url"].as_str().unwrap().as_bytes()));
    let limit: usize = std::env::var("WAYPOINT_ROUTE_COUNT")
        .unwrap()
        .parse()
        .unwrap();
    assert!((1..=20).contains(&limit) && rows.len() >= limit);
    rows.truncate(limit);
    let subset = json!({"jobs":rows, "meta":{"total":limit}}).to_string();
    let fixture = StaticFetcher::default().route(&plan.url, &subset);
    let scratch = tempfile::tempdir_in(&root).unwrap();
    let mut ws = Workspace::open_encrypted(scratch.path()).unwrap();
    let report = ws.discover(
        &[DiscoveryTarget::new("greenhouse", &board)],
        &fixture,
        crate::now(),
    );
    assert_eq!(report.inserted, limit);
    let mut cases = vec![];
    let jobs = ws.jobs().unwrap();
    for row in rows {
        let url = row["absolute_url"].as_str().unwrap();
        let post = row["id"].as_u64().unwrap();
        assert!(approved_route(&board, post, url));
        let job = jobs
            .iter()
            .find(|j| j.canonical_url.as_deref() == Some(url))
            .unwrap();
        assert_eq!(job.title, row["title"]);
        let binding = SavedListingBinding::capture(
            job,
            ws.job_description(&job.id).unwrap().as_deref(),
            false,
        )
        .unwrap();
        cases.push((job.id.clone(), post, binding));
    }
    drop(ws);
    let ws = Workspace::open_encrypted(scratch.path()).unwrap();
    let mut out =
        fs::File::create_new(root.join(format!("{board}.destinations.private.jsonl"))).unwrap();
    let mut reader = PublicReader::start(
        &scratch.path().join("anonymous"),
        &cases[0].2.listing_url,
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
    for (id, post, binding) in cases {
        let job = ws.job(&id).unwrap().unwrap();
        let url = &binding.listing_url;
        assert!(binding.matches_destination(&ws, &job, url).unwrap());
        let mut row = json!({"posting":post,"source_sha256":digest,"revision":binding.revision().as_str(),
            "url_sha256":sha256_hex(url.as_bytes()), "time":crate::now()});
        if stopped {
            row["gap"] = json!("deferred");
        } else {
            std::thread::sleep(Duration::from_secs(1));
            let before = reader.report()["responses"].as_array().unwrap().len();
            let result = reader.read(url, &|u| {
                approved_route(&board, post, u)
                    && (u == url
                        || crate::application_check::eligible_external_redirect(url, u, true))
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
