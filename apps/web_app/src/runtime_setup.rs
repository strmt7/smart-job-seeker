//! Recover missing tools into immutable per-user versions; never install globally.
use serde_json::{json, Value};
#[cfg(any(windows, test))]
use std::io::Write;
use std::{
    io::Read,
    path::{Path, PathBuf},
    sync::Mutex,
    thread::{self, JoinHandle},
    time::Instant,
};

#[cfg(all(test, windows))]
#[path = "runtime_setup_qualification.rs"]
mod qualification;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tool {
    Browser,
    Office,
    LlamaCpp,
}
impl Tool {
    fn name(self) -> &'static str {
        match self {
            Self::Browser => "browser",
            Self::Office => "office",
            Self::LlamaCpp => "llama-cpp",
        }
    }
    fn relative(self) -> &'static str {
        match self {
            Self::Browser => "app/dependencies/chromium/chrome-headless-shell.exe",
            Self::Office => "app/program/soffice.com",
            Self::LlamaCpp => "app/dependencies/llama-cpp/llama-server.exe",
        }
    }
    fn parse(value: &str) -> Result<Self, String> {
        match value {
            "browser" => Ok(Self::Browser),
            "office" => Ok(Self::Office),
            "llama-cpp" => Ok(Self::LlamaCpp),
            _ => Err("Unknown runtime component".into()),
        }
    }
}

struct Task {
    id: String,
    phase: String,
    worker: JoinHandle<Result<Value, String>>,
}
static TASK: Mutex<Option<Task>> = Mutex::new(None);
static COMPLETED: Mutex<Option<(String, Value)>> = Mutex::new(None);
#[cfg(windows)]
static INSTALL: Mutex<()> = Mutex::new(());

