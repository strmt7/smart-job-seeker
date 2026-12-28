//! Pipeline tests. These are the product's honesty contract: every failure
//! mode must be *reported*, never silently converted into an empty result.

use super::*;
use waypoint_search::{CampaignConstraints, Freshness};

const GH_URL: &str = "https://boards-api.greenhouse.io/v1/boards/vercel/jobs?content=true";
const LEVER_URL: &str = "https://api.lever.co/v0/postings/spotify?mode=json";
const ASHBY_URL: &str =
    "https://api.ashbyhq.com/posting-api/job-board/ashby?includeCompensation=true";

fn greenhouse_payload(title: &str) -> String {
    format!(
        r#"{{"jobs":[
          {{"id":401,"title":"{title}","absolute_url":"https://boards.greenhouse.io/vercel/jobs/401",
            "location":{{"name":"Remote"}},"updated_at":"2026-09-20T10:00:00Z"}},
          {{"id":402,"title":"Data Engineer","absolute_url":"https://boards.greenhouse.io/vercel/jobs/402",
            "location":{{"name":"Berlin, Germany"}},"updated_at":"2026-09-21T10:00:00Z"}}
        ]}}"#
    )
}

fn lever_payload() -> String {
    // Field names mirror Lever's real payload (camelCase).
    r#"[{"id":"lv-1","text":"Site Reliability Engineer","hostedUrl":"https://jobs.lever.co/spotify/lv-1",
        "categories":{"location":"Stockholm"},"workplaceType":"remote","createdAt":1758900000000}]"#
        .to_string()
}

fn ashby_payload() -> String {
    // Field names mirror Ashby's real payload (camelCase).
    r#"{"jobs":[{"id":"ab-1","title":"Rust Platform Engineer","jobUrl":"https://jobs.ashbyhq.com/ashby/ab-1",
        "location":"Zurich","isRemote":false,"publishedAt":"2026-09-19"}]}"#
        .to_string()
}

fn fetcher_all() -> StaticFetcher {
    StaticFetcher::default()
        .route(GH_URL, &greenhouse_payload("Backend Engineer"))
        .route(LEVER_URL, &lever_payload())
        .route(ASHBY_URL, &ashby_payload())
}

#[test]
fn fetched_board_rolls_back_changes_to_existing_and_new_jobs_with_the_receipt() {
    let directory = tempfile::tempdir().unwrap();
    let mut ws = Workspace::open(directory.path()).unwrap();
    let target = DiscoveryTarget::new("greenhouse", "vercel");
    let original = r#"{"jobs":[{"id":401,"title":"Original role","content":"Original duties","absolute_url":"https://boards.greenhouse.io/vercel/jobs/401"}]}"#;
    ws.import_fetched_board(&target, GH_URL, Ok(original.into()), 100, |outcome| {
        assert_eq!(outcome.inserted, 1);
        Ok(((), Some("original board".into())))
    })
    .unwrap();
    let job = ws.jobs().unwrap().remove(0);
    ws.set_state(&job.id, ApplicationState::Shortlisted)
        .unwrap();
    let updated = greenhouse_payload("Revised role");
    let mut processed = 0;
    let error = ws.import_fetched_board_with_progress(
        &target,
        GH_URL,
        Ok(updated.clone()),
        101,
        || processed += 1,
        |outcome| {
            assert_eq!((outcome.inserted, outcome.updated), (1, 1));
            Ok(((), Some(String::new()))) // Refused after the job and observation writes.
        },
    );
    assert!(error.is_err());
    assert_eq!(processed, 2);
    assert_eq!(ws.last_outcome().unwrap().parsed, 1);
    drop(ws);

    let mut reopened = Workspace::open(directory.path()).unwrap();
    assert_eq!(reopened.job_count().unwrap(), 1);
    let retained = reopened.job(&job.id).unwrap().unwrap();
    assert_eq!(retained.state, ApplicationState::Shortlisted);
    assert_eq!(retained.title, job.title);
    assert_eq!(retained.content_hash, job.content_hash);
    assert_eq!(retained.last_seen, job.last_seen);
    assert_eq!(
        reopened.job_description(&job.id).unwrap().as_deref(),
        Some("Original duties")
    );
    assert_eq!(
        reopened
            .latest_board_discovery_checkpoint()
            .unwrap()
            .as_deref(),
        Some("original board")
    );

    let mismatch = reopened
        .import_fetched_board(&target, LEVER_URL, Ok(updated.clone()), 102, |outcome| {
            Ok((outcome.clone(), None))
        })
        .unwrap();
    assert_eq!(mismatch.fetched, 0);
    assert_eq!(
        mismatch.coverage.sources[0].state,
        SourceFetchState::NetworkError
    );
    assert_eq!(reopened.job_count().unwrap(), 1);
    reopened
        .import_fetched_board(&target, GH_URL, Ok(updated), 103, |outcome| {
            assert_eq!((outcome.inserted, outcome.updated), (1, 1));
            Ok(((), Some("retried board".into())))
        })
        .unwrap();
    assert_eq!(reopened.job_count().unwrap(), 2);
    assert_eq!(
        reopened.job(&job.id).unwrap().unwrap().state,
        ApplicationState::Shortlisted
    );
}

#[test]
fn rediscovery_clears_legacy_greenhouse_update_date_without_changing_state() {
    let mut ws = Workspace::in_memory().unwrap();
    let targets = [DiscoveryTarget::new("greenhouse", "vercel")];
    let fetcher = StaticFetcher::default().route(GH_URL, &greenhouse_payload("Engineer"));
    assert_eq!(ws.discover(&targets, &fetcher, 100).inserted, 2);
    let mut job = ws
        .jobs()
        .unwrap()
        .into_iter()
        .find(|j| j.title == "Engineer")
        .unwrap();
    job.posted_at = Some("2026-09-20T10:00:00Z".into());
    job.requisition_id = Some("401".into());
    job.state = ApplicationState::Shortlisted;
    ws.store.upsert_job(&job).unwrap();
    assert_eq!(ws.discover(&targets, &fetcher, 101).unchanged, 2);
    let refreshed = ws.store.get_job(&job.id).unwrap().unwrap();
    assert_eq!(refreshed.posted_at, None);
    assert_eq!(refreshed.requisition_id, None);
    assert_eq!(refreshed.state, ApplicationState::Shortlisted);
    assert_eq!(refreshed.content_hash, job.content_hash);
}

#[test]
fn greenhouse_requisition_is_distinct_from_listing_identity_on_refresh() {
    let mut ws = Workspace::in_memory().unwrap();
    let targets = [DiscoveryTarget::new("greenhouse", "vercel")];
    let before = r#"{"jobs":[{"id":401,"title":"Engineer","absolute_url":"https://boards.greenhouse.io/vercel/jobs/401"}]}"#;
    let after = r#"{"jobs":[{"id":401,"requisition_id":"REQ-42","title":"Engineer","absolute_url":"https://boards.greenhouse.io/vercel/jobs/401"},{"id":402,"requisition_id":"REQ-42","title":"Engineer II","absolute_url":"https://boards.greenhouse.io/vercel/jobs/402"}]}"#;
    let fetcher = StaticFetcher::default().route(GH_URL, before);
    assert_eq!(ws.discover(&targets, &fetcher, 100).inserted, 1);
    let original = ws.jobs().unwrap().remove(0).id;
    let fetcher = StaticFetcher::default().route(GH_URL, after);
    let result = ws.discover(&targets, &fetcher, 101);
    assert_eq!(result.inserted, 1);
    assert_eq!(result.unchanged, 1);
    let jobs = ws.jobs().unwrap();
    assert_eq!(jobs.len(), 2);
    assert!(jobs
        .iter()
        .all(|job| job.requisition_id.as_deref() == Some("REQ-42")));
    assert!(jobs.iter().any(|job| job.id == original));
    assert_eq!(ws.possible_duplicates().unwrap().len(), 1);
}

#[test]
fn greenhouse_refresh_retains_a_saved_requisition_when_the_same_post_omits_it() {
    let directory = tempfile::tempdir().unwrap();
    let mut ws = Workspace::open(directory.path()).unwrap();
    let target = DiscoveryTarget::new("greenhouse", "vercel");
    let mut payload = serde_json::json!({"jobs":[{"id":401,"title":"Ingénieur",
        "company_name":"Société fictive", "requisition_id":"See Opening ID", "content":"Original duties",
        "absolute_url":"https://boards.greenhouse.io/vercel/jobs/401"}]});
    let refresh = |ws: &mut Workspace, payload: &serde_json::Value, time| {
        ws.import_fetched_board(&target, GH_URL, Ok(payload.to_string()), time, |outcome| {
            Ok(((outcome.inserted, outcome.updated, outcome.unchanged), None))
        })
        .unwrap()
    };
    assert_eq!(refresh(&mut ws, &payload, 100), (1, 0, 0));
    let mut saved = ws.jobs().unwrap().remove(0);
    saved.requisition_id = Some("REQ-42".into());
    assert!(ws.add_requisition_and_refresh(&saved).unwrap());
    ws.set_state(&saved.id, ApplicationState::Shortlisted)
        .unwrap();
    ws.set_job_visibility(&saved.id, true, 0).unwrap();

    assert_eq!(refresh(&mut ws, &payload, 101), (0, 0, 1));
    assert_eq!(
        ws.job(&saved.id)
            .unwrap()
            .unwrap()
            .requisition_id
            .as_deref(),
        Some("REQ-42")
    );
    payload["jobs"][0]["content"] = serde_json::json!("Current duties");
    payload["jobs"][0]["title"] = serde_json::json!("Inge\u{301}nieur");
    payload["jobs"][0]["requisition_id"] = serde_json::Value::Null;
    assert_eq!(refresh(&mut ws, &payload, 102), (0, 1, 0));
    assert_eq!(
        ws.job(&saved.id)
            .unwrap()
            .unwrap()
            .requisition_id
            .as_deref(),
        Some("REQ-42")
    );
    drop(ws);

    let mut ws = Workspace::open(directory.path()).unwrap();
    let job = ws.job(&saved.id).unwrap().unwrap();
    assert_eq!(job.requisition_id.as_deref(), Some("REQ-42"));
    assert_eq!(job.state, ApplicationState::Shortlisted);
    assert!(ws.job_visibility(&saved.id).unwrap().unwrap().archived);
    assert_eq!(
        ws.job_description(&saved.id).unwrap().as_deref(),
        Some("Current duties")
    );

    payload["jobs"][0]["requisition_id"] = serde_json::json!("REQ-43");
    assert_eq!(refresh(&mut ws, &payload, 103), (0, 0, 1));
    assert_eq!(
        ws.job(&saved.id)
            .unwrap()
            .unwrap()
            .requisition_id
            .as_deref(),
        Some("REQ-43")
    );
    payload["jobs"][0]["requisition_id"] = serde_json::Value::Null;
    payload["jobs"][0]["title"] = serde_json::json!("Technicien");
    assert_eq!(refresh(&mut ws, &payload, 104), (0, 1, 0));
    assert_eq!(ws.job(&saved.id).unwrap().unwrap().requisition_id, None);
    assert_eq!(ws.job_count().unwrap(), 1);
}

