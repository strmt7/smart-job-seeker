//! Offline review of a job's archived public page.
use serde::{Deserialize, Serialize};
#[cfg(windows)]
use serde_json::json;
use serde_json::Value;
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

#[cfg(windows)]
#[path = "recorded_entry_order.rs"]
mod entry_order;

#[cfg(all(test, windows))]
#[path = "recorded_section_qualification.rs"]
mod section_qualification;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Source {
    pub(crate) directory: PathBuf,
    pub(crate) attempt_id: String,
    pub(crate) job_id: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) rehearse: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) public_research: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) candidate_snapshot_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) proof: Option<SourceProof>,
}

const ARCHIVE_INVENTORY_BYTES: usize = 128 * 1024;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SourceProof {
    pub(crate) summary_sha256: String,
    pub(crate) inventory_sha256: String,
}

impl SourceProof {
    /// Returns the retained source summary and inventory digests for the exact attempt directory.
    /// Does not render the archive.
    /// # Errors
    /// Reports invalid/missing attempt, summary or inventory evidence.
    pub(crate) fn read(attempt: &Path) -> Result<Self, String> {
        directory(attempt.parent().ok_or("Saved page parent is unavailable")?)?;
        directory(attempt)?;
        let summary = read(
            &attempt.join("source-page-summary.json"),
            crate::job_capture::SOURCE_SUMMARY_BYTES,
        )?;
        Ok(Self {
            summary_sha256: waypoint_domain::sha256_hex(&summary),
            inventory_sha256: inventory_digest(&attempt.join("source-page"))?,
        })
    }
}

/// Returns the retained inventory digest after checking its shape and matching archive manifest.
/// Does not establish every resource’s current content.
/// # Errors
/// Reports missing, invalid or changed inventory/manifest.
pub(crate) fn inventory_digest(capture: &Path) -> Result<String, String> {
    directory(capture)?;
    let bytes = read(&capture.join("inventory.json"), ARCHIVE_INVENTORY_BYTES)?;
    let inventory: Inventory =
        serde_json::from_slice(&bytes).map_err(|_| "Invalid saved page inventory")?;
    if inventory.schema != 1 || inventory.task_id.is_empty() || inventory.files.len() > 516 {
        return Err("Invalid saved page inventory".into());
    }
    inventory.declared_entry()?;
    let archive = capture.join("archive");
    directory(&archive)?;
    let manifest = read(&archive.join("replay.json"), 1024 * 1024)?;
    if inventory.files.get("replay.json") != Some(&waypoint_domain::sha256_hex(&manifest)) {
        return Err("Saved page manifest changed".into());
    }
    Ok(waypoint_domain::sha256_hex(&bytes))
}

/// Returns whether the supplied filesystem metadata identifies a linked or reparse entry under the
/// current platform’s check.
pub(crate) fn linked(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    metadata.file_type().is_symlink()
}

/// Checks that the supplied retained directory exists and is an ordinary directory under the
/// existing link checks.
/// # Errors
/// Reports invalid or unavailable directory.
pub(crate) fn directory(path: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(path).map_err(|_| "Saved page directory is unavailable")?;
    if !meta.is_dir() || linked(&meta) {
        return Err("Saved page directory is invalid".into());
    }
    Ok(())
}

/// Opens a qualifying regular evidence file with a reader bounded to one byte past the supplied
/// maximum. The caller checks the actual consumed size.
/// # Errors
/// Reports unavailable/invalid file or failed open.
pub(crate) fn open_bounded(path: &Path, max: usize) -> Result<impl Read, String> {
    let meta = fs::symlink_metadata(path).map_err(|_| "Saved page evidence is unavailable")?;
    if !meta.is_file() || linked(&meta) || meta.len() > max as u64 {
        return Err("Saved page evidence is invalid".into());
    }
    fs::File::open(path)
        .map(|file| file.take(max as u64 + 1))
        .map_err(|_| "Cannot read saved page evidence".into())
}

/// Returns the retained evidence bytes within the supplied maximum, rejecting additional bytes
/// observed after opening.
/// # Errors
/// Reports invalid/unavailable file, exceeded size or read failure.
pub(crate) fn read(path: &Path, max: usize) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    open_bounded(path, max)?
        .read_to_end(&mut data)
        .map_err(|_| "Cannot read saved page evidence")?;
    if data.len() > max {
        return Err("Saved page evidence exceeds its limit".into());
    }
    Ok(data)
}

/// Streams the bounded retained file and returns its digest and byte count. Does not allocate the
/// entire file.
/// # Errors
/// Reports invalid/unavailable file, exceeded size or read failure.
pub(crate) fn fingerprint_file(path: &Path, max: usize) -> Result<(String, usize), String> {
    let (digest, bytes) = waypoint_domain::sha256_stream(open_bounded(path, max)?)
        .map_err(|_| "Cannot read saved page evidence")?;
    if bytes > max as u64 {
        return Err("Saved page evidence exceeds its limit".into());
    }
    Ok((digest, bytes as usize))
}

impl Source {
    /// Returns the digest of the retained preview source binding after its archive and
    /// candidate/research context checks. Does not render or start inference.
    /// # Errors
    /// Rejects malformed or unavailable source binding or invalid offline-rehearsal options.
    pub(crate) fn source_digest(&self) -> Result<String, String> {
        if let Some(digest) = &self.candidate_snapshot_sha256 {
            if !self.rehearse
                || digest.len() != 64
                || !digest.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return Err("Candidate contact details require a bound offline rehearsal".into());
            }
        }
        if self.public_research && !self.rehearse {
            return Err("Public research requires an autofill rehearsal".into());
        }
        directory(
            self.directory
                .parent()
                .ok_or("Saved page parent is unavailable")?,
        )?;
        directory(&self.directory)?;
        let bytes = read(
            &self.directory.join("source-page-summary.json"),
            crate::job_capture::SOURCE_SUMMARY_BYTES,
        )?;
        if self
            .proof
            .as_ref()
            .is_some_and(|proof| proof.summary_sha256 != waypoint_domain::sha256_hex(&bytes))
        {
            return Err("Saved page report changed after the rehearsal was prepared".into());
        }
        let summary: Value =
            serde_json::from_slice(&bytes).map_err(|_| "Invalid saved page record")?;
        if summary["status"] != "complete"
            || summary["result"]["archive_written"] != true
            || summary["attempt_id"] != self.attempt_id
            || summary["task_id"] != self.attempt_id
            || summary["job_id"] != self.job_id
        {
            return Err("Save a page copy for the current job link first".into());
        }
        summary["source_url_sha256"]
            .as_str()
            .filter(|digest| {
                digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
            })
            .map(str::to_owned)
            .ok_or_else(|| "Save a page copy for the current job link first".into())
    }

    #[cfg(any(windows, test))]
    fn validate(&self, url: &str) -> Result<(), String> {
        if self.source_digest()? != waypoint_domain::sha256_hex(url.as_bytes()) {
            return Err("Save a page copy for the current job link first".into());
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Inventory {
    schema: u32,
    task_id: String,
    files: std::collections::BTreeMap<String, String>,
    // Older captures used the entry supplied by their caller.
    entry: Option<String>,
}

impl Inventory {
    fn declared_entry(&self) -> Result<Option<&str>, String> {
        let entry = self.entry.as_deref();
        if entry.is_some_and(|name| !self.files.contains_key(name)) {
            return Err("Saved page entry is missing from its inventory".into());
        }
        Ok(entry)
    }
}

#[cfg(windows)]
/// Renders the selected saved archive with its owned offline preview configuration and optional
/// admitted rehearsal model. Returns retained review observations; unavailable model admission can
/// use the existing manual path.
/// # Errors
/// Reports invalid archive, unavailable runtime, failed native preview or unconfirmed cleanup.
pub(crate) fn render(
    source: &Source,
    url: &str,
    python: &Path,
    config: waypoint_browser::rehearsal::RehearsalConfig,
    screenshots: &Path,
    selection: Option<&crate::private_inference::Selection>,
    task: &str,
) -> Result<Value, String> {
    use crate::llama_cpp_runtime::{run_rehearsal, RunFailure};

    let archive = prepare_archive(source, url, config, screenshots)?;
    let Some(selection) = selection.filter(|_| source.rehearse) else {
        return render_archive(
            source,
            python,
            screenshots,
            archive,
            task,
            RehearsalVision::manual,
        );
    };
    let attempt = screenshots
        .parent()
        .ok_or("Model record folder is unavailable")?;
    let duration = std::time::Duration::from_secs(archive.config.seconds);
    let model = selection.native_selection();
    if crate::strata_profile::selected(Some("SJS_STRATA_REHEARSAL"))? {
        if selection.native_choice.is_some() {
            return Err("The Strata rehearsal override conflicts with a saved custom model".into());
        }
        let deadline = std::time::Instant::now()
            .checked_add(duration)
            .ok_or("Invalid rehearsal duration")?;
        let guard = RehearsalVision::owned_guard(deadline);
        let (mut result, mut receipt) =
            crate::strata_runtime::rehearsal(attempt, task, &*guard, |session| {
                render_archive(
                    source,
                    python,
                    screenshots,
                    archive,
                    task,
                    |browser_deadline| RehearsalVision {
                        model: Some(crate::visual_review::RecordedModel::strata(
                            session,
                            guard.clone(),
                        )),
                        identity: json!({"engine":"Strata"}),
                        targets: Vec::new(),
                        deadline: browser_deadline.min(deadline),
                    },
                )
            })?;
        if receipt["mode"] == "unused" {
            result["rehearsal"]["vision_model"] = Value::Null;
            result["rehearsal"]["visual_gate"]["available"] = json!(false);
            result["model_admission"] = receipt;
            return Ok(result);
        }
        result["rehearsal"]["vision_model"] = json!({"engine":"Strata","name":receipt["model"],
            "digest":receipt["weights_sha256"],"profile_sha256":receipt["profile_sha256"]});
        receipt["mode"] = json!("private");
        receipt["session_closed"] = json!(true);
        result["model_admission"] = receipt;
        return Ok(result);
    }
    let namespace = crate::private_inference::checked_namespace(attempt, task)?;
    let mut archive = Some(archive);
    let runtime = run_rehearsal(model, &namespace, duration, |native| {
        let prepared = archive.take().ok_or("Saved replay is unavailable")?;
        // Keep admission and browser outcomes separate. Once the actor starts,
        // its result is final, even if it fails after retaining partial evidence.
        Ok(render_archive(
            source,
            python,
            screenshots,
            prepared,
            task,
            |deadline| RehearsalVision::native(native, deadline),
        ))
    });
    match runtime {
        Ok((result, mut receipt)) => {
            let mut result = result?;
            result["rehearsal"]["vision_model"] = json!({"engine":"llama.cpp","name":receipt["model"],
                "digest":receipt["weights_sha256"],"profile_sha256":receipt["profile_sha256"]});
            receipt["mode"] = json!("private");
            receipt["session_closed"] = json!(true);
            result["model_admission"] = receipt;
            Ok(result)
        }
        Err(RunFailure::Unavailable(reason)) => {
            let prepared = archive.ok_or_else(|| reason.clone())?;
            let mut result = render_archive(
                source,
                python,
                screenshots,
                prepared,
                task,
                RehearsalVision::manual,
            )?;
            result["model_admission"] =
                json!({"mode":"unavailable","reason":bounded_text(&reason)});
            Ok(result)
        }
        Err(RunFailure::Cleanup(reason)) => Err(reason),
    }
}

#[cfg(windows)]
struct PreparedArchive {
    config: waypoint_browser::rehearsal::RehearsalConfig,
    candidate: Option<(crate::rehearsal_candidate::Snapshot, String)>,
    entry: String,
    manifest_sha256: String,
}

#[cfg(windows)]
fn prepare_archive(
    source: &Source,
    url: &str,
    mut config: waypoint_browser::rehearsal::RehearsalConfig,
    screenshots: &Path,
) -> Result<PreparedArchive, String> {
    source.validate(url)?;
    let capture = source.directory.join("source-page");
    let archive = capture.join("archive");
    directory(&capture)?;
    directory(&archive)?;
    directory(screenshots)?;
    let inventory_bytes = read(&capture.join("inventory.json"), ARCHIVE_INVENTORY_BYTES)?;
    if source.proof.as_ref().is_some_and(|proof| {
        proof.inventory_sha256 != waypoint_domain::sha256_hex(&inventory_bytes)
    }) {
        return Err("Saved page inventory changed after the rehearsal was prepared".into());
    }
    let inventory: Inventory =
        serde_json::from_slice(&inventory_bytes).map_err(|_| "Invalid saved page inventory")?;
    if inventory.schema != 1
        || inventory.task_id != source.attempt_id
        || inventory.files.len() > 516
    {
        return Err("Saved page inventory does not match its record".into());
    }
    let manifest_bytes = read(&archive.join("replay.json"), 1024 * 1024)?;
    let manifest_sha256 = waypoint_domain::sha256_hex(&manifest_bytes);
    if inventory.files.get("replay.json") != Some(&manifest_sha256) {
        return Err("Saved page manifest changed".into());
    }
    let manifest: Value =
        serde_json::from_slice(&manifest_bytes).map_err(|_| "Invalid saved page manifest")?;
    let entry = manifest["entry_url"]
        .as_str()
        .ok_or("Saved page has no entry URL")?;
    let expected = url::Url::parse(url).map_err(|_| "Invalid original page URL")?;
    let page = url::Url::parse(entry).map_err(|_| "Invalid saved page URL")?;
    if page.origin() != expected.origin()
        || waypoint_browser::capture_privacy::checked_reference(entry).is_err()
    {
        return Err("Saved page entry needs review".into());
    }
    config.schema = 2;
    config.content_root = archive;
    if let Some(entry) = inventory.declared_entry()? {
        config.entry = entry.to_owned();
    }
    config.content_files = inventory.files;
    config.replay_manifest = Some("replay.json".into());
    let candidate = source
        .candidate_snapshot_sha256
        .as_deref()
        .map(|binding| {
            crate::rehearsal_candidate::load(screenshots, binding)
                .map(|snapshot| (snapshot, binding.to_owned()))
        })
        .transpose()?;
    config.attachments = if source.rehearse && candidate.is_none() {
        Some(stage_sample_attachments(screenshots)?)
    } else if let Some((snapshot, _)) = &candidate {
        snapshot.attachments(screenshots, &source.job_id)?
    } else {
        None
    };
    Ok(PreparedArchive {
        config,
        candidate,
        entry: entry.to_owned(),
        manifest_sha256,
    })
}

#[cfg(windows)]
fn render_archive<'a>(
    source: &Source,
    python: &Path,
    screenshots: &Path,
    prepared: PreparedArchive,
    task: &str,
    create_vision: impl FnOnce(std::time::Instant) -> RehearsalVision<'a>,
) -> Result<Value, String> {
    use waypoint_applications::{driver::BrowserDriver, form_mapping::BrowserCommand};
    use waypoint_browser::CdpDriver;

    let PreparedArchive {
        config,
        candidate,
        entry,
        manifest_sha256,
    } = prepared;
    let session_duration = std::time::Duration::from_secs(config.seconds);
    let deadline = std::time::Instant::now()
        .checked_add(session_duration)
        .ok_or("Invalid rehearsal duration")?;
    let (mut driver, ready) =
        CdpDriver::launch_rehearsal(python, config).map_err(|error| error.to_string())?;
    let mut rehearsal = source.rehearse.then(|| {
        Rehearsal::with_vision(
            create_vision(deadline),
            source.public_research,
            candidate,
            session_duration,
        )
    });
    let mut evidence = ScreenshotArchive::new(screenshots);
    let result: Result<Value, String> = (|| {
        if ready.entry_url != entry
            || ready
                .replay
                .as_ref()
                .map(|proof| proof.manifest_sha256.as_str())
                != Some(manifest_sha256.as_str())
        {
            return Err("Saved page entry changed during setup".into());
        }
        let owner = task.to_owned();
        let mut parent = driver
            .open_recorded_with_progress(&entry, move || {
                // Live advice only. A lost notice cannot change saved evidence.
                let _ = crate::job_capture::report_phase(&owner, "checking_fields");
            })
            .map_err(|error| error.to_string())?;
        let _ = crate::job_capture::report_phase(
            task,
            if source.rehearse {
                "rehearsal"
            } else {
                "preview"
            },
        );
        // Keep the host's blocked inspection intact. Only the child can
        // receive entries, after the complete census and archive checks.
        let candidate = rehearsal.as_ref().is_some_and(|run| !run.halted)
            && waypoint_browser::CdpDriver::recorded_frame_candidate(&parent);
        let host = candidate && parent.schema.fields.is_empty();
        let host_barriers = host.then(|| parent.independent_field_barriers());
        // Pin the owner before the host screenshot. Ordinary pages can
        // navigate during entry, so enumerate those only after record_scope.
        let initial_frames = candidate.then(|| driver.captured_frames());
        let mut mixed = false;
        if let Some(Ok(frames)) = &initial_frames {
            if !host && !frames.truncated && frames.uninspected == 0 && frames.frames.len() == 1 {
                match driver.prepare_mixed_parent(&frames.frames[0], &parent) {
                    Ok(verified) => {
                        parent = verified;
                        mixed = true;
                    }
                    Err(error) => {
                        // Retain a read-only handoff only if the blocked
                        // parent was restored exactly after preflight.
                        if driver.inspect_current().as_ref().ok() != Some(&parent) {
                            return Err(error.to_string());
                        }
                    }
                }
            }
        }
        let parent_binding = mixed.then(|| parent.clone());
        let mut views = Vec::new();
        record_scope(
            &mut driver,
            &mut evidence,
            &mut views,
            "Page",
            parent,
            SavedScope::Page,
            rehearsal.as_mut().filter(|_| !host),
        )?;
        if host {
            views[0]["scope_view"] = json!(1);
            views[0]["section"] = json!(1);
        }
        let mut uninspected = 0;
        let truncated;
        let mut notices = Vec::new();
        let census = initial_frames.unwrap_or_else(|| driver.captured_frames());
        if let Some(barriers) = host_barriers {
            let verified = census.as_ref().is_ok_and(|frames| {
                !frames.truncated
                    && frames.uninspected == 0
                    && frames.frames.len() == 1
                    && driver.verify_recorded_frame_host(&frames.frames[0]).is_ok()
            });
            if !verified {
                if let Some(run) = rehearsal.as_mut() {
                    run.halted = true;
                    run.sections.push(json!({"view":1,"status":"stopped",
                        "reason":"page_needs_review","barriers":barriers}));
                }
            }
        }
        match census {
            Ok(frames) => {
                uninspected = frames.uninspected;
                truncated = frames.truncated;
                for frame in frames.frames {
                    let mut parent_entries = Vec::new();
                    if let (Some(binding), Some(run)) = (&parent_binding, rehearsal.as_mut()) {
                        parent_entries = std::mem::take(&mut run.captures);
                        let unchanged = views.len() == 1
                            && driver.inspect_current().as_ref().ok() == Some(binding);
                        run.check_parent_entries(unchanged, &parent_entries, &mut driver);
                    }
                    let delegated = candidate && rehearsal.as_ref().is_some_and(|run| !run.halted);
                    let child_view = views.len() + 1;
                    let mut restored = None;
                    let view = match driver.enter_captured_frame(&frame) {
                        Ok(form) => {
                            let answers: Vec<_> =
                                parent_entries.iter().map(|(_, entry, _)| entry).collect();
                            let scope = match &parent_binding {
                                Some(binding) => {
                                    SavedScope::Mixed(waypoint_browser::RecordedParent {
                                        form: binding,
                                        entries: &answers,
                                    })
                                }
                                None => SavedScope::Frame,
                            };
                            let captured = record_scope(
                                &mut driver,
                                &mut evidence,
                                &mut views,
                                frame.label(),
                                form,
                                scope,
                                rehearsal.as_mut(),
                            );
                            restored = Some(
                                driver
                                    .leave_captured_frame()
                                    .map_err(|error| error.to_string())?,
                            );
                            captured
                        }
                        Err(error) => Err(error.to_string()),
                    };
                    // A child can change its parent even if entry or screenshot
                    // capture failed. Check the original answers on every return.
                    let parent_valid = match (&parent_binding, rehearsal.as_mut()) {
                        (Some(binding), Some(run)) => {
                            let current = restored.or_else(|| driver.inspect_current().ok());
                            run.check_parent_entries(
                                current.as_ref() == Some(binding),
                                &parent_entries,
                                &mut driver,
                            )
                        }
                        _ => true,
                    };
                    if delegated && view.is_ok() && parent_valid {
                        views[0]["verified_frame_view"] = json!(child_view);
                    }
                    if parent_binding.is_some() && delegated {
                        if let Some(run) = rehearsal.as_mut() {
                            if let Err(error) = &view {
                                if parent_valid {
                                    run.stop_capture(views.len(), error);
                                }
                            } else {
                                finalize_mixed_review(
                                    evidence.directory,
                                    &mut views,
                                    &run.fields,
                                    parent_valid,
                                );
                            }
                        }
                    }
                    match view {
                        Ok(()) => {}
                        Err(error) => {
                            uninspected += 1;
                            notices.push(bounded_text(&error));
                        }
                    }
                }
            }
            Err(error) => {
                truncated = true;
                notices.push(bounded_text(&error.to_string()));
            }
        }
        if let Some(run) = rehearsal.as_mut() {
            run.finish_frame_inspection(&views, !truncated && uninspected == 0);
        }
        let report = driver
            .rehearsal_replay_report()
            .map_err(|error| error.to_string())?;
        Ok(
            json!({"source_attempt":source.attempt_id,"manifest_sha256":manifest_sha256,
            "views":views,"uninspected_frames":uninspected,"truncated":truncated,"notices":notices,
            "replay":{"served":report["served"],"blocked":report["blocked"],"blocked_reasons":report["blocked_reasons"],
                "network_isolation":report["network_isolation"],"isolation_recheck":report["isolation_recheck"],
                "refused_request_samples":report["refused_request_samples"],"omitted_refusal_samples":report["omitted_refusal_samples"],
                "cached_non_read_replies":report["cached_non_read_replies"],"unreplayed_transports":report["unreplayed_transports"],
                "unmanaged_child_sessions":report["unmanaged_child_sessions"],"unsupported_targets":report["unsupported_targets"],
                "related_pages":report["related_pages"],
                "worker_targets":report["worker_targets"],"worker_startup_interruptions":report["worker_startup_interruptions"],
                "interrupted_worker_samples":report["interrupted_worker_samples"],
                "transport_lifetimes":report["transport_lifetimes"],
                "server_validation":report["server_validation"],"external_delivery":report["external_delivery"]}}),
        )
    })();
    let close = driver
        .execute(&BrowserCommand::Close)
        .map_err(|error| error.to_string());
    let mut result = result;
    if let Some(rehearsal) = rehearsal {
        let record = rehearsal.finish(evidence.bytes);
        if let Ok(result) = &mut result {
            result["rehearsal"] = record;
            if source.candidate_snapshot_sha256.is_some() {
                result["retained_screenshot_digests"] = json!(evidence.digests);
            }
        }
    }
    if let Err(cleanup) = close {
        return Err(match result {
            Ok(_) => cleanup,
            Err(error) => format!("{error}; cleanup: {cleanup}"),
        });
    }
    result
}

#[cfg(any(windows, test))]
fn single_empty_page(views: &[Value]) -> bool {
    let [page] = views else {
        return false;
    };
    page["kind"] == "page"
        && page["scope_view"] == 1
        && page["section"] == 1
        && page["field_count"] == 0
        && page["wall_count"] == 0
        && page["independent_entry"]["blocked"].as_bool() == Some(false)
}

#[cfg(windows)]
const REVIEW_MEMORY_WAIT: std::time::Duration = std::time::Duration::from_secs(45);
#[cfg(all(windows, test))]
thread_local! {
    static TEST_FIELD_MEMORY_REFUSALS: std::cell::RefCell<std::collections::BTreeSet<usize>> =
        const { std::cell::RefCell::new(std::collections::BTreeSet::new()) };
}
/// Complete a child review only after returning to the original parent.
#[cfg(windows)]
fn finalize_mixed_review(folder: &Path, views: &mut [Value], fields: &[Value], parent_valid: bool) {
    let Some(last) = views.last_mut() else { return };
    if last["final_summary"]["status"] != "answers_verified" {
        return;
    }
    last["final_summary"]["verified_parent_view"] = json!(1);
    let valid = parent_valid
        && crate::attempt_record::verify_final_review_images(folder, views, fields).is_ok();
    let last = views.last_mut().unwrap();
    last["final_review"] = json!(valid);
    if !valid {
        let summary = &mut last["final_summary"];
        summary
            .as_object_mut()
            .unwrap()
            .remove("verified_parent_view");
        summary["status"] = json!("pending_manual_review");
        summary["reason"] = json!(if parent_valid {
            "mixed_review_evidence_incomplete"
        } else {
            "field_changed"
        });
    }
}

/// Share the isolated replay budget with the capture worker and local model.
/// A checked-history holdout was still verifying required fields at 45 minutes.
#[cfg(windows)]
pub(crate) const REHEARSAL_SECONDS: u64 = waypoint_browser::rehearsal::MAX_SESSION_SECONDS;
const VIEW_FIELD_LIMIT: usize = 40;

#[cfg(windows)]
enum SavedScope<'a> {
    Page,
    Frame,
    Mixed(waypoint_browser::RecordedParent<'a>),
}

#[cfg(windows)]
fn record_scope(
    driver: &mut waypoint_browser::CdpDriver,
    evidence: &mut ScreenshotArchive<'_>,
    views: &mut Vec<Value>,
    label: &str,
    mut form: waypoint_applications::driver::LiveForm,
    scope: SavedScope<'_>,
    mut rehearsal: Option<&mut Rehearsal<'_>>,
) -> Result<(), String> {
    use waypoint_browser::{
        RecordedDocumentTransition, RecordedSectionOutcome, RecordedViewDocument,
    };
    let embedded = !matches!(scope, SavedScope::Page);
    let first_view = views.len() + 1;
    let mixed = matches!(scope, SavedScope::Mixed(_));
    let first_entry = if mixed {
        0
    } else {
        rehearsal.as_ref().map_or(0, |run| run.fields.len())
    };
    let mut document_transitions: Vec<RecordedDocumentTransition> = Vec::new();
    let mut prior = Vec::new();
    let mut pending: Option<(usize, String, Option<RecordedDocumentTransition>)> = None;
    let mut pending_dialog: Option<usize> = None;
    let mut item_list: Option<Box<RecordedViewDocument>> = None;
    let mut section = 1;
    let mut section_dialogs = crate::dialog_planning::SectionDialogs::default();
    if let Some(rehearsal) = rehearsal.as_deref_mut() {
        if !mixed {
            rehearsal.summary_attachments.clear();
        }
        rehearsal.captures.clear();
        rehearsal.contact_review = None;
        rehearsal.previous_history = None;
        rehearsal.open_dropdown = None;
    }
    loop {
        let view = views.len() + 1;
        let ordering = if item_list.is_none()
            && rehearsal
                .as_deref()
                .is_some_and(|run| run.model_entry_order)
            && form.schema.fields.len() > 1
        {
            Some(
                driver
                    .recorded_view_document(&form)
                    .map_err(|error| error.to_string())?,
            )
        } else {
            None
        };
        let capture = capture_view(
            driver,
            evidence,
            label,
            form.clone(),
            embedded,
            item_list.as_deref().or(ordering.as_ref()),
        );
        let (mut capture, image) = match capture {
            Ok(capture) => capture,
            Err(error) => {
                let Some(rehearsal) = rehearsal.as_deref_mut().filter(|_| view > first_view) else {
                    return Err(error);
                };
                let capture_reason = bounded_text(&error);
                if pending_dialog.take().is_some() {
                    if let Some(record) = rehearsal.dialogs.last_mut() {
                        record["followup_capture"] = json!("unavailable");
                        record["capture_reason"] = json!(capture_reason);
                    }
                } else {
                    rehearsal.stop_capture(view - 1, &error);
                }
                rehearsal.halted = true;
                return Ok(());
            }
        };
        if let Some(rehearsal) = rehearsal.as_deref_mut() {
            if pending_dialog.take().is_some() {
                capture["after_dialog"] = json!(true);
                if let Some(record) = rehearsal.dialogs.last_mut() {
                    record["followup_capture"] = json!("saved");
                }
            }
            capture["scope_view"] = json!(first_view);
            capture["section"] = json!(section);
            if let Some((from, control, document_transition)) = pending.take() {
                let mut record = json!({"view":from,"status":"advanced","to":view,"control":bounded_text(&control)});
                if matches!(scope, SavedScope::Mixed(_)) {
                    record["rechecked_parent_view"] = json!(1);
                }
                if let Some(proof) = document_transition {
                    record["document_transition"] = json!(proof);
                }
                rehearsal.sections.push(record);
            }
        }
        views.push(capture);
        let Some(rehearsal) = rehearsal.as_deref_mut() else {
            return Ok(());
        };
        if rehearsal.halted {
            return Ok(());
        }
        if rehearsal.stop_at_deadline(view) {
            return Ok(());
        }
        let blocked = form.independent_field_entry_blocked();
        if blocked || (form.schema.fields.is_empty() && item_list.is_none()) {
            if let Some(next) =
                rehearsal.resolve_dialog(driver, evidence, view, &form, &mut section_dialogs)
            {
                pending_dialog = Some(view);
                rehearsal.previous_history = None;
                form = next;
                continue;
            }
            if !blocked {
                return Ok(());
            }
            rehearsal.halted = true;
            rehearsal.sections.push(json!({"view":view,"status":"stopped","reason":"page_needs_review","barriers":form.independent_field_barriers()}));
            return Ok(());
        }
        let before_entry = if item_list.is_none()
            && !mixed
            && rehearsal
                .vision
                .model
                .as_ref()
                .is_some_and(|model| model.uses_strata())
        {
            driver
                .recorded_section_baseline(&form)
                .map_err(|error| error.to_string())?
        } else {
            None
        };
        let previous_entry_count = rehearsal.fields.len();
        let continuation = if item_list.is_some() {
            None
        } else {
            rehearsal.exercise(
                driver,
                evidence,
                view,
                &form,
                ordering.as_ref().map(|doc| (doc, image.as_str())),
            )
        };
        if rehearsal.halted {
            return Ok(());
        }
        if let Some(next) = continuation {
            rehearsal.conditionals += 1;
            rehearsal.sections.push(json!({"view":view,"status":"conditional_reinspection","next_view":views.len()+1,
                "previous_fields":form.schema.fields.len(),"inspected_fields":next.schema.fields.len(),
                "schema_sha256":waypoint_domain::sha256_hex(next.schema.schema_hash_input().as_bytes())}));
            prior.push(form);
            form = next;
            continue;
        }
        if let Some(selector) = rehearsal.open_dropdown.take() {
            let label = form
                .schema
                .fields
                .iter()
                .find(|field| field.selector == selector)
                .map(|field| bounded_text(&field.label));
            rehearsal
                .sections
                .push(json!({"view":view,"status":"stopped",
                "reason":"dropdown_answer_unverified","capture_reason":label}));
            rehearsal.halted = true;
            return Ok(());
        }
        if rehearsal.stop_at_deadline(view) {
            return Ok(());
        }
        for (index, capture, _) in &rehearsal.captures {
            let entry = &rehearsal.fields[*index];
            if entry["status"] == "visually_matched" {
                if let Some(sha256) = entry["attachment"]["sha256"].as_str() {
                    rehearsal
                        .summary_attachments
                        .entry(*index - first_entry)
                        .or_insert_with(|| {
                            driver
                                .capture_recorded_attachment_witness(capture, sha256)
                                .map_err(|error| bounded_text(&error.to_string()))
                        });
                }
            }
        }
        let verified: Vec<_> = rehearsal
            .captures
            .iter()
            .map(|(_, capture, _)| capture)
            .collect();
        let mut reviewer = RehearsalSectionReview {
            before_entry: before_entry.filter(|_| {
                let new_entries = &rehearsal.fields[previous_entry_count..];
                !new_entries.is_empty()
                    && new_entries.iter().all(|entry| {
                        entry["view"] == view
                            && entry["status"] == "visually_matched"
                            && entry["native_verified"] == true
                    })
            }),
            vision: &mut rehearsal.vision,
            evidence,
            plans: &mut rehearsal.navigation_plans,
            view,
            item_list_image: item_list.as_ref().map(|_| image.as_str()),
        };
        let advance = match (&scope, &item_list) {
            (SavedScope::Mixed(parent), None) => {
                driver.advance_mixed_child_planned(*parent, &form, &prior, &verified, &mut reviewer)
            }
            (_, Some(document)) => {
                driver.advance_recorded_item_list(&form, document, &mut reviewer)
            }
            (_, None) => driver.advance_recorded_section_planned(
                &form,
                &prior,
                &verified,
                true,
                &mut reviewer,
            ),
        };
        match advance {
            Ok(RecordedSectionOutcome::Advanced {
                label: control,
                form: next,
                document_transition,
                read_only_document,
            }) => {
                if let Some(proof) = &document_transition {
                    if (item_list.is_some() || read_only_document.is_some())
                        && proof.revisits(&document_transitions)
                    {
                        rehearsal
                            .sections
                            .push(json!({"view":view,"status":"stopped",
                            "reason":"repeated_item_route","document_transition":proof}));
                        rehearsal.halted = true;
                        return Ok(());
                    }
                    prior.clear();
                    document_transitions.push(proof.clone());
                } else {
                    prior.push(form);
                }
                rehearsal.previous_history = document_transition
                    .as_ref()
                    .filter(|_| item_list.is_none() && read_only_document.is_none())
                    .and_then(|proof| rehearsal.bind_previous_history(proof));
                section += 1;
                pending = Some((view, control, document_transition));
                item_list = read_only_document;
                form = next;
                rehearsal.captures.clear();
                rehearsal.contact_review = None;
                section_dialogs = crate::dialog_planning::SectionDialogs::default();
            }
            Ok(RecordedSectionOutcome::ReviewRequired {
                reason,
                form,
                image,
                summary,
                document_transition,
                document,
            }) => {
                let mut transition = json!({"view":view,"status":"stopped","reason":reason});
                if let Some(proof) = document_transition {
                    transition["document_transition"] = json!(proof);
                    document_transitions.push(proof);
                }
                match save_review_observation(
                    evidence,
                    label,
                    &form,
                    &image,
                    embedded,
                    (first_view, section, view),
                ) {
                    Ok(mut captured) => {
                        if let Some(summary) = summary {
                            if mixed {
                                transition["rechecked_parent_view"] = json!(1);
                            }
                            // Choose one whole-page reading before seeing the model's answer.
                            // Field-detail trials must not change the summary input.
                            let zoom = if summary
                                .as_ref()
                                .is_ok_and(|s| s.document_image_size().is_none())
                                && rehearsal
                                    .vision
                                    .model
                                    .as_ref()
                                    .is_some_and(|model| model.uses_strata())
                            {
                                crate::recorded_pixels::zoom_summary(&image)?
                            } else {
                                None
                            };
                            let overview = zoom
                                .as_deref()
                                .map(|pixels| evidence.save(pixels))
                                .transpose()?;
                            let mut report = crate::recorded_summary::inspect(
                                driver,
                                &form,
                                zoom.as_deref().unwrap_or(&image),
                                summary,
                                crate::recorded_summary::PreparedSummary {
                                    entries: &rehearsal.fields[first_entry..],
                                    attachments: &rehearsal.summary_attachments,
                                    transitions: &document_transitions,
                                },
                                |image| evidence.save(image),
                                |input| rehearsal.vision.read_summary(input),
                            );
                            if let Some((image, sha256)) = overview {
                                report["overview_image"] = json!({"image":image,"sha256":sha256,
                                    "layout":"white_margin_2x","selection":"automatic",
                                    "source_sha256":captured["sha256"]});
                            }
                            captured["final_review"] =
                                json!(!mixed && report["status"] == "answers_verified");
                            captured["final_summary"] = report;
                        }
                        match driver.verify_recorded_view_document(&document) {
                            Ok(()) => record_document_evidence(&mut captured, &document),
                            Err(error) => {
                                let reason = bounded_text(&error.to_string());
                                transition["capture_reason"] = json!(reason);
                                captured["final_review"] = json!(false);
                                if let Some(summary) = captured.get_mut("final_summary") {
                                    summary["native_revalidated"] = json!(false);
                                    summary["status"] = json!("pending_manual_review");
                                    summary["reason"] = json!(reason);
                                }
                            }
                        }
                        views.push(captured);
                        transition["review_view"] = json!(views.len());
                    }
                    Err(error) => transition["capture_reason"] = json!(bounded_text(&error)),
                }
                rehearsal.sections.push(transition);
                rehearsal.halted = true;
                return Ok(());
            }
            Ok(RecordedSectionOutcome::Stopped(reason)) => {
                rehearsal.record_section_stop(view, reason, &form.schema.fields);
                return Ok(());
            }
            Err(_) => {
                rehearsal.sections.push(
                    json!({"view":view,"status":"stopped","reason":"verification_unavailable"}),
                );
                rehearsal.halted = true;
                return Ok(());
            }
        }
    }
}

#[cfg(windows)]
const SAMPLE_PDF: &[u8] = include_bytes!("rehearsal-sample.pdf");
#[cfg(windows)]
const SAMPLE_COVER_PDF: &[u8] = include_bytes!("rehearsal-cover-letter.pdf");
#[cfg(windows)]
const SAMPLE_RESUME: &str = "sample-resume.pdf";
#[cfg(windows)]
const SAMPLE_COVER: &str = "sample-cover-letter.pdf";

#[cfg(windows)]
fn sample_attachment_bytes(name: &str) -> Option<&'static [u8]> {
    match name {
        SAMPLE_RESUME => Some(SAMPLE_PDF),
        SAMPLE_COVER => Some(SAMPLE_COVER_PDF),
        _ => None,
    }
}

