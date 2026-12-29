//! Explicitly isolated owner-loop qualification; fictional runtime, no model.
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use waypoint_inference::llama_cpp::{CompletionLimits, LlamaCppInference};

/// The same authenticated readiness request used by an owned native model.
/// This test-only gate exercises cancellation with a bounded held connection.
pub(crate) fn held_native_readiness<T>(
    address: SocketAddr,
    cancelled: Arc<AtomicBool>,
    check_cancel: fn(&AtomicBool) -> Result<(), String>,
) -> Result<T, String> {
    let flag = cancelled.clone();
    let client = LlamaCppInference::new(
        address,
        "fictional-control-only".into(),
        "fictional-readiness".into(),
        4_096,
        CompletionLimits {
            tokens: 256,
            timeout_ms: 1_000,
        },
        Arc::new(move || check_cancel(&flag)),
    )
    .map_err(|error| error.to_string())?;
    let readiness = client.check_ready();
    check_cancel(&cancelled)?;
    readiness.map_err(|error| error.to_string())?;
    Err("A held native readiness fixture must not complete".into())
}

struct RuntimeHold {
    address: SocketAddr,
    stop: Arc<AtomicBool>,
    ready: mpsc::Receiver<()>,
    worker: Option<JoinHandle<bool>>,
}
impl RuntimeHold {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let (sender, ready) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(8);
            let mut stream = loop {
                if flag.load(Ordering::Acquire) {
                    return false;
                }
                assert!(Instant::now() < deadline, "Runtime was never contacted");
                match listener.accept() {
                    Ok((stream, _)) => break stream,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(5))
                    }
                    Err(e) => panic!("Runtime accept: {e}"),
                }
            };
            stream
                .set_read_timeout(Some(Duration::from_millis(100)))
                .unwrap();
            let mut request = Vec::new();
            let mut notified = false;
            loop {
                if flag.load(Ordering::Acquire) {
                    return false;
                }
                assert!(Instant::now() < deadline, "Fit client did not disconnect");
                let mut bytes = [0; 1024];
                match stream.read(&mut bytes) {
                    Ok(0) => return notified,
                    Ok(n) => {
                        assert!(!notified, "Unexpected additional runtime data");
                        request.extend_from_slice(&bytes[..n]);
                        assert!(request.len() <= 8192);
                        if request.windows(4).any(|b| b == b"\r\n\r\n") {
                            assert!(request.starts_with(b"GET /health "));
                            assert!(String::from_utf8_lossy(&request)
                                .contains("\r\nAuthorization: Bearer fictional-control-only\r\n"));
                            sender.send(()).unwrap();
                            notified = true;
                        }
                    }
                    Err(e)
                        if matches!(
                            e.kind(),
                            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                        ) => {}
                    Err(e)
                        if matches!(
                            e.kind(),
                            std::io::ErrorKind::ConnectionReset
                                | std::io::ErrorKind::ConnectionAborted
                        ) =>
                    {
                        return notified
                    }
                    Err(e) => panic!("Runtime read: {e}"),
                }
            }
        });
        Self {
            address,
            stop,
            ready,
            worker: Some(worker),
        }
    }
    fn finish(&mut self) {
        assert!(
            self.worker.take().unwrap().join().unwrap(),
            "No observed client disconnect"
        );
    }
}
impl Drop for RuntimeHold {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let result = worker.join();
            if !std::thread::panicking() {
                assert!(result.is_ok());
            }
        }
    }
}
struct Owner {
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}
impl Owner {
    fn finish(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.worker.take().unwrap().join().unwrap();
    }
}
impl Drop for Owner {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let result = worker.join();
            if !std::thread::panicking() {
                assert!(result.is_ok());
            }
        }
    }
}
fn request(port: u16, path: &str, body: Option<Value>) -> (u16, Value) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    stream
        .set_write_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let method = if body.is_some() { "POST" } else { "GET" };
    let body = body.map_or_else(String::new, |value| value.to_string());
    write!(stream, "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fictional-fit-control\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
    let mut response = String::new();
    stream.take(65536).read_to_string(&mut response).unwrap();
    let (head, body) = response.split_once("\r\n\r\n").unwrap();
    (
        head.split_whitespace().nth(1).unwrap().parse().unwrap(),
        serde_json::from_str(body).unwrap(),
    )
}

