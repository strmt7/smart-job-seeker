//! Opt-in, anonymous one-page check against an independently selected public
//! listing. No live browser, uploads, credentials, or redirects.
//! Text inference requires a second, explicit opt-in and uses the installed model.
use super::structured_or_fallback;
use scraper::{Html, Selector};
use waypoint_browser::capture_session::{public_read::PublicReader, CaptureBudget};
use waypoint_domain::{posting_identity::same_identity_text, sha256_hex, JobIdentityId};
use waypoint_workspace::{default_registry, Workspace};

/// Read a reviewed URL exactly as selected. The digest binds it to a prior
/// search observation. Queries and fragments are outside this static check.
#[test]
#[ignore = "one explicitly reviewed public listing plus robots policy, read-only"]
fn observe_public_listing() {
    let field = |key| std::env::var(key).unwrap();
    let url = field("WAYPOINT_LISTING_URL");
    let digest = field("WAYPOINT_LISTING_SHA256");
    assert_eq!(sha256_hex(url.as_bytes()), digest);
    let parsed = url::Url::parse(&url).unwrap();
    assert!(
        parsed.scheme() == "https"
            && parsed.username().is_empty()
            && parsed.password().is_none()
            && parsed.query().is_none()
            && parsed.fragment().is_none()
            && parsed.port().is_none()
            && waypoint_connectors::is_public_host_url(&url)
    );
    let title = field("WAYPOINT_LISTING_TITLE");
    let employer = field("WAYPOINT_LISTING_EMPLOYER");
    let dir =
        tempfile::tempdir_in(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"))
            .unwrap();
    let mut reader = PublicReader::start(
        &dir.path().join("anonymous"),
        &url,
        default_registry(),
        CaptureBudget {
            resources: 3,
            requests: 4,
            body_bytes: 2 * 1024 * 1024,
            received_bytes: 4 * 1024 * 1024,
            seconds: 45,
        },
        Default::default(),
    )
    .unwrap();
    let document = reader.read(&url, &|u| u == url);
    println!(
        "address={digest} responses={}",
        reader.report()["responses"]
    );
    let doc = match document {
        Ok(doc) if doc.receipt.mime.as_deref() == Some("text/html") => doc,
        Ok(_) => {
            println!("gap=unexpected_type");
            return;
        }
        Err(gap) => {
            println!("gap={gap:?}");
            return;
        }
    };
    let html = Html::parse_document(std::str::from_utf8(&doc.body).unwrap());
    let scripts: Vec<_> = html
        .select(&Selector::parse("script[type]").unwrap())
        .filter(|s| {
            s.attr("type")
                .is_some_and(|v| v.trim().eq_ignore_ascii_case("application/ld+json"))
        })
        .filter(|s| {
            !s.ancestors()
                .filter_map(scraper::ElementRef::wrap)
                .any(|p| matches!(p.value().name(), "template" | "noscript"))
        })
        .map(|s| s.text().collect::<String>())
        .filter(|s| !s.trim().is_empty())
        .collect();
    println!("body={} blocks={}", doc.receipt.body_sha256, scripts.len());
    assert!(
        scripts.len() <= waypoint_browser::MAX_STRUCTURED_SCRIPTS
            && scripts.iter().map(String::len).sum::<usize>() <= 1024 * 1024
    );
    let job = match structured_or_fallback(&scripts, &url) {
        Ok((Some(job), _)) => job,
        Ok((None, partial)) => {
            if std::env::var("WAYPOINT_OBSERVE_TEXT").as_deref() != Ok("1") || partial.is_some() {
                println!("gap=text_needed partial={}", partial.is_some());
                return;
            }
            // Static HTML is a controlled comparison, not a rendered DOM.
            let source = html
                .root_element()
                .descendants()
                .filter(|node| node.value().is_text())
                .filter(|node| {
                    !node
                        .ancestors()
                        .filter_map(scraper::ElementRef::wrap)
                        .any(|el| {
                            matches!(
                                el.value().name(),
                                "script"
                                    | "style"
                                    | "template"
                                    | "noscript"
                                    | "input"
                                    | "textarea"
                                    | "select"
                            )
                        })
                })
                .filter_map(|node| node.value().as_text())
                .flat_map(|text| text.split_whitespace())
                .collect::<Vec<_>>()
                .join(" ");
            let page =
                &source[..source.floor_char_boundary(source.len().min(super::TEXT_SAMPLE_BYTES))];
            println!(
                "text_sha256={} bytes={} sampled={}",
                sha256_hex(source.as_bytes()),
                source.len(),
                page.len()
            );
            assert!(crate::strata_profile::selected(None).unwrap());
            let observer = dir.path().join("observer");
            std::fs::create_dir(&observer).unwrap();
            let empty = Workspace::open_encrypted(&observer).unwrap();
            let model = super::ModelSelection::configured(&empty).unwrap();
            drop(empty);
            let (job, receipt) =
                super::interpret_listing_text(model, page, &url, None, None).unwrap();
            let receipt = receipt.unwrap();
            for key in [
                "engine",
                "model",
                "ram_budget_gib",
                "version",
                "context_tokens",
                "reasoning_effort",
                "connection",
                "listener_closed",
                "stopped",
                "verified_completions",
                "minimum_free_ram",
                "peak_sampled_gpu_bytes",
                "frames",
            ] {
                println!("{key}={}", receipt[key]);
            }
            println!("kind={} sampled={} audit={} warnings={} roles={} exact_description={} closure_warning={}",
                job["page_kind"],job["classification_sampled"],job["employer_audit"]["status"],
                job["extraction_warnings"].as_array().unwrap().len(),job["other_roles_status"],
                job["description"].as_str().is_some_and(|s| !s.is_empty() && page.contains(s)),
                job["extraction_warnings"].as_array().unwrap().iter().any(|v|v.as_str().unwrap().contains("closure check")));
            job
        }
        Err(reason) => {
            println!("gap=review reason={reason}");
            return;
        }
    };
    let agrees = |key: &str, expected: &str| {
        job[key]
            .as_str()
            .is_some_and(|actual| same_identity_text(actual, expected))
    };
    let matched = (agrees("title", &title), agrees("employer", &employer));
    println!(
        "title={} employer={} description_bytes={}",
        matched.0,
        matched.1,
        job["description"].as_str().unwrap().len()
    );
    if matched != (true, true) {
        println!("gap=identity");
        return;
    }
    if std::env::var("WAYPOINT_OBSERVE_TEXT").as_deref() == Ok("1") {
        // Compare independent public reads without logging the posting itself.
        let description = job["description"].as_str().unwrap().to_lowercase();
        let words = description
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>();
        let spans = words
            .windows(5)
            .map(|w| sha256_hex(w.join(" ").as_bytes())[..16].to_owned())
            .collect::<std::collections::BTreeSet<_>>();
        println!("spans={}", serde_json::json!(spans));
    }
    let path = dir.path().join("workspace");
    std::fs::create_dir(&path).unwrap();
    let mut ws = Workspace::open_encrypted(&path).unwrap();
    let save = |ws: &mut Workspace| {
        crate::manual_job::add_inspected(ws, &job, crate::now(), None).unwrap()
    };
    let peer = std::env::var_os("WAYPOINT_PEER_SHA256").map(|hash| {
        let board = field("WAYPOINT_BOARD");
        let provider = field("WAYPOINT_PROVIDER");
        let plan =
            waypoint_connectors::discovery_plan(&default_registry(), &provider, &board).unwrap();
        let (_, _, feed) = crate::application_destination_sample::frozen_board(&provider, &board);
        let (posts, key) = if provider == "greenhouse" {
            (&feed["jobs"], "absolute_url")
        } else {
            (&feed, "hostedUrl")
        };
        let hash = hash.into_string().unwrap();
        let matches = posts
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| {
                row[key]
                    .as_str()
                    .is_some_and(|link| sha256_hex(link.as_bytes()) == hash)
            })
            .collect::<Vec<_>>();
        assert_eq!(matches.len(), 1);
        let subset = if provider == "greenhouse" {
            serde_json::json!({"jobs":matches,"meta":{"total":1}})
        } else {
            serde_json::json!(matches)
        };
        let fixture =
            waypoint_workspace::StaticFetcher::default().route(&plan.url, &subset.to_string());
        assert_eq!(
            ws.discover(
                &[waypoint_workspace::DiscoveryTarget::new(&provider, &board)],
                &fixture,
                crate::now()
            )
            .inserted,
            1
        );
        let other = ws.jobs().unwrap().pop().unwrap();
        assert_eq!(
            sha256_hex(other.canonical_url.as_ref().unwrap().as_bytes()),
            hash
        );
        other.id
    });
    let first = save(&mut ws);
    let id = JobIdentityId::new(first["id"].as_str().unwrap()).unwrap();
    drop(ws);
    let mut ws = Workspace::open_encrypted(&path).unwrap();
    let reopened = ws.job(&id).unwrap().unwrap();
    assert_eq!(reopened.canonical_url.as_deref(), Some(url.as_str()));
    assert_eq!(reopened.title, job["title"]);
    assert_eq!(reopened.employer, job["employer"]);
    assert_eq!(
        ws.job_description(&id).unwrap().unwrap_or_default(),
        job["description"]
    );
    let repeat = save(&mut ws);
    assert_eq!(repeat["existing"], true);
    assert_eq!(repeat["id"], first["id"]);
    if let Some(other) = peer {
        assert_ne!(other, id);
        assert_eq!(ws.job_count().unwrap(), 2);
        for (focus, peer) in [(&id, &other), (&other, &id)] {
            let page = ws.duplicate_review_page(focus, "").unwrap();
            let pending = page.pairs.iter().any(|pair| {
                pair.status == "pending"
                    && (pair.job_a == peer.as_str() || pair.job_b == peer.as_str())
            });
            println!("proposals={} peer_pending={pending}", page.total);
        }
    } else {
        assert_eq!(ws.job_count().unwrap(), 1);
    }
    println!("reopened=true repeat_identity=true");
}

