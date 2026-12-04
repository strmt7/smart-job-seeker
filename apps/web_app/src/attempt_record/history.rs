//! Discover archived records and project one revision-bound history page.
use super::{
    archive_root, attempt_directory_metadata, attempt_metadata_bytes, listing_capture_files,
    listing_capture_integrity, listing_snapshot_comparison, parse_attempt_metadata,
    reviewed_export_document_id, source_page_copy_summary, valid_attempt_id, HistoryContext,
    ATTEMPT_METADATA_BYTES,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{fs, path::PathBuf};
use waypoint_domain::{JobIdentityId, Sha256Digest};
use waypoint_store::archive_history::{ArchivedAttempt, HistorySnapshot};
use waypoint_workspace::Workspace;

const PAGE_SIZE: usize = 50;
const LEGACY_SCAN_COUNT: usize = 2_000;
// Reserve at most two MiB of the 16 MiB Windows worker response for the order.
// Each serialized row has a 64-byte ASCII ID, an i64 and fewer than 40 framing bytes.
const MAX_ORDER_ENTRIES: usize = 2 * 1024 * 1024 / 128;
pub(crate) const HISTORY_CHANGED: &str =
    "The saved history order changed. Refresh application history.";

#[derive(Serialize, Deserialize)]
pub(crate) struct HistoryPublication {
    pub baseline: Option<Sha256Digest>,
    pub order: HistorySnapshot,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct HistoryPage {
    pub value: Value,
    pub snapshot: Option<HistoryPublication>,
}

#[cfg(test)]
pub fn list_page(ws: &Workspace, job: &JobIdentityId, page: usize) -> Result<Value, String> {
    list_page_with_context(ws, job, page, &HistoryContext::load(ws, job), None).map(|p| p.value)
}

#[derive(Default)]
pub(super) struct AttemptIndex {
    pub(super) entries: Vec<(i64, String, PathBuf)>,
    pub(super) unreadable: usize,
    pub(super) truncated: bool,
}

pub(super) fn collect_attempt_index(
    ws: &Workspace,
    id: &JobIdentityId,
    required_artifact: Option<&str>,
) -> Result<AttemptIndex, String> {
    let root = archive_root(ws)?.join("application-records");
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(AttemptIndex::default())
        }
        Err(error) => return Err(error.to_string()),
    };
    let hash = Sha256Digest::of(id.as_str());
    let prefix = format!("{}-", &hash.as_str()[..16]);
    // Reserve the expensive metadata reads for this job. Directory order is
    // unspecified and a busy unrelated job can otherwise hide every result.
    // The Windows archive worker also needs time to verify the selected page
    // and serialize it within its five-second lifetime.
    const NAME_SCAN_BUDGET: std::time::Duration = std::time::Duration::from_secs(1);
    let deadline = std::time::Instant::now() + NAME_SCAN_BUDGET;
    let mut matching = Vec::new();
    let mut unreadable = 0;
    let mut truncated = false;
    for (position, entry) in entries.enumerate() {
        if position >= LEGACY_SCAN_COUNT && std::time::Instant::now() >= deadline {
            truncated = true;
            break;
        }
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => {
                unreadable += 1;
                continue;
            }
        };
        let filename = entry.file_name();
        let Some(attempt_id) = filename
            .to_str()
            .and_then(|name| name.strip_prefix(&prefix))
        else {
            continue;
        };
        if matching.len() == MAX_ORDER_ENTRIES {
            truncated = true;
            break;
        }
        matching.push((entry, attempt_id.to_owned()));
    }
    let mut indices = Vec::with_capacity(matching.len());
    // Keep the previous maximum metadata I/O. Additional small records fit
    // when the read remains within the worker's time and response budgets.
    let mut remaining_bytes = LEGACY_SCAN_COUNT * ATTEMPT_METADATA_BYTES;
    let metadata_deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    for (position, (entry, attempt_id)) in matching.into_iter().enumerate() {
        if position >= LEGACY_SCAN_COUNT
            && (remaining_bytes < ATTEMPT_METADATA_BYTES
                || std::time::Instant::now() >= metadata_deadline)
        {
            truncated = true;
            break;
        }
        if !valid_attempt_id(&attempt_id)
            || !entry
                .file_type()
                .is_ok_and(|kind| kind.is_dir() && !kind.is_symlink())
        {
            unreadable += 1;
            continue;
        }
        let dir = entry.path();
        if let Some(filename) = required_artifact {
            match fs::symlink_metadata(dir.join(filename)) {
                Ok(_) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(_) => {
                    unreadable += 1;
                    continue;
                }
            }
        }
        let Ok(bytes) = attempt_metadata_bytes(&dir) else {
            remaining_bytes = remaining_bytes.saturating_sub(ATTEMPT_METADATA_BYTES);
            unreadable += 1;
            continue;
        };
        remaining_bytes -= bytes.len();
        let Ok(value) = parse_attempt_metadata(&bytes) else {
            unreadable += 1;
            continue;
        };
        if value["job_id"].as_str() != Some(id.as_str())
            || value["attempt_id"].as_str() != Some(attempt_id.as_str())
            || !value["status"].is_string()
        {
            unreadable += 1;
            continue;
        }
        let Some(started) = value["started_at"].as_i64() else {
            unreadable += 1;
            continue;
        };
        indices.push((started, attempt_id, dir));
    }
    indices.sort_unstable_by(|(a_time, a_id, _), (b_time, b_id, _)| {
        b_time.cmp(a_time).then_with(|| b_id.cmp(a_id))
    });
    Ok(AttemptIndex {
        entries: indices,
        unreadable,
        truncated,
    })
}