#[test]
fn greenhouse_duplicate_review_compares_the_board_job_without_merging_postings() {
    use waypoint_store::duplicates::PublisherRelationship::{DistinctJobs, SharedJob};

    let directory = tempfile::tempdir().unwrap();
    let mut ws = Workspace::open(directory.path()).unwrap();
    let target = [DiscoveryTarget::new("greenhouse", "vercel")];
    let mut payload = serde_json::json!({"jobs":[
        {"id":401, "title":"Calibration Engineer", "absolute_url":"https://boards.greenhouse.io/vercel/jobs/401"},
        {"id":402, "title":"Production Scientist", "absolute_url":"https://boards.greenhouse.io/vercel/jobs/402"}
    ]});
    let refresh = |ws: &mut Workspace, payload: &serde_json::Value, time| {
        ws.discover(
            &target,
            &StaticFetcher::default().route(GH_URL, &payload.to_string()),
            time,
        )
    };
    assert_eq!(refresh(&mut ws, &payload, 100).inserted, 2);
    let mut posts = ws.jobs().unwrap();
    posts.sort_by(|first, second| first.title.cmp(&second.title));
    let first = &posts[0].id;
    let second = &posts[1].id;
    assert_ne!(first, second);
    ws.set_state(first, ApplicationState::Shortlisted).unwrap();
    ws.set_job_visibility(first, true, 0).unwrap();
    let pair = |ws: &Workspace| ws.select_duplicate_pair(second, first).unwrap().unwrap();
    let before = pair(&ws);
    assert!(before.publisher_relationship.is_none());
    assert!(!before.reason.contains("Greenhouse board"));

    payload["jobs"][0]["internal_job_id"] = serde_json::json!(9001);
    payload["jobs"][1]["internal_job_id"] = serde_json::json!(9001);
    assert_eq!(refresh(&mut ws, &payload, 101).unchanged, 2);
    let matching = pair(&ws);
    assert_eq!(matching.status, "pending");
    assert_eq!(
        ws.pending_duplicate_review(first, second)
            .unwrap()
            .unwrap()
            .publisher_relationship,
        Some(SharedJob)
    );
    assert_eq!(
        ws.pending_duplicate_review(second, first)
            .unwrap()
            .unwrap()
            .publisher_relationship,
        Some(SharedJob)
    );
    assert!(matching
        .reason
        .contains("separate postings to the same job"));
    assert!(!ws
        .decide_duplicate_at_revision(first, second, true, before.revision)
        .unwrap());
    assert_eq!(refresh(&mut ws, &payload, 102).unchanged, 2);
    assert_eq!(pair(&ws).revision, matching.revision);
    assert!(ws
        .decide_duplicate_at_revision(first, second, false, matching.revision)
        .unwrap());

    payload["jobs"][1]["internal_job_id"] = serde_json::json!(9002);
    assert_eq!(refresh(&mut ws, &payload, 103).unchanged, 2);
    let distinct = pair(&ws);
    assert_eq!(distinct.status, "different");
    assert_eq!(distinct.publisher_relationship, Some(DistinctJobs));
    assert!(ws
        .pending_duplicate_review(first, second)
        .unwrap()
        .is_none());
    assert!(distinct
        .reason
        .contains("links these postings to different jobs"));
    assert!(distinct.revision > matching.revision);
    drop(ws);

    let mut ws = Workspace::open(directory.path()).unwrap();
    assert_eq!(pair(&ws).revision, distinct.revision);
    assert_eq!(pair(&ws).reason, distinct.reason);
    payload["jobs"][1]["internal_job_id"] = serde_json::Value::Null;
    assert_eq!(refresh(&mut ws, &payload, 104).unchanged, 2);
    let missing = pair(&ws);
    assert_eq!(missing.status, "different");
    assert!(!missing.reason.contains("Greenhouse board"));
    assert!(missing.revision > distinct.revision);
    assert_eq!(ws.job_count().unwrap(), 2);
    for saved in &posts {
        assert_eq!(
            ws.job(&saved.id).unwrap().unwrap().canonical_url,
            saved.canonical_url
        );
    }
    assert_eq!(
        ws.job(first).unwrap().unwrap().state,
        ApplicationState::Shortlisted
    );
    assert!(ws.job_visibility(first).unwrap().unwrap().archived);

    let other_board = [DiscoveryTarget::new("greenhouse", "fictional")];
    let other_url = "https://boards-api.greenhouse.io/v1/boards/fictional/jobs?content=true";
    let other = r#"{"jobs":[{"id":403,"internal_job_id":9001,"title":"Product Designer","absolute_url":"https://boards.greenhouse.io/fictional/jobs/403"}]}"#;
    assert_eq!(
        ws.discover(
            &other_board,
            &StaticFetcher::default().route(other_url, other),
            105
        )
        .inserted,
        1
    );
    let third = ws
        .jobs()
        .unwrap()
        .into_iter()
        .find(|job| job.title == "Product Designer")
        .unwrap();
    let cross_board = ws.select_duplicate_pair(first, &third.id).unwrap().unwrap();
    assert!(!cross_board.reason.contains("Greenhouse board"));
}

#[test]
fn related_greenhouse_postings_page_only_unreviewed_current_matches() {
    let mut ws = Workspace::in_memory().unwrap();
    let target = [DiscoveryTarget::new("greenhouse", "vercel")];
    let postings: Vec<_> = (500..520)
        .map(|id| {
            serde_json::json!({"id":id,"internal_job_id":if id == 519 {91} else {90},
            "title":format!("FixtureRole{id}"),"company_name":format!("FixtureEmployer{id}"),
            "absolute_url":format!("https://boards.greenhouse.io/vercel/jobs/{id}")})
        })
        .collect();
    let mut payload = serde_json::json!({"jobs":postings});
    let refresh = |ws: &mut Workspace, payload: &serde_json::Value, time| {
        ws.discover(
            &target,
            &StaticFetcher::default().route(GH_URL, &payload.to_string()),
            time,
        )
    };
    assert_eq!(refresh(&mut ws, &payload, 100).inserted, 20);
    let lookup = |id| {
        JobIdentityId::new(
            ws.job_id_by_canonical_url(&format!("https://boards.greenhouse.io/vercel/jobs/{id}"))
                .unwrap()
                .unwrap(),
        )
        .unwrap()
    };
    let selected = lookup(500);
    let stale = lookup(501);
    let compare = lookup(516);
    let distinct = lookup(519);
    assert!(ws.possible_duplicates().unwrap().is_empty());
    let first = ws.greenhouse_related_postings(&selected, "").unwrap();
    assert_eq!(first.jobs.len(), 15);
    let last = ws
        .greenhouse_related_postings(&selected, first.next_cursor.unwrap().as_str())
        .unwrap();
    assert_eq!(last.jobs[0].id, compare);
    assert_eq!(last.jobs.len(), 3);
    assert!(last.next_cursor.is_none());
    assert!(!ws.has_duplicate_hold(&selected).unwrap());
    assert!(ws
        .select_related_greenhouse_pair(&selected, &distinct)
        .unwrap()
        .is_none());

    payload["jobs"][1]["internal_job_id"] = serde_json::Value::Null;
    assert_eq!(refresh(&mut ws, &payload, 101).unchanged, 20);
    assert!(ws
        .select_related_greenhouse_pair(&selected, &stale)
        .unwrap()
        .is_none());
    let (review, other) = ws
        .select_related_greenhouse_pair(&selected, &compare)
        .unwrap()
        .unwrap();
    assert_eq!(other.id, compare);
    assert_eq!(review.status, "pending");
    assert!(ws
        .decide_duplicate_at_revision(&selected, &compare, false, review.revision)
        .unwrap());
    let refreshed = ws.greenhouse_related_postings(&selected, "").unwrap();
    assert!(refreshed
        .jobs
        .iter()
        .all(|job| job.id != stale && job.id != compare && job.id != distinct));
    assert!(!ws.has_duplicate_hold(&selected).unwrap());
}

#[test]
fn board_refresh_continues_the_exact_manually_saved_greenhouse_application() {
    let directory = tempfile::tempdir().unwrap();
    let mut ws = Workspace::open(directory.path()).unwrap();
    let address = "https://boards.greenhouse.io/vercel/jobs/401";
    let id = JobIdentityId::new(format!(
        "manual-{}",
        waypoint_domain::sha256_hex(address.as_bytes())
    ))
    .unwrap();
    ws.import_manual_job(
        StoredJob {
            id: id.clone(),
            title: "Inge\u{301}nieur".into(),
            employer: "Société fictive".into(),
            location: "Paris".into(),
            state: ApplicationState::Discovered,
            canonical_url: Some(address.into()),
            content_hash: None,
            first_seen: Some("90".into()),
            last_seen: None,
            remote: false,
            source: "greenhouse".into(),
            requisition_id: Some("REQ-42".into()),
            posted_at: None,
        },
        Some("My saved listing notes"),
    )
    .unwrap();
    ws.set_state(&id, ApplicationState::Shortlisted).unwrap();
    ws.set_job_visibility(&id, true, 0).unwrap();
    let target = [DiscoveryTarget::new("greenhouse", "vercel")];
    let mut payload = serde_json::json!({"jobs":[{"id":401,"title":"Ingénieur","company_name":"Société fictive",
        "content":"Published description ","absolute_url":address,"internal_job_id":987}]});
    let observe = |ws: &mut Workspace, payload: &serde_json::Value, time| {
        ws.discover(
            &target,
            &StaticFetcher::default().route(GH_URL, &payload.to_string()),
            time,
        )
    };
    let rejected =
        ws.import_fetched_board(&target[0], GH_URL, Ok(payload.to_string()), 99, |outcome| {
            assert_eq!((outcome.inserted, outcome.updated), (0, 1));
            Ok(((), Some(String::new())))
        });
    assert!(rejected.is_err());
    assert_eq!(ws.job(&id).unwrap().unwrap().last_seen, None);

    let first = observe(&mut ws, &payload, 100);
    assert_eq!(
        (first.inserted, first.updated, first.kept_saved_descriptions),
        (0, 1, 1)
    );
    assert_eq!(ws.job_count().unwrap(), 1);
    assert_eq!(
        ws.job(&id).unwrap().unwrap().last_seen.as_deref(),
        Some("100")
    );
    drop(ws);

    let mut ws = Workspace::open(directory.path()).unwrap();
    let moved = "https://job-boards.eu.greenhouse.io/vercel/jobs/401";
    payload["jobs"][0]["absolute_url"] = serde_json::json!(moved);
    assert_eq!(observe(&mut ws, &payload, 101).inserted, 0);
    let job = ws.job(&id).unwrap().unwrap();
    assert_eq!(job.canonical_url.as_deref(), Some(moved));
    assert_eq!(job.requisition_id.as_deref(), Some("REQ-42"));
    assert_eq!(job.state, ApplicationState::Shortlisted);
    assert!(ws.job_visibility(&id).unwrap().unwrap().archived);
    assert_eq!(
        ws.job_description(&id).unwrap().as_deref(),
        Some("My saved listing notes")
    );
    assert_eq!(
        ws.resolve_alias(address).unwrap().as_deref(),
        Some(id.as_str())
    );
    assert_eq!(ws.job_count().unwrap(), 1);

    payload["jobs"][0]["absolute_url"] =
        serde_json::json!("https://boards.greenhouse.io/vercel/jobs/405");
    let conflicting = observe(&mut ws, &payload, 102);
    assert_eq!(conflicting.rejected_urls, 1);
    assert_eq!(ws.job_count().unwrap(), 1);
    assert_eq!(
        ws.job(&id).unwrap().unwrap().canonical_url.as_deref(),
        Some(moved)
    );
}

#[test]
fn greenhouse_tracking_tokens_preserve_the_route_without_hiding_ambiguous_saved_jobs() {
    let address = "https://boards.greenhouse.io/vercel/jobs/401";
    let manual = |ws: &mut Workspace, url: &str| {
        let id = JobIdentityId::new(format!(
            "manual-{}",
            waypoint_domain::sha256_hex(url.as_bytes())
        ))
        .unwrap();
        ws.import_manual_job(
            StoredJob {
                id: id.clone(),
                title: "Engineer".into(),
                employer: "Fictional employer".into(),
                location: String::new(),
                state: ApplicationState::Discovered,
                canonical_url: Some(url.into()),
                content_hash: None,
                first_seen: None,
                last_seen: None,
                remote: false,
                source: "greenhouse".into(),
                requisition_id: None,
                posted_at: None,
            },
            None,
        )
        .unwrap();
        id
    };
    let target = [DiscoveryTarget::new("greenhouse", "vercel")];
    let payload = serde_json::json!({"jobs":[{"id":401,"title":"Engineer","company_name":"Fictional employer","absolute_url":address}]});
    let fetch = StaticFetcher::default().route(GH_URL, &payload.to_string());

    let mut ws = Workspace::in_memory().unwrap();
    let tracked = format!("{address}?gh_src=fictional-a");
    let saved = manual(&mut ws, &tracked);
    let neighbor = manual(&mut ws, &format!("{address}0?gh_src=fictional-other"));
    let outcome = ws.discover(&target, &fetch, 100);
    assert_eq!((outcome.inserted, outcome.updated), (0, 1));
    assert_eq!(
        ws.job(&saved).unwrap().unwrap().canonical_url.as_deref(),
        Some(tracked.as_str())
    );
    assert!(ws.job(&neighbor).unwrap().unwrap().last_seen.is_none());

    for (alternatives, unresolved) in [
        (vec!["?posting=401"], 0),
        (vec!["?gh_src=fictional-a", "?gh_src=fictional-b"], 1),
    ] {
        let mut ws = Workspace::in_memory().unwrap();
        let saved: Vec<_> = alternatives
            .iter()
            .map(|suffix| manual(&mut ws, &format!("{address}{suffix}")))
            .collect();
        let outcome = ws.discover(&target, &fetch, 100);
        assert_eq!((outcome.inserted, outcome.updated), (1 - unresolved, 0));
        assert_eq!(outcome.unresolved_greenhouse_postings, unresolved);
        assert_eq!(
            ws.job_count().unwrap(),
            (saved.len() + 1 - unresolved) as u64
        );
        for id in saved {
            assert!(ws.job(&id).unwrap().unwrap().last_seen.is_none());
        }
    }
}