#[cfg(windows)]
fn stage_sample_attachments(
    screenshots: &Path,
) -> Result<waypoint_browser::rehearsal::RehearsalAttachments, String> {
    let attempt = screenshots
        .parent()
        .ok_or("Rehearsal record is unavailable")?;
    directory(attempt)?;
    let root = attempt.join("rehearsal-attachments");
    fs::create_dir(&root).map_err(|_| "Cannot create sample attachment folder")?;
    let mut files = std::collections::BTreeMap::new();
    for (name, bytes) in [
        (SAMPLE_RESUME, SAMPLE_PDF),
        (SAMPLE_COVER, SAMPLE_COVER_PDF),
    ] {
        use std::io::Write;
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(root.join(name))
            .and_then(|mut file| file.write_all(bytes))
            .map_err(|_| "Cannot preserve sample attachment")?;
        files.insert(name.to_owned(), waypoint_domain::sha256_hex(bytes));
    }
    Ok(waypoint_browser::rehearsal::RehearsalAttachments { root, files })
}

#[cfg(windows)]
struct RehearsalVision<'a> {
    model: Option<crate::visual_review::RecordedModel<'a>>,
    identity: Value,
    targets: Vec<Value>,
    deadline: std::time::Instant,
}

#[cfg(windows)]
fn rehearsal_inference_timing(started: std::time::Instant, deadline: std::time::Instant) -> Value {
    let ended = std::time::Instant::now();
    json!({
        "elapsed_ms":ended.saturating_duration_since(started).as_millis(),
        "remaining_before_ms":deadline.saturating_duration_since(started).as_millis(),
        "remaining_after_ms":deadline.saturating_duration_since(ended).as_millis(),
        "deadline_reached":ended >= deadline,
    })
}

#[cfg(windows)]
struct RehearsalSectionReview<'a, 'b, 'runtime> {
    before_entry: Option<waypoint_browser::RecordedSectionBaseline>,
    vision: &'a mut RehearsalVision<'runtime>,
    evidence: &'a mut ScreenshotArchive<'b>,
    plans: &'a mut Vec<Value>,
    view: usize,
    item_list_image: Option<&'a str>,
}

#[cfg(windows)]
impl waypoint_browser::RecordedSectionReviewer for RehearsalSectionReview<'_, '_, '_> {
    fn before_entry(&self) -> Option<&waypoint_browser::RecordedSectionBaseline> {
        self.before_entry.as_ref()
    }

    fn choose(
        &mut self,
        form: &waypoint_applications::driver::LiveForm,
        options: &[waypoint_browser::RecordedSectionOption],
        capture: &mut dyn FnMut() -> Result<String, waypoint_applications::driver::DriverError>,
    ) -> Result<
        Option<waypoint_browser::RecordedSectionChoice>,
        waypoint_applications::driver::DriverError,
    > {
        let mut receipt = json!({"view":self.view,"status":"needs_review","controls":options,
            "schema_sha256":waypoint_domain::sha256_hex(form.schema.schema_hash_input().as_bytes())});
        let started = std::time::Instant::now();
        let plan = crate::runtime_memory::check().and_then(|_| {
            if std::time::Instant::now() >= self.vision.deadline {
                return Err("Navigation time budget reached".into());
            }
            let model = self
                .vision
                .model
                .as_mut()
                .ok_or("The local model needs review")?;
            let current;
            let page = if model.uses_strata() {
                current = capture().map_err(|error| error.to_string())?;
                let (image, sha256) = self.evidence.save(&current)?;
                receipt["decision_image"] = json!({"image":image,"sha256":sha256});
                Some(current.as_str())
            } else {
                self.item_list_image
            };
            crate::visual_review::propose_recorded_section(model, form, options, page)
        });
        let choice = match plan {
            Ok(plan) => {
                receipt["observation"] = plan.observation;
                receipt["native_completion"] = json!(plan.native_completion);
                if let Some(choice) = plan.choice {
                    receipt["status"] = json!("proposed");
                    receipt["choice"] = json!(choice);
                }
                plan.choice
            }
            Err(reason) => {
                receipt["reason"] = json!(bounded_text(&reason));
                None
            }
        };
        receipt["timing"] = rehearsal_inference_timing(started, self.vision.deadline);
        self.plans.push(receipt);
        Ok(choice)
    }

    fn verify(
        &mut self,
        target: &waypoint_browser::RecordedTargetCapture,
    ) -> Result<(), waypoint_applications::driver::DriverError> {
        self.vision
            .review_target(self.evidence, self.view, "before_section", target)
    }
}

#[cfg(windows)]
impl<'a> RehearsalVision<'a> {
    fn read_summary(
        &mut self,
        input: crate::recorded_summary::SummaryVisual<'_>,
    ) -> Result<Value, String> {
        crate::runtime_memory::check()?;
        let model = self.model.as_mut().ok_or("The local model needs review")?;
        crate::visual_review::inspect_recorded_summary_image(model, input)
    }

    fn research_issue(
        &mut self,
        directory: &Path,
        profile: &Value,
        context: &str,
    ) -> Result<Value, String> {
        crate::runtime_memory::check()?;
        let model = self.model.as_mut().ok_or("The local model needs review")?;
        crate::visual_review::research_recorded_issue(model, directory, profile, context)
    }
    fn plan_history(
        &mut self,
        fields: &[waypoint_applications::form_mapping::FormField],
        records: &[crate::candidate_history::SelectedRecord],
        previous: Option<&crate::history_batch::PreviousSectionHistory>,
    ) -> Result<Value, String> {
        crate::runtime_memory::check()?;
        let model = self.model.as_mut().ok_or("The local model needs review")?;
        crate::visual_review::propose_recorded_history(
            model,
            fields,
            records,
            previous,
            self.deadline,
        )
    }
    fn plan_profile(
        &mut self,
        form: &waypoint_applications::driver::LiveForm,
        profile: &Value,
        scope: &crate::suggestions::ContactPlanningScope,
    ) -> Result<crate::visual_review::RecordedFactPlan, String> {
        crate::runtime_memory::check()?;
        let model = self.model.as_mut().ok_or("The local model needs review")?;
        Ok(crate::visual_review::propose_recorded_facts(
            model, form, profile, scope,
        ))
    }

    fn plan_qualifications(
        &mut self,
        fields: &[waypoint_applications::form_mapping::FormField],
        facts: &crate::rehearsal_facts::Snapshot,
    ) -> Result<Value, String> {
        crate::runtime_memory::check()?;
        let model = self.model.as_mut().ok_or("The local model needs review")?;
        crate::visual_review::propose_recorded_qualifications(model, fields, facts)
    }

