//! Batch discovery checks. Only the explicitly selected capture test uses the network.
use crate::{default_registry, discovery_plan, parse_discovery_payload, RawPosting};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::PathBuf;
use waypoint_domain::{posting_identity::public_listing_url, sha256_hex};
use waypoint_net::DEFAULT_MAX_BYTES as LIMIT;

// Check each raw row against a single parsed result. Report the first failing
// invariant per row so one bad identity cannot also inflate field failures.
fn greenhouse_mismatch(board: &str, raw: &Value, parsed: &RawPosting) -> Option<&'static str> {
    let id = raw["id"].as_u64().filter(|id| *id != 0);
    if parsed.source != "greenhouse" || parsed.employer_namespace != board {
        return Some("issuer");
    }
    if id.is_none() || parsed.identity_requisition_id != id.map(|id| id.to_string()) {
        return Some("posting_id");
    }
    if let Some(job) = raw["internal_job_id"].as_u64().filter(|id| *id != 0) {
        if !parsed
            .greenhouse_posting_ids
            .is_some_and(|ids| Some(ids.post.get()) == id && ids.job.get() == job)
        {
            return Some("internal_id");
        }
    }
    if parsed.title.trim().is_empty() || raw["title"] != parsed.title {
        return Some("title");
    }
    if raw["location"]["name"].as_str().unwrap_or_default() != parsed.location {
        return Some("location");
    }
    if raw["absolute_url"] != parsed.source_url
        || public_listing_url(&parsed.source_url).is_none()
        || !crate::is_public_host_url(&parsed.source_url)
    {
        return Some("destination");
    }
    None
}

fn lever_mismatch(
    source: &str,
    board: &str,
    row: &Value,
    posting: &RawPosting,
) -> Option<&'static str> {
    let namespace = if source == "lever-eu" {
        format!("lever-eu:{board}")
    } else {
        board.to_string()
    };
    if posting.source != "lever" || posting.employer_namespace != namespace {
        return Some("issuer");
    }
    let id = row["id"].as_str().filter(|id| !id.is_empty());
    if id.is_none() || id != posting.requisition_id.as_deref() {
        return Some("posting_id");
    }
    if posting.title.trim().is_empty() || row["text"] != posting.title {
        return Some("title");
    }
    if row["hostedUrl"] != posting.source_url {
        return Some("destination");
    }
    // A publisher may omit the application URL. If supplied, count a dropped
    // or rewritten value for inspection, even when policy correctly withheld it.
    if row["applyUrl"].as_str() != posting.application_url.as_deref() {
        return Some("application_link");
    }
    None
}

fn grade(
    source: &str,
    board: &str,
    body: &str,
) -> Result<(usize, BTreeMap<&'static str, usize>), String> {
    let raw: Value = serde_json::from_str(body).map_err(|e| e.to_string())?;
    let rows = if source == "greenhouse" {
        let jobs = raw["jobs"].as_array().ok_or("missing jobs")?;
        if raw["meta"]["total"].as_u64() != Some(jobs.len() as u64) {
            return Err("incomplete snapshot".into());
        }
        jobs
    } else {
        raw.as_array().ok_or("missing postings")?
    };
    if rows.is_empty() {
        return Err("empty snapshot".into());
    }
    let parsed = parse_discovery_payload(source, board, body)?;
    if rows.len() != parsed.len() {
        return Err("row count changed".into());
    }
    let mut ids = HashSet::new();
    let mut failures = BTreeMap::new();
    for (row, posting) in rows.iter().zip(&parsed) {
        let unique = !posting.identity.is_empty() && ids.insert(&posting.identity);
        let problem = if source == "greenhouse" {
            greenhouse_mismatch(board, row, posting)
        } else {
            lever_mismatch(source, board, row, posting)
        };
        if let Some(reason) = problem.or((!unique).then_some("identity")) {
            *failures.entry(reason).or_default() += 1;
        }
    }
    Ok((rows.len(), failures))
}

