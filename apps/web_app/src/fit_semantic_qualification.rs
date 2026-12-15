//! Isolated native fit qualification for synthetic inputs with independent truth.
use super::{
    assess_fit, check_qualification_judgments, check_qualification_judgments_with_source,
    review_grouped_support, review_qualification_evidence, unique_requirement_context, validate,
};
use super::{FactPool, FitListing};
use crate::{llama_cpp_runtime, mapping_diagnostics::Capture};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{atomic::AtomicBool, Arc};
use std::time::Instant;

/// Exercise the source-bound evidence check in isolation on the existing
/// fictional panel. No expected status or oracle metadata enters a prompt.
#[test]
#[ignore = "requires an explicitly configured private Strata fit runtime on Windows"]
fn strata_evidence_panel() {
    assert_eq!(std::env::var("SJS_STRATA_FIT").as_deref(), Ok("1"));
    let input = include_bytes!("../../../tools/tests/fixtures/fit/assessment-cases.json");
    let cases: Vec<Case> = serde_json::from_slice(input).unwrap();
    let oracle: Value = serde_json::from_str(include_str!(
        "../../../tools/tests/fixtures/fit/assessment-oracle.json"
    ))
    .unwrap();
    assert_eq!(oracle["fixture_sha256"], waypoint_domain::sha256_hex(input));
    assert_eq!(cases.len(), oracle["cases"].as_object().unwrap().len());
    let mut observed = Vec::new();
    let (_, receipt) = crate::strata_runtime::run(
        "fit",
        &AtomicBool::new(false),
        "cancelled",
        &|_, _| {},
        |model| {
            for case in &cases {
                let items = oracle["cases"][&case.id].as_array().unwrap();
                for item in items {
                    let requirement = item["text"].as_str().unwrap();
                    // Both missing-credential controls contain a related workshop.
                    // Present this plausible distractor, never a fabricated fact.
                    let index = match item["fact_index"].as_u64() {
                        Some(index) => index as usize,
                        None => {
                            assert_eq!(item["status"], "unknown");
                            assert_eq!(case.facts.len(), 3);
                            3
                        }
                    };
                    let result = case.probe(
                        model,
                        &ReviewProbe::Evidence {
                            requirement: requirement.into(),
                            fact_index: index,
                        },
                    );
                    let status = result
                        .as_ref()
                        .ok()
                        .and_then(|v| v["status"].as_str())
                        .unwrap_or("invalid");
                    let passed = item["status"] == status;
                    observed.push(passed);
                    println!(
                        "{} pair={} expected={} observed={status}",
                        case.id,
                        observed.len(),
                        item["status"]
                    );
                }
            }
            Ok(())
        },
    )
    .unwrap();
    let correct = observed.iter().filter(|v| **v).count();
    println!("correct={correct}/{} runtime={receipt}", observed.len());
    assert_eq!(receipt["verified_completions"], observed.len());
    assert_eq!(observed.len(), 15);
    assert_eq!(correct, observed.len());
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    listing: String,
    source_listing: Option<String>,
    facts: Vec<String>,
    check_claim: Option<String>,
    review_probe: Option<ReviewProbe>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum ReviewProbe {
    Status {
        proposal: Value,
        #[serde(default)]
        grouped: bool,
    },
    Grouped {
        proposal: Value,
    },
    Evidence {
        requirement: String,
        fact_index: usize,
    },
}

impl Case {
    fn review(&self, model: &mut dyn waypoint_inference::Inference) -> Result<Value, String> {
        if let Some(probe) = &self.review_probe {
            if self.check_claim.is_some() {
                return Err("Select one qualification probe per case".into());
            }
            return self.probe(model, probe);
        }
        if let Some(quote) = &self.check_claim {
            if self.facts.len() != 1 || !self.listing.contains(quote) {
                return Err("A verifier control needs one fact and an exact requirement".into());
            }
            let raw = json!({"summary":"Controlled hypothesis","criteria":[{
                "source":"listing","excerpt":quote,"importance":"required",
                "status":"supported","fact_index":1,"explanation":"Evaluate the cited claim"
            }]});
            let initial = validate(raw.clone(), &self.facts, "", &self.listing)?;
            let (checked, independent) =
                check_qualification_judgments(model, raw, initial, &self.facts, "", &self.listing);
            let (_, grouped) = review_grouped_support(
                model,
                checked,
                independent,
                &self.facts,
                "",
                &self.listing,
                Some(&self.listing),
            );
            Ok(grouped)
        } else {
            assess_fit(
                model,
                &AtomicBool::new(false),
                FactPool {
                    facts: self.facts.clone(),
                    available: self.facts.len(),
                    duplicate_texts: 0,
                },
                "",
                &FitListing {
                    model_text: self.listing.clone(),
                    verification_text: Some(
                        self.source_listing
                            .as_ref()
                            .unwrap_or(&self.listing)
                            .clone(),
                    ),
                },
            )
        }
    }

    fn probe(
        &self,
        model: &mut dyn waypoint_inference::Inference,
        probe: &ReviewProbe,
    ) -> Result<Value, String> {
        let source = self.source_listing.as_deref().unwrap_or(&self.listing);
        match probe {
            ReviewProbe::Status { proposal, grouped } => {
                let initial = validate(proposal.clone(), &self.facts, "", &self.listing)?;
                let (raw, checked) = check_qualification_judgments_with_source(
                    model,
                    proposal.clone(),
                    initial,
                    &self.facts,
                    "",
                    &self.listing,
                    Some(source),
                );
                if !grouped {
                    return Ok(checked);
                }
                let (_, assessment) = review_grouped_support(
                    model,
                    raw,
                    checked,
                    &self.facts,
                    "",
                    &self.listing,
                    Some(source),
                );
                Ok(assessment)
            }
            ReviewProbe::Grouped { proposal } => {
                let initial = validate(proposal.clone(), &self.facts, "", &self.listing)?;
                let (_, assessment) = review_grouped_support(
                    model,
                    proposal.clone(),
                    initial,
                    &self.facts,
                    "",
                    &self.listing,
                    Some(source),
                );
                Ok(assessment)
            }
            ReviewProbe::Evidence {
                requirement,
                fact_index,
            } => {
                let context = unique_requirement_context(source, requirement)
                    .ok_or("The probe requirement must have a unique span in the source listing")?;
                let fact = fact_index
                    .checked_sub(1)
                    .and_then(|index| self.facts.get(index))
                    .ok_or("The probe fact index is outside the frozen facts")?;
                review_qualification_evidence(model, requirement, context, fact)
                    .map_err(|error| error.to_string())
            }
        }
    }
}

fn checkpoint_case(
    root: &Path,
    fixture_digest: &str,
    position: usize,
    row: &Value,
) -> Result<(), String> {
    let path = root.join(format!("semantic-case-{position:02}.private.json"));
    let mut staged = tempfile::NamedTempFile::new_in(root).map_err(|error| error.to_string())?;
    serde_json::to_writer(
        staged.as_file_mut(),
        &json!({"fixture_sha256":fixture_digest,"runtime_cleanup_pending":true,"case":row}),
    )
    .map_err(|error| error.to_string())?;
    staged
        .as_file()
        .sync_data()
        .map_err(|error| error.to_string())?;
    staged
        .persist_noclobber(path)
        .map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn fit_case_checkpoint_preserves_completed_case_bytes() {
    let folder = tempfile::tempdir().unwrap();
    let row = json!({"id":"completed","outcome":{"status":"complete"}});
    checkpoint_case(folder.path(), "fixture", 1, &row).unwrap();
    assert!(checkpoint_case(folder.path(), "different", 1, &json!({})).is_err());
    let recorded: Value = serde_json::from_slice(
        &std::fs::read(folder.path().join("semantic-case-01.private.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(recorded["fixture_sha256"], "fixture");
    assert_eq!(recorded["runtime_cleanup_pending"], true);
    assert_eq!(recorded["case"], row);
}

#[test]
#[ignore = "requires an explicitly owned native model, managed runtime and synthetic fixture"]
fn trace_native_fit_and_evidence_controls() {
    let target = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .unwrap();
    let fixture = PathBuf::from(std::env::var_os("WAYPOINT_NATIVE_FIT_SEMANTIC_FIXTURE").unwrap())
        .canonicalize()
        .unwrap();
    assert!(fixture.starts_with(&target) && fixture.is_file());
    let root = fixture.parent().unwrap();
    assert_eq!(
        PathBuf::from(std::env::var_os("APPDATA").unwrap())
            .canonicalize()
            .unwrap(),
        root.join("appdata").canonicalize().unwrap()
    );
    assert_eq!(
        std::env::temp_dir().canonicalize().unwrap(),
        root.join("temp").canonicalize().unwrap()
    );
    let mut input = Vec::new();
    std::fs::File::open(&fixture)
        .unwrap()
        .take(64 * 1024 + 1)
        .read_to_end(&mut input)
        .unwrap();
    assert!(input.len() <= 64 * 1024);
    let digest = waypoint_domain::sha256_hex(&input);
    assert_eq!(
        digest,
        std::env::var("WAYPOINT_NATIVE_FIT_SEMANTIC_SHA256").unwrap()
    );
    let cases: Vec<Case> = serde_json::from_slice(&input).unwrap();
    assert!(!cases.is_empty() && cases.len() <= 8);
    let mut identities = std::collections::HashSet::new();
    assert!(cases.iter().all(|case| !case.id.is_empty()
        && case.id.len() <= 64
        && identities.insert(&case.id)
        && case.listing.len() <= 16 * 1024
        && case
            .source_listing
            .as_ref()
            .is_none_or(|source| source.len() <= 16 * 1024)
        && !case.facts.is_empty()
        && case.facts.len() <= 24
        && case
            .facts
            .iter()
            .all(|fact| !fact.is_empty() && fact.len() <= 4096)));
    assert!(
        llama_cpp_runtime::verified_runtime().is_ok(),
        "Stage a verified runtime before qualification"
    );

    let mut rows = Vec::new();
    let outcome = llama_cpp_runtime::run_fit(None, Arc::new(|| Ok(())), |client| {
        for case in &cases {
            let started = Instant::now();
            let capture = Capture::default();
            let observer = capture.clone();
            let result = client.with_generation_tracking(
                move |schema, response, request, context| {
                    observer.observe_llama_cpp(schema, response, request, context);
                },
                None,
                |model| case.review(model),
            );
            let assessment = match result {
                Ok(value) => json!({"status":"complete","assessment":value}),
                Err(error) => json!({"status":"failed","error":error}),
            };
            let row = json!({"id":case.id,"elapsed_ms":started.elapsed().as_millis(),
                "outcome":assessment, "diagnostics":capture.finish()});
            checkpoint_case(root, &digest, rows.len() + 1, &row)?;
            rows.push(row);
            eprintln!(
                "Completed {} of {} frozen fit cases",
                rows.len(),
                cases.len()
            );
        }
        Ok(())
    });
    let receipt = match outcome {
        Ok(((), receipt)) => receipt,
        Err(error) => json!({"error":error}),
    };
    let report = json!({"fixture_sha256":digest,"inference":receipt,"cases":rows});
    std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(root.join("semantic-results.private.json"))
        .unwrap()
        .write_all(report.to_string().as_bytes())
        .unwrap();
    assert_eq!(
        receipt["stopped"], true,
        "Runtime did not close with a native receipt"
    );
}