#[test]
#[ignore = "isolated APPDATA, full owner loop and held fictional runtime; no model/browser"]
fn fit_preflight_remains_responsive_and_drains_on_cancel_or_shutdown() {
    assert_eq!(
        std::env::var("WAYPOINT_FIT_TEST_ISOLATED").as_deref(),
        Ok("1"),
        "Run with isolated APPDATA and WAYPOINT_FIT_TEST_ISOLATED=1"
    );
    for cancel in [true, false] {
        let mut runtime = RuntimeHold::start();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut ws = waypoint_workspace::Workspace::in_memory().unwrap();
        ws.save_candidate_profile(&json!({"instructions":"Fictional Rust role"}).to_string())
            .unwrap();
        let job = crate::manual_job::add(&mut ws, &json!({"url":"https://fictional.invalid/fit","title":"Engineer","employer":"Fictional"}), 1).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let address = runtime.address;
        let worker = std::thread::spawn(move || {
            crate::serve_loop_with_fixtures(
                ws,
                listener,
                "fictional-fit-control".into(),
                port,
                flag,
                Some(address),
                crate::inventory_read::Pending::default(),
            )
        });
        let mut owner = Owner {
            stop,
            worker: Some(worker),
        };
        let started = Instant::now();
        let (code, result) = request(port, "/api/fit/start", Some(json!({"id":job["id"]})));
        assert_eq!(code, 200, "{result}");
        assert!(
            started.elapsed() < Duration::from_millis(500),
            "Start blocked on model preflight"
        );
        runtime.ready.recv_timeout(Duration::from_secs(2)).unwrap();
        let id = result["task_id"].as_str().unwrap();
        let started = Instant::now();
        assert_eq!(request(port, "/api/native-model-preferences", None).0, 200);
        assert_eq!(
            request(
                port,
                "/api/fit/status",
                Some(json!({"task_id":id,"job_id":job["id"]}))
            )
            .1["phase"],
            "checking_model"
        );
        assert!(
            started.elapsed() < Duration::from_millis(500),
            "Settings/status blocked behind model preflight"
        );
        for route in ["/api/fit/status", "/api/fit/cancel", "/api/fit/discard"] {
            let (code, response) = request(
                port,
                route,
                Some(json!({"task_id":id,"job_id":"unrelated-job"})),
            );
            assert_ne!(code, 200);
            assert_eq!(
                response["error"],
                "This assessment belongs to another saved job"
            );
        }
        if cancel {
            assert_ne!(
                request(port, "/api/fit/cancel", Some(json!({"task_id":"other"}))).0,
                200
            );
            assert_eq!(
                request(port, "/api/fit/status", Some(json!({"task_id":id}))).1["phase"],
                "checking_model"
            );
            let started = Instant::now();
            assert_eq!(
                request(port, "/api/fit/cancel", Some(json!({"task_id":id}))).1["status"],
                "stopping"
            );
            let terminal = loop {
                let (code, value) = request(port, "/api/fit/status", Some(json!({"task_id":id})));
                assert_eq!(code, 200);
                if value["status"] != "running" {
                    break value;
                }
                assert!(
                    started.elapsed() < Duration::from_secs(2),
                    "Cancellation did not drain"
                );
                std::thread::sleep(Duration::from_millis(10));
            };
            assert_eq!(terminal["status"], "stopped");
            assert!(terminal["assessment"].is_null());
            assert_eq!(
                request(port, "/api/fit/cancel", Some(json!({"task_id":id}))).1["status"],
                "finished"
            );
            assert_eq!(
                request(port, "/api/fit/pending", Some(json!({}))).1["active"],
                false
            );
        }
        let started = Instant::now();
        owner.finish();
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "Owner shutdown did not drain fit worker"
        );
        runtime.finish();
        assert_eq!(crate::fit_task::pending().unwrap()["active"], false);
    }
}

