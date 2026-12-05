//! File inventories for saved-form rehearsals.
use crate::recorded_preview::{directory, fingerprint_file, read, MAX_ARCHIVED_ANSWER_BYTES};
use crate::rehearsal_candidate::{
    self, MAX_PDF_BYTES, MAX_REVIEW_BYTES, SNAPSHOT_BYTES, SNAPSHOT_FILE,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, path::Path};
use waypoint_domain::{sha256_hex, Sha256Digest};
use waypoint_store::source_runs::{SourceRun, SourceRunReceipt};

const NAME: &str = "preparation-manifest.json";
const INTERRUPTED_NAME: &str = "interrupted-preparation-manifest.json";
const STOPPED_NAME: &str = "stopped-preparation-manifest.json";
const MAX_MANIFEST_BYTES: usize = 512 * 1024;
const MAX_POSTING_BYTES: usize = 2 * 1024 * 1024;
const MAX_FILES: usize = 2000;
// The capture allows 256 MiB of images and 64 MiB of selected PDFs.
const MAX_READ_BYTES: usize = 384 * 1024 * 1024;

#[derive(Serialize)]
struct Artifact {
    sha256: String,
    bytes: usize,
}

struct Inventory<'a> {
    root: &'a Path,
    files: BTreeMap<String, Artifact>,
    total: usize,
}

impl Inventory<'_> {
    fn add(&mut self, path: &str, limit: usize, expected: Option<&str>) -> Result<(), String> {
        let limit = limit.min(MAX_READ_BYTES - self.total);
        if self.files.len() == MAX_FILES || limit == 0 {
            return Err("The preparation archive reached its inventory budget".into());
        }
        let (sha256, bytes) = fingerprint_file(&self.root.join(path), limit)
            .map_err(|_| format!("Cannot inventory saved file {path}"))?;
        if expected.is_some_and(|expected| sha256 != expected) {
            return Err(format!(
                "Saved file {path} differs from its recorded fingerprint"
            ));
        }
        self.total += bytes;
        self.files.insert(path.into(), Artifact { sha256, bytes });
        Ok(())
    }

    fn optional_file(&mut self, path: &str, limit: usize) -> Result<(), String> {
        match fs::symlink_metadata(self.root.join(path)) {
            Ok(_) => self.add(path, limit, None),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(format!("Cannot inspect saved file {path}")),
        }
    }

    fn collect(
        &mut self,
        folder: &str,
        limit_for: impl Fn(&str) -> Option<usize>,
        required: bool,
    ) -> Result<(), String> {
        let path = self.root.join(folder);
        if !required
            && fs::symlink_metadata(&path)
                .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
        {
            return Ok(());
        }
        directory(&path)?;
        for (index, entry) in fs::read_dir(&path)
            .map_err(|_| format!("Cannot inspect {folder}"))?
            .enumerate()
        {
            if index >= MAX_FILES {
                return Err(format!("The {folder} folder exceeds its inventory budget"));
            }
            let name = entry
                .map_err(|_| format!("Cannot inspect a file in {folder}"))?
                .file_name();
            if let Some((name, limit)) = name
                .to_str()
                .and_then(|name| limit_for(name).map(|limit| (name, limit)))
            {
                self.add(&format!("{folder}/{name}"), limit, None)?;
            }
        }
        Ok(())
    }
}