/// Construct text-only cases from public publisher sections. The section labels
/// and introduction are independent of the model and are used only for grading.
fn requirement_sample() -> Vec<(usize, String, String, String)> {
    let board = std::env::var("WAYPOINT_BOARD").unwrap();
    let provider = std::env::var("WAYPOINT_PROVIDER").unwrap();
    assert!(matches!(provider.as_str(), "lever" | "lever-eu"));
    let (_, _, raw) = crate::application_destination_sample::frozen_board(&provider, &board);
    let rows = raw.as_array().unwrap();
    let mut cases = vec![];
    for (index, row) in rows.iter().enumerate() {
        let intro = row["descriptionPlain"].as_str().unwrap_or_default();
        let mut text = intro.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() {
            continue;
        }
        for section in row["lists"].as_array().into_iter().flatten() {
            let name = section["text"].as_str().unwrap_or_default().trim();
            let fragment = Html::parse_fragment(section["content"].as_str().unwrap_or_default());
            let requirements = fragment
                .root_element()
                .text()
                .flat_map(str::split_whitespace)
                .collect::<Vec<_>>()
                .join(" ");
            text.push_str(&format!(" {name} {requirements}"));
            if matches!(
                name.trim_end_matches(':'),
                "Requirements" | "What We Require"
            ) && !requirements.is_empty()
            {
                assert!(text.len() <= super::TEXT_SAMPLE_BYTES);
                cases.push((
                    index,
                    row["text"].as_str().unwrap().to_owned(),
                    text,
                    requirements,
                ));
                break;
            }
        }
    }
    println!("board={board} rows={} labeled={}", rows.len(), cases.len());
    assert!(!cases.is_empty());
    cases
}