fn checked_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}
fn checked_version(tool: Tool, id: &str) -> bool {
    checked_id(id)
        || (tool == Tool::Office && id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit()))
}
fn pointer(control: &Path, tool: Tool) -> PathBuf {
    control.join(format!("tool-{}.json", tool.name()))
}
fn validated_binary(root: &Path, tool: Tool) -> Option<PathBuf> {
    let mut bytes = Vec::new();
    let Ok(mut file) =
        std::fs::File::open(root.join("inventory.json")).map(|file| file.take(8 * 1024 * 1024 + 1))
    else {
        return None;
    };
    if file.read_to_end(&mut bytes).is_err() || bytes.len() > 8 * 1024 * 1024 {
        return None;
    }
    let value = serde_json::from_slice::<Value>(&bytes).ok()?;
    let files = value["files"].as_object()?;
    if value["tool"] != tool.name() || files.is_empty() || files.len() > 50000 {
        return None;
    }
    let preferred = tool.relative().trim_start_matches("app/");
    let legacy_office = "dependencies/libreoffice/program/soffice.com";
    let entry = if files.contains_key(preferred) {
        preferred
    } else if tool == Tool::Office && files.contains_key(legacy_office) {
        legacy_office
    } else {
        return None;
    };
    let app = root.join("app");
    let complete = files.iter().all(|(relative, digest)| {
        !relative.is_empty()
            && !relative
                .chars()
                .any(|c| c.is_control() || "\\:*?\"<>|".contains(c))
            && relative.split('/').all(|part| {
                !part.is_empty() && !matches!(part, "." | "..") && !part.ends_with(['.', ' '])
            })
            && digest
                .as_str()
                .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            && app.join(relative).is_file()
    });
    complete.then(|| app.join(entry))
}
fn managed_at(control: &Path, tool: Tool) -> Option<PathBuf> {
    let mut bytes = Vec::new();
    std::fs::File::open(pointer(control, tool))
        .ok()?
        .take(257)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > 256 {
        return None;
    }
    let value: Value = serde_json::from_slice(&bytes).ok()?;
    let id = value["id"].as_str()?;
    if !checked_version(tool, id) {
        return None;
    }
    let root = control.join("runtime-tools").join(id);
    validated_binary(&root, tool)
}
/// Returns the validated path to the app-private managed tool when available. Does not install it.
pub(crate) fn managed(tool: Tool) -> Option<PathBuf> {
    managed_at(&crate::storage_settings::control_dir().ok()?, tool)
}
#[cfg(windows)]
/// Returns the bundled native inference binary path when the expected file exists. This is not
/// model readiness proof.
pub(crate) fn bundled_llama_cpp() -> Option<PathBuf> {
    let app = std::env::current_exe().ok()?;
    let binary = app
        .parent()?
        .join(Tool::LlamaCpp.relative().trim_start_matches("app/"));
    binary.is_file().then_some(binary)
}
/// Returns the preferred available managed or discovered browser binary path, respecting the
/// explicit override. Does not launch it.
pub(crate) fn browser_path() -> Option<PathBuf> {
    if std::env::var_os("WAYPOINT_BROWSER").is_none() {
        if let Some(path) = managed(Tool::Browser) {
            return Some(path);
        }
    }
    waypoint_browser::cdp::BrowserProcess::discover_binaries()
        .into_iter()
        .next()
}
/// Launches the owned browser with the supplied allowed upload directories and visibility,
/// preferring the managed runtime when appropriate. May prepare missing private tools on Windows.
/// # Errors
/// Reports unavailable runtime, setup or browser initialization failure.
pub(crate) fn launch_browser(
    upload_dirs: Vec<PathBuf>,
    visible: bool,
) -> Result<waypoint_browser::CdpDriver, waypoint_applications::driver::DriverError> {
    #[cfg(debug_assertions)]
    crate::recovery_observation::BROWSER_LAUNCH.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if std::env::var_os("WAYPOINT_BROWSER").is_none() {
        if let Some(binary) = managed(Tool::Browser) {
            return waypoint_browser::CdpDriver::launch_with_binary(upload_dirs, visible, &binary);
        }
        #[cfg(windows)]
        if waypoint_browser::cdp::BrowserProcess::discover_binaries().is_empty() {
            let binary =
                ensure(Tool::Browser).map_err(waypoint_applications::driver::DriverError)?;
            return waypoint_browser::CdpDriver::launch_with_binary(upload_dirs, visible, &binary);
        }
    }
    waypoint_browser::CdpDriver::launch_with_mode(upload_dirs, visible)
}
#[cfg(any(windows, test))]
fn activate(control: &Path, tool: Tool, id: &str) -> Result<(), String> {
    if !checked_version(tool, id)
        || validated_binary(&control.join("runtime-tools").join(id), tool).is_none()
    {
        return Err("Cannot activate an incomplete runtime".into());
    }
    let mut file = tempfile::NamedTempFile::new_in(control).map_err(|e| e.to_string())?;
    write!(file, "{}", json!({"id":id}))
        .and_then(|_| file.flush())
        .map_err(|e| e.to_string())?;
    file.persist(pointer(control, tool))
        .map_err(|e| format!("Cannot activate runtime: {e}"))?;
    Ok(())
}

#[cfg(windows)]
/// Samples current host memory and checks the existing setup-admission threshold. Does not reserve
/// memory or start setup.
/// # Errors
/// Reports unavailable/invalid sample or insufficient available memory.
pub(crate) fn check_setup_memory() -> Result<(), String> {
    let mut system = sysinfo::System::new()
        .map_err(|_| "System memory could not be sampled; tool setup paused")?;
    system.refresh_memory();
    setup_memory_gate(system.available_memory(), system.total_memory())
}
#[cfg(any(windows, test))]
fn setup_memory_gate(available: u64, total: u64) -> Result<(), String> {
    if crate::runtime_memory::headroom(available, total).is_err()
        || available < 3 * 1024 * 1024 * 1024
    {
        return Err("Tool setup needs at least 3 GiB of available RAM and 10% of system memory free. Existing tools were left unchanged.".into());
    }
    Ok(())
}
#[cfg(windows)]
/// Prepares the app-private PDF interpreter needed by runtime setup.
/// `control` identifies the private tool directory. A verified installed
/// interpreter can be reused without a download.
fn private_python(control: &Path) -> Result<PathBuf, String> {
    crate::runtime_start::check_shutting_down()?;
    check_setup_memory()?;
    crate::pdf_setup::prepare_private(control, &crate::random_id()?, false)
}

