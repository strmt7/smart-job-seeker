//! Own the native default model from artifact admission through listener exit.
use processkit::{
    Command, OutputBufferPolicy, ProcessGroup, ProcessGroupOptions, Stdin, StdioMode,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use waypoint_inference::{
    generation_profile::DEFAULT_MODEL,
    llama_cpp::{CompletionLimits, LlamaCppInference},
    Inference,
};

use crate::{
    model_preferences::Choice,
    native_model_install::{self, Catalogue},
    owned_runtime::OwnedRuntime,
    private_inference::{
        idle_shared_runtime_guarded, model_worker, model_worker_guarded, persist_session,
    },
    runtime_setup::{self, Tool},
    visual_review::RequestGuard,
};

const GIB: u64 = 1024 * 1024 * 1024;
const RAM_RESERVE_BYTES: u64 = 6 * GIB;
const JOB_LIMIT_BYTES: u64 = 20 * GIB;
const CONTEXT_TOKENS: u32 = 65_536;
const STANDARD_COMPLETION: CompletionLimits = CompletionLimits {
    tokens: 4096,
    timeout_ms: 300_000,
};
// Give the larger reasoning allowance the same time per admitted token.
const EXTENDED_COMPLETION: CompletionLimits = CompletionLimits {
    tokens: STANDARD_COMPLETION.tokens * 2,
    timeout_ms: STANDARD_COMPLETION.timeout_ms * 2,
};
const ALIAS: &str = "smart-jobseeker-qwen-native";

#[derive(Deserialize)]
struct Catalog {
    llama_cpp: RuntimePackage,
    msvc: RuntimeDlls,
}

#[derive(Deserialize)]
struct RuntimePackage {
    version: String,
    commit: String,
    license_sha256: String,
    files: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct RuntimeDlls {
    files: BTreeMap<String, String>,
}

pub(crate) struct VerifiedRuntime {
    pub(crate) binary: PathBuf,
    version: String,
    commit: String,
    _files: Vec<File>,
}

pub(crate) fn canonical_local_dir(path: &Path) -> Result<PathBuf, String> {
    let folder = path
        .canonicalize()
        .map_err(|_| "Local runtime directory is unavailable")?;
    if !matches!(folder.components().next(), Some(std::path::Component::Prefix(prefix))
        if matches!(prefix.kind(), std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)))
        || crate::recorded_preview::linked(&fs::symlink_metadata(path).map_err(|e| e.to_string())?)
        || !folder.is_dir()
    {
        return Err("Runtime artifacts must be in a regular directory on a local drive".into());
    }
    Ok(folder)
}

fn hold_file(path: &Path, limit: u64, exact_size: bool) -> Result<File, String> {
    // FILE_FLAG_OPEN_REPARSE_POINT and FILE_SHARE_READ keep the verified
    // artifact bound while the server holds its own readers and mappings.
    let file = OpenOptions::new()
        .read(true)
        .share_mode(1)
        .custom_flags(0x0820_0000)
        .open(path)
        .map_err(|_| "A pinned local inference file is missing or cannot be opened")?;
    let info = file.metadata().map_err(|e| e.to_string())?;
    if !info.is_file()
        || crate::recorded_preview::linked(&info)
        || info.len() == 0
        || info.len() > limit
        || exact_size && info.len() != limit
    {
        return Err("A pinned local inference file has an unexpected type or size".into());
    }
    Ok(file)
}

fn hold_verified(path: &Path, digest: &str) -> Result<File, String> {
    let mut file = hold_file(path, 64 * 1024 * 1024, false)?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 1024 * 1024];
    loop {
        crate::runtime_start::check_shutting_down()?;
        let count = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
    }
    let actual: String = hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if actual != digest {
        return Err("A local inference file failed verification. Repair it in Settings".into());
    }
    Ok(file)
}

