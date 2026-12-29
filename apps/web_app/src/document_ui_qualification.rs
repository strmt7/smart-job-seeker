//! Fictional document journeys through production handlers.
use super::*;
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

fn allowed_document_mutation(path: &str) -> bool {
    matches!(
        path,
        "/api/profile"
            | "/api/jobs/add"
            | "/api/shortlist"
            | "/api/documents/upload"
            | "/api/documents/extract-start"
            | "/api/documents/extract-status"
            | "/api/documents/template-plan-start"
            | "/api/documents/template-plan-status"
            | "/api/documents/template-suggest-start"
            | "/api/documents/template-suggest-status"
            | "/api/documents/edit-template-start"
            | "/api/documents/edit-template-status"
            | "/api/documents/download"
            | "/api/draft/start"
            | "/api/draft/status"
            | "/api/draft/list"
            | "/api/draft/read"
            | "/api/draft/pending"
            | "/api/jobs/review-list"
            | "/api/preparation/status"
            | "/api/letter/export-start"
            | "/api/letter/export-status"
            | "/api/letter/export-pending"
            | "/api/documents/preview-start"
            | "/api/documents/preview-status"
            | "/api/documents/visual-review-start"
            | "/api/documents/visual-review-status"
            | "/api/documents/visual-review-read"
            | "/api/documents/visual-review-active"
            | "/api/documents/ats-check-start"
            | "/api/documents/ats-check-status"
            | "/api/documents/ats-check-active"
            | "/api/documents/job-check-review"
            | "/api/attempts/list"
            | "/api/form/session-status"
            | "/api/form/recapture-pending"
            | "/api/search-plan/pending"
            | "/api/discover/pending"
            | "/api/application-check/pending"
            | "/api/gmail/status"
            | "/api/storage/status"
            | "/api/tools-setup/pending"
            | "/api/pdf-setup/pending"
            | "/api/documents/convert-pdf-pending"
            | "/api/web-search/selection"
            | "/api/web-search/pending"
            | "/api/web-search/batch-pending"
            | "/api/listing-inspect/pending"
            | "/api/documents/edit-template-pending"
            | "/api/fit/batch"
            | "/api/job-source/pending"
    )
}

fn serve_fixture_client(
    child: &mut std::process::Child,
    listener: &TcpListener,
    ws: &mut Workspace,
    token: &str,
    allowance: Duration,
) -> (std::process::ExitStatus, Vec<String>) {
    struct OwnedChild<'a>(&'a mut std::process::Child);
    impl Drop for OwnedChild<'_> {
        fn drop(&mut self) {
            if self.0.try_wait().ok().flatten().is_none() {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }
    }
    let port = listener.local_addr().unwrap().port();
    let child = OwnedChild(child);
    let deadline = Instant::now() + allowance;
    let mut session = None;
    let mut denied = Vec::new();
    let status = loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            break status;
        }
        assert!(
            Instant::now() < deadline,
            "Fictional workflow exceeded its deadline"
        );
        match listener.accept() {
            Ok((mut stream, _)) => {
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut peek = [0; 2048];
                let line_deadline = Instant::now() + Duration::from_secs(5);
                let bytes = loop {
                    let n = stream.peek(&mut peek).unwrap_or(0);
                    if n == 0
                        || peek[..n].windows(2).any(|v| v == b"\r\n")
                        || Instant::now() >= line_deadline
                    {
                        break n;
                    }
                    std::thread::sleep(Duration::from_millis(2));
                };
                if bytes == 0 {
                    continue;
                }
                let first = String::from_utf8_lossy(&peek[..bytes]);
                let mut request = first.split_whitespace();
                let method = request.next().unwrap_or("");
                let path = request.next().unwrap_or("");
                if method != "GET" && !allowed_document_mutation(path) {
                    denied.push(path.to_owned());
                    json_reply(
                        &mut stream,
                        "403 Forbidden",
                        json!({"error":"Outside the selected workflow"}),
                    );
                    continue;
                }
                if let Err(error) = serve(&mut stream, ws, &mut session, token, port) {
                    json_reply(&mut stream, "400 Bad Request", json!({"error":error}));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(error) => panic!("Document listener failed: {error}"),
        }
    };
    assert!(
        session.is_none(),
        "The fixture must never create a form session"
    );
    (status, denied)
}