#[test]
fn greenhouse_posting_reappearance_preserves_archived_role_and_observation_history() {
    let directory = tempfile::tempdir().unwrap();
    let targets = [DiscoveryTarget::new("greenhouse", "vercel")];
    let listing = "https://boards.greenhouse.io/vercel/jobs/401";
    let first = serde_json::json!({
        "id": 401, "internal_job_id": 1101, "requisition_id": "FICTIONAL-1",
        "title": "Fictional platform engineer", "absolute_url": listing,
        "first_published": "2025-11-06T15:00:00Z", "updated_at": "2025-11-06T15:00:00Z"
    });
    let retained = serde_json::json!({
        "id": 402, "internal_job_id": 1102, "requisition_id": "FICTIONAL-2",
        "title": "Fictional data engineer",
        "absolute_url": "https://boards.greenhouse.io/vercel/jobs/402"
    });
    let both = serde_json::json!({"jobs":[first.clone(), retained.clone()], "meta":{"total":2}})
        .to_string();
    let middle = serde_json::json!({"jobs":[retained], "meta":{"total":1}}).to_string();
    let fetch = |body: &str| StaticFetcher::default().route(GH_URL, body);
    let mut ws = Workspace::open(directory.path()).unwrap();
    assert_eq!(ws.discover(&targets, &fetch(&both), 100).inserted, 2);
    let saved = ws
        .jobs()
        .unwrap()
        .into_iter()
        .find(|job| job.canonical_url.as_deref() == Some(listing))
        .unwrap();
    let id = saved.id.clone();
    ws.set_state(&id, ApplicationState::Shortlisted).unwrap();
    ws.set_job_visibility(&id, true, 0).unwrap();

    // A complete intermediate response omits the posting. Absence is not closure.
    let omitted = ws.discover(&targets, &fetch(&middle), 200);
    assert!(omitted.coverage.all_fresh_and_ok());
    assert_eq!(
        (omitted.parsed, omitted.inserted, omitted.unchanged),
        (1, 0, 1)
    );
    let absent = ws.job(&id).unwrap().unwrap();
    assert_eq!(absent.first_seen.as_deref(), Some("100"));
    assert_eq!(absent.last_seen.as_deref(), Some("100"));
    assert_eq!(absent.state, ApplicationState::Shortlisted);
    assert_eq!(ws.job_count().unwrap(), 2);
    assert_eq!(ws.job_visibility(&id).unwrap().unwrap().archive_revision, 1);
    drop(ws);

    // The exact posting returns after a cold reopen. No new identity is created.
    let mut reopened = Workspace::open(directory.path()).unwrap();
    let restored = reopened.discover(&targets, &fetch(&both), 300);
    assert!(restored.coverage.all_fresh_and_ok());
    assert_eq!(
        (restored.parsed, restored.inserted, restored.unchanged),
        (2, 0, 2)
    );
    assert_eq!(reopened.job_count().unwrap(), 2);
    assert_eq!(
        reopened
            .job_id_by_canonical_url(listing)
            .unwrap()
            .as_deref(),
        Some(id.as_str())
    );
    drop(reopened);

    let reopened = Workspace::open(directory.path()).unwrap();
    let returned = reopened.job(&id).unwrap().unwrap();
    assert_eq!(returned.first_seen.as_deref(), Some("100"));
    assert_eq!(returned.last_seen.as_deref(), Some("300"));
    assert_eq!(returned.canonical_url.as_deref(), Some(listing));
    assert_eq!(returned.requisition_id.as_deref(), Some("FICTIONAL-1"));
    assert_eq!(returned.state, ApplicationState::Shortlisted);
    assert_eq!(returned.content_hash, saved.content_hash);
    let visibility = reopened.job_visibility(&id).unwrap().unwrap();
    assert!(visibility.archived);
    assert_eq!(visibility.archive_revision, 1);
}

