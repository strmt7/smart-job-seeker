use super::{inspect_listing, ModelSelection, TEXT_SAMPLE_BYTES};
use serde_json::json;
use std::path::PathBuf;
use waypoint_applications::{driver::BrowserDriver, form_mapping::BrowserCommand};
use waypoint_domain::Sha256Digest;

/// Launch one digest-bound offline fixture. The caller must close the driver.
fn offline_listing() -> (PathBuf, waypoint_browser::CdpDriver, String) {
    let target = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .unwrap();
    let manifest = PathBuf::from(std::env::var_os("WAYPOINT_NATIVE_LISTING_FIXTURE").unwrap())
        .canonicalize()
        .unwrap();
    assert!(manifest.starts_with(&target) && manifest.metadata().unwrap().len() <= 128 * 1024);
    let bytes = std::fs::read(&manifest).unwrap();
    assert_eq!(
        waypoint_domain::sha256_hex(&bytes),
        std::env::var("WAYPOINT_NATIVE_LISTING_FIXTURE_SHA256").unwrap()
    );
    let config: waypoint_browser::rehearsal::RehearsalConfig =
        serde_json::from_slice(&bytes).unwrap();
    assert!(config.schema == 1 && config.replay_manifest.is_none() && config.attachments.is_none());
    assert!(config
        .content_root
        .canonicalize()
        .unwrap()
        .starts_with(&target));
    let python = crate::pdf_extract::configured_python().unwrap();
    let (browser, ready) = waypoint_browser::CdpDriver::launch_rehearsal(&python, config).unwrap();
    assert!(ready.appcontainer && ready.capabilities == 0 && ready.entry_url.starts_with("file:"));
    (manifest, browser, ready.entry_url)
}

#[test]
#[ignore = "requires an offline listing with an independently checked text digest"]
fn listing_blocks_survive_browser_capture() {
    let expected = std::env::var("WAYPOINT_LISTING_TEXT_SHA256").unwrap();
    let (_, mut browser, url) = offline_listing();
    browser.open(&url).unwrap();
    let (sample, clipped) = browser.listing_text_bounded(TEXT_SAMPLE_BYTES).unwrap();
    assert!(!clipped && sample.contains('\n'));
    assert_eq!(waypoint_domain::sha256_hex(sample.as_bytes()), expected);
    let (flat, truncated) = browser.page_text_bounded(TEXT_SAMPLE_BYTES).unwrap();
    assert!(!truncated && sample.replace('\n', " ") == flat);
    let (section, truncated) = browser
        .page_section_text_bounded("job", TEXT_SAMPLE_BYTES)
        .unwrap()
        .unwrap();
    assert!(!truncated && sample == section);
    let (tail, truncated) = browser.page_text_tail_bounded(TEXT_SAMPLE_BYTES).unwrap();
    assert!(!truncated && sample == tail);
    let capture = super::capture_listing(&mut browser, &url, &url, &[]);
    assert!(!capture.segments.is_empty());
    super::require_same_text_sample(&capture.metadata, &sample, false).unwrap();
    assert!(super::require_same_text_sample(&capture.metadata, &flat, false).is_err());
    assert!(browser.trace.iter().all(|entry| ![
        "typed",
        "clicked",
        "attached",
        "selected",
        "submitted"
    ]
    .iter()
    .any(|action| entry.contains(action))));
    browser.execute(&BrowserCommand::Close).unwrap();
    println!(
        "bytes={} lines={} tiles={} capture_matched=true",
        sample.len(),
        sample.lines().count(),
        capture.segments.len()
    );
}