/// Upper bound on selection. Give the resolver the ideal range, without
/// inferring how often a model would pick it. Check the last requirement.
#[test]
#[ignore = "requires a digest-bound public posting snapshot"]
fn measure_requirement_reach() {
    let cases = requirement_sample();
    let mut reachable = 0;
    let mut omitted_tail = 0;
    for (_, _, text, required) in &cases {
        let (segments, clipped) = super::listing_description_segments(text);
        assert!(!clipped);
        let last = segments.len().checked_sub(1).unwrap();
        omitted_tail += usize::from(segments[last].1 != text.len());
        let quote = &text[..text.floor_char_boundary(100.min(text.len()))];
        let selection = serde_json::json!({"start":0,"end":last});
        let selected = super::resolve_role_passage(text, &segments, quote, &selection);
        reachable +=
            usize::from(selected.is_some_and(|s| s.starts_with(quote) && s.ends_with(required)));
    }
    println!(
        "reachable={reachable} omitted_tail={omitted_tail} total={}",
        cases.len()
    );
    assert_eq!(reachable, cases.len());
}

/// Check how often the last qualification can be kept without the next
/// role. Both inputs contain the same words. Only the separator changes.
/// This measures selectable source boundaries, not model accuracy.
#[test]
#[ignore = "requires a digest-bound public posting snapshot"]
fn measure_adjacent_role_boundaries() {
    let cases = requirement_sample();
    let mut flat = 0;
    let mut blocks = 0;
    let mut lost = 0;
    for (_, _, text, required) in &cases {
        let fits = |separator| {
            let input = format!("{text}{separator}Assistant Curator at Example Museum. Maintain the museum collection.");
            let (segments, clipped) = super::listing_description_segments(&input);
            assert!(!clipped);
            let Some(last) = segments.iter().position(|&(_, end)| end == text.len()) else {
                return false;
            };
            let quote = &input[..input.floor_char_boundary(100.min(text.len()))];
            let choice = serde_json::json!({"start":0,"end":last});
            let selected = super::resolve_role_passage(&input, &segments, quote, &choice);
            selected.is_some_and(|s| s == text && s.ends_with(required))
        };
        let before = fits(' ');
        let after = fits('\n');
        flat += usize::from(before);
        blocks += usize::from(after);
        lost += usize::from(before && !after);
    }
    println!(
        "flat={flat} blocks={blocks} lost={lost} total={}",
        cases.len()
    );
    assert_eq!(lost, 0);
    assert_eq!(blocks, cases.len());
}