#[test]
#[ignore = "isolated APPDATA, full owner loop and held fictional runtime; no browser launch"]
fn form_preflight_remains_responsive_and_drains_before_browser_launch() {
    assert_eq!(
        std::env::var("WAYPOINT_FIT_TEST_ISOLATED").as_deref(),
        Ok("1")
    );
    for cancel in [true, false] {
        let mut runtime = RuntimeHold::start();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut ws = waypoint_workspace::Workspace::in_memory().unwrap();
        let job=crate::manual_job::add(&mut ws,&json!({"url":"https://fictional.invalid/form","title":"Fictional Engineer","employer":"Fictional"}),1).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let address = runtime.address;
        let worker = std::thread::spawn(move || {
            crate::serve_loop_with_fixtures(
                ws,
                listener,
                "fictional-fit-control".into(),
                port,
                flag,
                Some(address),
                crate::inventory_read::Pending::default(),
            )
        });
        let mut owner = Owner {
            stop,
            worker: Some(worker),
        };
        let (code, value) = request(port, "/api/shortlist", Some(json!({"id":job["id"]})));
        assert_eq!(code, 200, "{value}");
        let queue_revision = if cancel {
            let (code, saved) = request(
                port,
                "/api/jobs/review-list/save",
                Some(json!({"ids":[job["id"]],"revision":"0"})),
            );
            assert_eq!(code, 200, "{saved}");
            saved["revision"].clone()
        } else {
            serde_json::Value::Null
        };
        let started = Instant::now();
        let (code, value) = request(
            port,
            "/api/form/inspect-start",
            Some(
                json!({"id":job["id"],"visible":false,"queued_review":cancel,"queue_revision":queue_revision}),
            ),
        );
        assert_eq!(code, 200, "{value}");
        assert!(started.elapsed() < Duration::from_millis(500));
        runtime.ready.recv_timeout(Duration::from_secs(2)).unwrap();
        // Recovery uses the owner state even when the browser lost the start response.
        let (_, recovered) = request(port, "/api/form/session-status", Some(json!({})));
        assert_eq!(recovered["active"], false);
        assert_eq!(recovered["inspection"]["job"], job["id"]);
        assert_eq!(recovered["inspection"]["queued"], cancel);
        assert_eq!(recovered["inspection"]["task"], value["task_id"]);
        let id = recovered["inspection"]["task"].as_str().unwrap();
        let started = Instant::now();
        assert_eq!(request(port, "/api/native-model-preferences", None).0, 200);
        assert_eq!(
            request(
                port,
                "/api/form/inspect-status",
                Some(json!({"task_id":id}))
            )
            .1["phase"],
            "checking_model"
        );
        assert!(started.elapsed() < Duration::from_millis(500));
        if cancel {
            assert_ne!(
                request(
                    port,
                    "/api/form/inspect-cancel",
                    Some(json!({"task_id":"other"}))
                )
                .0,
                200
            );
            let started = Instant::now();
            assert_eq!(
                request(
                    port,
                    "/api/form/inspect-cancel",
                    Some(json!({"task_id":id}))
                )
                .1["status"],
                "stopping"
            );
            let terminal = loop {
                let (code, value) = request(
                    port,
                    "/api/form/inspect-status",
                    Some(json!({"task_id":id})),
                );
                assert_eq!(code, 200);
                if value["status"] != "running" {
                    break value;
                }
                assert!(started.elapsed() < Duration::from_secs(2));
                std::thread::sleep(Duration::from_millis(10));
            };
            assert_eq!(terminal["status"], "failed");
            assert!(
                terminal["error"]
                    .as_str()
                    .unwrap()
                    .starts_with("Form inspection was stopped"),
                "{terminal}"
            );
            assert!(terminal["preview"].is_null());
            assert!(!crate::form_task::busy());
            // Stopping a worker never retires the selected opening. The
            // original tab's revision must no longer authorize another start.
            // The late acknowledgement returns the owner's current snapshot.
            // Standalone reads use the compiled app's archive worker and are
            // covered in the isolated --review-list browser scenario.
            let (code, late) = request(
                port,
                "/api/jobs/review-list/advance",
                Some(json!({"id":job["id"], "task":id})),
            );
            assert_eq!(code, 200);
            assert_eq!(late["revision"], "2");
            assert_eq!(late["jobs"].as_array().unwrap().len(), 1);
            assert_eq!(late["jobs"][0]["id"], job["id"]);
            assert_eq!(late["jobs"][0]["inspection_bound"], true);
            let (code, _) = request(
                port,
                "/api/form/inspect-start",
                Some(json!({"id":job["id"],"queued_review":true,"queue_revision":"1"})),
            );
            assert_ne!(code, 200);
            assert!(!crate::form_task::busy());
        }
        let started = Instant::now();
        owner.finish();
        assert!(started.elapsed() < Duration::from_secs(2));
        runtime.finish();
        assert!(!crate::form_task::busy());
    }
}
