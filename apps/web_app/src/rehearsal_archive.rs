//! File inventory for a finalized saved-form rehearsal.
use crate::recorded_preview::{directory, read, MAX_ARCHIVED_ANSWER_BYTES};
use crate::rehearsal_candidate::{
    self, MAX_PDF_BYTES, MAX_REVIEW_BYTES, SNAPSHOT_BYTES, SNAPSHOT_FILE,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, io::Write, path::Path};
use waypoint_domain::sha256_hex;

const NAME: &str = "preparation-manifest.json";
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
        let data = read(&self.root.join(path), limit)
            .map_err(|_| format!("Cannot inventory saved file {path}"))?;
        let sha256 = sha256_hex(&data);
        if expected.is_some_and(|expected| sha256 != expected) {
            return Err(format!(
                "Saved file {path} differs from its recorded fingerprint"
            ));
        }
        self.total += data.len();
        self.files.insert(
            path.into(),
            Artifact {
                sha256,
                bytes: data.len(),
            },
        );
        Ok(())
    }
}

pub(crate) fn publish(
    root: &Path,
    report: &Value,
    candidate_sha256: &str,
    images: &Value,
) -> Result<Value, String> {
    directory(root)?;
    let screenshots = root.join("screenshots");
    let answers = root.join("answers");
    directory(&answers)?;
    let snapshot = rehearsal_candidate::load(&screenshots, candidate_sha256)?;
    let mut inventory = Inventory {
        root,
        files: BTreeMap::new(),
        total: 0,
    };
    for path in ["original-job.json", "original-job.txt"] {
        inventory.add(path, MAX_POSTING_BYTES, None)?;
    }
    for path in [
        "original-job-source-metadata.json",
        "original-job-source-text.txt",
    ] {
        match fs::symlink_metadata(root.join(path)) {
            Ok(_) => inventory.add(path, MAX_POSTING_BYTES, None)?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err(format!("Cannot inspect saved file {path}")),
        }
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
    for (index, entry) in fs::read_dir(&answers)
        .map_err(|_| "Cannot inspect the saved answers folder")?
        .enumerate()
    {
        if index >= MAX_FILES {
            return Err("The saved answers folder exceeds its inventory budget".into());
        }
        let name = entry
            .map_err(|_| "Cannot inspect saved answer file")?
            .file_name();
        let Some(name) = name.to_str() else { continue };
        if name.strip_suffix(".json").is_some_and(|stem| {
            !stem.is_empty()
                && stem
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        }) {
            inventory.add(&format!("answers/{name}"), MAX_ARCHIVED_ANSWER_BYTES, None)?;
        }
    }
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
    let bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|_| "Cannot encode the preparation manifest")?;
    if bytes.len() > MAX_MANIFEST_BYTES {
        return Err("The preparation manifest exceeds its size limit".into());
    }
    let mut file = tempfile::NamedTempFile::new_in(root)
        .map_err(|_| "Cannot stage the preparation manifest")?;
    file.write_all(&bytes)
        .and_then(|_| file.as_file().sync_all())
        .map_err(|_| "Cannot save the preparation manifest")?;
    file.persist_noclobber(root.join(NAME))
        .map_err(|_| "Cannot preserve the preparation manifest")?;
    Ok(
        json!({"status":"saved","name":NAME,"sha256":sha256_hex(&bytes),"bytes":bytes.len(),"files":inventory.files.len()}),
    )
}

pub(crate) fn verify(root: &Path, reference: &Value) -> Result<(), String> {
    if reference["name"] != NAME {
        return Err("Invalid preparation manifest filename".into());
    }
    let size = reference["bytes"]
        .as_u64()
        .filter(|size| (1..=MAX_MANIFEST_BYTES as u64).contains(size))
        .ok_or("Invalid preparation manifest reference")? as usize;
    let data =
        read(&root.join(NAME), size).map_err(|_| "The preparation manifest is unavailable")?;
    if data.len() != size || reference["sha256"] != sha256_hex(&data) {
        return Err("The saved preparation manifest changed".into());
    }
    Ok(())
}