/// Probe only the selector and association check. A neighboring role is
/// appended as a negative control. No URL, browser or form action is involved.
#[test]
#[ignore = "requires frozen public postings and the installed Muse profile"]
fn native_requirement_reach() {
    let index: usize = std::env::var("WAYPOINT_POSTING_INDEX")
        .unwrap()
        .parse()
        .unwrap();
    let (_, title, text, required) = requirement_sample()
        .into_iter()
        .find(|row| row.0 == index)
        .unwrap();
    let employer = std::env::var("WAYPOINT_BOARD").unwrap();
    let quote = &text[..text.floor_char_boundary(100)];
    let adjacent = format!("{text} Other openings Assistant Curator at Example Museum. Separate job in Athens. Cataloguing experience required.");
    let model = super::ModelSelection::configured(&Workspace::in_memory().unwrap()).unwrap();
    let _lease = crate::doc_suggest::lease().unwrap();
    let deadline = std::time::Instant::now() + super::MODEL_WORK_BUDGET;
    let (results, receipt) = model
        .run_advisory(
            std::sync::Arc::new(move || {
                crate::runtime_start::check_shutting_down()?;
                if std::time::Instant::now() >= deadline {
                    return Err("Selector time limit".into());
                }
                Ok(())
            }),
            |model| {
                let mut outcomes = Vec::new();
                for input in [&text, &adjacent] {
                    let mut warnings = Vec::new();
                    let selected = super::select_role_passage(
                        model,
                        input,
                        &title,
                        &employer,
                        quote,
                        &mut warnings,
                    )
                    .unwrap_or_default();
                    let clean = !selected.is_empty() && text.contains(selected);
                    let retained = selected.contains(&required);
                    println!(
                        "source={} selected={} required={retained} clean={clean} warnings={}",
                        input.len(),
                        selected.len(),
                        warnings.len()
                    );
                    outcomes.push(clean && retained);
                }
                Ok(outcomes)
            },
        )
        .unwrap();
    let r = receipt.unwrap();
    for key in [
        "engine",
        "version",
        "model",
        "initial_free_ram",
        "ram_reserve_bytes",
        "reasoning_effort",
        "connection",
        "context_tokens",
        "verified_completions",
        "stopped",
        "listener_closed",
        "minimum_free_ram",
        "peak_sampled_gpu_bytes",
    ] {
        println!("{key}={}", r[key]);
    }
    assert_eq!(results, [true, true]);
}