struct PageRows {
    entries: Vec<ArchivedAttempt>,
    total: usize,
    unreadable: usize,
    scan_truncated: bool,
    revision: Option<Sha256Digest>,
    snapshot: Option<HistoryPublication>,
    cache_unavailable: bool,
}

impl PageRows {
    fn load(
        ws: &Workspace,
        job: &JobIdentityId,
        page: usize,
        expected: Option<&Sha256Digest>,
    ) -> Result<Self, String> {
        if page >= MAX_ORDER_ENTRIES.div_ceil(PAGE_SIZE) {
            return Err("Application history page exceeds the scan limit".into());
        }
        let start = page * PAGE_SIZE;
        if let Some(revision) = expected {
            match ws.history_snapshot_page(job, revision, start, PAGE_SIZE) {
                Ok(Some(slice)) => {
                    return Ok(Self {
                        entries: slice.entries,
                        total: slice.total,
                        unreadable: slice.unreadable,
                        scan_truncated: false,
                        revision: Some(revision.clone()),
                        snapshot: None,
                        cache_unavailable: false,
                    })
                }
                Err(error) if !waypoint_store::is_database_busy(&error) => {
                    eprintln!("Application history page order could not be read: {error}");
                }
                _ => {}
            }
        }

        // A fresh read always discovers the files. A missed or superseded cache
        // is usable for a pinned request only if the independent scan agrees.
        let baseline = ws.history_snapshot_revision(job);
        let index = collect_attempt_index(ws, job, None)?;
        let order: Vec<_> = index
            .entries
            .into_iter()
            .map(|(started_at, attempt_id, _)| ArchivedAttempt {
                started_at,
                attempt_id,
            })
            .collect();
        let total = order.len();
        let entries = order.iter().skip(start).take(PAGE_SIZE).cloned().collect();
        // A finished scan can pin its readable order and expose known gaps.
        // When the scan stops before the end, its readable order is incomplete.
        let snapshot =
            (!index.truncated).then(|| HistorySnapshot::from_ordered(job, order, index.unreadable));
        let revision = snapshot.as_ref().map(|s| s.revision.clone());
        if expected.is_some() && expected != revision.as_ref() {
            return Err(HISTORY_CHANGED.into());
        }
        let (snapshot, cache_unavailable) = match (snapshot, baseline) {
            (Some(order), Ok(baseline)) => (Some(HistoryPublication { baseline, order }), false),
            (Some(_), Err(error)) => {
                if !waypoint_store::is_database_busy(&error) {
                    eprintln!("Application history page order could not be read: {error}");
                }
                (None, true)
            }
            (None, _) => (None, false),
        };
        Ok(Self {
            entries,
            total,
            unreadable: index.unreadable,
            scan_truncated: index.truncated,
            revision,
            snapshot,
            cache_unavailable,
        })
    }
}