#[cfg(windows)]
fn install(control: &Path, tool: Tool, python: &Path) -> Result<Value, String> {
    crate::runtime_start::check_shutting_down()?;
    check_setup_memory()?;
    let root = control.join("runtime-tools");
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    // Retain failed stages for diagnosis, including when worker exit could not
    // be verified. Each repair uses a fresh directory and publishes separately.
    let stage = tempfile::Builder::new()
        .prefix(".setup-")
        .tempdir_in(&root)
        .map_err(|e| e.to_string())?
        .keep();
    let outcome = (|| {
        let sources = [
            (
                "apps/web_app/scripts/package-windows.py",
                include_bytes!("../scripts/package-windows.py").as_slice(),
            ),
            (
                "apps/web_app/scripts/runtime-setup.py",
                include_bytes!("../scripts/runtime-setup.py").as_slice(),
            ),
            (
                "apps/web_app/scripts/office_msi.py",
                include_bytes!("../scripts/office_msi.py").as_slice(),
            ),
            (
                "apps/web_app/scripts/provision-vcrt.ps1",
                include_bytes!("../scripts/provision-vcrt.ps1").as_slice(),
            ),
            (
                "apps/web_app/windows-runtime-artifacts.json",
                include_bytes!("../windows-runtime-artifacts.json").as_slice(),
            ),
            (
                "docs/MSVC_RUNTIME_LICENSE.docx",
                include_bytes!("../../../docs/MSVC_RUNTIME_LICENSE.docx").as_slice(),
            ),
            (
                "docs/LLAMA_CPP_LICENSE.txt",
                include_bytes!("../../../docs/LLAMA_CPP_LICENSE.txt").as_slice(),
            ),
        ];
        for (relative, data) in sources {
            let dest = stage.join(relative);
            std::fs::create_dir_all(dest.parent().ok_or("Invalid private tool path")?)
                .map_err(|e| e.to_string())?;
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(dest)
                .map_err(|e| e.to_string())?;
            file.write_all(data).map_err(|e| e.to_string())?;
        }
        std::fs::create_dir(stage.join("target")).map_err(|e| e.to_string())?;
        let mut cmd = crate::pdf_extract::python_worker_command(python);
        cmd.arg(stage.join("apps/web_app/scripts/runtime-setup.py"))
            .arg(tool.name());
        let result = crate::pdf_job::run_setup(&cmd, 768 * 1024 * 1024, 1200, 0)?;
        let mut bytes = Vec::new();
        std::fs::File::open(stage.join("result.json"))
            .map_err(|e| format!("Runtime setup produced no report: {e}"))?
            .take(8193)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > 8192 {
            return Err("Runtime setup report is too large".into());
        }
        let report: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if !result.success || report["ok"] != true {
            return Err(report["error"]
                .as_str()
                .unwrap_or("Runtime setup failed")
                .to_string());
        }
        crate::runtime_start::check_shutting_down()?;
        let mut id = crate::random_id()?;
        if tool == Tool::Office {
            id.truncate(16);
        }
        std::fs::rename(stage.join("output"), root.join(&id))
            .map_err(|e| format!("Cannot publish runtime: {e}"))?;
        activate(control, tool, &id)?;
        Ok(
            json!({"tool":tool.name(),"path":root.join(id).join(tool.relative()).display().to_string(),"details":report["result"]}),
        )
    })();
    match outcome {
        Ok(value) => {
            if let Err(error) = std::fs::remove_dir_all(&stage) {
                return Ok(
                    json!({"runtime":value,"cleanup_warning":format!("Runtime activated; setup files remain at {}: {error}",stage.display())}),
                );
            }
            Ok(value)
        }
        Err(error) => Err(format!(
            "{error}. Previous runtimes were preserved. Diagnostic setup files: {}",
            stage.display()
        )),
    }
}

