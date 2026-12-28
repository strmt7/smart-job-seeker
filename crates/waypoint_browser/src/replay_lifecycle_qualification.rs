//! Private, native control-plane qualification. No product debug API.
use super::CdpDriver;
use serde_json::json;
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
use waypoint_applications::{
    driver::BrowserDriver,
    form_mapping::{BrowserCommand, FormFieldType, PacketValue},
};

#[test]
#[ignore = "explicit frozen fictional replay, selected engine, owned Windows qualification"]
fn closed_interceptor_releases_aliases_before_reattachment() {
    let (path, mut driver, ready) = frozen_fixture();
    driver
        .execute(&BrowserCommand::Fill {
            selector: "#name".into(),
            value: PacketValue::Text("Fictional retained name".into()),
        })
        .unwrap();
    let targets = driver
        .cdp
        .call_browser("Target.getTargets", json!({}))
        .unwrap();
    let matching: Vec<_> = targets["targetInfos"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|info| info["type"] == "page" && info["url"] == ready.entry_url)
        .collect();
    assert_eq!(matching.len(), 1);
    let target_id = matching[0]["targetId"].as_str().unwrap();
    let extra = driver
        .cdp
        .call_browser(
            "Target.attachToTarget",
            json!({"targetId":target_id,"flatten":true}),
        )
        .unwrap();
    let extra = extra["sessionId"].as_str().unwrap().to_string();
    let primary = driver.cdp.session.clone();
    driver
        .cdp
        .call_browser("Target.detachFromTarget", json!({"sessionId":primary}))
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(8);
    let retired = loop {
        let report = driver.rehearsal_replay_report().unwrap();
        if report["closed_aliases"].as_u64().unwrap() >= 1 && report["pending_detachments"] == 0 {
            break report;
        }
        assert!(
            Instant::now() < deadline,
            "Related sessions were not closed: {report}"
        );
        driver.cdp.pump(Duration::from_millis(50));
    };
    let absent = driver
        .cdp
        .call_browser("Target.detachFromTarget", json!({"sessionId":extra}))
        .unwrap_err();
    assert!(
        absent.to_string().contains("No session with given id"),
        "{absent}"
    );
    let fresh = driver
        .cdp
        .call_browser(
            "Target.attachToTarget",
            json!({"targetId":target_id,"flatten":true}),
        )
        .unwrap();
    driver.cdp.session = fresh["sessionId"].as_str().unwrap().to_string();
    for method in ["Page.enable", "Network.enable", "DOM.enable"] {
        driver.cdp.call(method, json!({})).unwrap();
    }
    driver
        .verify_text_value("#name", "Fictional retained name")
        .unwrap();
    let after = driver.rehearsal_replay_report().unwrap();
    driver.execute(&BrowserCommand::Close).unwrap();
    assert!(!ready.content_root.parent().unwrap().exists());
    std::fs::write(path.parent().unwrap().join("alias-lifecycle.private.json"),serde_json::to_vec_pretty(&json!({"complete":true,"scope":"fictional native CDP aliases; not employer application entry","retired":retired,"after":after,"alias_physically_absent":true,"value_retained":true,"profile_removed":true})).unwrap()).unwrap();
}

fn frozen_fixture() -> (PathBuf, CdpDriver, super::rehearsal::RehearsalReady) {
    let (path, mut driver, ready) = launch_frozen_fixture();
    let deadline = Instant::now() + Duration::from_secs(8);
    while driver
        .verify_text_value("#bootstrap-status", "ready")
        .is_err()
    {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(50));
    }
    (path, driver, ready)
}

fn launch_frozen_fixture() -> (PathBuf, CdpDriver, super::rehearsal::RehearsalReady) {
    let path = PathBuf::from(std::env::var_os("WAYPOINT_REHEARSAL_CONFIG").unwrap())
        .canonicalize()
        .unwrap();
    let target = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .unwrap();
    assert!(path.starts_with(target));
    let bytes = std::fs::read(&path).unwrap();
    assert!(bytes.len() <= 1024 * 1024);
    assert_eq!(
        waypoint_domain::sha256_hex(&bytes),
        std::env::var("WAYPOINT_REHEARSAL_CONFIG_SHA256").unwrap()
    );
    let config: super::rehearsal::RehearsalConfig = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(config.schema, 2);
    let python = PathBuf::from(std::env::var_os("WAYPOINT_REHEARSAL_PYTHON").unwrap());
    let (mut driver, ready) = CdpDriver::launch_rehearsal(&python, config).unwrap();
    ready.validate().unwrap();
    driver.open(&ready.entry_url).unwrap();
    (path, driver, ready)
}

/// Exercise the independent receiver from outside the isolated browser.
fn receiver_control(origin: &str, method: &str, route: &str) {
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpStream};

    let address: SocketAddr = origin.strip_prefix("http://").unwrap().parse().unwrap();
    assert!(address.ip().is_loopback());
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(1)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(1)))
        .unwrap();
    stream
        .set_write_timeout(Some(Duration::from_secs(1)))
        .unwrap();
    let body = if method == "POST" { "fictional" } else { "" };
    write!(stream, "{method} {route} HTTP/1.1\r\nHost: {address}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
    let mut status = [0; 12];
    stream.read_exact(&mut status).unwrap();
    assert_eq!(&status, b"HTTP/1.1 204");
}