fn answer_limit(name: &str) -> Option<usize> {
    name.strip_suffix(".json")
        .filter(|stem| {
            !stem.is_empty() && stem.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
        .map(|_| MAX_ARCHIVED_ANSWER_BYTES)
}

const POSTING: [&str; 2] = ["original-job.json", "original-job.txt"];
const POSTING_SOURCE: [&str; 2] = [
    "original-job-source-metadata.json",
    "original-job-source-text.txt",
];

/// Publishes a preparation evidence manifest from the saved report, candidate snapshot digest and
/// image inventory in the supplied attempt root. Returns the manifest reference.
///
/// # Errors
/// Reports unavailable, inconsistent or out-of-bounds evidence or publication failure.
pub(crate) fn publish(
    root: &Path,
    report: &Value,
    candidate_sha256: &str,
    images: &Value,
) -> Result<Value, String> {
    directory(root)?;
    let screenshots = root.join("screenshots");
    let snapshot = rehearsal_candidate::load(&screenshots, candidate_sha256)?;
    let mut inventory = Inventory {
        root,
        files: BTreeMap::new(),
        total: 0,
    };
    for path in POSTING {
        inventory.add(path, MAX_POSTING_BYTES, None)?;
    }
    for path in POSTING_SOURCE {
        inventory.optional_file(path, MAX_POSTING_BYTES)?;
    }
    inventory.add(
        &format!("screenshots/{SNAPSHOT_FILE}"),
        SNAPSHOT_BYTES,
        Some(candidate_sha256),
    )?;
    if !snapshot.documents.is_empty() {
        directory(&root.join("materials"))?;
        directory(&root.join("materials/rehearsal-documents"))?;
    }
    for doc in snapshot.documents {
        inventory.add(
            &format!("materials/rehearsal-documents/{}", doc.filename),
            MAX_PDF_BYTES,
            Some(&doc.sha256),
        )?;
        if let Some(digest) = doc.visual_review_digest() {
            inventory.add(
                &format!("screenshots/candidate-{}.review.json", doc.filename),
                MAX_REVIEW_BYTES,
                Some(digest),
            )?;
        }
    }
    for (name, digest) in images
        .as_object()
        .ok_or("Saved screenshot inventory is unavailable")?
    {
        if crate::attempt_record::screenshot_number(name).is_none() {
            return Err("Invalid saved screenshot filename".into());
        }
        let digest = digest
            .as_str()
            .ok_or("Invalid saved screenshot fingerprint")?;
        inventory.add(
            &format!("screenshots/{name}"),
            crate::recorded_preview::MAX_SCREENSHOT_BYTES,
            Some(digest),
        )?;
    }
    inventory.collect("answers", answer_limit, true)?;
    let preview = &report["result"]["preview"];
    if let Some(checkpoints) = preview["rehearsal"]["progress_checkpoints"].as_array() {
        for checkpoint in checkpoints.iter().filter(|item| item.get("file").is_some()) {
            let matches = checkpoint["file"]
                .as_str()
                .filter(|path| path.starts_with("answers/progress-entries-"))
                .and_then(|path| inventory.files.get(path))
                .is_some_and(|file| checkpoint["sha256"] == file.sha256);
            if !matches {
                return Err("A retained answer differs from its recorded fingerprint".into());
            }
        }
    }
    let manifest = json!({
        "schema": 1,
        "scope": "saved_form_preparation",
        "job_id": report["job_id"],
        "attempt_id": report["attempt_id"],
        "request_sha256": report["request_sha256"],
        "run_status": report["status"],
        "source_page": report["source_page"],
        "candidate_snapshot_sha256": candidate_sha256,
        "final_review_recorded": preview["views"].as_array().is_some_and(|views| views.iter().any(|view| view["final_review"] == true)),
        "files": inventory.files,
    });
    let receipt = preserve(root, NAME, &manifest)?;
    Ok(
        json!({"status":"saved","name":NAME,"sha256":receipt.sha256,"bytes":receipt.bytes,"files":inventory.files.len()}),
    )
}

fn retained_files(root: &Path) -> Result<BTreeMap<String, Artifact>, String> {
    directory(root)?;
    let mut inventory = Inventory {
        root,
        files: BTreeMap::new(),
        total: 0,
    };
    for path in POSTING.into_iter().chain(POSTING_SOURCE) {
        inventory.optional_file(path, MAX_POSTING_BYTES)?;
    }
    inventory.collect("answers", answer_limit, false)?;
    inventory.collect(
        "screenshots",
        |name| {
            if crate::attempt_record::screenshot_number(name).is_some() {
                Some(crate::recorded_preview::MAX_SCREENSHOT_BYTES)
            } else if name == SNAPSHOT_FILE {
                Some(SNAPSHOT_BYTES)
            } else if name.starts_with("candidate-")
                && name.ends_with(".pdf.review.json")
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.'))
            {
                Some(MAX_REVIEW_BYTES)
            } else {
                None
            }
        },
        false,
    )?;
    let materials = root.join("materials");
    if !fs::symlink_metadata(&materials)
        .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
    {
        directory(&materials)?;
        inventory.collect(
            "materials/rehearsal-documents",
            |name| {
                name.strip_suffix(".pdf")
                    .filter(|stem| {
                        !stem.is_empty()
                            && stem.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                    })
                    .map(|_| MAX_PDF_BYTES)
            },
            false,
        )?;
    }
    Ok(inventory.files)
}

/// Only called after the previous browser and model have been reconciled.
/// These hashes describe the files seen at recovery.
pub(crate) fn recover(root: &Path, run: &SourceRun) -> Result<SourceRunReceipt, String> {
    let files = retained_files(root)?;
    preserve(
        root,
        INTERRUPTED_NAME,
        &json!({
            "schema": 1,
            "scope": "retained_files_at_recovery",
            "job_id": run.job_id,
            "attempt_id": run.task_id,
            "request_sha256": run.request_sha256,
            "run_status": "interrupted",
            "final_review_recorded": false,
            "files": files,
        }),
    )
}

/// Bind retained bytes to a drained failure or cancellation. The report's
/// failure reason remains authoritative even if this inventory is unavailable.
pub(crate) fn publish_stopped(root: &Path, report: &Value) -> Result<Value, String> {
    let files = retained_files(root)?;
    let count = files.len();
    let receipt = preserve(
        root,
        STOPPED_NAME,
        &json!({
            "schema": 1,
            "scope": "retained_files_after_stop",
            "job_id": report["job_id"],
            "attempt_id": report["attempt_id"],
            "request_sha256": report["request_sha256"],
            "run_status": report["status"],
            "source_page": report["source_page"],
            "final_review_recorded": false,
            "files": files,
        }),
    )?;
    Ok(
        json!({"status":"saved","name":STOPPED_NAME,"sha256":receipt.sha256,"bytes":receipt.bytes,"files":count}),
    )
}

fn preserve(root: &Path, name: &str, manifest: &Value) -> Result<SourceRunReceipt, String> {
    let bytes = serde_json::to_vec_pretty(manifest)
        .map_err(|_| "Cannot encode the preparation manifest")?;
    if bytes.len() > MAX_MANIFEST_BYTES {
        return Err("The preparation manifest exceeds its size limit".into());
    }
    crate::attempt_record::preserve_attempt_receipt(root, name, &bytes)
        .map_err(|error| format!("Cannot preserve the preparation manifest. {error}"))?;
    Ok(SourceRunReceipt {
        sha256: Sha256Digest::new(sha256_hex(&bytes))
            .map_err(|_| "Cannot fingerprint the preparation manifest")?,
        bytes: bytes.len(),
    })
}

/// Checks the saved completed manifest file against the supplied filename, byte count and digest
/// reference. Does not requalify the original application workflow.
///
/// # Errors
/// Reports malformed reference, unreadable manifest or changed bytes.
pub(crate) fn verify(root: &Path, reference: &Value) -> Result<(), String> {
    verify_named(root, NAME, reference)
}

/// Checks the saved stopped-run manifest file against its supplied filename, byte count and digest
/// reference.
///
/// # Errors
/// Reports malformed reference, unreadable manifest or changed bytes.
pub(crate) fn verify_stopped(root: &Path, reference: &Value) -> Result<(), String> {
    verify_named(root, STOPPED_NAME, reference)
}

fn verify_named(root: &Path, name: &str, reference: &Value) -> Result<(), String> {
    if reference["name"] != name {
        return Err("Invalid preparation manifest filename".into());
    }
    let size = reference["bytes"]
        .as_u64()
        .filter(|size| (1..=MAX_MANIFEST_BYTES as u64).contains(size))
        .ok_or("Invalid preparation manifest reference")? as usize;
    let data =
        read(&root.join(name), size).map_err(|_| "The preparation manifest is unavailable")?;
    if data.len() != size || reference["sha256"] != sha256_hex(&data) {
        return Err("The saved preparation manifest changed".into());
    }
    Ok(())
}

/// Returns a summary of the interruption inventory after checking the receipt digest, size and run
/// identity. Does not claim a final review was recorded.
///
/// # Errors
/// Reports invalid receipt, unavailable or changed inventory, mismatched identity or missing file
/// list.
pub(crate) fn retained(
    root: &Path,
    run: &SourceRun,
    receipt: &SourceRunReceipt,
) -> Result<Value, String> {
    if !(1..=MAX_MANIFEST_BYTES).contains(&receipt.bytes) {
        return Err("Invalid retained preparation reference".into());
    }
    let data = read(&root.join(INTERRUPTED_NAME), receipt.bytes)
        .map_err(|_| "The retained preparation inventory is unavailable")?;
    if data.len() != receipt.bytes || sha256_hex(&data) != receipt.sha256.as_str() {
        return Err("The retained preparation inventory changed".into());
    }
    let value: Value =
        serde_json::from_slice(&data).map_err(|_| "Invalid retained preparation inventory")?;
    if value["schema"] != 1
        || value["scope"] != "retained_files_at_recovery"
        || value["job_id"] != run.job_id.as_str()
        || value["attempt_id"] != run.task_id
        || value["request_sha256"].as_str() != run.request_sha256.as_ref().map(Sha256Digest::as_str)
        || value["run_status"] != "interrupted"
        || value["final_review_recorded"] != false
    {
        return Err("The retained preparation inventory belongs to another run".into());
    }
    let files = value["files"]
        .as_object()
        .ok_or("The retained preparation inventory has no file list")?;
    Ok(
        json!({"status":"saved","name":INTERRUPTED_NAME,"sha256":receipt.sha256,"bytes":receipt.bytes,"files":files.len()}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concurrent_publication_reuses_only_an_identical_preparation_manifest() {
        const WRITERS: usize = 12;
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let manifest = json!({"fixture": "saved artifact identity".repeat(8000)});
        let start = std::sync::Barrier::new(WRITERS);
        let receipts = std::thread::scope(|scope| {
            let writers = (0..WRITERS)
                .map(|_| {
                    scope.spawn(|| {
                        start.wait();
                        preserve(root, INTERRUPTED_NAME, &manifest)
                    })
                })
                .collect::<Vec<_>>();
            writers
                .into_iter()
                .map(|writer| writer.join().unwrap())
                .collect::<Vec<_>>()
        });
        let exact = preserve(root, INTERRUPTED_NAME, &manifest).unwrap();
        for receipt in receipts {
            assert_eq!(receipt.unwrap(), exact);
        }
        assert!(preserve(root, INTERRUPTED_NAME, &json!({"fixture": "different"})).is_err());
        assert_eq!(preserve(root, INTERRUPTED_NAME, &manifest).unwrap(), exact);
        assert_eq!(fs::read_dir(root).unwrap().count(), 1);
    }
}
