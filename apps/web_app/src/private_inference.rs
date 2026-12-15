//! A selected model and its workspace-owned cache, carried to the isolated worker.
use serde::{Deserialize, Serialize};
use std::{fs, io::ErrorKind, path::PathBuf};

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Selection {
    pub choice: Option<crate::model_preferences::Choice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_choice: Option<crate::model_preferences::NativeChoice>,
    pub cache_root: PathBuf,
}

#[cfg(windows)]
impl Selection {
    /// Returns the custom native selection when supplied, otherwise the reviewed model choice if
    /// present. Does not qualify or start a model.
    pub(crate) fn native_selection(&self) -> Option<crate::model_preferences::NativeSelection> {
        use crate::model_preferences::NativeSelection;

        self.native_choice
            .clone()
            .map(NativeSelection::Custom)
            .or_else(|| self.choice.clone().map(NativeSelection::Reviewed))
    }
}

#[cfg(any(windows, test))]
fn decode_worker_response(
    code: Option<i32>,
    stdout: &[u8],
    stderr: &str,
) -> Result<serde_json::Value, String> {
    let parsed = serde_json::from_slice::<serde_json::Value>(stdout);
    if let Ok(value) = parsed {
        // The worker deliberately exits 1 after emitting a structured refusal.
        // Preserve that refusal's existing actionable error path, never an ok
        // payload or a payload followed by an unexpected native exit status.
        if code == Some(0) || (code == Some(1) && value["ok"] == false) {
            return Ok(value);
        }
    }
    let status = code.map_or_else(
        || "unknown".into(),
        |code| format!("{code} / 0x{:08x}", code as u32),
    );
    // Native exit codes distinguish startup/termination failures from malformed
    // JSON. Hashes retain identity without putting worker output or paths into
    // the form's review message. Never trust an ok payload after a failed exit.
    Err(format!(
        "Local model ownership worker response was not verified (exit {status}; stdout {} bytes; stderr {} bytes; stdout sha256 {}; stderr sha256 {})",
        stdout.len(), stderr.len(), waypoint_domain::sha256_hex(stdout),
        waypoint_domain::sha256_hex(stderr.as_bytes())
    ))
}

fn record_task(attempt: &std::path::Path) -> Option<&str> {
    let name = attempt.file_name()?.to_str()?;
    match name.split_once('-') {
        Some((prefix, task))
            if prefix.len() == 16 && prefix.bytes().all(|c| c.is_ascii_hexdigit()) =>
        {
            Some(task)
        }
        _ => Some(name),
    }
}

fn namespace(attempt: &std::path::Path, task: &str) -> Result<PathBuf, String> {
    if task.is_empty()
        || task.len() > 128
        || !task
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
        || record_task(attempt) != Some(task)
    {
        return Err("Private model namespace does not match its task".into());
    }
    Ok(attempt.join("model-runtime"))
}

const NAMESPACE_OWNER: &str = "owner.json";

/// Creates a new private model namespace below the supplied attempt and publishes its task
/// ownership receipt.
///
/// # Errors
/// Reports invalid or unavailable paths, receipt staging or publication failure; surviving files
/// may be retained if cleanup fails.
pub(crate) fn create_namespace(attempt: &std::path::Path, task: &str) -> Result<(), String> {
    use std::io::Write;
    let path = namespace(attempt, task)?;
    crate::recorded_preview::directory(attempt)?;
    // Stage the complete receipt outside the runtime tree. Interruption
    // before publication can leave an empty namespace, never a partial owner.
    let mut marker =
        tempfile::NamedTempFile::new_in(attempt).map_err(|_| "Cannot stage model ownership")?;
    let bytes = serde_json::to_vec(&serde_json::json!({"schema":1,"task_id":task}))
        .map_err(|_| "Cannot encode model ownership")?;
    marker
        .write_all(&bytes)
        .and_then(|_| marker.as_file().sync_all())
        .map_err(|_| "Cannot write model ownership")?;
    fs::create_dir(&path).map_err(|_| "Cannot create a new private model namespace")?;
    let selected =
        namespace_directory(attempt, &path)?.ok_or("Private model namespace is unavailable")?;
    if marker
        .persist_noclobber(selected.join(NAMESPACE_OWNER))
        .is_ok()
    {
        return Ok(());
    }
    match fs::remove_dir(selected) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(_) => {
            return Err("Cannot bind private model namespace; its files were retained".into())
        }
    }
    Err("Cannot persist model namespace ownership".into())
}