fn sample() -> (String, String, String, PathBuf) {
    let source = std::env::var("WAYPOINT_PROVIDER").expect("supply a provider");
    assert!(matches!(
        source.as_str(),
        "greenhouse" | "lever" | "lever-eu"
    ));
    let board = std::env::var("WAYPOINT_BOARD").expect("supply one public board slug");
    let plan = discovery_plan(&default_registry(), &source, &board).expect("permitted public feed");
    let url = if source == "greenhouse" {
        plan.url
            .strip_suffix("?content=true")
            .expect("metadata endpoint")
    } else {
        &plan.url
    };
    let root =
        PathBuf::from(std::env::var_os("WAYPOINT_SAMPLE_DIR").expect("private sample folder"))
            .canonicalize()
            .unwrap();
    let target = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .unwrap();
    assert!(root != target && root.starts_with(target) && root.is_dir());
    let path = root.join(format!("{source}-{board}.private.json"));
    (source, board, url.to_string(), path)
}

#[test]
#[ignore = "one explicit public metadata GET plus robots policy, no listing visits"]
fn capture_posting_sample() {
    let (source, board, url, path) = sample();
    assert!(!path.try_exists().unwrap(), "reuse the retained snapshot");
    let timeout = crate::LiveFetcher::for_board_discovery().timeout_ms;
    let feed = if source == "greenhouse" {
        let robots = waypoint_net::get_asset_capped(
            "https://boards-api.greenhouse.io/robots.txt",
            15000,
            super::ROBOTS_BYTES,
        )
        .unwrap();
        super::check_robots(&robots, &url, "Greenhouse").unwrap();
        std::thread::sleep(super::REQUEST_GAP);
        waypoint_net::HttpResponse::from(
            waypoint_net::get_asset_capped(&url, timeout, LIMIT).unwrap(),
        )
    } else {
        super::get_board(&url, timeout, LIMIT)
            .expect("planned Lever endpoint")
            .unwrap()
    };
    assert_eq!(feed.status, 200);
    File::create_new(path)
        .unwrap()
        .write_all(&feed.body)
        .unwrap();
    println!(
        "{board} bytes={} sha256={}",
        feed.body.len(),
        sha256_hex(&feed.body)
    );
    check(&source, &board, &feed.body);
}

#[test]
#[ignore = "requires a frozen local sample and its original SHA-256"]
fn replay_posting_sample() {
    replay(crate::Workspace::open);
}

#[cfg(all(windows, feature = "sqlcipher"))]
#[test]
#[ignore = "requires a frozen local sample, its SHA-256, SQLCipher and Windows DPAPI"]
fn replay_encrypted_posting_sample() {
    replay(crate::Workspace::open_encrypted);
}

