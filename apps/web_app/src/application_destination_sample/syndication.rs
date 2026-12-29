//! Offline comparison of independent saved links with a publisher feed.
//! The publisher URL is a label only. It must never enter the saved-link input.
use super::{approved_route, frozen_board, read};
use crate::workspace_read::Read;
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
    let title = ws.job(key).unwrap().unwrap().title;
    let mut cursor = String::new();
    let mut seen = BTreeSet::new();
    loop {
        let page = read(
            ws,
            Read::Duplicates {
                job: key.clone(),
                after: cursor.clone(),
                related: false,
            },
        );
        let pairs = page["pairs"].as_array().unwrap();
        let mut rankings = Vec::new();
        let mut expected = None;
        for pair in pairs {
            assert_eq!(pair["status"], "pending");
            assert!(pair["preferred_job"].is_null() && pair["previous_decision"].is_null());
            let other = pair["other"]["id"].as_str().unwrap();
            assert!(
                (pair["job_a"] == key.as_str() && pair["job_b"] == other)
                    || (pair["job_b"] == key.as_str() && pair["job_a"] == other)
            );
            assert!(seen.insert(other.to_owned()));
            if other == target.as_str() {
                expected = Some(rankings.len());
            }
            let overlap = pair["title_overlap"].as_u64().unwrap();
            assert!(overlap <= 100);
            rankings.push((
                title.trim() == pair["other"]["title"].as_str().unwrap().trim(),
                overlap,
            ));
            if other == target.as_str() {
                counts.found += 1;
                counts.first_page += usize::from(cursor.is_empty());
            } else {
                match (records[target.as_str()], records.get(other)) {
                    (_, None) => counts.between_links += 1,
                    (Some(a), Some(Some(b))) if a == *b => counts.sibling += 1,
                    (Some(_), Some(Some(_))) => counts.other_record += 1,
                    _ => counts.unclassified += 1,
                }
            }
        }
        if let Some(position) = expected {
            // Emit only title signals in server order, never source text, links or IDs.
            println!(
                "rank {}",
                json!({"page_offset":seen.len()-pairs.len(),"target":position,"signals":rankings})
            );
        }
        let Some(next) = page["next_cursor"].as_str() else {
            assert!(page["next_cursor"].is_null());
            assert_eq!(page["total"], seen.len() as u64);
            break;
        };
        assert!(next > cursor.as_str());
        cursor = next.to_owned();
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
        assert_eq!(digest.len(), 64);
        assert!(digest.bytes().all(|c| c.is_ascii_hexdigit()));
        let by_hash = root.join(format!("links-{digest}.private.json"));
        let path = if by_hash.exists() {
            by_hash
        } else {
            root.join(format!("source{index}.private.json"))
        };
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
            assert!(
                address.starts_with("https://applyguy.ai/jobs?")
                    || address.starts_with("https://headcountlabs.com/catalog/jobs/")
            );
            let input = json!({"url":address, "employer":item["company"],
                "title":item["title"], "location":item["location"]});
            assert!(links
                .insert(address.to_owned(), (label.to_owned(), input))
                .is_none());
        }
    }
    assert!(!links.is_empty());
    // Predeclared stress case. Keep the copied title intact and prefix its
    // own first location component, a frequent variation in listing headings.
    let variant = std::env::var("WAYPOINT_LINK_VARIATION").unwrap_or_default();
    if !variant.is_empty() {
        assert_eq!(variant, "place");
        for (_, input) in links.values_mut() {
            let city = input["location"]
                .as_str()
                .unwrap()
                .split([',', ';'])
                .next()
                .unwrap()
                .trim();
            assert!(!city.is_empty());
            input["title"] = json!(format!(
                "{city} – {}",
                input["title"].as_str().unwrap().trim()
            ));
        }
    }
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
        println!("links_first={links_first} missing={missing} variant={variant} {counts:?}");
    }
}

#[test]
fn title_overlap_uses_current_titles_and_preserves_distinct_languages() {
    let mut ws = Workspace::in_memory().unwrap();
    let mut add = |title: &str, slug: &str| {
        let input = json!({"title":title,"employer":"Example Studio",
            "location":"Αθήνα","url":format!("https://example.invalid/{slug}")});
        let saved = crate::manual_job::add(&mut ws, &input, 1).unwrap();
        JobIdentityId::new(saved["id"].as_str().unwrap()).unwrap()
    };
    let current = add("Sr. C++ Developer 2", "main");
    let similar = add("Senior C++ Engineer II – Αθήνα", "similar");
    let different = add("Senior C# Engineer II", "different");
    for (a, b, score) in [
        (&current, &similar, 100),
        (&similar, &current, 100),
        (&current, &different, 75),
    ] {
        let page = read(
            &ws,
            Read::Duplicates {
                job: a.clone(),
                after: String::new(),
                related: false,
            },
        );
        let pair = page["pairs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["other"]["id"] == b.as_str())
            .unwrap();
        assert_eq!(pair["title_overlap"], score);
        assert_eq!(pair["status"], "pending");
        assert!(pair["preferred_job"].is_null());
    }
}
