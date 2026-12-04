//! Convert one document in the background, then save the result from the workspace thread.
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::Mutex;
use waypoint_workspace::Workspace;

struct Task {
    id: String,
    source_id: String,
    name: String,
    result: Option<Result<ConversionOutput, String>>,
}
struct ConversionOutput {
    pdf: Vec<u8>,
    text_check: Value,
}

fn compare_plain_text(source: &[u8], extracted: Result<String, String>) -> Value {
    if source.len() > 200_000 {
        return json!({"status":"unavailable","reason":"Source text exceeds the comparison limit"});
    }
    let Ok(source) = std::str::from_utf8(source) else {
        return json!({"status":"unavailable","reason":"Source is not UTF-8"});
    };
    let normalize = |text: &str| {
        text.trim_start_matches('\u{feff}')
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let source = normalize(source);
    if source.is_empty() {
        return json!({"status":"unavailable","reason":"No source text could be extracted for comparison"});
    }
    let Ok(extracted) = extracted else {
        return json!({"status":"unavailable","reason":"Selectable PDF text could not be extracted"});
    };
    json!({"status":if source == normalize(&extracted) {"matches"} else {"differs"}})
}

pub(crate) fn compare_pdf_text(source: &[u8], extracted: Result<(String, Value), String>) -> Value {
    match extracted {
        Ok((text, coverage)) => {
            let mut check = compare_plain_text(source, Ok(text));
            check["pdf_coverage"] = coverage;
            check
        }
        Err(error) => {
            let mut check = compare_plain_text(source, Err(String::new()));
            if error.starts_with("PDF extraction requires pypdf")
                || error.starts_with("PDF operations need a local Python runtime")
            {
                check["reason_code"] = json!("missing_pdf_tools");
            }
            check
        }
    }
}

pub(crate) fn compare_docx_to_pdf(docx: &[u8], pdf: &[u8]) -> Value {
    let mut check = match crate::document_extract::extract("source.docx", docx) {
        Ok(source) if source.len() > 200_000 || source.trim().is_empty() => {
            compare_plain_text(source.as_bytes(), Err(String::new()))
        }
        Ok(source) => compare_pdf_text(
            source.as_bytes(),
            crate::pdf_extract::extract_checked_with_coverage(pdf),
        ),
        Err(_) => json!({"status":"unavailable","reason":"DOCX text could not be extracted"}),
    };
    check["scope"] = json!("docx_extract");
    check
}
const MAX_RECEIPTS: usize = 8;

struct ConversionState {
    active: Option<Task>,
    receipts: VecDeque<(String, Value)>,
}

impl ConversionState {
    fn finish(&mut self, id: &str, receipt: Value) -> Value {
        self.active = None;
        if self.receipts.len() == MAX_RECEIPTS {
            self.receipts.pop_front();
        }
        self.receipts.push_back((id.to_owned(), receipt.clone()));
        receipt
    }
}

static CONVERSION: Mutex<ConversionState> = Mutex::new(ConversionState {
    active: None,
    receipts: VecDeque::new(),
});
#[cfg(test)]
pub(crate) static TEST_LOCK: Mutex<()> = Mutex::new(());

pub enum ConversionKind {
    Docx,
    Image,
    PlainText,
}

/// Identifies an active or uncollected conversion, including its source file ID.
/// The response includes the task ID and readiness status. The PDF stays in
/// the worker until the result is collected.
pub fn pending() -> Result<Value, String> {
    let state = CONVERSION
        .lock()
        .map_err(|_| "Conversion state unavailable")?;
    Ok(match state.active.as_ref() {
        Some(task) => {
            json!({"active":true,"task_id":task.id,"source_document_id":task.source_id,
                "name":task.name,"ready":task.result.is_some()})
        }
        None => json!({"active":false}),
    })
}

/// Registers conversion task `id` for the saved `source_id` and target `name`.
/// The background worker takes ownership of the source `bytes` and uses `kind`
/// to select the converter. Its result remains available for collection.
///
/// # Errors
/// Returns an error if a previous task is active or its result awaits collection.
pub fn start(
    id: String,
    source_id: String,
    name: String,
    bytes: Vec<u8>,
    kind: ConversionKind,
) -> Result<(), String> {
    let mut state = CONVERSION
        .lock()
        .map_err(|_| "Conversion state unavailable")?;
    if state.active.is_some() {
        return Err("A conversion is running or awaiting its result".into());
    }
    state.active = Some(Task {
        id: id.clone(),
        source_id,
        name,
        result: None,
    });
    drop(state);
    std::thread::spawn(move || {
        let result = std::panic::catch_unwind(|| {
            let (pdf, text_check) = match kind {
                ConversionKind::Image => (
                    crate::pdf_extract::image_to_pdf(&bytes)?,
                    json!({"status":"not_checked"}),
                ),
                ConversionKind::Docx => {
                    let (pdf, accepted_view) =
                        crate::document_convert::docx_to_pdf_with_revision_info(&bytes)?;
                    let mut check = compare_docx_to_pdf(&bytes, &pdf);
                    check["accepted_revision_view"] = json!(accepted_view);
                    (pdf, check)
                }
                ConversionKind::PlainText => {
                    let pdf = crate::document_convert::text_to_pdf(&bytes)?;
                    let check = if bytes.len() > 200_000 {
                        compare_plain_text(&bytes, Err(String::new()))
                    } else {
                        compare_pdf_text(
                            &bytes,
                            crate::pdf_extract::extract_checked_with_coverage(&pdf),
                        )
                    };
                    (pdf, check)
                }
            };
            Ok(ConversionOutput { pdf, text_check })
        })
        .unwrap_or_else(|_| Err("Conversion stopped unexpectedly".into()));
        if let Ok(mut state) = CONVERSION.lock() {
            if let Some(task) = state.active.as_mut().filter(|task| task.id == id) {
                task.result = Some(result);
            }
        }
    });
    Ok(())
}

/// Collects conversion `id` from the worker and saves its PDF in `ws` once.
/// Returns running status, a saved PDF receipt, or a terminal worker failure.
/// The eight most recent receipts are replayable until this process exits.
///
/// # Errors
/// Returns an error if the task or its receipt is gone or its PDF cannot be
/// saved. A failed save keeps the converted bytes available for another poll.
pub fn poll(id: &str, ws: &Workspace) -> Result<Value, String> {
    let mut state = CONVERSION
        .lock()
        .map_err(|_| "Conversion state unavailable")?;
    let Some(task) = state.active.as_mut().filter(|task| task.id == id) else {
        return state
            .receipts
            .iter()
            .find(|(task_id, _)| task_id == id)
            .map(|(_, result)| result.clone())
            .ok_or_else(|| "Conversion not found".into());
    };
    let Some(result) = task.result.take() else {
        return Ok(json!({"status":"running"}));
    };
    let receipt = match result {
        Err(error) => json!({"status":"failed","error":error}),
        Ok(output) if output.pdf.len() > crate::MAX_DOCUMENT => {
            json!({"status":"failed","error":"Converted PDF exceeds 10 MiB"})
        }
        Ok(output) => {
            let new_id = match crate::random_id() {
                Ok(id) => id,
                Err(error) => {
                    task.result = Some(Ok(output));
                    return Err(error);
                }
            };
            if ws
                .add_document(&new_id, &task.name, &output.pdf, crate::now())
                .is_err()
            {
                task.result = Some(Ok(output));
                return Err("PDF created but could not be saved; retry status".into());
            }
            json!({"status":"complete","id":new_id,"name":task.name,"text_check":output.text_check})
        }
    };
    Ok(state.finish(id, receipt))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn output(pdf: Vec<u8>) -> ConversionOutput {
        ConversionOutput {
            pdf,
            text_check: json!({"status":"not_checked"}),
        }
    }

    #[test]
    fn plain_text_comparison_reports_differences_and_unavailable_extraction() {
        assert_eq!(
            compare_plain_text(b" ", Ok(String::new()))["status"],
            "unavailable"
        );
        assert_eq!(
            compare_plain_text("Avery\nMünchen".as_bytes(), Ok("Avery  München".into()))["status"],
            "matches"
        );
        assert_eq!(
            compare_plain_text(b"Avery Example", Ok("Avery".into()))["status"],
            "differs"
        );
        assert_eq!(
            compare_plain_text(b"Avery", Err("worker failed".into()))["status"],
            "unavailable"
        );
        assert_eq!(
            compare_plain_text(&vec![b'a'; 200_001], Ok(String::new()))["status"],
            "unavailable"
        );
    }
    #[test]
    fn comparison_keeps_pdf_coverage_without_exposing_extracted_text() {
        let coverage = json!({"pages":2,"pages_with_images_and_text":[2],"pages_with_unknown_image_inventory":[]});
        let check = compare_pdf_text(
            b"Fictional text",
            Ok(("Fictional text".into(), coverage.clone())),
        );
        assert_eq!(check["status"], "matches");
        assert_eq!(check["pdf_coverage"], coverage);
        assert!(!check.to_string().contains("Fictional text"));
        assert_eq!(
            compare_pdf_text(b"Fictional text", Err("unavailable".into()))["status"],
            "unavailable"
        );
    }

    #[test]
    fn comparison_reports_missing_tools_without_exposing_worker_errors() {
        let missing = compare_pdf_text(
            b"Fictional text",
            Err("PDF extraction requires pypdf in the selected Python runtime".into()),
        );
        assert_eq!(missing["status"], "unavailable");
        assert_eq!(missing["reason_code"], "missing_pdf_tools");
        let other = compare_pdf_text(b"Fictional text", Err("private worker detail".into()));
        assert!(other.get("reason_code").is_none());
        assert!(!other.to_string().contains("private worker detail"));
    }
    #[cfg(windows)]
    #[test]
    #[ignore = "uses the installed PDF worker on a fictional mixed-content document"]
    fn comparison_reports_mixed_pdf_image_coverage() {
        let bytes = include_bytes!("../tests/fictional-mixed-image-text.pdf");
        let (text, _) = crate::pdf_extract::extract_checked_with_coverage(bytes).unwrap();
        let check = compare_pdf_text(
            text.as_bytes(),
            crate::pdf_extract::extract_checked_with_coverage(bytes),
        );
        assert_eq!(check["status"], "matches");
        assert!(check["pdf_coverage"]["pages_with_images_and_text"]
            .as_array()
            .is_some_and(|pages| !pages.is_empty()));
    }
    #[test]
    fn saved_conversion_can_be_retried_without_duplicate_documents() {
        let _guard = TEST_LOCK.lock().unwrap();
        let ws = Workspace::in_memory().unwrap();
        CONVERSION.lock().unwrap().active = Some(Task {
            id: "fictional-pdf-task".into(),
            source_id: "pdf-source".into(),
            name: "fictional.pdf".into(),
            result: Some(Ok(output(b"%PDF-fixture".to_vec()))),
        });
        let first = poll("fictional-pdf-task", &ws).unwrap();
        let retry = poll("fictional-pdf-task", &ws).unwrap();
        assert_eq!(first, retry);
        assert_eq!(ws.documents().unwrap().len(), 1);
    }

    #[test]
    fn recent_receipts_replay_across_later_conversions_and_evict_the_oldest() {
        let _guard = TEST_LOCK.lock().unwrap();
        let ws = Workspace::in_memory().unwrap();
        CONVERSION.lock().unwrap().receipts.clear();
        let collect = |id: &str, result| {
            CONVERSION.lock().unwrap().active = Some(Task {
                id: id.into(),
                source_id: format!("source-{id}"),
                name: format!("{id}.pdf"),
                result: Some(result),
            });
            poll(id, &ws).unwrap()
        };
        let first = collect("first", Ok(output(b"%PDF-first".to_vec())));
        let second = collect("second", Err("Fictional converter failure".into()));
        assert_eq!(poll("first", &ws).unwrap(), first);
        assert_eq!(poll("second", &ws).unwrap(), second);
        assert_eq!(ws.documents().unwrap().len(), 1);
        for index in 0..MAX_RECEIPTS - 1 {
            collect(
                &format!("later-{index}"),
                Err("Fictional terminal result".into()),
            );
        }
        assert_eq!(CONVERSION.lock().unwrap().receipts.len(), MAX_RECEIPTS);
        assert_eq!(poll("first", &ws).unwrap_err(), "Conversion not found");
        assert_eq!(poll("second", &ws).unwrap(), second);
        assert_eq!(ws.documents().unwrap().len(), 1);
    }

    #[test]
    fn conversion_retry_retains_revision_view_notice() {
        let _guard = TEST_LOCK.lock().unwrap();
        let ws = Workspace::in_memory().unwrap();
        CONVERSION.lock().unwrap().active = Some(Task {
            id: "fictional-revision-task".into(),
            source_id: "revision-source".into(),
            name: "fictional.pdf".into(),
            result: Some(Ok(ConversionOutput {
                pdf: b"%PDF-fixture".to_vec(),
                text_check: json!({"status":"matches","scope":"docx_extract","accepted_revision_view":true}),
            })),
        });
        let first = poll("fictional-revision-task", &ws).unwrap();
        assert_eq!(first["text_check"]["accepted_revision_view"], true);
        assert_eq!(poll("fictional-revision-task", &ws).unwrap(), first);
    }

    #[test]
    fn pending_conversion_can_be_recovered_before_and_after_worker_finishes() {
        let _guard = TEST_LOCK.lock().unwrap();
        let ws = Workspace::in_memory().unwrap();
        CONVERSION.lock().unwrap().active = Some(Task {
            id: "lost-start".into(),
            source_id: "lost-start-source".into(),
            name: "fictional.pdf".into(),
            result: None,
        });
        assert_eq!(
            pending().unwrap(),
            json!({"active":true,"task_id":"lost-start","source_document_id":"lost-start-source",
                "name":"fictional.pdf","ready":false})
        );
        CONVERSION.lock().unwrap().active.as_mut().unwrap().result =
            Some(Ok(output(b"%PDF-fixture".to_vec())));
        let ready = pending().unwrap();
        assert_eq!(ready["ready"], true);
        assert_eq!(ready["source_document_id"], "lost-start-source");
        assert!(ready.get("bytes").is_none());
        let result = poll(ready["task_id"].as_str().unwrap(), &ws).unwrap();
        assert_eq!(result["status"], "complete");
        assert_eq!(pending().unwrap(), json!({"active":false}));
        assert_eq!(poll("lost-start", &ws).unwrap(), result);
        assert_eq!(ws.documents().unwrap().len(), 1);
    }

    #[test]
    #[ignore = "uses installed LibreOffice to convert fictional UTF-8 text"]
    fn background_text_conversion_saves_one_pdf() {
        let _guard = TEST_LOCK.lock().unwrap();
        let ws = Workspace::in_memory().unwrap();
        let source = "Fictional CV\nAvery Example\nMünchen · São Paulo\n"
            .as_bytes()
            .to_vec();
        start(
            "text-task".into(),
            "text-source".into(),
            "fictional.pdf".into(),
            source,
            ConversionKind::PlainText,
        )
        .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(65);
        loop {
            let result = poll("text-task", &ws).unwrap();
            if result["status"] == "complete" {
                println!("Fictional conversion text check: {}", result["text_check"]);
                assert_eq!(result["text_check"]["status"], "matches");
                let pdf = ws
                    .document_content(result["id"].as_str().unwrap())
                    .unwrap()
                    .unwrap();
                assert!(pdf.starts_with(b"%PDF-"));
                assert_eq!(poll("text-task", &ws).unwrap(), result);
                assert_eq!(ws.documents().unwrap().len(), 1);
                break;
            }
            assert_eq!(result["status"], "running", "{result}");
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "uses installed LibreOffice and the PDF worker on a fictional multipage document"]
    fn background_multipage_text_conversion_checks_all_pages() {
        let _guard = TEST_LOCK.lock().unwrap();
        let ws = Workspace::in_memory().unwrap();
        let mut source = String::from("Fictional professional history\n");
        for index in 1..=140 {
            source.push_str(&format!(
                "Project {index}: München and São Paulo delivery.\n"
            ));
        }
        start(
            "multipage-text-task".into(),
            "multipage-text-source".into(),
            "fictional-multipage.pdf".into(),
            source.into_bytes(),
            ConversionKind::PlainText,
        )
        .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(65);
        loop {
            let result = poll("multipage-text-task", &ws).unwrap();
            if result["status"] == "complete" {
                println!("Fictional multipage conversion: {}", result["text_check"]);
                assert_eq!(result["text_check"]["status"], "matches");
                assert!(result["text_check"]["pdf_coverage"]["pages"]
                    .as_u64()
                    .is_some_and(|pages| pages > 1));
                assert_eq!(ws.documents().unwrap().len(), 1);
                break;
            }
            assert_eq!(result["status"], "running", "{result}");
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    #[test]
    fn oversized_conversion_reports_a_terminal_result_on_retry() {
        let _guard = TEST_LOCK.lock().unwrap();
        let ws = Workspace::in_memory().unwrap();
        CONVERSION.lock().unwrap().active = Some(Task {
            id: "oversized-fixture".into(),
            source_id: "oversized-source".into(),
            name: "fictional.pdf".into(),
            result: Some(Ok(output(vec![0; crate::MAX_DOCUMENT + 1]))),
        });
        let first = poll("oversized-fixture", &ws).unwrap();
        assert_eq!(first["status"], "failed");
        assert_eq!(first, poll("oversized-fixture", &ws).unwrap());
        assert!(ws.documents().unwrap().is_empty());
    }
    #[test]
    #[ignore = "converts a fictional certificate image with local Pillow"]
    fn background_image_conversion_saves_a_reviewable_pdf() {
        let _guard = TEST_LOCK.lock().unwrap();
        let fixture = std::env::var("WAYPOINT_IMAGE_FIXTURE").unwrap();
        let bytes = std::fs::read(fixture).unwrap();
        assert!(crate::pdf_extract::image_to_pdf(b"invalid image").is_err());
        let ws = Workspace::in_memory().unwrap();
        start(
            "image-task".into(),
            "image-source".into(),
            "certificate.pdf".into(),
            bytes,
            ConversionKind::Image,
        )
        .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(65);
        loop {
            let result = poll("image-task", &ws).unwrap();
            if result["status"] == "complete" {
                let pdf = ws
                    .document_content(result["id"].as_str().unwrap())
                    .unwrap()
                    .unwrap();
                assert!(pdf.starts_with(b"%PDF-"));
                let rendered = crate::pdf_extract::render_page(&pdf, 0).unwrap();
                assert_eq!(rendered["pages"], 1);
                if let Some(path) = std::env::var_os("WAYPOINT_IMAGE_PDF_OUTPUT") {
                    std::fs::write(path, pdf).unwrap();
                }
                break;
            }
            assert_eq!(result["status"], "running", "{result}");
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    #[test]
    #[ignore = "uses an installed LibreOffice and a fictional DOCX fixture"]
    fn background_conversion_saves_a_pdf() {
        let _guard = TEST_LOCK.lock().unwrap();
        let fixture = std::env::var("WAYPOINT_CONVERSION_FIXTURE").unwrap();
        let ws = Workspace::in_memory().unwrap();
        start(
            "fixture-task".into(),
            "fixture-source".into(),
            "fictional.pdf".into(),
            std::fs::read(fixture).unwrap(),
            ConversionKind::Docx,
        )
        .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(65);
        loop {
            let result = poll("fixture-task", &ws).unwrap();
            if result["status"] == "complete" {
                assert_eq!(result["text_check"]["scope"], "docx_extract");
                assert!(matches!(
                    result["text_check"]["status"].as_str(),
                    Some("matches" | "differs")
                ));
                assert!(result["text_check"]["pdf_coverage"]["pages"]
                    .as_u64()
                    .is_some());
                println!("Fictional DOCX comparison: {}", result["text_check"]);
                let id = result["id"].as_str().unwrap();
                let pdf = ws.document_content(id).unwrap().unwrap();
                assert!(pdf.starts_with(b"%PDF-"));
                if let Some(path) = std::env::var_os("WAYPOINT_CONVERSION_PDF_OUTPUT") {
                    std::fs::write(path, &pdf).unwrap();
                }
                if let Ok(expected) = std::env::var("WAYPOINT_EXPECTED_PDF_TEXT") {
                    let extracted = crate::pdf_extract::extract(&pdf).unwrap();
                    assert!(
                        extracted.contains(&expected),
                        "Expected fixture text missing from PDF"
                    );
                }
                if let Some(path) = std::env::var_os("WAYPOINT_CONVERSION_PREVIEW_OUTPUT") {
                    let preview = crate::pdf_extract::render_page(&pdf, 0).unwrap();
                    assert_eq!(preview["page"], 0);
                    assert!(preview["pages"].as_u64().unwrap() >= 1);
                    std::fs::write(path, serde_json::to_vec(&preview).unwrap()).unwrap();
                }
                break;
            }
            assert_eq!(result["status"], "running", "{result}");
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
}
