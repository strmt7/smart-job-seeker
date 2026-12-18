//! Own the native default model from artifact admission through listener exit.
use processkit::{
    Command, OutputBufferPolicy, ProcessGroup, ProcessGroupOptions, Stdin, StdioMode,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{Read, Seek, Write},
    net::{Ipv4Addr, TcpListener},
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt},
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
    model_preferences::{
        ModelFile, NativeCandidate, NativeChoice, NativeSelection, DEFAULT_CONTEXT_TOKENS,
        MAX_NATIVE_ARTIFACT_BYTES,
    },
    native_model_install,
    owned_runtime::OwnedRuntime,
    private_inference::{model_worker, model_worker_guarded, persist_session},
    runtime_setup::{self, Tool},
    visual_review::RequestGuard,
};

const GIB: u64 = 1024 * 1024 * 1024;
const RAM_RESERVE_BYTES: u64 = 6 * GIB;
const MAX_JOB_LIMIT_BYTES: u64 = 20 * GIB;
// The reviewed 64K Vulkan profile's measured peak was 16.88 GiB of Job commit.
const REVIEWED_64K_CONTEXT_TOKENS: u32 = 65_536;
const REVIEWED_64K_MIN_JOB_LIMIT_BYTES: u64 = 17 * GIB;
pub(crate) const DOCUMENT_WORKFLOW_TIMEOUT: Duration = Duration::from_secs(3600);
const STANDARD_COMPLETION: CompletionLimits = CompletionLimits {
    tokens: 4096,
    timeout_ms: 300_000,
};
// Give the larger reasoning allowance the same time per admitted token.
const EXTENDED_COMPLETION: CompletionLimits = CompletionLimits {
    tokens: STANDARD_COMPLETION.tokens * 2,
    timeout_ms: STANDARD_COMPLETION.timeout_ms * 2,
};
// The paired 64K fit run decoded near six tokens per second. Allow the
// admitted completion at that rate plus time for prompt handling.
const FIT_COMPLETION: CompletionLimits = CompletionLimits {
    timeout_ms: 1_440_000,
    ..EXTENDED_COMPLETION
};
const ALIAS: &str = "smart-jobseeker-qwen-native";
const STATUS_NAME_TOO_LONG: i32 = 0xc000_0106_u32.cast_signed();

#[cfg(test)]
mod rocm_qualification;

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
    backend: NativeBackend,
    allocator: NativeAllocator,
    version: String,
    commit: String,
    inventory_sha256: String,
    files: Vec<(PathBuf, File)>,
    #[cfg(test)]
    _directories: Vec<File>,
}

impl VerifiedRuntime {
    fn copy_locked_files(
        &self,
        directory: &Path,
        check: &dyn Fn() -> Result<(), String>,
    ) -> Result<(), String> {
        for (name, source) in &self.files {
            check()?;
            if let Some(parent) = name.parent().filter(|path| !path.as_os_str().is_empty()) {
                fs::create_dir_all(directory.join(parent))
                    .map_err(|_| "Cannot stage a verified llama.cpp directory")?;
            }
            let mut source = source;
            let mut target = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(directory.join(name))
                .map_err(|_| "Cannot stage a verified llama.cpp file")?;
            source
                .rewind()
                .and_then(|()| std::io::copy(&mut source, &mut target))
                .map_err(|_| "Cannot copy a verified llama.cpp file")?;
        }
        check()
    }

    fn verify_staged(&self, binary: &Path) -> Result<Self, String> {
        let mut staged = match self.backend {
            NativeBackend::Vulkan => verify_bundle(binary),
            #[cfg(test)]
            NativeBackend::Rocm { .. } => rocm_qualification::verify_bundle(binary),
        }?;
        staged.allocator = self.allocator;
        Ok(staged)
    }
}

/// Returns the canonical local-drive directory for the supplied Windows path after checking the
/// directory requirements.
///
/// # Errors
/// Rejects unresolved paths, linked input directories, nonlocal drive prefixes and nondirectories.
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