#[test]
#[ignore = "requires an isolated fictional listing and the registered Strata profile"]
fn native_listing_inspection_binds_recovered_identity_to_the_capture() {
    let (manifest, mut browser, entry_url) = offline_listing();

    let structured = inspect_listing(
        &mut browser,
        &entry_url,
        None,
        Err("Fictional invalid model settings".into()),
    )
    .unwrap();
    assert_eq!(structured.job["extraction"], "structured");
    assert_eq!(structured.job["title"], "Fictional Research Engineer");
    assert_eq!(structured.job["employer"], "Example Lab");
    assert_eq!(
        structured.capture.metadata["structured_source_status"],
        "captured"
    );
    assert!(structured.job.get("inference").is_none());
    println!(
        "Listing structured bypass {}",
        json!({"extraction":structured.job["extraction"],"title":structured.job["title"],"segments":structured.capture.segments.len()})
    );

    let url = url::Url::parse(&entry_url)
        .unwrap()
        .join("partial.html")
        .unwrap();
    let ws = crate::Workspace::in_memory().unwrap();
    let listing = inspect_listing(
        &mut browser,
        url.as_str(),
        None,
        ModelSelection::configured(&ws),
    )
    .unwrap();
    let sample = &listing.job["extraction_sample"];
    let inference = &listing.job["inference"];
    let capture = &listing.capture.metadata;
    println!(
        "Listing native extraction {}",
        json!({"title":listing.job["title"],"employer":listing.job["employer"],"location":listing.job["location"],"requisition_id":listing.job["requisition_id"],"employer_audit":listing.job["employer_audit"],"page_kind":listing.job["page_kind"],"source_sample":sample,"capture_status":capture["page_text_status"],"inference":inference,"warnings":listing.job["extraction_warnings"]})
    );
    assert_eq!(listing.job["extraction"], "local_model");
    assert_eq!(listing.job["page_kind"], "vacancy");
    assert_eq!(listing.job["title"], "Research Engineer");
    assert_eq!(listing.job["employer"], "Example Lab");
    assert_eq!(listing.job["location"], "Berlin");
    assert_eq!(
        listing.job["description"],
        "Build materials systems in a cross-functional team."
    );
    assert_eq!(listing.job["employer_audit"]["status"], "supported");
    assert_eq!(listing.job["requisition_id"], "EX-123");
    assert_eq!(
        listing.job["partial_structured_fields"],
        json!(["description", "requisition_id"])
    );
    assert_eq!(listing.job["other_open_roles"], json!([]));
    assert_eq!(capture["page_text_status"], "captured");
    assert_eq!(sample["max_bytes"], TEXT_SAMPLE_BYTES);
    assert_eq!(sample["truncated"], false);
    assert_eq!(
        sample["sha256"],
        Sha256Digest::of(capture["page_text"].as_str().unwrap()).as_str()
    );
    assert_eq!(
        capture["extraction_provenance"]["extraction_sample"],
        *sample
    );
    assert_eq!(capture["extraction_provenance"]["inference"], *inference);
    assert_eq!(inference["engine"], "Strata");
    assert_eq!(
        inference["model"],
        crate::strata_profile::family().unwrap().name()
    );
    assert_eq!(
        inference["context_tokens"],
        crate::strata_runtime::CONTEXT_TOKENS
    );
    assert_eq!(inference["reasoning_present"], true);
    assert_eq!(inference["admission_limit"], 3);
    assert_eq!(inference["invalid_completions"], 0);
    assert!(matches!(
        (
            inference["connection"].as_str(),
            inference["listener_closed"].as_bool()
        ),
        (Some("owned"), Some(true)) | (Some("shared"), Some(false))
    ));
    assert_eq!(inference["reasoning_effort"], "xhigh");
    assert_eq!(inference["stopped"], true);
    assert!(inference["verified_completions"].as_u64().unwrap() >= 4);
    assert!(capture["email_links"]["contacts"]
        .as_array()
        .unwrap()
        .iter()
        .any(|contact| contact["address"] == "jobs@example.org"));
    assert!(browser.trace.iter().all(|entry| ![
        "typed",
        "clicked",
        "attached",
        "selected",
        "submitted"
    ]
    .iter()
    .any(|action| entry.contains(action))));
    let evidence = manifest.parent().unwrap().join("listing-capture.png");
    std::fs::write(evidence, listing.capture.segments.first().unwrap()).unwrap();
    browser.execute(&BrowserCommand::Close).unwrap();
}