pub(crate) fn list_page_with_context(
    ws: &Workspace,
    id: &JobIdentityId,
    page: usize,
    context: &HistoryContext,
    expected: Option<&Sha256Digest>,
) -> Result<HistoryPage, String> {
    let rows = PageRows::load(ws, id, page, expected)?;
    let start = page * PAGE_SIZE;
    // Older clients can request empty pages inside the original window.
    // Expose deeper pages only when this job has records at that position.
    if start >= LEGACY_SCAN_COUNT && start >= rows.total {
        return Err("Application history page exceeds the available records".into());
    }
    let has_more = rows.total > start + PAGE_SIZE;
    let truncated = rows.scan_truncated || has_more || (start > 0 && rows.total > 0);
    let mut unreadable = rows.unreadable;
    let mut attempts = Vec::new();
    let root = archive_root(ws)?;
    for ArchivedAttempt {
        started_at: started,
        attempt_id,
    } in rows.entries
    {
        let Ok((dir, value)) = attempt_directory_metadata(root, id, &attempt_id) else {
            if expected.is_some() {
                return Err(HISTORY_CHANGED.into());
            }
            unreadable += 1;
            continue;
        };
        let Some(status) = value["status"]
            .as_str()
            .filter(|_| value["started_at"].as_i64() == Some(started))
        else {
            if expected.is_some() {
                return Err(HISTORY_CHANGED.into());
            }
            unreadable += 1;
            continue;
        };
        let gmail_review = status != "email_draft_incomplete"
            && fs::symlink_metadata(dir.join("gmail-review.json")).is_ok_and(|meta| {
                meta.is_file() && !meta.file_type().is_symlink() && meta.len() <= 65536
            });
        let has_record = |name| {
            fs::symlink_metadata(dir.join(name)).is_ok_and(|meta| {
                meta.is_file() && !meta.file_type().is_symlink() && meta.len() <= 65536
            })
        };
        let document_visual_review = fs::symlink_metadata(dir.join("document-visual-review.json"))
            .is_ok_and(|meta| {
                meta.is_file() && !meta.file_type().is_symlink() && meta.len() <= 512 * 1024
            });
        let run = ws.source_run(&attempt_id).map_err(|e| e.to_string())?;
        let page_copy = if run.as_ref().is_some_and(|run| run.job_id != *id) {
            json!({"status":"unreadable"})
        } else {
            source_page_copy_summary(
                &dir,
                context.profile.as_deref(),
                context.facts.as_deref(),
                run.as_ref(),
            )
        };
        attempts.push(json!({
            "attempt_id": attempt_id,
            "status": status,
            "started_at": started,
            "folder": dir.to_string_lossy(),
            "submitted": value["submitted"],
            "submitted_by_waypoint": value["submitted_by_waypoint"],
            "material_manifest_incomplete": value["material_manifest_incomplete"],
            "page_capture_available": value["page_capture_available"],
            "page_capture_coverage": value["page_capture_coverage"],
            "followup_capture_available": value["followup_capture_available"],
            "followup_capture_files": listing_capture_files(&dir, &value, true),
            "page_capture_files": listing_capture_files(&dir, &value, false),
            "page_capture_segment_count": value["page_capture_segment_count"],
            "followup_capture_segment_count": value["followup_capture_segment_count"],
            "page_capture_source_url": value["page_capture_source_url"],
            "page_capture_matches_current_url": value["page_capture_matches_current_url"],
            "source_page_copy": page_copy,
            "gmail_review": gmail_review,
            "email_outcome_file": has_record("email-handoff.json"),
            "email_reconciliation_file": has_record("email-reconciliation.json"),
            "export_document_id": reviewed_export_document_id(&dir),
            "document_visual_review": document_visual_review,
        }));
    }
    let mut integrity_budget = 32 * 1024 * 1024u64;
    for attempt in &mut attempts {
        let Some(folder) = attempt["folder"].as_str() else {
            continue;
        };
        let dir = PathBuf::from(folder);
        attempt["listing_snapshot_comparison"] = json!(listing_snapshot_comparison(
            &dir,
            context.job.as_ref(),
            context.description.as_deref(),
            &mut integrity_budget
        ));
        let original = listing_capture_integrity(&dir, attempt, false, &mut integrity_budget);
        let followup = listing_capture_integrity(&dir, attempt, true, &mut integrity_budget);
        attempt["page_capture_integrity"] = json!(original);
        attempt["followup_capture_integrity"] = json!(followup);
    }
    let order_still_readable = unreadable == rows.unreadable;
    let mut value = json!({"attempts":attempts,"truncated":truncated,"unreadable":unreadable,"page":page,
        "has_more":has_more,"scan_truncated":rows.scan_truncated,"history_revision":rows.revision.filter(|_| order_still_readable)});
    if rows.cache_unavailable && order_still_readable {
        value["history_index_cached"] = json!(false);
    }
    Ok(HistoryPage {
        value,
        snapshot: rows.snapshot.filter(|_| order_still_readable),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_largest_allowed_order_fits_the_reserved_worker_space() {
        let entry = ArchivedAttempt {
            started_at: i64::MIN,
            attempt_id: "X".repeat(64),
        };
        assert!(super::valid_attempt_id(&entry.attempt_id));
        let job = JobIdentityId::new("history-order-budget").unwrap();
        let snapshot = HistoryPublication {
            baseline: Some(Sha256Digest::of("previous published order")),
            order: HistorySnapshot::from_ordered(&job, vec![entry; MAX_ORDER_ENTRIES], 1),
        };
        assert!(serde_json::to_vec(&snapshot).unwrap().len() <= 2 * 1024 * 1024);
    }
}