fn namespace_directory(
    attempt: &std::path::Path,
    path: &std::path::Path,
) -> Result<Option<PathBuf>, String> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("Private model namespace is unavailable".into()),
    };
    if !metadata.is_dir() || crate::recorded_preview::linked(&metadata) {
        return Err("Private model namespace path changed".into());
    }
    crate::recorded_preview::directory(attempt)?;
    let parent = attempt
        .canonicalize()
        .map_err(|_| "Model record folder is unavailable")?;
    let selected = path
        .canonicalize()
        .map_err(|_| "Private model path is unavailable")?;
    if selected.parent() != Some(parent.as_path()) {
        return Err("Private model namespace escaped its record".into());
    }
    Ok(Some(selected))
}

fn verify_namespace_owner(marker: &std::path::Path, task: &str) -> Result<(), String> {
    let bytes = crate::recorded_preview::read(marker, 1024)?;
    if serde_json::from_slice::<serde_json::Value>(&bytes).ok()
        != Some(serde_json::json!({"schema":1,"task_id":task}))
    {
        return Err("Private model ownership changed; files were retained".into());
    }
    Ok(())
}

#[cfg(windows)]
/// Returns the existing private model namespace path after checking the attempt location and
/// matching task ownership receipt.
///
/// # Errors
/// Reports missing or invalid namespace or ownership evidence.
pub(crate) fn checked_namespace(attempt: &std::path::Path, task: &str) -> Result<PathBuf, String> {
    let path = namespace_directory(attempt, &namespace(attempt, task)?)?
        .ok_or("Private model namespace is unavailable")?;
    verify_namespace_owner(&path.join(NAMESPACE_OWNER), task)?;
    Ok(path)
}

#[cfg(windows)]
/// Writes the supplied session metadata as formatted JSON, staging and syncing it in the
/// destination parent before publishing it at the supplied path.
///
/// # Errors
/// Reports absent parent, encoding, staging, write, sync or publication failure.
pub(crate) fn persist_session(
    path: &std::path::Path,
    metadata: &serde_json::Value,
) -> Result<(), String> {
    use std::io::Write;
    let parent = path
        .parent()
        .ok_or("Model evidence folder is unavailable")?;
    let mut file = tempfile::NamedTempFile::new_in(parent)
        .map_err(|_| "Cannot stage model session evidence")?;
    let bytes =
        serde_json::to_vec_pretty(metadata).map_err(|_| "Cannot encode model session evidence")?;
    file.write_all(&bytes)
        .and_then(|_| file.flush())
        .and_then(|_| file.as_file().sync_all())
        .map_err(|_| "Cannot write model session evidence")?;
    file.persist(path)
        .map_err(|_| "Cannot persist model session evidence")?;
    Ok(())
}

