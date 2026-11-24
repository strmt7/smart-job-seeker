//! Explicit local-model qualification. Fictional histories and jobs only.
use super::*;

#[test]
#[ignore = "loads the explicitly selected local model through resource admission; fictional drafts only"]
fn resource_gated_history_backed_document_drafts() {
    assert_eq!(
        std::env::var("WAYPOINT_HISTORY_DRAFT_CONTAINED").as_deref(),
        Ok("1"),
        "Use tools/qualify_history_drafts.py"
    );
    let output = tempfile::Builder::new()
        .prefix("history-document-native-")
        .tempdir_in(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"))
        .unwrap()
        .keep();
    println!("History document evidence: {}", output.display());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1800);
    let guard: crate::visual_review::RequestGuard = std::sync::Arc::new(move || {
        (std::time::Instant::now() < deadline)
            .then_some(())
            .ok_or_else(|| "Checked-history draft qualification exceeded its deadline".into())
    });
    let calls = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let observed_calls = calls.clone();
    let outcome = crate::llama_cpp_runtime::run_extended(None, guard, |model| {
        model.with_generation_tracking(
            move |task, response, request, context| {
                observed_calls.lock().unwrap().push(json!({
                    "task":task, "request":request, "response":response, "context_tokens":context
                }));
            },
            None,
            |model| {
                let profile = json!({"career_history":json!({"version":1,"employment":[
                    {"id":"a".repeat(32),"employer":"Fictional Signal Lab","title":"Systems engineer","start_date":"2019","end_date":"2023","description":"Built measurement tools in Rust and wrote operating guides.","reviewed":true},
                    {"id":"b".repeat(32),"employer":"Unreviewed Organization","title":"Director","description":"Supervised 200 people.","reviewed":false}],
                    "education":[{"id":"c".repeat(32),"institution":"Fictional Learning Institute","qualification":"Master of Data Science","start_date":"2025-09","current":true,"description":"Studies in progress. No degree has been awarded.","reviewed":true}]}).to_string()});
                let mut results = Vec::new();
                for kind in ["cv", "cover_letter"] {
                    let mut facts = Vec::new();
                    let history_sources = crate::draft_history::augment(&mut facts, &profile)?;
                    let input = Inputs {
                        job_id:"fictional-history-document".into(), digest:"fictional-context".into(),
                        job:json!({"title":"Research software engineer","employer":"Fictional Research Centre","description":"Build reliable measurement tools, maintain software and write clear guides."}),
                        kind:kind.into(), available_facts:facts.len(), facts, history_sources,
                        signature: Default::default(),
                        contact_facts:Vec::new(), priority_facts:Vec::new(), selection_listing:"Measurement software and operating guides".into(),
                        instructions:"Use concise, concrete language. Preserve unknowns and the exact precision of dates.".into(),
                        template:None, reviewed_template:None, template_style_focus:None, template_scan_page:None,
                    };
                    let generated = generate_with_selection(model, &input, "", None);
                    let row = json!({"kind":kind,"draft":generated.as_ref().ok(),"error":generated.as_ref().err()});
                    results.push(row);
                }
                Ok(results)
            },
        )
    });
    let (results, receipt, error) = match outcome {
        Ok((results, receipt)) => (results, receipt, None),
        Err(error) => (Vec::new(), Value::Null, Some(error)),
    };
    let calls = calls.lock().unwrap();
    std::fs::write(
        output.join("results.private.json"),
        serde_json::to_vec_pretty(
            &json!({"model":receipt,"results":results,"calls":*calls,"error":error}),
        )
        .unwrap(),
    )
    .unwrap();

    assert!(
        error.is_none(),
        "Owned runtime failed; inspect the retained report"
    );
    assert_eq!(receipt["engine"], "llama.cpp");
    assert_eq!(receipt["stopped"], true);
    assert_eq!(receipt["context_tokens"], 65_536);
    assert_eq!(results.len(), 2);
    for row in results {
        assert!(
            row["error"].is_null(),
            "Checked-history draft did not complete"
        );
        let draft = &row["draft"];
        assert_eq!(draft["selection"]["history_sources_available"], 2);
        assert_eq!(
            draft["selection"]["history_sources_used"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert_eq!(draft["selection"]["draft_fact_budget_omitted"], 0);
        assert_eq!(draft["evidence_check"]["status"], "completed");
        assert!(
            draft["evidence_check"]["items"]
                .as_array()
                .unwrap()
                .iter()
                .all(|item| item["status"] != "unsupported"),
            "Local evidence checker found unsupported statements"
        );
    }
    assert!(!calls.is_empty(), "Missing native drafting requests");
    assert!(calls.iter().all(|row| {
        row["context_tokens"] == 65_536
            && !row["request"].to_string().contains("Supervised 200 people")
    }));
}