fn replay(open: fn(&std::path::Path) -> Result<crate::Workspace, crate::WorkspaceError>) {
    let (source, board, _, path) = sample();
    assert!(fs::symlink_metadata(&path).unwrap().is_file());
    let mut body = Vec::new();
    File::open(path)
        .unwrap()
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut body)
        .unwrap();
    assert!(body.len() <= LIMIT);
    assert_eq!(
        sha256_hex(&body),
        std::env::var("WAYPOINT_SAMPLE_SHA256").unwrap()
    );
    let rows = check(&source, &board, &body);
    let raw: Value = serde_json::from_slice(&body).unwrap();
    let (listings, title, url) = if source == "greenhouse" {
        (&raw["jobs"], "title", "absolute_url")
    } else {
        (&raw, "text", "hostedUrl")
    };
    let mut supplied: Vec<_> = listings
        .as_array()
        .unwrap()
        .iter()
        .map(|r| (r[title].as_str().unwrap(), r[url].as_str().unwrap()))
        .collect();
    supplied.sort_unstable();
    let planned = discovery_plan(&default_registry(), &source, &board).unwrap();
    // Replay the retained bytes only. Greenhouse samples omit descriptions.
    let mut fixture = crate::StaticFetcher::default();
    fixture
        .routes
        .insert(planned.url, String::from_utf8(body).unwrap());
    let targets = [crate::DiscoveryTarget::new(&source, &board)];
    let dir = tempfile::tempdir().unwrap();
    let mut workspace = open(dir.path()).unwrap();
    let first = workspace.discover(&targets, &fixture, 1_798_000_000);
    println!("first import: {}", first.summary());
    assert_eq!(first.inserted, rows);
    let keys = |ws: &crate::Workspace| {
        ws.jobs()
            .unwrap()
            .into_iter()
            .map(|job| (job.id.0, (job.title, job.canonical_url, job.content_hash)))
            .collect::<BTreeMap<_, _>>()
    };
    let expected = keys(&workspace);
    assert_eq!(expected.len(), rows);
    let mut imported: Vec<_> = expected
        .values()
        .map(|(title, url, hash)| {
            assert!(hash.as_ref().is_some_and(|s| !s.is_empty()));
            (title.as_str(), url.as_deref().unwrap())
        })
        .collect();
    imported.sort_unstable();
    assert!(
        imported == supplied,
        "import changed titles or destinations"
    );
    drop(workspace);
    let mut reopened = open(dir.path()).unwrap();
    assert!(keys(&reopened) == expected, "saved job binding changed");
    let second = reopened.discover(&targets, &fixture, 1_798_000_001);
    println!("after restart: {}", second.summary());
    assert_eq!(second.unchanged, rows);
    assert_eq!(second.inserted + second.updated, 0);
    let (total, pending, bounded, missing) = reopened.duplicate_coverage_counts().unwrap();
    println!("coverage total={total} pending={pending} bounded={bounded} missing={missing}");
    assert_eq!((total, pending), (rows as u64, 0));
    assert!(keys(&reopened) == expected, "saved job binding changed");
    if source == "greenhouse" {
        check_related(&reopened, listings.as_array().unwrap());
    }
}