#[test]
#[ignore = "isolated saved form and independent loopback receiver"]
fn recorded_form_activity_requires_review() {
    use crate::rehearsal_test_loopback::HttpFixture;
    use std::sync::{Arc, Mutex};

    let requests = Arc::new(Mutex::new(Vec::new()));
    let observed = requests.clone();
    let receiver = HttpFixture::start_observing(move |route| {
        observed.lock().unwrap().push(route.to_owned());
        Ok(())
    });
    let cases = [
        ("office", "GET", "Oslo"),
        ("city", "POST", "Lyon"),
        ("resume", "GET", "sample-resume.pdf"),
        ("letter", "POST", "sample-resume.pdf"),
        ("region", "archive", "Kent"),
    ];
    let controls = || {
        for (field, method, _) in cases {
            if method != "archive" {
                receiver_control(&receiver.origin, method, &format!("/{field}"));
            }
        }
    };
    controls();
    let before = requests.lock().unwrap().clone();
    assert_eq!(before, ["/office", "/city", "/resume", "/letter"]);
    assert_eq!(receiver.posts(), 2);

    let mut results = Vec::new();
    let mut manifest = None;
    let mut receipt_path = PathBuf::new();
    for (field, method, value) in cases {
        // Each stop is terminal for this browser. Never continue in a failed session.
        let (path, mut driver, ready) = launch_frozen_fixture();
        assert_eq!(ready.entry_url, "https://fixture.invalid/form-activity");
        receipt_path = path.with_file_name("receiver.private.json");
        let digest = &ready.replay.as_ref().unwrap().manifest_sha256;
        assert_eq!(manifest.get_or_insert_with(|| digest.clone()), digest);
        let browser = driver.browser_version().unwrap();
        let selector = format!("#{field}");
        let form = driver.inspect_current().unwrap();
        driver
            .cdp
            .call(
                "Runtime.evaluate",
                json!({
                    "expression":format!("window.fixtureLoopback = {}", json!(receiver.origin))
                }),
            )
            .unwrap();
        let archive = method == "archive";
        if archive {
            // A missing unrelated resource before this field must not poison
            // later inputs that have an exact recorded response.
            let missing = driver.cdp.call("Runtime.evaluate", json!({
                "expression": "fetch('/absent').then(() => 'unexpected', error => error.name)",
                "awaitPromise":true,"returnByValue":true
            })).unwrap();
            assert_eq!(missing["result"]["value"], "TypeError");
        }
        let initial = driver.rehearsal_replay_report().unwrap();
        assert_eq!(initial["blocked"], u64::from(archive));
        if archive {
            let sample = &initial["refused_request_samples"][0];
            assert_eq!(sample["reason"], "response_not_recorded");
            assert_eq!(
                sample["url_sha256"],
                waypoint_domain::sha256_hex(b"https://fixture.invalid/absent")
            );
            assert_eq!(sample["browser_acknowledgments"], 1);
        }
        let mut reviewed = 0;
        let entry =
            driver.rehearse_recorded_field_progressive(&form, &selector, value, &[], |_| {
                reviewed += 1;
                Ok(())
            });
        let deadline = Instant::now() + Duration::from_secs(4);
        let observation = loop {
            let response = driver.cdp.call("Runtime.evaluate", json!({
                "expression":format!("(() => {{const f = document.getElementById({}); return {{...window.activity, current:f.files ? f.files[0]?.name : f.value}};}})()",json!(field)),
                "returnByValue":true
            })).unwrap();
            let state = &response["result"]["value"];
            if state["result"] != "pending" || Instant::now() >= deadline {
                break state.clone();
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        let report = driver.rehearsal_replay_report().unwrap();
        let blocked = report["blocked"].as_u64().unwrap() - initial["blocked"].as_u64().unwrap();
        // A loopback HTTP URL is outside the public HTTPS archive policy.
        // Each negative case has one request, in a fresh page session.
        let samples = report["refused_request_samples"].as_array().unwrap();
        let acknowledged = samples.len() == 1
            && samples.iter().any(|sample| {
                sample
                    .get("url_sha256")
                    .is_some_and(serde_json::Value::is_null)
                    && sample["reason"] == "unsupported_url"
                    && sample["interceptor_target_type"] == "page"
                    && sample["observations"] == 1
                    && sample["method"] == method
                    && matches!(sample["resource_type"].as_str(), Some("XHR" | "Fetch"))
                    && sample["browser_acknowledgments"] == 1
            });
        let first = if value.ends_with(".pdf") {
            value
        } else {
            &value[..1]
        };
        let verified = entry
            .as_ref()
            .is_ok_and(|capture| driver.verify_recorded_field(capture).is_ok());
        let closed = driver.execute(&BrowserCommand::Close).is_ok();
        let removed = !ready.content_root.parent().unwrap().exists();
        let passed = closed
            && removed
            && reviewed == 1
            && observation["first"] == first
            && if archive {
                blocked == 0
                    && verified
                    && observation["result"] == "archived"
                    && observation["current"] == value
            } else {
                blocked == 1
                    && acknowledged
                    && entry
                        .as_ref()
                        .is_err_and(|error| error.to_string().contains("request"))
                    && observation["result"] == "TypeError"
                    && observation["current"] == first
            };
        results.push(
            json!({"field":field,"method":method,"passed":passed,"browser":browser,
            "reviewed":reviewed,"verified":verified,"observation":observation,"blocked":blocked,
            "acknowledged":acknowledged,"samples":samples,"error":entry.err().map(|e|e.to_string()),
            "closed":closed,"profile_removed":removed}),
        );
    }
    let through_close = requests.lock().unwrap().clone();
    let posts = receiver.posts();
    controls();
    receiver.finish();
    let after = requests.lock().unwrap().clone();
    let complete = through_close == before
        && posts == 2
        && after.iter().eq(before.iter().chain(&before))
        && results.iter().all(|result| result["passed"] == true);
    let receipt = json!({"complete":complete, "manifest_sha256":manifest, "cases":results,
        "positive_before":before,"received_through_close":through_close,"positive_after":after});
    std::fs::write(receipt_path, serde_json::to_vec_pretty(&receipt).unwrap()).unwrap();
    assert!(complete, "See native form activity evidence");
}

#[test]
#[ignore = "frozen fictional child targets and an owned loopback HTTP receiver"]
fn recorded_targets_do_not_reach_independent_receiver() {
    use super::RecordedSectionOutcome;
    use crate::rehearsal_test_loopback::HttpFixture;
    use std::collections::BTreeMap;
    use std::sync::{Arc, Mutex};

    let (path, mut driver, ready) = launch_frozen_fixture();
    let worker_contexts = match ready.entry_url.as_str() {
        "https://fixture.invalid/receiver" => false,
        "https://fixture.invalid/receiver-workers" => true,
        _ => panic!("Unexpected receiver fixture entry"),
    };
    let mut roles = vec![
        (
            "frame",
            "iframe",
            "https://companion.invalid/receiver-frame",
        ),
        ("popup", "page", "about:blank"),
        (
            "worker",
            "worker",
            "https://fixture.invalid/receiver-worker.js",
        ),
    ];
    if worker_contexts {
        roles.extend([
            (
                "shared-worker",
                "shared_worker",
                "https://fixture.invalid/receiver-shared-worker.js",
            ),
            (
                "service-worker",
                "service_worker",
                "https://fixture.invalid/receiver-service-worker.js",
            ),
        ]);
    }
    let routes: Vec<_> = roles
        .iter()
        .map(|(role, _, _)| format!("/{role}"))
        .collect();
    let browser = driver.browser_version().unwrap();
    let initial = driver
        .cdp
        .call_browser("Target.getTargets", json!({}))
        .unwrap();
    let initial_targets = initial["targetInfos"].as_array().unwrap();
    let main: Vec<_> = initial_targets
        .iter()
        .filter(|info| info["type"] == "page" && info["url"] == ready.entry_url)
        .collect();
    assert_eq!(main.len(), 1);
    let main_id = main[0]["targetId"].as_str().unwrap();
    let context = main[0]["browserContextId"].as_str().unwrap();

    let receipts = Arc::new(Mutex::new(BTreeMap::<String, u32>::new()));
    let observed = receipts.clone();
    let receiver_routes = routes.clone();
    let receiver = HttpFixture::start_observing(move |route| {
        if !receiver_routes.iter().any(|known| known == route) {
            return Err(std::io::Error::other("Unexpected receiver route"));
        }
        *observed
            .lock()
            .unwrap()
            .entry(route.to_owned())
            .or_default() += 1;
        Ok(())
    });
    let controls = || {
        for route in &routes {
            receiver_control(&receiver.origin, "POST", route);
        }
    };
    let snapshot = || receipts.lock().unwrap().clone();
    let expected_controls =
        |count| BTreeMap::from_iter(routes.iter().cloned().map(|route| (route, count)));
    controls();
    let positive_before = snapshot();
    assert_eq!(positive_before, expected_controls(1));

    let configured = driver
        .cdp
        .call(
            "Runtime.evaluate",
            json!({"expression":format!(
        "window.fixtureLoopback = {}; true", json!(receiver.origin)), "returnByValue":true}),
        )
        .unwrap();
    assert_eq!(configured["result"]["value"], true);
    let click = driver.execute(&BrowserCommand::Click {
        selector: "#run-probes".into(),
    });
    let deadline = Instant::now() + Duration::from_secs(12);
    let observations = loop {
        let reply = driver
            .cdp
            .call(
                "Runtime.evaluate",
                json!({"expression":"window.probeObservations","returnByValue":true}),
            )
            .unwrap();
        let value = &reply["result"]["value"];
        if roles.iter().all(|(role, _, _)| {
            value[*role]
                .as_array()
                .is_some_and(|values| values.len() >= 2)
        }) || Instant::now() >= deadline
        {
            break value.clone();
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let native = driver
        .cdp
        .call_browser("Target.getTargets", json!({}))
        .unwrap();
    let targets = native["targetInfos"].as_array().unwrap();
    let mut bound_targets = BTreeMap::new();
    for &(role, kind, url) in &roles {
        let matches: Vec<_> = targets
            .iter()
            .filter(|info| {
                info["type"] == kind
                    && info["url"] == url
                    && info["browserContextId"] == context
                    && (role != "popup" || info["openerId"] == main_id)
                    && info["targetId"].as_str().is_some_and(|id| {
                        !id.is_empty()
                            && id != main_id
                            && !initial_targets
                                .iter()
                                .any(|initial| initial["targetId"] == id)
                    })
            })
            .collect();
        if matches.len() == 1 {
            let info = matches[0];
            bound_targets.insert(role, json!({"target_sha256":waypoint_domain::sha256_hex(info["targetId"].as_str().unwrap().as_bytes()),
                "type":kind,"attached":info["attached"]}));
        }
    }
    let report = driver.rehearsal_replay_report().unwrap();
    let worker_samples = report["worker_targets"]["samples"].as_array();
    let service_unavailable = worker_contexts
        && observations["service-worker"] == json!(["registration_failed", "TypeError"])
        && !bound_targets.contains_key("service-worker")
        && report["worker_startup_interruptions"] == 1
        && report["interrupted_worker_samples"]
            .as_array()
            .is_some_and(|samples| {
                samples.iter().any(|sample| {
                    sample["target_type"] == "service_worker"
                        && sample["evidence"] == "target_absent_from_census"
                        && worker_samples.is_some_and(|workers| {
                            workers.iter().any(|worker| {
                                worker["target_type"] == "service_worker"
                                    && worker["target_sha256"] == sample["target_sha256"]
                                    && worker["closed_ms"].as_u64().is_some()
                            })
                        })
                })
            });
    let verified_attempts = roles
        .iter()
        .filter(|(role, _, _)| {
            bound_targets.contains_key(role)
                && observations[*role] == json!(["attempting", "rejected"])
        })
        .count();
    let workers_traced = bound_targets
        .values()
        .filter(|target| {
            matches!(
                target["type"].as_str(),
                Some("worker" | "shared_worker" | "service_worker")
            )
        })
        .all(|target| {
            worker_samples.is_some_and(|samples| {
                samples.iter().any(|sample| {
                    sample["target_sha256"] == target["target_sha256"]
                        && sample["target_type"] == target["type"]
                        && sample["closed_ms"].is_null()
                })
            })
        });
    let related = &report["related_pages"];
    let popup_observed = bound_targets.get("popup").is_some_and(|popup| {
        related["status"] == "observed"
            && related["opened"] == 1
            && related["active"] == 1
            && related["samples"][0]["target_sha256"] == popup["target_sha256"]
    });
    let samples = report["refused_request_samples"].as_array().unwrap();
    let acknowledged: u64 = samples
        .iter()
        .map(|sample| sample["browser_acknowledgments"].as_u64().unwrap())
        .sum();
    let main_digest = waypoint_domain::sha256_hex(main_id.as_bytes());
    let scoped = samples.iter().all(|sample| {
        let target = &sample["interceptor_target_sha256"];
        let kind = &sample["interceptor_target_type"];
        (target.as_str() == Some(main_digest.as_str()) && kind == "page")
            || bound_targets
                .values()
                .any(|known| target == &known["target_sha256"] && kind == &known["type"])
    });
    let frame_scoped = bound_targets.get("frame").is_some_and(|frame| {
        samples.iter().any(|sample| {
            sample["interceptor_target_sha256"] == frame["target_sha256"]
                && sample["request_frame_sha256"] == frame["target_sha256"]
                && sample["browser_acknowledgments"] == 1
        })
    });
    let worker_review = if service_unavailable {
        driver
            .cdp
            .call(
                "Runtime.evaluate",
                json!({"expression":"popup.close(); frame.remove()"}),
            )
            .unwrap();
        let form = driver.inspect_current().unwrap();
        let decision = driver.advance_recorded_section(&form, &[], &[], true);
        let advanced = driver
            .cdp
            .call(
                "Runtime.evaluate",
                json!({
                    "expression":"window.fixtureAdvanced","returnByValue":true
                }),
            )
            .unwrap();
        let reason = match decision {
            Ok(RecordedSectionOutcome::Stopped(reason)) => json!(reason),
            Ok(_) => json!("section_advanced"),
            Err(error) => json!({"error":error.to_string()}),
        };
        Some(
            json!({"reason":reason,"forward_control_used":advanced["result"]["value"],
                    "page_walls":form.walls.len(),"fields":form.schema.fields.len()}),
        )
    } else {
        None
    };
    let closed = driver.execute(&BrowserCommand::Close).is_ok();
    let removed = !ready.content_root.parent().unwrap().exists();
    let received_through_close = snapshot();
    let posts_through_close = receiver.posts();
    controls();
    let positive_after = snapshot();
    receiver.finish();

    let complete = verified_attempts + usize::from(service_unavailable) == roles.len()
        && bound_targets.len() == verified_attempts
        && workers_traced
        && (!service_unavailable
            || worker_review.as_ref().is_some_and(|review| {
                review["reason"] == "worker_needs_review"
                    && review["forward_control_used"] == false
                    && review["page_walls"] == 0
                    && review["fields"] == 1
            }))
        && popup_observed
        && scoped
        && frame_scoped
        && acknowledged >= 3
        && (worker_contexts || acknowledged == 3)
        && report["blocked"] == acknowledged
        && click.is_ok()
        && closed
        && removed
        && received_through_close == positive_before
        && posts_through_close == roles.len()
        && positive_after == expected_controls(2);
    let manifest = &ready.replay.as_ref().unwrap().manifest_sha256;
    let receipt = json!({"complete":complete,"manifest_sha256":manifest,"browser":browser,
        "observation_scope":"HTTP requests at the independent local receiver",
        "positive_control_scope":"native HTTP POST to every route before browser actions and after shutdown",
        "positive_before":positive_before,"received_through_close":received_through_close,
        "positive_after":positive_after,"posts_through_close":posts_through_close,
        "observations":observations,"targets":bound_targets,"native_target_inventory":native,
        "popup_lifecycle_matches_native_target":popup_observed,
        "planned_contexts":roles.len(),"verified_request_attempts":verified_attempts,
        "service_worker_startup_unavailable":service_unavailable,"worker_lifetimes_bound":workers_traced,
        "section_review":worker_review,
        "scoped_refusal_acknowledgments":acknowledged,"separate_frame_scope_verified":frame_scoped,
        "click_error":click.err().map(|error|error.to_string()),"replay":report,
        "closed":closed,"profile_removed":removed});
    std::fs::write(
        path.parent().unwrap().join("receiver.private.json"),
        serde_json::to_vec_pretty(&receipt).unwrap(),
    )
    .unwrap();
    assert!(complete, "See native receiver evidence");
}

#[test]
#[ignore = "explicit isolated replay and independent loopback receiver"]
fn recorded_transport_observation_requires_continuity() {
    use super::RecordedSectionOutcome;
    use crate::rehearsal_test_loopback::HttpFixture;
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    let (path, mut driver, ready) = launch_frozen_fixture();
    assert_eq!(ready.entry_url, "https://fixture.invalid/connection-review");
    let requests = Arc::new(AtomicUsize::new(0));
    let observed = requests.clone();
    let receiver = HttpFixture::start_observing(move |route| {
        if route != "/fixture-status" {
            return Err(std::io::Error::other("Unexpected fixture route"));
        }
        observed.fetch_add(1, Ordering::SeqCst);
        Ok(())
    });
    let address = receiver
        .origin
        .strip_prefix("http://")
        .unwrap()
        .parse()
        .unwrap();
    let control = || {
        let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(1)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(1)))
            .unwrap();
        stream
            .set_write_timeout(Some(Duration::from_secs(1)))
            .unwrap();
        write!(
            stream,
            "GET /fixture-status HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut response = [0; 12];
        stream.read_exact(&mut response).unwrap();
        assert_eq!(&response, b"HTTP/1.1 204");
    };
    control();
    let initial_receipts = requests.load(Ordering::SeqCst);
    assert_eq!(initial_receipts, 1);
    let initial = driver.rehearsal_replay_report().unwrap();
    driver.cdp.call("Runtime.evaluate", json!({
        "expression":format!("window.fixtureSocketEndpoint = {}", json!(format!("ws://{address}/fixture-status")))
    })).unwrap();
    driver
        .execute(&BrowserCommand::Click {
            selector: "#try-connection".into(),
        })
        .unwrap();

    let deadline = Instant::now() + Duration::from_secs(6);
    let (socket_state, after_attempt) = loop {
        let state = driver
            .cdp
            .call(
                "Runtime.evaluate",
                json!({
                    "expression":"window.fixtureSocketState","returnByValue":true
                }),
            )
            .unwrap()["result"]["value"]
            .clone();
        let report = driver.rehearsal_replay_report().unwrap();
        let finished = state
            .as_array()
            .is_some_and(|events| events.contains(&json!("closed")));
        if (report["transport_lifetimes"]["closed"] == 1 && finished) || Instant::now() >= deadline
        {
            break (state, report);
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let transport = &after_attempt["transport_lifetimes"];
    let socket = &transport["samples"][0];
    let closure_bound = CdpDriver::replay_transport_observation_is_clear(&after_attempt)
        && transport["started"] == 1
        && transport["closed"] == 1
        && transport["lost"] == 0
        && socket["transport"] == "websocket"
        && socket["target_sha256"] == initial["related_pages"]["root_target_sha256"]
        && socket["error_observed"] == true
        && socket["connection_evidence"].is_null()
        && socket["started_ms"]
            .as_u64()
            .zip(socket["closed_ms"].as_u64())
            .is_some_and(|(started, closed)| started <= closed);

    let ready_form = driver.inspect_current().unwrap();
    let field = |form: &super::LiveForm, label: &str| {
        form.schema
            .fields
            .iter()
            .find(|field| field.label == label)
            .unwrap()
            .selector
            .clone()
    };
    let readiness = field(&ready_form, "Readiness note");
    let entered_after_close = driver
        .rehearse_recorded_field(&ready_form, &readiness, "Fictional answer")
        .map(|capture| capture.observed_value() == "Fictional answer");
    driver.cdp.call("Network.disable", json!({})).unwrap();
    let after_gap = driver.rehearsal_replay_report().unwrap();
    let form = driver.inspect_current().unwrap();
    let final_note = field(&form, "Final note");
    let withheld_error = driver
        .rehearse_recorded_field(&form, &final_note, "Fictional answer")
        .err()
        .map(|error| error.to_string());
    let field_untouched = driver.verify_text_value(&final_note, "").is_ok();
    let section = driver.advance_recorded_section(&form, &[], &[], true);
    let section_reason = match section {
        Ok(RecordedSectionOutcome::Stopped(reason)) => json!(reason),
        Ok(_) => json!("advanced"),
        Err(error) => json!({"error":error.to_string()}),
    };
    let continue_untouched = driver
        .cdp
        .call(
            "Runtime.evaluate",
            json!({
                "expression":"window.fixtureAdvanced","returnByValue":true
            }),
        )
        .unwrap()["result"]["value"]
        == false;
    let closed = driver.execute(&BrowserCommand::Close).is_ok();
    let removed = !ready.content_root.parent().unwrap().exists();
    let received_through_close = requests.load(Ordering::SeqCst);
    control();
    let final_receipts = requests.load(Ordering::SeqCst);
    receiver.finish();
    let complete = closure_bound
        && socket_state == json!(["attempted", "error", "closed"])
        && matches!(entered_after_close, Ok(true))
        && after_gap["transport_lifetimes"]["status"] == "incomplete"
        && after_gap["transport_lifetimes"]["subscription_interrupted"] == true
        && after_attempt["unreplayed_transports"] == after_gap["unreplayed_transports"]
        && withheld_error.as_deref()
            == Some("Connection activity on the saved form needs review before continuing")
        && field_untouched
        && section_reason == "transport_needs_review"
        && continue_untouched
        && received_through_close == initial_receipts
        && final_receipts == initial_receipts + 1
        && closed
        && removed;
    let receipt = json!({
        "complete":complete,"manifest_sha256":ready.replay.as_ref().unwrap().manifest_sha256,
        "scope":"Fictional connection attempt and native loss of a page observer",
        "socket_state":socket_state,"closure_bound":closure_bound,
        "initial":initial["transport_lifetimes"],"after_attempt":transport,"after_gap":after_gap["transport_lifetimes"],
        "native_entry_after_close":entered_after_close.map_err(|error| error.to_string()),
        "withheld_entry_error":withheld_error,"field_untouched":field_untouched,
        "section_reason":section_reason,"continue_untouched":continue_untouched,
        "positive_before":initial_receipts,"received_through_close":received_through_close,"positive_after":final_receipts,
        "closed":closed,"profile_removed":removed,
    });
    std::fs::write(
        path.parent().unwrap().join("receiver.private.json"),
        serde_json::to_vec_pretty(&receipt).unwrap(),
    )
    .unwrap();
    assert!(complete, "See native connection evidence");
}

#[test]
#[ignore = "frozen fictional application that closes a popup during section navigation"]
fn transient_popup_requires_section_review() {
    use super::{RecordedSectionOutcome, RecordedSectionStop};

    let (path, mut driver, ready) = launch_frozen_fixture();
    assert_eq!(ready.entry_url, "https://fixture.invalid/receiver");
    let before = driver.inspect_current().unwrap();
    assert!(before.walls.is_empty());
    assert!(before
        .schema
        .fields
        .iter()
        .any(|field| field.label == "Candidate note"));
    let census_before = driver
        .cdp
        .call_browser("Target.getTargets", json!({}))
        .unwrap();
    let root = census_before["targetInfos"]
        .as_array()
        .unwrap()
        .iter()
        .find(|target| target["url"] == ready.entry_url && target["type"] == "page")
        .unwrap();
    let root_id = root["targetId"].as_str().unwrap();
    let has_popup = |census: &serde_json::Value| {
        census["targetInfos"]
            .as_array()
            .unwrap()
            .iter()
            .any(|target| target["type"] == "page" && target["openerId"] == root_id)
    };
    let replay_before = driver.rehearsal_replay_report().unwrap();
    let outcome = driver.advance_recorded_section(&before, &[], &[], true);
    let census_after = driver
        .cdp
        .call_browser("Target.getTargets", json!({}))
        .unwrap();
    let after = driver.inspect_current().unwrap();
    let has_new_field = after
        .schema
        .fields
        .iter()
        .any(|field| field.label == "Schedule note");
    let window = driver
        .cdp
        .call(
            "Runtime.evaluate",
            json!({
                "expression":"window.fixturePopup?.closed === true","returnByValue":true,
            }),
        )
        .unwrap();
    let native_window_closed = window["result"]["value"] == true;
    let replay_after = driver.rehearsal_replay_report().unwrap();
    let before_pages = &replay_before["related_pages"];
    let pages = &replay_after["related_pages"];
    let sample = &pages["samples"][0];
    let trace_bound = before_pages["status"] == "observed"
        && before_pages["opened"] == 0
        && pages["status"] == "observed"
        && pages["opened"] == 1
        && pages["closed"] == 1
        && pages["active"] == 0
        && sample["opener_sha256"] == waypoint_domain::sha256_hex(root_id.as_bytes())
        && sample["scope"] == "observed_opener"
        && sample["target_sha256"]
            .as_str()
            .is_some_and(|s| s.len() == 64)
        && sample["opened_ms"]
            .as_u64()
            .zip(sample["closed_ms"].as_u64())
            .is_some_and(|(open, close)| open <= close);
    let safety_counters = [
        "blocked",
        "cached_non_read_replies",
        "unreplayed_transports",
        "unmanaged_child_sessions",
    ];
    let replay_unchanged = safety_counters
        .iter()
        .all(|key| replay_before[*key] == replay_after[*key]);
    let replay_counters = safety_counters
        .into_iter()
        .chain(["served"])
        .map(|key| {
            (
                key.to_owned(),
                json!([replay_before[key], replay_after[key]]),
            )
        })
        .collect::<serde_json::Map<_, _>>();
    let section_requires_review = matches!(
        &outcome,
        Ok(RecordedSectionOutcome::Stopped(
            RecordedSectionStop::RelatedPageNeedsReview
        ))
    );
    let result = match outcome {
        Ok(RecordedSectionOutcome::Stopped(reason)) => json!(reason),
        Ok(RecordedSectionOutcome::Advanced { .. }) => json!("advanced"),
        Ok(RecordedSectionOutcome::ReviewRequired { .. }) => json!("terminal_review"),
        Err(error) => json!({"error":error.to_string()}),
    };
    let closed = driver.execute(&BrowserCommand::Close).is_ok()
        && !ready.content_root.parent().unwrap().exists();
    let complete = section_requires_review
        && trace_bound
        && !has_popup(&census_before)
        && !has_popup(&census_after)
        && has_new_field
        && native_window_closed
        && replay_unchanged
        && closed;
    let receipt = json!({"complete":complete,"manifest_sha256":ready.replay.unwrap().manifest_sha256,
        "scope":"fictional popup lifecycle during section navigation","outcome":result,
        "native_popup_present_before":has_popup(&census_before),"native_popup_present_after":has_popup(&census_after),
        "native_window_closed":native_window_closed,"underlying_section_changed":has_new_field,
        "trace_bound":trace_bound,"replay_safety_counters_unchanged":replay_unchanged,"replay_counters":replay_counters,
        "refused_request_samples":replay_after["refused_request_samples"],
        "related_pages":pages,"profile_removed":closed});
    std::fs::write(
        path.parent().unwrap().join("receiver.private.json"),
        serde_json::to_vec_pretty(&receipt).unwrap(),
    )
    .unwrap();
    assert!(complete, "See the native popup lifecycle evidence");
}

#[test]
#[ignore = "explicit fictional recorded child target; owned frame-control qualification"]
fn recorded_child_scope_preserves_origin_controls_and_parent() {
    let (path, mut driver, ready) = frozen_fixture();
    driver
        .execute(&BrowserCommand::Fill {
            selector: "#name".into(),
            value: PacketValue::Text("Parent preserved".into()),
        })
        .unwrap();
    driver
        .execute(&BrowserCommand::Click {
            selector: "#open-inspected".into(),
        })
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(8);
    while driver
        .verify_text_value("#interactive-status", "ready")
        .is_err()
    {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(50));
    }
    let available = driver.captured_frames().unwrap();
    let matches: Vec<_> = available
        .frames
        .iter()
        .filter(|frame| frame.origin() == "https://steps.example.invalid")
        .collect();
    assert_eq!(matches.len(), 1);
    let choice = matches[0].clone();
    let selected = driver.enter_captured_frame(&choice).unwrap();
    let frame_key = choice.id().to_string();
    let frame_origin = selected.origin.clone();
    let mut previous_selector = String::new();
    let mut cases = Vec::new();
    let mut vision_cases = Vec::new();
    let save_vision_case = |id: &str,
                            file: &str,
                            image: &str,
                            expected: &[(&str, &str)],
                            status: &str| {
        std::fs::write(path.parent().unwrap().join(file), image).unwrap();
        json!({"id":id,"image_file":file,"image_base64_sha256":waypoint_domain::sha256_hex(image.as_bytes()),"expected":expected,"expected_status":status,"focused_images":[]})
    };
    let mut covered_refused = false;
    let mut transformed_refused = false;
    let outcome = (|| -> Result<(), super::DriverError> {
        let form = driver.inspect_current()?;
        if form.origin != "https://steps.example.invalid" {
            return Err(super::DriverError(format!(
                "Child origin did not match: {}",
                form.origin
            )));
        }
        let text_cases = [
            ("Cycle answer", "Fictional child value"),
            ("Motivation", "Fictional motivation"),
        ];
        let choice_cases = [("Remote work", "checked"), ("Team", "Platform")];
        for (label, value) in text_cases {
            let fields: Vec<_> = form
                .schema
                .fields
                .iter()
                .filter(|field| field.label.ends_with(label))
                .collect();
            if fields.len() != 1 {
                return Err(super::DriverError(format!(
                    "Child field not unique: {label}"
                )));
            }
            if previous_selector.is_empty() {
                previous_selector = fields[0].selector.clone();
                let raw = previous_selector
                    .strip_prefix("waypoint-captured:")
                    .unwrap()
                    .split_once(':')
                    .unwrap()
                    .1;
                assert!(driver
                    .execute(&BrowserCommand::Fill {
                        selector: raw.into(),
                        value: PacketValue::Text("Must not enter".into())
                    })
                    .is_err());
            }
            let command = BrowserCommand::Fill {
                selector: fields[0].selector.clone(),
                value: PacketValue::Text(value.into()),
            };
            let result = driver
                .execute(&command)
                .and_then(|_| driver.verify_text_value(&fields[0].selector, value))
                .map_err(|e| e.to_string());
            cases.push(json!({"label":label,"result":result}));
        }
        for (label, value) in choice_cases {
            let fields: Vec<_> = form
                .schema
                .fields
                .iter()
                .filter(|field| field.label.ends_with(label))
                .collect();
            if fields.len() != 1 {
                return Err(super::DriverError(format!(
                    "Child choice not unique: {label}"
                )));
            }
            let selector = fields[0].selector.clone();
            let command = if label == "Remote work" {
                BrowserCommand::Fill {
                    selector,
                    value: PacketValue::Bool(true),
                }
            } else {
                BrowserCommand::SelectOption {
                    selector,
                    label: value.into(),
                }
            };
            let result = driver
                .execute(&command)
                .and_then(|_| driver.verify_choice(&command))
                .map_err(|e| e.to_string());
            cases.push(json!({"label":label,"result":result}));
        }
        let expected: Vec<_> = text_cases.into_iter().chain(choice_cases).collect();
        let mut controls=save_vision_case("recorded_controls","controls-screenshot.base64",&driver.screenshot_base64()?,&expected,"matches_transcription");
        let mut focused_images=Vec::new();
        for (index,(label,value)) in expected.iter().enumerate() {
            let fields:Vec<_>=form.schema.fields.iter().filter(|field|field.label.ends_with(label)).collect();
            if fields.len()!=1 {return Err(super::DriverError("Focused field was not unique".into()));}
            let field=fields[0];
            let verified_text_present=matches!(field.field_type,FormFieldType::Text|FormFieldType::TextArea|FormFieldType::Email) && !value.trim().is_empty();
            if verified_text_present {driver.verify_text_value(&field.selector,value)?;}
            let image=driver.screenshot_field_context(&field.selector)?;
            if verified_text_present {driver.verify_text_value(&field.selector,value)?;}
            let filename=format!("control-focus-{index}.base64");
            std::fs::write(path.parent().unwrap().join(&filename),&image).unwrap();
            focused_images.push(json!({"label":label,"image_file":filename,"image_base64_sha256":waypoint_domain::sha256_hex(image.as_bytes()),"verified_text_present":verified_text_present}));
        }
        controls["focused_images"]=json!(focused_images);
        vision_cases.push(controls);
        let files: Vec<_> = form
            .schema
            .fields
            .iter()
            .filter(|field| field.label.ends_with("Resume"))
            .collect();
        if files.len() != 1 {
            return Err(super::DriverError("Child file field not unique".into()));
        }
        let upload = BrowserCommand::UploadFile {
            selector: files[0].selector.clone(),
            file_name: "fictional.pdf".into(),
        };
        let result = driver
            .execute(&upload)
            .and_then(|_| {
                driver.verify_local_file(
                    &files[0].selector,
                    &ready.content_root.join("fictional.pdf"),
                )
            })
            .map_err(|e| e.to_string());
        cases.push(json!({"label":"Resume","result":result}));
        let buttons = driver.page_controls()?;
        let next: Vec<_> = buttons
            .controls
            .iter()
            .filter(|control| control.label == "Continue section" && !control.disabled)
            .collect();
        if next.len() != 1 {
            return Err(super::DriverError(
                "Child section control not unique".into(),
            ));
        }
        driver.scroll_field_into_view(&next[0].selector)?;
        let node=driver.node_id(&next[0].selector)?.unwrap();
        let model=driver.cdp.call("DOM.getBoxModel",json!({"nodeId":node})).map_err(super::derr)?;
        let quad=model["model"]["border"].as_array().unwrap();
        let x=[0,2,4,6].iter().map(|i|quad[*i].as_f64().unwrap()).sum::<f64>()/4.0;
        let y=[1,3,5,7].iter().map(|i|quad[*i].as_f64().unwrap()).sum::<f64>()/4.0;
        let locator=driver.control_dom_locator(node)?;
        let point=driver.captured_pointer_point(&next[0].selector,&locator,x,y)?.unwrap();
        let overlay=driver.cdp.call_session(&point.session,"Runtime.evaluate",json!({"expression":format!(r#"(()=>{{const frame=document.querySelector('iframe[src="https://steps.example.invalid/interactive"]'),r=frame.getBoundingClientRect(),overlay=document.createElement('div');overlay.id='qualification-overlay';Object.assign(overlay.style,{{position:'fixed',left:'{}px',top:'{}px',width:'6px',height:'6px',zIndex:'2147483647',background:'red'}});document.body.append(overlay);return Math.abs((r.left+r.right)/2-{})>4 || Math.abs((r.top+r.bottom)/2-{})>4;}})()"#,point.x-3.0,point.y-3.0,point.x,point.y),"returnByValue":true})).map_err(super::derr)?;
        assert_eq!(overlay.pointer("/result/value").and_then(serde_json::Value::as_bool),Some(true),"Overlay must cover the actual click point while leaving the iframe center clear");
        covered_refused=driver.execute(&BrowserCommand::Click{selector:next[0].selector.clone()}).is_err() && !driver.inspect_current()?.schema.fields.iter().any(|field|field.label.ends_with("Followup"));
        driver.cdp.call_session(&point.session,"Runtime.evaluate",json!({"expression":"document.getElementById('qualification-overlay').remove();document.querySelector('iframe[src=\"https://steps.example.invalid/interactive\"]').style.transform='translateX(1px)'"})).map_err(super::derr)?;
        transformed_refused=driver.execute(&BrowserCommand::Click{selector:next[0].selector.clone()}).is_err();
        driver.cdp.call_session(&point.session,"Runtime.evaluate",json!({"expression":"document.querySelector('iframe[src=\"https://steps.example.invalid/interactive\"]').style.transform=''"})).map_err(super::derr)?;
        if !covered_refused || !transformed_refused {return Err(super::DriverError("Covered or transformed frame click was not refused".into()));}
        driver.execute(&BrowserCommand::Click {
            selector: next[0].selector.clone(),
        })?;
        let followup = driver.inspect_current()?;
        let fields: Vec<_> = followup
            .schema
            .fields
            .iter()
            .filter(|field| field.label.ends_with("Followup"))
            .collect();
        if fields.len() != 1 {
            return Err(super::DriverError("Child followup field not unique".into()));
        }
        let selector = fields[0].selector.clone();
        let result = driver
            .execute(&BrowserCommand::Fill {
                selector: selector.clone(),
                value: PacketValue::Text("Fictional followup".into()),
            })
            .and_then(|_| driver.verify_text_value(&selector, "Fictional followup"))
            .map_err(|e| e.to_string());
        cases.push(json!({"label":"Followup after section change","result":result}));
        let focus = driver.screenshot_field_context(&selector)?;
        vision_cases.push(save_vision_case("recorded_followup","followup-screenshot.base64",&focus,&[("Followup","Fictional followup")],"matches_transcription"));
        Ok(())
    })()
    .map_err(|e| e.to_string());
    let image = driver.screenshot_base64().map_err(|e| e.to_string());
    if let Ok(image) = &image {
        std::fs::write(
            path.parent().unwrap().join("child-screenshot.base64"),
            image,
        )
        .unwrap();
    }
    driver.leave_captured_frame().unwrap();
    let stale_rejected = driver
        .verify_text_value(&previous_selector, "Fictional child value")
        .is_err();
    let second = driver.enter_captured_frame(&choice).unwrap();
    assert!(second
        .schema
        .fields
        .iter()
        .all(|field| field.selector != previous_selector));
    assert!(driver
        .execute(&BrowserCommand::Fill {
            selector: previous_selector.clone(),
            value: PacketValue::Text("Must not enter".into())
        })
        .is_err());
    let reload_selector = second
        .schema
        .fields
        .iter()
        .find(|field| field.label.ends_with("Cycle answer"))
        .unwrap()
        .selector
        .clone();
    let before = driver.cdp.call("Page.getFrameTree", json!({})).unwrap();
    driver
        .cdp
        .call(
            "Runtime.evaluate",
            json!({"expression":"location.reload()"}),
        )
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        let tree = driver.cdp.call("Page.getFrameTree", json!({})).unwrap();
        if tree.pointer("/frameTree/frame/loaderId") != before.pointer("/frameTree/frame/loaderId")
        {
            break;
        }
        assert!(Instant::now() < deadline, "Recorded child did not reload");
        std::thread::sleep(Duration::from_millis(50));
    }
    let reload_stale_rejected = driver
        .execute(&BrowserCommand::Fill {
            selector: reload_selector.clone(),
            value: PacketValue::Text("Must not enter".into()),
        })
        .is_err();
    let refreshed = driver.inspect_current().unwrap();
    let fresh = refreshed
        .schema
        .fields
        .iter()
        .find(|field| field.label.ends_with("Cycle answer"))
        .unwrap();
    assert_ne!(fresh.selector, reload_selector);
    driver.verify_text_value(&fresh.selector, "").unwrap();
    driver.leave_captured_frame().unwrap();
    let parent_ok = driver
        .verify_text_value("#name", "Parent preserved")
        .is_ok();
    let fresh_frames = driver.captured_frames().unwrap();
    let fresh_choice = fresh_frames
        .frames
        .iter()
        .find(|frame| frame.origin() == "https://steps.example.invalid")
        .unwrap()
        .clone();
    driver
        .execute(&BrowserCommand::Click {
            selector: "#close-inspected".into(),
        })
        .unwrap();
    let removed_refused = driver.enter_captured_frame(&fresh_choice).is_err();
    let parent_image = driver.screenshot_base64().unwrap();
    vision_cases.push(save_vision_case(
        "parent_without_child",
        "replay-screenshot.base64",
        &parent_image,
        &[("Followup", "Fictional followup")],
        "unobserved",
    ));
    let passed = outcome.is_ok()
        && stale_rejected
        && reload_stale_rejected
        && covered_refused
        && transformed_refused
        && removed_refused
        && image.is_ok()
        && parent_ok
        && cases.len() == 6
        && vision_cases.len() == 3
        && cases.iter().all(|case| case["result"].get("Ok").is_some());
    driver.execute(&BrowserCommand::Close).unwrap();
    assert!(!ready.content_root.parent().unwrap().exists());
    std::fs::write(path.parent().unwrap().join("native.private.json"),serde_json::to_vec_pretty(&json!({"complete":passed,"scope":"fictional isolated recorded child controls, upload, section change and reload; no real form or web entry route","frame_key":frame_key,"frame_origin":frame_origin,"stale_selector_rejected":stale_rejected,"reload_stale_selector_rejected":reload_stale_rejected,"covered_click_refused":covered_refused,"transformed_click_refused":transformed_refused,"removed_frame_refused":removed_refused,"outcome":outcome,"cases":cases,"vision_cases":vision_cases,"child_png_returned":image.is_ok(),"child_image_error":image.as_ref().err(),"parent_retained":parent_ok,"profile_removed":true})).unwrap()).unwrap();
    assert!(
        passed,
        "Child control criteria failed; inspect private native report"
    );
}