fn has_warning(job: &serde_json::Value, prefix: &str) -> bool {
    job["extraction_warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v.as_str().is_some_and(|s| s.starts_with(prefix)))
}

/// Check a normalized text-only posting against independently chosen source lines.
/// The input is a public board snapshot or a fictional example, never a live form.
fn grade_text_case(
    title: &str,
    employer: &str,
    url: &str,
    paragraphs: &[&str],
    expected: &[usize],
) {
    let separator = match std::env::var("WAYPOINT_LISTING_LAYOUT").as_deref() {
        Ok("blocks") => "\n",
        Err(std::env::VarError::NotPresent) | Ok("flat") => " ",
        _ => panic!("Expected blocks or flat layout"),
    };
    println!("block_breaks={}", separator == "\n");
    let source = format!(
        "{employer}{separator}{title}{separator}{}",
        paragraphs
            .iter()
            .copied()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(separator)
    );
    assert!(source.len() <= super::TEXT_SAMPLE_BYTES && !expected.is_empty());
    assert!(expected.iter().all(|&i| !paragraphs[i].is_empty()));
    let dir = tempfile::tempdir().unwrap();
    let mut ws = Workspace::open_encrypted(dir.path()).unwrap();
    let model = super::ModelSelection::configured(&ws).unwrap();
    let (job, receipt) = super::interpret_listing_text(model, &source, url, None, None).unwrap();
    let receipt = receipt.unwrap();
    let description = job["description"].as_str().unwrap();
    let matched = |key: &str, text: &str| {
        job[key]
            .as_str()
            .is_some_and(|s| same_identity_text(s, text))
    };
    // Report independent comparisons and offsets without logging actual job text.
    for (key, reference) in [("title", title), ("employer", employer)] {
        let actual = job[key].as_str().unwrap();
        println!(
            "{key}_match={} offset={:?} bytes={}/{} prefix={} contains={}",
            matched(key, reference),
            source.find(actual),
            actual.len(),
            reference.len(),
            reference.starts_with(actual),
            actual.contains(reference)
        );
    }
    let identity = matched("title", title) && matched("employer", employer);
    let rivals = job["other_open_roles"].as_array().unwrap();
    println!(
        "other_roles={} count={} rejected={} aliases={} removed={} expanded={} missing={} mixed={}",
        job["other_roles_status"],
        rivals.len(),
        job["rejected_role_suggestions"],
        rivals
            .iter()
            .filter(|v| v.as_str().is_some_and(|s| title.contains(s)))
            .count(),
        has_warning(&job, "Description was omitted because it mentions"),
        has_warning(&job, "This model-selected"),
        has_warning(&job, "description was missing"),
        has_warning(&job, "Description was omitted because its association")
    );
    for &i in expected {
        println!("line={i} kept={}", description.contains(paragraphs[i]));
    }
    let retained = expected
        .iter()
        .filter(|&&i| description.contains(paragraphs[i]))
        .count();
    println!("identity={identity} kind={} audit={} source={} description={} paragraphs={retained}/{} warnings={} verified={} minimum_free_ram={} stopped={} closed={}",job["page_kind"],job["employer_audit"]["status"],source.len(),description.len(),expected.len(),job["extraction_warnings"].as_array().unwrap().len(),receipt["verified_completions"],receipt["minimum_free_ram"],receipt["stopped"],receipt["listener_closed"]);
    assert!(identity && !description.is_empty() && source.contains(description));
    let saved = crate::manual_job::add_inspected(&mut ws, &job, crate::now(), None).unwrap();
    let id = JobIdentityId::new(saved["id"].as_str().unwrap()).unwrap();
    drop(ws);
    let mut reopened = Workspace::open_encrypted(dir.path()).unwrap();
    let record = reopened.job(&id).unwrap().unwrap();
    assert_eq!(record.canonical_url.as_deref(), Some(url));
    assert_eq!(record.title, job["title"]);
    assert_eq!(record.employer, job["employer"]);
    assert_eq!(
        reopened.job_description(&id).unwrap().unwrap_or_default(),
        description
    );
    let repeat = crate::manual_job::add_inspected(&mut reopened, &job, crate::now(), None).unwrap();
    assert_eq!(repeat["existing"], true);
    assert_eq!(repeat["id"], saved["id"]);
    assert_eq!(reopened.job_count().unwrap(), 1);
    println!("reopened=true repeat_identity=true");
    assert_eq!(retained, expected.len());
    assert_eq!(job["page_kind"], "vacancy");
    assert_eq!(job["employer_audit"]["status"], "supported");
}

#[test]
#[ignore = "requires an annotated public text snapshot and the installed Muse profile"]
fn native_text_sections() {
    let field = |key| std::env::var(key).unwrap();
    let provider = field("WAYPOINT_PROVIDER");
    let board = field("WAYPOINT_BOARD");
    let (_, _, raw) = crate::application_destination_sample::frozen_board(&provider, &board);
    let posting = &raw[field("WAYPOINT_POSTING_INDEX").parse::<usize>().unwrap()];
    let url = posting["hostedUrl"].as_str().unwrap();
    assert_eq!(sha256_hex(url.as_bytes()), field("WAYPOINT_LISTING_SHA256"));
    let expected: Vec<usize> = serde_json::from_str(&field("WAYPOINT_REQUIRED_LINES")).unwrap();
    let normalized: Vec<_> = posting["descriptionPlain"]
        .as_str()
        .unwrap()
        .lines()
        .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect();
    let paragraphs: Vec<_> = normalized.iter().map(String::as_str).collect();
    grade_text_case(
        posting["text"].as_str().unwrap(),
        &field("WAYPOINT_LISTING_EMPLOYER"),
        url,
        &paragraphs,
        &expected,
    );
}

#[test]
#[ignore = "fictional Greek text-only listing with the installed Muse profile"]
fn native_greek_sections() {
    grade_text_case("Μηχανικός Λογισμικού","Εργαστήριο Δείγμα","https://example.org/careers/fictional", &[
        "Το Εργαστήριο Δείγμα αναζητά Μηχανικό Λογισμικού για την ομάδα έρευνας στην Αθήνα. Η θέση είναι πλήρους απασχόλησης με δυνατότητα εργασίας από το σπίτι δύο ημέρες την εβδομάδα.",
        "Θα σχεδιάζετε και θα συντηρείτε εφαρμογές για την ανάλυση δεδομένων από περιβαλλοντικούς αισθητήρες.",
        "Θα συνεργάζεστε με ερευνητές για την τεκμηρίωση των αποτελεσμάτων και θα γράφετε αυτοματοποιημένες δοκιμές.",
        "Απαραίτητα προσόντα",
        "Απαιτούνται τρία έτη εμπειρίας στην ανάπτυξη εφαρμογών με Python και καλή γνώση SQL.",
        "Απαραίτητη η άριστη γνώση ελληνικών.",
    ],&[1,2,4,5]);
}