// Compare the union of both review surfaces to the publisher's internal
// role ID. The generic queue can also contain plausible cross-ID candidates.
fn check_related(ws: &crate::Workspace, listings: &[Value]) {
    let ids: BTreeMap<_, _> = ws
        .jobs()
        .unwrap()
        .into_iter()
        .map(|job| (job.canonical_url.unwrap(), job.id))
        .collect();
    assert_eq!(ids.len(), listings.len(), "ambiguous test URL mapping");
    // Grade the entire paged review against raw publisher rows. A different
    // internal record does not prove that two applications are appropriate.
    use waypoint_store::duplicates::PublisherRelationship::{DistinctJobs, SharedJob};
    let raw: BTreeMap<_, _> = listings
        .iter()
        .map(|row| {
            let id = &ids[row["absolute_url"].as_str().unwrap()];
            (id.as_str(), row)
        })
        .collect();
    let mut shared = 0;
    let mut different = 0;
    let mut same_title_different = 0;
    let mut different_title_shared = 0;
    let mut unknown = 0;
    for focus in ids.values() {
        let mut cursor = String::new();
        let mut seen = 0;
        loop {
            let page = ws.duplicate_review_page(focus, &cursor).unwrap();
            seen += page.pairs.len() as u64;
            for pair in page.pairs {
                assert_eq!(pair.status, "pending");
                assert!(pair.job_a < pair.job_b);
                assert!(pair.job_a == focus.as_str() || pair.job_b == focus.as_str());
                if pair.job_a != focus.as_str() {
                    continue;
                }
                let first = raw[pair.job_a.as_str()];
                let second = raw[pair.job_b.as_str()];
                let internal = |row: &Value| row["internal_job_id"].as_u64().filter(|n| *n > 0);
                let same_title = first["title"] == second["title"];
                let expected = match internal(first).zip(internal(second)) {
                    Some((a, b)) if first["id"] != second["id"] && a == b => {
                        shared += 1;
                        different_title_shared += usize::from(!same_title);
                        Some(SharedJob)
                    }
                    Some(_) if first["id"] != second["id"] => {
                        different += 1;
                        same_title_different += usize::from(same_title);
                        Some(DistinctJobs)
                    }
                    _ => {
                        unknown += 1;
                        None
                    }
                };
                assert_eq!(pair.publisher_relationship, expected);
            }
            let Some(next) = page.next_cursor else {
                assert_eq!(seen, page.total);
                break;
            };
            assert!(next > cursor);
            cursor = next;
        }
    }
    println!("pairs shared={shared} distinct={different} unknown={unknown} identical_title_distinct={same_title_different} changed_title_shared={different_title_shared}");
    let mut groups = BTreeMap::<u64, Vec<_>>::new();
    for row in listings {
        if let Some(key) = row["internal_job_id"].as_u64().filter(|id| *id != 0) {
            groups
                .entry(key)
                .or_default()
                .push(&ids[row["absolute_url"].as_str().unwrap()]);
        }
    }
    let mut proposed = 0;
    let mut related = 0;
    for group in groups.values() {
        for focus in group {
            let mut cursor = String::new();
            let mut siblings = HashSet::new();
            loop {
                let page = ws.greenhouse_related_postings(focus, &cursor).unwrap();
                for job in page.jobs {
                    assert!(job.id != **focus && group.contains(&&job.id));
                    assert!(siblings.insert(job.id));
                }
                let Some(next) = page.next_cursor else { break };
                assert!(next.0 > cursor);
                cursor = next.0;
            }
            for other in group.iter().filter(|id| *id != focus) {
                if siblings.contains(*other) {
                    related += 1;
                } else {
                    assert!(
                        ws.pending_duplicate_pair(focus, other).unwrap(),
                        "missing sibling in both review surfaces"
                    );
                    proposed += 1;
                }
            }
        }
    }
    println!("directed reviews generic={proposed} related={related}");
}

fn check(source: &str, board: &str, bytes: &[u8]) -> usize {
    let (rows, failures) = grade(source, board, std::str::from_utf8(bytes).unwrap()).unwrap();
    println!("{board} rows={rows} first_failures={failures:?}");
    assert!(failures.is_empty());
    rows
}

#[test]
fn distinguishes_missing_destination_and_incomplete_board() {
    let fixture = r#"{"meta":{"total":2},"jobs":[
        {"id":1,"title":"Αναλυτής","absolute_url":"https://example.org/1"},
        {"id":2,"title":"Αναλυτής","absolute_url":""}]}"#;
    let (rows, failures) = grade("greenhouse", "example", fixture).unwrap();
    assert_eq!(rows, 2);
    assert_eq!(failures, BTreeMap::from([("destination", 1)]));
    assert!(grade(
        "greenhouse",
        "example",
        &fixture.replace("total\":2", "total\":3")
    )
    .is_err());
    assert!(grade(
        "greenhouse",
        "example",
        &fixture.replace("id\":2", "id\":1")
    )
    .is_err());
}

#[test]
fn distinguishes_omitted_and_unrelated_application_links() {
    let fixture = r#"[{"id":"one","text":"Analyst","hostedUrl":"https://jobs.eu.lever.co/example/one"},
    {"id":"two","text":"Analyst","hostedUrl":"https://jobs.eu.lever.co/example/two",
    "applyUrl":"https://jobs.eu.lever.co/example/one/apply"}]"#;
    let (rows, failures) = grade("lever-eu", "example", fixture).unwrap();
    assert_eq!(rows, 2);
    assert_eq!(failures, BTreeMap::from([("application_link", 1)]));
    assert!(grade("lever", "example", fixture).is_err());
}