fn held_file_sha256(mut file: &File) -> Result<String, String> {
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
    Ok(hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn hold_verified(path: &Path, digest: &str) -> Result<File, String> {
    let file = hold_file(path, 64 * 1024 * 1024, false)?;
    if held_file_sha256(&file)? != digest {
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
    let inventory_sha256 = waypoint_domain::sha256_hex(json!(&expected).to_string().as_bytes());
    let mut files = Vec::new();
    for entry in fs::read_dir(&dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name();
        let digest = name
            .to_str()
            .and_then(|name| expected.remove(name))
            .ok_or("llama.cpp contains an unexpected file. Repair the runtime in Settings")?;
        files.push((name.into(), hold_verified(&entry.path(), &digest)?));
    }
    if !expected.is_empty() {
        return Err("llama.cpp is missing pinned files. Repair the runtime in Settings".into());
    }
    Ok(VerifiedRuntime {
        binary: dir.join("llama-server.exe"),
        backend: NativeBackend::Vulkan,
        allocator: NativeAllocator::Default,
        version: catalog.llama_cpp.version,
        commit: catalog.llama_cpp.commit,
        inventory_sha256,
        files,
        #[cfg(test)]
        _directories: Vec::new(),
    })
}

/// Returns the first verified llama.cpp bundle from managed then bundled runtime locations.
///
/// # Errors
/// Reports absence of an available verified bundle.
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

#[derive(Clone, Copy)]
enum ModelSource {
    Managed,
    Custom,
}

struct Model {
    choice: NativeChoice,
    source: ModelSource,
    _files: [File; 2],
}

fn locked_artifact(path: &Path, size: Option<u64>) -> Result<(PathBuf, u64, File), String> {
    let dir = canonical_local_dir(path.parent().ok_or("Invalid model folder")?)?;
    let path = dir.join(path.file_name().ok_or("Invalid model file")?);
    let file = hold_file(
        &path,
        size.unwrap_or(MAX_NATIVE_ARTIFACT_BYTES),
        size.is_some(),
    )?;
    let size = file
        .metadata()
        .map_err(|_| "Cannot inspect the locked model file")?
        .len();
    Ok((path, size, file))
}

impl Model {
    fn hold(mut choice: NativeChoice, source: ModelSource) -> Result<Self, String> {
        choice.validate()?;
        let (weights, _, weights_file) =
            locked_artifact(&choice.weights.path, Some(choice.weights.size))?;
        let (projector, _, projector_file) =
            locked_artifact(&choice.projector.path, Some(choice.projector.size))?;
        choice.weights.path = weights;
        choice.projector.path = projector;
        Ok(Self {
            choice,
            source,
            _files: [weights_file, projector_file],
        })
    }

    fn installed(selection: Option<NativeSelection>) -> Result<Self, String> {
        match selection {
            Some(NativeSelection::Custom(choice)) => {
                return Self::hold(choice, ModelSource::Custom)
            }
            Some(NativeSelection::Reviewed(choice)) => {
                choice.validate()?;
                crate::model_install::validate_default(&choice).map_err(|_| {
                    "Choose a native GGUF pair or the reviewed Qwen model in Settings"
                })?;
            }
            None => {}
        }
        let catalogue = native_model_install::catalogue()?;
        let directory = native_model_install::installed(&catalogue)?
            .ok_or("Install the reviewed Qwen files or select a local GGUF pair in Settings")?;
        let choice = NativeChoice {
            name: DEFAULT_MODEL.into(),
            weights: ModelFile {
                path: directory.join(&catalogue.weights.name),
                size: catalogue.weights.size,
                sha256: catalogue.weights.sha256,
            },
            projector: ModelFile {
                path: directory.join(&catalogue.projector.name),
                size: catalogue.projector.size,
                sha256: catalogue.projector.sha256,
            },
            context_tokens: DEFAULT_CONTEXT_TOKENS,
        };
        Self::hold(choice, ModelSource::Managed)
    }

    fn fingerprint(
        candidate: NativeCandidate,
        python: &Path,
        script: &Path,
        check: &RequestGuard,
    ) -> Result<Self, String> {
        candidate.validate()?;
        let (weights, weights_size, weights_file) = locked_artifact(&candidate.weights, None)?;
        let (projector, projector_size, projector_file) =
            locked_artifact(&candidate.projector, None)?;
        let response = model_worker_guarded(
            python,
            script,
            &json!({"action":"fingerprint-model-files","files":[
                {"path":weights,"size":weights_size},
                {"path":projector,"size":projector_size}
            ]}),
            610,
            check.as_ref(),
        )?;
        let [weights_sha, projector_sha]: [String; 2] =
            serde_json::from_value(response["sha256"].clone())
                .map_err(|_| "The model file fingerprints are incomplete")?;
        let choice = NativeChoice {
            name: candidate.name,
            weights: ModelFile {
                path: weights,
                size: weights_size,
                sha256: weights_sha,
            },
            projector: ModelFile {
                path: projector,
                size: projector_size,
                sha256: projector_sha,
            },
            context_tokens: candidate.context_tokens,
        };
        choice.validate()?;
        Ok(Self {
            choice,
            source: ModelSource::Custom,
            _files: [weights_file, projector_file],
        })
    }

    fn verify(
        &self,
        python: &Path,
        script: &Path,
        check: &dyn Fn() -> Result<(), String>,
    ) -> Result<(), String> {
        // Keep the same read locks across hashing, startup and generation.
        let response = model_worker_guarded(
            python,
            script,
            &json!({"action":"verify-model-files","files":[self.choice.weights, self.choice.projector]}),
            610,
            check,
        )?;
        if response["verified"] != 2 {
            return Err("The native model artifacts could not be verified".into());
        }
        Ok(())
    }

    fn custom(&self) -> bool {
        matches!(self.source, ModelSource::Custom)
    }

    fn load_mode(&self) -> &'static str {
        if !self.custom() && self.choice.context_tokens == REVIEWED_64K_CONTEXT_TOKENS {
            // On Windows the reviewed pair kept the mapped weights resident
            // alongside the Vulkan allocations. Loading directly cut the
            // server's sampled working set while preserving the 64K profile.
            "none"
        } else {
            "auto"
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum NativeAllocator {
    Default,
    #[cfg(test)]
    VulkanDeviceLocal,
}

impl NativeAllocator {
    fn environment(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Default => &[],
            #[cfg(test)]
            Self::VulkanDeviceLocal => &[("GGML_VK_DISABLE_HOST_VISIBLE_VIDMEM", "1")],
        }
    }
}

fn command(bundle: &VerifiedRuntime, profile: &Path) -> Result<Command, String> {
    let mut cmd = Command::new(&bundle.binary)
        .current_dir(profile)
        .env_clear()
        .stdin(Stdin::empty())
        .create_no_window();
    for &(key, value) in bundle.allocator.environment() {
        cmd = cmd.env(key, value);
    }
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

#[derive(PartialEq, Eq)]
enum NativeBackend {
    Vulkan,
    #[cfg(test)]
    Rocm {
        target: String,
    },
}

impl NativeBackend {
    fn name(&self) -> &'static str {
        match self {
            Self::Vulkan => "Vulkan",
            #[cfg(test)]
            Self::Rocm { .. } => "ROCm",
        }
    }

    fn target(&self) -> Option<&str> {
        match self {
            Self::Vulkan => None,
            #[cfg(test)]
            Self::Rocm { target } => Some(target),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct NativeDevice {
    id: String,
    name: String,
    total_mib: u64,
    free_mib: u64,
}

fn largest_device(output: &str, backend: &NativeBackend) -> Option<NativeDevice> {
    output
        .lines()
        .filter_map(|line| {
            let (id, info) = line.trim().split_once(": ")?;
            let index = id.strip_prefix(backend.name())?.parse::<u16>().ok()?;
            let (name, memory) = info.rsplit_once(" (")?;
            let (total, free) = memory.strip_suffix(" MiB free)")?.split_once(" MiB, ")?;
            let (total, free) = (total.parse::<u64>().ok()?, free.parse::<u64>().ok()?);
            let name = name.trim();
            (total > 0
                && free <= total
                && !name.is_empty()
                && name.len() <= 256
                && !name.chars().any(char::is_control)
                && backend.target().is_none_or(|target| {
                    let identity = format!("{index}: {name}, {target} (0x");
                    output.lines().any(|line| {
                        line.split_once("Device ")
                            .is_some_and(|(_, description)| description.starts_with(&identity))
                    })
                }))
            .then(|| {
                (
                    (free, total, std::cmp::Reverse(index)),
                    NativeDevice {
                        id: id.to_owned(),
                        name: name.to_owned(),
                        total_mib: total,
                        free_mib: free,
                    },
                )
            })
        })
        .max_by_key(|(capacity, _)| *capacity)
        .map(|(_, device)| device)
}

enum DeviceProbe {
    Selected(NativeDevice),
    RuntimePathTooLong,
}

fn device_probe(
    bundle: &VerifiedRuntime,
    profile: &Path,
    check: &dyn Fn() -> Result<(), String>,
) -> Result<DeviceProbe, String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let mut cmd = command(bundle, profile)?;
    if bundle.backend.target().is_some() {
        cmd = cmd.arg("--verbose");
    }
    let command = cmd
        .arg("--list-devices")
        .timeout(Duration::from_secs(15))
        .output_buffer(OutputBufferPolicy::fail_loud(usize::MAX).with_max_bytes(32 * 1024));
    runtime.block_on(async {
        let group = ProcessGroup::with_options(ProcessGroupOptions::default().max_memory(GIB))
            .map_err(|e| e.to_string())?;
        let result = crate::owned_runtime::capture_guarded(&group, &command, check).await?;
        if result.code() == Some(STATUS_NAME_TOO_LONG) && !result.truncated() {
            return Ok(DeviceProbe::RuntimePathTooLong);
        }
        if !result.is_success() || result.timed_out() || result.truncated() {
            return Err(format!("The llama.cpp {} device check failed. Check the installed inference runtime in Settings", bundle.backend.name()));
        }
        let output = format!(
            "{}\n{}",
            String::from_utf8_lossy(result.stdout()),
            result.stderr()
        );
        let device = largest_device(&output, &bundle.backend).ok_or_else(|| {
            match bundle.backend.target() {
                Some(target) => format!("The llama.cpp {} backend did not identify a compatible {target} device", bundle.backend.name()),
                None => format!("The installed llama.cpp {} backend returned no recognized device details", bundle.backend.name()),
            }
        })?;
        if device.free_mib == 0 {
            return Err(format!(
                "llama.cpp found {} ({}). {} reported no free device memory for this launch",
                device.name, device.id, bundle.backend.name(),
            ));
        }
        Ok(DeviceProbe::Selected(device))
    })
}

fn model_job_limit(available: u64, total: u64, reviewed_64k: bool) -> Result<u64, String> {
    if total == 0 || available > total {
        return Err("Available system RAM could not be verified".into());
    }
    let minimum = if reviewed_64k {
        REVIEWED_64K_MIN_JOB_LIMIT_BYTES
    } else {
        MAX_JOB_LIMIT_BYTES
    };
    let limit = available
        .saturating_sub(RAM_RESERVE_BYTES)
        .min(MAX_JOB_LIMIT_BYTES);
    if limit < minimum {
        let required = minimum + RAM_RESERVE_BYTES;
        let shortfall_mib = (required - available).div_ceil(GIB / 1024);
        return Err(format!(
            "This model needs at least {} GiB of free RAM to start. Free at least {shortfall_mib} MiB more.",
            required / GIB
        ));
    }
    Ok(limit)
}

fn preflight_memory(reviewed_64k: bool) -> Result<(), String> {
    let mut system = sysinfo::System::new().map_err(|_| "Cannot sample model startup memory")?;
    system.refresh_memory();
    model_job_limit(
        system.available_memory(),
        system.total_memory(),
        reviewed_64k,
    )
    .map(|_| ())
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

#[derive(Clone, Copy)]
enum NativeSpeculation {
    Off,
    #[cfg(test)]
    EmbeddedMtp,
}

impl NativeSpeculation {
    #[cfg(test)]
    fn qualification_choice(reviewed_64k: bool) -> Result<Self, String> {
        match std::env::var("WAYPOINT_TEST_EMBEDDED_MTP") {
            Err(std::env::VarError::NotPresent) => Ok(Self::Off),
            Ok(value) if value == "1" && reviewed_64k && owned_qualification() => {
                Ok(Self::EmbeddedMtp)
            }
            _ => Err(
                "Embedded MTP qualification requires the owned launcher and reviewed 64K model"
                    .into(),
            ),
        }
    }

    fn name(self) -> Option<&'static str> {
        match self {
            Self::Off => None,
            #[cfg(test)]
            Self::EmbeddedMtp => Some("embedded_mtp"),
        }
    }

    fn args(self) -> &'static [&'static str] {
        match self {
            Self::Off => &[],
            #[cfg(test)]
            Self::EmbeddedMtp => &[
                "--spec-type",
                "draft-mtp",
                "--cache-type-k-draft",
                "q8_0",
                "--cache-type-v-draft",
                "q8_0",
                "--spec-draft-n-max",
                "4",
                "--spec-draft-sampling",
                "probabilistic",
            ],
        }
    }
}

struct RuntimeScratch<'a> {
    profile: &'a Path,
    script: &'a Path,
    session_record: Option<&'a Path>,
    observe_gpu: bool,
    speculation: NativeSpeculation,
}

struct NativeRun {
    device: NativeDevice,
    launch_args_sha256: String,
    memory: Option<crate::runtime_memory::RuntimeMemory>,
    runtime_staged_for_path: bool,
}

fn with_server<T>(
    bundle: &VerifiedRuntime,
    model: &Model,
    python: &Path,
    scratch: RuntimeScratch<'_>,
    check: &RequestGuard,
    completion: CompletionLimits,
    operation: impl FnOnce(&mut LlamaCppInference) -> Result<T, String>,
) -> Result<(T, NativeRun), RunFailure> {
    if let DeviceProbe::Selected(device) = device_probe(bundle, scratch.profile, check.as_ref())? {
        return with_selected_device(
            (bundle, device),
            model,
            python,
            scratch,
            check,
            completion,
            operation,
        );
    }

    // The Windows loader can refuse the installed path before llama.cpp
    // starts. Retry the same pinned bundle once in an owned shorter directory.
    const PATH_ERROR: &str = "Windows rejected the llama.cpp runtime path length";
    // Capture workers can inherit a deeply nested attempt directory as TEMP.
    let parent = [
        crate::storage_settings::control_dir().ok(),
        Some(std::env::temp_dir()),
    ]
    .into_iter()
    .flatten()
    .filter_map(|path| canonical_local_dir(&path).ok())
    .min_by_key(|path| path.as_os_str().encode_wide().count())
    .ok_or_else(|| format!("{PATH_ERROR}. A private runtime folder is unavailable"))?;
    let staging = tempfile::Builder::new()
        .prefix("sjs-llama-")
        .tempdir_in(parent)
        .map_err(|_| format!("{PATH_ERROR}. A private runtime folder could not be created"))?;
    let result = (|| -> Result<(T, NativeRun), RunFailure> {
        let directory = canonical_local_dir(staging.path())?;
        let binary = directory.join("llama-server.exe");
        if binary.as_os_str().encode_wide().count()
            >= bundle.binary.as_os_str().encode_wide().count()
        {
            return Err(
                format!("{PATH_ERROR}. A shorter private runtime path is unavailable").into(),
            );
        }
        bundle.copy_locked_files(&directory, check.as_ref())?;
        let staged = bundle.verify_staged(&binary)?;
        if staged.inventory_sha256 != bundle.inventory_sha256 || staged.backend != bundle.backend {
            return Err("The staged native runtime inventory changed".into());
        }
        let DeviceProbe::Selected(device) = device_probe(&staged, scratch.profile, check.as_ref())?
        else {
            return Err(format!("{PATH_ERROR} in both runtime locations").into());
        };
        let (value, mut run) = with_selected_device(
            (&staged, device),
            model,
            python,
            scratch,
            check,
            completion,
            operation,
        )?;
        run.runtime_staged_for_path = true;
        Ok((value, run))
    })();
    if staging.close().is_err() {
        let cleanup = "The staged llama.cpp runtime folder could not be removed";
        return Err(RunFailure::Cleanup(match result {
            Err(error) => format!("{}. {cleanup}", error.message()),
            Ok(_) => cleanup.into(),
        }));
    }
    result
}

fn with_selected_device<T>(
    (bundle, device): (&VerifiedRuntime, NativeDevice),
    model: &Model,
    python: &Path,
    scratch: RuntimeScratch<'_>,
    check: &RequestGuard,
    completion: CompletionLimits,
    operation: impl FnOnce(&mut LlamaCppInference) -> Result<T, String>,
) -> Result<(T, NativeRun), RunFailure> {
    let profile = scratch.profile;
    let script = scratch.script;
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
    let context = model.choice.context_tokens.to_string();
    let alias = if model.custom() {
        "smart-jobseeker-local"
    } else {
        ALIAS
    };
    let reasoning = if model.custom() {
        &["--reasoning", "auto"][..]
    } else {
        &["--reasoning", "on", "--reasoning-effort", "xhigh"][..]
    };
    let selection = [
        "--alias",
        alias,
        "--ctx-size",
        &context,
        "--load-mode",
        model.load_mode(),
        "--device",
        &device.id,
    ];
    let server_options = [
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
    ];
    let sampling = [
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
    ];
    // The model and projector are bound by their verified digests. The live
    // listener and its key file have a separate ownership receipt.
    let launch_args: Vec<_> = selection
        .iter()
        .chain(&server_options)
        .chain(reasoning)
        .chain(&sampling)
        .chain(scratch.speculation.args())
        .copied()
        .collect();
    let launch_args_sha256 = waypoint_domain::sha256_hex(json!(launch_args).to_string().as_bytes());
    let port = addr.port().to_string();
    let command = command(bundle, profile)?
        .args(selection)
        .args(["--port", &port])
        .arg("--model")
        .arg(&model.choice.weights.path)
        .arg("--mmproj")
        .arg(&model.choice.projector.path)
        .arg("--api-key-file")
        .arg(key_file.as_os_str())
        .args(server_options)
        .args(reasoning)
        .args(sampling)
        .args(scratch.speculation.args())
        .stdout(StdioMode::Null)
        .stderr(StdioMode::Null);
    check()?;
    drop(listener);
    let reviewed_64k =
        !model.custom() && model.choice.context_tokens == REVIEWED_64K_CONTEXT_TOKENS;
    let mut owner = Arc::new(OwnedRuntime::spawn_with_admission(
        command,
        RAM_RESERVE_BYTES,
        move |available, total| model_job_limit(available, total, reviewed_64k),
    )?);
    let pid = owner.identity().pid();
    let owned_since_ms = gpuviewer_core::model::now_ms();
    let created = owner
        .identity()
        .start_time()
        .ok_or("Native runtime creation identity is unavailable")?;
    let mut session = json!({"engine":"llama.cpp","mode":"private","session_state":"starting",
        "pid":pid,"port":addr.port(),"creation_token":created,"parent_pid":owner.identity().ppid(),
        "load_mode":model.load_mode()});
    let weak = Arc::downgrade(&owner);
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
            crate::model_listener::require_owned_loopback(addr.port(), pid)?;
            *checked = Some(Instant::now());
        }
        Ok(())
    });
    let mut session_recorded = false;
    let mut gpu_process_sample = None;
    let result = (|| {
        if let Some(record) = scratch.session_record {
            if owner.identity().ppid() != Some(std::process::id()) {
                return Err("Native model ownership does not match the capture worker".into());
            }
            persist_session(record, &session)?;
            session_recorded = true;
        }
        let mut client = LlamaCppInference::new(
            addr,
            key,
            alias.into(),
            model.choice.context_tokens,
            completion,
            guard,
        )
        .map_err(|e| e.to_string())?;
        let deadline = Instant::now() + Duration::from_secs(90);
        loop {
            check()?;
            if !owner.running()? {
                return Err(
                    "llama.cpp exited while loading the requested model and context".into(),
                );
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
        let value = operation(&mut client)?;
        if scratch.observe_gpu && check().is_ok() && owner.running().unwrap_or(false) {
            gpu_process_sample = crate::gpu_resources::sample_process_memory(pid, owned_since_ms)
                .filter(|_| owner.running().unwrap_or(false));
        }
        Ok(value)
    })();
    let cleanup = (|| {
        let mut memory = Arc::get_mut(&mut owner)
            .ok_or("Native runtime ownership did not drain")?
            .stop_with_memory()?;
        if let Some(memory) = &mut memory {
            memory.gpu_process_sample = gpu_process_sample;
        }
        let process = model_worker(
            python,
            script,
            &json!({"action":"process","pid":pid,"created":created}),
            4,
        )?;
        if process["exited"] != true || !crate::model_listener::is_released(addr.port())? {
            return Err("Native model exit or port release could not be verified".into());
        }
        Ok::<_, String>(memory)
    })();
    let key_cleanup = key_file
        .close()
        .map_err(|_| "The native runtime key could not be removed".into());
    let cleanup = cleanup.and_then(|memory| key_cleanup.map(|()| memory));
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
        (cleanup, evidence) => cleanup.and_then(|memory| evidence.map(|()| memory)),
    };
    match (result, cleanup) {
        (Ok(value), Ok(memory)) => Ok((
            value,
            NativeRun {
                device,
                launch_args_sha256,
                memory,
                runtime_staged_for_path: false,
            },
        )),
        (Err(error), Ok(_)) => Err(RunFailure::Unavailable(error)),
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
    choice: Option<NativeSelection>,
    operation: impl FnOnce(&mut LlamaCppInference) -> Result<T, String>,
) -> Result<(T, Value), String> {
    run_guarded(choice, Arc::new(|| Ok(())), operation)
}

/// Runs an operation with the selected native inference configuration, standard completion limits
/// and the supplied request guard. Returns its value and runtime receipt after cleanup.
///
/// # Errors
/// Reports admission, runtime, operation, cancellation or cleanup failure.
pub(crate) fn run_guarded<T>(
    choice: Option<NativeSelection>,
    task_check: RequestGuard,
    operation: impl FnOnce(&mut LlamaCppInference) -> Result<T, String>,
) -> Result<(T, Value), String> {
    run_with_cleanup_status(choice, task_check, operation).map_err(RunFailure::message)
}

/// A caller may use a manual fallback after ordinary refusal or failure.
/// Unverified cleanup must stop the workflow and surface its own error.
pub(crate) fn run_with_cleanup_status<T>(
    choice: Option<NativeSelection>,
    task_check: RequestGuard,
    operation: impl FnOnce(&mut LlamaCppInference) -> Result<T, String>,
) -> Result<(T, Value), RunFailure> {
    run_with_budget(choice, task_check, STANDARD_COMPLETION, None, operation)
}

/// Evidence-heavy workflows share the larger completion limits.
pub(crate) fn run_extended<T>(
    choice: Option<NativeSelection>,
    task_check: RequestGuard,
    operation: impl FnOnce(&mut LlamaCppInference) -> Result<T, String>,
) -> Result<(T, Value), String> {
    run_with_budget(choice, task_check, EXTENDED_COMPLETION, None, operation)
        .map_err(RunFailure::message)
}

/// Drafting can make several independent requests for selection, rewriting and
/// factual review. Each request uses the remaining time in the same workflow.
pub(crate) fn run_document_workflow<T>(
    choice: Option<NativeSelection>,
    operation: impl FnOnce(&mut LlamaCppInference, Instant) -> Result<T, String>,
) -> Result<(T, Value), String> {
    run_document_workflow_until(
        choice,
        Instant::now() + DOCUMENT_WORKFLOW_TIMEOUT,
        Arc::new(|| Ok(())),
        operation,
    )
}

/// Keep document work under its caller's absolute deadline and cancellation guard.
pub(crate) fn run_document_workflow_until<T>(
    choice: Option<NativeSelection>,
    deadline: Instant,
    task_check: RequestGuard,
    operation: impl FnOnce(&mut LlamaCppInference, Instant) -> Result<T, String>,
) -> Result<(T, Value), String> {
    run_with_budget(
        choice,
        Arc::new(move || {
            task_check()?;
            (Instant::now() < deadline)
                .then_some(())
                .ok_or_else(|| "The document workflow time budget was reached".into())
        }),
        CompletionLimits {
            timeout_ms: DOCUMENT_WORKFLOW_TIMEOUT.as_secs() * 1000,
            ..EXTENDED_COMPLETION
        },
        None,
        |client| operation(client, deadline),
    )
    .map_err(RunFailure::message)
}

/// Runs the supplied inference operation with the selected configuration, fit completion limits
/// and request guard. Returns its value and runtime receipt after cleanup.
///
/// # Errors
/// Reports admission, runtime, operation, cancellation or cleanup failure.
pub(crate) fn run_fit<T>(
    choice: Option<NativeSelection>,
    task_check: RequestGuard,
    operation: impl FnOnce(&mut LlamaCppInference) -> Result<T, String>,
) -> Result<(T, Value), String> {
    run_with_budget(choice, task_check, FIT_COMPLETION, None, operation)
        .map_err(RunFailure::message)
}

/// The source worker's parent owns this verified namespace after an abrupt
/// stop. Keep the runtime's key and all scratch inside that ownership boundary.
pub(crate) fn run_rehearsal<T>(
    choice: Option<NativeSelection>,
    namespace: &Path,
    duration: Duration,
    operation: impl FnOnce(&mut LlamaCppInference) -> Result<T, String>,
) -> Result<(T, Value), RunFailure> {
    let timeout_ms = u64::try_from(duration.as_millis())
        .map_err(|_| RunFailure::Unavailable("Invalid rehearsal duration".into()))?;
    run_with_budget(
        choice,
        Arc::new(|| Ok(())),
        CompletionLimits {
            // The recorded actor checks the absolute workflow deadline on
            // every request. A shorter transport deadline cuts off verified
            // work while the workflow still has time available.
            timeout_ms,
            ..EXTENDED_COMPLETION
        },
        Some(namespace),
        operation,
    )
}

fn run_with_budget<T>(
    choice: Option<NativeSelection>,
    task_check: RequestGuard,
    completion: CompletionLimits,
    profile_parent: Option<&Path>,
    operation: impl FnOnce(&mut LlamaCppInference) -> Result<T, String>,
) -> Result<(T, Value), RunFailure> {
    run_requested(
        ModelRequest::Saved(choice),
        task_check,
        completion,
        profile_parent,
        |client, _| operation(client),
    )
}

enum ModelRequest {
    Saved(Option<NativeSelection>),
    Check(Option<NativeSelection>),
    Candidate(NativeCandidate),
}

fn prepare_runtime(check: &RequestGuard) -> Result<VerifiedRuntime, String> {
    #[cfg(test)]
    let allocator = match std::env::var("WAYPOINT_TEST_VULKAN_DEVICE_LOCAL") {
        Err(std::env::VarError::NotPresent) => NativeAllocator::Default,
        Ok(value) if value == "1" && owned_qualification() => NativeAllocator::VulkanDeviceLocal,
        _ => {
            return Err(
                "Device-local Vulkan qualification requires the owned native workflow launcher"
                    .into(),
            )
        }
    };
    #[cfg(not(test))]
    let allocator = NativeAllocator::Default;
    #[cfg(test)]
    if let Some(candidate) = rocm_qualification::verify_requested(check)? {
        if allocator != NativeAllocator::Default {
            return Err("Select one runtime qualification profile".into());
        }
        return Ok(candidate);
    }
    let mut bundle = verified_runtime().or_else(|_| {
        check()?;
        runtime_setup::ensure(Tool::LlamaCpp)?;
        check()?;
        verified_runtime()
    })?;
    bundle.allocator = allocator;
    Ok(bundle)
}

#[cfg(test)]
fn owned_qualification() -> bool {
    [
        "WAYPOINT_HISTORY_DRAFT_CONTAINED",
        "WAYPOINT_DOCUMENT_UI_CONTAINED",
    ]
    .into_iter()
    .any(|key| std::env::var(key).as_deref() == Ok("1"))
}

fn run_requested<T>(
    request: ModelRequest,
    task_check: RequestGuard,
    completion: CompletionLimits,
    profile_parent: Option<&Path>,
    operation: impl FnOnce(&mut LlamaCppInference, &Model) -> Result<T, String>,
) -> Result<(T, Value), RunFailure> {
    #[cfg(debug_assertions)]
    crate::recovery_observation::NATIVE_SESSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let check: RequestGuard = Arc::new(move || {
        crate::runtime_start::check_shutting_down()?;
        task_check()
    });
    check()?;
    let custom = match &request {
        ModelRequest::Saved(Some(NativeSelection::Custom(choice)))
        | ModelRequest::Check(Some(NativeSelection::Custom(choice))) => Some(choice),
        _ => None,
    };
    if let Some(choice) = custom {
        // Diagnose a moved or missing saved pair before memory admission or setup.
        // Release these handles and bind the files again for actual inference.
        drop(
            Model::hold(choice.clone(), ModelSource::Custom).map_err(|error| {
                format!(
                    "Cannot use the saved GGUF pair. {error}. Review the model files in Settings"
                )
            })?,
        );
    }
    let reviewed_64k = DEFAULT_CONTEXT_TOKENS == REVIEWED_64K_CONTEXT_TOKENS
        && custom.is_none()
        && !matches!(request, ModelRequest::Candidate(_));
    #[cfg(test)]
    let speculation = NativeSpeculation::qualification_choice(reviewed_64k)?;
    #[cfg(not(test))]
    let speculation = NativeSpeculation::Off;
    preflight_memory(reviewed_64k)?;
    let bundle = prepare_runtime(&check)?;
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
    let result = (|| -> Result<_, RunFailure> {
        let script = profile.path().join("model-worker.py");
        fs::write(&script, include_bytes!("local_model_worker.py"))
            .map_err(|_| "Cannot stage the native model worker")?;
        let observe_gpu = !matches!(request, ModelRequest::Saved(_));
        #[cfg(test)]
        let observe_gpu = observe_gpu || owned_qualification();
        let model = match request {
            ModelRequest::Saved(selection) | ModelRequest::Check(selection) => {
                let model = Model::installed(selection)?;
                model.verify(&python, &script, check.as_ref())?;
                model
            }
            ModelRequest::Candidate(candidate) => {
                Model::fingerprint(candidate, &python, &script, &check)?
            }
        };
        let outcome = with_server(
            &bundle,
            &model,
            &python,
            RuntimeScratch {
                profile: profile.path(),
                script: &script,
                session_record: session_record.as_deref(),
                observe_gpu,
                speculation,
            },
            &check,
            completion,
            |client| {
                let configured_effort = if model.custom() {
                    client.reasoning_effort()
                } else {
                    client.required_reasoning_effort()
                };
                check()?;
                let effort = configured_effort.map_err(|e| e.to_string())?.to_owned();
                let value = operation(client, &model)?;
                Ok((
                    value,
                    effort,
                    client.verified_completions(),
                    client.decode_timing(),
                ))
            },
        )?;
        Ok((model, outcome))
    })();
    let cleanup = profile
        .close()
        .map_err(|_| "The runtime's temporary folder could not be removed");
    let (model, ((value, effort, verified_completions, decode_timing), run)) =
        match (result, cleanup) {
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
    let allocator_env = json!(bundle.allocator.environment());
    let mut receipt = json!({"engine":"llama.cpp","version":bundle.version,"commit":bundle.commit,
        "backend":bundle.backend.name(),"device":run.device.id,
        "runtime_allocator":bundle.allocator,
        "allocator_env_sha256":waypoint_domain::sha256_hex(allocator_env.to_string().as_bytes()),
        "model":model.choice.name,"weights_sha256":model.choice.weights.sha256,"projector_sha256":model.choice.projector.sha256,
        "runtime_inventory_sha256":bundle.inventory_sha256,"launch_args_sha256":run.launch_args_sha256,
        "context_tokens":model.choice.context_tokens,"load_mode":model.load_mode(),"completion_budget_tokens":completion.tokens,
        "completion_timeout_ms":completion.timeout_ms,"reasoning_effort":effort});
    if let Some(target) = bundle.backend.target() {
        receipt["device_target"] = json!(target);
    }
    if let Some(name) = speculation.name() {
        receipt["draft_mode"] = json!(name);
    }
    receipt["profile_sha256"] = json!(waypoint_domain::sha256_hex(receipt.to_string().as_bytes()));
    if run.runtime_staged_for_path {
        receipt["runtime_staged_for_path"] = json!(true);
    }
    receipt["device_name"] = json!(run.device.name);
    receipt["device_reported_total_mib"] = json!(run.device.total_mib);
    receipt["device_reported_free_mib"] = json!(run.device.free_mib);
    if let Some(memory) = run.memory {
        receipt["memory"] = json!(memory);
    }
    if let Some(decode_timing) = decode_timing {
        receipt["decode_timing"] = json!(decode_timing);
    }
    receipt["model_source"] = json!(match model.source {
        ModelSource::Managed => "managed_gguf",
        ModelSource::Custom => "selected_gguf",
    });
    receipt["stopped"] = json!(true);
    receipt["verified_completions"] = json!(verified_completions);
    Ok((value, receipt))
}

/// Runs the selected runtime configuration through text and vision probes using the request guard.
/// Returns the runtime receipt with vision verification recorded.
///
/// # Errors
/// Reports runtime, probe, guard or cleanup failure.
pub(crate) fn check(choice: Option<NativeSelection>, check: RequestGuard) -> Result<Value, String> {
    let (_, mut receipt) = run_requested(
        ModelRequest::Check(choice),
        check,
        STANDARD_COMPLETION,
        None,
        |client, _| probe(client),
    )
    .map_err(RunFailure::message)?;
    receipt["vision_verified"] = json!(true);
    Ok(receipt)
}

/// Runs the candidate native configuration through text and vision probes under the request guard.
/// Returns the resolved model choice and runtime receipt, not a persisted selection.
///
/// # Errors
/// Reports configuration, runtime, probe, guard or cleanup failure.
pub(crate) fn qualify(
    candidate: NativeCandidate,
    check: RequestGuard,
) -> Result<(NativeChoice, Value), String> {
    let (selection, mut receipt) = run_requested(
        ModelRequest::Candidate(candidate),
        check,
        STANDARD_COMPLETION,
        None,
        |client, model| {
            probe(client)?;
            Ok(model.choice.clone())
        },
    )
    .map_err(RunFailure::message)?;
    receipt["vision_verified"] = json!(true);
    Ok((selection, receipt))
}

fn probe(client: &mut LlamaCppInference) -> Result<(), String> {
    client.probe().map_err(|error| error.to_string())?;
    use base64::{engine::general_purpose::STANDARD, Engine};
    let image = STANDARD.encode(include_bytes!("../tests/fictional-form.png"));
    let schema = json!({"type":"object","properties":{"location":{"type":"string"}},
        "required":["location"],"additionalProperties":false});
    let (result, _) = client.generate_png_structured(
        "Read the value shown in the Location control. Return the exact displayed text under location.",
        &image, &schema, 128,
    ).map_err(|error| format!("The native vision check failed. {error}"))?;
    if result != json!({"location":"Berlin"}) {
        return Err(
            "The native vision check did not read the fictional form value correctly".into(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn document_workflow_checks_deadline_and_cancel_before_native_admission() {
        let operation = |_: &mut LlamaCppInference, _: Instant| -> Result<(), String> {
            panic!("Expired or cancelled work must fail before model admission")
        };
        let expired =
            run_document_workflow_until(None, Instant::now(), Arc::new(|| Ok(())), operation);
        assert_eq!(
            expired.unwrap_err(),
            "The document workflow time budget was reached"
        );

        let stopped = run_document_workflow_until(
            None,
            Instant::now() + DOCUMENT_WORKFLOW_TIMEOUT,
            Arc::new(|| Err("Document review stopped".into())),
            operation,
        );
        assert_eq!(stopped.unwrap_err(), "Document review stopped");
    }

    #[test]
    fn stages_locked_bytes_without_overwriting_an_existing_file() {
        let original = tempfile::tempdir().unwrap();
        let stage = tempfile::tempdir().unwrap();
        let file = original.path().join("runtime.dll");
        let target = stage.path().join("runtime.dll");
        fs::write(&file, b"reviewed runtime bytes").unwrap();
        let locked = hold_verified(
            &file,
            &waypoint_domain::sha256_hex(b"reviewed runtime bytes"),
        )
        .unwrap();
        let runtime = VerifiedRuntime {
            binary: original.path().join("llama-server.exe"),
            backend: NativeBackend::Vulkan,
            allocator: NativeAllocator::Default,
            version: String::new(),
            commit: String::new(),
            inventory_sha256: String::new(),
            files: vec![("runtime.dll".into(), locked)],
            _directories: Vec::new(),
        };
        assert!(runtime
            .copy_locked_files(stage.path(), &|| Err("Cancelled".into()))
            .is_err());
        assert!(!target.exists());
        runtime.copy_locked_files(stage.path(), &|| Ok(())).unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"reviewed runtime bytes");
        fs::write(&target, b"existing file").unwrap();
        assert!(runtime.copy_locked_files(stage.path(), &|| Ok(())).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"existing file");
    }

    #[test]
    fn reviewed_profile_uses_the_current_budget_within_its_measured_floor_and_cap() {
        let total = 64 * GIB;
        let near_limit = model_job_limit(23 * GIB - 1, total, true).unwrap_err();
        assert!(near_limit.contains("Free at least 1 MiB more."));
        assert_eq!(model_job_limit(23 * GIB, total, true).unwrap(), 17 * GIB);
        assert_eq!(
            model_job_limit(23 * GIB + GIB / 2, total, true).unwrap(),
            17 * GIB + GIB / 2
        );
        assert_eq!(model_job_limit(30 * GIB, total, true).unwrap(), 20 * GIB);
        assert!(model_job_limit(26 * GIB - 1, total, false).is_err());
        assert_eq!(model_job_limit(26 * GIB, total, false).unwrap(), 20 * GIB);
        assert!(model_job_limit(total + 1, total, true).is_err());
        assert!(model_job_limit(0, 0, true).is_err());
    }

    #[test]
    fn selects_the_vulkan_device_with_the_most_advertised_free_memory() {
        let listing = "Available devices:\n  Vulkan0: Small (8192 MiB, 8064 MiB free)\n  Vulkan1: Wide (16304 MiB, 15419 MiB free)\n  Vulkan2: Invalid (1024 MiB, 50000 MiB free)\n  Vulkan3: Busy (32768 MiB, 0 MiB free)";
        assert_eq!(
            largest_device(listing, &NativeBackend::Vulkan),
            Some(NativeDevice {
                id: "Vulkan1".into(),
                name: "Wide".into(),
                total_mib: 16304,
                free_mib: 15419,
            })
        );
        let busy = largest_device(
            "Vulkan3: Busy (32768 MiB, 0 MiB free)",
            &NativeBackend::Vulkan,
        )
        .unwrap();
        assert_eq!(busy.name, "Busy");
        assert_eq!(busy.free_mib, 0);
        assert_eq!(
            largest_device("Vulkan0: Unavailable", &NativeBackend::Vulkan),
            None
        );
    }
}
