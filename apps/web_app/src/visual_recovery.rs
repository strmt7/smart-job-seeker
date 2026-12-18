//! Reconcile interrupted captures before any new visual worker can start.
use std::sync::atomic::{AtomicBool, Ordering};
use waypoint_domain::JobIdentityId;
use waypoint_store::review::PendingVisual;
use waypoint_workspace::Workspace;

const SAVED: &str = "Visual result saved before interruption. Inspect the current form again.";
const MISSING: &str =
    "Visual review interrupted without a verified result. Inspect the form manually.";

/// Inspect only indexed pending attempts. Never infer freshness or start inference.
/// Database errors leave the current binding intact for a subsequent open.
pub(crate) fn recover(ws: &Workspace, stop: &AtomicBool) -> Result<(), String> {
    let mut after = 0;
    while !stop.load(Ordering::Acquire) {
        let pending = ws
            .pending_visual_attempts(after)
            .map_err(|e| e.to_string())?;
        if pending.is_empty() {
            break;
        }
        for item in pending {
            if stop.load(Ordering::Acquire) {
                return Ok(());
            }
            after = item.revision;
            let reason = outcome(ws, &item).unwrap_or(MISSING);
            ws.recover_visual_attempt(&item, reason, crate::now())
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn outcome(ws: &Workspace, item: &PendingVisual) -> Option<&'static str> {
    let job = JobIdentityId::new(&item.job).ok()?;
    let task = item.reason.strip_prefix(&super::pending_reason(""))?;
    let root = crate::attempt_record::archive_root(ws).ok()?;
    let value = crate::attempt_record::saved_visual_result(root, &job, &item.attempt, task).ok()?;
    if value["job_id"] != item.job
        || value["attempt_id"] != item.attempt
        || value["pending_revision"].as_i64() != Some(item.revision)
    {
        return None;
    }
    match value["status"].as_str()? {
        "complete" if value["visual_review"].is_object() && value.get("error").is_none() => {
            Some(SAVED)
        }
        "failed" if value["error"].is_string() && value.get("visual_review").is_none() => {
            Some(super::VISUAL_FAILURE_REASON)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attempt_record::{save_visual_observation, AttemptRecord};
    use serde_json::json;
    use std::{
        path::Path,
        process::Command,
        time::{Duration, Instant},
    };

    fn open(root: &Path) -> Workspace {
        #[cfg(all(windows, feature = "sqlcipher"))]
        return Workspace::open_encrypted(root).unwrap();
        #[cfg(not(all(windows, feature = "sqlcipher")))]
        Workspace::open(root).unwrap()
    }

    fn interrupt(root: &Path) -> ! {
        let mut ws = open(root);
        let added=crate::manual_job::add(&mut ws,&json!({"url":"https://example.invalid/recovery","title":"Designer","employer":"Fixture"}),1).unwrap();
        let job = JobIdentityId::new(added["id"].as_str().unwrap()).unwrap();
        let record = AttemptRecord::start(&ws, &job, "visual-recovery", 2)
            .unwrap()
            .unwrap();
        for n in 1..=5 {
            let task = format!("{n:032x}");
            let reason = super::super::pending_reason(&task);
            let revision = ws
                .begin_visual_attempt(&job, &reason, record.visual_attempt_id(&job).unwrap(), 3)
                .unwrap();
            if n == 3 {
                continue;
            }
            if n == 5 {
                ws.mark_manual_review(&job, &reason, 4).unwrap();
            }
            let result = if n == 2 {
                Err("fixture failure".into())
            } else {
                Ok(json!({"observations":[]}))
            };
            save_visual_observation(
                &record.visual_result_path(&task).unwrap(),
                &task,
                &result,
                5,
                Some((job.as_str(), if n == 4 { revision + 1 } else { revision })),
            )
            .unwrap();
        }
        // No shutdown hooks, review polling, cleanup or inference in this child.
        std::process::exit(43)
    }

    #[test]
    fn interrupted_visual_worker_reopens_without_replaying() {
        const KEY: &str = "SMART_JOBSEEKER_VISUAL_EXIT_FIXTURE";
        let target = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .canonicalize()
            .unwrap();
        if let Some(path) = std::env::var_os(KEY) {
            let path = Path::new(&path).canonicalize().unwrap();
            assert_eq!(path.parent(), Some(target.as_path()));
            assert!(path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("visual-exit-"));
            assert!(std::fs::read_dir(&path).unwrap().next().is_none());
            interrupt(&path);
        }
        let dir = tempfile::Builder::new()
            .prefix("visual-exit-")
            .tempdir_in(target)
            .unwrap();
        let mut command = Command::new(std::env::current_exe().unwrap());
        command.args(["--exact","visual_review::recovery::tests::interrupted_visual_worker_reopens_without_replaying"]).env(KEY,dir.path());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let mut child = command.spawn().unwrap();
        let until = Instant::now() + Duration::from_secs(60);
        let status = loop {
            if let Some(s) = child.try_wait().unwrap() {
                break s;
            }
            if Instant::now() >= until {
                let _ = child.kill();
                child.wait().unwrap();
                panic!("Visual fixture timed out");
            }
            std::thread::sleep(Duration::from_millis(25));
        };
        assert_eq!(status.code(), Some(43));
        let ws = open(dir.path());
        let job = ws.jobs().unwrap().remove(0).id;
        let pending = ws.pending_visual_attempts(0).unwrap();
        assert_eq!(pending.len(), 4);
        let newer = super::super::pending_reason(&format!("{:032x}", 5));
        let before = ws
            .manual_review_reasons(&job)
            .unwrap()
            .into_iter()
            .find(|r| r.reason == newer)
            .unwrap();
        assert_eq!(outcome(&ws, &pending[0]), Some(SAVED));
        assert_eq!(
            outcome(&ws, &pending[1]),
            Some(super::super::VISUAL_FAILURE_REASON)
        );
        assert_eq!(outcome(&ws, &pending[2]), None);
        assert_eq!(outcome(&ws, &pending[3]), None);
        recover(&ws, &AtomicBool::new(true)).unwrap();
        assert_eq!(ws.pending_visual_attempts(0).unwrap().len(), 4);
        recover(&ws, &AtomicBool::new(false)).unwrap();
        assert!(ws.pending_visual_attempts(0).unwrap().is_empty());
        let reasons = ws.manual_review_reasons(&job).unwrap();
        assert!(reasons.contains(&before));
        for text in [SAVED, MISSING, super::super::VISUAL_FAILURE_REASON] {
            assert!(reasons.iter().any(|r| r.reason == text));
        }
        assert!(!ws.recover_visual_attempt(&pending[0], MISSING, 6).unwrap());
        recover(&ws, &AtomicBool::new(false)).unwrap();
        assert_eq!(ws.manual_review_reasons(&job).unwrap(), reasons);
    }
}