#[test]
fn greenhouse_display_name_refresh_keeps_the_saved_role() {
    let directory = tempfile::tempdir().unwrap();
    let target = [DiscoveryTarget::new("greenhouse", "vercel")];
    let listing = "https://job-boards.eu.greenhouse.io/vercel/jobs/401";
    let mut payload = serde_json::json!({"jobs":[{"id":401,"title":"Engineer","content":"Published description","absolute_url":listing}]});
    let original = payload.to_string();
    payload["jobs"][0]["company_name"] = serde_json::json!("Fictional Énergie");
    let named = payload.to_string();
    let mut ws = Workspace::open(directory.path()).unwrap();
    let fetch = |body: &str| StaticFetcher::default().route(GH_URL, body);
    assert_eq!(ws.discover(&target, &fetch(&original), 100).inserted, 1);
    let before = ws.jobs().unwrap().remove(0);
    assert_eq!(before.employer, "vercel");
    ws.set_state(&before.id, ApplicationState::Shortlisted)
        .unwrap();
    ws.set_job_visibility(&before.id, true, 0).unwrap();
    let refresh = ws.discover(&target, &fetch(&named), 101);
    assert_eq!((refresh.inserted, refresh.updated), (0, 1));
    let updated = ws.job(&before.id).unwrap().unwrap();
    assert_eq!(updated.employer, "Fictional Énergie");
    drop(ws);

    let mut reopened = Workspace::open(directory.path()).unwrap();
    let refresh = reopened.discover(&target, &fetch(&original), 102);
    assert_eq!(
        (refresh.inserted, refresh.updated, refresh.unchanged),
        (0, 0, 1)
    );
    let retained = reopened.job(&before.id).unwrap().unwrap();
    assert_eq!(retained.employer, updated.employer);
    assert_eq!(retained.content_hash, updated.content_hash);
    assert_eq!(retained.canonical_url.as_deref(), Some(listing));
    assert_eq!(retained.state, ApplicationState::Shortlisted);
    assert!(reopened.job_visibility_overrides().unwrap()[before.id.as_str()].archived);
    assert_eq!(
        reopened.job_description(&before.id).unwrap().as_deref(),
        Some("Published description")
    );

    let partial = fetch(r#"{"jobs":[],"meta":{"total":1}}"#);
    let result = reopened.discover(&target, &partial, 103);
    assert_eq!(
        result.coverage.sources[0].state,
        SourceFetchState::ParserDrift
    );
    assert_eq!(reopened.job_count().unwrap(), 1);

    let repeated = fetch(
        r#"{"jobs":[{"id":401,"title":"Expected role","absolute_url":"https://job-boards.eu.greenhouse.io/vercel/jobs/401"},{"id":"401","title":"Conflicting role","absolute_url":"https://job-boards.eu.greenhouse.io/vercel/jobs/402"}],"meta":{"total":2}}"#,
    );
    let result = reopened.discover(&target, &repeated, 104);
    assert_eq!(
        result.coverage.sources[0].state,
        SourceFetchState::ParserDrift
    );
    assert_eq!(result.coverage.sources[0].results, 0);
    let after_repeated_id = reopened.job(&before.id).unwrap().unwrap();
    assert_eq!(after_repeated_id.canonical_url, retained.canonical_url);
    assert_eq!(after_repeated_id.content_hash, retained.content_hash);
}

#[test]
fn ranked_remote_role_keeps_location_eligibility_unknown() {
    let mut ws = Workspace::in_memory().unwrap();
    ws.test_insert_job("remote-fixture", "Engineer", "Example");
    let constraints = CampaignConstraints {
        remote_only: true,
        locations: vec!["Germany".into()],
        ..Default::default()
    };
    let ranked = ws.ranked(&constraints, &[], 100).unwrap();
    assert_eq!(ranked.strict.len(), 1);
    assert!(ranked.strict[0]
        .unknown_constraints
        .iter()
        .any(|reason| reason
            .contains("remote eligibility for the requested location is not established")));
}

#[test]
fn ranked_uses_only_bound_jobicy_remote_locations() {
    let directory = tempfile::tempdir().unwrap();
    let mut ws = Workspace::open(directory.path()).unwrap();
    let target = DiscoveryTarget::new("jobicy", "engineer");
    let url = discovery_plan(&default_registry(), "jobicy", "engineer")
        .unwrap()
        .url;
    let jobs: Vec<_> = [
        (11, 11, "Germany,  UK,  USA"),
        (12, 12, "Anywhere"),
        (13, 13, "New York, USA"),
        (14, 14, "Europe"),
        (15, 16, "Anywhere"), // A listing address for a different ID.
        (17, 17, "Belgium"),
    ]
    .into_iter()
    .map(|(id, url_id, location)| {
        serde_json::json!({
            "id": id,
            "url": format!("https://jobicy.com/jobs/{url_id}-fixture"),
            "jobTitle": format!("Fixture {id}"),
            "companyName": "Fictional employer",
            "jobGeo": location,
        })
    })
    .collect();
    let feed = serde_json::json!({"success": true, "jobs": jobs}).to_string();
    let fetcher = StaticFetcher::default().route(&url, &feed);
    let imported = ws.discover(&[target], &fetcher, 3_600);
    assert_eq!((imported.inserted, imported.unresolved_postings), (5, 1));
    let mut manual = ws.jobs().unwrap().remove(0);
    let invalid = StoredJob {
        id: JobIdentityId::new("Fictional employer::req::15").unwrap(),
        title: "Earlier unbound observation".into(),
        location: "Anywhere".into(),
        canonical_url: Some("https://jobicy.com/jobs/16-fixture".into()),
        requisition_id: Some("15".into()),
        content_hash: Some("historical-feed-hash".into()),
        ..manual.clone()
    };
    ws.import_job(invalid.clone()).unwrap();
    ws.store
        .set_job_remote_evidence(&invalid.id, "historical-feed-hash", Some(true))
        .unwrap();
    manual.id = JobIdentityId::new("manual-fixture").unwrap();
    manual.title = "Manual listing".into();
    manual.location = "Anywhere".into();
    manual.canonical_url = Some("https://jobicy.com/jobs/99-fixture".into());
    manual.requisition_id = Some("99".into());
    ws.import_manual_job(manual, Some("Fictional duties"))
        .unwrap();
    drop(ws);

    let ws = Workspace::open(directory.path()).unwrap();
    let constraints = CampaignConstraints {
        remote_only: true,
        locations: vec!["United States".into(), "Germany".into()],
        ..Default::default()
    };
    let ranked = ws.ranked(&constraints, &[], 3_601).unwrap();
    assert!(ranked.excluded.is_empty());
    assert_eq!(ranked.strict.len(), 7);
    for row in ranked.strict {
        let matches = matches!(row.job.title.as_str(), "Fixture 11" | "Fixture 12");
        assert_eq!(row.remote_location_matches, matches, "{}", row.job.title);
        assert_eq!(
            row.unknown_constraints.is_empty(),
            matches,
            "{}",
            row.job.title
        );
    }
}

#[test]
fn jobicy_publisher_id_keeps_a_legacy_job_through_employer_and_url_changes() {
    let folder = tempfile::tempdir().unwrap();
    let mut ws = Workspace::open(folder.path()).unwrap();
    let old_address = "https://jobicy.com/jobs/85-original";
    let new_address = "https://jobicy.com/jobs/85-renamed";
    let id = JobIdentityId::new("Fictional publisher::req::85").unwrap();
    let legacy = StoredJob {
        id: id.clone(),
        title: "Engineer".into(),
        employer: "Fictional publisher".into(),
        location: "Canada".into(),
        state: ApplicationState::Shortlisted,
        canonical_url: Some(old_address.into()),
        content_hash: Some("earlier-import-revision".into()),
        first_seen: Some("100".into()),
        last_seen: Some("100".into()),
        remote: true,
        source: "jobicy".into(),
        requisition_id: Some("85".into()),
        posted_at: None,
    };
    ws.import_manual_job(legacy, Some("Reviewed fictional duties"))
        .unwrap();
    let target = DiscoveryTarget::new("jobicy", "engineer");
    let url = discovery_plan(&default_registry(), "jobicy", "engineer")
        .unwrap()
        .url;
    let intake = |ws: &mut Workspace, employer, id, address, time| {
        let payload = serde_json::json!({"success":true,"jobs":[{
            "id":id,"url":address,"jobTitle":"Engineer","companyName":employer,
            "jobGeo":"Canada","jobDescription":"Changed public description",
        }]})
        .to_string();
        ws.discover(
            std::slice::from_ref(&target),
            &StaticFetcher::default().route(&url, &payload),
            time,
        )
    };
    for (employer, address, time) in [
        ("Renamed publisher", new_address, 200),
        ("Current publisher", new_address, 300),
    ] {
        let imported = intake(&mut ws, employer, 85, address, time);
        assert_eq!((imported.inserted, imported.updated), (0, 1));
    }
    let invalid = intake(
        &mut ws,
        "Current publisher",
        85,
        "https://jobicy.com/jobs/86-mismatched",
        400,
    );
    assert_eq!(invalid.unresolved_postings, 1);
    assert_eq!(
        invalid.coverage.sources[0].state,
        SourceFetchState::Filtered
    );
    assert!(invalid
        .summary()
        .contains("1 Jobicy posting with unresolved identity"));
    assert_eq!(
        intake(&mut ws, "Fictional publisher", 85, old_address, 150).superseded,
        1
    );
    drop(ws);

    let ws = Workspace::open(folder.path()).unwrap();
    assert_eq!(ws.job_count().unwrap(), 1);
    let saved = ws.job(&id).unwrap().unwrap();
    assert_eq!(saved.canonical_url.as_deref(), Some(new_address));
    assert_eq!(saved.employer, "Current publisher");
    assert_eq!(saved.state, ApplicationState::Shortlisted);
    assert_eq!(saved.first_seen.as_deref(), Some("100"));
    assert_eq!(saved.last_seen.as_deref(), Some("300"));
    assert_eq!(
        ws.job_description(&id).unwrap().as_deref(),
        Some("Reviewed fictional duties")
    );
    assert_eq!(
        ws.resolve_alias(old_address).unwrap().as_deref(),
        Some(id.as_str())
    );
}

#[test]
fn jobicy_conflict_keeps_separate_histories_until_an_exact_address_distinguishes_them() {
    let mut ws = Workspace::in_memory().unwrap();
    let target = DiscoveryTarget::new("jobicy", "engineer");
    let url = discovery_plan(&default_registry(), "jobicy", "engineer")
        .unwrap()
        .url;
    let first = JobIdentityId::new("Publishing partner A::req::93").unwrap();
    let second = JobIdentityId::new("Publishing partner B::req::93").unwrap();
    for (id, employer, slug) in [
        (&first, "Publishing partner A", "one"),
        (&second, "Publishing partner B", "two"),
    ] {
        ws.import_manual_job(
            StoredJob {
                id: id.clone(),
                title: "Engineer".into(),
                employer: employer.into(),
                location: "Canada".into(),
                state: ApplicationState::Discovered,
                canonical_url: Some(format!("https://jobicy.com/jobs/93-{slug}")),
                content_hash: None,
                first_seen: Some("100".into()),
                last_seen: Some("100".into()),
                remote: true,
                source: "jobicy".into(),
                requisition_id: Some("93".into()),
                posted_at: None,
            },
            None,
        )
        .unwrap();
    }
    let intake = |ws: &mut Workspace, slug, time| {
        let payload = serde_json::json!({"success":true,"jobs":[{
            "id":93,"url":format!("https://jobicy.com/jobs/93-{slug}"),
            "jobTitle":"Engineer","companyName":"Current publisher","jobGeo":"Canada",
        }]})
        .to_string();
        ws.discover(
            std::slice::from_ref(&target),
            &StaticFetcher::default().route(&url, &payload),
            time,
        )
    };
    let unresolved = intake(&mut ws, "third", 200);
    assert_eq!(
        (
            unresolved.inserted,
            unresolved.updated,
            unresolved.unresolved_postings
        ),
        (0, 0, 1)
    );
    assert_eq!(ws.job_count().unwrap(), 2);
    assert_eq!(intake(&mut ws, "two", 300).updated, 1);
    assert_eq!(
        ws.job(&first).unwrap().unwrap().employer,
        "Publishing partner A"
    );
    assert_eq!(
        ws.job(&second).unwrap().unwrap().employer,
        "Current publisher"
    );
    assert_eq!(ws.job_count().unwrap(), 2);
}

#[test]
fn lever_secondary_location_can_satisfy_location_filter() {
    let mut ws = Workspace::in_memory().unwrap();
    let payload = r#"[{"id":"fixture-locations","text":"Engineer","hostedUrl":"https://jobs.lever.co/spotify/fixture-locations","workplaceType":"on-site","categories":{"location":"New York, NY","allLocations":["New York, NY","San Francisco, CA"]}}]"#;
    let fetcher = StaticFetcher::default().route(LEVER_URL, payload);
    assert_eq!(
        ws.discover(&[DiscoveryTarget::new("lever", "spotify")], &fetcher, 100)
            .inserted,
        1
    );
    let constraints = CampaignConstraints {
        locations: vec!["San Francisco, CA".into()],
        ..Default::default()
    };
    let ranked = ws.ranked(&constraints, &[], 100).unwrap();
    assert_eq!(ranked.strict.len(), 1);
    assert!(ranked.strict[0].unknown_constraints.is_empty());
    assert!(ranked.excluded.is_empty());
    let partial = CampaignConstraints {
        locations: vec!["San Francisco".into()],
        ..Default::default()
    };
    let ranked = ws.ranked(&partial, &[], 100).unwrap();
    assert!(ranked.excluded.is_empty());
    assert!(ranked.strict[0]
        .unknown_constraints
        .iter()
        .any(|reason| reason.contains("location component matches")));
}

#[test]
fn lever_feeds_preserve_separate_jobs_with_shared_posting_ids() {
    let global = r#"[{"id":"shared","text":"US Engineer","hostedUrl":"https://jobs.lever.co/spotify/shared","applyUrl":"https://jobs.lever.co/spotify/shared/apply"}]"#;
    let european = r#"[{"id":"shared","text":"EU Engineer","hostedUrl":"https://jobs.eu.lever.co/spotify/shared","applyUrl":"https://jobs.eu.lever.co/spotify/shared/apply"}]"#;
    let fetcher = StaticFetcher::default().route(LEVER_URL, global).route(
        "https://api.eu.lever.co/v0/postings/spotify?mode=json",
        european,
    );
    let global_board = DiscoveryTarget::new("lever", "spotify");
    let european_board = DiscoveryTarget::new("lever-eu", "spotify");
    for targets in [
        [global_board.clone(), european_board.clone()],
        [european_board, global_board],
    ] {
        let mut ws = Workspace::in_memory().unwrap();
        assert_eq!(ws.discover(&targets, &fetcher, 100).inserted, 2);
        let jobs = ws.jobs().unwrap();
        assert_eq!(jobs.len(), 2);
        assert_ne!(jobs[0].id, jobs[1].id);
        assert!(!ws.pending_duplicate_pair(&jobs[0].id, &jobs[1].id).unwrap());
        for job in &jobs {
            assert_eq!(job.source, "lever");
            let listing = job.canonical_url.as_deref().unwrap();
            assert_eq!(
                ws.job_application_route(&job.id).unwrap(),
                Some(format!("{listing}/apply"))
            );
        }
        assert_eq!(ws.discover(&targets, &fetcher, 200).unchanged, 2);
    }
}

#[test]
fn european_lever_refresh_preserves_a_legacy_listing_and_its_user_state() {
    let european = r#"[{"id":"shared","text":"EU Engineer","hostedUrl":"https://jobs.eu.lever.co/spotify/shared"}]"#;
    let global = european
        .replace("EU Engineer", "US Engineer")
        .replace("jobs.eu.lever.co", "jobs.lever.co");
    let mut ws = Workspace::in_memory().unwrap();
    let old_posting = waypoint_connectors::parse_lever("spotify", european)
        .unwrap()
        .remove(0);
    Workspace::persist_posting(
        &mut ws.store,
        &old_posting,
        &mut Default::default(),
        100,
        &mut DiscoveryOutcome::default(),
    )
    .unwrap();
    let old_id = ws.jobs().unwrap().remove(0).id;
    assert!(ws
        .set_state(&old_id, ApplicationState::Shortlisted)
        .unwrap());

    let fetcher = StaticFetcher::default().route(LEVER_URL, &global).route(
        "https://api.eu.lever.co/v0/postings/spotify?mode=json",
        european,
    );
    let result = ws.discover(
        &[
            DiscoveryTarget::new("lever", "spotify"),
            DiscoveryTarget::new("lever-eu", "spotify"),
        ],
        &fetcher,
        101,
    );
    assert_eq!((result.inserted, result.unchanged), (1, 1));
    assert_eq!(ws.job_count().unwrap(), 2);
    let old = ws.job(&old_id).unwrap().unwrap();
    assert_eq!(old.title, "EU Engineer");
    assert_eq!(old.state, ApplicationState::Shortlisted);
    assert_eq!(old.last_seen.as_deref(), Some("101"));
}

#[test]
fn ashby_secondary_location_can_satisfy_location_filter() {
    let mut ws = Workspace::in_memory().unwrap();
    let payload = r#"{"jobs":[{"id":"fixture","title":"Engineer","jobUrl":"https://jobs.ashbyhq.com/ashby/fixture","isRemote":false,"location":"Berlin","secondaryLocations":[{"location":"Paris"}]}]}"#;
    let fetcher = StaticFetcher::default().route(ASHBY_URL, payload);
    assert_eq!(
        ws.discover(&[DiscoveryTarget::new("ashby", "ashby")], &fetcher, 100)
            .inserted,
        1
    );
    let constraints = CampaignConstraints {
        locations: vec!["Paris".into()],
        ..Default::default()
    };
    let ranked = ws.ranked(&constraints, &[], 100).unwrap();
    assert_eq!(ranked.strict.len(), 1);
    assert!(ranked.strict[0].unknown_constraints.is_empty());
    assert!(ranked.excluded.is_empty());
}

#[test]
fn ashby_application_route_is_refreshed_and_bound_to_listing() {
    let mut ws = Workspace::in_memory().unwrap();
    let targets = [DiscoveryTarget::new("ashby", "ashby")];
    let payload = |route: &str| {
        format!(
            r#"{{"jobs":[{{"id":"fixture","title":"Engineer","jobUrl":"https://jobs.ashbyhq.com/ashby/fixture","applyUrl":"{route}"}}]}}"#
        )
    };
    let fetcher = StaticFetcher::default().route(
        ASHBY_URL,
        &payload("https://jobs.ashbyhq.com/ashby/fixture/application"),
    );
    assert_eq!(ws.discover(&targets, &fetcher, 100).inserted, 1);
    let job = ws.jobs().unwrap().remove(0);
    assert_eq!(
        ws.job_application_routes()
            .unwrap()
            .get(job.id.as_str())
            .map(String::as_str),
        Some("https://jobs.ashbyhq.com/ashby/fixture/application")
    );
    // Simulate an existing database written before shared-host validation.
    let other = "https://jobs.ashbyhq.com/ashby/fixture2/application";
    ws.store
        .set_job_application_route(
            &job.id,
            "ashby",
            job.canonical_url.as_deref().unwrap(),
            Some(other),
        )
        .unwrap();
    assert!(ws.job_application_routes().unwrap().is_empty());
    assert_eq!(ws.job_application_route(&job.id).unwrap(), None);
    let same_host = StaticFetcher::default().route(ASHBY_URL, &payload(other));
    assert_eq!(ws.discover(&targets, &same_host, 101).unchanged, 1);
    assert!(ws.job_application_routes().unwrap().is_empty());
    let fetcher =
        StaticFetcher::default().route(ASHBY_URL, &payload("https://other.example/apply"));
    assert_eq!(ws.discover(&targets, &fetcher, 102).unchanged, 1);
    assert!(ws.job_application_routes().unwrap().is_empty());
    let fetcher = StaticFetcher::default().route(
        ASHBY_URL,
        &payload("https://jobs.ashbyhq.com/ashby/fixture/application"),
    );
    ws.discover(&targets, &fetcher, 103);
    let mut changed = job.clone();
    changed.source = "user_supplied_url".into();
    ws.store.upsert_job(&changed).unwrap();
    assert!(ws.job_application_routes().unwrap().is_empty());
    let mut changed = job;
    changed.canonical_url = Some("https://jobs.ashbyhq.com/ashby/other".into());
    ws.store.upsert_job(&changed).unwrap();
    assert!(ws.job_application_routes().unwrap().is_empty());
}

#[test]
fn out_of_order_board_response_preserves_newer_listing_and_route() {
    let mut ws = Workspace::in_memory().unwrap();
    let target = [DiscoveryTarget::new("ashby", "ashby")];
    let response = |title: &str, description: &str, route: &str| {
        StaticFetcher::default().route(
            ASHBY_URL,
            &serde_json::json!({
                "jobs": [{
                    "id":"fixture","title":title,"descriptionPlain":description,
                    "jobUrl":"https://jobs.ashbyhq.com/ashby/fixture","applyUrl":route,
                }],
            })
            .to_string(),
        )
    };
    let new_route = "https://jobs.ashbyhq.com/ashby/fixture/new-application";
    let older = response(
        "Engineer",
        "Earlier listing",
        "https://jobs.ashbyhq.com/ashby/fixture/application",
    );
    let newer = response("Senior Engineer", "Newer listing", new_route);
    assert_eq!(ws.discover(&target, &older, 100).inserted, 1);
    assert_eq!(ws.discover(&target, &newer, 200).updated, 1);
    let late = ws.discover(&target, &older, 150);
    assert_eq!(late.superseded, 1);
    assert_eq!(late.updated, 0);
    assert!(late.summary().contains("Older results skipped: 1"));
    let job = ws.jobs().unwrap().remove(0);
    assert_eq!(job.title, "Senior Engineer");
    assert_eq!(job.last_seen.as_deref(), Some("200"));
    assert_eq!(
        ws.job_description(&job.id).unwrap().as_deref(),
        Some("Newer listing")
    );
    assert_eq!(
        ws.store.job_application_route(&job.id).unwrap().as_deref(),
        Some(new_route)
    );
}

#[test]
fn moved_board_listing_keeps_the_reviewed_role_and_uses_its_new_route() {
    let folder = tempfile::tempdir().unwrap();
    let mut ws = Workspace::open(folder.path()).unwrap();
    let target = [DiscoveryTarget::new("ashby", "ashby")];
    let original_url = "https://jobs.ashbyhq.com/ashby/fixture";
    let moved_url = "https://jobs.ashbyhq.com/ashby/current-fixture";
    let revised_url = "https://jobs.ashbyhq.com/ashby/revised-fixture";
    let original_route = format!("{original_url}/application");
    let moved_route = format!("{moved_url}/application");
    let revised_route = format!("{revised_url}/application");
    let fetch = |url: &str, route: &str, description: &str| {
        StaticFetcher::default().route(
            ASHBY_URL,
            &serde_json::json!({"jobs": [{
                "id": "fixture",
                "title": "Engineer",
                "descriptionPlain": description,
                "jobUrl": url,
                "applyUrl": route,
            }]})
            .to_string(),
        )
    };
    let original = fetch(original_url, &original_route, "Official description");
    let moved = fetch(moved_url, &moved_route, "Official description");
    assert_eq!(ws.discover(&target, &original, 100).inserted, 1);
    let id = ws.jobs().unwrap().remove(0).id;
    assert!(ws.set_state(&id, ApplicationState::Shortlisted).unwrap());
    assert_eq!(
        ws.replace_reviewed_description(
            &id,
            Some("Official description"),
            "My reviewed description",
            "101"
        )
        .unwrap(),
        waypoint_store::ReviewedDescriptionResult::Updated
    );
    let update = ws.discover(&target, &moved, 200);
    assert_eq!(ws.job_count().unwrap(), 1);
    assert_eq!(
        ws.job_application_route(&id).unwrap().as_deref(),
        Some(moved_route.as_str())
    );
    assert_eq!(update.updated, 1);
    assert_eq!(update.unchanged, 0);
    assert_eq!(ws.discover(&target, &original, 150).superseded, 1);

    drop(ws);
    let mut ws = Workspace::open(folder.path()).unwrap();
    let job = ws.job(&id).unwrap().unwrap();
    assert_eq!(job.canonical_url.as_deref(), Some(moved_url));
    assert_eq!(job.last_seen.as_deref(), Some("200"));
    assert_eq!(job.state, ApplicationState::Shortlisted);
    assert_eq!(
        ws.resolve_alias(original_url).unwrap().as_deref(),
        Some(id.as_str())
    );
    assert_eq!(
        ws.job_description(&id).unwrap().as_deref(),
        Some("My reviewed description")
    );
    assert_eq!(
        ws.job_application_route(&id).unwrap().as_deref(),
        Some(moved_route.as_str())
    );
    assert_eq!(ws.discover(&target, &moved, 201).unchanged, 1);
    let revised = fetch(revised_url, &revised_route, "Revised publisher description");
    assert_eq!(ws.discover(&target, &revised, 202).updated, 1);
    drop(ws);

    let ws = Workspace::open(folder.path()).unwrap();
    assert_eq!(ws.job_count().unwrap(), 1);
    let job = ws.job(&id).unwrap().unwrap();
    assert_eq!(job.canonical_url.as_deref(), Some(revised_url));
    assert_eq!(job.state, ApplicationState::Shortlisted);
    assert_eq!(
        ws.job_description(&id).unwrap().as_deref(),
        Some("My reviewed description")
    );
    assert_eq!(
        ws.job_application_route(&id).unwrap().as_deref(),
        Some(revised_route.as_str())
    );
    for previous in [original_url, moved_url] {
        assert_eq!(
            ws.resolve_alias(previous).unwrap().as_deref(),
            Some(id.as_str())
        );
    }
}

#[test]
fn new_board_description_preserves_previous_review_and_updates_unedited_text() {
    let folder = tempfile::tempdir().unwrap();
    let mut ws = Workspace::open(folder.path()).unwrap();
    let source = [DiscoveryTarget::new("greenhouse", "vercel")];
    let feed = |content: &str| {
        let jobs: Vec<_> = [(21, "Engineer (Remote)"), (22, "Analyst (Remote)")].into_iter().map(|(id, title)| {
            serde_json::json!({"id":id,"title":title,"location":{"name":"Berlin"},"content":content,
                "absolute_url":format!("https://boards.greenhouse.io/vercel/jobs/{id}")})
        }).collect();
        StaticFetcher::default().route(GH_URL, &serde_json::json!({"jobs":jobs}).to_string())
    };
    // The earlier normalizer saved only the description before the '<'.
    assert_eq!(
        ws.discover(&source, &feed("<p>Verify pressure</p>"), 100)
            .inserted,
        2
    );
    let saved = ws.jobs().unwrap();
    let edited = saved
        .iter()
        .find(|job| job.title.starts_with("Engineer"))
        .unwrap();
    let untouched = saved
        .iter()
        .find(|job| job.title.starts_with("Analyst"))
        .unwrap();
    ws.set_state(&edited.id, ApplicationState::Shortlisted)
        .unwrap();
    assert_eq!(
        ws.replace_reviewed_description(
            &edited.id,
            Some("Verify pressure"),
            "Candidate-reviewed duties",
            "101"
        )
        .unwrap(),
        waypoint_store::ReviewedDescriptionResult::Updated
    );
    let observed = "&lt;p&gt;Verify pressure &lt; 5. Remote work is not available.&lt;/p&gt;";
    let update = ws.discover(&source, &feed(observed), 102);
    assert_eq!(update.updated, 2);
    assert_eq!(update.kept_saved_descriptions, 1);

    drop(ws);
    let ws = Workspace::open(folder.path()).unwrap();
    for prior in [edited, untouched] {
        let current = ws.job(&prior.id).unwrap().unwrap();
        assert_ne!(current.content_hash, prior.content_hash);
        assert_eq!(current.last_seen.as_deref(), Some("102"));
        assert!(!current.remote);
    }
    assert_eq!(
        ws.job(&edited.id).unwrap().unwrap().state,
        ApplicationState::Shortlisted
    );
    assert_eq!(
        ws.job_description(&edited.id).unwrap().as_deref(),
        Some("Candidate-reviewed duties")
    );
    assert_eq!(
        ws.job_description(&untouched.id).unwrap().as_deref(),
        Some("Verify pressure < 5. Remote work is not available.")
    );
}

#[test]
fn unchanged_board_refresh_preserves_reviewed_text_and_repairs_missing_text() {
    let mut ws = Workspace::in_memory().unwrap();
    let target = [DiscoveryTarget::new("ashby", "ashby")];
    let source = r#"{"jobs":[{"id":"fixture","title":"Engineer","descriptionPlain":"Employer description","jobUrl":"https://jobs.ashbyhq.com/ashby/fixture"}]}"#;
    let fetcher = StaticFetcher::default().route(ASHBY_URL, source);
    assert_eq!(ws.discover(&target, &fetcher, 100).inserted, 1);
    let job = ws.jobs().unwrap().remove(0);
    assert_eq!(
        ws.replace_reviewed_description(
            &job.id,
            Some("Employer description"),
            "Reviewed description",
            "101"
        )
        .unwrap(),
        waypoint_store::ReviewedDescriptionResult::Updated
    );
    assert_eq!(ws.discover(&target, &fetcher, 102).unchanged, 1);
    assert_eq!(
        ws.job_description(&job.id).unwrap().as_deref(),
        Some("Reviewed description")
    );

    ws.store.set_job_description(&job.id, None).unwrap();
    assert_eq!(ws.discover(&target, &fetcher, 103).unchanged, 1);
    assert_eq!(
        ws.job_description(&job.id).unwrap().as_deref(),
        Some("Employer description")
    );

    let revised = StaticFetcher::default().route(
        ASHBY_URL,
        &source.replace("Employer description", "New source observation"),
    );
    assert_eq!(ws.discover(&target, &revised, 104).updated, 1);
    assert_eq!(
        ws.job_description(&job.id).unwrap().as_deref(),
        Some("New source observation")
    );
}

#[test]
fn lever_requirement_lists_contribute_to_ranked_evidence() {
    let mut ws = Workspace::in_memory().unwrap();
    let payload = r#"[{"id":"fixture-list","text":"Engineer","hostedUrl":"https://jobs.lever.co/spotify/fixture-list","descriptionPlain":"Join our team.","lists":[{"text":"Requirements","content":"<ul><li>Rust systems development</li></ul>"}]}]"#;
    let fetcher = StaticFetcher::default().route(LEVER_URL, payload);
    assert_eq!(
        ws.discover(&[DiscoveryTarget::new("lever", "spotify")], &fetcher, 100)
            .inserted,
        1
    );
    let ranked = ws
        .ranked(&CampaignConstraints::default(), &["Rust".into()], 100)
        .unwrap();
    assert_eq!(ranked.strict[0].score, 1.0);
    assert!(ws
        .job_description(&ranked.strict[0].job.id)
        .unwrap()
        .unwrap()
        .contains("Rust systems development"));
}

#[test]
fn discovery_preserves_explicit_remote_evidence_across_updates() {
    let mut ws = Workspace::in_memory().unwrap();
    let targets = [DiscoveryTarget::new("ashby", "ashby")];
    let payload = |remote: &str| {
        format!(
            r#"{{"jobs":[{{"id":"role-1","title":"Engineer","jobUrl":"https://jobs.ashbyhq.com/ashby/role-1","location":"Geneva"{remote}}}]}}"#
        )
    };
    let constraints = CampaignConstraints {
        remote_only: true,
        ..Default::default()
    };
    for (remote, expected) in [
        (r#", "isRemote": false"#, "excluded"),
        (r#", "isRemote": true"#, "unknown"),
        (
            r#", "isRemote": true, "workplaceType": "Hybrid""#,
            "excluded",
        ),
        (r#", "isRemote": true, "workplaceType": "Remote""#, "remote"),
    ] {
        let fetcher = StaticFetcher::default().route(ASHBY_URL, &payload(remote));
        let outcome = ws.discover(&targets, &fetcher, 100);
        assert_eq!(outcome.inserted + outcome.updated, 1);
        let ranked = ws.ranked(&constraints, &[], 100).unwrap();
        match expected {
            "excluded" => {
                assert_eq!(ranked.excluded.len(), 1);
                let all = ws
                    .ranked(&CampaignConstraints::default(), &[], 100)
                    .unwrap();
                assert_eq!(all.strict[0].remote_status, Some(false));
                let mut changed = ws.jobs().unwrap().remove(0);
                changed.content_hash = Some("different-revision".into());
                ws.store.upsert_job(&changed).unwrap();
                let stale = ws.ranked(&constraints, &[], 100).unwrap();
                assert!(stale.excluded.is_empty());
                assert!(stale.strict[0]
                    .unknown_constraints
                    .iter()
                    .any(|reason| reason.contains("remote status not established")));
            }
            "unknown" => {
                assert_eq!(ranked.strict[0].remote_status, None);
                assert!(ranked.strict[0]
                    .unknown_constraints
                    .iter()
                    .any(|reason| reason.contains("remote status not established")));
            }
            "remote" => {
                assert_eq!(ranked.strict[0].remote_status, Some(true));
                assert!(ranked.strict[0].unknown_constraints.is_empty());
            }
            _ => unreachable!(),
        }
    }
}

#[test]
fn ranked_results_surface_unknown_remote_status() {
    let mut ws = Workspace::in_memory().unwrap();
    ws.test_insert_job("fixture-remote", "Engineer", "Example");
    let mut job = ws.jobs().unwrap().remove(0);
    job.remote = false;
    job.location = "Geneva".into();
    ws.store.upsert_job(&job).unwrap();
    let constraints = CampaignConstraints {
        remote_only: true,
        ..Default::default()
    };
    let ranked = ws.ranked(&constraints, &[], 1).unwrap();
    assert!(ranked.excluded.is_empty());
    assert_eq!(ranked.strict.len(), 1);
    assert!(ranked.strict[0]
        .unknown_constraints
        .iter()
        .any(|reason| reason.contains("remote status not established")));
    let constraints = CampaignConstraints {
        locations: vec!["Zurich".into()],
        ..Default::default()
    };
    let ranked = ws.ranked(&constraints, &[], 1).unwrap();
    assert!(ranked.excluded.is_empty());
    assert!(ranked.strict[0]
        .unknown_constraints
        .iter()
        .any(|reason| reason.contains("remote status is not established")));
}

#[test]
fn description_changes_update_matches_without_losing_shortlist() {
    let mut ws = Workspace::in_memory().unwrap();
    let payload = |description: &str| {
        format!(
            r#"{{"jobs":[{{"id":401,"title":"Engineer","absolute_url":"https://boards.greenhouse.io/vercel/jobs/401","location":{{"name":"Remote"}},"content":"{description}"}}]}}"#
        )
    };
    let target = [DiscoveryTarget::new("greenhouse", "vercel")];
    let first =
        StaticFetcher::default().route(GH_URL, &payload("&lt;p&gt;Rust development&lt;/p&gt;"));
    assert_eq!(ws.discover(&target, &first, 100).inserted, 1);
    let job = ws.jobs().unwrap().remove(0);
    ws.set_state(&job.id, ApplicationState::Shortlisted)
        .unwrap();
    let result = ws
        .ranked(&CampaignConstraints::default(), &["Rust".into()], 100)
        .unwrap();
    assert_eq!(result.strict[0].score, 1.0);
    let second =
        StaticFetcher::default().route(GH_URL, &payload("&lt;p&gt;Python development&lt;/p&gt;"));
    assert_eq!(ws.discover(&target, &second, 101).updated, 1);
    assert_eq!(
        ws.job(&job.id).unwrap().unwrap().state,
        ApplicationState::Shortlisted
    );
    let result = ws
        .ranked(&CampaignConstraints::default(), &["Rust".into()], 101)
        .unwrap();
    assert_eq!(result.strict[0].score, 0.0);
}

#[test]
fn lexical_ranking_does_not_treat_employer_or_location_as_skills() {
    let mut ws = Workspace::in_memory().unwrap();
    ws.test_insert_job("greenhouse::example::1", "Engineer", "Rust Foundation");
    let id = JobIdentityId::new("greenhouse::example::1").unwrap();
    ws.store
        .set_job_description(&id, Some("Build Python services."))
        .unwrap();
    let result = ws
        .ranked(
            &CampaignConstraints::default(),
            &["Rust".into(), "Remote".into()],
            1_758_900_100,
        )
        .unwrap();
    assert_eq!(result.strict[0].score, 0.0);
    assert!(result.strict[0].matched_skills.is_empty());
    let result = ws
        .ranked(
            &CampaignConstraints::default(),
            &["Python".into()],
            1_758_900_100,
        )
        .unwrap();
    assert_eq!(result.strict[0].score, 1.0);
}

fn targets() -> Vec<DiscoveryTarget> {
    vec![
        DiscoveryTarget::new("greenhouse", "vercel"),
        DiscoveryTarget::new("lever", "spotify"),
        DiscoveryTarget::new("ashby", "ashby"),
    ]
}

#[test]
fn discovery_persists_parses_and_dedups_across_runs() {
    let mut ws = Workspace::in_memory().unwrap();
    let f = fetcher_all();

    let first = ws.discover(&targets(), &f, 1_758_900_000);
    assert_eq!(first.inserted, 4, "4 postings across three boards");
    assert_eq!(first.parsed, 4);
    assert_eq!(first.drift, 0);
    assert_eq!(first.rejected_urls, 0);
    assert!(
        ws.coverage().all_fresh_and_ok(),
        "no degraded source expected"
    );
    assert_eq!(ws.job_count().unwrap(), 4);

    // Identical re-run: nothing new, nothing duplicated.
    let second = ws.discover(&targets(), &f, 1_758_900_600);
    assert_eq!(second.inserted, 0);
    assert_eq!(second.unchanged, 4);
    assert_eq!(ws.job_count().unwrap(), 4, "re-run must not duplicate rows");
    for job in ws.jobs().unwrap() {
        assert_eq!(job.first_seen.as_deref(), Some("1758900000"));
        assert_eq!(job.last_seen.as_deref(), Some("1758900600"));
    }
    // An older or invalid observation time cannot make a job appear older.
    ws.discover(&targets(), &f, 1_758_900_100);
    ws.discover(&targets(), &f, 0);
    assert!(ws
        .jobs()
        .unwrap()
        .iter()
        .all(|job| job.last_seen.as_deref() == Some("1758900600")));

    // The summary always carries a denominator.
    let summary = second.summary();
    assert!(summary.contains("from 3 sources"), "got: {summary}");
}

#[test]
fn same_requisition_from_different_sources_does_not_overwrite_job() {
    let mut ws = Workspace::in_memory().unwrap();
    let lever = parse_discovery_payload("lever", "shared", r#"[{"id":"same-id","text":"Backend Engineer","hostedUrl":"https://jobs.lever.co/shared/same-id","categories":{"location":"Berlin"}}]"#).unwrap().remove(0);
    let ashby = parse_discovery_payload("ashby", "shared", r#"{"jobs":[{"id":"same-id","title":"Data Engineer","jobUrl":"https://jobs.ashbyhq.com/shared/same-id","location":"Berlin"}]}"#).unwrap().remove(0);
    let mut outcome = DiscoveryOutcome::default();
    let mut batch = Default::default();
    Workspace::persist_posting(&mut ws.store, &lever, &mut batch, 100, &mut outcome).unwrap();
    let mut existing = ws.jobs().unwrap().remove(0);
    existing.state = ApplicationState::Shortlisted;
    ws.store.upsert_job(&existing).unwrap();
    Workspace::persist_posting(&mut ws.store, &ashby, &mut batch, 101, &mut outcome).unwrap();
    Workspace::persist_posting(&mut ws.store, &ashby, &mut batch, 102, &mut outcome).unwrap();
    let jobs = ws.jobs().unwrap();
    assert_eq!(jobs.len(), 2);
    let lever_job = jobs.iter().find(|job| job.source == "lever").unwrap();
    let ashby_job = jobs.iter().find(|job| job.source == "ashby").unwrap();
    assert_eq!(lever_job.title, "Backend Engineer");
    assert_eq!(lever_job.state, ApplicationState::Shortlisted);
    assert_eq!(ashby_job.title, "Data Engineer");
    assert_ne!(lever_job.id, ashby_job.id);
    assert_eq!(ashby_job.last_seen.as_deref(), Some("102"));
    assert_eq!(outcome.inserted, 2);
    assert_eq!(outcome.unchanged, 1);
}

#[test]
fn changed_posting_content_creates_a_new_observation_not_a_duplicate() {
    let mut ws = Workspace::in_memory().unwrap();
    let f1 = fetcher_all();
    ws.discover(&targets(), &f1, 1_758_900_000);

    // Same listing id 401, revised title → new observation, same job row.
    let f2 = StaticFetcher::default().route(GH_URL, &greenhouse_payload("Senior Backend Engineer"));
    let second = ws.discover(
        &[DiscoveryTarget::new("greenhouse", "vercel")],
        &f2,
        1_758_906_400,
    );
    assert_eq!(second.updated, 1, "only listing 401's content changed");
    assert_eq!(second.unchanged, 1, "listing 402 is byte-identical");
    assert_eq!(
        ws.job_count().unwrap(),
        4,
        "identity is the listing identifier, not the text"
    );

    let all = ws.jobs().unwrap();
    let j401 = all
        .iter()
        .find(|j| {
            j.canonical_url.as_deref() == Some("https://boards.greenhouse.io/vercel/jobs/401")
        })
        .expect("listing 401 present");
    assert_eq!(j401.title, "Senior Backend Engineer");
    assert_eq!(j401.last_seen.as_deref(), Some("1758906400"));
}

#[test]
fn re_discovery_never_regresses_an_advanced_application() {
    let mut ws = Workspace::in_memory().unwrap();
    let f = fetcher_all();
    ws.discover(&targets(), &f, 1_758_900_000);

    let id = ws
        .jobs()
        .unwrap()
        .into_iter()
        .find(|j| {
            j.canonical_url.as_deref() == Some("https://boards.greenhouse.io/vercel/jobs/401")
        })
        .unwrap()
        .id;
    assert!(ws.set_state(&id, ApplicationState::Shortlisted).unwrap());
    assert!(ws.set_state(&id, ApplicationState::Prepared).unwrap());

    ws.discover(&targets(), &f, 1_758_900_600);

    let after = ws.job(&id).unwrap().unwrap();
    assert_eq!(
        after.state,
        ApplicationState::Prepared,
        "re-discovery must not reset a user-driven state"
    );
}

#[test]
fn illegal_state_transition_is_refused() {
    let mut ws = Workspace::in_memory().unwrap();
    ws.discover(&targets(), &fetcher_all(), 1_758_900_000);
    let id = ws.jobs().unwrap()[0].id.clone();

    // Discovered -> Confirmed skips the whole pipeline and must be refused.
    let err = ws.set_state(&id, ApplicationState::Confirmed).unwrap_err();
    assert!(matches!(err, WorkspaceError::IllegalTransition { .. }));
    assert_eq!(
        ws.job(&id).unwrap().unwrap().state,
        ApplicationState::Discovered
    );

    let missing = JobIdentityId::new("nope").unwrap();
    assert!(matches!(
        ws.set_state(&missing, ApplicationState::Shortlisted)
            .unwrap_err(),
        WorkspaceError::NotFound(_)
    ));
}

#[test]
fn forbidden_source_is_reported_with_a_reason_never_silently_skipped() {
    let mut ws = Workspace::in_memory().unwrap();
    let out = ws.discover(
        &[DiscoveryTarget::new("linkedin", "any")],
        &StaticFetcher::default(),
        1_758_900_000,
    );
    assert_eq!(out.fetched, 0, "policy must prevent the fetch entirely");
    let s = &out.coverage.sources[0];
    assert_eq!(s.state, SourceFetchState::Unsupported);
    assert!(
        s.detail.as_deref().unwrap_or("").contains("not permitted"),
        "reason must be user-visible: {s:?}"
    );
    assert!(!ws.coverage().all_fresh_and_ok());
}

#[test]
fn review_gated_source_is_also_reported_not_attempted() {
    let mut ws = Workspace::in_memory().unwrap();
    let out = ws.discover(
        &[DiscoveryTarget::new("workday", "acme")],
        &StaticFetcher::default(),
        1_758_900_000,
    );
    assert_eq!(out.fetched, 0);
    assert_eq!(out.coverage.sources[0].state, SourceFetchState::Unsupported);
}

#[test]
fn fetch_failures_are_classified_as_denied_or_network() {
    let mut ws = Workspace::in_memory().unwrap();
    let f = StaticFetcher::default()
        .failing(GH_URL, FetchFailure::AccessDenied("http 404".into()))
        .failing(LEVER_URL, FetchFailure::Network("timeout".into()))
        .route(ASHBY_URL, &ashby_payload());

    let out = ws.discover(&targets(), &f, 1_758_900_000);
    let by_source = |name: &str| {
        out.coverage
            .sources
            .iter()
            .find(|s| s.source == name)
            .unwrap()
            .clone()
    };
    assert_eq!(
        by_source("greenhouse").state,
        SourceFetchState::AccessDenied
    );
    assert_eq!(by_source("lever").state, SourceFetchState::NetworkError);
    assert_eq!(by_source("ashby").state, SourceFetchState::Ok);
    assert_eq!(by_source("ashby").results, 1);
    assert!(!out.coverage.all_fresh_and_ok());
}

#[test]
fn parser_drift_is_reported_as_drift_not_as_empty() {
    let mut ws = Workspace::in_memory().unwrap();
    let f = StaticFetcher::default().route(GH_URL, "<html>maintenance page</html>");
    let out = ws.discover(
        &[DiscoveryTarget::new("greenhouse", "vercel")],
        &f,
        1_758_900_000,
    );

    assert_eq!(out.drift, 1);
    let s = &out.coverage.sources[0];
    assert_eq!(s.state, SourceFetchState::ParserDrift);
    assert_ne!(
        s.state,
        SourceFetchState::Empty,
        "drift is not 'no jobs today'"
    );
    assert!(s.detail.is_some());
}

#[test]
fn genuinely_empty_board_is_reported_as_empty_and_verified() {
    let mut ws = Workspace::in_memory().unwrap();
    let f = StaticFetcher::default().route(GH_URL, r#"{"jobs":[]}"#);
    let out = ws.discover(
        &[DiscoveryTarget::new("greenhouse", "vercel")],
        &f,
        1_758_900_000,
    );
    assert_eq!(out.coverage.sources[0].state, SourceFetchState::Empty);
    assert!(
        out.coverage.all_fresh_and_ok(),
        "empty-but-verified is not degraded"
    );
}

#[test]
fn returned_postings_with_unusable_addresses_are_never_a_verified_empty_board() {
    let target = DiscoveryTarget::new("greenhouse", "vercel");
    let payload = r#"{"jobs":[{"id":54,"title":"Fixture role","absolute_url":"about:blank",
        "location":{"name":"Remote"},"updated_at":"2026-09-20"}]}"#;
    let mut ws = Workspace::in_memory().unwrap();
    let fetched = ws.discover(
        std::slice::from_ref(&target),
        &StaticFetcher::default().route(GH_URL, payload),
        100,
    );
    let imported = ws
        .import_fetched_board(&target, GH_URL, Ok(payload.into()), 101, |outcome| {
            Ok((outcome.clone(), None))
        })
        .unwrap();
    for outcome in [fetched, imported] {
        assert_eq!((outcome.parsed, outcome.rejected_urls), (1, 1));
        assert_eq!(outcome.coverage.sources[0].results, 0);
        assert!(!outcome.coverage.all_fresh_and_ok());
        assert_ne!(outcome.coverage.sources[0].state, SourceFetchState::Empty);
    }
    assert_eq!(ws.job_count().unwrap(), 0);
}

#[test]
fn exhausted_fetch_budget_is_refused_and_reported() {
    let mut ws = Workspace::in_memory()
        .unwrap()
        .with_budgets(ResourceBudgets {
            global_fetch: 0,
            ..ResourceBudgets::default()
        });
    let out = ws.discover(&targets(), &fetcher_all(), 1_758_900_000);
    assert_eq!(out.budget_refused, 3);
    assert_eq!(out.inserted, 0);
    for s in &out.coverage.sources {
        assert_eq!(s.state, SourceFetchState::NetworkError);
        assert!(s.detail.as_deref().unwrap_or("").contains("budget"));
    }
    assert!(
        !out.coverage.all_fresh_and_ok(),
        "a refused run must never look like a clean empty search"
    );
}

#[test]
fn urls_arriving_inside_third_party_payloads_are_distrusted() {
    let mut ws = Workspace::in_memory().unwrap();
    // A payload that tries to make us store a loopback/private URL.
    let hostile = r#"{"jobs":[
      {"id":1,"title":"Internal","absolute_url":"http://127.0.0.1:8080/admin",
       "location":{"name":"Remote"},"updated_at":"2026-09-20"},
      {"id":2,"title":"Also internal","absolute_url":"https://10.0.0.7/jobs/2",
       "location":{"name":"Remote"},"updated_at":"2026-09-20"},
      {"id":3,"title":"Legit","absolute_url":"https://boards.greenhouse.io/vercel/jobs/3",
       "location":{"name":"Remote"},"updated_at":"2026-09-20"}
    ]}"#;
    let f = StaticFetcher::default().route(GH_URL, hostile);
    let out = ws.discover(
        &[DiscoveryTarget::new("greenhouse", "vercel")],
        &f,
        1_758_900_000,
    );

    assert_eq!(out.rejected_urls, 2, "private URLs must be dropped");
    assert_eq!(out.inserted, 1);
    assert_eq!(out.coverage.sources[0].results, 1);
    assert!(!out.coverage.all_fresh_and_ok());
    assert_eq!(ws.job_count().unwrap(), 1);
    let stored = &ws.jobs().unwrap()[0];
    assert!(stored
        .canonical_url
        .as_deref()
        .unwrap()
        .starts_with("https://boards.greenhouse.io/"));
}

#[test]
fn same_requisition_under_a_new_url_becomes_an_alias_not_a_second_job() {
    let mut ws = Workspace::in_memory().unwrap();
    let first_url = "https://example.com/careers?gh_jid=401";
    let second_url = "https://example.com/careers?gh_jid=401&gh_src=mirror";
    let payload = |url: &str| {
        format!(
            r#"{{"jobs":[{{"id":401,"title":"Backend Engineer","absolute_url":"{url}",
                "location":{{"name":"Remote"}},"updated_at":"2026-09-20"}}]}}"#
        )
    };

    ws.discover(
        &[DiscoveryTarget::new("greenhouse", "vercel")],
        &StaticFetcher::default().route(GH_URL, &payload(first_url)),
        1_758_900_000,
    );
    let out = ws.discover(
        &[DiscoveryTarget::new("greenhouse", "vercel")],
        &StaticFetcher::default().route(GH_URL, &payload(second_url)),
        1_758_900_600,
    );

    assert_eq!(
        ws.job_count().unwrap(),
        1,
        "same requisition is one opportunity"
    );
    assert_eq!(out.inserted, 0);
    assert_eq!(out.unchanged, 1);
    let job = ws.jobs().unwrap().remove(0);
    assert_eq!(job.canonical_url.as_deref(), Some(first_url));
    // The alias graph is usable by the caller: a mirrored URL resolves back.
    assert_eq!(
        ws.resolve_alias(second_url).unwrap(),
        Some(job.id.as_str().to_string())
    );
    let company_url = "https://example.com/careers?gh_jid=401&locale=fr&gh_src=mirror";
    let moved = StaticFetcher::default().route(GH_URL, &payload(company_url));
    assert_eq!(
        ws.discover(
            &[DiscoveryTarget::new("greenhouse", "vercel")],
            &moved,
            1_758_901_000
        )
        .updated,
        1
    );
    assert_eq!(
        ws.job(&job.id).unwrap().unwrap().canonical_url.as_deref(),
        Some(company_url)
    );
    assert_eq!(
        ws.resolve_alias(first_url).unwrap().as_deref(),
        Some(job.id.as_str())
    );
    let tracking_update = "https://example.com/careers?gh_jid=401&locale=fr&gh_src=new-source";
    let revised = payload(tracking_update).replace("Backend Engineer", "Platform Engineer");
    assert_ne!(revised, payload(tracking_update));
    assert_eq!(
        ws.discover(
            &[DiscoveryTarget::new("greenhouse", "vercel")],
            &StaticFetcher::default().route(GH_URL, &revised),
            1_758_901_001
        )
        .updated,
        1
    );
    let saved = ws.job(&job.id).unwrap().unwrap();
    assert_eq!(saved.canonical_url.as_deref(), Some(company_url));
    assert_eq!(saved.title, "Platform Engineer");
    assert_eq!(
        ws.resolve_alias(tracking_update).unwrap().as_deref(),
        Some(job.id.as_str())
    );
}

