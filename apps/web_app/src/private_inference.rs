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
pub(crate) fn checked_namespace(attempt: &std::path::Path, task: &str) -> Result<PathBuf, String> {
    let path = namespace_directory(attempt, &namespace(attempt, task)?)?
        .ok_or("Private model namespace is unavailable")?;
    verify_namespace_owner(&path.join(NAMESPACE_OWNER), task)?;
    Ok(path)
}

#[cfg(windows)]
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
    #[cfg(test)]
    use crate::{owned_runtime::OwnedRuntime, visual_review::RequestGuard};
    use processkit::{Command, OutputBufferPolicy, ProcessGroup, ProcessGroupOptions, Stdin};
    #[cfg(test)]
    use serde_json::json;
    use serde_json::Value;
    #[cfg(test)]
    use std::{
        net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
        sync::{Arc, Mutex},
        time::Instant,
    };
    use std::{path::Path, time::Duration};
    #[cfg(test)]
    use waypoint_inference::generation_profile::{GenerationProfile, OwnedRunnerOptions};
    #[cfg(test)]
    use waypoint_inference::ollama::{http_request, http_request_with_guard};

    #[cfg(test)]
    const DEFAULT: SocketAddr = SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::LOCALHOST), 11434);

    pub(crate) fn helper(
        python: &Path,
        script: &Path,
        body: &Value,
        seconds: u64,
    ) -> Result<Value, String> {
        helper_guarded(python, script, body, seconds, &|| Ok(()))
    }

    pub(crate) fn helper_guarded(
        python: &Path,
        script: &Path,
        body: &Value,
        seconds: u64,
        check: &dyn Fn() -> Result<(), String>,
    ) -> Result<Value, String> {
        let bytes = serde_json::to_vec(body).map_err(|_| "Cannot prepare model worker input")?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        let value = runtime.block_on(async {
            let group = ProcessGroup::with_options(
                ProcessGroupOptions::default().max_memory(512 * 1024 * 1024),
            )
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

    #[cfg(test)]
    pub(crate) fn idle_shared_runtime_at(
        python: &Path,
        script: &Path,
        addr: SocketAddr,
    ) -> Result<(), String> {
        idle_shared_runtime_guarded(python, script, addr, &|| Ok(()))
    }

    #[cfg(test)]
    fn idle_shared_runtime_guarded(
        python: &Path,
        script: &Path,
        addr: SocketAddr,
        check: &(dyn Fn() -> Result<(), String> + Send + Sync),
    ) -> Result<(), String> {
        let status = http_request_with_guard(addr, "GET", "/api/ps", None, 1000, check);
        check()?;
        match status {
            Ok((200, bytes)) => {
                let value: Value = serde_json::from_slice(&bytes)
                    .map_err(|_| "The shared model state is unavailable")?;
                match value["models"].as_array() {
                    Some(models) if models.is_empty() => Ok(()),
                    Some(_) => Err(
                        "Another model is using the shared runtime; it was left unchanged".into(),
                    ),
                    None => Err("The shared model state is unavailable".into()),
                }
            }
            Err(_) => {
                let endpoint = helper_guarded(
                    python,
                    script,
                    &json!({"action":"endpoint","port":addr.port()}),
                    4,
                    check,
                )?;
                if endpoint["owners"].as_array().is_some_and(Vec::is_empty) {
                    Ok(())
                } else {
                    Err("The shared runtime is listening but could not be verified; automatic loading stopped".into())
                }
            }
            _ => Err("The shared runtime did not report a usable model state".into()),
        }
    }

    #[cfg(test)]
    fn stage_comparison_worker(script: &Path) -> std::io::Result<()> {
        std::fs::write(
            script.with_file_name("local_model_worker.py"),
            include_bytes!("local_model_worker.py"),
        )?;
        std::fs::write(script, include_bytes!("legacy_comparison_worker.py"))
    }

    #[cfg(test)]
    fn get(addr: SocketAddr, path: &str) -> Result<Value, String> {
        let (code, bytes) = http_request(addr, "GET", path, None, 3000)?;
        if code != 200 {
            return Err("The private model runtime returned an error".into());
        }
        serde_json::from_slice(&bytes).map_err(|_| "Invalid private runtime response".into())
    }

    #[test]
    #[ignore = "uses the explicitly provided local Python worker; no model or shared-service mutation"]
    fn shared_runtime_probe_distinguishes_absent_from_unresponsive_listener() {
        let fixture = PathBuf::from(std::env::var_os("WAYPOINT_AUTO_MODEL_FIXTURE").unwrap());
        assert!(std::fs::metadata(&fixture).unwrap().len() <= 128 * 1024);
        let fixture: Value = serde_json::from_slice(&std::fs::read(fixture).unwrap()).unwrap();
        let python = Path::new(fixture["python"].as_str().unwrap());
        let root = tempfile::Builder::new()
            .prefix("shared-idle-probe-")
            .tempdir_in(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"))
            .unwrap();
        let script = root.path().join("probe.py");
        stage_comparison_worker(&script).unwrap();
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        assert!(idle_shared_runtime_at(python, &script, addr)
            .unwrap_err()
            .contains("listening"));
        drop(listener);
        idle_shared_runtime_at(python, &script, addr).unwrap();
    }

    #[cfg(test)]
    #[derive(Clone)]
    pub(crate) struct RuntimeBinding {
        pub guard: RequestGuard,
        pub runner: waypoint_inference::generation_profile::OwnedRunnerOptions,
    }

    #[cfg(test)]
    #[derive(Debug)]
    pub(crate) enum AdmissionError {
        Unavailable(String),
        CleanupFailed(String),
    }

    #[cfg(test)]
    impl From<String> for AdmissionError {
        fn from(error: String) -> Self {
            Self::Unavailable(error)
        }
    }

    #[cfg(test)]
    impl From<&str> for AdmissionError {
        fn from(error: &str) -> Self {
            Self::Unavailable(error.to_owned())
        }
    }

    #[cfg(test)]
    pub(crate) struct Session {
        pub addr: SocketAddr,
        pub runtime: Option<RuntimeBinding>,
        pub metadata: Value,
        owner: Option<Arc<OwnedRuntime>>,
        profile: Option<tempfile::TempDir>,
        parent: PathBuf,
        inspector: Option<(PathBuf, PathBuf, u32, u64)>,
        artifact: Option<PathBuf>,
        cleanup_result: Option<Result<(), String>>,
    }

    #[cfg(test)]
    impl Session {
        pub(crate) fn admit(
            selection: &Selection,
            python: &Path,
            screenshots: &Path,
        ) -> Result<Self, AdmissionError> {
            let resolved;
            let selection = if selection.choice.is_none() {
                let temporary = tempfile::Builder::new()
                    .prefix("model-selection-")
                    .tempdir()
                    .map_err(|_| "Cannot create a model metadata worker folder")?;
                let script = temporary.path().join("model-worker.py");
                stage_comparison_worker(&script)
                    .map_err(|_| "Cannot stage model metadata worker")?;
                let value = helper(
                    python,
                    &script,
                    &json!({"action":"resolve","model":waypoint_inference::generation_profile::DEFAULT_MODEL,"directory":null}),
                    10,
                )?;
                let choice = serde_json::from_value::<crate::model_preferences::Choice>(value)
                    .map_err(|_| "Default Qwen model identity could not be read")?;
                crate::model_install::validate_default(&choice)?;
                resolved = Selection {
                    choice: Some(choice),
                    native_choice: None,
                    cache_root: selection.cache_root.clone(),
                };
                &resolved
            } else {
                selection
            };
            let choice = selection
                .choice
                .as_ref()
                .ok_or("Model selection is unavailable")?;
            choice.validate()?;
            crate::check_inference_memory()?;
            if let Ok(Some(identity)) = crate::resident_model_identity() {
                if !choice.matches(&identity) {
                    return Err("The loaded model differs from the saved rehearsal selection; it was left unchanged".into());
                }
                return Ok(Self {
                    addr: DEFAULT,
                    runtime: None,
                    metadata: json!({"mode":"borrowed","model":identity.name,"digest":identity.digest}),
                    owner: None,
                    profile: None,
                    parent: PathBuf::new(),
                    inspector: None,
                    artifact: None,
                    cleanup_result: None,
                });
            }
            let attempt = screenshots
                .parent()
                .ok_or("Model runtime record is unavailable")?
                .canonicalize()
                .map_err(|_| "Model runtime record is unavailable")?;
            let task = super::record_task(&attempt).ok_or("Model runtime task is unavailable")?;
            let parent = super::checked_namespace(&attempt, task)?
                .canonicalize()
                .map_err(|_| "Private model namespace is unavailable")?;
            let profile = tempfile::Builder::new()
                .prefix("local-model-runtime-")
                .tempdir_in(&parent)
                .map_err(|_| "Cannot create private model runtime folder")?;
            let mut session = Self {
                addr: DEFAULT,
                runtime: None,
                metadata: Value::Null,
                owner: None,
                profile: Some(profile),
                parent,
                inspector: None,
                artifact: Some(attempt.join("model-session.json")),
                cleanup_result: None,
            };
            let result = session.initialize(selection, python);
            if let Err(error) = result {
                return match session.stop() {
                    Ok(()) => Err(error.into()),
                    Err(cleanup) => Err(AdmissionError::CleanupFailed(format!(
                        "{error}; model cleanup failed: {cleanup}"
                    ))),
                };
            }
            Ok(session)
        }

        fn initialize(&mut self, selection: &Selection, python: &Path) -> Result<(), String> {
            let choice = selection
                .choice
                .as_ref()
                .ok_or("Model selection is unavailable")?;
            let generation_profile = GenerationProfile::for_model(&choice.name);
            let runner = OwnedRunnerOptions::for_profile(generation_profile);
            let context = runner.context_tokens();
            let profile = self
                .profile
                .as_ref()
                .ok_or("Private model profile is unavailable")?
                .path()
                .to_owned();
            let script = profile.join("model-worker.py");
            stage_comparison_worker(&script).map_err(|_| "Cannot stage local model worker")?;
            idle_shared_runtime_at(python, &script, DEFAULT)?;
            if !selection.cache_root.is_absolute() {
                return Err("Private model cache must be absolute".into());
            }
            std::fs::create_dir_all(&selection.cache_root)
                .map_err(|_| "Cannot create private model cache")?;
            let prepared = helper(
                python,
                &script,
                &json!({"action":"prepare","choice":choice,"cache_root":selection.cache_root}),
                610,
            )?;
            if prepared["name"] != choice.name || prepared["digest"] != choice.digest {
                return Err("Prepared model identity changed".into());
            }
            let models = PathBuf::from(
                prepared["models"]
                    .as_str()
                    .ok_or("Prepared model location is unavailable")?,
            );
            let expected = selection
                .cache_root
                .canonicalize()
                .map_err(|_| "Private cache is unavailable")?
                .join(&choice.digest)
                .join("models");
            if models
                .canonicalize()
                .map_err(|_| "Prepared model folder is unavailable")?
                != expected
                    .canonicalize()
                    .map_err(|_| "Expected model cache is unavailable")?
            {
                return Err("Prepared model escaped its private cache".into());
            }
            idle_shared_runtime_at(python, &script, DEFAULT)?;
            let mut system =
                sysinfo::System::new().map_err(|_| "Cannot sample model startup memory")?;
            system.refresh_memory();
            crate::model_start::resource_gate_for_model(
                &choice.name,
                choice.size_bytes,
                system.available_memory(),
                &crate::gpu_resources::sample(),
            )?;
            let memory = crate::owned_runtime::memory_budget(
                system.available_memory(),
                system.total_memory(),
            )?;
            let binary = crate::runtime_start::installed_binary()
                .ok_or("The historical comparison requires an existing local runtime")?;
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
                .map_err(|_| "Cannot reserve a private model port")?;
            self.addr = listener
                .local_addr()
                .map_err(|_| "Cannot inspect private model port")?;
            drop(listener);
            let mut command = crate::runtime_start::runtime_command(&binary, self.addr)
                .env("OLLAMA_MODELS", &models)
                .env("OLLAMA_NOPRUNE", "1")
                .env("OLLAMA_MAX_QUEUE", "1")
                .env("OLLAMA_CONTEXT_LENGTH", context.to_string())
                .env("OLLAMA_KEEP_ALIVE", "5m")
                .env("LLAMA_ARG_CACHE_RAM", "512")
                .env("LLAMA_ARG_CTX_CHECKPOINTS", "1");
            if let Some(cache) = runner.kv_cache_type() {
                command = command
                    .env("OLLAMA_FLASH_ATTENTION", "1")
                    .env("OLLAMA_KV_CACHE_TYPE", cache);
            }
            #[cfg(test)]
            if let Some(log) = crate::source_vision_qualification::native_stderr_path()? {
                command = command.stderr_file(log);
            }
            for (key, name) in [
                ("USERPROFILE", "profile"),
                ("LOCALAPPDATA", "local"),
                ("APPDATA", "roaming"),
                ("TEMP", "temp"),
                ("TMP", "temp"),
            ] {
                let path = profile.join(name);
                std::fs::create_dir_all(&path).map_err(|_| "Cannot stage private model profile")?;
                command = command.env(key, path);
            }
            for key in [
                "OLLAMA_API_KEY",
                "OLLAMA_CLOUD_API_KEY",
                "HTTP_PROXY",
                "HTTPS_PROXY",
                "ALL_PROXY",
                "http_proxy",
                "https_proxy",
                "all_proxy",
            ] {
                command = command.env_remove(key);
            }
            let owner = Arc::new(OwnedRuntime::spawn(command, memory)?);
            let pid = owner.identity().pid();
            let creation_token = owner
                .identity()
                .start_time()
                .ok_or("Private creation identity is unavailable")?;
            self.inspector = Some((python.to_owned(), script.clone(), pid, creation_token));
            self.metadata = json!({
                "mode":"private","session_state":"starting","pid":pid,
                "port":self.addr.port(),"creation_token":creation_token,
                "parent_pid":owner.identity().ppid()
            });
            let weak = Arc::downgrade(&owner);
            self.owner = Some(owner);
            self.persist_metadata()?;
            let deadline = Instant::now() + Duration::from_secs(25);
            let version = loop {
                if !self
                    .owner
                    .as_ref()
                    .ok_or("Private runtime ownership is unavailable")?
                    .running()?
                {
                    return Err("Private model runtime exited during startup".into());
                }
                let listening = helper(
                    python,
                    &script,
                    &json!({"action":"listener","pid":pid,"port":self.addr.port()}),
                    4,
                )
                .is_ok();
                let reported = if listening {
                    get(self.addr, "/api/version").ok().and_then(|value| {
                        value["version"]
                            .as_str()
                            .filter(|version| !version.is_empty() && version.len() <= 100)
                            .map(str::to_owned)
                    })
                } else {
                    None
                };
                if let Some(version) = reported {
                    break version;
                }
                if Instant::now() >= deadline {
                    return Err("The private model listener could not be verified".into());
                }
                std::thread::sleep(Duration::from_millis(150));
            };
            let addr = self.addr;
            let python = python.to_owned();
            let last = Mutex::new(Instant::now() - Duration::from_secs(2));
            let guard: RequestGuard = Arc::new(move || {
                let owner = weak.upgrade().ok_or("Private model owner was released")?;
                if !owner.running()? {
                    return Err("Private model process exited".into());
                }
                let mut checked = last
                    .lock()
                    .map_err(|_| "Private model inspection is unavailable")?;
                if checked.elapsed() >= Duration::from_secs(1) {
                    helper(
                        &python,
                        &script,
                        &json!({"action":"listener","pid":pid,"port":addr.port()}),
                        4,
                    )?;
                    idle_shared_runtime_at(&python, &script, DEFAULT)?;
                    *checked = Instant::now();
                }
                crate::InferenceMemoryPolicy::Owned.check()
            });
            guard()?;
            let binding =
                crate::model_start::startup_binding(&get(addr, "/api/tags")?, &choice.name)?;
            if binding != (choice.size_bytes, choice.digest.clone()) {
                return Err("Private model inventory differs from the saved selection".into());
            }
            let details = serde_json::to_vec(&json!({"model":choice.name}))
                .map_err(|_| "Cannot inspect model capabilities")?;
            let (code, details) = http_request_with_guard(
                addr,
                "POST",
                "/api/show",
                Some(&details),
                3000,
                guard.as_ref(),
            )?;
            let details: Value = serde_json::from_slice(&details)
                .map_err(|_| "Invalid model capability response")?;
            if code != 200
                || !details["capabilities"]
                    .as_array()
                    .is_some_and(|items| items.iter().any(|item| item == "vision"))
            {
                return Err("The selected model does not report vision capability".into());
            }
            generation_profile.validate_details(&details)?;
            let thinking = waypoint_inference::generation_profile::maximum_thinking(&details)?;
            let mut body = json!({"model":choice.name,"prompt":"","stream":false,"keep_alive":"5m","options":runner});
            waypoint_inference::generation_profile::preserve_completion_context(&mut body);
            let body = serde_json::to_vec(&body).map_err(|_| "Cannot prepare model startup")?;
            let (code, response) = http_request_with_guard(
                addr,
                "POST",
                "/api/generate",
                Some(&body),
                120_000,
                guard.as_ref(),
            )?;
            if code != 200 {
                return Err(format!(
                    "Private model startup failed: {}",
                    waypoint_inference::ollama::runtime_status_error(code, &response)
                ));
            }
            let response: Value = serde_json::from_slice(&response)
                .map_err(|_| "Invalid private model startup response")?;
            if response["done"] != true {
                return Err("The private model runtime did not confirm startup completion".into());
            }
            guard()?;
            let identity = crate::resident_model_identity_at(addr)?
                .ok_or("The private model did not meet the runtime budgets")?;
            if !choice.matches(&identity) {
                return Err("Private resident identity differs from the saved model".into());
            }
            let resident = crate::resident_model_status_at(addr)?;
            if resident["context_length"].as_u64() != Some(u64::from(context)) {
                return Err("The private model context differs from the admitted runner".into());
            }
            let owner = self
                .owner
                .as_ref()
                .ok_or("Private model owner was released")?;
            self.metadata = json!({"mode":"private","model":identity.name,"digest":identity.digest,"context_length":context,"cache_reused":prepared["reused"],"cache_repaired":prepared["retained_cache"].is_string(),"runtime_version":version,"reported_vram_bytes":resident["reported_vram_bytes"],"reported_cpu_bytes":resident["reported_cpu_bytes"],"pid":pid,"port":addr.port(),"creation_token":owner.identity().start_time(),"parent_pid":owner.identity().ppid(),"process_memory_limit":memory});
            self.metadata["continuation_reserve_bytes"] =
                json!(crate::InferenceMemoryPolicy::OWNED_RESERVE_BYTES);
            self.metadata["session_state"] = json!("ready");
            self.metadata["reasoning_control"] = thinking;
            self.metadata["requested_runner_options"] = json!(runner);
            if let Some(cache) = runner.kv_cache_type() {
                self.metadata["requested_kv_cache_type"] = json!(cache);
            }
            self.runtime = Some(RuntimeBinding { guard, runner });
            self.persist_metadata()?;
            Ok(())
        }

        fn persist_metadata(&self) -> Result<(), String> {
            let Some(path) = &self.artifact else {
                return Ok(());
            };
            persist_session(path, &self.metadata)
        }

        pub(crate) fn stop(&mut self) -> Result<(), String> {
            if let Some(result) = &self.cleanup_result {
                return result.clone();
            }
            self.runtime = None;
            let stopped = if let Some(owner) = self.owner.take() {
                match Arc::try_unwrap(owner) {
                    Ok(mut owner) => owner.stop(),
                    Err(_) => Err("Private model still has an active request".into()),
                }
            } else {
                Ok(())
            };
            let inspected = if let Some((python, script, pid, created)) = self.inspector.take() {
                helper(
                    &python,
                    &script,
                    &json!({"action":"process","pid":pid,"created":created}),
                    5,
                )
                .and_then(|state| {
                    if state["exited"] != true {
                        return Err("The private model process has not exited".to_owned());
                    }
                    self.metadata["process_exit"] = state;
                    let deadline=Instant::now()+Duration::from_secs(5);
                    loop {
                        let endpoint=helper(&python,&script,&json!({"action":"endpoint","port":self.addr.port()}),4)?;
                        let empty=endpoint["owners"].as_array().is_some_and(Vec::is_empty);
                        self.metadata["endpoint_after_stop"]=endpoint;
                        if empty { break; }
                        if Instant::now()>=deadline { return Err("Private model listener remained after teardown".to_owned()); }
                        std::thread::sleep(Duration::from_millis(50));
                    }
                    self.metadata["connect_after_stop"]=match TcpStream::connect_timeout(&self.addr,Duration::from_millis(250)) {
                        Ok(_)=>json!({"connected":true}),
                        Err(error)=>json!({"connected":false,"kind":format!("{:?}",error.kind()),"os_error":error.raw_os_error()}),
                    };
                    Ok(())
                })
            } else {
                Ok(())
            };
            let stopped = match (stopped, inspected) {
                (Err(stop), Err(inspect)) => Err(format!("{stop}; {inspect}")),
                (result, other) => result.and(other),
            };
            let cleaned = (|| -> Result<(), String> {
                if let Some(profile) = self.profile.take() {
                    let verified = (|| -> Result<(), String> {
                        let metadata = std::fs::symlink_metadata(profile.path())
                            .map_err(|_| "Private model profile could not be inspected")?;
                        use std::os::windows::fs::MetadataExt;
                        if metadata.file_attributes() & 0x400 != 0
                            || profile
                                .path()
                                .canonicalize()
                                .map_err(|_| "Private model profile path changed")?
                                .parent()
                                != Some(self.parent.as_path())
                        {
                            return Err("Private profile cleanup path changed".into());
                        }
                        Ok(())
                    })();
                    if let Err(error) = verified {
                        let _retained = profile.keep();
                        return Err(format!("{error}; files were retained"));
                    }
                    profile
                        .close()
                        .map_err(|_| "Private model profile could not be removed".into())
                } else {
                    Ok(())
                }
            })();
            let result = match (stopped, cleaned) {
                (Err(stop), Err(cleanup)) => Err(format!("{stop}; {cleanup}")),
                (result, other) => result.and(other),
            };
            if self.artifact.is_some() {
                self.metadata["session_state"] = json!(if result.is_ok() {
                    "closed"
                } else {
                    "cleanup_unverified"
                });
            }
            let evidence = self.persist_metadata();
            let result = match (result, evidence) {
                (Err(error), Err(evidence)) => Err(format!("{error}; {evidence}")),
                (result, other) => result.and(other),
            };
            self.cleanup_result = Some(result.clone());
            result
        }
    }

    #[cfg(test)]
    impl Drop for Session {
        fn drop(&mut self) {
            if self.cleanup_result.is_none() {
                if let Err(error) = self.stop() {
                    eprintln!("Private model cleanup failed: {error}");
                }
            }
        }
    }
}

#[cfg(windows)]
pub(crate) use windows::{helper as model_worker, helper_guarded as model_worker_guarded};
#[cfg(all(windows, test))]
pub(crate) use windows::{AdmissionError, RuntimeBinding, Session};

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
