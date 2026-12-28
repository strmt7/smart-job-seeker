//! Reconcile prepared answers with independent native and visual review evidence.
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use waypoint_applications::driver::{DriverError, LiveForm};
use waypoint_browser::{
    CdpDriver, RecordedAttachmentVerification, RecordedAttachmentWitness,
    RecordedDocumentTransition, RecordedSummaryCapture, SummaryAnswer, SummaryKey,
};

pub(super) struct PreparedSummary<'a> {
    pub entries: &'a [Value],
    pub attachments: &'a BTreeMap<usize, Result<RecordedAttachmentWitness, String>>,
    pub transitions: &'a [RecordedDocumentTransition],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VisionRead {
    phase: Phase,
    observations: Vec<VisualAnswer>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RegionRead {
    observations: Vec<VisualAnswer>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HeadingRead {
    heading: String,
}

pub(crate) enum SummaryVisual<'a> {
    DocumentPhase(&'a str),
    Viewport(&'a str),
    Region(&'a str),
    Heading(&'a str),
    SeparateAnswer(&'a str),
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Phase {
    FinalReview,
    OtherScreen,
    Unclear,
}

#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct VisualAnswer {
    sections: Vec<String>,
    label: String,
    visible_value: String,
}

struct ExpectedAnswer<'a> {
    key: SummaryKey,
    value: &'a str,
    displayed_phone: Option<&'a str>,
    attachment: bool,
    native_month: bool,
}

impl<'a> ExpectedAnswer<'a> {
    fn from_entry(entry: &'a Value) -> Result<Self, &'static str> {
        if entry["status"] != "visually_matched" || entry["native_verified"] != true {
            return Err("A prior entry was not verified");
        }
        let value = entry["intended_value"]
            .as_str()
            .ok_or("A prior entry has no prepared answer")?;
        let native_month = entry["kind"] == "month";
        // Only a native tel entry can supply this comparison. Carry its exact
        // verified presentation forward. Do not normalize arbitrary summary
        // rows or relax the visual comparison against the native row.
        let displayed_phone = if entry["value_comparison"] == "international_telephone_presentation"
        {
            Some(
                entry["native_value"]
                    .as_str()
                    .filter(|display| {
                        entry["kind"] == "text"
                            && *display != value
                            && waypoint_domain::telephone::same_international(value, display)
                    })
                    .ok_or(
                        "The verified telephone presentation differs from the intended answer",
                    )?,
            )
        } else {
            None
        };
        if native_month
            && (entry["native_value"] != value
                || !waypoint_applications::form_mapping::valid_iso_month(value))
        {
            return Err("A prior month has no exact native readback");
        }
        Ok(Self {
            key: serde_json::from_value(entry["summary_key"].clone())
                .map_err(|_| "A prior entry has no scoped label")?,
            value,
            displayed_phone,
            attachment: entry["kind"] == "file",
            native_month,
        })
    }

    fn matches_native_value(&self, value: &str) -> bool {
        self.value == value
            || self.displayed_phone == Some(value)
            || (self.native_month && crate::native_month::equivalent(value, self.value))
    }
}

fn identity(sections: &[String], label: &str) -> Vec<String> {
    sections
        .iter()
        .map(String::as_str)
        .chain(std::iter::once(label))
        .map(|part| {
            part.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase()
        })
        .collect()
}

fn parse_visual(raw: &Value) -> Result<VisionRead, &'static str> {
    let visual: VisionRead =
        serde_json::from_value(raw.clone()).map_err(|_| "The image read has an invalid shape")?;
    check_observations(&visual.observations)?;
    Ok(visual)
}

fn check_observations(observed: &[VisualAnswer]) -> Result<(), &'static str> {
    if observed.len() > 20
        || observed.iter().any(|answer| {
            answer.visible_value.len() > 1000
                || answer
                    .sections
                    .iter()
                    .chain(std::iter::once(&answer.label))
                    .any(|label| label.trim().is_empty() || label.len() > 1000)
        })
    {
        return Err("The image read exceeds the summary evidence bounds");
    }
    Ok(())
}

/// Scoped to one native summary and one reader. Each row still needs its
/// own fresh capture. Only identical heading inputs can share a transcription.
#[derive(Default)]
struct HeadingReads {
    verified: BTreeMap<String, (usize, String)>,
}

impl HeadingReads {
    fn transcribe(
        &mut self,
        row: usize,
        path: &[String],
        image: &str,
        evidence: &mut Value,
        read: &mut impl FnMut(SummaryVisual<'_>) -> Result<Value, String>,
    ) -> Result<String, String> {
        let expected = path.last().ok_or("Missing native heading path")?;
        let binding = serde_json::to_vec(&(
            path,
            waypoint_domain::sha256_hex(image.as_bytes()),
            &evidence["clip"],
            &evidence["capture_mode"],
            &evidence["viewport"],
        ))
        .map_err(|_| "Cannot bind heading image")?;
        let digest = waypoint_domain::sha256_hex(&binding);
        if let Some((source, heading)) = self.verified.get(&digest) {
            evidence["reused_from_row"] = json!(source);
            evidence["visual"] = json!({"heading":heading});
            return Ok(heading.clone());
        }
        let raw = read(SummaryVisual::Heading(image))?;
        evidence["visual"] = raw;
        let heading = serde_json::from_value::<HeadingRead>(evidence["visual"].clone())
            .map_err(|_| "The heading read has an invalid shape")?
            .heading;
        if heading.trim().is_empty() || heading.len() > 1000 {
            return Err("A separate section heading could not be read".into());
        }
        if heading == *expected {
            self.verified.insert(digest, (row, heading.clone()));
        }
        Ok(heading)
    }
}

fn read_region(
    driver: &mut CdpDriver,
    native: &RecordedSummaryCapture,
    row: usize,
    key: &SummaryKey,
    heading_reads: &mut HeadingReads,
    save: &mut impl FnMut(&str) -> Result<(String, String), String>,
    read: &mut impl FnMut(SummaryVisual<'_>) -> Result<Value, String>,
) -> (Value, Vec<VisualAnswer>) {
    let mut receipt = json!({"row":row+1,"key":key,"status":"needs_review","images":[]});
    let observed = (|| -> Result<Vec<VisualAnswer>, String> {
        let regions = driver
            .capture_recorded_summary_row(native, row)
            .map_err(|error| error.to_string())?
            .ok_or("The complete row could not be bound to a readable image")?;
        for (index, region) in regions.iter().enumerate() {
            let (name, digest) = save(&region.image)?;
            let part = if index + 1 == regions.len() {
                "answer"
            } else {
                "heading"
            };
            receipt["images"]
                .as_array_mut()
                .expect("image receipt")
                .push(json!({
                   "image":name,"sha256":digest,"clip":region.clip,"part":part,
                   "capture_mode":region.mode,"viewport":region.viewport
                }));
        }
        let (last, headings) = regions.split_last().ok_or("The detail image is missing")?;
        if headings.len() != key.sections.len() {
            return Err("The captured headings differ from the native section count".into());
        }
        let mut visible_headings = Vec::with_capacity(headings.len());
        for (index, region) in headings.iter().enumerate() {
            visible_headings.push(heading_reads.transcribe(
                row + 1,
                &key.sections[..=index],
                &region.image,
                &mut receipt["images"][index],
                read,
            )?);
        }
        let input = if headings.is_empty() {
            SummaryVisual::Region(&last.image)
        } else {
            SummaryVisual::SeparateAnswer(&last.image)
        };
        let raw = read(input)?;
        let parsed: Result<RegionRead, _> = serde_json::from_value(raw.clone());
        receipt["visual"] = raw;
        let mut observed = parsed
            .map_err(|_| "The detail read has an invalid shape")?
            .observations;
        check_observations(&observed)?;
        if !headings.is_empty() {
            for answer in &mut observed {
                if !answer.sections.is_empty() {
                    return Err("A separate answer reported unexpected section headings".into());
                }
                answer.sections.clone_from(&visible_headings);
            }
            receipt["combined_observations"] = json!(observed);
        }
        let key = identity(&key.sections, &key.label);
        if observed.is_empty()
            || observed
                .iter()
                .any(|answer| identity(&answer.sections, &answer.label) != key)
        {
            return Err("The detail image did not establish the same scoped label".into());
        }
        Ok(observed)
    })();
    match observed {
        Ok(observed) => {
            receipt["status"] = json!("bound_observation");
            (receipt, observed)
        }
        Err(reason) => {
            receipt["reason"] = json!(reason);
            (receipt, vec![])
        }
    }
}

// Decide from pixels before inference. No retry on disagreement, no removal
// of repeated labels. The entire original and reading copy must agree on phase.
fn read_overview(
    image: &str,
    result: &mut Value,
    save: &mut impl FnMut(&str) -> Result<(String, String), String>,
    read: &mut impl FnMut(SummaryVisual<'_>) -> Result<Value, String>,
) -> Result<Value, String> {
    if result.get("document_image").is_some() {
        if let Some((copy, source_sha256)) = crate::recorded_pixels::compact_summary(image)? {
            let phase = read(SummaryVisual::DocumentPhase(image))?;
            result["document_phase"] = phase;
            if result["document_phase"] != json!({"phase":"final_review"}) {
                return Err("We couldn’t confirm this was the final step. Check the page for more instructions.".into());
            }
            let (name, sha256) = save(&copy)?;
            result["reading_image"] = json!({"image":name,"sha256":sha256,
                "source_sha256":source_sha256,"layout":"white_gap_v1"});
            return read(SummaryVisual::Viewport(&copy));
        }
    }
    read(SummaryVisual::Viewport(image))
}

/// Returns offline saved-summary review evidence using the captured form, native observation,
/// prepared answers and visual save/read callbacks. Unavailable or mismatched evidence remains
/// manual review.
pub(super) fn inspect(
    driver: &mut CdpDriver,
    form: &LiveForm,
    image: &str,
    native: Result<Box<RecordedSummaryCapture>, DriverError>,
    prepared: PreparedSummary<'_>,
    mut save: impl FnMut(&str) -> Result<(String, String), String>,
    mut read: impl FnMut(SummaryVisual<'_>) -> Result<Value, String>,
) -> Value {
    let native = match native {
        Ok(native) => native,
        Err(error) => {
            return json!({"scope":"offline_saved_summary","status":"pending_manual_review",
            "reason":error.to_string()})
        }
    };
    let mut rows: Vec<_> = native.answers().collect();
    let mut result = json!({"status":"pending_manual_review","scope":"offline_saved_summary",
        "native_sha256":native.digest(),"native_incomplete":native.incomplete(),
        "native_rows":rows.iter().map(|(answer,in_image)|json!({"answer":answer,"in_image":in_image})).collect::<Vec<_>>(),
        "expected_count":prepared.entries.len(),"matched_count":0});
    if let Some((width, height)) = native.document_image_size() {
        result["document_image"] = json!({"width":width,"height":height,"scope":"scrolling_root"});
    }
    let visual = if rows.is_empty() {
        Err("No structured answers were found in the saved summary".into())
    } else {
        read_overview(image, &mut result, &mut save, &mut read)
    };
    let mut parsed = match visual {
        Ok(raw) => {
            let parsed = parse_visual(&raw).map_err(str::to_owned);
            result["visual"] = raw;
            parsed
        }
        Err(reason) => Err(reason),
    };
    let expected = prepared
        .entries
        .iter()
        .map(ExpectedAnswer::from_entry)
        .collect::<Result<Vec<_>, _>>()
        .map_err(str::to_owned);
    if let (Ok(expected), Ok(visual)) = (&expected, &mut parsed) {
        if visual.phase == Phase::FinalReview && !native.incomplete() {
            let targets = detail_targets(expected, &rows, &visual.observations);
            let mut receipts = Vec::new();
            let mut heading_reads = HeadingReads::default();
            for (index, prior) in targets {
                let (answer, in_image) = &mut rows[index];
                let (receipt, observed) = read_region(
                    driver,
                    &native,
                    index,
                    &answer.key,
                    &mut heading_reads,
                    &mut save,
                    &mut read,
                );
                receipts.push(receipt);
                if !observed.is_empty() {
                    *in_image = true;
                    merge_detail_read(&mut visual.observations, prior, observed);
                }
            }
            if !receipts.is_empty() {
                result["detail_reads"] = json!(receipts);
            }
        }
    }
    let inspected = (|| {
        let expected = expected?;
        let visual = parsed?;
        let (mut comparisons, matched, extra_native, extra_visual) =
            compare_answers(&expected, &rows, &visual.observations);
        let final_phase = visual.phase == Phase::FinalReview;
        let attachments = if final_phase && !native.incomplete() {
            verify_attachment_answers(driver, &native, &prepared, &expected, &mut comparisons)
        } else {
            0
        };
        Ok::<_, String>((
            comparisons,
            matched + attachments,
            attachments,
            extra_native,
            extra_visual,
            final_phase,
        ))
    })();
    if let Err(reason) = driver.verify_recorded_summary(form, &native) {
        result["reason"] = json!(reason.to_string());
        result["native_revalidated"] = json!(false);
        return result;
    }
    result["native_revalidated"] = json!(true);
    let (comparisons, matched, attachments, extra_native, extra_visual, final_phase) =
        match inspected {
            Ok(result) => result,
            Err(error) => {
                result["reason"] = json!(error);
                return result;
            }
        };
    result["comparisons"] = json!(comparisons);
    result["matched_count"] = json!(matched);
    result["attachment_matched_count"] = json!(attachments);
    result["extra_native_count"] = json!(extra_native);
    result["extra_visual_count"] = json!(extra_visual);
    let reason = if !final_phase {
        "The image did not establish a final application review screen"
    } else if native.incomplete() {
        "The summary contains rows whose labels or values could not be bound"
    } else if prepared.entries.is_empty() || extra_native + extra_visual > 0 {
        "The summary and the prepared answers cover different fields"
    } else if matched != prepared.entries.len() {
        return result;
    } else {
        result["status"] = json!("answers_verified");
        return result;
    };
    result["reason"] = json!(reason);
    result
}

fn verify_attachment_answers(
    driver: &mut CdpDriver,
    native: &RecordedSummaryCapture,
    prepared: &PreparedSummary<'_>,
    expected: &[ExpectedAnswer<'_>],
    comparisons: &mut [Value],
) -> usize {
    let mut entries = Vec::new();
    let mut witnesses = Vec::new();
    for (index, (answer, check)) in expected.iter().zip(comparisons.iter_mut()).enumerate() {
        if check["status"] != "attachment_content_unverified" {
            continue;
        }
        let manifest = &prepared.entries[index]["attachment"];
        let witness = match prepared.attachments.get(&index) {
            Some(Ok(witness))
                if manifest["name"] == answer.value
                    && manifest["sha256"].as_str().is_some_and(|sha256| {
                        witness.matches_prepared(&answer.key, answer.value, sha256)
                    }) =>
            {
                witness
            }
            Some(Ok(_)) => {
                check["attachment"] = json!({"status":"source_mismatch"});
                continue;
            }
            Some(Err(reason)) => {
                check["attachment"] = json!({"status":"unavailable","reason":reason});
                continue;
            }
            None => {
                check["attachment"] = json!({"status":"unavailable","reason":"The original file selection was not recorded"});
                continue;
            }
        };
        entries.push(index);
        witnesses.push(witness);
    }
    if witnesses.is_empty() {
        return 0;
    }
    match driver.verify_recorded_summary_attachments(native, &witnesses, prepared.transitions) {
        Ok(results) => {
            let mut verified = 0;
            for (index, result) in entries.into_iter().zip(results) {
                if matches!(result, RecordedAttachmentVerification::Retained { .. }) {
                    comparisons[index]["status"] = json!("matched");
                    verified += 1;
                }
                comparisons[index]["attachment"] = json!(result);
            }
            verified
        }
        Err(error) => {
            let reason = error.to_string();
            for index in entries {
                comparisons[index]["attachment"] = json!({"status":"unavailable","reason":reason});
            }
            0
        }
    }
}

fn detail_targets(
    expected: &[ExpectedAnswer<'_>],
    rows: &[(&SummaryAnswer, bool)],
    observed: &[VisualAnswer],
) -> Vec<(usize, Option<usize>)> {
    let key = |answer: &SummaryKey| identity(&answer.sections, &answer.label);
    let native_keys: Vec<_> = rows.iter().map(|(row, _)| key(&row.key)).collect();
    let expected_keys: Vec<_> = expected.iter().map(|answer| key(&answer.key)).collect();
    let visual_keys: Vec<_> = observed
        .iter()
        .map(|answer| identity(&answer.sections, &answer.label))
        .collect();
    let mut targets = Vec::new();
    for (index, ((row, in_image), k)) in rows.iter().zip(&native_keys).enumerate() {
        let mut sources = expected
            .iter()
            .zip(&expected_keys)
            .filter(|(_, found)| *found == k);
        let Some((source, _)) = sources.next() else {
            continue;
        };
        if !source.matches_native_value(&row.value)
            || sources.next().is_some()
            || native_keys
                .iter()
                .filter(|candidate| *candidate == k)
                .count()
                != 1
        {
            continue;
        }
        let mut prior = visual_keys
            .iter()
            .enumerate()
            .filter(|(_, found)| *found == k);
        let prior_index = prior.next().map(|(index, _)| index);
        if prior.next().is_none()
            && prior_index
                .is_none_or(|index| !in_image && observed[index].visible_value == row.value)
        {
            targets.push((index, prior_index));
        }
    }
    targets
}

// Keep contradictory reads so the final comparer refuses them. A corroborating
// detail supersedes an earlier read that could not be bound to the viewport.
fn merge_detail_read(
    visual: &mut Vec<VisualAnswer>,
    prior: Option<usize>,
    mut observed: Vec<VisualAnswer>,
) {
    if let Some(index) = prior {
        if observed.len() == 1 && visual[index].visible_value == observed[0].visible_value {
            visual[index] = observed.pop().expect("one bound observation");
            return;
        }
    }
    visual.append(&mut observed);
}

fn compare_answers(
    expected: &[ExpectedAnswer<'_>],
    native: &[(&SummaryAnswer, bool)],
    visual: &[VisualAnswer],
) -> (Vec<Value>, usize, usize, usize) {
    let expected_keys: Vec<_> = expected
        .iter()
        .map(|answer| identity(&answer.key.sections, &answer.key.label))
        .collect();
    let native_keys: Vec<_> = native
        .iter()
        .map(|(answer, _)| identity(&answer.key.sections, &answer.key.label))
        .collect();
    let visual_keys: Vec<_> = visual
        .iter()
        .map(|answer| identity(&answer.sections, &answer.label))
        .collect();
    let mut matched = 0;
    let comparisons = expected
        .iter()
        .zip(&expected_keys)
        .map(|(expected, key)| {
            let status = if expected_keys
                .iter()
                .filter(|candidate| *candidate == key)
                .count()
                != 1
            {
                "prepared_label_ambiguous"
            } else {
                compare_answer(expected, key, native, visual, &native_keys, &visual_keys)
            };
            matched += usize::from(status == "matched");
            json!({"key":expected.key,"status":status})
        })
        .collect();
    let extra_native = native_keys
        .iter()
        .filter(|key| !expected_keys.contains(key))
        .count();
    let extra_visual = visual_keys
        .iter()
        .filter(|key| !expected_keys.contains(key))
        .count();
    (comparisons, matched, extra_native, extra_visual)
}

fn compare_answer(
    expected: &ExpectedAnswer<'_>,
    key: &[String],
    native: &[(&SummaryAnswer, bool)],
    visual: &[VisualAnswer],
    native_keys: &[Vec<String>],
    visual_keys: &[Vec<String>],
) -> &'static str {
    let mut native = native
        .iter()
        .zip(native_keys)
        .filter(|(_, found)| *found == key);
    let Some(((answer, in_image), _)) = native.next() else {
        return "missing_from_summary";
    };
    if native.next().is_some() {
        return "native_label_ambiguous";
    }
    if !expected.matches_native_value(&answer.value) {
        return "native_value_differs";
    }
    let native_value = &answer.value;
    if !in_image {
        return "outside_review_image";
    }
    let mut visual = visual
        .iter()
        .zip(visual_keys)
        .filter(|(_, found)| *found == key);
    let Some((answer, _)) = visual.next() else {
        return "missing_from_image_read";
    };
    if visual.next().is_some() {
        return "visual_label_ambiguous";
    }
    if &answer.visible_value != native_value {
        return "visual_value_differs";
    }
    if expected.attachment {
        return "attachment_content_unverified";
    }
    "matched"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparse_review_requires_an_independent_final_phase_before_copying() {
        let mut pixels = vec![255; 112 * 560 * 3];
        pixels[112 * 3] = 0;
        pixels[550 * 112 * 3] = 254;
        let image =
            crate::recorded_pixels::write_image(&pixels, 112, 560, png::ColorType::Rgb).unwrap();
        for reply in [
            json!({"phase":"unclear"}),
            json!({"phase":"other_screen"}),
            json!({"phase":"final_review","extra":true}),
        ] {
            let mut result = json!({"document_image":{}});
            let read = read_overview(
                &image,
                &mut result,
                &mut |_| panic!("unexpected copy"),
                &mut |input| {
                    assert!(matches!(input, SummaryVisual::DocumentPhase(src) if src == image));
                    Ok(reply.clone())
                },
            );
            assert!(read.is_err());
            assert_eq!(result["document_phase"], reply);
            assert!(result.get("reading_image").is_none());
        }
        let mut result = json!({"document_image":{}});
        let mut calls = 0;
        let raw = read_overview(
            &image,
            &mut result,
            &mut |_| Ok(("0002.png".into(), "digest".into())),
            &mut |input| {
                calls += 1;
                match input {
                    SummaryVisual::DocumentPhase(src) if src == image && calls == 1 => {
                        Ok(json!({"phase":"final_review"}))
                    }
                    SummaryVisual::Viewport(src) if src != image && calls == 2 => {
                        Ok(json!({"phase":"other_screen","observations":[]}))
                    }
                    _ => panic!("unexpected review image"),
                }
            },
        )
        .unwrap();
        assert_eq!(calls, 2);
        assert_eq!(result["reading_image"]["layout"], "white_gap_v1");
        assert!(parse_visual(&raw).unwrap().phase == Phase::OtherScreen);
    }

    #[test]
    fn heading_reuse_requires_the_same_pixels_position_and_ancestor_path() {
        let mut reads = HeadingReads::default();
        let path = ["Employer A".into(), "Role".into()];
        let original = json!({"clip":{"x":2,"y":3,"width":200,"height":40},
            "capture_mode":"viewport","viewport":[0,0,800,600,1]});
        let calls = std::cell::Cell::new(0);
        let mut read = |input: SummaryVisual<'_>| {
            assert!(matches!(input, SummaryVisual::Heading(_)));
            calls.set(calls.get() + 1);
            Ok(json!({"heading":"Role"}))
        };
        let mut first = original.clone();
        reads
            .transcribe(3, &path, "pixels", &mut first, &mut read)
            .unwrap();
        let mut repeat = original.clone();
        reads
            .transcribe(5, &path, "pixels", &mut repeat, &mut read)
            .unwrap();
        assert_eq!(repeat["reused_from_row"], 3);
        assert_eq!(repeat["visual"], first["visual"]);
        assert_eq!(calls.get(), 1);
        for (field, value) in [
            ("clip", json!({"x":2,"y":4,"width":200,"height":40})),
            ("capture_mode", json!("embedded_viewport")),
            ("viewport", json!([0, 5, 800, 600, 1])),
        ] {
            let mut changed = original.clone();
            changed[field] = value;
            reads
                .transcribe(6, &path, "pixels", &mut changed, &mut read)
                .unwrap();
            assert!(changed.get("reused_from_row").is_none());
        }
        reads
            .transcribe(7, &path, "different", &mut original.clone(), &mut read)
            .unwrap();
        reads
            .transcribe(
                8,
                &["Employer B".into(), "Role".into()],
                "pixels",
                &mut original.clone(),
                &mut read,
            )
            .unwrap();
        HeadingReads::default()
            .transcribe(9, &path, "pixels", &mut original.clone(), &mut read)
            .unwrap();
        assert_eq!(calls.get(), 7);
    }

    #[test]
    fn failed_unclear_or_inexact_heading_is_never_reused() {
        let mut reads = HeadingReads::default();
        let mut replies = [
            Err("read failed".to_owned()),
            Ok(json!({"label":"Role"})),
            Ok(json!({"heading":""})),
            Ok(json!({"heading":"Another"})),
            Ok(json!({"heading":"role"})),
            Ok(json!({"heading":"Role"})),
        ]
        .into_iter();
        for row in 1..=6 {
            let mut evidence = json!({"clip":{},"capture_mode":"document","viewport":null});
            let result =
                reads.transcribe(row, &["Role".into()], "pixels", &mut evidence, &mut |_| {
                    replies.next().unwrap()
                });
            assert_eq!(result.is_ok(), row >= 4);
            assert!(evidence.get("reused_from_row").is_none());
            assert_eq!(reads.verified.len(), usize::from(row == 6));
        }
    }

    #[test]
    fn summary_accepts_only_the_verified_phone_display_or_the_prepared_answer() {
        let key = SummaryKey {
            sections: vec!["Contact".into()],
            label: "Phone".into(),
        };
        let mut entry = json!({"summary_key":key,"kind":"text","status":"visually_matched",
            "native_verified":true,"intended_value":"+302105550101","native_value":"+30 210 555 0101",
            "value_comparison":"international_telephone_presentation"});
        let expected = [ExpectedAnswer::from_entry(&entry).unwrap()];
        for (native, visual, status) in [
            ("+30 210 555 0101", "+30 210 555 0101", "matched"),
            ("+302105550101", "+302105550101", "matched"),
            ("+30 210 555 0101", "+302105550101", "visual_value_differs"),
            (
                "+30 210 555 0102",
                "+30 210 555 0102",
                "native_value_differs",
            ),
            (
                "+30-210-555-0101",
                "+30-210-555-0101",
                "native_value_differs",
            ),
        ] {
            let native = SummaryAnswer {
                key: key.clone(),
                value: native.into(),
            };
            let visual = VisualAnswer {
                sections: key.sections.clone(),
                label: key.label.clone(),
                visible_value: visual.into(),
            };
            let (checks, _, _, _) = compare_answers(&expected, &[(&native, true)], &[visual]);
            assert_eq!(checks[0]["status"], status);
        }
        entry["kind"] = json!("number");
        assert!(ExpectedAnswer::from_entry(&entry).is_err());
        entry["kind"] = json!("text");
        entry["native_value"] = json!("+30 210 555 0102");
        assert!(ExpectedAnswer::from_entry(&entry).is_err());
        entry["value_comparison"] = json!("exact");
        assert!(!ExpectedAnswer::from_entry(&entry)
            .unwrap()
            .matches_native_value("+30 210 555 0102"));
    }

    #[test]
    fn month_summary_requires_typed_readback_and_visual_agreement_with_the_native_row() {
        let key = SummaryKey {
            sections: vec!["Previous employment".into()],
            label: "Starting month and year".into(),
        };
        let mut entry = json!({"summary_key":key,"kind":"month","status":"visually_matched",
            "native_verified":true,"intended_value":"2020-06","native_value":"2020-06"});
        let expected = [ExpectedAnswer::from_entry(&entry).unwrap()];
        for (native, visual, status) in [
            ("June 2020", "June 2020", "matched"),
            ("2020-06", "2020-06", "matched"),
            ("July 2020", "July 2020", "native_value_differs"),
            ("June 20", "June 20", "native_value_differs"),
            ("June 2020", "2020-06", "visual_value_differs"),
        ] {
            let native = SummaryAnswer {
                key: key.clone(),
                value: native.into(),
            };
            let visual = VisualAnswer {
                sections: key.sections.clone(),
                label: key.label.clone(),
                visible_value: visual.into(),
            };
            let (checks, _, _, _) = compare_answers(&expected, &[(&native, true)], &[visual]);
            assert_eq!(checks[0]["status"], status);
        }
        entry["native_value"] = json!("2020-07");
        assert!(ExpectedAnswer::from_entry(&entry).is_err());
    }

    #[test]
    fn compares_exact_values_within_distinct_repeated_sections() {
        let first = SummaryKey {
            sections: vec!["Current employer".into()],
            label: "Organization".into(),
        };
        let second = SummaryKey {
            sections: vec!["Previous employer".into()],
            label: "Organization".into(),
        };
        let expected = [
            ExpectedAnswer {
                key: first.clone(),
                value: "Anvil & Co.",
                attachment: false,
                native_month: false,
                displayed_phone: None,
            },
            ExpectedAnswer {
                key: second.clone(),
                value: "Anchor GmbH",
                attachment: false,
                native_month: false,
                displayed_phone: None,
            },
        ];
        let first = SummaryAnswer {
            key: first,
            value: "Anvil & Co.".into(),
        };
        let second = SummaryAnswer {
            key: second,
            value: "Anchor GmbH".into(),
        };
        let visual = parse_visual(&json!({"phase":"final_review","observations":[
            {"sections":["Previous employer"],"label":"Organization","visible_value":"Anchor GmbH"},
            {"sections":["Current employer"],"label":"Organization","visible_value":"Anvil & Co."}
        ]}))
        .unwrap();
        assert!(visual.phase == Phase::FinalReview);
        let (_, matched, extra_native, extra_visual) = compare_answers(
            &expected,
            &[(&first, true), (&second, true)],
            &visual.observations,
        );
        assert_eq!((matched, extra_native, extra_visual), (2, 0, 0));
        let wrong = SummaryAnswer {
            value: "Anvil & Co".into(),
            ..first.clone()
        };
        let (checks, matched, _, _) = compare_answers(
            &expected,
            &[(&wrong, true), (&second, false)],
            &visual.observations,
        );
        assert_eq!(matched, 0);
        assert_eq!(checks[0]["status"], "native_value_differs");
        assert_eq!(checks[1]["status"], "outside_review_image");

        let (checks, matched, _, _) = compare_answers(
            &expected,
            &[(&first, true), (&first, true)],
            &visual.observations,
        );
        assert_eq!(matched, 0);
        assert_eq!(checks[0]["status"], "native_label_ambiguous");
        assert_eq!(checks[1]["status"], "missing_from_summary");
    }

    #[test]
    fn visual_omissions_conflicts_and_filenames_cannot_clear_summary() {
        let key = SummaryKey {
            sections: vec![],
            label: "Résumé".into(),
        };
        let native = SummaryAnswer {
            key: key.clone(),
            value: "Resume.pdf".into(),
        };
        let expected = [ExpectedAnswer {
            key,
            value: "Resume.pdf",
            attachment: true,
            native_month: false,
            displayed_phone: None,
        }];
        let row = json!({"sections":[],"label":"Résumé","visible_value":"Resume.pdf"});
        let wrong = json!({"sections":[],"label":"Résumé","visible_value":"resume.pdf"});
        let unknown = json!({"sections":[],"label":"Unexpected","visible_value":"Resume.pdf"});
        for (observations, wanted, extra) in [
            (vec![], "missing_from_image_read", 0),
            (vec![wrong.clone()], "visual_value_differs", 0),
            (vec![row.clone(), row.clone()], "visual_label_ambiguous", 0),
            (vec![row.clone(), wrong], "visual_label_ambiguous", 0),
            (vec![row, unknown], "attachment_content_unverified", 1),
        ] {
            let observed =
                parse_visual(&json!({"phase":"final_review","observations":observations})).unwrap();
            let (checks, matched, _, extra_visual) =
                compare_answers(&expected, &[(&native, true)], &observed.observations);
            assert_eq!(matched, 0);
            assert_eq!(checks[0]["status"], wanted);
            assert_eq!(extra_visual, extra);
        }
        assert!(parse_visual(&json!({"phase":"final_review","observations":[
            {"sections":[],"label":"Résumé","visible_value":"Resume.pdf","extra":true}
        ]}))
        .is_err());
    }

    #[test]
    fn detail_read_cannot_replace_a_conflicting_overview() {
        let key = SummaryKey {
            sections: vec!["Previous employer".into()],
            label: "Role".into(),
        };
        let source = [ExpectedAnswer {
            key: key.clone(),
            value: "Engineer",
            attachment: false,
            native_month: false,
            displayed_phone: None,
        }];
        let native = SummaryAnswer {
            key,
            value: "Engineer".into(),
        };
        let read = |value: &str| VisualAnswer {
            sections: vec!["Previous employer".into()],
            label: "Role".into(),
            visible_value: value.into(),
        };
        let rows = [(&native, false)];
        let repeated = [read("Engineer"), read("Engineer")];
        assert!(detail_targets(&source, &rows, &repeated).is_empty());
        let duplicate_rows = [(&native, true), (&native, false)];
        let (checks, matched, _, _) =
            compare_answers(&source, &duplicate_rows, &[read("Engineer")]);
        assert_eq!(matched, 0);
        assert_eq!(checks[0]["status"], "native_label_ambiguous");
        assert!(detail_targets(&source, &duplicate_rows, &[]).is_empty());
        let wrong = [read("Designer")];
        assert!(detail_targets(&source, &rows, &wrong).is_empty());
        let mut corroborated = vec![read("Engineer")];
        assert_eq!(
            detail_targets(&source, &rows, &corroborated),
            vec![(0, Some(0))]
        );
        merge_detail_read(&mut corroborated, Some(0), vec![read("Engineer")]);
        assert_eq!(corroborated.len(), 1);
        merge_detail_read(&mut corroborated, Some(0), vec![read("Designer")]);
        let (checks, matched, _, _) = compare_answers(&source, &[(&native, true)], &corroborated);
        assert_eq!(matched, 0);
        assert_eq!(checks[0]["status"], "visual_label_ambiguous");
    }
}
