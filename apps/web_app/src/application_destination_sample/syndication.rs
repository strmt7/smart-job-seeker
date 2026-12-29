//! Offline comparison of independent saved links with a publisher feed.
//! The publisher URL is a label only. It must never enter the saved-link input.
use super::{approved_route, frozen_board};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use waypoint_domain::{sha256_hex, JobIdentityId};
use waypoint_workspace::{default_registry, DiscoveryTarget, StaticFetcher, Workspace};

#[derive(Default, Debug)]
struct Counts {
    linked: usize,
    first_page: usize,
    found: usize,
    sibling: usize,
    other_record: usize,
    unclassified: usize,
    between_links: usize,
    busiest: usize,
}

fn review(
    ws: &Workspace,
    key: &JobIdentityId,
    target: &JobIdentityId,
    records: &BTreeMap<&str, Option<u64>>,
    counts: &mut Counts,
) {
    counts.linked += 1;
    let mut cursor = String::new();
    let mut seen = BTreeSet::new();
    loop {
        let page = ws.duplicate_review_page(key, &cursor).unwrap();
        for pair in page.pairs {
            assert_eq!(pair.status, "pending");
            assert!(pair.preferred_job.is_none());
            let other = if pair.job_a == key.as_str() {
                pair.job_b
            } else {
                assert_eq!(pair.job_b, key.as_str());
                pair.job_a
            };
            assert!(seen.insert(other.clone()));
            if other == target.as_str() {
                counts.found += 1;
                counts.first_page += usize::from(cursor.is_empty());
            } else {
                match (records[target.as_str()], records.get(other.as_str())) {
                    (_, None) => counts.between_links += 1,
                    (Some(a), Some(Some(b))) if a == *b => counts.sibling += 1,
                    (Some(_), Some(Some(_))) => counts.other_record += 1,
                    _ => counts.unclassified += 1,
                }
            }
        }
        let Some(next) = page.next_cursor else {
            assert_eq!(page.total, seen.len() as u64);
            break;
        };
        assert!(next > cursor);
        cursor = next;
    }
    counts.busiest = counts.busiest.max(seen.len());
}

#[test]
#[ignore = "requires frozen publisher and independent job feeds under target"]
fn replay_linked_listings() {
    let board = std::env::var("WAYPOINT_BOARD").unwrap();
    let (root, _, raw) = frozen_board("greenhouse", &board);
    let posts = raw["jobs"].as_array().unwrap();
    let mut links = BTreeMap::new();
    let mut missing = 0;
    for (index, digest) in std::env::var("WAYPOINT_LINK_DIGESTS")
        .unwrap()
        .split(',')
        .enumerate()
    {
        let path = root.join(format!("source{index}.private.json"));
        let meta = fs::symlink_metadata(&path).unwrap();
        assert!(meta.is_file() && meta.len() <= waypoint_net::DEFAULT_MAX_BYTES as u64);
        let bytes = fs::read(path).unwrap();
        assert_eq!(sha256_hex(&bytes), digest);
        let feed: Value = serde_json::from_slice(&bytes).unwrap();
        for item in feed["jobs"].as_array().unwrap() {
            let label = item["listingUrl"].as_str().unwrap();
            if !label.contains(&format!("/{board}/jobs/")) {
                continue;
            }
            let Some(post) = posts.iter().find(|p| p["absolute_url"] == label) else {
                missing += 1;
                continue;
            };
            assert!(approved_route(&board, post["id"].as_u64().unwrap(), label));
            let address = item["url"].as_str().unwrap();
            assert!(address.starts_with("https://applyguy.ai/jobs?"));
            let input = json!({"url":address, "employer":item["company"],
                "title":item["title"], "location":item["location"]});
            assert!(links
                .insert(address.to_owned(), (label.to_owned(), input))
                .is_none());
        }
    }
    assert!(!links.is_empty());
    let plan =
        waypoint_connectors::discovery_plan(&default_registry(), "greenhouse", &board).unwrap();
    let fixture = StaticFetcher::default().route(&plan.url, &raw.to_string());
    let targets = [DiscoveryTarget::new("greenhouse", &board)];
    for links_first in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::open_encrypted(dir.path()).unwrap();
        if !links_first {
            assert_eq!(ws.discover(&targets, &fixture, 1).inserted, posts.len());
        }
        for (_, input) in links.values() {
            assert_eq!(
                crate::manual_job::add(&mut ws, input, 2).unwrap()["existing"],
                false
            );
        }
        if links_first {
            assert_eq!(ws.discover(&targets, &fixture, 3).inserted, posts.len());
        }
        drop(ws);
        let mut ws = Workspace::open_encrypted(dir.path()).unwrap();
        assert_eq!(ws.discover(&targets, &fixture, 4).unchanged, posts.len());
        let saved: BTreeMap<_, _> = ws
            .jobs()
            .unwrap()
            .into_iter()
            .map(|job| (job.canonical_url.unwrap(), job.id))
            .collect();
        assert_eq!(saved.len(), posts.len() + links.len());
        let records = posts
            .iter()
            .map(|p| {
                (
                    saved[p["absolute_url"].as_str().unwrap()].as_str(),
                    p["internal_job_id"].as_u64(),
                )
            })
            .collect();
        let mut counts = Counts::default();
        for (address, (label, input)) in &links {
            let repeated = crate::manual_job::add(&mut ws, input, 5).unwrap();
            assert_eq!(repeated["existing"], true);
            assert_eq!(repeated["id"], saved[address].as_str());
            review(&ws, &saved[address], &saved[label], &records, &mut counts);
        }
        println!("links_first={links_first} missing={missing} {counts:?}");
    }
}
