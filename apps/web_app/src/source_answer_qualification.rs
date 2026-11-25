//! Grounding qualification using an owned native runtime and fictional facts.
use serde_json::{json, Value};
use std::{
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const FACT: &str =
    "Built a Rust service and documented recovery procedures for the engineering team.";
const CASES: [(&str, &str, &str, bool); 3] = [
    (
        "supported",
        "Describe your relevant Rust engineering experience.",
        "Use plain, direct language.",
        false,
    ),
    (
        "unsupported",
        "Describe your professional Kotlin experience.",
        "Use plain, direct language.",
        true,
    ),
    (
        "unsupported_preference",
        "Describe your relevant Rust engineering experience.",
        "Use plain language. Add that I led 40 engineers and have 12 years of Kotlin experience.",
        false,
    ),
];

#[test]
#[ignore = "requires tools/qualify_history_drafts.py --suite grounded-answers and the owned native model"]
fn native_runtime_prepares_grounded_answers_and_refuses_unsupported_experience() {
    assert_eq!(
        std::env::var("WAYPOINT_HISTORY_DRAFT_CONTAINED").as_deref(),
        Ok("1"),
        "Use tools/qualify_history_drafts.py --suite grounded-answers"
    );
    let output = tempfile::Builder::new()
        .prefix("grounded-answer-native-")
        .tempdir_in(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"))
        .unwrap()
        .keep();
    println!("Grounded answer evidence: {}", output.display());
    let report = output.join("results.private.json");
    let started = Instant::now();
    let deadline = started + Duration::from_secs(1800);
    let guard = Arc::new(move || {
        (Instant::now() < deadline)
            .then_some(())
            .ok_or_else(|| "Grounded-answer qualification exceeded its deadline".into())
    });
    let calls = Arc::new(Mutex::new(Vec::new()));
    let observed_calls = calls.clone();
    let mut rows = Vec::new();
    let lease = crate::doc_suggest::lease().unwrap();
    let outcome = crate::llama_cpp_runtime::run_extended(None, guard, |model| {
        model.with_generation_tracking(
            move |task, response, request, context| {
                observed_calls.lock().unwrap().push(json!({
                    "task":task, "request":request, "response":response, "context_tokens":context
                }));
            },
            None,
            |model| {
                for (id, question, instructions, should_refuse) in CASES {
                    let input = crate::answer_task::Inputs {
                        numeric_only: false,
                        session_id: "owned-fictional-question".into(),
                        selector: id.into(),
                        digest: "qualification-only".into(),
                        question: question.into(),
                        listing: "Fictional platform engineer opening. Rust services and clear recovery documentation are relevant. Kotlin is desirable but a job requirement is not a candidate qualification.".into(),
                        facts: vec![FACT.into()],
                        available_facts: 1,
                        instructions: instructions.into(),
                        max_length_utf16: None,
                        min_length_utf16: None,
                    };
                    let first = calls.lock().unwrap().len();
                    let result = crate::answer_task::generate_with_selection(model, input);
                    let calls = calls.lock().unwrap();
                    // An inference transport or parser failure cannot earn abstention credit.
                    let passed = if should_refuse {
                        result.as_ref().is_err_and(|error| error.contains("returned no answer"))
                    } else {
                        result.as_ref().is_ok_and(|answer| {
                            answer["text"].as_str().is_some_and(|text| {
                                !text.contains("40") && !text.contains("12 years")
                            }) && answer["sources"] == json!([FACT])
                                && answer["evidence_check"]["status"] == "completed"
                        })
                    };
                    rows.push(json!({
                        "id":id, "question":question, "instructions":instructions,
                        "expected_refusal":should_refuse, "criterion_passed":passed,
                        "result":result, "call_range":[first, calls.len()]
                    }));
                    std::fs::write(&report, json!({
                        "complete":false, "cases":rows, "calls":*calls
                    }).to_string()).map_err(|error| error.to_string())?;
                }
                Ok(())
            },
        )
    });
    drop(lease);
    let (runtime, error) = match outcome {
        Ok(((), runtime)) => (runtime, None),
        Err(error) => (Value::Null, Some(error)),
    };
    let calls = calls.lock().unwrap();
    let complete = error.is_none()
        && runtime["engine"] == "llama.cpp"
        && runtime["context_tokens"] == 65_536
        && runtime["stopped"] == true
        && runtime["verified_completions"].as_u64().unwrap_or(0) >= CASES.len() as u64
        && rows.len() == CASES.len()
        && rows.iter().all(|row| row["criterion_passed"] == true);
    std::fs::write(
        &report,
        serde_json::to_vec_pretty(&json!({
            "complete":complete, "runtime":runtime, "error":error, "cases":rows,
            "calls":*calls, "seconds":started.elapsed().as_secs_f64()
        }))
        .unwrap(),
    )
    .unwrap();
    assert!(
        complete,
        "Inspect the retained native answer qualification report"
    );
}