fn verify_bundle(path: &Path) -> Result<VerifiedRuntime, String> {
    let catalog: Catalog = serde_json::from_str(include_str!("../windows-runtime-artifacts.json"))
        .map_err(|_| "Native runtime catalog is invalid")?;
    let dir = canonical_local_dir(
        path.parent()
            .ok_or("Native server directory is unavailable")?,
    )?;
    let mut expected = catalog.llama_cpp.files;
    expected.extend(catalog.msvc.files);
    expected.insert("LICENSE".into(), catalog.llama_cpp.license_sha256);
    let mut files = Vec::new();
    for entry in fs::read_dir(&dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name();
        let digest = name
            .to_str()
            .and_then(|name| expected.remove(name))
            .ok_or("llama.cpp contains an unexpected file. Repair the runtime in Settings")?;
        files.push(hold_verified(&entry.path(), &digest)?);
    }
    if !expected.is_empty() {
        return Err("llama.cpp is missing pinned files. Repair the runtime in Settings".into());
    }
    Ok(VerifiedRuntime {
        binary: dir.join("llama-server.exe"),
        version: catalog.llama_cpp.version,
        commit: catalog.llama_cpp.commit,
        _files: files,
    })
}

pub(crate) fn verified_runtime() -> Result<VerifiedRuntime, String> {
    for path in [
        runtime_setup::managed(Tool::LlamaCpp),
        runtime_setup::bundled_llama_cpp(),
    ]
    .into_iter()
    .flatten()
    {
        if let Ok(runtime) = verify_bundle(&path) {
            return Ok(runtime);
        }
    }
    Err("The verified llama.cpp runtime is unavailable".into())
}

struct Model {
    weights: PathBuf,
    projector: PathBuf,
    catalogue: Catalogue,
    managed: bool,
    _files: [File; 2],
}

impl Model {
    fn hold(
        weights: &Path,
        projector: &Path,
        catalogue: Catalogue,
        managed: bool,
    ) -> Result<Self, String> {
        let path = |file: &Path| {
            let dir = canonical_local_dir(file.parent().ok_or("Invalid model folder")?)?;
            Ok::<_, String>(dir.join(file.file_name().ok_or("Invalid model file")?))
        };
        let weights = path(weights)?;
        let projector = path(projector)?;
        let files = [
            hold_file(&weights, catalogue.weights.size, true)?,
            hold_file(&projector, catalogue.projector.size, true)?,
        ];
        Ok(Self {
            weights,
            projector,
            catalogue,
            managed,
            _files: files,
        })
    }

    fn installed(choice: Option<&Choice>) -> Result<Self, String> {
        if let Some(choice) = choice {
            choice.validate()?;
            if choice.name != DEFAULT_MODEL {
                return Err(
                    "This native runtime profile requires the reviewed Qwen3.8 27B model".into(),
                );
            }
            crate::model_install::validate_default(choice)?;
        }
        let catalogue = native_model_install::catalogue()?;
        if choice.is_none_or(|choice| choice.directory.is_none()) {
            if let Some(directory) = native_model_install::installed(&catalogue)? {
                return Self::hold(
                    &directory.join(&catalogue.weights.name),
                    &directory.join(&catalogue.projector.name),
                    catalogue,
                    true,
                );
            }
        }
        // Import the previously installed model read-only. Its contents are
        // pinned independently of the legacy model store or a running service.
        let store = choice
            .and_then(|choice| choice.directory.clone())
            .or_else(|| std::env::var_os("OLLAMA_MODELS").map(PathBuf::from))
            .or_else(|| {
                std::env::var_os("USERPROFILE")
                    .map(|path| PathBuf::from(path).join(".ollama/models"))
            })
            .ok_or("Install the native Qwen model from Settings")?;
        let blobs = store.join("blobs");
        Self::hold(
            &blobs.join(format!("sha256-{}", catalogue.weights.sha256)),
            &blobs.join(format!("sha256-{}", catalogue.projector.sha256)),
            catalogue,
            false,
        )
        .map_err(|error| format!("{error}. Install the native Qwen model from Settings"))
    }

    fn verify(
        &self,
        python: &Path,
        script: &Path,
        check: &dyn Fn() -> Result<(), String>,
    ) -> Result<(), String> {
        // The same read locks remain held during native hashing and inference.
        let response = model_worker_guarded(
            python,
            script,
            &json!({"action":"verify-model-files","files":[
                {"path":self.weights,"size":self.catalogue.weights.size,"sha256":self.catalogue.weights.sha256},
                {"path":self.projector,"size":self.catalogue.projector.size,"sha256":self.catalogue.projector.sha256}
            ]}),
            610,
            check,
        )?;
        if response["verified"] != 2 {
            return Err("The native model artifacts could not be verified".into());
        }
        Ok(())
    }
}