#[cfg(windows)]
/// Returns an available qualified tool path, preparing the app-private runtime when needed on the
/// supported path. Ordinary tests never install missing tools implicitly.
/// # Errors
/// Reports unavailable runtime, overlapping setup, installation or qualification failure.
pub(crate) fn ensure(tool: Tool) -> Result<PathBuf, String> {
    let installed = match tool {
        Tool::LlamaCpp => crate::llama_cpp_runtime::verified_runtime()
            .ok()
            .map(|runtime| runtime.binary),
        _ => managed(tool),
    };
    if let Some(path) = installed {
        return Ok(path);
    }
    #[cfg(test)]
    {
        Err("Missing tools are never downloaded implicitly in ordinary tests; use the explicit private-runtime qualification".into())
    }
    #[cfg(not(test))]
    {
        let _guard = INSTALL
            .try_lock()
            .map_err(|_| "Tool setup is already running; check Settings > Local tools and setup")?;
        let control = crate::storage_settings::control_dir()?;
        std::fs::create_dir_all(&control).map_err(|e| e.to_string())?;
        let python = private_python(&control)?;
        install(&control, tool, &python)?;
        managed_at(&control, tool).ok_or_else(|| "Installed runtime is not available".into())
    }
}
#[cfg(windows)]
/// Prepares or reuses the private PDF interpreter required for supported Windows setup. Ordinary
/// tests refuse implicit installation.
/// # Errors
/// Reports overlapping setup or interpreter preparation failure.
pub(crate) fn ensure_pdf_tools() -> Result<PathBuf, String> {
    #[cfg(test)]
    {
        Err("Implicit PDF downloads are disabled in ordinary tests".into())
    }
    #[cfg(not(test))]
    {
        let _guard = INSTALL
            .try_lock()
            .map_err(|_| "Tool setup is already running; check Settings > Local tools and setup")?;
        let control = crate::storage_settings::control_dir()?;
        std::fs::create_dir_all(&control).map_err(|e| e.to_string())?;
        private_python(&control)
    }
}

#[cfg(windows)]
fn available(tool: Tool) -> bool {
    match tool {
        Tool::Browser => {
            managed(tool).is_some()
                || !waypoint_browser::cdp::BrowserProcess::discover_binaries().is_empty()
        }
        Tool::Office => managed(tool).is_some() || crate::document_convert::office_path().is_some(),
        Tool::LlamaCpp => crate::llama_cpp_runtime::verified_runtime().is_ok(),
    }
}
/// Returns the registered setup task identity, or None when no task is retained.
/// # Errors
/// Reports unavailable task state.
pub fn active() -> Result<Option<String>, String> {
    Ok(TASK
        .lock()
        .map_err(|_| "Tool setup unavailable")?
        .as_ref()
        .map(|task| task.id.clone()))
}
fn setup_tools(choice: &str, strata: bool) -> Result<Vec<Tool>, String> {
    if choice == "missing" {
        let mut tools = vec![Tool::Browser, Tool::Office];
        if !strata {
            tools.push(Tool::LlamaCpp);
        }
        return Ok(tools);
    }
    let tool = Tool::parse(choice)?;
    if strata && tool == Tool::LlamaCpp {
        return Err("Manage the active model in Strata.".into());
    }
    Ok(vec![tool])
}

/// Registers and starts private runtime setup for the supplied tool choice, or the missing-tools
/// selection. Does not wait for installation.
/// # Errors
/// Rejects invalid choice, shutdown, busy state or worker startup failure.
pub fn start(id: String, choice: &str) -> Result<(), String> {
    crate::runtime_start::check_shutting_down()?;
    if !checked_id(&id) {
        return Err("Invalid tool setup identity".into());
    }
    // Broken inference configuration must neither enable legacy downloads
    // nor prevent repair of unrelated browser and document tools.
    let tools = setup_tools(
        choice,
        crate::strata_profile::selected(None).unwrap_or(true),
    )?;
    let missing_only = choice == "missing";
    let mut task = TASK.lock().map_err(|_| "Tool setup unavailable")?;
    if task.is_some() {
        return Err("Tool setup is running or awaiting its result".into());
    }
    let worker_id = id.clone();
    let worker = thread::Builder::new()
        .name("smart-jobseeker-tool-setup".into())
        .spawn(move || setup(&worker_id, tools, missing_only))
        .map_err(|e| format!("Could not start tool setup: {e}"))?;
    *task = Some(Task {
        id,
        phase: "Checking private runtimes".into(),
        worker,
    });
    Ok(())
}

/// Takes the registered setup task and waits for its worker within the supplied deadline, if
/// present.
/// # Errors
/// Reports unavailable state or unconfirmed/failed worker exit.
pub(crate) fn shutdown(deadline: Instant) -> Result<(), String> {
    let task = TASK.lock().map_err(|_| "Tool setup unavailable")?.take();
    task.map_or(Ok(()), |task| {
        crate::runtime_start::join_worker(task.worker, deadline, "Tool setup")
    })
}