    fn plan_attachments(
        &mut self,
        schema: &waypoint_applications::form_mapping::FormSchema,
        documents: &[crate::attachment_mapping::DocumentOption<'_>],
    ) -> Result<crate::attachment_mapping::Plan, String> {
        crate::runtime_memory::check()?;
        let model = self.model.as_mut().ok_or("The local model needs review")?;
        crate::visual_review::propose_recorded_attachments(model, schema, documents)
    }

    fn manual(deadline: std::time::Instant) -> Self {
        Self {
            model: None,
            identity: Value::Null,
            targets: Vec::new(),
            deadline,
        }
    }

    fn owned_guard(deadline: std::time::Instant) -> crate::visual_review::RequestGuard {
        std::sync::Arc::new(move || {
            if std::time::Instant::now() >= deadline {
                return Err("The rehearsal time budget was reached".into());
            }
            crate::runtime_memory::check()
        })
    }

    fn native(
        client: &'a mut waypoint_inference::llama_cpp::LlamaCppInference,
        deadline: std::time::Instant,
    ) -> Self {
        let guard = Self::owned_guard(deadline);
        Self {
            model: Some(crate::visual_review::RecordedModel::native(client, guard)),
            identity: json!({"engine":"llama.cpp"}),
            targets: Vec::new(),
            deadline,
        }
    }

    fn review_target(
        &mut self,
        evidence: &mut ScreenshotArchive<'_>,
        view: usize,
        phase: &str,
        target: &waypoint_browser::RecordedTargetCapture,
    ) -> Result<(), waypoint_applications::driver::DriverError> {
        use crate::visual_review::RecordedVisionOutcome;
        let refused = || {
            waypoint_applications::driver::DriverError(
                "Visual inspection needs review before this action".into(),
            )
        };
        if std::time::Instant::now() >= self.deadline {
            return Err(refused());
        }
        let mut record = json!({"view":view,"phase":phase,"label":bounded_text(target.label()),"kind":target.kind(),"status":"visual_unavailable"});
        if let Some(group) = target.file_group_label() {
            record["native_file_group_label"] = json!(group);
        }
        let saved = evidence.save(target.image());
        match &saved {
            Ok((image, digest)) => {
                record["image"] = json!(image);
                record["sha256"] = json!(digest);
            }
            Err(reason) => record["retention_reason"] = json!(bounded_text(reason)),
        }
        if let Some(error) = target.detail_error() {
            record["detail_capture_error"] = json!(bounded_text(error));
        }
        let detail_saved = match target.detail_image() {
            Some(image) => match evidence.save(image) {
                Ok((image, digest)) => {
                    record["detail_image"] = json!(image);
                    record["detail_sha256"] = json!(digest);
                    true
                }
                Err(reason) => {
                    record["detail_capture_error"] = json!(bounded_text(&reason));
                    false
                }
            },
            None => true,
        };
        let started = std::time::Instant::now();
        let (outcome, transcription) = if let (Some(model), Ok(_), Ok(())) = (
            self.model.as_mut(),
            if detail_saved {
                saved
            } else {
                Err("Detail evidence unavailable".into())
            },
            crate::runtime_memory::check(),
        ) {
            crate::visual_review::review_recorded_target(model, target, |image, label| {
                let (image, digest) = evidence.save(image)?;
                record["focused_image"] =
                    json!({"image":image,"sha256":digest,"label_bounds":label});
                Ok(())
            })
        } else {
            (RecordedVisionOutcome::Stopped, None)
        };
        let accepted = matches!(outcome, RecordedVisionOutcome::Matched);
        record["status"] = json!(recorded_vision_status(outcome));
        record["timing"] = rehearsal_inference_timing(started, self.deadline);
        let reason = transcription
            .as_ref()
            .and_then(|report| report["failure_reason"].as_str())
            .map(bounded_text);
        if let Some(transcription) = transcription {
            record["transcription"] = transcription;
        }
        self.targets.push(record);
        if accepted {
            Ok(())
        } else {
            Err(reason
                .map(waypoint_applications::driver::DriverError)
                .unwrap_or_else(refused))
        }
    }

    fn review_field(
        &mut self,
        capture: &waypoint_browser::RecordedFieldCapture,
        retain_focused_image: impl FnMut(&str, [f64; 4]) -> Result<(), String>,
    ) -> Result<(&'static str, Option<Value>), String> {
        crate::runtime_memory::check()?;
        let model = self
            .model
            .as_mut()
            .ok_or("Local vision model unavailable")?;
        let (outcome, transcription) =
            crate::visual_review::review_recorded_field(model, capture, retain_focused_image)?;
        Ok((recorded_vision_status(outcome), transcription))
    }

    fn review_entered_field(
        &mut self,
        driver: &mut waypoint_browser::CdpDriver,
        capture: &mut waypoint_browser::RecordedFieldCapture,
        evidence: &mut ScreenshotArchive<'_>,
        index: usize,
        replay_before: Option<&Value>,
        result: &mut Value,
    ) {
        let mut recovered = false;
        #[cfg(not(test))]
        let admission = crate::runtime_memory::sample();
        #[cfg(test)]
        let admission = if TEST_FIELD_MEMORY_REFUSALS
            .with(|entries| entries.borrow_mut().remove(&(index + 1)))
        {
            Err(crate::runtime_memory::InferenceMemoryRefusal::Pressure {
                available: 3 * 1024_u64.pow(3),
                required: crate::runtime_memory::reserve_bytes(40 * 1024_u64.pow(3)),
            })
        } else {
            crate::runtime_memory::sample()
        };
        if let Err(refusal) = admission {
            result["review_reason"] = json!(bounded_text(&refusal.to_string()));
            // A request that was already issued can still be running. Only
            // a known admission refusal before review permits this recovery.
            if !matches!(
                refusal,
                crate::runtime_memory::InferenceMemoryRefusal::Pressure { .. }
            ) || self.model.is_none()
            {
                return;
            }
            // Each entry has its own immutable initial record and recapture.
            // The remaining workflow deadline limits every recovery.
            let initial = json!({
                "scope": "entered_field_before_visual_review",
                "field": result,
                "reason": "memory_pressure",
            });
            let initial_archive = match archive_candidate_answers(
                evidence.directory,
                "recovery",
                index + 1,
                "entries",
                &initial,
            ) {
                Ok(value) => value,
                Err(reason) => {
                    result["visual_recovery"] =
                        json!({"status":"evidence_unavailable","reason":reason});
                    return;
                }
            };
            let started = std::time::Instant::now();
            let wait = REVIEW_MEMORY_WAIT.min(self.deadline.saturating_duration_since(started));
            let outcome = recover_field_observation(driver, capture, replay_before, || {
                wait_for_review_memory(crate::runtime_memory::sample, wait)
            })
            .and_then(|()| save_field_images(evidence, capture, result));
            result["visual_recovery"] = json!({
                "status": "stopped",
                "initial_archive": initial_archive,
                "elapsed_ms": started.elapsed().as_millis(),
            });
            match outcome {
                Ok(()) => {
                    if let Some(field) = result.as_object_mut() {
                        field.remove("review_reason");
                    }
                    recovered = true;
                }
                Err(reason) => {
                    result["visual_recovery"]["reason"] = json!(bounded_text(&reason));
                    result["review_reason"] = json!(bounded_text(&reason));
                    return;
                }
            }
        }
        let started = std::time::Instant::now();
        let review = self.review_field(capture, |image, label_bounds| {
            let (name, sha256) = evidence.save(image)?;
            result["focused_image"] =
                json!({"image":name,"sha256":sha256,"label_bounds":label_bounds});
            Ok(())
        });
        match review {
            Ok((status, transcription)) => {
                result["status"] = json!(status);
                if let Some(transcription) = transcription {
                    if let Some(reason) = transcription["failure_reason"].as_str() {
                        result["review_reason"] = json!(bounded_text(reason));
                    }
                    result["transcription"] = transcription;
                }
            }
            Err(reason) => result["review_reason"] = json!(bounded_text(&reason)),
        }
        result["visual_review_timing"] = rehearsal_inference_timing(started, self.deadline);
        if result["status"] == "visual_unavailable"
            && result["review_reason"].is_null()
            && result["visual_review_timing"]["deadline_reached"] == true
        {
            result["review_reason"] = json!("The rehearsal time budget was reached");
        }
        if recovered {
            let current = driver
                .verify_recorded_field_observation(capture)
                .map_err(|error| error.to_string())
                .and_then(|()| verify_recovery_replay(driver, replay_before));
            if let Err(reason) = current {
                invalidate_entry(result);
                result["review_reason"] = json!(bounded_text(&reason));
            }
            result["visual_recovery"]["status"] =
                json!(if result["status"] == "visually_matched" {
                    "verified"
                } else {
                    "stopped"
                });
        }
    }
}

#[cfg(windows)]
fn recorded_vision_status(outcome: crate::visual_review::RecordedVisionOutcome) -> &'static str {
    use crate::visual_review::RecordedVisionOutcome;
    match outcome {
        RecordedVisionOutcome::Matched => "visually_matched",
        RecordedVisionOutcome::Difference => "visual_difference",
        RecordedVisionOutcome::Unobserved => "visual_unobserved",
        RecordedVisionOutcome::Failed => "visual_review_failed",
        RecordedVisionOutcome::Stopped => "visual_unavailable",
    }
}

/// Activity observed during entry and its visual/native review, not causality,
/// server acceptance, or a complete inventory of browser/network channels.
#[cfg(any(windows, test))]
fn observed_replay_activity(before: Option<&Value>, after: Option<&Value>) -> Value {
    let unavailable = || serde_json::json!({"status":"unavailable","reason":"replay_counters_unavailable_or_changed"});
    let (Some(before), Some(after)) = (before, after) else {
        return unavailable();
    };
    if [before, after]
        .iter()
        .any(|report| report["schema"] != 1 || report["mode"] != "offline_response_replay")
    {
        return unavailable();
    }
    let mut delta = serde_json::Map::new();
    for key in [
        "served",
        "blocked",
        "cached_non_read_replies",
        "unreplayed_transports",
        "unmanaged_child_sessions",
        "worker_startup_interruptions",
    ] {
        let Some(value) = before[key]
            .as_u64()
            .zip(after[key].as_u64())
            .and_then(|(before, after)| after.checked_sub(before))
        else {
            return unavailable();
        };
        delta.insert(key.to_owned(), value.into());
    }
    serde_json::json!({"status":"observed","scope":"entry_and_review_interval","delta":delta})
}

#[cfg(windows)]
fn verify_recovery_replay(
    driver: &mut waypoint_browser::CdpDriver,
    before: Option<&Value>,
) -> Result<(), String> {
    let current = driver
        .rehearsal_replay_report()
        .map_err(|e| e.to_string())?;
    let activity = observed_replay_activity(before, Some(&current));
    if activity["status"] != "observed"
        || ![
            "blocked",
            "cached_non_read_replies",
            "unreplayed_transports",
            "unmanaged_child_sessions",
        ]
        .iter()
        .all(|key| activity["delta"][key] == 0)
        || !current["unsupported_targets"].is_object()
        || !waypoint_browser::CdpDriver::replay_transport_observation_is_clear(&current)
        || current["worker_targets"]["status"] != "observed"
        || current["worker_targets"]["omitted"] != 0
        || current["worker_startup_interruptions"] != 0
        || !before.is_some_and(|report| {
            report["unsupported_targets"] == current["unsupported_targets"]
                && report["worker_targets"] == current["worker_targets"]
                && report["worker_startup_interruptions"] == 0
                && waypoint_browser::CdpDriver::replay_transport_observation_is_clear(report)
        })
    {
        return Err("Saved-page request activity changed or could not be verified".into());
    }
    Ok(())
}

#[cfg(windows)]
fn recover_field_observation(
    driver: &mut waypoint_browser::CdpDriver,
    capture: &mut waypoint_browser::RecordedFieldCapture,
    replay_before: Option<&Value>,
    wait: impl FnOnce() -> Result<(), crate::runtime_memory::InferenceMemoryRefusal>,
) -> Result<(), String> {
    verify_recovery_replay(driver, replay_before)?;
    wait().map_err(|error| error.to_string())?;
    verify_recovery_replay(driver, replay_before)?;
    driver
        .refresh_recorded_field_observation(capture)
        .map_err(|error| error.to_string())?;
    verify_recovery_replay(driver, replay_before)
}

#[cfg(any(windows, test))]
fn wait_for_review_memory(
    mut sample: impl FnMut() -> Result<(), crate::runtime_memory::InferenceMemoryRefusal>,
    limit: std::time::Duration,
) -> Result<(), crate::runtime_memory::InferenceMemoryRefusal> {
    use crate::runtime_memory::InferenceMemoryRefusal;
    use std::time::{Duration, Instant};
    let started = Instant::now();
    loop {
        let result = sample();
        let remaining = limit.saturating_sub(started.elapsed());
        if !matches!(result, Err(InferenceMemoryRefusal::Pressure { .. })) || remaining.is_zero() {
            return result;
        }
        std::thread::sleep(remaining.min(Duration::from_secs(1)));
    }
}

#[cfg(windows)]
fn archive_history(
    screenshots: &Path,
    index: usize,
    kind: &str,
    value: &Value,
) -> Result<Value, String> {
    archive_candidate_answers(screenshots, "history", index, kind, value)
}

pub(crate) const MAX_ARCHIVED_ANSWER_BYTES: usize = 512 * 1024;

#[cfg(windows)]
fn archive_candidate_answers(
    screenshots: &Path,
    category: &str,
    index: usize,
    kind: &str,
    value: &Value,
) -> Result<Value, String> {
    use std::io::Write;
    if !matches!(category, "history" | "facts" | "progress" | "recovery")
        || !matches!(kind, "plan" | "entries")
        || index == 0
    {
        return Err("Invalid history archive identity".into());
    }
    let parent = screenshots
        .parent()
        .ok_or("History record directory is unavailable")?;
    directory(parent)?;
    let folder = parent.join("answers");
    if !folder.exists() {
        fs::create_dir(&folder).map_err(|_| "Cannot create history answers folder")?;
    }
    directory(&folder)?;
    let bytes = serde_json::to_vec(value).map_err(|_| "Cannot encode history answer evidence")?;
    if bytes.len() > MAX_ARCHIVED_ANSWER_BYTES {
        return Err("History answer evidence exceeds its limit".into());
    }
    let name = format!("{category}-{kind}-{index:03}.json");
    let mut file = tempfile::NamedTempFile::new_in(&folder)
        .map_err(|_| "Cannot stage history answer evidence")?;
    file.write_all(&bytes)
        .and_then(|_| file.as_file().sync_all())
        .map_err(|_| "Cannot retain history answer evidence")?;
    file.persist_noclobber(folder.join(&name))
        .map_err(|_| "Cannot create immutable history answer evidence")?;
    Ok(json!({"file":format!("answers/{name}"),"sha256":waypoint_domain::sha256_hex(&bytes)}))
}

#[cfg(windows)]
struct RetainedHistoryPlan {
    input_sha256: String,
    questions: waypoint_browser::RecordedReviewBinding,
    report_index: usize,
}

#[cfg(windows)]
type FieldEvidence = (usize, waypoint_browser::RecordedFieldCapture, bool);

#[cfg(windows)]
fn invalidate_entry(entry: &mut Value) {
    entry["status"] = json!("changed_after_entry");
    entry["native_verified"] = json!(false);
    entry
        .as_object_mut()
        .expect("field record")
        .remove("attachment");
}

#[cfg(windows)]
struct Rehearsal<'a> {
    vision: RehearsalVision<'a>,
    fields: Vec<Value>,
    captures: Vec<FieldEvidence>,
    // Parent witnesses must survive entering the one verified mixed child.
    summary_attachments: std::collections::BTreeMap<
        usize,
        Result<waypoint_browser::RecordedAttachmentWitness, String>,
    >,
    halted: bool,
    sections: Vec<Value>,
    navigation_plans: Vec<Value>,
    dialogs: Vec<Value>,
    conditionals: usize,
    open_dropdown: Option<String>,
    session_duration: std::time::Duration,
    profile: Result<Value, String>,
    contact_review: Option<(String, waypoint_browser::RecordedReviewBinding)>,
    candidate_metadata: Value,
    history: Result<Vec<crate::candidate_history::SelectedRecord>, String>,
    previous_history: Option<(
        crate::history_batch::PreviousSectionHistory,
        waypoint_browser::RecordedDocumentTransition,
    )>,
    history_plans: Vec<Value>,
    retained_history: Option<RetainedHistoryPlan>,
    qualifications: Option<crate::rehearsal_facts::Snapshot>,
    qualification_plans: Vec<Value>,
    privacy_profile: Value,
    candidate_documents: Vec<crate::rehearsal_candidate::SnapshotDocument>,
    candidate_selected: bool,
    attachment_plans: Vec<Value>,
    fact_plans: Vec<Value>,
    model_entry_order: bool,
    progress_checkpoints: Vec<Value>,
    public_research: bool,
    research_notes: Vec<Value>,
}

#[cfg(windows)]
impl<'a> Rehearsal<'a> {
    fn with_vision(
        vision: RehearsalVision<'a>,
        public_research: bool,
        candidate: Option<(crate::rehearsal_candidate::Snapshot, String)>,
        session_duration: std::time::Duration,
    ) -> Self {
        let candidate_metadata = candidate.as_ref().map(|(snapshot,binding)|snapshot.metadata(binding)).unwrap_or_else(||json!({"scope":"bundled_fictional_contact_profile","profile_sha256":waypoint_domain::sha256_hex(include_bytes!("../data/rehearsal-profile.json")),"documents":"bundled_fictional_pdfs"}));
        let candidate_selected = candidate.is_some();
        let candidate_documents = candidate
            .as_ref()
            .map(|(snapshot, _)| snapshot.documents.clone())
            .unwrap_or_default();
        let qualifications = candidate
            .as_ref()
            .and_then(|(snapshot, _)| snapshot.facts.clone());
        let history_raw = candidate
            .as_ref()
            .and_then(|(snapshot, _)| snapshot.history.clone());
        let history = history_raw
            .as_deref()
            .map(crate::candidate_history::reviewed)
            .transpose()
            .map(Option::unwrap_or_default);
        let profile = match candidate {
            Some((snapshot, _)) => Ok(snapshot.contacts),
            None => serde_json::from_str(include_str!("../data/rehearsal-profile.json"))
                .map_err(|_| "The bundled fictional rehearsal profile is invalid".to_owned()),
        };
        let mut privacy_profile = profile.as_ref().cloned().unwrap_or_else(|_| json!({}));
        if let Some(raw) = history_raw {
            privacy_profile["career_history"] = json!(raw);
        }
        if let Some(facts) = &qualifications {
            privacy_profile["reviewed_qualifications"] = json!(facts
                .facts
                .iter()
                .map(|f| f.text.clone())
                .collect::<Vec<_>>());
        }
        let halted = vision.model.is_none() || profile.is_err();
        Self {
            vision,
            fields: Vec::new(),
            captures: Vec::new(),
            summary_attachments: Default::default(),
            halted,
            sections: Vec::new(),
            navigation_plans: Vec::new(),
            dialogs: Vec::new(),
            conditionals: 0,
            open_dropdown: None,
            session_duration,
            profile,
            contact_review: None,
            candidate_metadata,
            history,
            previous_history: None,
            history_plans: Vec::new(),
            retained_history: None,
            qualifications,
            qualification_plans: Vec::new(),
            privacy_profile,
            candidate_documents,
            candidate_selected,
            attachment_plans: Vec::new(),
            fact_plans: Vec::new(),
            model_entry_order: crate::strata_profile::selected(Some("SJS_STRATA_REHEARSAL"))
                .unwrap_or(false)
                && std::env::var("SJS_STRATA_ENTRY_ORDER").as_deref() == Ok("1"),
            progress_checkpoints: Vec::new(),
            public_research,
            research_notes: Vec::new(),
        }
    }

    fn bind_previous_history(
        &self,
        proof: &waypoint_browser::RecordedDocumentTransition,
    ) -> Option<(
        crate::history_batch::PreviousSectionHistory,
        waypoint_browser::RecordedDocumentTransition,
    )> {
        let digest = waypoint_domain::Sha256Digest::of(&serde_json::to_string(proof).ok()?);
        let entries = self
            .captures
            .iter()
            .map(|(index, _, _)| &self.fields[*index]);
        let history = crate::history_batch::PreviousSectionHistory::from_verified_entries(
            entries,
            self.history.as_ref().ok()?,
            &self.candidate_metadata,
            &digest,
        )?;
        Some((history, proof.clone()))
    }

    // Lack of navigation in one scope must not prevent entry in a later
    // frame. Once inspection ends, hand unfinished forms back for review.
    /// Anchor the stop to the last saved view. The failed capture has no image or view ID.
    fn stop_capture(&mut self, last_view: usize, error: &str) {
        self.halted = true;
        self.sections
            .push(json!({"view":last_view, "status":"stopped",
            "reason":"section_capture_failed", "capture_reason":bounded_text(error)}));
    }

    fn finish_frame_inspection(&mut self, views: &[Value], complete: bool) {
        if !complete {
            self.halted = true;
        } else if self.sections.is_empty() && single_empty_page(views) {
            self.record_section_stop(
                1,
                waypoint_browser::RecordedSectionStop::NoEditableFields,
                &[],
            );
            self.halted = true;
        } else if self.sections.last().is_some_and(|step| {
            step["status"] == "stopped" && step["reason"] == "no_forward_control"
        }) {
            self.halted = true;
        }
    }

    fn check_parent_entries(
        &mut self,
        same_document: bool,
        entries: &[FieldEvidence],
        driver: &mut waypoint_browser::CdpDriver,
    ) -> bool {
        let mut valid = same_document;
        for (index, capture, _) in entries {
            if !same_document || driver.verify_recorded_field(capture).is_err() {
                invalidate_entry(&mut self.fields[*index]);
                valid = false;
            }
        }
        if !valid {
            self.halted = true;
            let stop = json!({"view":1,"status":"stopped","reason":"field_changed"});
            if self.sections.last() != Some(&stop) {
                self.sections.push(stop);
            }
        }
        valid
    }

    fn record_section_stop(
        &mut self,
        view: usize,
        reason: waypoint_browser::RecordedSectionStop,
        fields: &[waypoint_applications::form_mapping::FormField],
    ) {
        use waypoint_browser::RecordedSectionStop::*;

        if matches!(reason, FieldChanged) {
            for (index, _, _) in self.captures.drain(..) {
                invalidate_entry(&mut self.fields[index]);
            }
        }
        // Only a clean end to this scope permits entry in the next one.
        // Ambiguity or a changed owner still allows read-only inspection.
        self.halted |= !matches!(reason, NoForwardControl);
        let mut record = json!({"view":view,"status":"stopped","reason":reason});
        if matches!(reason, RequiredFieldsUnverified) {
            let labels: Vec<_> = fields
                .iter()
                .filter(|field| {
                    field.required
                        && !self.captures.iter().any(|(_, capture, _)| {
                            capture.command_selector() == Some(field.selector.as_str())
                        })
                })
                .map(|field| bounded_text(&field.label))
                .collect();
            if !labels.is_empty() {
                record["unverified_required_fields"] = json!(labels);
            }
        }
        self.sections.push(record);
    }