#[test]
fn document_qualification_refuses_all_application_and_email_actions() {
    for path in [
        "/api/form/fill",
        "/api/form/approve",
        "/api/form/commit",
        "/api/email-draft",
        "/api/gmail/prepare-application",
        "/api/gmail/send",
        "/api/model-start/start",
    ] {
        assert!(!allowed_document_mutation(path), "{path}");
    }
    assert!(allowed_document_mutation("/api/letter/export-start"));
    assert!(allowed_document_mutation(
        "/api/documents/visual-review-start"
    ));
    assert!(!allowed_document_mutation("/api/fit/start"));
}

fn check_document_model(expected: &Value, actual: &Value) {
    assert_eq!(actual["engine"], "llama.cpp");
    assert_eq!(actual["stopped"], true);
    assert!(actual["verified_completions"]
        .as_u64()
        .is_some_and(|count| count > 0));
    for key in [
        "model",
        "version",
        "commit",
        "backend",
        "device",
        "runtime_inventory_sha256",
        "runtime_allocator",
        "allocator_env_sha256",
        "launch_args_sha256",
        "weights_sha256",
        "projector_sha256",
        "context_tokens",
        "reasoning_effort",
    ] {
        assert_eq!(actual[key], expected[key], "Document model changed: {key}");
    }
}

fn qualify_document_model(root: &Path, template_flow: bool, deadline: Instant) -> Value {
    let lease = crate::doc_suggest::lease().unwrap();
    let (probe, identity) = crate::llama_cpp_runtime::run_document_workflow_until(None, deadline, std::sync::Arc::new(|| Ok(())), |model, _| {
        if template_flow {
            return Ok(crate::document_visual::qualify_content_review(model));
        }
        let facts = vec!["Built measurement tools in Rust.".into()];
        let invalid = json!({"paragraphs":[{"text":"I managed 200 people while building measurement tools in Rust.","facts":[99]}]});
        let (repaired, audit) =
            draft_task::validated_document_output(model, invalid.clone(), &facts)?;
        let check = draft_task::check_document_evidence(model, &repaired, &facts);
        Ok(json!({"original":invalid,"facts":facts,"repaired":repaired,"audit":audit,"evidence_check":check}))
    }).unwrap();
    drop(lease);
    let filename = if template_flow {
        "content-probe.private.json"
    } else {
        "repair.private.json"
    };
    std::fs::write(root.join(filename), probe.to_string()).unwrap();
    std::fs::write(
        root.join("model-preflight.private.json"),
        identity.to_string(),
    )
    .unwrap();
    assert_eq!(
        identity["context_tokens"],
        crate::model_preferences::DEFAULT_CONTEXT_TOKENS
    );
    check_document_model(&identity, &identity);
    if template_flow {
        assert_eq!(
            probe["issues"].as_array().unwrap().len(),
            1,
            "A real contradiction must remain; differing employer names alone are not a defect"
        );
        assert_eq!(
            probe["issues"][0]["description"],
            probe["original"]["issues"][1]["description"]
        );
        assert_eq!(
            probe["suggestions"],
            json!(["Add a portfolio link if the candidate has one."])
        );
        assert_eq!(probe["audit"]["unsupported_changes"], 1);
    } else {
        assert_eq!(probe["audit"]["performed"], true);
        assert_eq!(probe["evidence_check"]["status"], "completed");
        assert!(
            probe["evidence_check"]["items"]
                .as_array()
                .unwrap()
                .iter()
                .all(|item| item["status"] == "supported"),
            "Actual model did not ground repaired claims"
        );
        assert!(
            !probe["repaired"].to_string().contains("200"),
            "Unsupported staffing claim survived repair"
        );
    }
    identity
}

