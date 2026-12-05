//! Provision the reviewed GGUF pair from a pinned download or selected files.
use processkit::{
    prelude::StreamExt, Command, OutputBufferPolicy, ProcessGroup, ProcessGroupOptions, Stdin,
    StdioMode,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    io::ErrorKind,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Artifact {
    pub(crate) name: String,
    pub(crate) size: u64,
    pub(crate) sha256: String,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Catalogue {
    schema: u32,
    repository: String,
    revision: String,
    license: String,
    pub(crate) weights: Artifact,
    pub(crate) projector: Artifact,
}

/// Returns the embedded native model catalogue after checking supported schema and revision shape.
///
/// # Errors
/// Reports malformed or unsupported catalogue.
pub(crate) fn catalogue() -> Result<Catalogue, String> {
    let catalogue: Catalogue = serde_json::from_str(include_str!("../native-model.json"))
        .map_err(|_| "The native model catalogue is invalid")?;
    if catalogue.schema != 1
        || catalogue.revision.len() != 40
        || !catalogue
            .revision
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
    {
        return Err("The native model catalogue is unsupported".into());
    }
    Ok(catalogue)
}

fn root() -> Result<PathBuf, String> {
    Ok(crate::storage_settings::control_dir()?.join("native-models"))
}

/// Returns the installed model directory for the supplied catalogue when its retained receipt
/// matches. Missing directory returns None; receipt matching is not a new native model
/// qualification.
///
/// # Errors
/// Reports invalid or changed cache, unavailable or mismatched installation receipt.
pub(crate) fn installed(catalogue: &Catalogue) -> Result<Option<PathBuf>, String> {
    let root = root()?;
    let path = root.join(&catalogue.revision);
    match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("The native model folder could not be checked".into()),
        Ok(meta) if !meta.is_dir() || crate::recorded_preview::linked(&meta) => {
            return Err("The native model folder changed".into());
        }
        Ok(_) => {}
    }
    let root = crate::llama_cpp_runtime::canonical_local_dir(&root)?;
    let path = crate::llama_cpp_runtime::canonical_local_dir(&path)?;
    if path.parent() != Some(root.as_path()) {
        return Err("The native model escaped its private cache".into());
    }
    let receipt = crate::recorded_preview::read(&path.join("catalogue.json"), 4096)
        .map_err(|_| "The native installation receipt is missing or invalid")?;
    let receipt: Catalogue = serde_json::from_slice(&receipt)
        .map_err(|_| "The native installation receipt is invalid")?;
    if &receipt != catalogue {
        return Err("The installed GGUF pair differs from the reviewed catalogue".into());
    }
    Ok(Some(path))
}

const PAUSED: &str = "Native model installation paused. Start it again to resume.";

fn cancelled(stop: &AtomicBool) -> bool {
    stop.load(Ordering::Acquire) || crate::runtime_start::check_shutting_down().is_err()
}

/// Executes the owned native model installation task with the supplied cancellation flag and
/// optional local file pair. Returns its installation result.
///
/// # Errors
/// Reports cancellation, insufficient setup resources, unavailable artifacts, installer or cleanup
/// failure.
pub(crate) fn run(
    id: &str,
    stop: &AtomicBool,
    source: Option<crate::model_install::LocalPair>,
) -> Result<Value, String> {
    if cancelled(stop) {
        return Err(PAUSED.into());
    }
    crate::runtime_setup::check_setup_memory()?;
    let catalogue = catalogue()?;
    let root = root()?;
    fs::create_dir_all(&root).map_err(|_| "Cannot create the private native model cache")?;
    let root = crate::llama_cpp_runtime::canonical_local_dir(&root)?;
    let python = crate::pdf_extract::configured_python()
        .filter(|path| path.is_absolute())
        .map(Ok)
        .unwrap_or_else(crate::runtime_setup::ensure_pdf_tools)?;
    if cancelled(stop) {
        return Err(PAUSED.into());
    }
    let worker = tempfile::Builder::new()
        .prefix("smart-jobseeker-gguf-setup-")
        .tempdir()
        .map_err(|_| "Cannot create a private model installer directory")?;
    let script = worker.path().join("native_model_download.py");
    for (name, body) in [
        (
            &script,
            include_bytes!("native_model_download.py").as_slice(),
        ),
        (
            &worker.path().join("local_model_worker.py"),
            include_bytes!("local_model_worker.py").as_slice(),
        ),
    ] {
        fs::write(name, body).map_err(|_| "Cannot stage the model installer")?;
    }
    let total = catalogue.weights.size + catalogue.projector.size;
    let input =
        serde_json::to_vec(&json!({"catalogue":catalogue,"directory":root,"source":source}))
            .map_err(|_| "Cannot prepare the model installer request")?;
    let mut command = Command::new(python)
        .args(["-I", "-B"])
        .arg(&script)
        .current_dir(worker.path())
        .env_clear()
        .stdin(Stdin::from_bytes(input))
        .stderr(StdioMode::Null)
        .create_no_window()
        // Allow the worker to finish checking the download at its own deadline.
        .timeout(Duration::from_secs(8 * 60 * 60 + 60))
        .output_buffer(OutputBufferPolicy::fail_loud(usize::MAX).with_max_bytes(64 * 1024));
    for key in ["SystemRoot", "WINDIR"] {
        if let Some(value) = std::env::var_os(key) {
            command = command.env(key, value);
        }
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    let result = runtime.block_on(async {
        if cancelled(stop) {
            return Err(PAUSED.into());
        }
        let group = ProcessGroup::with_options(
            ProcessGroupOptions::default().max_memory(512 * 1024 * 1024),
        )
        .map_err(|error| error.to_string())?;
        let mut process = group
            .start(&command)
            .await
            .map_err(|error| error.to_string())?;
        let messages = async {
            let mut lines = process.stdout_lines().map_err(|error| error.to_string())?;
            let mut terminal = None;
            loop {
                if cancelled(stop) {
                    return Err(PAUSED.to_owned());
                }
                let line = tokio::select! {
                    line = lines.next() => line,
                    _ = tokio::time::sleep(Duration::from_millis(250)) => continue,
                };
                let Some(line) = line else { break };
                if line.len() > 4096 || terminal.is_some() {
                    return Err("The model installer returned an unexpected message".into());
                }
                let value: Value = serde_json::from_str(&line)
                    .map_err(|_| "The model installer returned an invalid message")?;
                if value["ok"].is_boolean() {
                    terminal = Some(value);
                    continue;
                }
                let phase = match value["phase"].as_str() {
                    Some("downloading") => "Downloading native model files",
                    Some("copying") => "Copying existing Qwen files",
                    Some("verifying") => "Verifying native model files",
                    _ => return Err("The model installer reported an invalid phase".into()),
                };
                let completed = value["completed"]
                    .as_u64()
                    .filter(|completed| *completed <= total)
                    .ok_or("The model installer reported invalid progress")?;
                if value["total"].as_u64() != Some(total) {
                    return Err("The model installer reported an unexpected download size".into());
                }
                crate::model_install::progress(id, phase, Some(completed), Some(total));
            }
            terminal.ok_or_else(|| "The model installer ended without a receipt".into())
        }
        .await;
        if messages.is_err() {
            group
                .kill_all()
                .map_err(|error| format!("Cannot stop the native model installer: {error}"))?;
        }
        let outcome = tokio::time::timeout(Duration::from_secs(5), process.wait())
            .await
            .map_err(|_| "Native model installer exit was not confirmed")?;
        group
            .kill_all()
            .map_err(|error| format!("Cannot stop model installer descendants: {error}"))?;
        crate::owned_runtime::wait_until_drained(&group)?;
        let reply = messages?;
        let outcome = outcome.map_err(|error| error.to_string())?;
        if reply["ok"] != true || outcome.code() != Some(0) {
            return Err(reply["error"]
                .as_str()
                .unwrap_or("Native model installation failed")
                .to_owned());
        }
        let existed = reply["already_installed"]
            .as_bool()
            .ok_or("Native model installation receipt is incomplete")?;
        if installed(&catalogue)?.is_none() {
            return Err("The verified native model pair was not published".into());
        }
        Ok(
            json!({"engine":"llama.cpp","model":"Qwen3.8 27B","already_installed":existed,
            "verified":true,"bytes":total,"revision":catalogue.revision,
            "source":if source.is_some() { "local_cache" } else { "download" }}),
        )
    });
    let cleanup = worker
        .close()
        .map_err(|_| "The private model installer directory could not be removed");
    match (result, cleanup) {
        (Ok(value), Ok(())) => Ok(value),
        (Ok(_), Err(error)) => Err(error.into()),
        (Err(error), Ok(())) => Err(error),
        (Err(error), Err(cleanup)) => Err(format!("{error} {cleanup}")),
    }
}
