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