#[test]
#[ignore = "contained fictional HTTP/UI drafting, PDF conversion and local vision; owned native runtime"]
fn resource_gated_rendered_document_pdf_journey() {
    assert_eq!(
        std::env::var("WAYPOINT_DOCUMENT_UI_CONTAINED").as_deref(),
        Ok("1"),
        "Use tools/qualify_document_journey.py"
    );
    let selected = |key| {
        let path = PathBuf::from(std::env::var_os(key).expect("explicit qualification path"));
        assert!(path.is_absolute() && path.is_file());
        path
    };
    let node = selected("WAYPOINT_DOCUMENT_UI_NODE");
    let browser = selected("WAYPOINT_DOCUMENT_UI_BROWSER");
    let template = selected("WAYPOINT_DOCUMENT_UI_TEMPLATE");
    let root = tempfile::Builder::new()
        .prefix("document-journey-native-")
        .tempdir_in(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"))
        .unwrap()
        .keep();
    let flow = std::env::var("WAYPOINT_DOCUMENT_UI_FLOW").unwrap_or_else(|_| "documents".into());
    let template_flow = matches!(flow.as_str(), "template" | "template-letter");
    let kinds = match std::env::var("WAYPOINT_DOCUMENT_UI_KIND").as_deref() {
        Ok("cv") if !template_flow => &["cv"][..],
        Ok("cover_letter") if !template_flow => &["cover_letter"][..],
        Ok("") | Err(_) => &["cv", "cover_letter"][..],
        _ => panic!("Invalid document qualification kind"),
    };
    let template = if template_flow {
        let path = root.join("fictional-styled-template.docx");
        std::fs::write(
            &path,
            if flow == "template-letter" {
                crate::template_plan::fictional_letter_docx()
            } else {
                crate::template_plan::fictional_docx()
            },
        )
        .unwrap();
        path
    } else {
        template
    };
    println!("Document journey evidence: {}", root.display());
    let deadline = Instant::now() + Duration::from_secs(3600);
    let identity = qualify_document_model(&root, template_flow, deadline);
    let mut ws = Workspace::open(&root.join("workspace")).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let token = random_id().unwrap() + &random_id().unwrap();
    let config = root.join("client.private.json");
    let remaining = deadline.saturating_duration_since(Instant::now());
    std::fs::write(
        &config,
        json!({
            "url": format!("http://127.0.0.1:{port}/#{token}"),
            "browser": browser,
            "template": template,
            "output": root,
            "model_identity": identity,
            "kinds": kinds,
            "browser_args": [
                "--disable-background-networking", "--disable-component-update",
                "--no-first-run", "--no-default-browser-check",
                "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1"
            ],
            "template_kind": if flow == "template-letter" { "cover_letter" } else { "cv" },
            "remaining_workflow_ms": remaining.as_millis(),
            "app_sha256": waypoint_domain::sha256_hex(include_bytes!("../web/app.js")),
        })
        .to_string(),
    )
    .unwrap();
    use std::os::windows::process::CommandExt;
    let log = std::fs::File::create(root.join("client.private.log")).unwrap();
    let mut child = Command::new(node)
        .arg(
            Path::new(env!("CARGO_MANIFEST_DIR")).join(if template_flow {
                "scripts/qualify-template-journey.cjs"
            } else {
                "scripts/qualify-document-journey.cjs"
            }),
        )
        .arg(&config)
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::from(log.try_clone().unwrap()))
        .stderr(Stdio::from(log))
        .spawn()
        .unwrap();
    let (status, denied) = serve_fixture_client(
        &mut child,
        &listener,
        &mut ws,
        &token,
        deadline.saturating_duration_since(Instant::now()),
    );
    std::fs::write(
        root.join("server.private.json"),
        json!({"client_exit_code":status.code(),"denied":denied,"preflight_model":identity})
            .to_string(),
    )
    .unwrap();
    assert!(
        status.success(),
        "Client failed; inspect {}",
        root.join("client.private.log").display()
    );
    assert!(denied.is_empty(), "Unexpected document client mutations");
    let report: Value =
        serde_json::from_slice(&std::fs::read(root.join("result.private.json")).unwrap()).unwrap();
    assert_eq!(report["complete"], true);
    assert_eq!(report["model_identity"], identity);

    if template_flow {
        let responses = report["responses"].as_array().unwrap();
        let plan = responses
            .iter()
            .find(|row| {
                row["route"] == "/api/documents/template-plan-status"
                    && row["value"]["status"] == "complete"
            })
            .expect("The accepted template plan must be retained");
        check_document_model(&identity, &plan["value"]["plan"]["inference"]);
        for suggestion in responses.iter().filter(|row| {
            row["route"] == "/api/documents/template-suggest-status"
                && row["value"]["status"] == "complete"
        }) {
            check_document_model(&identity, &suggestion["value"]["suggestion"]["inference"]);
        }
    }

    if template_flow {
        use std::io::Read;
        let original = std::fs::read(&template).unwrap();
        let edited = ws
            .document_content(report["edited"]["docx_id"].as_str().unwrap())
            .unwrap()
            .unwrap();
        std::fs::write(root.join("edited-template.docx"), &edited).unwrap();
        let mut before = zip::ZipArchive::new(std::io::Cursor::new(original)).unwrap();
        let mut after = zip::ZipArchive::new(std::io::Cursor::new(edited)).unwrap();
        assert_eq!(before.len(), after.len());
        for index in 0..before.len() {
            let mut part = before.by_index(index).unwrap();
            let name = part.name().unwrap().into_owned();
            let mut old = Vec::new();
            part.read_to_end(&mut old).unwrap();
            let mut new = Vec::new();
            after.by_name(&name).unwrap().read_to_end(&mut new).unwrap();
            if name == "word/document.xml" {
                assert_ne!(old, new, "Expected a meaningful actual-model edit");
            } else {
                assert_eq!(
                    old, new,
                    "Unchanged package part must retain exact bytes: {name}"
                );
            }
        }
    }
    let documents = report["documents"].as_array().unwrap();
    assert_eq!(documents.len(), if template_flow { 1 } else { kinds.len() });
    for item in documents {
        if !template_flow {
            check_document_model(&identity, &item["draft_inference"]);
            assert_eq!(item["draft_inference"]["completion_timeout_ms"], 3_600_000);
        }
        check_document_model(&identity, &item["visual"]["report"]["inference"]);
        let bytes = ws
            .document_content(item["id"].as_str().unwrap())
            .unwrap()
            .unwrap();
        assert!(bytes.starts_with(b"%PDF-"));
        assert_eq!(waypoint_domain::sha256_hex(&bytes), item["sha256"]);
        std::fs::write(
            root.join(format!("{}.pdf", item["kind"].as_str().unwrap())),
            bytes,
        )
        .unwrap();
        let attempt = item["visual"]["attempt_id"].as_str().unwrap();
        let history = report["history"]["attempts"].as_array().unwrap();
        let row = history.iter().find(|r| r["attempt_id"] == attempt).unwrap();
        let material_root = PathBuf::from(row["folder"].as_str().unwrap())
            .join("materials")
            .canonicalize()
            .unwrap();
        assert!(material_root.starts_with(root.canonicalize().unwrap()));
        for finding in item["visual"]["report"]["findings"].as_array().unwrap() {
            let capture = &finding["image_capture"];
            let file = capture["file"].as_str().unwrap();
            assert!(Path::new(file)
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_))));
            let image = std::fs::read(material_root.join(file)).unwrap();
            assert_eq!(waypoint_domain::sha256_hex(&image), capture["sha256"]);
            assert_eq!(image.len() as u64, capture["bytes"].as_u64().unwrap());
            std::fs::write(
                root.join(format!(
                    "{}-page-{}.png",
                    item["kind"].as_str().unwrap(),
                    capture["page"].as_u64().unwrap()
                )),
                image,
            )
            .unwrap();
        }
    }
}