#[test]
fn ranked_exclusions_keep_observation_order_and_exact_evidence() {
    let mut ws = Workspace::in_memory().unwrap();
    let hash = "a".repeat(64);
    for (name, last_seen, description) in [
        ("missing", None, None),
        ("older", Some("1758900001"), Some("analysis")),
        ("z-new", Some("1758900002"), Some("Rust services")),
        ("a-new", Some("1758900002"), Some("\u{2003}\u{a0}")),
    ] {
        let id = JobIdentityId::new(name).unwrap();
        ws.import_job(StoredJob {
            id: id.clone(),
            title: "Engineer".into(),
            employer: "Fictional employer".into(),
            location: "Toronto, Canada".into(),
            state: ApplicationState::Discovered,
            canonical_url: None,
            content_hash: Some(hash.clone()),
            first_seen: None,
            last_seen: last_seen.map(str::to_owned),
            remote: false,
            source: "fictional".into(),
            requisition_id: None,
            posted_at: None,
        })
        .unwrap();
        ws.store.set_job_description(&id, description).unwrap();
        ws.store
            .set_job_remote_evidence(&id, &hash, Some(false))
            .unwrap();
    }
    let expected = ["a-new", "z-new", "older", "missing"];
    let mut original_order = Vec::new();
    ws.store
        .visit_jobs_with_descriptions_and_remote(|job, _, _| {
            original_order.push(job.id.as_str().to_owned());
        })
        .unwrap();
    assert_eq!(original_order, expected);

    let ranked = ws
        .ranked(
            &CampaignConstraints {
                remote_only: true,
                ..CampaignConstraints::default()
            },
            &["Rust".into()],
            1_758_900_100,
        )
        .unwrap();
    assert!(ranked.strict.is_empty());
    assert_eq!(
        ranked
            .excluded
            .iter()
            .map(|row| row.job.id.as_str())
            .collect::<Vec<_>>(),
        expected
    );
    assert!(!ranked.excluded[0].description_available);
    assert!(ranked.excluded[1].description_available);
    assert_eq!(ranked.excluded[1].matched_skills, ["Rust"]);
    assert!(!ranked.excluded[3].description_available);
}

