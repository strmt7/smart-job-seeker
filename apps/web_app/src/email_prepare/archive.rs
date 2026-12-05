//! Verify the exact local files retained for an unsent email draft.
use super::{ATTACHMENT_BYTES, DRAFT_BYTES};
use crate::attempt_record::{preserve_attempt_receipt, GmailReviewAttachment};
use crate::recorded_preview::{directory, open_bounded, read};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path};
use waypoint_domain::{sha256_hex, sha256_stream, JobIdentityId, Sha256Digest};

const NAME: &str = "email-packet-manifest.json";
const MIME: &str = "email-draft.eml";
const MATERIALS: &str = "materials/manifest.jsonl";
const POSTING: [&str; 2] = ["original-job.json", "original-job.txt"];
const MAX_INDEX_BYTES: usize = 64 * 1024;
const MAX_FILES: usize = 25; // Two listing copies, MIME, Gmail review, index, five groups of four.
                             // The MIME and selected PDFs are already limited. Each selection may also
                             // retain a 10 MiB template, 128 KiB draft evidence and 512 KiB visual review.
const MAX_TOTAL_BYTES: usize = 96 * 1024 * 1024;

#[derive(Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Fingerprint {
    sha256: String,
    bytes: usize,
}

impl Fingerprint {
    fn of(bytes: &[u8]) -> Self {
        Self {
            sha256: sha256_hex(bytes),
            bytes: bytes.len(),
        }
    }

    fn read(&self, path: &Path) -> Result<Vec<u8>, String> {
        let bytes = read(path, self.bytes)?;
        if bytes.len() != self.bytes || sha256_hex(&bytes) != self.sha256 {
            return Err("Archived email packet bytes changed".into());
        }
        Ok(bytes)
    }