/// Caller must first confirm that its worker process group has drained.
pub(crate) fn cleanup_namespace(attempt: &std::path::Path, task: &str) -> Result<(), String> {
    let Some(path) = namespace_directory(attempt, &namespace(attempt, task)?)? else {
        return Ok(());
    };
    let owner = path.join(NAMESPACE_OWNER);
    if let Err(error) = fs::symlink_metadata(&owner) {
        if error.kind() == ErrorKind::NotFound {
            // A new directory or an interrupted final removal can be empty.
            // The nonrecursive operation refuses any surviving payload.
            return match fs::remove_dir(&path) {
                Ok(()) => Ok(()),
                Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
                Err(_) => Err("Private model ownership is unavailable; files were retained".into()),
            };
        }
        return Err("Cannot inspect private model ownership; files were retained".into());
    }
    verify_namespace_owner(&owner, task)?;
    let owner = owner
        .canonicalize()
        .map_err(|_| "Cannot resolve private model ownership")?;
    let owner_name = owner
        .file_name()
        .ok_or("Invalid private model ownership path")?;
    if owner.parent() != Some(path.as_path()) {
        return Err("Private model ownership escaped its namespace".into());
    }
    let inspect_error = "Cannot inspect private model profile files";
    let remove_error = "Private model profile files could not be removed";
    for entry in fs::read_dir(&path).map_err(|_| inspect_error)? {
        let entry = entry.map_err(|_| inspect_error)?;
        if entry.file_name() == owner_name {
            continue;
        }
        let child = entry.path();
        let metadata = match fs::symlink_metadata(&child) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(_) => return Err(inspect_error.into()),
        };
        if crate::recorded_preview::linked(&metadata) {
            return Err(
                "Private model profile contains a redirected entry; files were retained".into(),
            );
        }
        let removed = if metadata.is_dir() {
            fs::remove_dir_all(child)
        } else {
            fs::remove_file(child)
        };
        if removed.is_err_and(|error| error.kind() != ErrorKind::NotFound) {
            return Err(remove_error.into());
        }
    }
    // Retain the marker if a file remains or appeared during removal.
    for entry in fs::read_dir(&path).map_err(|_| inspect_error)? {
        if entry.map_err(|_| inspect_error)?.file_name() != owner_name {
            return Err(remove_error.into());
        }
    }
    verify_namespace_owner(&owner, task)?;
    fs::remove_file(owner).map_err(|_| remove_error)?;
    match fs::remove_dir(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(_) => Err(remove_error.into()),
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use processkit::{Command, OutputBufferPolicy, ProcessGroup, ProcessGroupOptions, Stdin};
    use serde_json::Value;
    use std::{path::Path, time::Duration};

    /// Runs a local model helper with the supplied Python executable, script, JSON request and
    /// timeout in seconds. Returns the worker result.
    ///
    /// # Errors
    /// Reports startup, bounded execution, response, cleanup or worker refusal failure.
    pub(crate) fn helper(
        python: &Path,
        script: &Path,
        body: &Value,
        seconds: u64,
    ) -> Result<Value, String> {
        helper_guarded(python, script, body, seconds, &|| Ok(()))
    }

    /// Runs the supplied Python model helper with a JSON request, timeout in seconds and check
    /// callback. Returns the result of a successful worker response.
    ///
    /// # Errors
    /// Reports encoding, startup, cancellation, output bounds, invalid response, cleanup or worker
    /// refusal failure.
    pub(crate) fn helper_guarded(
        python: &Path,
        script: &Path,
        body: &Value,
        seconds: u64,
        check: &dyn Fn() -> Result<(), String>,
    ) -> Result<Value, String> {
        run_worker(python, script, body, seconds, 512 * 1024 * 1024, check)
    }

    /// Runs one private Strata worker and native child under a shared 16 GiB Job.
    /// # Errors
    /// Reports admission, cancellation, timeout, malformed output or unverified shutdown.
    pub(crate) fn strata_worker(
        python: &Path,
        script: &Path,
        body: &Value,
        check: &dyn Fn() -> Result<(), String>,
    ) -> Result<Value, String> {
        run_worker(python, script, body, 600, 16 * 1024u64.pow(3), check)
    }

    fn run_worker(
        python: &Path,
        script: &Path,
        body: &Value,
        seconds: u64,
        memory_bytes: u64,
        check: &dyn Fn() -> Result<(), String>,
    ) -> Result<Value, String> {
        let bytes = serde_json::to_vec(body).map_err(|_| "Cannot prepare model worker input")?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        let value = runtime.block_on(async {
            let group =
                ProcessGroup::with_options(ProcessGroupOptions::default().max_memory(memory_bytes))
                    .map_err(|e| e.to_string())?;
            let command = Command::new(python)
                .args(["-I", "-B"])
                .arg(script)
                .stdin(Stdin::from_bytes(bytes))
                .create_no_window()
                .timeout(Duration::from_secs(seconds))
                .output_buffer(
                    OutputBufferPolicy::fail_loud(usize::MAX).with_max_bytes(256 * 1024),
                );
            let output = crate::owned_runtime::capture_guarded(&group, &command, check).await?;
            if output.timed_out() || output.truncated() {
                return Err("Local model worker exceeded its bounds".to_owned());
            }
            decode_worker_response(output.code(), output.stdout(), output.stderr())
        })?;
        if value["ok"] != true {
            return Err(value["error"]
                .as_str()
                .unwrap_or("Local model worker failed")
                .to_owned());
        }
        Ok(value["result"].clone())
    }
}

