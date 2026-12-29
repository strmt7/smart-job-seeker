//! Offline grade for all saved text, including list sections and closing terms.
use super::frozen_board;
use crate::workspace_read::Read;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use waypoint_domain::sha256_hex;
use waypoint_workspace::{default_registry, DiscoveryTarget, StaticFetcher, Workspace};

fn read(ws: &Workspace, operation: Read) -> Value {
    let mut response = Vec::new();
    operation.reply(ws, &mut response).unwrap();
    let raw = std::str::from_utf8(&response).unwrap();
    let (headers, body) = raw.split_once("\r\n\r\n").unwrap();
    assert!(headers.starts_with("HTTP/1.1 200 OK"));
    serde_json::from_str(body).unwrap()
}

fn check_description(row: &Value, id: &str, digest: &str) {
    assert_eq!(row["job_id"], id);
    assert_eq!(row["truncated"], false);
    assert_eq!(
        sha256_hex(row["description"].as_str().unwrap().as_bytes()),
        digest
    );
}

#[test]
#[ignore = "requires a frozen Lever board and an independent normalized text digest"]
fn replay_saved_descriptions() {
    let provider = std::env::var("WAYPOINT_PROVIDER").unwrap();
    assert!(matches!(provider.as_str(), "lever" | "lever-eu"));
    let board = std::env::var("WAYPOINT_BOARD").unwrap();
    let expected = std::env::var("WAYPOINT_TEXT_SHA256").unwrap();
    let (_, _, raw) = frozen_board(&provider, &board);
    let count = raw.as_array().unwrap().len();
    assert!(count > 0);
    let plan = waypoint_connectors::discovery_plan(&default_registry(), &provider, &board).unwrap();
    let fixture = StaticFetcher::default().route(&plan.url, &raw.to_string());
    drop(raw);
    let targets = [DiscoveryTarget::new(&provider, &board)];
    let dir = tempfile::tempdir().unwrap();
    let mut ws = Workspace::open_encrypted(dir.path()).unwrap();
    assert_eq!(ws.discover(&targets, &fixture, 1).inserted, count);
    let jobs = ws.jobs().unwrap();
    assert_eq!(jobs.len(), count);
    let mut labeled = Vec::new();
    let mut digests = BTreeMap::new();
    for job in &jobs {
        let description = ws.job_description(&job.id).unwrap().unwrap();
        let normalized = description.split_whitespace().collect::<Vec<_>>().join(" ");
        let address = job.canonical_url.as_ref().unwrap();
        labeled.push(sha256_hex(format!("{address}\n{normalized}").as_bytes()));
        digests.insert(job.id.as_str(), sha256_hex(description.as_bytes()));
    }
    labeled.sort_unstable();
    assert_eq!(sha256_hex(labeled.concat().as_bytes()), expected);
    drop(ws);
    let mut ws = Workspace::open_encrypted(dir.path()).unwrap();
    assert_eq!(ws.discover(&targets, &fixture, 2).unchanged, count);
    let by_id: BTreeMap<_, _> = jobs.iter().map(|j| (j.id.as_str(), j)).collect();
    let mut checked = BTreeSet::new();
    for job in &jobs {
        let id = job.id.as_str();
        let value = read(
            &ws,
            Read::ListingDescription {
                job: job.id.clone(),
                content_hash: job.content_hash.clone(),
            },
        );
        check_description(&value, id, &digests[id]);
        let page = ws.duplicate_review_page(&job.id, "").unwrap();
        if let Some(pair) = page.pairs.first() {
            let other = by_id[if pair.job_a == id {
                pair.job_b.as_str()
            } else {
                pair.job_a.as_str()
            }];
            let both = read(
                &ws,
                Read::DuplicateDescriptions {
                    job: job.id.clone(),
                    other: other.id.clone(),
                    revision: pair.revision,
                    content_hash: job.content_hash.clone(),
                    other_hash: other.content_hash.clone(),
                },
            );
            assert_eq!(both["revision"], pair.revision);
            check_description(&both["first"], id, &digests[id]);
            check_description(
                &both["second"],
                other.id.as_str(),
                &digests[other.id.as_str()],
            );
            checked.insert((pair.job_a.clone(), pair.job_b.clone()));
        }
    }
    println!("full_text={count} unique_comparisons={}", checked.len());
}

#[test]
fn refreshed_text_updates_board_copies_but_retains_a_reviewed_description() {
    use serde_json::json;
    use waypoint_domain::ApplicationState;
    let plan =
        waypoint_connectors::discovery_plan(&default_registry(), "lever", "spotify").unwrap();
    let targets = [DiscoveryTarget::new("lever", "spotify")];
    let fetch = |fragment: &str| {
        let jobs: Vec<_> = ["one","two"].into_iter().map(|id|json!({
            "id":id,"text":"Designer","hostedUrl":format!("https://jobs.lever.co/spotify/{id}"),
            "lists":[{"text":"Compensation","content":format!("<li>EUR {fragment}</li>")}]
        })).collect();
        StaticFetcher::default().route(&plan.url, &serde_json::to_string(&jobs).unwrap())
    };
    let dir = tempfile::tempdir().unwrap();
    let mut ws = Workspace::open_encrypted(dir.path()).unwrap();
    assert_eq!(ws.discover(&targets, &fetch("4 8,000"), 1).inserted, 2);
    let jobs = ws.jobs().unwrap();
    let (a, b) = (&jobs[0].id, &jobs[1].id);
    ws.set_state(a, ApplicationState::Shortlisted).unwrap();
    ws.replace_reviewed_description(
        b,
        Some("Compensation\nEUR 4 8,000"),
        "Reviewed locally",
        "2",
    )
    .unwrap();
    let previous = ws.pending_duplicate_pair_revision(a, b).unwrap().unwrap();
    drop(ws);
    let mut ws = Workspace::open_encrypted(dir.path()).unwrap();
    let corrected = fetch("4<span>8,000</span>");
    let report = ws.discover(&targets, &corrected, 3);
    assert_eq!((report.updated, report.kept_saved_descriptions), (2, 1));
    assert_eq!(
        ws.job_description(a).unwrap().as_deref(),
        Some("Compensation\nEUR 48,000")
    );
    assert_eq!(
        ws.job_description(b).unwrap().as_deref(),
        Some("Reviewed locally")
    );
    assert_eq!(
        ws.job(a).unwrap().unwrap().state,
        ApplicationState::Shortlisted
    );
    assert_ne!(
        ws.job(a).unwrap().unwrap().content_hash,
        jobs[0].content_hash
    );
    assert!(!ws
        .decide_duplicate_at_revision(a, b, false, previous)
        .unwrap());
    assert_eq!(ws.discover(&targets, &corrected, 4).unchanged, 2);
    assert_eq!(
        ws.job_description(b).unwrap().as_deref(),
        Some("Reviewed locally")
    );
}