fn command(binary: &Path, profile: &Path) -> Result<Command, String> {
    let mut cmd = Command::new(binary)
        .current_dir(profile)
        .env_clear()
        .stdin(Stdin::empty())
        .create_no_window();
    for name in ["SystemRoot", "WINDIR"] {
        if let Some(value) = std::env::var_os(name) {
            cmd = cmd.env(name, value);
        }
    }
    for (key, name) in [
        ("USERPROFILE", "user"),
        ("APPDATA", "roaming"),
        ("LOCALAPPDATA", "local"),
        ("TEMP", "temp"),
        ("TMP", "temp"),
    ] {
        let dir = profile.join(name);
        fs::create_dir_all(&dir).map_err(|_| "Cannot stage the native runtime profile")?;
        cmd = cmd.env(key, dir);
    }
    Ok(cmd)
}

fn largest_vulkan_device(output: &str) -> Option<String> {
    output
        .lines()
        .filter_map(|line| {
            let (name, info) = line.trim().split_once(": ")?;
            let index = name.strip_prefix("Vulkan")?.parse::<u16>().ok()?;
            let (_, memory) = info.rsplit_once(" (")?;
            let (total, free) = memory.strip_suffix(" MiB free)")?.split_once(" MiB, ")?;
            let (total, free) = (total.parse::<u64>().ok()?, free.parse::<u64>().ok()?);
            (total > 0 && free > 0 && free <= total)
                .then_some(((free, total, std::cmp::Reverse(index)), name))
        })
        .max_by_key(|(capacity, _)| *capacity)
        .map(|(_, name)| name.to_owned())
}

fn device_probe(
    binary: &Path,
    profile: &Path,
    check: &dyn Fn() -> Result<(), String>,
) -> Result<String, String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let command = command(binary, profile)?
        .arg("--list-devices")
        .timeout(Duration::from_secs(15))
        .output_buffer(OutputBufferPolicy::fail_loud(usize::MAX).with_max_bytes(32 * 1024));
    runtime.block_on(async {
        let group = ProcessGroup::with_options(ProcessGroupOptions::default().max_memory(GIB))
            .map_err(|e| e.to_string())?;
        let result = crate::owned_runtime::capture_guarded(&group, &command, check).await?;
        if !result.is_success() || result.timed_out() || result.truncated() {
            return Err("The native Vulkan device probe failed. Check the GPU driver".into());
        }
        let output = format!(
            "{}\n{}",
            String::from_utf8_lossy(result.stdout()),
            result.stderr()
        );
        largest_vulkan_device(&output)
            .ok_or_else(|| "llama.cpp could not verify a Vulkan GPU with available memory".into())
    })
}

fn check_memory(available: u64, total: u64) -> Result<(), String> {
    // This exact profile peaked at 16.88 GiB Job commit. Keep the measured
    // 20 GiB ceiling and leave the observed qualification reserve uncommitted.
    if available > total || available < JOB_LIMIT_BYTES + RAM_RESERVE_BYTES {
        return Err(format!("The qualified 64K profile needs 26 GiB of available system RAM. {:.1} GiB is available", available as f64 / GIB as f64));
    }
    Ok(())
}

fn owner_resources() -> Result<(), String> {
    let mut system = sysinfo::System::new().map_err(|_| "Cannot sample model startup memory")?;
    system.refresh_memory();
    check_memory(system.available_memory(), system.total_memory())
}

pub(crate) enum RunFailure {
    Unavailable(String),
    Cleanup(String),
}

impl RunFailure {
    fn message(self) -> String {
        match self {
            Self::Unavailable(message) | Self::Cleanup(message) => message,
        }
    }
}

impl From<String> for RunFailure {
    fn from(message: String) -> Self {
        Self::Unavailable(message)
    }
}

impl From<&str> for RunFailure {
    fn from(message: &str) -> Self {
        Self::Unavailable(message.to_owned())
    }
}

struct RuntimeScratch<'a> {
    profile: &'a Path,
    session_record: Option<&'a Path>,
}

