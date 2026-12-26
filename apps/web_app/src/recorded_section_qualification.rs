//! Qualify one actual replay transition independently of earlier field planning.
use super::*;
use crate::llama_cpp_runtime::RunFailure;
use std::time::{Duration, Instant};
use waypoint_applications::{driver::BrowserDriver, form_mapping::BrowserCommand};
use waypoint_browser::{CdpDriver, RecordedSectionOutcome};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    source: Source,
    python: PathBuf,
    config: waypoint_browser::rehearsal::RehearsalConfig,
    manifest_sha256: String,
    url: String,
    /// Fictional values independently verified in the original full replay.
    setup: Vec<(String, String)>,
    expected: Expected,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Expected {
    excluded_control: String,
    selected_control: String,
    next_labels: Vec<String>,
}

#[test]
#[ignore = "runs one owned native model and isolated fictional tab transition"]
fn native_archived_section_transition() {
    const TASK: &str = "native-section";
    let fixture_path = PathBuf::from(
        std::env::var_os("WAYPOINT_SECTION_FIXTURE").expect("Explicit private section fixture"),
    )
    .canonicalize()
    .unwrap();
    let target = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .unwrap();
    assert!(fixture_path.starts_with(&target));
    let bytes = read(&fixture_path, 128 * 1024).unwrap();
    assert_eq!(
        waypoint_domain::sha256_hex(&bytes),
        std::env::var("WAYPOINT_SECTION_FIXTURE_SHA256").unwrap()
    );
    let Fixture {
        source,
        python,
        config,
        manifest_sha256,
        url,
        setup,
        expected,
    } = serde_json::from_slice(&bytes).unwrap();
    assert!(source.rehearse && !source.public_research);
    assert!(url::Url::parse(&url).is_ok_and(|url| url
        .host_str()
        .is_some_and(|host| host.ends_with(".invalid"))));
    assert!((5..=3600).contains(&config.seconds));
    assert!(config.attachments.is_none());
    assert!(!setup.is_empty() && setup.len() <= 8);
    assert!(crate::llama_cpp_runtime::verified_runtime().is_ok());

    let folder = fixture_path.parent().unwrap();
    let attempt = folder.join(TASK);
    let screenshots = attempt.join("screenshots");
    fs::create_dir_all(&screenshots).unwrap();
    let archive = prepare_archive(&source, &url, config, &screenshots).unwrap();
    assert_eq!(archive.manifest_sha256, manifest_sha256);
    let duration = Duration::from_secs(archive.config.seconds);
    let (mut driver, ready) = CdpDriver::launch_rehearsal(&python, archive.config).unwrap();
    assert!(ready.appcontainer && ready.capabilities == 0 && ready.entry_url == url);
    let mut evidence = ScreenshotArchive::new(&screenshots);
    let mut plans = Vec::new();
    let mut targets = Vec::new();
    let mut current_schema = Value::Null;
    let mut next_labels = Vec::new();
    let mut next_image = Value::Null;
    let mut runtime_receipt = Value::Null;
    let vision_completions = crate::mapping_diagnostics::Capture::default();
    let result = (|| -> Result<String, String> {
        let form = driver.open(&url).map_err(|error| error.to_string())?;
        if !form.walls.is_empty() || form.schema.fields.len() != setup.len() {
            return Err("The frozen initial view differs from the expected shape".into());
        }
        current_schema = json!(form.schema);
        let mut entries = Vec::new();
        for (selector, value) in &setup {
            let previous = entries.iter().collect::<Vec<_>>();
            let entry = driver
                .rehearse_recorded_field_progressive(&form, selector, value, &previous, |_| Ok(()))
                .map_err(|error| error.to_string())?;
            if entry.observed_value() != value {
                return Err("Could not restore a verified fictional value".into());
            }
            entries.push(entry);
        }
        let verified = entries.iter().collect::<Vec<_>>();
        crate::private_inference::create_namespace(&attempt, TASK)?;
        let namespace = crate::private_inference::checked_namespace(&attempt, TASK)?;
        let _lease = crate::doc_suggest::lease()?;
        let observer = vision_completions.clone();
        let (outcome, receipt) =
            crate::llama_cpp_runtime::run_rehearsal(None, &namespace, duration, |native| {
                let deadline = Instant::now() + duration;
                Ok(native.with_generation_tracking(
                    move |task, response, request, context| {
                        observer.observe_llama_cpp(task, response, request, context);
                    },
                    None,
                    |native| {
                        let mut vision = RehearsalVision::native(native, deadline);
                        let mut reviewer = RehearsalSectionReview {
                            // Setup restores values without independent visual entry checks.
                            before_entry: None,
                            vision: &mut vision,
                            evidence: &mut evidence,
                            plans: &mut plans,
                            view: 1,
                            item_list_image: None,
                        };
                        let outcome = driver.advance_recorded_section_planned(
                            &form,
                            &[],
                            &verified,
                            true,
                            &mut reviewer,
                        );
                        targets = vision.targets;
                        outcome
                    },
                ))
            })
            .map_err(|error| match error {
                RunFailure::Unavailable(reason) | RunFailure::Cleanup(reason) => reason,
            })?;
        runtime_receipt = receipt;
        match outcome.map_err(|error| error.to_string())? {
            RecordedSectionOutcome::Advanced {
                label,
                form,
                document_transition: None,
                ..
            } => {
                next_labels = form
                    .schema
                    .fields
                    .into_iter()
                    .map(|field| field.label)
                    .collect();
                let image = driver
                    .screenshot_base64()
                    .map_err(|error| error.to_string())?;
                let (file, sha256) = evidence.save(&image)?;
                next_image = json!({"image":file,"sha256":sha256});
                Ok(label)
            }
            RecordedSectionOutcome::Stopped(reason) => {
                Err(format!("Section stopped: {}", json!(reason)))
            }
            _ => Err("The native replay did not open another tab in the same document".into()),
        }
    })();
    let replay = driver
        .rehearsal_replay_report()
        .map_err(|error| error.to_string());
    let closed = driver.execute(&BrowserCommand::Close).is_ok();
    let cleanup = crate::private_inference::cleanup_namespace(&attempt, TASK);
    let excluded = plans.first().is_some_and(|plan| {
        plan["controls"].as_array().is_some_and(|controls| {
            controls.iter().any(|control| {
                control["label"] == expected.excluded_control && control["eligible"] == false
            })
        })
    });
    let passed = result.as_ref() == Ok(&expected.selected_control)
        && next_labels == expected.next_labels
        && excluded
        && replay.as_ref().is_ok_and(|replay| {
            replay["external_delivery"] == "not_performed_by_replay"
                && replay["blocked"] == 0
                && replay["cached_non_read_replies"] == 0
        })
        && runtime_receipt["stopped"] == true
        && runtime_receipt["context_tokens"] == 65_536
        && closed
        && cleanup.is_ok();

    fs::write(
        folder.join("section-transition.private.json"),
        serde_json::to_vec_pretty(&json!({
            "passed":passed,"scope":"one fictional saved-page tab transition",
            "manifest_sha256":manifest_sha256,"schema_before":current_schema,
            "result":result,"next_labels":next_labels,"next_image":next_image,
            "model":runtime_receipt,"plans":plans,"targets":targets,
            "last_visual_completion":vision_completions.last_completion(),
            "replay":replay,"browser_closed":closed,"namespace_cleanup":cleanup
        }))
        .unwrap(),
    )
    .unwrap();
    assert!(passed, "Inspect the retained section-transition report");
}