#[cfg(windows)]
fn setup(id: &str, tools: Vec<Tool>, missing_only: bool) -> Result<Value, String> {
    let _guard = INSTALL
        .try_lock()
        .map_err(|_| "Another automatic tool setup is running")?;
    let control = crate::storage_settings::control_dir()?;
    std::fs::create_dir_all(&control).map_err(|e| e.to_string())?;
    let mut results = Vec::new();
    let python = private_python(&control)?;
    results.push(json!({"tool":"pdf","path":python.display().to_string()}));
    for tool in tools {
        crate::runtime_start::check_shutting_down()?;
        if missing_only && available(tool) {
            results.push(json!({"tool":tool.name(),"already_available":true}));
            continue;
        }
        if let Ok(mut task) = TASK.lock() {
            if let Some(task) = task.as_mut().filter(|task| task.id == id) {
                task.phase = format!(
                    "Installing {} privately; large downloads can take several minutes",
                    tool.name()
                );
            }
        }
        results.push(install(&control, tool, &python)?);
    }
    Ok(json!({"components":results}))
}
#[cfg(not(windows))]
fn setup(_id: &str, _tools: Vec<Tool>, _missing_only: bool) -> Result<Value, String> {
    Err("Automatic runtime setup supports Windows x64 only".into())
}
/// Returns the exact setup task’s running phase or retained completion. Joins the finished worker
/// and caches its terminal result.
/// # Errors
/// Reports unknown task or unavailable task/result state.
pub fn poll(id: &str) -> Result<Value, String> {
    let mut tasks = TASK.lock().map_err(|_| "Tool setup unavailable")?;
    let mut completed = COMPLETED.lock().map_err(|_| "Tool setup unavailable")?;
    let Some(task) = tasks.as_ref().filter(|task| task.id == id) else {
        return completed
            .as_ref()
            .filter(|(key, _)| key == id)
            .map(|(_, value)| value.clone())
            .ok_or_else(|| "Tool setup not found".into());
    };
    if !task.worker.is_finished() {
        return Ok(json!({"status":"running","phase":task.phase}));
    }
    let result = tasks
        .take()
        .ok_or("Tool setup not found")?
        .worker
        .join()
        .unwrap_or_else(|_| Err("Tool setup stopped unexpectedly".into()));
    let value = match result {
        Ok(result) => json!({"status":"complete","result":result}),
        Err(error) => json!({"status":"failed","error":error}),
    };
    *completed = Some((id.to_string(), value.clone()));
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn memory_pressure_and_invalid_samples_never_start_setup() {
        let gib = 1024 * 1024 * 1024;
        assert!(setup_memory_gate(3 * gib, 16 * gib).is_ok());
        assert!(setup_memory_gate(8 * gib, 80 * gib).is_ok());
        for (available, total) in [
            (3 * gib - 1, 16 * gib),
            (8 * gib - 1, 80 * gib),
            (0, 0),
            (5 * gib, 4 * gib),
        ] {
            assert!(setup_memory_gate(available, total).is_err());
        }
    }
    #[test]
    fn pointer_refuses_traversal_oversize_missing_and_wrong_component() {
        let dir = tempfile::tempdir().unwrap();
        let control = dir.path();
        for id in ["../outside", "", &"f".repeat(33), &"z".repeat(32)] {
            std::fs::write(
                pointer(control, Tool::Browser),
                json!({"id":id}).to_string(),
            )
            .unwrap();
            assert!(managed_at(control, Tool::Browser).is_none());
        }
        std::fs::write(pointer(control, Tool::Browser), " ".repeat(300)).unwrap();
        assert!(managed_at(control, Tool::Browser).is_none());
        assert!(activate(control, Tool::Browser, &"a".repeat(32)).is_err());
    }
    #[test]
    fn failed_activation_preserves_previous_pointer_and_other_components() {
        let dir = tempfile::tempdir().unwrap();
        let control = dir.path();
        for (id, relative) in [
            (
                "b".repeat(32),
                "dependencies/libreoffice/program/soffice.com",
            ),
            ("d".repeat(16), "program/soffice.com"),
        ] {
            let root = control.join("runtime-tools").join(&id);
            let binary = root.join("app").join(relative);
            std::fs::create_dir_all(binary.parent().unwrap()).unwrap();
            std::fs::write(&binary, b"fictional").unwrap();
            std::fs::write(
                root.join("inventory.json"),
                json!({"tool":"office","files":{(relative):"a".repeat(64)}}).to_string(),
            )
            .unwrap();
            activate(control, Tool::Office, &id).unwrap();
            assert!(activate(control, Tool::Office, &"c".repeat(32)).is_err());
            assert_eq!(
                managed_at(control, Tool::Office).as_deref(),
                Some(binary.as_path())
            );
            std::fs::remove_file(binary).unwrap();
            assert!(managed_at(control, Tool::Office).is_none());
        }
        assert!(managed_at(control, Tool::Browser).is_none());
    }
    #[test]
    fn setup_respects_external_model_ownership() {
        assert_eq!(
            setup_tools("missing", true).unwrap(),
            [Tool::Browser, Tool::Office]
        );
        assert_eq!(setup_tools("office", true).unwrap(), [Tool::Office]);
        assert_eq!(setup_tools("browser", true).unwrap(), [Tool::Browser]);
        assert!(setup_tools("llama-cpp", true).is_err());
        assert_eq!(
            setup_tools("missing", false).unwrap(),
            [Tool::Browser, Tool::Office, Tool::LlamaCpp]
        );
        assert_eq!(setup_tools("llama-cpp", false).unwrap(), [Tool::LlamaCpp]);
    }

    #[test]
    fn setup_rejects_unknown_choices_before_starting() {
        assert!(start("d".repeat(32), "../office").is_err());
        assert!(start("bad".into(), "missing").is_err());
    }

    #[test]
    fn completed_results_are_repeatable_and_foreign_ids_do_not_consume_them() {
        let id = "e".repeat(32);
        *TASK.lock().unwrap() = Some(Task {
            id: id.clone(),
            phase: "Check".into(),
            worker: thread::spawn(|| Ok(json!({"components":[]}))),
        });
        assert!(poll(&"f".repeat(32)).is_err());
        let deadline = Instant::now() + std::time::Duration::from_secs(5);
        let value = loop {
            let value = poll(&id).unwrap();
            if value["status"] != "running" {
                break value;
            }
            assert!(Instant::now() < deadline);
            thread::sleep(std::time::Duration::from_millis(5));
        };
        assert_eq!(value["status"], "complete");
        assert_eq!(poll(&id).unwrap(), value);
        assert!(active().unwrap().is_none());
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "explicit pinned downloads into a temporary private control folder; headless browser smoke"]
    fn private_runtime_setup_downloads_activates_and_runs_a_browser() {
        let control = tempfile::Builder::new()
            .prefix("runtime-repair-")
            .tempdir_in(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"))
            .unwrap()
            .keep();
        println!("Private runtime setup evidence: {}", control.display());
        let python = private_python(&control).unwrap();
        let result = install(&control, Tool::Browser, &python).unwrap();
        let binary = managed_at(&control, Tool::Browser).unwrap();
        let mut driver =
            waypoint_browser::CdpDriver::launch_with_binary(vec![], false, &binary).unwrap();
        use waypoint_applications::driver::BrowserDriver;
        let fixture = control.join("fictional.html");
        std::fs::write(&fixture,"<!doctype html><title>Fictional setup check</title><label>Name<input name='name'></label>").unwrap();
        let schema = driver
            .open(url::Url::from_file_path(&fixture).unwrap().as_str())
            .unwrap();
        assert_eq!(schema.schema.fields.len(), 1);
        assert!(!driver.screenshot_base64().unwrap().is_empty());
        drop(driver);
        std::fs::write(control.join("qualification.private.json"),json!({"complete":true,"scope":"temporary private runtime and fictional read-only browser fixture","result":result,"sources":{"setup":waypoint_domain::sha256_hex(include_str!("runtime_setup.rs").as_bytes()),"worker":waypoint_domain::sha256_hex(include_str!("../scripts/runtime-setup.py").as_bytes()),"packager":waypoint_domain::sha256_hex(include_str!("../scripts/package-windows.py").as_bytes()),"catalog":waypoint_domain::sha256_hex(include_str!("../windows-runtime-artifacts.json").as_bytes())}}).to_string()).unwrap();
    }
}