fn with_server<T>(
    bundle: &VerifiedRuntime,
    model: &Model,
    python: &Path,
    scratch: RuntimeScratch<'_>,
    check: &RequestGuard,
    completion: CompletionLimits,
    operation: impl FnOnce(&mut LlamaCppInference) -> Result<T, String>,
) -> Result<(T, String), RunFailure> {
    let profile = scratch.profile;
    let script = profile.join("listener-inspection.py");
    fs::write(&script, include_bytes!("local_model_worker.py"))
        .map_err(|_| "Cannot stage native listener inspection")?;
    model.verify(python, &script, check.as_ref())?;
    let shared = SocketAddr::from((Ipv4Addr::LOCALHOST, 11434));
    idle_shared_runtime_guarded(python, &script, shared, check.as_ref())?;
    owner_resources()?;
    let device = device_probe(&bundle.binary, profile, check.as_ref())?;
    owner_resources()?;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .map_err(|_| "Cannot reserve a native runtime port")?;
    let addr = listener
        .local_addr()
        .map_err(|_| "Cannot inspect the native runtime port")?;
    let key = crate::random_id()?;
    let mut key_file =
        tempfile::NamedTempFile::new_in(profile).map_err(|_| "Cannot create runtime key file")?;
    writeln!(key_file, "{key}")
        .and_then(|_| key_file.flush())
        .map_err(|_| "Cannot prepare runtime key file")?;
    // Close the writer before the native runtime opens the file. TempPath
    // retains exclusive cleanup ownership up to and beyond process exit.
    let key_file = key_file.into_temp_path();
    let context = CONTEXT_TOKENS.to_string();
    let port = addr.port().to_string();
    let command = command(&bundle.binary, profile)?
        .args([
            "--alias",
            ALIAS,
            "--ctx-size",
            &context,
            "--device",
            &device,
            "--port",
            &port,
        ])
        .arg("--model")
        .arg(&model.weights)
        .arg("--mmproj")
        .arg(&model.projector)
        .arg("--api-key-file")
        .arg(key_file.as_os_str())
        .args([
            "--host",
            "127.0.0.1",
            "--no-ui",
            "--no-ui-mcp-proxy",
            "--slots",
            "--jinja",
            "--no-mmproj-offload",
            "--cache-type-k",
            "q8_0",
            "--cache-type-v",
            "q8_0",
            "--flash-attn",
            "on",
            "--fit",
            "on",
            "--fit-target",
            "768",
            "--no-context-shift",
            "--threads",
            "2",
            "--threads-batch",
            "2",
            "--batch-size",
            "128",
            "--ubatch-size",
            "128",
            "--parallel",
            "1",
            "--cache-ram",
            "0",
            "--reasoning",
            "on",
            "--reasoning-effort",
            "xhigh",
            "--reasoning-format",
            "deepseek",
            "--reasoning-budget",
            "-1",
            "--temp",
            "1.0",
            "--top-p",
            "0.95",
            "--top-k",
            "20",
            "--min-p",
            "0",
            "--repeat-penalty",
            "1.0",
            "--presence-penalty",
            "0",
        ])
        .stdout(StdioMode::Null)
        .stderr(StdioMode::Null);
    check()?;
    drop(listener);
    let mut owner = Arc::new(OwnedRuntime::spawn_with_reserve(
        command,
        JOB_LIMIT_BYTES,
        RAM_RESERVE_BYTES,
    )?);
    let pid = owner.identity().pid();
    let created = owner
        .identity()
        .start_time()
        .ok_or("Native runtime creation identity is unavailable")?;
    let mut session = json!({"engine":"llama.cpp","mode":"private","session_state":"starting",
        "pid":pid,"port":addr.port(),"creation_token":created,"parent_pid":owner.identity().ppid()});
    let weak = Arc::downgrade(&owner);
    let inspector = python.to_owned();
    let listener_script = script.clone();
    let request = json!({"action":"listener","pid":pid,"port":addr.port()});
    let checked = Mutex::new(None::<Instant>);
    let request_check = check.clone();
    let guard = Arc::new(move || {
        request_check()?;
        let owner = weak
            .upgrade()
            .ok_or("Native model owner has been released")?;
        if !owner.running()? {
            return Err("Native model process exited".into());
        }
        let mut checked = checked
            .lock()
            .map_err(|_| "Listener inspection is unavailable")?;
        if checked.is_none_or(|time| time.elapsed() >= Duration::from_secs(1)) {
            model_worker_guarded(
                &inspector,
                &listener_script,
                &request,
                4,
                request_check.as_ref(),
            )?;
            *checked = Some(Instant::now());
        }
        Ok(())
    });
    let mut session_recorded = false;
    let result = (|| {
        if let Some(record) = scratch.session_record {
            if owner.identity().ppid() != Some(std::process::id()) {
                return Err("Native model ownership does not match the capture worker".into());
            }
            persist_session(record, &session)?;
            session_recorded = true;
        }
        let mut client =
            LlamaCppInference::new(addr, key, ALIAS.into(), CONTEXT_TOKENS, completion, guard)
                .map_err(|e| e.to_string())?;
        let deadline = Instant::now() + Duration::from_secs(90);
        loop {
            check()?;
            if !owner.running()? {
                return Err("llama.cpp exited before 64K readiness was verified".into());
            }
            let ready = client.check_ready();
            check()?;
            match ready {
                Ok(()) => break,
                Err(error) if Instant::now() >= deadline => {
                    return Err(format!("llama.cpp did not become ready: {error}"))
                }
                Err(_) => std::thread::sleep(Duration::from_millis(250)),
            }
        }
        operation(&mut client)
    })();
    let cleanup = (|| {
        Arc::get_mut(&mut owner)
            .ok_or("Native runtime ownership did not drain")?
            .stop()?;
        let process = model_worker(
            python,
            &script,
            &json!({"action":"process","pid":pid,"created":created}),
            4,
        )?;
        let socket = model_worker(
            python,
            &script,
            &json!({"action":"endpoint","port":addr.port()}),
            4,
        )?;
        if process["exited"] != true || !socket["owners"].as_array().is_some_and(Vec::is_empty) {
            return Err("Native model exit or port release could not be verified".into());
        }
        Ok::<(), String>(())
    })();
    let key_cleanup = key_file
        .close()
        .map_err(|_| "The native runtime key could not be removed".into());
    let cleanup = cleanup.and(key_cleanup);
    let evidence = if let Some(record) = scratch.session_record.filter(|_| session_recorded) {
        session["session_state"] = json!(if cleanup.is_ok() {
            "runtime_closed"
        } else {
            "cleanup_unverified"
        });
        persist_session(record, &session)
    } else {
        Ok(())
    };
    let cleanup = match (cleanup, evidence) {
        (Err(error), Err(evidence)) => Err(format!("{error}; {evidence}")),
        (cleanup, evidence) => cleanup.and(evidence),
    };
    match (result, cleanup) {
        (Ok(value), Ok(())) => Ok((value, device)),
        (Err(error), Ok(())) => Err(RunFailure::Unavailable(error)),
        (Ok(_), Err(error)) => Err(RunFailure::Cleanup(error)),
        (Err(error), Err(cleanup)) => Err(RunFailure::Cleanup(format!(
            "{error}. Native runtime cleanup: {cleanup}"
        ))),
    }
}

