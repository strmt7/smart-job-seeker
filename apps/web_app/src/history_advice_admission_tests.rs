//! Prepared loopback request receipts; no live browser or inference.
use super::*;
use crate::history_advice_routes::{history_admission_digest, HISTORY_ADMISSION_PREFIX};

#[test]
fn stable_history_admission_replays_exact_prepared_work_without_a_live_session() {
    use std::{
        io::{Read, Write},
        net::{TcpListener, TcpStream},
    };
    let mut ws = Workspace::in_memory().unwrap();
    let call = |ws: &mut Workspace, route: &str, body: Value| -> Result<Value, String> {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let body = body.to_string();
        write!(client,"POST /api/form/history-advice-{route} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Workspace-Token: fixture-token\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        let served = crate::serve(&mut server, ws, &mut None, "fixture-token", port);
        drop(server);
        served?;
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1)
            .map_err(|error| error.to_string())
    };
    let session = "session-Μ";
    let entry = "entry-😀";
    let selectors = vec![
        "#first".into(),
        "[aria-label=\"Εργοδότης\"]".into(),
        "input\\name".into(),
    ];
    let digest = history_admission_digest(session, entry, &selectors);
    assert_eq!(
        digest,
        "6f2d45145b9eba60b0a8999701e01039272f7b19a214d08efac162321ae969b0"
    );
    let nonce = "b-0123456789abcdef0123456789abcdef";
    let id = format!("{HISTORY_ADMISSION_PREFIX}{nonce}");
    history_advice::TASK.set_completed_fixture(
        &id,
        json!({"session_id":session,"entry_id":entry,"selectors":selectors,"digest":"fixture-backend-binding","request_digest":digest}),
        json!({"proposals":[]}),
    );
    let start = json!({"session_id":session,"entry_id":entry,"selectors":selectors,"request_id":nonce,"request_digest":digest});
    let scope = json!({"task_id":id,"session_id":session,"request_digest":digest});
    let accepted = call(&mut ws, "start", start.clone()).unwrap();
    assert_eq!(accepted["task_id"], id);
    assert_eq!(accepted["request_digest"], digest);
    assert_eq!(accepted["expires_in_seconds"], Value::Null);
    let mut changed = start.clone();
    changed["selectors"] = json!(["#first"]);
    assert!(call(&mut ws, "start", changed.clone())
        .unwrap_err()
        .contains("digest does not match"));
    changed["request_digest"] = json!(history_admission_digest(session, entry, &["#first".into()]));
    assert!(call(&mut ws, "start", changed)
        .unwrap_err()
        .contains("different request"));
    for (key, value) in [
        ("session_id", json!("other")),
        ("request_digest", json!("f".repeat(64))),
    ] {
        let mut wrong = scope.clone();
        wrong[key] = value;
        assert!(call(&mut ws, "status", wrong)
            .unwrap_err()
            .contains("different request"));
    }
    assert_eq!(history_advice::TASK.pending().unwrap()["active"], true);
    let failed = call(&mut ws, "status", scope.clone()).unwrap();
    assert_eq!(failed["status"], "failed");
    assert_eq!(failed["task_id"], id);
    assert_eq!(failed["request_digest"], digest);
    assert_eq!(failed["session_id"], session);
    assert_eq!(failed["expires_in_seconds"], Value::Null);
    assert!(failed.get("binding").is_none());
    assert_eq!(history_advice::TASK.pending().unwrap()["active"], false);
    assert_eq!(call(&mut ws, "start", start).unwrap(), accepted);
    assert_eq!(call(&mut ws, "status", scope).unwrap(), failed);
}