#[test]
fn ranked_separates_strict_results_from_the_excluded_bucket() {
    let mut ws = Workspace::in_memory().unwrap();
    ws.discover(&targets(), &fetcher_all(), 1_758_900_000);

    let skills = vec!["rust".to_string(), "sqlite".to_string()];

    // No constraints: everything is strict, and matching is explainable.
    let all = ws
        .ranked(&CampaignConstraints::default(), &skills, 1_758_900_100)
        .unwrap();
    assert_eq!(all.strict.len(), 4);
    assert!(all.excluded.is_empty());
    assert_eq!(
        all.strict[0].job.title, "Rust Platform Engineer",
        "best evidence match ranks first"
    );
    assert!(all.strict[0].matched_skills.contains(&"rust".to_string()));
    assert!(!all.strict[0].matched_skills.contains(&"sqlite".to_string()));

    // Remote-only: Lever states remote, Ashby states non-remote, Greenhouse is unknown.
    let remote_only = CampaignConstraints {
        remote_only: true,
        ..CampaignConstraints::default()
    };
    let r1 = ws.ranked(&remote_only, &skills, 1_758_900_100).unwrap();
    assert_eq!(r1.strict.len(), 3);
    assert!(r1
        .strict
        .iter()
        .any(|row| row.job.source == "lever" && row.unknown_constraints.is_empty()));
    assert_eq!(
        r1.strict
            .iter()
            .filter(|row| row.job.source == "greenhouse"
                && row
                    .unknown_constraints
                    .iter()
                    .any(|reason| reason.contains("remote status not established")))
            .count(),
        2
    );
    assert_eq!(r1.excluded.len(), 1);
    assert_eq!(r1.excluded[0].job.source, "ashby");
    assert!(
        r1.excluded
            .iter()
            .all(|e| e.reasons.iter().any(|x| x.starts_with("remote:"))),
        "each exclusion must carry its remote: reason"
    );

    let unknown_salary = CampaignConstraints {
        salary: Some((10_000_000, 20_000_000)),
        allow_unknown_salary: true,
        ..CampaignConstraints::default()
    };
    let unknown = ws.ranked(&unknown_salary, &skills, 1_758_900_100).unwrap();
    assert_eq!(unknown.strict.len(), 4);
    assert!(unknown.strict.iter().all(|row| row
        .unknown_constraints
        .iter()
        .any(|reason| reason.contains("no comparable salary evidence"))));

    // These fixtures have no comparable salary, so none may satisfy a salary floor.
    // This is the "unknown never silently passes a hard constraint" rule.
    let with_salary = CampaignConstraints {
        remote_only: true,
        salary: Some((10_000_000, 20_000_000)),
        ..CampaignConstraints::default()
    };
    let r2 = ws.ranked(&with_salary, &skills, 1_758_900_100).unwrap();
    assert!(
        r2.strict.is_empty(),
        "an unstated salary must never satisfy a stated salary floor"
    );
    assert_eq!(r2.excluded.len(), 4);
    assert!(r2
        .excluded
        .iter()
        .any(|e| e.reasons.iter().any(|x| x.starts_with("salary:"))));
}