    fn verify(&self, path: &Path) -> Result<(), String> {
        let stream = open_bounded(path, self.bytes)?;
        let (digest, bytes) =
            sha256_stream(stream).map_err(|_| "Cannot read archived email packet")?;
        if bytes != self.bytes as u64 || digest != self.sha256 {
            return Err("Archived email packet bytes changed".into());
        }
        Ok(())
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Packet {
    schema: u8,
    job_id: JobIdentityId,
    attempt_id: String,
    preparation_revision: Sha256Digest,
    files: BTreeMap<String, Fingerprint>,
}

#[derive(Deserialize)]
struct Material {
    stored_name: String,
    sha256: String,
    bytes: usize,
}

pub(super) struct Attachment {
    pub(super) review: GmailReviewAttachment,
    fingerprint: Fingerprint,
}

impl Attachment {
    /// Binds the supplied attachment review to a fingerprint of its exact bytes.
    pub(super) fn new(review: GmailReviewAttachment, bytes: &[u8]) -> Self {
        Self {
            review,
            fingerprint: Fingerprint::of(bytes),
        }
    }
}

fn safe_leaf(name: &str) -> bool {
    name.split_once('-').is_some_and(|(sequence, leaf)| {
        sequence.len() == 4
            && sequence.bytes().all(|byte| byte.is_ascii_digit())
            && !leaf.is_empty()
    }) && name.len() <= 160
        && !name.ends_with(['.', ' '])
        && !name.chars().any(|c| {
            c.is_control() || matches!(c, '/' | '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*')
        })
}

fn file_limit(path: &str) -> Result<usize, String> {
    match path {
        MIME => Ok(DRAFT_BYTES),
        "original-job.json" | "original-job.txt" => Ok(2 * 1024 * 1024),
        "gmail-review.json" | MATERIALS => Ok(MAX_INDEX_BYTES),
        path if path.strip_prefix("materials/").is_some_and(safe_leaf) => Ok(ATTACHMENT_BYTES),
        path if path
            .strip_prefix("document-visual-")
            .and_then(|name| name.strip_suffix(".json"))
            .is_some_and(|number| {
                number.len() == 4 && number.bytes().all(|b| b.is_ascii_digit())
            }) =>
        {
            Ok(512 * 1024)
        }
        _ => Err("Invalid email archive file name".into()),
    }
}

impl Packet {
    fn verify(&self, dir: &Path, retain_mime: bool) -> Result<Option<Vec<u8>>, String> {
        let mut total = 0usize;
        if self.schema != 1
            || self.files.len() > MAX_FILES
            || POSTING.iter().any(|path| !self.files.contains_key(*path))
            || !self.files.get(MIME).is_some_and(|entry| entry.bytes > 0)
        {
            return Err("Invalid email packet inventory".into());
        }
        // Check the entire budget before opening any member.
        for (path, entry) in &self.files {
            total = total.saturating_add(entry.bytes);
            if entry.bytes > file_limit(path)? || total > MAX_TOTAL_BYTES {
                return Err("The email packet inventory exceeds its size limit".into());
            }
        }
        if self.files.keys().any(|path| path.starts_with("materials/")) {
            directory(&dir.join("materials"))?;
        }
        let mut mime = None;
        for (path, entry) in &self.files {
            let file = dir.join(path);
            if path == MIME && retain_mime {
                mime = Some(entry.read(&file)?);
            } else {
                entry.verify(&file)?;
            }
        }
        Ok(mime)
    }
}

fn archive_directory(dir: &Path) -> Result<(), String> {
    let parent = dir
        .parent()
        .ok_or("The application records folder is unavailable")?;
    directory(parent)
        .and_then(|()| directory(dir))
        .map_err(|_| "The application records folder is invalid".into())
}

/// Publishes the manifest of the saved unsent email packet and returns its fingerprint, bound to
/// job, attempt, revision and attachment evidence.
///
/// # Errors
/// Reports absent, inconsistent or oversized packet files, or manifest publication failure.
pub(super) fn publish(
    dir: &Path,
    job: &JobIdentityId,
    attempt: &str,
    revision: &Sha256Digest,
    mime: &[u8],
    attachments: &[Attachment],
    gmail: bool,
) -> Result<Fingerprint, String> {
    archive_directory(dir)?;
    let mut files = BTreeMap::new();
    for path in POSTING
        .into_iter()
        .chain(gmail.then_some("gmail-review.json"))
    {
        files.insert(
            path.to_owned(),
            Fingerprint::of(&read(&dir.join(path), file_limit(path)?)?),
        );
    }
    files.insert(MIME.into(), Fingerprint::of(mime));
    if !attachments.is_empty() {
        directory(&dir.join("materials"))?;
        let index = read(&dir.join(MATERIALS), MAX_INDEX_BYTES)?;
        if !index.ends_with(b"\n") {
            return Err("The saved email material index is incomplete".into());
        }
        files.insert(MATERIALS.into(), Fingerprint::of(&index));
        for line in index[..index.len() - 1].split(|byte| *byte == b'\n') {
            let material: Material = serde_json::from_slice(line)
                .map_err(|_| "The saved email material index is invalid")?;
            if !safe_leaf(&material.stored_name)
                || files.len() == MAX_FILES
                || files
                    .insert(
                        format!("materials/{}", material.stored_name),
                        Fingerprint {
                            sha256: material.sha256,
                            bytes: material.bytes,
                        },
                    )
                    .is_some()
            {
                return Err("The saved email material index is invalid".into());
            }
        }
        for attachment in attachments {
            if files.get(&format!("materials/{}", attachment.review.stored_name))
                != Some(&attachment.fingerprint)
            {
                return Err("The archived attachment differs from the prepared message".into());
            }
            if let Some(path) = attachment.review.visual_review_file.as_deref() {
                let bytes = read(&dir.join(path), file_limit(path)?)?;
                files.insert(path.to_owned(), Fingerprint::of(&bytes));
            }
        }
    }
    let packet = Packet {
        schema: 1,
        job_id: job.clone(),
        attempt_id: attempt.to_owned(),
        preparation_revision: revision.clone(),
        files,
    };
    packet.verify(dir, false)?;
    let bytes = serde_json::to_vec_pretty(&packet)
        .map_err(|_| "Cannot encode the email packet inventory")?;
    preserve_attempt_receipt(dir, NAME, &bytes)?;
    Ok(Fingerprint::of(&bytes))
}

fn open(
    dir: &Path,
    job: &JobIdentityId,
    attempt: &str,
    info: &Value,
    retain_mime: bool,
) -> Result<(Packet, Option<Vec<u8>>), String> {
    archive_directory(dir)?;
    let reference: Fingerprint = serde_json::from_value(info["email_packet_manifest"].clone())
        .map_err(|_| "This draft has no verified packet inventory")?;
    if !matches!(
        info["status"].as_str(),
        Some("email_draft_saved" | "manual_review")
    ) || reference.bytes == 0
        || reference.bytes > MAX_INDEX_BYTES
    {
        return Err("Invalid email packet reference".into());
    }
    let bytes = reference.read(&dir.join(NAME))?;
    let packet: Packet =
        serde_json::from_slice(&bytes).map_err(|_| "Invalid email packet inventory")?;
    if packet.job_id != *job || packet.attempt_id != attempt {
        return Err("The email packet belongs to a different attempt".into());
    }
    let mime = packet.verify(dir, retain_mime)?;
    Ok((packet, mime))
}

/// Returns the unsent MIME bytes after checking the saved packet binding and manifest against the
/// supplied job, attempt and record.
///
/// # Errors
/// Reports unavailable, invalid, changed or missing packet message evidence.
pub(crate) fn mime(
    dir: &Path,
    job: &JobIdentityId,
    attempt: &str,
    info: &Value,
) -> Result<Vec<u8>, String> {
    open(dir, job, attempt, info, true)?
        .1
        .ok_or_else(|| "The email packet has no message".into())
}

/// Returns the saved packet's verified, unavailable, incomplete or legacy evidence summary, or
/// null when no packet summary applies. This is archive evidence, not delivery.
pub(crate) fn summary(dir: &Path, job: &JobIdentityId, attempt: &str, info: &Value) -> Value {
    if info["status"] == "email_draft_incomplete" {
        return json!({"status":"incomplete"});
    }
    if info.get("email_packet_manifest").is_some() {
        return match open(dir, job, attempt, info, false) {
            Ok((packet, _)) => json!({"status":"verified","files":packet.files.len()}),
            Err(_) => json!({"status":"unavailable"}),
        };
    }
    if info["status"] == "email_draft_saved"
        || info["note"] == "Email draft saved locally for review."
    {
        return json!({"status":"legacy"});
    }
    Value::Null
}