/// Mask the name, title and requisition so only the exact published link
/// can explain a comparison. No application address is ever opened.
#[cfg(all(windows, feature = "sqlcipher"))]
#[test]
#[ignore = "requires a hash-bound frozen Lever feed and encrypted Windows workspace"]
fn replay_application_copies() {
    use waypoint_domain::{ApplicationState, JobIdentityId};
    use waypoint_store::StoredJob;
    let (source, board, _, path) = sample();
    assert!(matches!(source.as_str(), "lever" | "lever-eu"));
    assert!(fs::symlink_metadata(&path).unwrap().is_file());
    let mut body = Vec::new();
    File::open(path)
        .unwrap()
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut body)
        .unwrap();
    assert!(body.len() <= LIMIT);
    assert_eq!(
        sha256_hex(&body),
        std::env::var("WAYPOINT_SAMPLE_SHA256").unwrap()
    );
    let count = check(&source, &board, &body);
    let records: Vec<Value> = serde_json::from_slice(&body).unwrap();
    let plan = discovery_plan(&default_registry(), &source, &board).unwrap();
    let fixture =
        crate::StaticFetcher::default().route(&plan.url, std::str::from_utf8(&body).unwrap());
    let targets = [crate::DiscoveryTarget::new(&source, &board)];
    let mut totals = [0; 2];
    for (run, links_first) in [false, true].into_iter().enumerate() {
        let folder = tempfile::tempdir().unwrap();
        let mut ws = crate::Workspace::open_encrypted(folder.path()).unwrap();
        let feed = |ws: &mut crate::Workspace| {
            assert_eq!(
                ws.discover(&targets, &fixture, 1_798_000_000).inserted,
                count
            )
        };
        if !links_first {
            feed(&mut ws);
        }
        for (i, row) in records.iter().enumerate() {
            let url = row["applyUrl"].as_str().unwrap();
            assert_ne!(url, row["hostedUrl"].as_str().unwrap());
            let job = StoredJob {
                id: JobIdentityId::new(format!("manual-{}", sha256_hex(url.as_bytes()))).unwrap(),
                title: format!("Title{i}"),
                employer: format!("Masked{i}"),
                location: String::new(),
                state: ApplicationState::Discovered,
                canonical_url: Some(url.into()),
                content_hash: None,
                first_seen: None,
                last_seen: None,
                remote: false,
                source: "manual".into(),
                requisition_id: None,
                posted_at: None,
            };
            ws.import_manual_job(job, None).unwrap();
        }
        if links_first {
            feed(&mut ws);
        }
        drop(ws);
        let mut ws = crate::Workspace::open_encrypted(folder.path()).unwrap();
        assert_eq!(
            ws.discover(&targets, &fixture, 1_798_000_001).unchanged,
            count
        );
        let ids: BTreeMap<_, _> = ws
            .jobs()
            .unwrap()
            .into_iter()
            .map(|j| (j.canonical_url.unwrap(), j.id))
            .collect();
        assert_eq!(ids.len(), 2 * count);
        let mut unexpected = 0;
        for row in &records {
            let listing = &ids[row["hostedUrl"].as_str().unwrap()];
            let link = &ids[row["applyUrl"].as_str().unwrap()];
            let page = ws.duplicate_review_page(link, "").unwrap();
            assert!(page.next_cursor.is_none());
            for pair in page.pairs {
                assert_eq!(pair.status, "pending");
                if pair.job_a == listing.as_str() || pair.job_b == listing.as_str() {
                    assert_eq!(
                        pair.publisher_relationship,
                        Some(waypoint_store::duplicates::PublisherRelationship::ApplicationLink)
                    );
                    totals[run] += 1;
                } else {
                    unexpected += 1;
                }
            }
        }
        println!(
            "links_first={links_first} matched={} expected={count} unexpected={unexpected}",
            totals[run]
        );
        assert_eq!(unexpected, 0);
    }
    assert_eq!(totals, [count, count]);
}
