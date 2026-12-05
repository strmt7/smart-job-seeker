//! Find reviews for the selected PDF and verify the bytes in the original attempt.
use super::{archive_root, attempt_directory_at, collect_attempt_index};
use crate::recorded_preview::{fingerprint_file, linked, read};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Component, Path, PathBuf},
    time::{Duration, Instant},
};
use waypoint_domain::JobIdentityId;
use waypoint_workspace::Workspace;

pub(super) const REPORT_BYTES: usize = 512 * 1024;
const MAX_RESULTS: usize = 5;
const LEGACY_REPORT_COUNT: usize = 50;

fn document_review_directory(
    root: &Path,
    job: &JobIdentityId,
    attempt: &str,
) -> Result<PathBuf, String> {
    if attempt.len() != 32 || !attempt.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Invalid application record".into());
    }
    attempt_directory_at(root, job, attempt)
}

fn read_report(path: &Path, limit: usize) -> Result<Value, String> {
    let bytes = read(path, limit).map_err(|_| "Saved review file is invalid or unavailable")?;
    serde_json::from_slice(&bytes).map_err(|_| "Invalid visual review".into())
}

fn verify_material(dir: &Path, report: &Value) -> Result<(), String> {
    let name = report["material"]
        .as_str()
        .ok_or("Visual review has no PDF snapshot")?;
    let mut components = Path::new(name).components();
    if !matches!(
        (components.next(), components.next()),
        (Some(Component::Normal(_)), None)
    ) {
        return Err("Invalid visual review material".into());
    }
    let materials = dir.join("materials");
    let metadata = fs::symlink_metadata(&materials).map_err(|_| "Review materials unavailable")?;
    if !metadata.is_dir() || linked(&metadata) {
        return Err("Invalid review materials folder".into());
    }
    let (digest, _) = fingerprint_file(&materials.join(name), 10 * 1024 * 1024)
        .map_err(|_| "Saved review file is invalid or unavailable")?;
    if report["document_sha256"].as_str() != Some(&digest) {
        return Err("Saved PDF snapshot changed; this report cannot be verified".into());
    }
    Ok(())
}

/// Returns the saved visual review report for the supplied workspace job and attempt after
/// checking its archive material binding.
///
/// # Errors
/// Reports invalid or unavailable review evidence or changed material.
pub fn document_visual_review(
    ws: &Workspace,
    job: &JobIdentityId,
    attempt: &str,
) -> Result<Value, String> {
    document_visual_review_at(archive_root(ws)?, job, attempt)
}

/// Returns the bounded review report from the specified archive root, job and attempt after
/// checking its material binding.
///
/// # Errors
/// Reports invalid identity, unavailable report or inconsistent material.
pub(crate) fn document_visual_review_at(
    root: &Path,
    job: &JobIdentityId,
    attempt: &str,
) -> Result<Value, String> {
    let dir = document_review_directory(root, job, attempt)?;
    let report = read_report(&dir.join("document-visual-review.json"), REPORT_BYTES)?;
    verify_material(&dir, &report)?;
    Ok(report)
}

/// Returns bounded saved reviews matching the document digest for the requested job, marking
/// current context matches and reporting truncation and unreadable counts.
///
/// # Errors
/// Reports archive or workspace lookup failure.
pub fn matching_document_reviews(
    ws: &Workspace,
    job: &JobIdentityId,
    document_sha: &str,
    context_sha: &str,
) -> Result<Value, String> {
    let root = archive_root(ws)?;
    let index = collect_attempt_index(ws, job, Some("document-visual-review.json"))?;
    let mut reviews = Vec::new();
    let mut unreadable = index.unreadable;
    let mut limited = index.truncated;
    // Preserve the previous maximum report I/O. Small receipts for other PDFs
    // can now be ruled out without spending one of the selected PDF's slots.
    let mut remaining = LEGACY_REPORT_COUNT * REPORT_BYTES;
    let deadline = Instant::now() + Duration::from_secs(1);
    for (position, (started, attempt, directory)) in index.entries.into_iter().enumerate() {
        if position >= LEGACY_REPORT_COUNT && Instant::now() >= deadline {
            limited = true;
            break;
        }
        let path = directory.join("document-visual-review.json");
        let bytes = match fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_file() && !linked(&meta) && meta.len() <= REPORT_BYTES as u64 => {
                meta.len() as usize
            }
            _ => {
                unreadable += 1;
                continue;
            }
        };
        if bytes > remaining {
            limited = true;
            break;
        }
        remaining -= bytes;
        let Ok(report) = read_report(&path, bytes) else {
            unreadable += 1;
            continue;
        };
        if report["document_sha256"].as_str() != Some(document_sha) {
            continue;
        }
        if reviews.len() == MAX_RESULTS {
            limited = true;
            break;
        }
        if document_review_directory(root, job, &attempt)
            .and_then(|dir| verify_material(&dir, &report))
            .is_err()
        {
            unreadable += 1;
            continue;
        }
        reviews.push(json!({"attempt_id":attempt, "started_at":started, "status":report["status"],
            "context_current":report["context_sha256"].as_str() == Some(context_sha), "report":report["report"]}));
    }
    Ok(json!({"reviews":reviews, "truncated":limited, "unreadable":unreadable}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attempt_record::AttemptRecord;
    use waypoint_domain::sha256_hex;

    #[test]
    fn reviews_for_other_pdfs_do_not_hide_an_older_verified_match() {
        let (_folder, ws, job, _) = crate::source_answer::tests::fixture();
        let id = format!("{:032x}", 0);
        let mut selected = AttemptRecord::start(&ws, &job, &id, 1).unwrap().unwrap();
        let pdf = b"%PDF-selected";
        let material = selected.material("selected.pdf", pdf).unwrap();
        let digest = sha256_hex(pdf);
        let report = json!({"material":material, "document_sha256":digest,
            "status":"complete", "context_sha256":"current", "report":{"page":1}});
        selected.document_visual_report(&report).unwrap();
        let other_pdf = sha256_hex(b"%PDF-other");
        for number in 1..=60 {
            let mut other = AttemptRecord::start(&ws, &job, &format!("{number:032x}"), number + 1)
                .unwrap()
                .unwrap();
            other
                .document_visual_report(&json!({"document_sha256":other_pdf}))
                .unwrap();
        }
        let lookup = || matching_document_reviews(&ws, &job, &digest, "current").unwrap();
        let verified = lookup();
        assert_eq!(verified["reviews"].as_array().unwrap().len(), 1);
        assert_eq!(verified["reviews"][0]["attempt_id"], id);
        assert_eq!(verified["reviews"][0]["report"], report["report"]);
        assert_eq!(verified["truncated"], false);
        assert_eq!(verified["unreadable"], 0);
        let path = selected.test_directory().join("materials").join(material);
        fs::write(&path, b"%PDF-modified").unwrap();
        let changed = lookup();
        assert_eq!(changed["unreadable"], 1);
        assert!(changed["reviews"].as_array().unwrap().is_empty());
        fs::write(path, pdf).unwrap();
        assert_eq!(lookup(), verified);
    }
}
