//! Runtime custody for saved-page work on Windows.
use super::{checked_id, CAPTURE_DRAIN_TIMEOUT};
use crate::recorded_preview::{directory, read};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    io::{self, Write},
    path::Path,
    time::{Duration, Instant},
};
use waypoint_domain::Sha256Digest;
use waypoint_store::source_runs::SourceRun;
use waypoint_workspace::Workspace;

pub(super) const SCRATCH: &str = "capture-scratch";
const OWNER: &str = "capture-owner.json";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Launch {
    schema: u8,
    task_id: String,
    request_sha256: Sha256Digest,
    pid: u32,
    creation_token: u64,
    parent_pid: u32,
}

/// The child waits for the request until its launch identity is durable.
pub(super) fn record_launch(
    attempt: &Path,
    scratch: &Path,
    task: &str,
    request: &Sha256Digest,
    pid: u32,
) -> Result<(), String> {
    let process = processkit::process_info(pid)
        .map_err(|_| "Cannot inspect capture process identity")?
        .ok_or("Capture process exited before launch")?;
    let parent_pid = std::process::id();
    if process.ppid() != Some(parent_pid) {
        return Err("Capture process parent did not match".into());
    }
    let receipt = Launch {
        schema: 1,
        task_id: task.into(),
        request_sha256: request.clone(),
        pid,
        creation_token: process
            .start_time()
            .filter(|stamp| *stamp > 0)
            .ok_or("Capture process creation time is unavailable")?,
        parent_pid,
    };
    let mut staged =
        tempfile::NamedTempFile::new_in(scratch).map_err(|_| "Cannot stage capture ownership")?;
    serde_json::to_writer(&mut staged, &receipt).map_err(|_| "Cannot write capture ownership")?;
    staged
        .flush()
        .and_then(|_| staged.as_file().sync_all())
        .map_err(|_| "Cannot save capture ownership")?;
    staged
        .persist_noclobber(attempt.join(OWNER))
        .map_err(|_| "Cannot commit capture ownership")?;
    Ok(())
}

fn exists(path: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err("Cannot inspect a previous capture runtime file".into()),
    }
}

fn wait_for_exit(pid: u32, stamp: u64, deadline: Instant) -> Result<(), String> {
    if pid == 0 || stamp == 0 {
        return Err("Previous capture process identity is incomplete".into());
    }
    while processkit::process_is_alive(pid, Some(stamp))
        .map_err(|_| "Previous capture process exit could not be checked")?
    {
        if Instant::now() >= deadline {
            return Err("A previous capture process is still active. Try reopening later.".into());
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    Ok(())
}

/// The caller holds the workspace lock and has recorded the interrupted run.
pub(super) fn reconcile(ws: &Workspace, run: &SourceRun) -> Result<(), String> {
    let request = run
        .request_sha256
        .as_ref()
        .filter(|_| checked_id(&run.task_id) && !run.state.active() && run.cleanup_pending)
        .ok_or("Previous capture runtime is not bound to an interrupted run")?;
    let records = ws
        .db_path
        .as_deref()
        .and_then(Path::parent)
        .ok_or("Previous capture workspace is unavailable")?
        .join("application-records");
    directory(&records)?;
    let attempt = crate::attempt_record::attempt_directory(ws, &run.job_id, &run.task_id)?;
    directory(&attempt)?;

    let deadline = Instant::now() + CAPTURE_DRAIN_TIMEOUT;
    let path = attempt.join(OWNER);
    let launch = if exists(&path)? {
        let launch: Launch = serde_json::from_slice(&read(&path, 1024)?)
            .map_err(|_| "Previous capture ownership is invalid")?;
        if launch.schema != 1
            || launch.task_id != run.task_id
            || &launch.request_sha256 != request
            || launch.parent_pid == 0
            || launch.parent_pid == launch.pid
        {
            return Err("Previous capture ownership does not match its request".into());
        }
        wait_for_exit(launch.pid, launch.creation_token, deadline)?;
        Some(launch)
    } else {
        // No capture request can be released before its launch record commits.
        None
    };

    let evidence = attempt.join("model-session.json");
    if exists(&evidence)? {
        let model: Value = serde_json::from_slice(&read(&evidence, 256 * 1024)?)
            .map_err(|_| "Previous model ownership is invalid")?;
        if let Some(pid) = model.get("pid") {
            let stamp = model["creation_token"].as_u64();
            let pid = pid.as_u64().and_then(|id| u32::try_from(id).ok());
            let parent = launch.as_ref().map(|entry| u64::from(entry.pid));
            if model["mode"] != "private"
                || parent.is_none()
                || model["parent_pid"].as_u64() != parent
            {
                return Err("Previous model ownership does not match its capture".into());
            }
            wait_for_exit(
                pid.ok_or("Previous model process identity is invalid")?,
                stamp.ok_or("Previous model creation identity is invalid")?,
                deadline,
            )?;
        }
    }
    clear_scratch(&attempt, &run.task_id)?;
    if exists(&attempt.join("model-runtime"))? {
        crate::private_inference::cleanup_namespace(&attempt, &run.task_id)?;
    }
    Ok(())
}

/// Called only after exit checks for this run. Browser recovery uses its native
/// record and job identity before it removes an AppContainer profile.
pub(super) fn clear_scratch(attempt: &Path, task: &str) -> Result<(), String> {
    directory(attempt)?;
    let scratch = attempt.join(SCRATCH);
    match fs::create_dir(&scratch) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(_) => return Err("Cannot stage capture profile recovery".into()),
    }
    directory(&scratch)?;
    waypoint_browser::rehearsal::recover_capture_profiles(task, &scratch, || {
        crate::storage_settings::control_dir()
            .ok()
            .and_then(|path| crate::pdf_setup::managed_python(&path))
    })?;
    directory(&scratch)?;
    let root = attempt
        .canonicalize()
        .map_err(|_| "Capture record path could not be verified")?;
    let selected = scratch
        .canonicalize()
        .map_err(|_| "Capture scratch path could not be verified")?;
    if selected.parent() != Some(root.as_path()) {
        return Err("Capture scratch path changed".into());
    }
    fs::remove_dir_all(selected).map_err(|_| "Capture scratch removal could not be verified".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_live_creation_identity_blocks_recovery_but_pid_reuse_does_not() {
        let pid = std::process::id();
        let stamp = processkit::process_info(pid)
            .unwrap()
            .unwrap()
            .start_time()
            .unwrap();
        let now = Instant::now();
        assert!(wait_for_exit(pid, stamp, now).is_err());
        assert!(wait_for_exit(pid, stamp - 1, now).is_ok());
    }
}