#[cfg(windows)]
pub(crate) use windows::{
    helper as model_worker, helper_guarded as model_worker_guarded, strata_worker,
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn worker_decode_refuses_failed_exits_and_retains_only_bounded_diagnostics() {
        let valid = br#"{"ok":true,"result":{"pid":42}}"#;
        assert_eq!(
            decode_worker_response(Some(0), valid, "").unwrap()["result"]["pid"],
            42
        );
        assert_eq!(
            decode_worker_response(
                Some(1),
                br#"{"ok":false,"error":"Model source changed"}"#,
                ""
            )
            .unwrap()["ok"],
            false
        );
        for (code, stdout, stderr) in [
            (Some(1), valid.as_slice(), "private-folder/example.invalid"),
            (
                Some(-1073741502),
                b"".as_slice(),
                "private-folder/example.invalid",
            ),
            (
                Some(0),
                b"private-candidate-value".as_slice(),
                "private-folder/example.invalid",
            ),
            (None, b"".as_slice(), ""),
        ] {
            let error = decode_worker_response(code, stdout, stderr).unwrap_err();
            assert!(error.len() < 350);
            assert!(error.contains(&waypoint_domain::sha256_hex(stdout)));
            assert!(error.contains(&waypoint_domain::sha256_hex(stderr.as_bytes())));
            assert!(
                !error.contains("private-folder") && !error.contains("private-candidate-value")
            );
            if code == Some(-1073741502) {
                assert!(error.contains("0xc0000142"));
            }
        }
    }

    #[test]
    fn namespace_cleanup_preserves_other_files_and_refuses_changed_ownership() {
        let folder = tempfile::Builder::new()
            .prefix("model-namespace-test-")
            .tempdir_in(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"))
            .unwrap();
        let attempt = folder.path().join("attempt");
        std::fs::create_dir(&attempt).unwrap();
        let outside = folder.path().join("outside.txt");
        std::fs::write(&outside, b"preserve").unwrap();
        create_namespace(&attempt, "attempt").unwrap();
        let namespace = attempt.join("model-runtime");
        std::fs::write(namespace.join("profile"), b"owned temporary data").unwrap();
        assert!(cleanup_namespace(&attempt, "wrong").is_err());
        std::fs::remove_file(namespace.join(NAMESPACE_OWNER)).unwrap();
        assert!(cleanup_namespace(&attempt, "attempt").is_err());
        assert_eq!(
            std::fs::read(namespace.join("profile")).unwrap(),
            b"owned temporary data"
        );
        std::fs::write(namespace.join("owner.json"), b"{}").unwrap();
        assert!(cleanup_namespace(&attempt, "attempt").is_err());
        assert!(namespace.join("profile").is_file());
        std::fs::write(
            namespace.join("owner.json"),
            br#"{"schema":1,"task_id":"attempt"}"#,
        )
        .unwrap();
        cleanup_namespace(&attempt, "attempt").unwrap();
        assert!(!namespace.exists());
        assert_eq!(std::fs::read(outside).unwrap(), b"preserve");
    }

    #[cfg(windows)]
    #[test]
    fn namespace_cleanup_retries_file_and_final_directory_sharing_failures() {
        use std::os::windows::fs::OpenOptionsExt;

        const SHARE_READ_WRITE: u32 = 3;
        const OPEN_DIRECTORY: u32 = 0x0200_0000;
        let folder = tempfile::tempdir().unwrap();
        let attempt = folder.path().join("attempt");
        fs::create_dir(&attempt).unwrap();
        create_namespace(&attempt, "attempt").unwrap();
        let namespace = attempt.join("model-runtime");
        let marker = namespace.join(NAMESPACE_OWNER);
        let owned = fs::read(&marker).unwrap();
        let profile = namespace.join("profile");
        fs::create_dir(&profile).unwrap();
        let held_file = profile.join("held.bin");
        fs::write(&held_file, b"fictional runtime data").unwrap();
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(SHARE_READ_WRITE)
            .open(&held_file)
            .unwrap();
        assert!(cleanup_namespace(&attempt, "attempt").is_err());
        assert_eq!(fs::read(&marker).unwrap(), owned);
        assert!(held_file.is_file());
        drop(held);

        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(SHARE_READ_WRITE)
            .custom_flags(OPEN_DIRECTORY)
            .open(&namespace)
            .unwrap();
        assert!(cleanup_namespace(&attempt, "attempt").is_err());
        assert_eq!(fs::read_dir(&namespace).unwrap().count(), 0);
        drop(held);
        cleanup_namespace(&attempt, "attempt").unwrap();
        cleanup_namespace(&attempt, "attempt").unwrap();
        assert!(!namespace.exists());
    }

    #[test]
    fn model_namespace_uses_the_application_record_task_not_the_job_prefix() {
        let folder = tempfile::tempdir().unwrap();
        let task = "b".repeat(32);
        let attempt = folder.path().join(format!("0123456789abcdef-{task}"));
        std::fs::create_dir(&attempt).unwrap();
        create_namespace(&attempt, &task).unwrap();
        assert_eq!(record_task(&attempt), Some(task.as_str()));
        assert!(cleanup_namespace(&attempt, &"c".repeat(32)).is_err());
        cleanup_namespace(&attempt, &task).unwrap();
        let other = folder.path().join(format!("not-a-job-prefix-{task}"));
        assert!(namespace(&other, &task).is_err());
    }
}