    fn stop_at_deadline(&mut self, view: usize) -> bool {
        if std::time::Instant::now() < self.vision.deadline {
            return false;
        }
        self.sections
            .push(json!({"view":view,"status":"stopped","reason":"time_budget_reached"}));
        self.halted = true;
        true
    }

    // Conditional views keep the earlier captures in this scope. A failed
    // attempt at a later field can invalidate any of them even when the
    // schema is unchanged. Check every retained answer before naming the
    // first affected entry in the saved record.
    fn recheck_active_entries(
        driver: &mut waypoint_browser::CdpDriver,
        view: usize,
        captures: &[FieldEvidence],
        fields: &mut [Value],
    ) -> Option<Value> {
        let changed = captures.iter().filter_map(|(index, capture, _)| {
            driver
                .verify_recorded_field(capture)
                .is_err()
                .then_some(*index)
        });
        Self::changed_entry_stop(view, fields, changed)
    }

    fn changed_entry_stop(
        view: usize,
        fields: &mut [Value],
        changed: impl Iterator<Item = usize>,
    ) -> Option<Value> {
        let mut first = None;
        for index in changed {
            invalidate_entry(&mut fields[index]);
            first.get_or_insert(index + 1);
        }
        first.map(|entry| {
            json!({"view":view, "status":"stopped",
            "reason":"field_changed", "changed_entry":entry})
        })
    }

    fn exercise(
        &mut self,
        driver: &mut waypoint_browser::CdpDriver,
        evidence: &mut ScreenshotArchive<'_>,
        view: usize,
        form: &waypoint_applications::driver::LiveForm,
        ordering: Option<(&waypoint_browser::RecordedViewDocument, &str)>,
    ) -> Option<waypoint_applications::driver::LiveForm> {
        use waypoint_applications::driver::BrowserDriver;
        use waypoint_applications::form_mapping::FormFieldType;
        if self.halted || form.independent_field_entry_blocked() {
            return None;
        }
        if let Some(stop) =
            Self::recheck_active_entries(driver, view, &self.captures, &mut self.fields)
        {
            self.sections.push(stop);
            self.halted = true;
            return None;
        }
        let directory = evidence.directory;
        let mut scope = crate::suggestions::ContactPlanningScope::default();
        for (index, capture, image_saved) in &self.captures {
            if *image_saved && self.fields[*index]["status"] == "visually_matched" {
                scope.verified.extend(
                    form.schema
                        .fields
                        .iter()
                        .filter(|field| capture.matches_field(field))
                        .map(|field| field.selector.clone()),
                );
            }
        }
        let Ok(profile) = self.profile.as_ref() else {
            return None;
        };
        let profile_sha = self.candidate_metadata["profile_sha256"].clone();
        let contact_sha = waypoint_domain::sha256_hex(profile.to_string().as_bytes());
        let mut prior_review = self
            .contact_review
            .take()
            .filter(|(sha, _)| sha == &contact_sha)
            .map(|(_, binding)| binding);
        if let Some(binding) = &mut prior_review {
            scope.deferred = driver.retain_recorded_review(binding, form);
        }
        let document_before_plan = driver.recorded_view_document(form).ok();
        let schema_sha = waypoint_domain::sha256_hex(form.schema.schema_hash_input().as_bytes());
        let started = std::time::Instant::now();
        let (plan, diagnostics) = match self.vision.plan_profile(form, profile, &scope) {
            Ok(result) => (result.plan, Some(result.diagnostics)),
            Err(error) => (Err(error), None),
        };
        let timing = rehearsal_inference_timing(started, self.vision.deadline);
        let replanning = json!({
            "verified_fields_omitted":scope.verified.len(),"prior_review_fields_omitted":scope.deferred.len()
        });
        let mut candidate_decisions = scope.deferred.clone();
        let (mut mappings, review_selectors) = match plan {
            Ok((plan, new_decisions)) if plan.schema == form.schema => {
                if !new_decisions.is_empty() {
                    if let Some(document) = document_before_plan {
                        prior_review = driver
                            .bind_recorded_review(form, document, &new_decisions, prior_review)
                            .ok();
                    }
                    candidate_decisions.extend(new_decisions.iter().cloned());
                }
                let warnings: Vec<_> = plan
                    .manual_review
                    .iter()
                    .take(12)
                    .map(|warning| bounded_text(warning))
                    .collect();
                self.fact_plans.push(json!({"view":view,"status":"proposed","source":self.candidate_metadata["scope"],
                    "profile_sha256":profile_sha,"schema_sha256":schema_sha,"proposed_fields":plan.suggestions.len(),
                    "manual_fields":plan.model_review_selectors.len(),"warnings":warnings,
                    "new_candidate_decisions":new_decisions.len(),"replanning":replanning,
                    "omitted_warnings":plan.manual_review.len().saturating_sub(12),"diagnostics":diagnostics,"timing":timing}));
                (plan.suggestions, plan.model_review_selectors)
            }
            result => {
                let reason = result
                    .err()
                    .unwrap_or_else(|| "The form changed during profile matching".into());
                self.fact_plans.push(json!({"view":view,"status":"needs_review","source":self.candidate_metadata["scope"],
                    "profile_sha256":profile_sha,"schema_sha256":schema_sha,"reason":bounded_text(&reason),
                    "diagnostic":reason.chars().take(512).collect::<String>(),"replanning":replanning,"diagnostics":diagnostics,"timing":timing}));
                // Other actors can still propose independent documents. No
                // exact-label fallback becomes a contact-entry plan here.
                (Vec::new(), scope.deferred)
            }
        };
        self.contact_review = prior_review.map(|binding| (contact_sha, binding));
        let history_start = self.fields.len();
        let mut history_sources = std::collections::BTreeMap::new();
        if let Ok(records) = &self.history {
            if !records.is_empty() {
                let eligible: Vec<_> = form
                    .schema
                    .fields
                    .iter()
                    .filter(|field| {
                        crate::history_advice::eligible(field)
                            && !review_selectors.contains(&field.selector)
                            && !mappings
                                .iter()
                                .any(|mapping| mapping.field_selector == field.selector)
                            && !self
                                .captures
                                .iter()
                                .any(|(_, capture, _)| capture.matches_field(field))
                    })
                    .cloned()
                    .collect();
                let offered = &eligible;
                if !offered.is_empty() {
                    let index = self.history_plans.len() + 1;
                    let started = std::time::Instant::now();
                    let mut report = json!({"view":view,"source":self.candidate_metadata,"eligible_fields":eligible.len(),"offered_fields":offered.len(),"omitted_eligible_fields":eligible.len()-offered.len(),"status":"needs_review"});
                    let previous = self.previous_history.as_ref().and_then(|(history, proof)| {
                        match driver.verify_recorded_transition_destination(form, proof) {
                            Ok(()) => {
                                report["previous_section"] = json!({"status":"verified"});
                                Some(history)
                            }
                            Err(error) => {
                                report["previous_section"] = json!({"status":"needs_review","reason":bounded_text(&error.to_string())});
                                None
                            }
                        }
                    });
                    let input_sha256 =
                        crate::history_batch::rehearsal_plan_digest(offered, records, previous);
                    report["input_sha256"] = json!(input_sha256);
                    let selectors = offered.iter().map(|field| field.selector.clone()).collect();
                    let mut retained = self.retained_history.take();
                    let reusable = retained
                        .as_mut()
                        .filter(|state| input_sha256.as_ref() == Some(&state.input_sha256))
                        .and_then(|state| {
                            if std::time::Instant::now() < self.vision.deadline
                                && crate::runtime_memory::check().is_ok()
                                && driver.retain_recorded_review(&mut state.questions, form)
                                    == selectors
                            {
                                self.history_plans.get(state.report_index)
                            } else {
                                None
                            }
                        });
                    let (questions_before_plan, reuse, plan) = if let Some(original) = reusable {
                        report["reused_from"] =
                            json!({"view":original["view"], "archive":original["archive"]});
                        let mut plan = original["plan"].clone();
                        plan["model_calls"] = json!(0);
                        if let Some(object) = plan.as_object_mut() {
                            object.remove("diagnostics");
                        }
                        (None, true, Ok(plan))
                    } else {
                        let questions = driver.recorded_view_document(form).ok().and_then(|doc| {
                            driver
                                .bind_recorded_review(form, doc, &selectors, None)
                                .ok()
                        });
                        (
                            questions,
                            false,
                            self.vision.plan_history(offered, records, previous),
                        )
                    };
                    let plan = plan.and_then(|plan| {
                        crate::history_batch::resolve_checked_proposals(
                            offered, records, &plan, previous,
                        )
                        .map(|resolved| (plan, resolved))
                    });
                    let mut retained_after_archive = None;
                    match plan {
                        Ok((plan, resolved)) => {
                            report["status"] = json!("proposed");
                            let complete = plan["complete"] == true
                                && plan["cancelled"] == false
                                && resolved.len() == offered.len();
                            let mut unsupported = Vec::new();
                            for (mapping, source) in resolved {
                                let field = offered
                                    .iter()
                                    .find(|field| field.selector == mapping.field_selector)
                                    .expect("resolved field exists");
                                if recorded_mapping_value(field, &mapping.value).is_some() {
                                    history_sources.insert(mapping.field_selector.clone(), source);
                                    mappings.push(mapping);
                                } else {
                                    unsupported.push(json!({"selector":mapping.field_selector,"reason":"rehearsal_control_or_value_not_supported"}));
                                }
                            }
                            if complete && unsupported.is_empty() {
                                retained_after_archive = if reuse {
                                    retained
                                } else {
                                    input_sha256.zip(questions_before_plan).and_then(
                                        |(input_sha256, mut questions)| {
                                            (driver.retain_recorded_review(&mut questions, form)
                                                == selectors)
                                                .then_some(RetainedHistoryPlan {
                                                    input_sha256,
                                                    questions,
                                                    report_index: index - 1,
                                                })
                                        },
                                    )
                                };
                            }
                            report["plan"] = plan;
                            report["entry_deferred"] = json!(unsupported);
                        }
                        Err(error) => report["reason"] = json!(bounded_text(&error)),
                    }
                    report["timing"] = rehearsal_inference_timing(started, self.vision.deadline);
                    match archive_history(directory, index, "plan", &report) {
                        Ok(archive) => {
                            report["archive"] = archive;
                            self.retained_history = retained_after_archive;
                        }
                        Err(error) => {
                            report["status"] = json!("needs_review");
                            report["archive_error"] = json!(error);
                            self.halted = true;
                        }
                    }
                    self.history_plans.push(report);
                    if self.halted {
                        return None;
                    }
                }
            }
        }
        let mut qualification_sources = std::collections::BTreeMap::new();
        if let Some(facts) = &self.qualifications {
            let mut eligible: Vec<_> = form
                .schema
                .fields
                .iter()
                .filter(|field| {
                    crate::rehearsal_facts::eligible(field)
                        && !review_selectors.contains(&field.selector)
                        && !mappings
                            .iter()
                            .any(|mapping| mapping.field_selector == field.selector)
                        && !self
                            .captures
                            .iter()
                            .any(|(_, capture, _)| capture.matches_field(field))
                        && form
                            .schema
                            .fields
                            .iter()
                            .filter(|f| f.label.trim().eq_ignore_ascii_case(field.label.trim()))
                            .count()
                            == 1
                })
                .cloned()
                .collect();
            let eligible_count = eligible.len();
            let batches = crate::rehearsal_facts::batches(&mut eligible);
            let batch_count = batches.len();
            let mut considered = 0;
            for (batch, fields) in batches.enumerate() {
                let stop = if std::time::Instant::now() >= self.vision.deadline {
                    Some("time_budget_reached")
                } else if self.vision.model.is_none() {
                    Some("local_model_needs_review")
                } else {
                    None
                };
                let offered = if stop.is_some() { &[] } else { fields };
                let mut report = json!({"view":view,"source":facts.metadata(),
                    "eligible_fields":eligible_count,"batch":batch+1,"batch_count":batch_count,
                    "offered_fields":offered.len(),"omitted_eligible_fields":if stop.is_some(){eligible_count-considered}else{0},
                    "status":"needs_review"});
                if let Some(reason) = stop {
                    report["reason"] = json!(reason);
                } else {
                    match self
                        .vision
                        .plan_qualifications(offered, facts)
                        .and_then(|plan| {
                            crate::rehearsal_facts::resolve(offered, facts, &plan)
                                .map(|resolved| (plan, resolved))
                        }) {
                        Ok((plan, resolved)) => {
                            report["status"] = json!("proposed");
                            report["plan"] = plan;
                            for (mapping, source) in resolved {
                                qualification_sources
                                    .insert(mapping.field_selector.clone(), source);
                                mappings.push(mapping);
                            }
                        }
                        Err(error) => report["reason"] = json!(bounded_text(&error)),
                    }
                    considered += offered.len();
                }
                match archive_candidate_answers(
                    directory,
                    "facts",
                    self.qualification_plans.len() + 1,
                    "plan",
                    &report,
                ) {
                    Ok(archive) => report["archive"] = archive,
                    Err(error) => {
                        report["archive_error"] = json!(error);
                        self.halted = true;
                    }
                }
                self.qualification_plans.push(report);
                if self.halted {
                    return None;
                }
                if stop.is_some() {
                    break;
                }
            }
        }
        let mut attachments = std::collections::BTreeMap::new();
        if form
            .schema
            .fields
            .iter()
            .any(|field| field.field_type == FormFieldType::File)
        {
            let descriptions: Vec<_> = self
                .candidate_documents
                .iter()
                .map(|doc| doc.description())
                .collect();
            let documents: Vec<_> = if self.candidate_selected {
                self.candidate_documents
                    .iter()
                    .zip(&descriptions)
                    .map(
                        |(doc, description)| crate::attachment_mapping::DocumentOption {
                            id: &doc.id,
                            description,
                            role: doc.selection.role,
                        },
                    )
                    .collect()
            } else {
                vec![
                    crate::attachment_mapping::DocumentOption {
                        id: "resume",
                        description: "The fictional candidate's resume/CV PDF",
                        role: crate::rehearsal_candidate::Role::Cv,
                    },
                    crate::attachment_mapping::DocumentOption {
                        id: "cover_letter",
                        description: "The fictional candidate's cover letter PDF",
                        role: crate::rehearsal_candidate::Role::CoverLetter,
                    },
                ]
            };
            let started = std::time::Instant::now();
            let plan = self.vision.plan_attachments(&form.schema, &documents);
            let timing = rehearsal_inference_timing(started, self.vision.deadline);
            match plan {
                Ok(plan) => {
                    self.attachment_plans
                        .push(json!({"view":view,"status":"proposed","decisions":plan.decisions,"timing":timing}));
                    for decision in plan.decisions {
                        let name = if self.candidate_selected {
                            self.candidate_documents
                                .iter()
                                .find(|doc| {
                                    Some(doc.id.as_str()) == decision.document_id.as_deref()
                                })
                                .map(|doc| doc.filename.as_str())
                        } else {
                            match decision.document_id.as_deref() {
                                Some("resume") => Some(SAMPLE_RESUME),
                                Some("cover_letter") => Some(SAMPLE_COVER),
                                _ => None,
                            }
                        };
                        if let Some(name) = name {
                            attachments.insert(decision.selector, name);
                        }
                    }
                }
                Err(reason) => self.attachment_plans.push(
                    json!({"view":view,"status":"needs_review","reason":bounded_text(&reason),"timing":timing}),
                ),
            }
        }
        let mut captures = Vec::new();
        let mut continuation = None;
        let mut settled_form = form.clone();
        let open = self.open_dropdown.clone();
        let fields = &form.schema.fields;
        let mut entries = Vec::new();
        for field in fields {
            if self
                .captures
                .iter()
                .any(|(_, capture, _)| capture.matches_field(field))
            {
                continue;
            }
            if field.sensitive
                || crate::suggestions::credential_autocomplete(field)
                || candidate_decisions.contains(&field.selector)
                || (field.field_type != FormFieldType::File
                    && review_selectors.contains(&field.selector))
            {
                continue;
            }
            if form
                .schema
                .fields
                .iter()
                .filter(|f| f.label.trim().eq_ignore_ascii_case(field.label.trim()))
                .count()
                != 1
            {
                continue;
            }
            let value = if field.field_type == FormFieldType::File {
                let Some(name) = attachments.get(&field.selector) else {
                    continue;
                };
                *name
            } else {
                let Some(value) = mappings
                    .iter()
                    .filter(|mapping| mapping.field_selector == field.selector)
                    .find_map(|mapping| recorded_mapping_value(field, &mapping.value))
                else {
                    continue;
                };
                value
            };
            entries.push((field, value));
        }
        let mut order: Vec<_> = (1..=entries.len()).collect();
        if let Some(selector) = &open {
            if let Some(pos) = entries
                .iter()
                .position(|(field, _)| &field.selector == selector)
            {
                order[..=pos].rotate_right(1);
            }
        } else if let Some((document, image)) = ordering.filter(|_| entries.len() > 1) {
            let result = entry_order::choose(&entries, |prompt, schema| {
                crate::runtime_memory::check()?;
                let model = self
                    .vision
                    .model
                    .as_mut()
                    .ok_or("The local model needs review")?;
                model.entry_order(image, prompt, schema)
            })
            .and_then(|plan| {
                driver
                    .verify_recorded_view_document(document)
                    .map_err(|e| e.to_string())?;
                if driver.inspect_current().as_ref().ok() != Some(form) {
                    return Err("The form changed while planning entry".into());
                }
                Ok(plan)
            });
            let mut receipt = json!({"view":view,"schema_sha256":schema_sha,
                "image_base64_sha256":waypoint_domain::sha256_hex(image.as_bytes()),
                "offered":entries.iter().map(|(field, _)| waypoint_browser::SummaryKey::from_field(field)).collect::<Vec<_>>()});
            match result {
                Ok(plan) => {
                    receipt["order"] = json!(plan);
                    order = plan;
                }
                Err(error) => {
                    receipt["review_reason"] = json!(bounded_text(&error));
                    self.halted = true;
                }
            }
            if let Some(report) = self.fact_plans.last_mut() {
                report["entry_plan"] = receipt;
            }
            if self.halted {
                return None;
            }
        }
        for id in order {
            let (field, value) = entries[id - 1];
            if self
                .open_dropdown
                .as_ref()
                .is_some_and(|selector| *selector != field.selector)
            {
                break;
            }
            if std::time::Instant::now() >= self.vision.deadline {
                self.sections
                    .push(json!({"view":view,"status":"stopped","reason":"time_budget_reached"}));
                self.halted = true;
                break;
            }
            let index = self.fields.len();
            let mut result =
                json!({"view":view,"label":bounded_text(&field.label),"status":"entry_unverified"});
            result["summary_key"] = json!(waypoint_browser::SummaryKey::from_field(field));
            if field.field_type != FormFieldType::File {
                result["candidate_source"] = json!({"scope":self.candidate_metadata["scope"],
                    "profile_sha256":profile_sha,"snapshot_sha256":self.candidate_metadata["snapshot_sha256"],"schema_sha256":schema_sha});
            }
            if let Some(source) = history_sources.get(&field.selector) {
                result["candidate_history"] = json!({"snapshot_sha256":self.candidate_metadata["snapshot_sha256"],"history_sha256":self.candidate_metadata["history_sha256"],"source_profile_sha256":self.candidate_metadata["source_profile_sha256"],"schema_sha256":schema_sha,"proposal":source,"note":"Resolved from checked saved career history; experience and delivery are not independently verified."});
            }
            if let Some(source) = qualification_sources.get(&field.selector) {
                result["candidate_facts"] = json!({"snapshot_sha256":self.candidate_metadata["snapshot_sha256"],"source_facts_sha256":self.candidate_metadata["source_facts_sha256"],"schema_sha256":schema_sha,"proposal":source,"note":"Grounded in reviewed saved qualifications; candidate facts and delivery are not independently verified."});
            }
            if field.field_type == FormFieldType::File && self.candidate_selected {
                let document = self
                    .candidate_documents
                    .iter()
                    .find(|doc| doc.filename == value)?;
                result["candidate_document"] = json!({"snapshot_sha256":self.candidate_metadata["snapshot_sha256"],"document":document,"schema_sha256":schema_sha});
            }
            let mut target_refused = false;
            let mut witness = None;
            let verified: Vec<_> = self
                .captures
                .iter()
                .chain(captures.iter())
                .map(|(_, capture, _)| capture)
                .collect();
            let replay_before = driver.rehearsal_replay_report().ok();
            let review_target = |target: &waypoint_browser::RecordedTargetCapture| {
                result["control"] = json!(target.control());
                witness = target.witness();
                let reviewed = self
                    .vision
                    .review_target(evidence, view, "before_entry", target);
                target_refused = reviewed.is_err();
                reviewed
            };
            let relative = history_sources.get(&field.selector).is_some_and(|source| {
                source["selection"]["basis"] == crate::history_batch::BEFORE_PREVIOUS_SECTION
            });
            let entry = if relative {
                match &self.previous_history {
                    Some((_, proof)) => driver.rehearse_recorded_field_after_transition(
                        form,
                        &field.selector,
                        value,
                        &verified,
                        proof,
                        review_target,
                    ),
                    None => Err(waypoint_applications::driver::DriverError(
                        "The verified previous section is unavailable".into(),
                    )),
                }
            } else {
                driver.rehearse_recorded_field_progressive(
                    form,
                    &field.selector,
                    value,
                    &verified,
                    review_target,
                )
            };
            match entry {
                Ok(mut capture) => {
                    if self.open_dropdown.as_ref() == Some(&field.selector) {
                        self.open_dropdown = None;
                    }
                    if let Some(next) = capture.continuation() {
                        result["caused_reinspection"] = json!(true);
                        settled_form = next.clone();
                        continuation = Some(next.clone());
                    }
                    result["control"] = json!(capture.control());
                    result["kind"] = json!(capture.kind());
                    result["status"] = json!("visual_unavailable");
                    let image_saved = match save_field_images(evidence, &capture, &mut result) {
                        Ok(()) => {
                            self.vision.review_entered_field(
                                driver,
                                &mut capture,
                                evidence,
                                index,
                                replay_before.as_ref(),
                                &mut result,
                            );
                            true
                        }
                        Err(reason) => {
                            result["review_reason"] = json!(bounded_text(&reason));
                            false
                        }
                    };
                    if !image_saved || result["status"] != "visually_matched" {
                        self.halted = true;
                    }
                    if result["status"] == "changed_after_entry"
                        || driver.verify_recorded_field(&capture).is_err()
                    {
                        invalidate_entry(&mut result);
                        self.halted = true;
                    } else {
                        result["native_verified"] = json!(true);
                        result["native_value"] = json!(capture.observed_value());
                        if let Some(selection) = capture.selected_option() {
                            result["native_choice"] = json!(selection);
                        }
                        result["intended_value"] = json!(capture.value());
                        result["value_comparison"] = json!(capture.value_comparison());
                    }
                    capture.release_archived_pixels();
                    captures.push((index, capture, image_saved));
                }
                Err(error) => {
                    self.sections.extend(Self::recheck_active_entries(
                        driver,
                        view,
                        &self.captures,
                        &mut self.fields,
                    ));
                    if target_refused {
                        result["status"] = json!("before_entry_review_required");
                    }
                    result["review_reason"] = json!(bounded_text(&error.to_string()));
                    if !target_refused {
                        result["native_verified"] = json!(false);
                        result["failure_observation"] = match witness
                            .as_ref()
                            .and_then(|witness| driver.observe_recorded_field(witness).ok())
                        {
                            Some(observation) => match evidence.save(observation.image()) {
                                Ok((name, hash)) => {
                                    result["image"] = json!(name);
                                    result["sha256"] = json!(hash);
                                    json!({"status":"observed","scope":"current_same_document_and_schema",
                                        "control":observation.control(),"native_value":observation.value(),"entry_verified":false})
                                }
                                Err(_) => {
                                    json!({"status":"unavailable","reason":"image_not_retained","entry_verified":false})
                                }
                            },
                            None => {
                                json!({"status":"unavailable","reason":"current_bound_evidence_unavailable","entry_verified":false})
                            }
                        };
                    }
                    self.halted = true;
                    if self.public_research && self.research_notes.is_empty() {
                        let kind = match field.field_type {
                            FormFieldType::File => "file attachment",
                            FormFieldType::Select { .. } | FormFieldType::Radio { .. } => {
                                "selection"
                            }
                            _ => "text input",
                        };
                        let family = url::Url::parse(&form.schema.origin)
                            .ok()
                            .and_then(|u| u.host_str().map(waypoint_policy::source_for_host))
                            .unwrap_or("user_supplied_url");
                        let platform = if family == "user_supplied_url" {
                            "unidentified web form"
                        } else {
                            family
                        };
                        let context = crate::form_research::technical_question(
                            kind,
                            platform,
                            target_refused,
                        );
                        self.research_notes.push(match self.vision.research_issue(directory,&self.privacy_profile,&context) {
                            Ok(value)=>value,Err(error)=>json!({"status":"needs_review","reason":bounded_text(&error),"form_actions_authorized":false}),
                        });
                    }
                }
            }
            let replay_after = driver.rehearsal_replay_report().ok();
            result["replay_activity"] =
                observed_replay_activity(replay_before.as_ref(), replay_after.as_ref());
            self.fields.push(result);
            // Preserve observed entries even if a later native call or the final
            // replay report fails. These immutable snapshots never establish
            // current/final review, continued validity or delivery.
            let progress = json!({"schema":2,"scope":"partial_entry_checkpoint","final_review":false,"view":view,
                "candidate_source":self.candidate_metadata,"entry_index":index+1,"fields":[self.fields[index]],"halted_at_capture":self.halted});
            match archive_candidate_answers(
                directory,
                "progress",
                self.fields.len(),
                "entries",
                &progress,
            ) {
                Ok(archive) => self.progress_checkpoints.push(archive),
                Err(error) => {
                    self.progress_checkpoints
                        .push(json!({"status":"needs_review","archive_error":error}));
                    self.halted = true;
                }
            }
            if self.halted || continuation.is_some() {
                break;
            }
        }
        if !captures.is_empty() {
            let unchanged = driver
                .inspect_current()
                .is_ok_and(|current| current == settled_form);
            for (index, capture, image_saved) in captures {
                if self.fields[index]["status"] != "changed_after_entry"
                    && unchanged
                    && driver.verify_recorded_field(&capture).is_ok()
                {
                    self.fields[index]["native_verified"] = json!(true);
                    self.fields[index]["native_value"] = json!(capture.observed_value());
                    self.fields[index]["intended_value"] = json!(capture.value());
                    self.fields[index]["value_comparison"] = json!(capture.value_comparison());
                    if matches!(capture.kind(), waypoint_browser::RecordedFieldKind::File) {
                        let sha256 = if self.candidate_selected {
                            self.candidate_documents
                                .iter()
                                .find(|doc| doc.filename == capture.value())
                                .map(|doc| doc.sha256.clone())
                        } else {
                            sample_attachment_bytes(capture.value())
                                .map(waypoint_domain::sha256_hex)
                        };
                        let Some(sha256) = sha256 else {
                            invalidate_entry(&mut self.fields[index]);
                            self.halted = true;
                            continue;
                        };
                        self.fields[index]["attachment"] =
                            json!({"name":capture.value(), "sha256":sha256});
                    }
                    self.captures.push((index, capture, image_saved));
                } else {
                    invalidate_entry(&mut self.fields[index]);
                    self.halted = true;
                }
            }
        }
        if self.fields[history_start..]
            .iter()
            .any(|field| field.get("candidate_history").is_some())
        {
            let report = json!({"view":view,"snapshot_sha256":self.candidate_metadata["snapshot_sha256"],"fields":self.fields[history_start..].iter().filter(|field|field.get("candidate_history").is_some()).collect::<Vec<_>>()});
            if let Err(error) =
                archive_history(directory, self.history_plans.len(), "entries", &report)
            {
                self.history_plans
                    .push(json!({"view":view,"status":"needs_review","archive_error":error}));
                self.halted = true;
            }
        }
        if self.fields[history_start..]
            .iter()
            .any(|field| field.get("candidate_facts").is_some())
        {
            let report = json!({"view":view,"snapshot_sha256":self.candidate_metadata["snapshot_sha256"],"fields":self.fields[history_start..].iter().filter(|field|field.get("candidate_facts").is_some()).collect::<Vec<_>>()});
            if let Err(error) = archive_candidate_answers(
                directory,
                "facts",
                self.qualification_plans.len(),
                "entries",
                &report,
            ) {
                self.qualification_plans
                    .push(json!({"view":view,"status":"needs_review","archive_error":error}));
                self.halted = true;
            }
        }
        if self.halted || self.open_dropdown.is_some() {
            None
        } else {
            continuation.or_else(|| self.inspect_deferred_dropdown(driver, evidence, view, form))
        }
    }