/// Run one workflow under an app-owned model lease. Return a receipt only
/// after the session's listener, process, key and profile have been released.
/// The caller holds the app's model lease throughout the session.
pub(crate) fn run<T>(
    choice: Option<Choice>,
    operation: impl FnOnce(&mut LlamaCppInference) -> Result<T, String>,
) -> Result<(T, Value), String> {
    run_guarded(choice, Arc::new(|| Ok(())), operation)
}

pub(crate) fn run_guarded<T>(
    choice: Option<Choice>,
    task_check: RequestGuard,
    operation: impl FnOnce(&mut LlamaCppInference) -> Result<T, String>,
) -> Result<(T, Value), String> {
    run_with_cleanup_status(choice, task_check, operation).map_err(RunFailure::message)
}

/// A caller may use a manual fallback after ordinary refusal or failure.
/// Unverified cleanup must stop the workflow and surface its own error.
pub(crate) fn run_with_cleanup_status<T>(
    choice: Option<Choice>,
    task_check: RequestGuard,
    operation: impl FnOnce(&mut LlamaCppInference) -> Result<T, String>,
) -> Result<(T, Value), RunFailure> {
    run_with_budget(choice, task_check, STANDARD_COMPLETION, None, operation)
}

/// Document workflows use the larger completion limits.
pub(crate) fn run_document<T>(
    choice: Option<Choice>,
    task_check: RequestGuard,
    operation: impl FnOnce(&mut LlamaCppInference) -> Result<T, String>,
) -> Result<(T, Value), String> {
    run_with_budget(choice, task_check, EXTENDED_COMPLETION, None, operation)
        .map_err(RunFailure::message)
}

