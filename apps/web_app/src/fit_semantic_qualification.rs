//! Isolated native fit qualification for synthetic inputs with independent truth.
use super::{assess_fit, check_qualification_judgments, review_grouped_support, validate};
use super::{FactPool, FitListing};
use crate::{llama_cpp_runtime, mapping_diagnostics::Capture};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{atomic::AtomicBool, Arc};
use std::time::Instant;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    listing: String,
    source_listing: Option<String>,
    facts: Vec<String>,
    check_claim: Option<String>,
}

impl Case {
    fn review(&self, model: &mut dyn waypoint_inference::Inference) -> Result<Value, String> {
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
    let outcome = llama_cpp_runtime::run_extended(None, Arc::new(|| Ok(())), |client| {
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
            rows.push(
                json!({"id":case.id,"elapsed_ms":started.elapsed().as_millis(),
                "outcome":assessment, "diagnostics":capture.finish()}),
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