    fn inspect_deferred_dropdown(
        &mut self,
        driver: &mut waypoint_browser::CdpDriver,
        evidence: &mut ScreenshotArchive<'_>,
        view: usize,
        form: &waypoint_applications::driver::LiveForm,
    ) -> Option<waypoint_applications::driver::LiveForm> {
        use waypoint_applications::form_mapping::FormFieldType;
        for field in form.schema.fields.iter().filter(|field| {
            !field.sensitive
                && matches!(&field.field_type, FormFieldType::Select { options } if options.is_empty())
        }) {
            if self.captures.iter().any(|(_, capture, _)| capture.matches_field(field)) {
                continue;
            }
            if self.stop_at_deadline(view) {
                return None;
            }
            let verified: Vec<_> = self.captures.iter().map(|(_, capture, _)| capture).collect();
            match driver.inspect_recorded_dropdown_options(form, &field.selector, &verified, |target| {
                self.vision.review_target(evidence, view, "before_dropdown_open", target)
            }) {
                Ok(Some(next)) => {
                    self.open_dropdown = next.open.then(|| field.selector.clone());
                    return Some(next.form);
                }
                Ok(None) => {}
                Err(error) => {
                    self.halted = true;
                    let reason = bounded_text(&format!("{}. {}", field.label, error.0));
                    let mut stop = Self::recheck_active_entries(driver, view, &self.captures, &mut self.fields)
                        .unwrap_or_else(|| json!({"view":view, "status":"stopped","reason":"dropdown_options_unverified"}));
                    stop["capture_reason"] = json!(reason);
                    self.sections.push(stop);
                    return None;
                }
            }
        }
        None
    }

    fn resolve_dialog(
        &mut self,
        driver: &mut waypoint_browser::CdpDriver,
        evidence: &mut ScreenshotArchive<'_>,
        view: usize,
        form: &waypoint_applications::driver::LiveForm,
        section_dialogs: &mut crate::dialog_planning::SectionDialogs,
    ) -> Option<waypoint_applications::driver::LiveForm> {
        use waypoint_browser::RecordedDialogOutcome;
        // Active captures are bound to their original form. Earlier sections
        // retain their archived evidence and do not block this observation.
        if !self.captures.is_empty() {
            return None;
        }
        let dialog = match driver.recorded_dialog(form) {
            Ok(Some(dialog)) => dialog,
            Ok(None) => return None,
            Err(_) => {
                self.dialogs.push(json!({"view":view,"status":"needs_review","reason":"Dialog context could not be verified"}));
                self.halted = true;
                return None;
            }
        };
        let description = dialog.description();
        let mut record = json!({"view":view,"status":"needs_review","scope":if self.candidate_selected{"offline_saved_copy_only"}else{"fictional_saved_copy_only"},"description":description});
        if !section_dialogs.record(&record["description"]) {
            record["reason"] = json!("The same dialog returned before the section advanced");
            self.dialogs.push(record);
            self.halted = true;
            return None;
        }
        let outcome = (|| -> Result<Option<waypoint_applications::driver::LiveForm>, String> {
            crate::runtime_memory::check()?;
            let model = self
                .vision
                .model
                .as_mut()
                .ok_or("The local model needs review")?;
            let plan = crate::visual_review::propose_recorded_dialog(model, &description)?;
            record["proposal"] = json!(plan);
            let Some(choice) = plan.control else {
                return Ok(None);
            };
            let result = driver
                .dismiss_recorded_dialog_reviewed(&dialog, &choice, |target| {
                    self.vision
                        .review_target(evidence, view, "before_dialog", target)
                })
                .map_err(|error| error.to_string())?;
            let (capture, image) = match result {
                RecordedDialogOutcome::NativeClosed { capture } => {
                    record["native_closed"] = json!(true);
                    let image = capture.image().to_owned();
                    (Some(capture), Some(image))
                }
                RecordedDialogOutcome::Stopped { reason, image } => {
                    record["reason"] = json!(reason);
                    (None, image)
                }
            };
            if let Some(image) = image {
                let (name, digest) = evidence.save(&image)?;
                record["image"] = json!(name);
                record["sha256"] = json!(digest);
                if let Some(capture) = capture {
                    crate::runtime_memory::check()?;
                    let model = self
                        .vision
                        .model
                        .as_mut()
                        .ok_or("The local model needs review")?;
                    let observed =
                        crate::visual_review::inspect_recorded_dialog_image(model, &image)?;
                    let accepted = crate::dialog_planning::visual_closed(&observed);
                    record["post_visual"] = observed;
                    let fresh = driver.verify_recorded_dialog_closed(&capture).is_ok();
                    record["closure_reverified"] = json!(fresh);
                    if accepted && fresh {
                        record["status"] = json!("closed_in_saved_copy");
                        record["to"] = json!(view + 1);
                        return Ok(Some(capture.form().clone()));
                    }
                    record["reason"] =
                        json!("The image check did not verify that the dialog closed");
                }
            }
            Ok(None)
        })();
        match outcome {
            Ok(Some(form)) => {
                self.dialogs.push(record);
                Some(form)
            }
            Ok(None) => {
                self.dialogs.push(record);
                self.halted = true;
                None
            }
            Err(error) => {
                record["reason"] = json!(bounded_text(&error));
                self.dialogs.push(record);
                self.halted = true;
                None
            }
        }
    }

    fn finish(self, screenshot_bytes: usize) -> Value {
        json!({"scope":if self.candidate_selected{self.candidate_metadata["scope"].as_str().unwrap_or("saved_candidate_materials")}else{"fictional_saved_form"},"candidate_source":self.candidate_metadata,"profile_sha256":self.candidate_metadata["profile_sha256"],"profile_error":self.profile.as_ref().err(),"time_limit_seconds":self.session_duration.as_secs(),"progress_checkpoints":self.progress_checkpoints,"halted":self.halted,"fields":self.fields,"fact_plans":self.fact_plans,"history_plans":self.history_plans,"qualification_plans":self.qualification_plans,"history_error":self.history.as_ref().err(),"attachment_plans":self.attachment_plans,"sections":self.sections,"navigation_plans":self.navigation_plans,"dialogs":self.dialogs,"vision_model":self.vision.identity,
            "model_entry_order_enabled":self.model_entry_order,
            "detail_zoom_enabled":crate::recorded_target_image::detail_zoom_enabled(),
            "grouped_readback_enabled":crate::recorded_target_image::grouped_readback_enabled(),
            "conditional_replans":self.conditionals,"screenshot_bytes":screenshot_bytes,"screenshot_budget_bytes":SCREENSHOT_BUDGET_BYTES,
            "public_research_enabled":self.public_research,"public_research":self.research_notes,
            "visual_gate":{"required":true,"available":self.vision.model.is_some(),"targets":self.vision.targets}})
    }
}

#[cfg(windows)]
fn capture_view(
    driver: &mut waypoint_browser::CdpDriver,
    evidence: &mut ScreenshotArchive<'_>,
    label: &str,
    mut form: waypoint_applications::driver::LiveForm,
    embedded: bool,
    bound_document: Option<&waypoint_browser::RecordedViewDocument>,
) -> Result<(Value, String), String> {
    use waypoint_applications::driver::BrowserDriver;
    let inspected_document;
    let document = match bound_document {
        Some(document) => {
            driver
                .verify_recorded_view_document(document)
                .map_err(|error| error.to_string())?;
            document
        }
        None => {
            inspected_document = driver
                .recorded_view_document(&form)
                .map_err(|error| error.to_string())?;
            &inspected_document
        }
    };
    let image = if embedded {
        driver.screenshot_captured_frame()
    } else {
        driver.screenshot_base64()
    }
    .map_err(|error| error.to_string())?;
    let current = driver
        .inspect_current()
        .map_err(|error| error.to_string())?;
    if current.origin != form.origin || current.schema != form.schema {
        return Err("The saved page changed during the capture. Create another preview.".into());
    }
    for wall in current.walls {
        if !form.walls.contains(&wall) {
            form.walls.push(wall);
        }
    }
    let controls = form
        .schema
        .fields
        .iter()
        .take(VIEW_FIELD_LIMIT)
        .map(|field| driver.recorded_control_identity(&form, &field.selector))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    driver
        .verify_recorded_view_document(document)
        .map_err(|error| error.to_string())?;
    let mut view = save_view(evidence, label, &form, &image, embedded)?;
    record_document_evidence(&mut view, document);
    view["schema_sha256"] = json!(waypoint_domain::sha256_hex(
        form.schema.schema_hash_input().as_bytes()
    ));
    for (field, control) in view["fields"]
        .as_array_mut()
        .ok_or("Saved control inventory is unavailable")?
        .iter_mut()
        .zip(controls)
    {
        field["control"] = json!(control);
    }
    Ok((view, image))
}

/// Returns at most 160 non-control characters from the supplied text, preserving order.
pub(crate) fn bounded_text(text: &str) -> String {
    text.chars()
        .filter(|character| !character.is_control())
        .take(160)
        .collect()
}

#[cfg(windows)]
fn record_document_evidence(view: &mut Value, document: &waypoint_browser::RecordedViewDocument) {
    view["document_url_sha256"] = json!(waypoint_domain::sha256_hex(document.url().as_bytes()));
    if let Some((frame, loader)) = document.direct_child_identity() {
        view["frame_sha256"] = json!(frame);
        view["loader_sha256"] = json!(loader);
    }
    if let Some(scope) = document.embedded_document_evidence() {
        view["embedded_document"] = json!(scope);
    }
}

#[cfg(windows)]
fn save_review_observation(
    evidence: &mut ScreenshotArchive<'_>,
    label: &str,
    form: &waypoint_applications::driver::LiveForm,
    image: &str,
    embedded: bool,
    (scope_view, section, from): (usize, usize, usize),
) -> Result<Value, String> {
    let mut saved = save_view(evidence, label, form, image, embedded)?;
    saved["scope_view"] = json!(scope_view);
    saved["section"] = json!(section);
    saved["review_observation"] = json!(true);
    saved["observed_after_view"] = json!(from);
    saved["final_review"] = json!(false);
    Ok(saved)
}

#[cfg(windows)]
fn save_view(
    evidence: &mut ScreenshotArchive<'_>,
    label: &str,
    form: &waypoint_applications::driver::LiveForm,
    image: &str,
    embedded: bool,
) -> Result<Value, String> {
    let (name, sha256) = evidence.save(image)?;
    let fields: Vec<_> = form
        .schema
        .fields
        .iter()
        .take(VIEW_FIELD_LIMIT)
        .map(|field| -> Result<Value, String> {
            use waypoint_applications::form_mapping::FormFieldType;
            let kind = match field.field_type {
                FormFieldType::Text | FormFieldType::Email | FormFieldType::TextArea => "text",
                FormFieldType::Number { .. } => "number",
                FormFieldType::Month => "month",
                FormFieldType::Select { .. } => "select",
                FormFieldType::Radio { .. } => "radio",
                FormFieldType::File => "file",
                _ => "unsupported",
            };
            let label_truncated = field
                .label
                .chars()
                .filter(|character| !character.is_control())
                .nth(160)
                .is_some();
            let mut row = json!({"label":bounded_text(&field.label),"label_truncated":label_truncated,"required":field.required,"kind":kind});
            // An empty dependent choice can remount with new options without
            // changing its logical identity or the number of fields. Retain
            // the ordered label fingerprint without copying the entire menu.
            if let FormFieldType::Select { options } = &field.field_type {
                row["option_labels_sha256"] = json!(waypoint_domain::sha256_hex(
                    &serde_json::to_vec(options).map_err(|error| error.to_string())?,
                ));
            }
            Ok(row)
        })
        .collect::<Result<_, _>>()?;
    let walls: Vec<_> = form
        .walls
        .iter()
        .take(8)
        .map(|wall| bounded_text(wall))
        .collect();
    Ok(
        json!({"kind":if embedded{"frame"}else{"page"},"label":bounded_text(label),"origin":bounded_text(&form.origin),
        "image":name,"sha256":sha256,"fields":fields,"field_count":form.schema.fields.len(),"omitted_fields":form.schema.fields.len().saturating_sub(VIEW_FIELD_LIMIT),"walls":walls,"wall_count":form.walls.len(),"omitted_walls":form.walls.len().saturating_sub(walls.len()),"independent_entry":{"blocked":form.independent_field_entry_blocked(),"barriers":form.independent_field_barriers().iter().take(8).map(|value|bounded_text(value)).collect::<Vec<_>>(),"barrier_count":form.independent_field_barriers().len()}}),
    )
}

#[cfg(windows)]
fn recorded_mapping_value<'a>(
    field: &waypoint_applications::form_mapping::FormField,
    value: &'a waypoint_applications::form_mapping::PacketValue,
) -> Option<&'a str> {
    use waypoint_applications::form_mapping::{valid_iso_month, FormFieldType, PacketValue};
    match (&field.field_type, value) {
        (
            FormFieldType::Text
            | FormFieldType::Email
            | FormFieldType::TextArea
            | FormFieldType::Number { .. }
            | FormFieldType::Select { .. }
            | FormFieldType::Radio { .. },
            PacketValue::Text(text),
        ) if !text.trim().is_empty() && text.len() <= 1000 => Some(text),
        (FormFieldType::Month, PacketValue::Date(month)) if valid_iso_month(month) => Some(month),
        _ => None,
    }
}

pub(crate) const SCREENSHOT_BUDGET_BYTES: usize = 256 * 1024 * 1024;
pub(crate) const MAX_SCREENSHOT_BYTES: usize = 6 * 1024 * 1024;

#[cfg(windows)]
struct ScreenshotArchive<'a> {
    directory: &'a Path,
    count: u32,
    bytes: usize,
    digests: std::collections::BTreeMap<String, String>,
}

#[cfg(windows)]
impl<'a> ScreenshotArchive<'a> {
    fn new(directory: &'a Path) -> Self {
        Self {
            directory,
            count: 0,
            bytes: 0,
            digests: std::collections::BTreeMap::new(),
        }
    }

    fn save(&mut self, image: &str) -> Result<(String, String), String> {
        use base64::{engine::general_purpose::STANDARD, Engine};
        use std::io::Write;
        if image.len() > 8 * 1024 * 1024 {
            return Err("Saved page image exceeds its limit".into());
        }
        let bytes = STANDARD
            .decode(image)
            .map_err(|_| "Invalid saved page image")?;
        if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") || bytes.len() > MAX_SCREENSHOT_BYTES {
            return Err("Invalid saved page image".into());
        }
        if bytes.len() > SCREENSHOT_BUDGET_BYTES.saturating_sub(self.bytes) {
            return Err("The saved page reached its screenshot storage budget".into());
        }
        let sequence = self
            .count
            .checked_add(1)
            .ok_or("Screenshot sequence exhausted")?;
        let name = format!("{sequence:04}.png");
        let mut file = tempfile::NamedTempFile::new_in(self.directory)
            .map_err(|_| "Cannot stage saved page image")?;
        file.write_all(&bytes)
            .and_then(|_| file.as_file().sync_all())
            .map_err(|_| "Cannot write saved page image")?;
        file.persist_noclobber(self.directory.join(&name))
            .map_err(|_| "Cannot preserve saved page image")?;
        self.count = sequence;
        self.bytes += bytes.len();
        let digest = waypoint_domain::sha256_hex(&bytes);
        self.digests.insert(name.clone(), digest.clone());
        Ok((name, digest))
    }
}

