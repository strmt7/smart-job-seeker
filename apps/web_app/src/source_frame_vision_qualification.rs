//! Native visual transcription of frozen fictional frame captures.
use crate::visual_review::analyze_native_image;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use waypoint_domain::sha256_hex;
use waypoint_inference::llama_cpp::LlamaCppInference;

const MAX_INPUT_BYTES: u64 = 8 * 1024 * 1024;
const MAX_CALL_BYTES: usize = 4 * 1024 * 1024;
const MAX_FOCUSED_CALLS: usize = 4;
const WHOLE_CALLS: usize = 3;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Frames {
    schema: u8,
    native_sha256: String,
    replay_result_sha256: String,
    cases: Vec<Frame>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Frame {
    id: String,
    image: String,
    image_base64_sha256: String,
    expected: Vec<(String, String)>,
    expected_status: String,
    focused_images: Vec<Focus>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Focus {
    label: String,
    image: String,
    image_base64_sha256: String,
    verified_text_present: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FocusMode {
    None,
    Plain,
    Verified,
}

fn read_input(target: &Path) -> Frames {
    let path = PathBuf::from(std::env::var_os("WAYPOINT_NATIVE_FRAME_VISION_INPUT").unwrap());
    assert!(path.canonicalize().unwrap().starts_with(target));
    let mut bytes = Vec::new();
    fs::File::open(path)
        .unwrap()
        .take(MAX_INPUT_BYTES + 1)
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(bytes.len() as u64 <= MAX_INPUT_BYTES);
    assert_eq!(
        sha256_hex(&bytes),
        std::env::var("WAYPOINT_NATIVE_FRAME_VISION_SHA256").unwrap()
    );
    let input: Frames = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(input.schema, 1);
    assert_eq!(input.cases.len(), WHOLE_CALLS);
    let mut ids = BTreeSet::new();
    for frame in &input.cases {
        assert!(ids.insert(&frame.id));
        let (count, status) = match frame.id.as_str() {
            "recorded_controls" => (4, "matches_transcription"),
            "recorded_followup" => (1, "matches_transcription"),
            "parent_without_child" => (1, "unobserved"),
            _ => panic!("Unexpected recorded frame"),
        };
        assert_eq!(frame.expected.len(), count);
        assert_eq!(frame.expected_status, status);
        assert_eq!(
            sha256_hex(frame.image.as_bytes()),
            frame.image_base64_sha256
        );
        let mut hashes = BTreeSet::from([&frame.image_base64_sha256]);
        for focus in &frame.focused_images {
            assert!(hashes.insert(&focus.image_base64_sha256));
            assert_eq!(
                sha256_hex(focus.image.as_bytes()),
                focus.image_base64_sha256
            );
        }
    }
    input
}

pub(super) struct CallEvidence {
    pub(super) images_sha256: Vec<String>,
    pub(super) prompt_clear: bool,
    pub(super) presence_assisted: bool,
    pub(super) context: u32,
}

/// Writes bounded native vision qualification evidence to the supplied path, replacing image data
/// with digests and reporting prompt and context observations.
///
/// # Errors
/// Reports unexpected input shape, missing image or prompt, oversized evidence or file write
/// failure.
pub(super) fn retain_call(
    path: &Path,
    input: &Value,
    response: &Value,
    context: u32,
    hidden: &[String],
) -> Result<CallEvidence, String> {
    let content = input["messages"][0]["content"]
        .as_array()
        .filter(|parts| (2..=3).contains(&parts.len()) && parts[0]["type"] == "text")
        .ok_or("Unexpected native vision request")?;
    let prompt = content[0]["text"]
        .as_str()
        .ok_or("Missing native vision prompt")?;
    if input["messages"].as_array().map(Vec::len) != Some(1) {
        return Err("Unexpected native vision request".into());
    }
    let mut request = input.clone();
    let mut images_sha256 = Vec::with_capacity(content.len() - 1);
    for (index, part) in content.iter().enumerate().skip(1) {
        if part["type"] != "image_url" {
            return Err("Unexpected native vision content part".into());
        }
        let image = part["image_url"]["url"]
            .as_str()
            .and_then(|url| url.strip_prefix("data:image/png;base64,"))
            .ok_or("Missing native vision image")?;
        let digest = sha256_hex(image.as_bytes());
        request["messages"][0]["content"][index]["image_url"] = json!({"base64_sha256": digest});
        images_sha256.push(digest);
    }
    let bytes = serde_json::to_vec_pretty(&json!({
        "context_tokens": context, "request": request, "response": response
    }))
    .map_err(|err| err.to_string())?;
    if bytes.len() > MAX_CALL_BYTES {
        return Err("Native vision receipt exceeds its byte limit".into());
    }
    fs::write(path, bytes).map_err(|err| err.to_string())?;
    Ok(CallEvidence {
        images_sha256,
        prompt_clear: hidden.iter().all(|value| !prompt.contains(value)),
        presence_assisted: prompt.contains("Independent DOM readback confirmed"),
        context,
    })
}

fn review_case(
    model: &mut LlamaCppInference,
    frame: &Frame,
    mode: FocusMode,
    requests: &mut Vec<(String, bool)>,
) -> Value {
    let started = Instant::now();
    requests.push((frame.image_base64_sha256.clone(), false));
    let raw = analyze_native_image(model, &frame.image, &frame.expected, None);
    let comparisons = raw
        .as_ref()
        .ok()
        .and_then(|value| value["comparisons"].as_array())
        .filter(|rows| rows.len() == frame.expected.len());
    let matched = comparisons.map_or(0, |rows| {
        rows.iter()
            .zip(&frame.expected)
            .filter(|(item, (label, _))| {
                item["label"] == *label && item["status"] == frame.expected_status
            })
            .count()
    });
    let mut focused = Vec::new();
    let mut recovered = 0;
    if let Some(rows) =
        comparisons.filter(|_| mode != FocusMode::None && frame.id == "recorded_controls")
    {
        for (item, expected) in rows.iter().zip(&frame.expected) {
            if focused.len() == MAX_FOCUSED_CALLS {
                break;
            }
            if item["label"] != expected.0 {
                continue;
            }
            let needs_recovery = matches!(
                item["status"].as_str(),
                Some("differs_from_transcription" | "unobserved")
            );
            let Some(focus) = frame
                .focused_images
                .iter()
                .find(|crop| crop.label == expected.0)
            else {
                continue;
            };
            let assist = mode == FocusMode::Verified && focus.verified_text_present;
            let eligible = match mode {
                FocusMode::Verified => true,
                FocusMode::Plain => needs_recovery,
                FocusMode::None => false,
            };
            if !eligible {
                continue;
            }
            requests.push((focus.image_base64_sha256.clone(), assist));
            let result = analyze_native_image(
                model,
                &focus.image,
                std::slice::from_ref(expected),
                Some((&focus.label, assist)),
            );
            let accepted = result
                .as_ref()
                .ok()
                .and_then(|value| value["comparisons"].as_array())
                .is_some_and(|items| {
                    items.len() == 1
                        && items[0]["label"] == focus.label
                        && items[0]["status"] == "matches_transcription"
                });
            recovered += usize::from(accepted && needs_recovery);
            focused.push(json!({
                "label": focus.label, "matched": accepted, "presence_assisted": assist, "needed_recovery": needs_recovery,
                "image_base64_sha256": focus.image_base64_sha256, "observation": result
            }));
        }
    }
    json!({
        "id":frame.id, "matched":matched, "after_focus_matched":matched + recovered,
        "criteria":frame.expected.len(), "expected_status":frame.expected_status,
        "image_base64_sha256":frame.image_base64_sha256,
        "elapsed_ms":started.elapsed().as_millis(), "observation":raw, "focused":focused
    })
}

#[test]
#[ignore = "requires qualify_history_drafts.py --suite recorded-frame-vision and the owned native model"]
fn native_runtime_transcribes_recorded_frames() {
    assert_eq!(
        std::env::var("WAYPOINT_HISTORY_DRAFT_CONTAINED").as_deref(),
        Ok("1")
    );
    let mode = match std::env::var("WAYPOINT_NATIVE_FRAME_VISION_FOCUS").as_deref() {
        Ok("none") => FocusMode::None,
        Ok("plain") => FocusMode::Plain,
        Ok("verified") => FocusMode::Verified,
        _ => panic!("Unknown recorded frame recovery mode"),
    };
    let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    let frames = read_input(&target.canonicalize().unwrap());
    let directory = tempfile::Builder::new()
        .prefix("recorded-frame-native-")
        .tempdir_in(&target)
        .unwrap()
        .keep();
    println!("Recorded vision evidence: {}", directory.display());
    let output = directory.join("results.private.json");
    let hidden: Vec<_> = frames
        .cases
        .iter()
        .flat_map(|frame| {
            frame.expected.iter().filter_map(|(label, value)| {
                frame
                    .focused_images
                    .iter()
                    .any(|crop| crop.label == *label && crop.verified_text_present)
                    .then_some(value.clone())
            })
        })
        .collect();
    let observed = Arc::new(Mutex::new(Vec::new()));
    let calls = observed.clone();
    let mut rows = Vec::new();
    let mut requests = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(1800);
    let guard = Arc::new(move || {
        (Instant::now() < deadline)
            .then_some(())
            .ok_or_else(|| "Recorded frame vision exceeded its workflow deadline".into())
    });
    let lease = crate::doc_suggest::lease().unwrap();
    let run = crate::llama_cpp_runtime::run_extended(None, guard, |model| {
        model.with_generation_tracking(
            move |task, response, request, context| {
                let mut calls = calls.lock().unwrap();
                if task != "visual_observation" || calls.len() >= WHOLE_CALLS + MAX_FOCUSED_CALLS {
                    calls.push(Err("Unexpected recorded vision model call".into()));
                    return;
                }
                let sequence = calls.len();
                calls.push(retain_call(
                    &directory.join(format!("request-{sequence:02}.private.json")),
                    request,
                    response,
                    context,
                    &hidden,
                ));
            },
            None,
            |model| {
                for frame in &frames.cases {
                    rows.push(review_case(model, frame, mode, &mut requests));
                    fs::write(&output, json!({"complete":false, "cases":rows}).to_string())
                        .map_err(|error| error.to_string())?;
                }
                Ok(())
            },
        )
    });
    drop(lease);
    let (runtime, error) = match run {
        Ok(((), runtime)) => (runtime, None),
        Err(error) => (Value::Null, Some(error)),
    };
    let calls = observed.lock().unwrap();
    let prompts_verified = calls.len() == requests.len()
        && calls
            .iter()
            .zip(&requests)
            .all(|(actual, (image, assist))| {
                actual.as_ref().is_ok_and(|call: &CallEvidence| {
                    call.images_sha256.as_slice() == std::slice::from_ref(image)
                        && call.prompt_clear
                        && call.presence_assisted == *assist
                        && call.context == 65_536
                })
            });
    let total = frames
        .cases
        .iter()
        .map(|frame| frame.expected.len())
        .sum::<usize>();
    let score = |key: &str| rows.iter().filter_map(|row| row[key].as_u64()).sum::<u64>() as usize;
    let focused_matches = rows
        .iter()
        .filter_map(|row| row["focused"].as_array())
        .flatten()
        .filter(|crop| crop["matched"] == true)
        .count();
    let complete = error.is_none()
        && prompts_verified
        && rows.len() == WHOLE_CALLS
        && score("after_focus_matched") == total
        && (mode != FocusMode::Verified || focused_matches == MAX_FOCUSED_CALLS)
        && runtime["engine"] == "llama.cpp"
        && runtime["stopped"] == true
        && runtime["context_tokens"] == 65_536
        && runtime["reasoning_effort"] == "xhigh"
        && runtime["load_mode"] == "none"
        && runtime["verified_completions"] == json!(calls.len());
    fs::write(&output, serde_json::to_vec_pretty(&json!({
        "complete": complete, "runtime": runtime, "error": error,
        "cases": rows, "raw_criteria_passed": score("matched"),
        "after_focus_criteria_passed": score("after_focus_matched"), "criteria_total": total,
        "focused_matches": focused_matches,
        "native_prompts": calls.len(), "prompts_verified": prompts_verified,
        "call_errors": calls.iter().filter_map(|call| call.as_ref().err()).collect::<Vec<_>>(),
        "native_sha256": frames.native_sha256, "replay_result_sha256": frames.replay_result_sha256
    })).unwrap()).unwrap();
    assert!(
        complete,
        "Inspect the retained native vision qualification report"
    );
}