#[test]
fn freshness_uses_the_observation_time_not_the_publication_date() {
    let mut ws = Workspace::in_memory().unwrap();
    ws.discover(&targets(), &fetcher_all(), 1_758_900_000);
    let fresh = ws
        .ranked(&CampaignConstraints::default(), &[], 1_758_900_100)
        .unwrap();
    assert!(matches!(fresh.strict[0].freshness, Freshness::Fresh { .. }));

    // Same data, viewed 10 days later: stale, and it says so.
    let later = ws
        .ranked(
            &CampaignConstraints::default(),
            &[],
            1_758_900_000 + 10 * 24 * 3600,
        )
        .unwrap();
    assert!(matches!(later.strict[0].freshness, Freshness::Stale { .. }));
}

/// Live end-to-end run: real HTTPS, real adapters, real store.
/// `cargo test -p waypoint_workspace -- --ignored`
#[test]
#[ignore = "requires network access"]
fn live_discovery_end_to_end() {
    let mut ws = Workspace::in_memory().unwrap();
    let out = ws.discover(
        &[
            DiscoveryTarget::new("greenhouse", "vercel"),
            DiscoveryTarget::new("ashby", "ashby"),
        ],
        &LiveFetcher::default(),
        1_758_900_000,
    );
    println!("{}", out.summary());
    assert!(
        out.inserted > 10,
        "expected real postings, got {}",
        out.inserted
    );
    assert_eq!(out.drift, 0, "live payloads must match the pinned adapters");
    assert_eq!(out.rejected_urls, 0);

    let ranked = ws
        .ranked(
            &CampaignConstraints::default(),
            &["rust".to_string(), "python".to_string()],
            1_758_900_000,
        )
        .unwrap();
    assert_eq!(ranked.strict.len(), out.inserted);
    println!(
        "top: {} @ {} (score {:.2}, matched {:?})",
        ranked.strict[0].job.title,
        ranked.strict[0].job.employer,
        ranked.strict[0].score,
        ranked.strict[0].matched_skills
    );
}