/// The source worker's parent owns this verified namespace after an abrupt
/// stop. Keep the runtime's key and all scratch inside that ownership boundary.
pub(crate) fn run_rehearsal<T>(
    choice: Option<Choice>,
    namespace: &Path,
    operation: impl FnOnce(&mut LlamaCppInference) -> Result<T, String>,
) -> Result<(T, Value), RunFailure> {
    run_with_budget(
        choice,
        Arc::new(|| Ok(())),
        EXTENDED_COMPLETION,
        Some(namespace),
        operation,
    )
}

fn run_with_budget<T>(
    choice: Option<Choice>,
    task_check: RequestGuard,
    completion: CompletionLimits,
    profile_parent: Option<&Path>,
    operation: impl FnOnce(&mut LlamaCppInference) -> Result<T, String>,
) -> Result<(T, Value), RunFailure> {
    let check: RequestGuard = Arc::new(move || {
        crate::runtime_start::check_shutting_down()?;
        task_check()
    });
    check()?;
    owner_resources()?;
    let model = Model::installed(choice.as_ref())?;
    let bundle = verified_runtime().or_else(|_| {
        check()?;
        runtime_setup::ensure(Tool::LlamaCpp)?;
        check()?;
        verified_runtime()
    })?;
    let python = crate::pdf_extract::configured_python()
        .filter(|path| path.is_absolute())
        .map(Ok)
        .unwrap_or_else(runtime_setup::ensure_pdf_tools)?;
    check()?;
    let mut builder = tempfile::Builder::new();
    builder.prefix("smart-jobseeker-llama-cpp-");
    let profile = match profile_parent {
        Some(parent) => builder.tempdir_in(parent),
        None => builder.tempdir(),
    }
    .map_err(|_| "Cannot create the native runtime profile")?;
    let session_record = profile_parent
        .and_then(Path::parent)
        .map(|attempt| attempt.join("model-session.json"));
    let result = with_server(
        &bundle,
        &model,
        &python,
        RuntimeScratch {
            profile: profile.path(),
            session_record: session_record.as_deref(),
        },
        &check,
        completion,
        |client| {
            let configured_effort = client.reasoning_effort();
            check()?;
            let effort = configured_effort.map_err(|e| e.to_string())?.to_owned();
            let value = operation(client)?;
            Ok((value, effort, client.verified_completions()))
        },
    );
    let cleanup = profile
        .close()
        .map_err(|_| "The runtime's temporary folder could not be removed");
    let ((value, effort, verified_completions), device) = match (result, cleanup) {
        (Ok(result), Ok(())) => result,
        (Ok(_), Err(error)) => return Err(RunFailure::Cleanup(error.into())),
        (Err(error), Ok(())) => return Err(error),
        (Err(error), Err(cleanup)) => {
            return Err(RunFailure::Cleanup(format!(
                "{}. {cleanup}",
                error.message()
            )))
        }
    };
    let mut receipt = json!({"engine":"llama.cpp","version":bundle.version,"commit":bundle.commit,"device":device,
        "model":DEFAULT_MODEL,"weights_sha256":model.catalogue.weights.sha256,"projector_sha256":model.catalogue.projector.sha256,
        "context_tokens":CONTEXT_TOKENS,"completion_budget_tokens":completion.tokens,
        "completion_timeout_ms":completion.timeout_ms,"reasoning_effort":effort});
    receipt["profile_sha256"] = json!(waypoint_domain::sha256_hex(receipt.to_string().as_bytes()));
    receipt["model_source"] = json!(if model.managed {
        "managed_gguf"
    } else {
        "reviewed_existing_files"
    });
    receipt["stopped"] = json!(true);
    receipt["verified_completions"] = json!(verified_completions);
    Ok((value, receipt))
}

pub(crate) fn check(choice: Option<Choice>) -> Result<Value, String> {
    let (_, receipt) = run(choice, |client| {
        client.probe().map_err(|error| error.to_string())
    })?;
    Ok(receipt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_the_vulkan_device_with_the_most_advertised_free_memory() {
        let listing = "Available devices:\n  Vulkan0: Small (8192 MiB, 8064 MiB free)\n  Vulkan1: Wide (16304 MiB, 15419 MiB free)\n  Vulkan2: Invalid (1024 MiB, 50000 MiB free)";
        assert_eq!(largest_vulkan_device(listing).as_deref(), Some("Vulkan1"));
        assert_eq!(largest_vulkan_device("Vulkan0: Unavailable"), None);
    }
}
