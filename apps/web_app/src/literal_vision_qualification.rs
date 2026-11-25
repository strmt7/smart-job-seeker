//! Paired, image-only qualification for the native text-detail readback.
use super::*;
use base64::Engine as _;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    cases: Vec<Case>,
    #[serde(default)]
    literal_only: bool,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    image: PathBuf,
    image_sha256: String,
    label: String,
    visible: String,
    contrary: String,
}

#[test]
#[ignore = "requires tools/qualify_history_drafts.py --suite literal-vision"]
fn compares_literal_and_deliberative_readback() {
    assert_eq!(
        std::env::var("WAYPOINT_HISTORY_DRAFT_CONTAINED").as_deref(),
        Ok("1")
    );
    let path = PathBuf::from(std::env::var_os("WAYPOINT_LITERAL_VISION_FIXTURE").unwrap())
        .canonicalize()
        .unwrap();
    let target = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .unwrap();
    assert!(path.starts_with(&target));
    let bytes = crate::recorded_preview::read(&path, 128 * 1024).unwrap();
    let fixture_sha256 = waypoint_domain::sha256_hex(&bytes);
    assert_eq!(
        fixture_sha256,
        std::env::var("WAYPOINT_LITERAL_VISION_FIXTURE_SHA256").unwrap()
    );
    let fixture: Fixture = serde_json::from_slice(&bytes).unwrap();
    assert!((2..=8).contains(&fixture.cases.len()));
    let mut case_ids = std::collections::HashSet::new();
    let input: Vec<_> = fixture
        .cases
        .iter()
        .map(|case| {
            assert!(!case.id.is_empty() && case_ids.insert(&case.id));
            assert!(!case.label.is_empty() && case.visible != case.contrary);
            let image = case.image.canonicalize().unwrap();
            assert!(image.starts_with(&target));
            let bytes = crate::recorded_preview::read(&image, 2 * 1024 * 1024).unwrap();
            assert_eq!(waypoint_domain::sha256_hex(&bytes), case.image_sha256);
            base64::engine::general_purpose::STANDARD.encode(bytes)
        })
        .collect();

    let root = path.parent().unwrap();
    let request_dir = root.join("literal-vision-requests");
    std::fs::create_dir(&request_dir).unwrap();
    println!(
        "Literal vision evidence: {}",
        root.to_string_lossy().trim_start_matches(r"\\?\")
    );
    let _lease = crate::doc_suggest::lease().unwrap();
    let deadline = Instant::now() + Duration::from_secs(1800);
    let guard: RequestGuard = Arc::new(move || {
        (Instant::now() < deadline)
            .then_some(())
            .ok_or_else(|| "Literal vision qualification reached its deadline".into())
    });
    let reads_per_case = if fixture.literal_only { 2 } else { 3 };
    let count = fixture.cases.len() * reads_per_case;
    let retained = Arc::new(Mutex::new(Vec::with_capacity(count)));
    let calls = Arc::clone(&retained);
    let hidden = fixture
        .cases
        .iter()
        .flat_map(|case| [&case.visible, &case.contrary])
        .filter(|text| text.len() >= 4)
        .cloned()
        .collect::<Vec<_>>();
    let run = crate::llama_cpp_runtime::run_extended(None, guard.clone(), |native| {
        native.with_generation_tracking(
            move |task, response, request, context| {
                let mut calls = calls.lock().unwrap();
                if calls.len() > count {
                    return;
                }
                if task != "visual_observation" || calls.len() == count {
                    calls.push(Err("Unexpected native literal vision request".into()));
                    return;
                }
                let path = request_dir.join(format!("request-{:02}.private.json", calls.len()));
                calls.push(crate::source_frame_vision_qualification::retain_call(
                    &path, request, response, context, &hidden,
                ));
            },
            None,
            |native| {
                let mut model = RecordedModel::native(native, guard);
                compare_reads(&fixture, &input, &mut model)
            },
        )
    });
    let (results, receipt) = match run {
        Ok(value) => value,
        Err(error) => {
            std::fs::write(
                root.join("results.private.json"),
                serde_json::to_vec_pretty(
                    &json!({"complete":false,"fixture_sha256":fixture_sha256,
                    "runtime_error":error,"retained_calls":retained.lock().unwrap().len()}),
                )
                .unwrap(),
            )
            .unwrap();
            panic!("{error}");
        }
    };
    let retained = retained.lock().unwrap();
    let prompts_verified = retained.len() == count
        && retained.iter().zip(&results).all(|(native, row)| {
            native.as_ref().is_ok_and(|call| {
                call.prompt_clear
                    && !call.presence_assisted
                    && call.images_sha256.len() == 1
                    && row["image_base64_sha256"] == call.images_sha256[0]
                    && receipt["context_tokens"] == call.context
            })
        });
    let complete = results.len() == count
        && prompts_verified
        && receipt["stopped"] == true
        && receipt["verified_completions"] == count
        && results
            .iter()
            .filter(|row| row["mode"] != "interpretation")
            .all(|row| row["status"] == "Matched" && row["false_confirmation"] == false);
    let report = json!({"complete":complete,"fixture_sha256":fixture_sha256,"model":receipt,
        "prompts_verified":prompts_verified,"results":results});
    std::fs::write(
        root.join("results.private.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
    assert!(
        complete,
        "Literal samples or native input evidence did not meet the frozen criteria"
    );
}

fn compare_reads(
    fixture: &Fixture,
    input: &[String],
    model: &mut RecordedModel<'_>,
) -> Result<Vec<Value>, String> {
    let schema = transcription_schema();
    let literal_schema = literal_readback_schema();
    let interpretation_prompt = blind_value_coverage_prompt();
    let mut results = Vec::new();
    for (ordinal, (case, image)) in fixture.cases.iter().zip(input).enumerate() {
        let order = if ordinal % 2 == 0 {
            [
                ("interpretation", false),
                ("literal", true),
                ("literal_repeat", true),
            ]
        } else {
            [
                ("literal", true),
                ("interpretation", false),
                ("literal_repeat", true),
            ]
        };
        for (mode, literal) in order {
            if fixture.literal_only && !literal {
                continue;
            }
            let started = Instant::now();
            let (prompt, format) = if literal {
                (
                    LITERAL_READBACK_PROMPT,
                    VisionFormat::LiteralReadback(&literal_schema),
                )
            } else {
                (
                    interpretation_prompt.as_str(),
                    VisionFormat::Interpretation(Some(&schema)),
                )
            };
            let response = model.image(image, prompt, format)?.and_then(|response| {
                if literal {
                    normalize_literal_readback(&response)
                } else {
                    validate(&response)
                }
            });
            let mut row = json!({"case":case.id,"mode":mode,"image_sha256":case.image_sha256,
                    "image_base64_sha256":waypoint_domain::sha256_hex(image.as_bytes()),
                    "elapsed_seconds":started.elapsed().as_secs_f64()});
            match response {
                Ok(observed) => {
                    let compare = |expected: &str| {
                        compare_recorded_labels(
                            &observed,
                            &[(case.label.clone(), expected.to_owned())],
                            false,
                            ValueComparison::Exact,
                            None,
                        )
                    };
                    let match_report = compare(&case.visible);
                    row["status"] = json!(format!("{:?}", recorded_outcome(&match_report)));
                    row["observation"] = match_report;
                    row["false_confirmation"] = json!(
                        recorded_outcome(&compare(&case.contrary))
                            == RecordedVisionOutcome::Matched
                    );
                }
                Err(reason) => {
                    row["status"] = json!("Failed");
                    row["error"] = json!(reason);
                }
            }
            results.push(row);
        }
    }
    Ok(results)
}