#[test]
fn facts_are_sealed_on_disk_and_survive_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let dir = directory.path();
    let secret = "Zx9 confidential: negotiating a notice-period waiver with a competitor";

    {
        let mut ws = crate::Workspace::open(dir).unwrap();
        ws.add_fact(secret, crate::work::FactOrigin::UserAttested)
            .unwrap();
        assert_eq!(ws.facts().unwrap()[0].text, secret);
    }

    // Reopening must find the fact itself, not an empty string left behind by
    // a sealed column nobody unseals.
    let ws = crate::Workspace::open(dir).unwrap();
    let facts = ws.facts().unwrap();
    assert_eq!(facts.len(), 1);
    assert_eq!(
        facts[0].text, secret,
        "a sealed fact must round-trip through close and reopen"
    );

    let status = ws.sealing_status();
    assert!(
        status.contains("Windows account") || status.starts_with("NOT encrypted"),
        "the status must be one of the two honest answers: {status}"
    );

    if waypoint_seal::platform_sealer().map(|s| s.kind()) == Some(waypoint_seal::SealerKind::Dpapi)
    {
        let db = std::fs::read(dir.join("jobs.sqlite3")).unwrap();
        assert!(
            !db.windows(secret.len()).any(|w| w == secret.as_bytes()),
            "the candidate's own words must not be readable in the workspace file"
        );
    } else {
        eprintln!("no sealing backend on this host; absence assertion skipped");
    }

    drop(ws);
    directory.close().unwrap();
}

#[test]
fn published_pay_revises_the_same_job_and_removed_terms_stay_removed_after_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let target = [DiscoveryTarget::new("lever", "spotify")];
    let mut source = serde_json::json!([{"id":"fixture-pay", "text":"Production Editor", "hostedUrl":"https://jobs.lever.co/spotify/fixture-pay", "descriptionPlain":"Published duties", "salaryRange":{"min":92000, "max":102000, "currency":"USD", "interval":"per-year"}}]);
    let fetch =
        |body: &serde_json::Value| StaticFetcher::default().route(LEVER_URL, &body.to_string());
    let mut ws = Workspace::open(directory.path()).unwrap();
    assert_eq!(ws.discover(&target, &fetch(&source), 100).inserted, 1);
    let before = ws.jobs().unwrap().remove(0);
    let id = &before.id;
    assert_eq!(
        ws.published_salary(id).unwrap().unwrap().observed_at,
        Some(100)
    );
    ws.set_state(id, ApplicationState::Shortlisted).unwrap();
    ws.set_job_visibility(id, true, 0).unwrap();
    let unchanged = ws.discover(&target, &fetch(&source), 105);
    assert_eq!(unchanged.unchanged, 1);
    source[0]["salaryRange"]["max"] = serde_json::json!(112000);
    assert_eq!(ws.discover(&target, &fetch(&source), 110).updated, 1);
    assert_ne!(
        ws.job(id).unwrap().unwrap().content_hash,
        before.content_hash
    );
    source[0]["descriptionPlain"] = serde_json::json!("New published duties");
    assert_eq!(
        ws.discover(&target, &fetch(&source), 120)
            .kept_saved_descriptions,
        0
    );
    assert_eq!(
        ws.job_description(id).unwrap().as_deref(),
        Some("New published duties")
    );
    ws.replace_reviewed_description(
        id,
        Some("New published duties"),
        "My reviewed duties",
        "125",
    )
    .unwrap();
    source[0]["salaryDescriptionPlain"] = serde_json::json!("Region B only");
    assert_eq!(
        ws.discover(&target, &fetch(&source), 130)
            .kept_saved_descriptions,
        1
    );
    drop(ws);
    let mut ws = Workspace::open(directory.path()).unwrap();
    let observation = ws.published_salary(id).unwrap().unwrap();
    assert_eq!(observation.range.maximum.as_deref(), Some("112000"));
    assert_eq!(observation.range.terms.as_deref(), Some("Region B only"));
    assert_eq!(observation.observed_at, Some(130));
    let prior = source.clone();
    source[0].as_object_mut().unwrap().remove("salaryRange");
    assert_eq!(ws.discover(&target, &fetch(&source), 140).updated, 1);
    assert_eq!(ws.discover(&target, &fetch(&prior), 135).superseded, 1);
    drop(ws);
    let ws = Workspace::open(directory.path()).unwrap();
    assert_eq!(ws.published_salary(id).unwrap(), None);
    assert_eq!(
        ws.job_description(id).unwrap().as_deref(),
        Some("My reviewed duties")
    );
    assert_eq!(
        ws.job(id).unwrap().unwrap().state,
        ApplicationState::Shortlisted
    );
    assert!(ws.job_visibility_overrides().unwrap()[id.as_str()].archived);
}

#[test]
fn ashby_tier_revisions_preserve_the_saved_job_and_remove_only_current_pay() {
    let dir = tempfile::tempdir().unwrap();
    let mut ws = Workspace::open(dir.path()).unwrap();
    let target = [DiscoveryTarget::new("ashby", "ashby")];
    let mut source = serde_json::json!({"jobs":[{
        "id":"tier-job","title":"Editor","jobUrl":"https://jobs.ashbyhq.com/ashby/tier-job",
        "descriptionPlain":"Initial description","compensation":{"compensationTiers":[
            {"title":"A","components":[{"compensationType":"Salary","currencyCode":"EUR","minValue":75000}]},
            {"title":"B","components":[{"compensationType":"Salary","currencyCode":"CAD","minValue":90000}]}
        ]}
    }]});
    let fetch =
        |body: &serde_json::Value| StaticFetcher::default().route(ASHBY_URL, &body.to_string());
    assert_eq!(ws.discover(&target, &fetch(&source), 100).inserted, 1);
    let initial = ws.jobs().unwrap().remove(0);
    let id = &initial.id;
    ws.set_state(id, ApplicationState::Shortlisted).unwrap();
    ws.set_job_visibility(id, true, 0).unwrap();
    ws.replace_reviewed_description(
        id,
        Some("Initial description"),
        "Candidate-reviewed wording",
        "101",
    )
    .unwrap();
    source["jobs"][0]["compensation"]["compensationTiers"][1]["components"][0]["minValue"] =
        serde_json::json!(112000);
    assert_eq!(ws.discover(&target, &fetch(&source), 110).updated, 1);
    assert_ne!(
        ws.job(id).unwrap().unwrap().content_hash,
        initial.content_hash
    );
    assert_eq!(ws.discover(&target, &fetch(&source), 111).unchanged, 1);
    drop(ws);
    let mut ws = Workspace::open(dir.path()).unwrap();
    let saved = ws.published_compensation(id).unwrap().unwrap();
    assert_eq!(saved.observed_at, Some(111));
    assert_eq!(
        saved.compensation.tiers[1].components[0].minimum.as_deref(),
        Some("112000")
    );
    assert_eq!(
        ws.job_description(id).unwrap().as_deref(),
        Some("Candidate-reviewed wording")
    );
    assert_eq!(
        ws.job(id).unwrap().unwrap().state,
        ApplicationState::Shortlisted
    );
    assert!(ws.job_visibility_overrides().unwrap()[id.as_str()].archived);
    let old = source.clone();
    source["jobs"][0]["compensation"] = serde_json::json!({"compensationTiers":[]});
    assert_eq!(ws.discover(&target, &fetch(&source), 120).updated, 1);
    assert!(ws.published_compensation(id).unwrap().is_none());
    assert_eq!(ws.discover(&target, &fetch(&old), 115).superseded, 1);
    assert!(ws.published_compensation(id).unwrap().is_none());
}