#[cfg(windows)]
fn save_field_images(
    evidence: &mut ScreenshotArchive<'_>,
    capture: &waypoint_browser::RecordedFieldCapture,
    field: &mut Value,
) -> Result<(), String> {
    let (name, digest) = evidence.save(capture.image())?;
    let field = field
        .as_object_mut()
        .ok_or("Invalid field evidence record")?;
    field.insert("image".into(), json!(name));
    field.insert("sha256".into(), json!(digest));
    for key in [
        "detail_image",
        "detail_sha256",
        "detail_capture_error",
        "horizontal_input",
    ] {
        field.remove(key);
    }
    if let Some(reason) = capture.detail_error() {
        field.insert("detail_capture_error".into(), json!(bounded_text(reason)));
    }
    if let Some(image) = capture.detail_image() {
        let (name, digest) = evidence.save(image)?;
        field.insert("detail_image".into(), json!(name));
        field.insert("detail_sha256".into(), json!(digest));
    }
    if let Some(captured) = capture.horizontal_input_images() {
        let record = match captured {
            Ok(panes) => {
                let (start, start_hash) = evidence.save(&panes.start)?;
                let (end, end_hash) = evidence.save(&panes.end)?;
                json!({"start":{"image":start,"sha256":start_hash,"scroll_left":0},
                       "end":{"image":end,"sha256":end_hash,"scroll_left":panes.extent},
                       "viewport_width":panes.width})
            }
            Err(reason) => json!({"capture_error":bounded_text(reason)}),
        };
        field.insert("horizontal_input".into(), record);
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    #[cfg(windows)]
    #[test]
    fn mixed_review_requires_both_scopes_and_complete_images() {
        use serde_json::json;
        let dir = tempfile::tempdir().unwrap();
        let data = b"fictional screenshot";
        let hash = waypoint_domain::sha256_hex(data);
        for n in 1..=5 {
            std::fs::write(dir.path().join(format!("{n:04}.png")), data).unwrap();
        }
        let views = [
            json!({"kind":"page","field_count":1,"verified_frame_view":2,"image":"0001.png","sha256":hash}),
            json!({"kind":"frame","image":"0002.png","sha256":hash}),
            json!({"kind":"frame","scope_view":2,"image":"0003.png","sha256":hash,
                "final_summary":{"status":"answers_verified","expected_count":2,"matched_count":2}}),
        ];
        let entries = [1,2].map(|n| json!({"view":n,"status":"visually_matched","native_verified":true,"image":format!("{:04}.png",n+3),"sha256":hash}));
        let check = |fields: &[serde_json::Value], parent| {
            let mut observed = views.clone();
            super::finalize_mixed_review(dir.path(), &mut observed, fields, parent);
            observed[2]["final_review"] == true
        };
        assert!(check(&entries, true));
        assert!(!check(&entries, false));
        assert!(!check(&entries[1..], true));
        let mut focused = entries.clone();
        focused[1]["focused_image"] = json!({"image":"0006.png","sha256":hash});
        assert!(!check(&focused, true));
        std::fs::write(dir.path().join("0006.png"), data).unwrap();
        assert!(check(&focused, true));
        std::fs::write(dir.path().join("0004.png"), b"other entry").unwrap();
        assert!(!check(&entries, true));
        std::fs::write(dir.path().join("0004.png"), data).unwrap();
        std::fs::remove_file(dir.path().join("0002.png")).unwrap();
        assert!(!check(&entries, true));
    }

    #[test]
    fn empty_page_stop_requires_one_unblocked_top_level_view() {
        use super::single_empty_page;
        use serde_json::json;

        let empty = json!({"kind":"page","scope_view":1,"section":1,"field_count":0,
                           "wall_count":0,"independent_entry":{"blocked":false}});
        assert!(single_empty_page(std::slice::from_ref(&empty)));
        assert!(!single_empty_page(&[]));
        assert!(!single_empty_page(&[empty.clone(), empty.clone()]));
        for (key, value) in [
            ("kind", json!("frame")),
            ("scope_view", json!(2)),
            ("section", json!(2)),
            ("field_count", json!(1)),
            ("wall_count", json!(1)),
            ("independent_entry", json!({"blocked":true})),
            ("independent_entry", json!(null)),
        ] {
            let mut view = empty.clone();
            view[key] = value;
            assert!(!single_empty_page(&[view]), "{key}");
        }
    }

    #[test]
    fn inventory_entry_requires_a_retained_body_and_accepts_legacy_records() {
        use super::Inventory;
        use serde_json::json;

        let mut encoded = json!({
            "schema": 1,
            "task_id": "fictional",
            "files": {"career.html": "0".repeat(64)}
        });
        let parse = |encoded| serde_json::from_value::<Inventory>(encoded).unwrap();
        assert_eq!(parse(encoded.clone()).declared_entry(), Ok(None));

        encoded["entry"] = json!("career.html");
        assert_eq!(
            parse(encoded.clone()).declared_entry(),
            Ok(Some("career.html"))
        );

        encoded["entry"] = json!("index.html");
        assert!(parse(encoded).declared_entry().is_err());
    }

    #[cfg(windows)]
    #[test]
    fn checked_history_periods_reach_only_their_native_control_type() {
        use waypoint_applications::form_mapping::{FormField, FormFieldType, PacketValue};

        let month: FormField = serde_json::from_value(serde_json::json!({"selector":"#month",
            "label":"Current employment — Starting month and year","field_type":"month","required":true,"sensitive":false})).unwrap();
        let year = FormField {
            field_type: FormFieldType::Number {
                min: Some("2010".into()),
                max: Some("2026".into()),
                step: Some("1".into()),
            },
            ..month.clone()
        };
        let date = crate::history_advice::value_for(&month, "start_year_month", "2021-04").unwrap();
        let number = crate::history_advice::value_for(&year, "start_year", "2014").unwrap();
        assert_eq!(
            super::recorded_mapping_value(&month, &date),
            Some("2021-04")
        );
        assert_eq!(super::recorded_mapping_value(&year, &number), Some("2014"));
        assert_eq!(super::recorded_mapping_value(&month, &number), None);
        assert_eq!(super::recorded_mapping_value(&year, &date), None);
        assert_eq!(
            super::recorded_mapping_value(&month, &PacketValue::Date("2021-04-01".into())),
            None
        );
    }

    #[test]
    fn review_memory_wait_requires_a_valid_sample_within_its_budget() {
        use crate::runtime_memory::InferenceMemoryRefusal;
        use std::time::Duration;
        let pressure = || InferenceMemoryRefusal::Pressure {
            available: 7 * 1024_u64.pow(3),
            required: 8 * 1024_u64.pow(3),
        };
        assert_eq!(
            super::wait_for_review_memory(|| Err(pressure()), Duration::ZERO),
            Err(pressure())
        );
        let mut samples = [Err(InferenceMemoryRefusal::Unavailable), Ok(())].into_iter();
        assert_eq!(
            super::wait_for_review_memory(|| samples.next().unwrap(), Duration::from_millis(1)),
            Err(InferenceMemoryRefusal::Unavailable)
        );
        assert_eq!(samples.next(), Some(Ok(())));
        let mut samples = [Err(pressure()), Ok(())].into_iter();
        assert!(super::wait_for_review_memory(
            || samples.next().unwrap(),
            Duration::from_millis(20)
        )
        .is_ok());
        assert_eq!(samples.next(), None);
    }

    #[cfg(windows)]
    #[test]
    fn history_answer_archives_are_bounded_distinct_and_never_overwritten() {
        let folder = tempfile::tempdir().unwrap();
        let screenshots = folder.path().join("screenshots");
        fs::create_dir(&screenshots).unwrap();
        let value = serde_json::json!({"question":"Current employer","answer":"Fictional company"});
        let first = super::archive_history(&screenshots, 1, "plan", &value).unwrap();
        let path = folder.path().join(first["file"].as_str().unwrap());
        let bytes = fs::read(&path).unwrap();
        assert_eq!(first["sha256"], waypoint_domain::sha256_hex(&bytes));
        assert!(super::archive_history(
            &screenshots,
            1,
            "plan",
            &serde_json::json!({"changed":true})
        )
        .is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert!(super::archive_history(&screenshots, 1, "entries", &value).is_ok());
        let checkpoint = serde_json::json!({"scope":"partial_entry_checkpoint","final_review":false,"fields":[value.clone()]});
        let progress =
            super::archive_candidate_answers(&screenshots, "progress", 1, "entries", &checkpoint)
                .unwrap();
        let progress_path = folder.path().join(progress["file"].as_str().unwrap());
        let progress_bytes = fs::read(&progress_path).unwrap();
        assert_eq!(
            progress["sha256"],
            waypoint_domain::sha256_hex(&progress_bytes)
        );
        assert!(
            super::archive_candidate_answers(&screenshots, "progress", 1, "entries", &value)
                .is_err()
        );
        assert_eq!(fs::read(progress_path).unwrap(), progress_bytes);
        assert!(super::archive_candidate_answers(
            &screenshots,
            "progress",
            65,
            "entries",
            &checkpoint
        )
        .is_ok());
        assert!(super::archive_candidate_answers(
            &screenshots,
            "../progress",
            2,
            "entries",
            &value
        )
        .is_err());
        assert!(super::archive_history(&screenshots, 2, "../outside", &value).is_err());
        assert!(super::archive_history(
            &screenshots,
            2,
            "plan",
            &serde_json::json!({"value":"x".repeat(512*1024)})
        )
        .is_err());
    }

    #[cfg(windows)]
    #[test]
    fn failed_child_capture_keeps_the_host_and_stops_entry() {
        use base64::{engine::general_purpose::STANDARD, Engine};
        let folder = tempfile::tempdir().unwrap();
        let mut archive = ScreenshotArchive::new(folder.path());
        let image = STANDARD.encode(b"\x89PNG\r\n\x1a\nHost");
        archive.save(&image).unwrap();
        fs::write(folder.path().join("0002.png"), b"existing").unwrap();
        let mut run = Rehearsal::with_vision(
            RehearsalVision::manual(std::time::Instant::now()),
            false,
            None,
            std::time::Duration::ZERO,
        );
        run.halted = false;
        run.stop_capture(1, &archive.save(&image).unwrap_err());
        assert!(run.halted);
        assert_eq!(run.sections[0]["view"], 1);
        assert_eq!(run.sections[0]["reason"], "section_capture_failed");
        assert_eq!(archive.count, 1);
        assert_eq!(
            fs::read(folder.path().join("0002.png")).unwrap(),
            b"existing"
        );
    }

    #[cfg(windows)]
    #[test]
    fn screenshot_archive_counts_committed_bytes_and_keeps_prior_images() {
        use base64::{engine::general_purpose::STANDARD, Engine};
        let folder = tempfile::tempdir().unwrap();
        let mut archive = ScreenshotArchive::new(folder.path());
        let bytes = b"\x89PNG\r\n\x1a\nFictional image data";
        let image = STANDARD.encode(bytes);
        for number in 1..=85 {
            let (name, digest) = archive.save(&image).unwrap();
            assert_eq!(name, format!("{number:04}.png"));
            assert_eq!(digest, waypoint_domain::sha256_hex(bytes));
        }
        assert_eq!(archive.bytes, 85 * bytes.len());
        archive.bytes = SCREENSHOT_BUDGET_BYTES - bytes.len() + 1;
        assert!(archive.save(&image).unwrap_err().contains("storage budget"));
        assert_eq!(archive.count, 85);
        assert!(!folder.path().join("0086.png").exists());
        assert_eq!(fs::read(folder.path().join("0001.png")).unwrap(), bytes);
    }

    use super::*;
    use serde_json::json;

    #[cfg(windows)]
    #[test]
    #[ignore = "explicit private offline fixture and headless engine; native inspection only, no field actions or model"]
    fn recorded_profile_inspection_probe() {
        use waypoint_applications::driver::BrowserDriver;
        use waypoint_applications::form_mapping::BrowserCommand;
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fixture {
            python: PathBuf,
            config: waypoint_browser::rehearsal::RehearsalConfig,
            url: String,
            #[serde(default)]
            capture_initial_view: bool,
        }
        let path = PathBuf::from(
            std::env::var_os("WAYPOINT_PROFILE_INSPECTION_PROBE").expect("private fixture"),
        )
        .canonicalize()
        .unwrap();
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .canonicalize()
            .unwrap();
        assert!(path.starts_with(&root));
        let bytes = read(&path, 128 * 1024).unwrap();
        assert_eq!(
            waypoint_domain::sha256_hex(&bytes),
            std::env::var("WAYPOINT_PROFILE_INSPECTION_PROBE_SHA256").unwrap()
        );
        let fixture: Fixture = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(fixture.config.schema, 2);
        assert!(fixture.config.replay_manifest.is_some() && fixture.config.attachments.is_none());
        assert!(fixture
            .config
            .content_root
            .canonicalize()
            .unwrap()
            .starts_with(root));
        let folder = path.parent().unwrap();
        assert!(!folder.join("inspection.private.json").exists());
        let (mut driver, ready) =
            waypoint_browser::CdpDriver::launch_rehearsal(&fixture.python, fixture.config).unwrap();
        assert!(ready.appcontainer && ready.capabilities == 0 && ready.entry_url == fixture.url);
        let result = (|| -> Result<Value, String> {
            let started = std::time::Instant::now();
            let form = driver.open(&fixture.url).map_err(|e| e.to_string())?;
            let saved_view = fixture
                .capture_initial_view
                .then(|| {
                    capture_view(
                        &mut driver,
                        &mut ScreenshotArchive::new(folder),
                        "Initial form",
                        form.clone(),
                        false,
                        None,
                    )
                    .map(|(view, _)| view)
                })
                .transpose()?;
            let mut observations = vec![
                json!({"phase":"open","elapsed_ms":started.elapsed().as_millis(),"schema":form.schema,"walls":form.walls,
                "barriers":form.independent_field_barriers()}),
            ];
            for _ in 0..3 {
                let started = std::time::Instant::now();
                let current = driver.inspect_current().map_err(|e| e.to_string())?;
                observations.push(json!({"phase":"inspect","elapsed_ms":started.elapsed().as_millis(),"schema":current.schema,"walls":current.walls,
                    "barriers":current.independent_field_barriers()}));
            }
            let trace: Vec<_> = driver
                .trace
                .iter()
                .filter(|entry| {
                    entry.starts_with("loading check:") || entry.starts_with("loading timing:")
                })
                .cloned()
                .collect();
            let report = driver
                .rehearsal_replay_report()
                .map_err(|e| e.to_string())?;
            assert_eq!(report["cached_non_read_replies"], 0);
            assert_eq!(report["unmanaged_child_sessions"], 0);
            Ok(
                json!({"scope":"native open/reinspection only; no field entry or local-model credit","observations":observations,"saved_view":saved_view,"loading_trace":trace,"replay":report}),
            )
        })();
        let close = driver.execute(&BrowserCommand::Close);
        fs::write(
            folder.join("inspection.private.json"),
            serde_json::to_vec_pretty(&json!({"result":result,"browser_closed":close.is_ok()}))
                .unwrap(),
        )
        .unwrap();
        assert!(close.is_ok());
        assert!(result.is_ok(), "native failure retained");
    }

    #[test]
    fn replay_activity_preserves_unknowns_and_does_not_claim_causality() {
        let before = json!({"schema":1,"mode":"offline_response_replay","served":10,"blocked":3,
            "cached_non_read_replies":0,"unreplayed_transports":0,"unmanaged_child_sessions":0,
            "worker_startup_interruptions":0});
        let mut after = before.clone();
        after["served"] = json!(12);
        after["blocked"] = json!(4);
        let activity = observed_replay_activity(Some(&before), Some(&after));
        assert_eq!(activity["status"], "observed");
        assert_eq!(activity["scope"], "entry_and_review_interval");
        assert_eq!(activity["delta"]["blocked"], 1);
        assert_eq!(activity["delta"]["served"], 2);
        assert!(activity.get("entry_verified").is_none());
        for key in [
            "served",
            "blocked",
            "cached_non_read_replies",
            "unreplayed_transports",
            "unmanaged_child_sessions",
            "worker_startup_interruptions",
        ] {
            for value in [Value::Null, json!(-1), json!(1.5), json!("0")] {
                let mut invalid = after.clone();
                invalid[key] = value;
                assert_eq!(
                    observed_replay_activity(Some(&before), Some(&invalid))["status"],
                    "unavailable"
                );
            }
        }
        let mut regressed = before.clone();
        regressed["served"] = json!(9);
        assert_eq!(
            observed_replay_activity(Some(&before), Some(&regressed))["status"],
            "unavailable"
        );
        for key in ["schema", "mode"] {
            let mut invalid = before.clone();
            invalid[key] = Value::Null;
            assert_eq!(
                observed_replay_activity(Some(&invalid), Some(&after))["status"],
                "unavailable"
            );
        }
        assert_eq!(
            observed_replay_activity(None, Some(&after))["status"],
            "unavailable"
        );
        assert_eq!(
            observed_replay_activity(Some(&before), None)["status"],
            "unavailable"
        );
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "native actuator probe of an explicitly bound private offline archive; no model-quality claim"]
    fn recorded_upload_widget_probe() {
        use waypoint_applications::driver::BrowserDriver;
        use waypoint_applications::form_mapping::BrowserCommand;
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fixture {
            python: PathBuf,
            config: waypoint_browser::rehearsal::RehearsalConfig,
            url: String,
            selector: String,
            file_name: String,
            #[serde(default)]
            check_review_recovery: bool,
        }
        let path =
            PathBuf::from(std::env::var_os("WAYPOINT_UPLOAD_PROBE").expect("private fixture"));
        let path = path.canonicalize().unwrap();
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .canonicalize()
            .unwrap();
        assert!(path.starts_with(&root));
        let bytes = read(&path, 128 * 1024).unwrap();
        assert_eq!(
            waypoint_domain::sha256_hex(&bytes),
            std::env::var("WAYPOINT_UPLOAD_PROBE_SHA256").unwrap()
        );
        let fixture: Fixture = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(fixture.config.schema, 2);
        assert!(fixture.config.replay_manifest.is_some() && fixture.config.attachments.is_some());
        let folder = path.parent().unwrap();
        assert!(fixture
            .config
            .content_root
            .canonicalize()
            .unwrap()
            .starts_with(&root));
        assert!(fixture
            .config
            .attachments
            .as_ref()
            .unwrap()
            .root
            .canonicalize()
            .unwrap()
            .starts_with(folder));
        for name in [
            "widget-probe.private.json",
            "widget-0.png",
            "widget-1.png",
            "widget-2.png",
        ] {
            assert!(
                !folder.join(name).exists(),
                "preserve earlier probe observations"
            );
        }
        let (mut driver, ready) =
            waypoint_browser::CdpDriver::launch_rehearsal(&fixture.python, fixture.config).unwrap();
        assert!(ready.replay.is_some());
        assert!(ready.appcontainer);
        assert_eq!(ready.capabilities, 0);
        assert_eq!(ready.entry_url, fixture.url);
        let result = (|| -> Result<Value, String> {
            let form = driver.open(&fixture.url).map_err(|e| e.to_string())?;
            let initial = driver
                .rehearsal_replay_report()
                .map_err(|e| e.to_string())?;
            let mut capture = if fixture.check_review_recovery {
                driver.rehearse_recorded_field_progressive(
                    &form,
                    &fixture.selector,
                    &fixture.file_name,
                    &[],
                    |_| Ok(()),
                )
            } else {
                driver.rehearse_recorded_field(&form, &fixture.selector, &fixture.file_name)
            }
            .map_err(|e| e.to_string())?;
            let mut observations = Vec::new();
            let started = std::time::Instant::now();
            for (index, delay) in [0, 300, 1700].iter().enumerate() {
                std::thread::sleep(std::time::Duration::from_millis(*delay));
                let verified = driver
                    .verify_recorded_field(&capture)
                    .map_err(|e| e.to_string());
                let image = driver
                    .screenshot_field_feedback(&fixture.selector)
                    .map_err(|e| e.to_string())?;
                let name = format!("widget-{index}.png");
                let png =
                    base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &image)
                        .map_err(|_| "Invalid screenshot")?;
                fs::write(folder.join(&name), &png).map_err(|e| e.to_string())?;
                let replay = driver
                    .rehearsal_replay_report()
                    .map_err(|e| e.to_string())?;
                let activity = observed_replay_activity(Some(&initial), Some(&replay));
                assert_eq!(activity["status"], "observed");
                observations.push(json!({"elapsed_ms":started.elapsed().as_millis(),"requested_delay_ms":delay,"native_verified":verified.is_ok(),"error":verified.err(),"image":name,"sha256":waypoint_domain::sha256_hex(&png),"replay":replay,"replay_activity":activity}));
            }
            let mut report = json!({"scope":"native file-widget diagnostics only; no local-model or whole-workflow credit","appcontainer":ready.appcontainer,"capabilities":ready.capabilities,"initial_replay":initial,"observations":observations});
            if fixture.check_review_recovery {
                recover_field_observation(&mut driver, &mut capture, Some(&initial), || Ok(()))?;
                driver
                    .verify_recorded_field_observation(&capture)
                    .map_err(|e| e.to_string())?;
                let refreshed = ScreenshotArchive::new(folder).save(capture.image())?;
                // Even the same URL and schema can be a new document. Use a
                // fresh replay baseline so that document/value validation
                // independently refuses the old capture after reopening.
                driver.open(&fixture.url).map_err(|e| e.to_string())?;
                let after_reopen = driver
                    .rehearsal_replay_report()
                    .map_err(|e| e.to_string())?;
                verify_recovery_replay(&mut driver, Some(&after_reopen))?;
                let refusal = recover_field_observation(
                    &mut driver,
                    &mut capture,
                    Some(&after_reopen),
                    || Ok(()),
                )
                .expect_err("A reopened document cannot reuse a previous entry");
                report["review_recovery"] = json!({
                    "refreshed_attachment_verified":true,
                    "image":refreshed.0,
                    "sha256":refreshed.1,
                    "reopened_document_refused":refusal,
                    "replay":driver.rehearsal_replay_report().map_err(|e| e.to_string())?,
                });
            }
            Ok(report)
        })();
        let close = driver.execute(&BrowserCommand::Close);
        let report = json!({"result":result,"browser_closed":close.is_ok()});
        fs::write(
            folder.join("widget-probe.private.json"),
            serde_json::to_vec_pretty(&report).unwrap(),
        )
        .unwrap();
        assert!(close.is_ok());
        assert!(result.is_ok(), "private probe output retained");
        for observation in report["result"]["Ok"]["observations"].as_array().unwrap() {
            assert_eq!(observation["replay"]["cached_non_read_replies"], 0);
            assert_eq!(observation["replay"]["unmanaged_child_sessions"], 0);
        }
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "explicit hashed fictional replay and owned headless browser"]
    fn recorded_terminal_view_is_saved_for_manual_review() {
        use waypoint_applications::{
            driver::{BrowserDriver, DriverError, LiveForm},
            form_mapping::{BrowserCommand, FormFieldType},
        };
        use waypoint_browser::{
            rehearsal::RehearsalConfig, CdpDriver, RecordedSectionChoice, RecordedSectionIntent,
            RecordedSectionOption, RecordedSectionOutcome, RecordedSectionReviewer,
            RecordedSectionStop, RecordedTargetCapture,
        };

        struct FixtureNavigation<'a> {
            label: &'a str,
            intent: RecordedSectionIntent,
        }

        impl RecordedSectionReviewer for FixtureNavigation<'_> {
            fn choose(
                &mut self,
                _: &LiveForm,
                options: &[RecordedSectionOption],
                _: &mut dyn FnMut() -> Result<String, DriverError>,
            ) -> Result<Option<RecordedSectionChoice>, DriverError> {
                let mut matching = options
                    .iter()
                    .filter(|option| option.eligible && option.label == self.label);
                let target = matching.next().filter(|_| matching.next().is_none());
                Ok(target.map(|option| RecordedSectionChoice {
                    control: option.id,
                    intent: self.intent,
                }))
            }

            fn verify(&mut self, target: &RecordedTargetCapture) -> Result<(), DriverError> {
                assert_eq!(target.label(), self.label);
                assert_eq!(target.kind(), "button");
                Ok(())
            }
        }

        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fixture {
            python: PathBuf,
            config: RehearsalConfig,
            sections: Vec<Vec<(String, Option<String>)>>,
            #[serde(default)]
            navigation_labels: Vec<String>,
            #[serde(default)]
            measure_first_section: bool,
            expected_horizontal_input: Option<String>,
            #[serde(default)]
            embedded: bool,
            summary: Option<SummaryQualification>,
        }

        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct SummaryQualification {
            expected_status: String,
            comparison_statuses: Option<Vec<String>>,
            test_visual_observation: Option<Value>,
            #[serde(default)]
            test_detail_observations: Vec<Value>,
            expected_detail_images: Option<Vec<usize>>,
            expected_attachment_statuses: Option<Vec<Option<String>>>,
            #[serde(default)]
            check_scroll_sentinel: bool,
            #[serde(default)]
            check_panel_scroll: bool,
            model: Option<crate::private_inference::Selection>,
            replacement_url: Option<String>,
        }
        let target = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .canonicalize()
            .unwrap();
        let input = PathBuf::from(std::env::var_os("WAYPOINT_REVIEW_VIEW_FIXTURE").unwrap())
            .canonicalize()
            .unwrap();
        assert!(input.starts_with(&target));
        let bytes = read(&input, 128 * 1024).unwrap();
        assert_eq!(
            waypoint_domain::sha256_hex(&bytes),
            std::env::var("WAYPOINT_REVIEW_VIEW_FIXTURE_SHA256").unwrap()
        );
        let fixture: Fixture = serde_json::from_slice(&bytes).unwrap();
        assert!(
            fixture.navigation_labels.is_empty()
                || fixture.navigation_labels.len() == fixture.sections.len()
        );
        assert_eq!(fixture.config.schema, 2);
        assert!(fixture.config.replay_manifest.is_some());
        assert!(fixture
            .config
            .content_root
            .canonicalize()
            .unwrap()
            .starts_with(&target));
        let output = input.parent().unwrap().join("review-observation");
        fs::create_dir(&output).unwrap();
        let attachment_manifest = fixture
            .config
            .attachments
            .as_ref()
            .map(|files| files.files.clone())
            .unwrap_or_default();
        let duration = std::time::Duration::from_secs(fixture.config.seconds);
        let (mut driver, ready) =
            CdpDriver::launch_rehearsal(&fixture.python, fixture.config).unwrap();
        driver.begin_recorded_call_timing().unwrap();
        let started = std::time::Instant::now();
        let mut entry_timings = Vec::new();
        let mut saved_horizontal_input = false;
        let observed = (|| -> Result<Value, String> {
            let mut form = driver
                .open(&ready.entry_url)
                .map_err(|error| error.to_string())?;
            if fixture.embedded {
                let captured = driver
                    .captured_frames()
                    .map_err(|error| error.to_string())?;
                assert_eq!(captured.uninspected, 0);
                assert!(!captured.truncated);
                assert_eq!(captured.frames.len(), 1);
                form = driver
                    .enter_captured_frame(&captured.frames[0])
                    .map_err(|error| error.to_string())?;
            }
            let mut prior = Vec::new();
            let mut verified_entries = 0;
            let mut untouched_entries = 0;
            let mut prepared = Vec::new();
            let mut summary_attachments = std::collections::BTreeMap::new();
            let mut transitions = Vec::new();
            for (index, expected) in fixture.sections.iter().enumerate() {
                assert_eq!(form.schema.fields.len(), expected.len());
                let mut entries = Vec::new();
                let mut untouched = Vec::new();
                for (field, (label, value)) in form.schema.fields.iter().zip(expected) {
                    assert_eq!(&field.label, label);
                    let Some(value) = value else {
                        assert!(!field.required);
                        untouched.push(field);
                        continue;
                    };
                    let previous: Vec<_> = entries.iter().collect();
                    let entry_started = std::time::Instant::now();
                    let entry = driver.rehearse_recorded_field_progressive(
                        &form,
                        &field.selector,
                        value,
                        &previous,
                        |target| {
                            assert_eq!(target.label(), label);
                            Ok(())
                        },
                    );
                    entry_timings.push(json!({"section":index+1,"field":entries.len()+1,
                        "seconds":entry_started.elapsed().as_secs_f64(),"verified":entry.is_ok()}));
                    let entry = entry.map_err(|error| error.to_string())?;
                    assert_eq!(entry.observed_value(), value);
                    if fixture.expected_horizontal_input.as_ref() == Some(label) {
                        let panes = entry
                            .horizontal_input_images()
                            .ok_or("Expected captured text viewports")?
                            .map_err(str::to_owned)?;
                        assert!(panes.extent > 0 && panes.extent < panes.width);
                        assert_ne!(panes.start, panes.end);
                        let images = output.join("horizontal-input");
                        fs::create_dir(&images).map_err(|error| error.to_string())?;
                        let mut evidence = ScreenshotArchive::new(&images);
                        let mut report = json!({});
                        save_field_images(&mut evidence, &entry, &mut report)?;
                        fs::write(
                            images.join("capture.private.json"),
                            serde_json::to_vec_pretty(&report).unwrap(),
                        )
                        .map_err(|error| error.to_string())?;
                        saved_horizontal_input = true;
                    }
                    if let Some(selection) = entry.selected_option() {
                        entry_timings.last_mut().unwrap()["selection"] = json!(selection);
                    }
                    assert!(entry.continuation().is_none());
                    if fixture.summary.is_some() {
                        let key = waypoint_browser::SummaryKey::from_field(field);
                        let mut record = json!({"summary_key":key,"intended_value":value,
                            "status":"visually_matched","native_verified":true,"kind":entry.kind()});
                        if matches!(entry.kind(), waypoint_browser::RecordedFieldKind::File) {
                            assert!(driver.verify_empty_file_field(&field.selector).is_err());
                            let sha256 = attachment_manifest
                                .get(value)
                                .expect("fixture file manifest");
                            record["attachment"] = json!({"name":value,"sha256":sha256});
                            summary_attachments.insert(
                                prepared.len(),
                                driver
                                    .capture_recorded_attachment_witness(&entry, sha256)
                                    .map_err(|error| error.to_string()),
                            );
                        }
                        prepared.push(record);
                    }
                    entries.push(entry);
                    verified_entries += 1;
                }
                for field in untouched {
                    match &field.field_type {
                        FormFieldType::File => driver.verify_empty_file_field(&field.selector),
                        _ => driver.verify_text_value(&field.selector, ""),
                    }
                    .map_err(|error| error.to_string())?;
                    untouched_entries += 1;
                }
                eprintln!(
                    "Verified all {} fields in fictional section {} after {:.1}s",
                    entries.len(),
                    index + 1,
                    started.elapsed().as_secs_f64(),
                );
                let fields: Vec<_> = entries.iter().collect();
                let outcome = if let Some(label) = fixture.navigation_labels.get(index) {
                    let intent = if index + 1 == fixture.sections.len() {
                        RecordedSectionIntent::Review
                    } else {
                        RecordedSectionIntent::Continue
                    };
                    driver.advance_recorded_section_planned(
                        &form,
                        &prior,
                        &fields,
                        true,
                        &mut FixtureNavigation { label, intent },
                    )
                } else {
                    driver.advance_recorded_section_reviewed(
                        &form,
                        &prior,
                        &fields,
                        true,
                        |target| {
                            assert_eq!(target.label(), "Continue");
                            assert_eq!(target.kind(), "button");
                            Ok(())
                        },
                    )
                }
                .map_err(|error| error.to_string())?;
                if index + 1 < fixture.sections.len() {
                    let RecordedSectionOutcome::Advanced {
                        form: next,
                        document_transition,
                        ..
                    } = outcome
                    else {
                        return Err(format!(
                            "The replay did not advance from section {}",
                            index + 1
                        ));
                    };
                    if fixture.measure_first_section {
                        assert_eq!(
                            saved_horizontal_input,
                            fixture.expected_horizontal_input.is_some()
                        );
                        return Ok(
                            json!({"scope":"first_section_only","entry_fields":verified_entries,"sections":1,"advanced":true}),
                        );
                    }
                    transitions.extend(document_transition);
                    prior.push(form);
                    form = next;
                    continue;
                }
                let RecordedSectionOutcome::ReviewRequired {
                    reason: RecordedSectionStop::NoEditableFields,
                    form,
                    image,
                    summary,
                    document_transition,
                    ..
                } = outcome
                else {
                    return Err("The terminal observation was unavailable".into());
                };
                transitions.extend(document_transition);
                let controls = driver.page_controls().map_err(|error| error.to_string())?;
                assert!(!controls.incomplete);
                assert_eq!(controls.controls.len(), 1);
                assert_eq!(controls.controls[0].label, "Submit application");
                let replay = driver
                    .rehearsal_replay_report()
                    .map_err(|error| error.to_string())?;
                for key in [
                    "blocked",
                    "cached_non_read_replies",
                    "unreplayed_transports",
                    "unmanaged_child_sessions",
                ] {
                    assert_eq!(replay[key], 0, "{key}");
                }
                assert_eq!(replay["unsupported_targets"], json!({}));
                let mut evidence = ScreenshotArchive::new(&output);
                let mut view = save_review_observation(
                    &mut evidence,
                    "Page",
                    &form,
                    &image,
                    fixture.embedded,
                    (1, index + 1, index + 1),
                )?;
                assert_eq!(view["field_count"], 0);
                assert_eq!(view["review_observation"], true);
                assert_eq!(view["final_review"], false);
                let path = output.join(view["image"].as_str().unwrap());
                assert_eq!(
                    waypoint_domain::sha256_hex(&fs::read(path).unwrap()),
                    view["sha256"]
                );
                let mut model_admission = Value::Null;
                let mut summary_scroll_events = Value::Null;
                let mut panel_scroll = Value::Null;
                if let Some(qualification) = &fixture.summary {
                    let submit = &controls.controls[0].selector;
                    let observe_panel = |driver: &mut CdpDriver| -> Result<(i64, u64), String> {
                        let top = driver
                            .read_attribute(submit, "data-panel-top")
                            .map_err(|error| error.to_string())?
                            .and_then(|value| value.parse().ok())
                            .ok_or("Panel position was not observed")?;
                        let events = driver
                            .read_attribute(submit, "data-panel-events")
                            .map_err(|error| error.to_string())?
                            .and_then(|value| value.parse().ok())
                            .ok_or("Panel scroll events were not observed")?;
                        Ok((top, events))
                    };
                    let panel_before = qualification
                        .check_panel_scroll
                        .then(|| observe_panel(&mut driver))
                        .transpose()?;
                    let summary = summary.ok_or("The native review summary was missing")?;
                    if let Some(replacement) = &qualification.replacement_url {
                        let replacement_form = driver
                            .open(replacement)
                            .map_err(|error| error.to_string())?;
                        assert_eq!(replacement_form.schema.fields, form.schema.fields);
                        assert_eq!(replacement_form.walls, form.walls);
                    }
                    let report = if let Some(selection) = &qualification.model {
                        assert!(qualification.test_visual_observation.is_none());
                        let _lease = crate::doc_suggest::lease()?;
                        let task = "terminal-summary-qualification";
                        let attempt = output.join(task);
                        let screenshots = attempt.join("screenshots");
                        fs::create_dir(&attempt).map_err(|error| error.to_string())?;
                        fs::create_dir(&screenshots).map_err(|error| error.to_string())?;
                        crate::private_inference::create_namespace(&attempt, task)?;
                        let namespace =
                            crate::private_inference::checked_namespace(&attempt, task)?;
                        let deadline = std::time::Instant::now() + duration;
                        let observed = crate::llama_cpp_runtime::run_rehearsal(
                            selection.native_selection(),
                            &namespace,
                            duration,
                            |client| {
                                let mut vision = RehearsalVision::native(client, deadline);
                                Ok(crate::recorded_summary::inspect(
                                    &mut driver,
                                    &form,
                                    &image,
                                    summary,
                                    crate::recorded_summary::PreparedSummary {
                                        entries: &prepared,
                                        attachments: &summary_attachments,
                                        transitions: &transitions,
                                    },
                                    |image| evidence.save(image),
                                    |input| vision.read_summary(input),
                                ))
                            },
                        );
                        let drained = crate::private_inference::cleanup_namespace(&attempt, task);
                        let (report, mut admission) = observed.map_err(|error| match error {
                            crate::llama_cpp_runtime::RunFailure::Unavailable(message)
                            | crate::llama_cpp_runtime::RunFailure::Cleanup(message) => message,
                        })?;
                        drained?;
                        admission["mode"] = json!("private");
                        admission["session_closed"] = json!(true);
                        model_admission = admission;
                        report
                    } else {
                        let mut details = qualification.test_detail_observations.iter();
                        crate::recorded_summary::inspect(
                            &mut driver,
                            &form,
                            &image,
                            summary,
                            crate::recorded_summary::PreparedSummary {
                                entries: &prepared,
                                attachments: &summary_attachments,
                                transitions: &transitions,
                            },
                            |image| evidence.save(image),
                            |input| match input {
                                crate::recorded_summary::SummaryVisual::Viewport(_) => {
                                    qualification
                                        .test_visual_observation
                                        .clone()
                                        .ok_or("Visual test input missing".into())
                                }
                                crate::recorded_summary::SummaryVisual::DocumentPhase(_)
                                | crate::recorded_summary::SummaryVisual::Region(_)
                                | crate::recorded_summary::SummaryVisual::Heading(_)
                                | crate::recorded_summary::SummaryVisual::SeparateAnswer(_) => {
                                    details
                                        .next()
                                        .cloned()
                                        .ok_or("Detail test input missing".into())
                                }
                            },
                        )
                    };
                    view["final_review"] = json!(report["status"] == "answers_verified");
                    view["final_summary"] = report;
                    assert_eq!(
                        driver.page_controls().map_err(|error| error.to_string())?,
                        controls
                    );
                    if qualification.check_scroll_sentinel {
                        let events = driver
                            .read_attribute(submit, "data-scroll-events")
                            .map_err(|error| error.to_string())?;
                        assert_eq!(events.as_deref(), Some("0"));
                        summary_scroll_events = json!(0);
                    }
                    if let Some((top, events)) = panel_before {
                        let after = observe_panel(&mut driver)?;
                        assert_eq!(after.0, top);
                        assert!(after.1 > events);
                        let final_replay = driver
                            .rehearsal_replay_report()
                            .map_err(|error| error.to_string())?;
                        assert_eq!(final_replay["blocked"], 0);
                        assert_eq!(final_replay["cached_non_read_replies"], 0);
                        assert_eq!(final_replay["external_delivery"], "not_performed_by_replay");
                        panel_scroll =
                            json!({"before":top,"after":after.0,"event_count":after.1-events});
                    }
                }
                if fixture.embedded {
                    driver
                        .leave_captured_frame()
                        .map_err(|error| error.to_string())?;
                }
                return Ok(
                    json!({"entry_fields":verified_entries,"untouched_blank_fields":untouched_entries,
                        "sections":index+1,"document_transitions":transitions,"view":view,"replay":replay,
                        "delivery_control_unchanged":true,"summary_scroll_events":summary_scroll_events,"panel_scroll":panel_scroll,
                        "model_admission":model_admission}),
                );
            }
            Err("The fictional fixture supplied no terminal section".into())
        })();
        let profile = json!({"scope":if fixture.measure_first_section{"first_section_only"}else{"full_fixture"},
            "entries":entry_timings,"elapsed_seconds":started.elapsed().as_secs_f64(),
            "calls":driver.take_recorded_call_timing()});
        let close = driver.execute(&BrowserCommand::Close);
        fs::write(
            output.join("timing.private.json"),
            serde_json::to_vec_pretty(&profile).unwrap(),
        )
        .unwrap();
        let mut saved = observed.unwrap_or_else(|error| panic!("{error}; close: {close:?}"));
        close.unwrap();
        saved["browser_closed"] = json!(true);
        fs::write(
            output.join("report.private.json"),
            serde_json::to_vec_pretty(&saved).unwrap(),
        )
        .unwrap();
        if let Some(summary) = fixture.summary {
            let report = &saved["view"]["final_summary"];
            assert_eq!(report["status"], summary.expected_status);
            if let Some(comparisons) = summary.comparison_statuses {
                let checks: Vec<_> = report["comparisons"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|check| check["status"].as_str().unwrap())
                    .collect();
                assert_eq!(checks, comparisons);
            }
            if summary.replacement_url.is_some() {
                assert_eq!(report["native_revalidated"], false);
            }
            if let Some(expected) = summary.expected_attachment_statuses {
                let comparisons = report["comparisons"].as_array().unwrap();
                let statuses: Vec<_> = comparisons
                    .iter()
                    .map(|check| check["attachment"]["status"].as_str().map(str::to_owned))
                    .collect();
                assert_eq!(statuses, expected);
                let mut verified = 0;
                for (check, filename) in comparisons.iter().zip(
                    fixture
                        .sections
                        .iter()
                        .flatten()
                        .filter_map(|(_, value)| value.as_ref()),
                ) {
                    if check["attachment"]["status"] == "retained" {
                        verified += 1;
                        assert_eq!(check["attachment"]["sha256"], attachment_manifest[filename]);
                    }
                }
                assert_eq!(report["attachment_matched_count"], verified);
            }
            if let Some(expected) = summary.expected_detail_images {
                let details = report["detail_reads"]
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let recorded: Vec<_> = details
                    .iter()
                    .map(|detail| {
                        let images = detail["images"].as_array().unwrap();
                        for image in images {
                            let bytes =
                                fs::read(output.join(image["image"].as_str().unwrap())).unwrap();
                            assert_eq!(image["sha256"], waypoint_domain::sha256_hex(&bytes));
                        }
                        images.len()
                    })
                    .collect();
                assert_eq!(recorded, expected);
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn staged_document_roles_have_distinct_bytes_and_never_overwrite() {
        let folder = tempfile::tempdir().unwrap();
        let screenshots = folder.path().join("screenshots");
        fs::create_dir(&screenshots).unwrap();
        let documents = stage_sample_attachments(&screenshots).unwrap();
        assert_ne!(
            documents.files[SAMPLE_RESUME],
            documents.files[SAMPLE_COVER]
        );
        assert_eq!(
            fs::read(documents.root.join(SAMPLE_RESUME)).unwrap(),
            SAMPLE_PDF
        );
        assert_eq!(
            fs::read(documents.root.join(SAMPLE_COVER)).unwrap(),
            SAMPLE_COVER_PDF
        );
        assert!(sample_attachment_bytes("unknown.pdf").is_none());
        assert!(stage_sample_attachments(&screenshots).is_err());
        assert_eq!(
            fs::read(documents.root.join(SAMPLE_COVER)).unwrap(),
            SAMPLE_COVER_PDF
        );
    }

    #[cfg(windows)]
    #[test]
    fn rehearsal_without_a_qualified_visual_model_stops_before_entry() {
        let result = Rehearsal::with_vision(
            RehearsalVision::manual(std::time::Instant::now()),
            false,
            None,
            std::time::Duration::ZERO,
        )
        .finish(0);
        assert_eq!(result["halted"], true);
        assert_eq!(result["visual_gate"]["required"], true);
        assert_eq!(result["visual_gate"]["available"], false);
        assert_eq!(result["visual_gate"]["targets"], json!([]));
        assert_eq!(result["fields"], json!([]));
    }

    #[cfg(windows)]
    #[test]
    fn conditional_stop_identifies_the_first_changed_entry_and_retires_all_affected_checks() {
        let valid = json!({"view":1, "status":"visually_matched", "native_verified":true});
        let mut entries = vec![valid.clone(); 3];
        assert!(Rehearsal::changed_entry_stop(2, &mut entries, std::iter::empty()).is_none());
        let stop = Rehearsal::changed_entry_stop(3, &mut entries, [1, 2].into_iter()).unwrap();
        assert_eq!(
            stop,
            json!({"view":3, "status":"stopped", "reason":"field_changed", "changed_entry":2})
        );
        assert_eq!(entries[0], valid);
        for field in &entries[1..] {
            assert_eq!(field["status"], "changed_after_entry");
            assert_eq!(field["native_verified"], false);
        }
    }

    #[cfg(windows)]
    #[test]
    fn invalidation_retires_verification_but_preserves_original_evidence() {
        let mut field = json!({"status":"visually_matched","native_verified":true,
            "attachment":{"name":"example.pdf"},"image":"0003.png","native_value":"example.pdf"});
        invalidate_entry(&mut field);
        invalidate_entry(&mut field);
        assert_eq!(field["status"], "changed_after_entry");
        assert_eq!(field["native_verified"], false);
        assert!(field.get("attachment").is_none());
        assert_eq!(field["image"], "0003.png");
        assert_eq!(field["native_value"], "example.pdf");
    }

    #[cfg(windows)]
    #[test]
    fn navigation_end_waits_for_frame_inspection_before_manual_handoff() {
        use waypoint_browser::RecordedSectionStop;
        for complete in [true, false] {
            let mut run = Rehearsal::with_vision(
                RehearsalVision::manual(std::time::Instant::now()),
                false,
                None,
                std::time::Duration::ZERO,
            );
            run.halted = false;
            if complete {
                run.record_section_stop(1, RecordedSectionStop::NoForwardControl, &[]);
                assert!(!run.halted);
                run.record_section_stop(2, RecordedSectionStop::NoForwardControl, &[]);
                assert!(!run.halted);
            }
            let before = run.sections.clone();
            run.finish_frame_inspection(
                &[json!({"kind":"page"}), json!({"kind":"frame"})],
                complete,
            );
            assert!(run.halted);
            assert_eq!(run.sections, before);
        }
    }

    #[cfg(windows)]
    #[test]
    fn uncertain_navigation_blocks_later_frame_edits() {
        use waypoint_browser::RecordedSectionStop::*;
        for reason in [
            AmbiguousControl,
            IncompleteControls,
            ControlChanged,
            NavigationNeedsReview,
        ] {
            let mut run = Rehearsal::with_vision(
                RehearsalVision::manual(std::time::Instant::now()),
                false,
                None,
                std::time::Duration::ZERO,
            );
            run.halted = false;
            run.record_section_stop(1, reason, &[]);
            run.record_section_stop(2, NoForwardControl, &[]);
            assert!(run.halted);
        }
    }

    #[cfg(windows)]
    #[test]
    fn required_field_stop_halts_entry_across_saved_scopes() {
        use waypoint_applications::form_mapping::FormField;
        use waypoint_browser::RecordedSectionStop;

        let mut rehearsal = Rehearsal::with_vision(
            RehearsalVision::manual(std::time::Instant::now()),
            false,
            None,
            std::time::Duration::ZERO,
        );
        rehearsal.halted = false;
        let fields: Vec<FormField> = serde_json::from_value(json!([
            {"selector":"#period","label":"Earlier employment — End month",
             "field_type":"text","required":true,"sensitive":false},
            {"selector":"#reference","label":"Reference email",
             "field_type":"text","required":false,"sensitive":false}
        ]))
        .unwrap();
        rehearsal.record_section_stop(1, RecordedSectionStop::NoForwardControl, &fields);
        assert!(!rehearsal.halted);
        rehearsal.record_section_stop(2, RecordedSectionStop::RequiredFieldsUnverified, &fields);
        let report = rehearsal.finish(0);
        assert_eq!(report["halted"], true);
        assert_eq!(
            report["sections"][1],
            json!({"view":2,"status":"stopped","reason":"required_fields_unverified",
                "unverified_required_fields":["Earlier employment — End month"]})
        );
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "explicit hashed fictional replay and owned headless browser"]
    fn refused_model_keeps_a_read_only_saved_view() {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fixture {
            source: Source,
            url: String,
            python: PathBuf,
            config: waypoint_browser::rehearsal::RehearsalConfig,
        }
        let target = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .canonicalize()
            .unwrap();
        let input = PathBuf::from(std::env::var_os("WAYPOINT_MODEL_REFUSAL_FIXTURE").unwrap())
            .canonicalize()
            .unwrap();
        assert!(input.starts_with(&target));
        let bytes = read(&input, 128 * 1024).unwrap();
        assert_eq!(
            waypoint_domain::sha256_hex(&bytes),
            std::env::var("WAYPOINT_MODEL_REFUSAL_FIXTURE_SHA256").unwrap()
        );
        let fixture: Fixture = serde_json::from_slice(&bytes).unwrap();
        assert!(fixture.source.rehearse);
        assert!(fixture
            .source
            .directory
            .canonicalize()
            .unwrap()
            .starts_with(&target));
        let folder = input.parent().unwrap();
        use crate::model_preferences::{ModelFile, NativeChoice};

        let task = "model-refusal-qualification";
        let attempt = folder.join(task);
        let screenshots = attempt.join("screenshots");
        fs::create_dir(&attempt).unwrap();
        fs::create_dir(&screenshots).unwrap();
        crate::private_inference::create_namespace(&attempt, task).unwrap();
        let missing = |name| ModelFile {
            path: attempt.join(name),
            size: 1,
            sha256: "a".repeat(64),
        };
        let selected = crate::private_inference::Selection {
            choice: None,
            native_choice: Some(NativeChoice {
                name: "Unavailable fixture model".into(),
                weights: missing("weights.gguf"),
                projector: missing("vision.gguf"),
                context_tokens: 65_536,
            }),
            cache_root: folder.join("unused-model-cache"),
        };
        let result = render(
            &fixture.source,
            &fixture.url,
            &fixture.python,
            fixture.config,
            &screenshots,
            Some(&selected),
            task,
        );
        let drained = crate::private_inference::cleanup_namespace(&attempt, task);
        let result = result.unwrap();
        drained.unwrap();
        assert_eq!(result["model_admission"]["mode"], "unavailable");
        assert!(result["model_admission"]["reason"]
            .as_str()
            .unwrap()
            .starts_with("Cannot use the saved GGUF pair"));
        assert!(!attempt.join("model-session.json").exists());
        assert_eq!(result["rehearsal"]["halted"], true);
        assert_eq!(result["rehearsal"]["fields"], json!([]));
        assert_eq!(result["rehearsal"]["visual_gate"]["targets"], json!([]));
        assert_eq!(result["rehearsal"]["visual_gate"]["available"], false);
        let view = &result["views"][0];
        assert!(view["field_count"].as_u64().unwrap() > 0);
        let png = read(
            &screenshots.join(view["image"].as_str().unwrap()),
            6 * 1024 * 1024,
        )
        .unwrap();
        assert_eq!(view["sha256"], waypoint_domain::sha256_hex(&png));
        assert_eq!(result["replay"]["blocked"], 0);
        assert_eq!(result["replay"]["cached_non_read_replies"], 0);
        fs::write(
            folder.join("model-refusal.private.json"),
            serde_json::to_vec_pretty(&result).unwrap(),
        )
        .unwrap();
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "loads one selected local vision model into an owned private runtime; fictional archive only"]
    fn automatic_private_model_rehearsal() {
        run_automatic_rehearsal(None);
    }

    #[cfg(windows)]
    pub(crate) fn run_automatic_rehearsal(interruption: Option<(&Path, &str)>) {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fixture {
            source: Source,
            python: PathBuf,
            config: waypoint_browser::rehearsal::RehearsalConfig,
            manifest_sha256: String,
            url: String,
            #[serde(default)]
            simulate_initial_review_pressure: bool,
            #[serde(default)]
            simulate_review_pressure_entries: Vec<usize>,
            checked_history: Option<Value>,
            frozen_contacts: Option<Value>,
            #[serde(default)]
            include_fictional_contacts: bool,
            journey: Option<Journey>,
            #[serde(default)]
            collect_only: bool,
            expected_candidate_snapshot_sha256: Option<String>,
        }
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Journey {
            sections: Vec<Vec<(String, String)>>,
            #[serde(default)]
            stops_at_repeated_section: bool,
            #[serde(default)]
            conditional_replans: usize,
            final_review: Option<FinalReview>,
        }
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct FinalReview {
            attachments: std::collections::BTreeMap<String, String>,
            untouched: Vec<String>,
        }
        let path = PathBuf::from(
            std::env::var_os("WAYPOINT_AUTO_MODEL_FIXTURE")
                .expect("Hash-bound private fixture required"),
        );
        let target = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .canonicalize()
            .unwrap();
        assert!(path.canonicalize().unwrap().starts_with(&target));
        let bytes = read(&path, 128 * 1024).unwrap();
        assert_eq!(
            waypoint_domain::sha256_hex(&bytes),
            std::env::var("WAYPOINT_AUTO_MODEL_FIXTURE_SHA256").unwrap()
        );
        let mut fixture: Fixture = serde_json::from_slice(&bytes).unwrap();
        assert!(fixture.source.rehearse);
        assert!(!fixture.collect_only || fixture.journey.is_none());
        assert_eq!(
            fixture.expected_candidate_snapshot_sha256.is_some(),
            fixture.collect_only
                && (fixture.checked_history.is_some() || fixture.frozen_contacts.is_some())
        );
        let folder = path.parent().unwrap();
        let (attempt, task) = match interruption {
            Some((attempt, task)) => {
                assert!(fixture.collect_only && !fixture.source.public_research);
                assert!(url::Url::parse(&fixture.url)
                    .unwrap()
                    .host_str()
                    .unwrap()
                    .ends_with(".invalid"));
                assert!(attempt.canonicalize().unwrap().starts_with(&target));
                (attempt.to_owned(), task)
            }
            None => {
                let attempt = folder.join("automatic-rehearsal");
                fs::create_dir(&attempt).unwrap();
                fs::create_dir(attempt.join("screenshots")).unwrap();
                (attempt, "automatic-rehearsal")
            }
        };
        let screenshots = attempt.join("screenshots");
        assert!(!fixture.include_fictional_contacts || fixture.checked_history.is_some());
        let history = fixture.checked_history.is_some();
        let contacts = fixture.frozen_contacts.is_some();
        if contacts {
            assert!(fixture.collect_only && !history && !fixture.include_fictional_contacts);
        }
        if history || contacts {
            assert!(fixture.journey.is_some() || fixture.collect_only);
            assert!(fixture.source.candidate_snapshot_sha256.is_none());
            if interruption.is_none() {
                fs::create_dir(attempt.join("materials")).unwrap();
            }
            let mut profile = if let Some(profile) = fixture.frozen_contacts {
                assert!(profile.as_object().is_some_and(|fields| !fields.is_empty()));
                profile
            } else if fixture.include_fictional_contacts {
                serde_json::from_str(include_str!("../data/rehearsal-profile.json")).unwrap()
            } else {
                json!({})
            };
            if let Some(checked) = fixture.checked_history {
                profile["career_history"] = json!(checked.to_string());
            }
            fixture.source.candidate_snapshot_sha256 = Some(
                crate::rehearsal_candidate::stage_inputs(
                    &waypoint_workspace::Workspace::in_memory().unwrap(),
                    &screenshots,
                    &fixture.source.job_id,
                    Some(&profile.to_string()),
                    crate::rehearsal_candidate::InputSelection {
                        history,
                        contacts: contacts || fixture.include_fictional_contacts,
                        ..Default::default()
                    },
                    &[],
                    || Ok(()),
                )
                .unwrap(),
            );
        }
        if fixture.collect_only {
            assert_eq!(
                fixture.source.candidate_snapshot_sha256,
                fixture.expected_candidate_snapshot_sha256,
                "Staged candidate differs from the frozen corpus input"
            );
        }
        let lease = crate::doc_suggest::lease().unwrap();
        let strata = std::env::var_os("SJS_STRATA_REHEARSAL").is_some();
        if strata {
            assert_eq!(std::env::var("SJS_STRATA_REHEARSAL").as_deref(), Ok("1"));
            assert!(fixture.collect_only, "Grade Strata against frozen truth");
        } else {
            assert!(
                crate::llama_cpp_runtime::verified_runtime().is_ok(),
                "Stage the verified native runtime before qualification"
            );
        }
        crate::private_inference::create_namespace(&attempt, task).unwrap();
        let mut simulated: std::collections::BTreeSet<_> = fixture
            .simulate_review_pressure_entries
            .iter()
            .copied()
            .collect();
        assert_eq!(
            simulated.len(),
            fixture.simulate_review_pressure_entries.len()
        );
        assert!(!simulated.contains(&0));
        if fixture.simulate_initial_review_pressure {
            simulated.insert(1);
        }
        TEST_FIELD_MEMORY_REFUSALS.with(|entries| *entries.borrow_mut() = simulated.clone());
        let result = render(
            &fixture.source,
            &fixture.url,
            &fixture.python,
            fixture.config,
            &screenshots,
            Some(&crate::private_inference::Selection {
                choice: None,
                native_choice: None,
                cache_root: folder.join("model-cache"),
            }),
            task,
        );
        let cleanup = crate::private_inference::cleanup_namespace(&attempt, task);
        if interruption.is_some() {
            cleanup.unwrap();
            result.unwrap();
            panic!("Rehearsal ended before the interruption");
        }
        if let Ok(value) = &result {
            fs::write(
                folder.join("automatic-rehearsal.private.json"),
                serde_json::to_vec_pretty(value).unwrap(),
            )
            .unwrap();
        }
        cleanup.unwrap();
        let result = result.unwrap();
        let admission = &result["model_admission"];
        let engine = if strata { "Strata" } else { "llama.cpp" };
        if strata && fixture.collect_only && admission["mode"] == "unused" {
            // Only the independent corpus grader knows whether this stop was expected.
            assert_eq!(admission, &json!({"mode":"unused","session_closed":true}));
            assert_eq!(result["rehearsal"]["fields"], json!([]));
            assert_eq!(result["rehearsal"].get("vision_model"), Some(&Value::Null));
        } else {
            assert_eq!(admission["mode"], "private");
            assert_eq!(admission["session_closed"], true);
            assert_eq!(admission["engine"], engine);
            assert_eq!(admission["stopped"], true);
        }
        let process_state: Value =
            serde_json::from_slice(&read(&attempt.join("model-session.json"), 4096).unwrap())
                .unwrap();
        assert_eq!(process_state["session_state"], "runtime_closed");
        assert_eq!(process_state["engine"], engine);
        assert_eq!(process_state["parent_pid"], std::process::id());
        let pid = u32::try_from(process_state["pid"].as_u64().unwrap()).unwrap();
        let creation = process_state["creation_token"].as_u64().unwrap();
        assert!(!processkit::process_is_alive(pid, Some(creation)).unwrap());
        fs::write(
            folder.join("process-state.private.json"),
            serde_json::to_vec_pretty(&process_state).unwrap(),
        )
        .unwrap();
        assert_eq!(result["manifest_sha256"], fixture.manifest_sha256);
        assert_eq!(
            result["replay"]["external_delivery"],
            "not_performed_by_replay"
        );
        assert!(!attempt.join("model-runtime").exists());
        assert!(!fs::read_dir(&attempt).unwrap().any(|v| v
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with("local-model-runtime-")));
        if fixture.collect_only {
            return;
        }
        let fields = result["rehearsal"]["fields"].as_array().unwrap();
        let targets = result["rehearsal"]["visual_gate"]["targets"]
            .as_array()
            .unwrap();
        if let Some(journey) = &fixture.journey {
            assert!(!journey.sections.is_empty());
            assert!(!journey.stops_at_repeated_section || journey.final_review.is_none());
            let expected: Vec<_> = journey.sections.iter().flatten().collect();
            assert_eq!(fields.len(), expected.len());
            assert_eq!(result["rehearsal"]["halted"], true);
            let observed_sections = result["rehearsal"]["sections"].as_array().unwrap();
            let sections: Vec<_> = observed_sections
                .iter()
                .filter(|section| section["status"] != "conditional_reinspection")
                .collect();
            assert_eq!(
                observed_sections.len() - sections.len(),
                journey.conditional_replans
            );
            assert_eq!(
                result["rehearsal"]["conditional_replans"],
                journey.conditional_replans
            );
            assert_eq!(sections.len(), journey.sections.len());
            assert!(sections[..sections.len() - 1]
                .iter()
                .all(|section| section["status"] == "advanced"));
            let last_reason = if journey.final_review.is_some() {
                "no_editable_fields"
            } else if journey.stops_at_repeated_section {
                "no_new_section"
            } else {
                "no_forward_control"
            };
            assert_eq!(sections.last().unwrap()["reason"], last_reason);
            assert_eq!(
                targets.len(),
                fields.len() + journey.sections.len()
                    - usize::from(last_reason == "no_forward_control")
            );
            let checkpoints = result["rehearsal"]["progress_checkpoints"]
                .as_array()
                .unwrap();
            assert_eq!(checkpoints.len(), fields.len());
            let mut image_names = std::collections::HashSet::new();
            for (index, ((field, (label, value)), checkpoint)) in
                fields.iter().zip(expected).zip(checkpoints).enumerate()
            {
                assert_eq!(field["label"], *label);
                assert_eq!(field["native_value"], *value);
                assert_eq!(field["native_verified"], true);
                let name = field["image"].as_str().unwrap();
                assert!(image_names.insert(name));
                let image = read(&screenshots.join(name), 6 * 1024 * 1024).unwrap();
                assert_eq!(field["sha256"], waypoint_domain::sha256_hex(&image));
                let saved = read(
                    &attempt.join(checkpoint["file"].as_str().unwrap()),
                    512 * 1024,
                )
                .unwrap();
                assert_eq!(checkpoint["sha256"], waypoint_domain::sha256_hex(&saved));
                let saved: Value = serde_json::from_slice(&saved).unwrap();
                assert_eq!(saved["schema"], 2);
                assert_eq!(saved["entry_index"], index + 1);
                assert_eq!(saved["fields"].as_array().unwrap().len(), 1);
                assert_eq!(saved["fields"][0]["native_value"], *value);
            }
            if let Some(review) = &journey.final_review {
                let views = result["views"].as_array().unwrap();
                let view_number = sections.last().unwrap()["review_view"].as_u64().unwrap();
                let view = &views[view_number as usize - 1];
                let summary = &view["final_summary"];
                let image = read(
                    &screenshots.join(view["image"].as_str().unwrap()),
                    6 * 1024 * 1024,
                )
                .unwrap();
                assert_eq!(view["sha256"], waypoint_domain::sha256_hex(&image));
                assert_eq!(view["final_review"], true);
                assert_eq!(summary["status"], "answers_verified");
                assert_eq!(summary["expected_count"], fields.len());
                assert_eq!(summary["matched_count"], fields.len());
                assert_eq!(summary["native_revalidated"], true);
                assert_eq!(
                    summary["attachment_matched_count"],
                    review.attachments.len()
                );
                let mut retained = std::collections::BTreeMap::new();
                for (check, field) in summary["comparisons"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .zip(fields)
                {
                    assert_eq!(check["status"], "matched");
                    assert_eq!(check["key"], field["summary_key"]);
                    if field["kind"] == "file" {
                        assert_eq!(check["attachment"]["status"], "retained");
                        assert_eq!(check["attachment"]["sha256"], field["attachment"]["sha256"]);
                        let name = field["attachment"]["name"].as_str().unwrap();
                        let digest = check["attachment"]["sha256"].as_str().unwrap();
                        assert!(retained
                            .insert(name.to_owned(), digest.to_owned())
                            .is_none());
                    }
                }
                assert_eq!(retained, review.attachments);
                for label in &review.untouched {
                    assert!(views
                        .iter()
                        .any(|view| view["fields"].as_array().is_some_and(|items| items
                            .iter()
                            .any(|field| field["label"] == label.as_str()
                                && field["required"] == false))));
                    assert!(fields.iter().all(|field| field["label"] != label.as_str()));
                }
            }
        } else {
            assert_eq!(result["rehearsal"]["halted"], true);
            assert_eq!(
                result["rehearsal"]["sections"]
                    .as_array()
                    .unwrap()
                    .last()
                    .unwrap()["reason"],
                "no_forward_control"
            );
            assert_eq!(
                fields
                    .iter()
                    .map(|v| v["label"].as_str().unwrap())
                    .collect::<Vec<_>>(),
                ["First name", "Email", "Country"]
            );
            assert_eq!(targets.len(), 5);
        }
        assert!(fields.iter().all(|v| v["status"] == "visually_matched"));
        if !simulated.is_empty() {
            assert!(TEST_FIELD_MEMORY_REFUSALS.with(|entries| entries.borrow().is_empty()));
            for (index, field) in fields.iter().enumerate() {
                if !simulated.contains(&(index + 1)) {
                    assert!(field.get("visual_recovery").is_none());
                    continue;
                }
                assert_eq!(field["visual_recovery"]["status"], "verified");
                assert_eq!(field["native_verified"], true);
                let note = &field["visual_recovery"]["initial_archive"];
                let original =
                    read(&attempt.join(note["file"].as_str().unwrap()), 512 * 1024).unwrap();
                assert_eq!(note["sha256"], waypoint_domain::sha256_hex(&original));
                let original: Value = serde_json::from_slice(&original).unwrap();
                assert_eq!(original["reason"], "memory_pressure");
                assert_eq!(original["field"]["status"], "visual_unavailable");
                assert_eq!(original["field"]["control"], field["control"]);
                assert_ne!(original["field"]["image"], field["image"]);
                for observed in [&original["field"], field] {
                    let image = read(
                        &screenshots.join(observed["image"].as_str().unwrap()),
                        6 * 1024 * 1024,
                    )
                    .unwrap();
                    assert_eq!(observed["sha256"], waypoint_domain::sha256_hex(&image));
                }
            }
            assert_eq!(result["replay"]["cached_non_read_replies"], 0);
            assert_eq!(result["replay"]["unmanaged_child_sessions"], 0);
        }
        for counter in [
            "blocked",
            "cached_non_read_replies",
            "unreplayed_transports",
            "unmanaged_child_sessions",
        ] {
            assert_eq!(result["replay"][counter], 0, "{counter}");
        }
        assert_eq!(result["replay"]["unsupported_targets"], json!({}));
        assert!(targets.iter().all(|v| v["status"] == "visually_matched"));
        drop(lease);
    }

    #[test]
    fn preview_requires_the_current_job_and_completed_archive() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("saved-copy");
        fs::create_dir(&path).unwrap();
        let source = Source {
            directory: path,
            attempt_id: "copy".into(),
            job_id: "fixture-job".into(),
            rehearse: false,
            public_research: false,
            candidate_snapshot_sha256: None,
            proof: None,
        };
        let url = "https://example.org/fictional";
        let summary_path = source.directory.join("source-page-summary.json");
        let mut summary = json!({"status":"complete","result":{"archive_written":true},"task_id":"copy","attempt_id":"copy","job_id":"fixture-job","source_url_sha256":waypoint_domain::sha256_hex(url.as_bytes())});
        let write =
            |value: &Value| fs::write(&summary_path, serde_json::to_vec(value).unwrap()).unwrap();
        write(&summary);
        assert!(source.validate(url).is_ok());
        for (rehearse, digest, valid) in [
            (false, "a".repeat(64), false),
            (true, "a".repeat(64), true),
            (true, "../candidate.json".into(), false),
            (true, "z".repeat(64), false),
        ] {
            let mut selected: Source =
                serde_json::from_value(serde_json::to_value(&source).unwrap()).unwrap();
            selected.rehearse = rehearse;
            selected.candidate_snapshot_sha256 = Some(digest);
            assert_eq!(selected.validate(url).is_ok(), valid);
        }
        assert!(source.validate("https://example.org/different").is_err());
        summary["job_id"] = json!("other-job");
        write(&summary);
        assert!(source.validate(url).is_err());
        summary["job_id"] = json!("fixture-job");
        summary["result"]["archive_written"] = json!(false);
        write(&summary);
        assert!(source.validate(url).is_err());
    }
}
