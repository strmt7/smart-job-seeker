//! Control the app's native model checks and the retained comparison runtime.
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use waypoint_workspace::Workspace;

use crate::model_preferences::{self, NativeCandidate, NativeChoice, NativeSelection};

struct Outcome {
    receipt: Value,
    activation: Option<(u64, NativeChoice)>,
}

struct Task {
    id: String,
    worker: JoinHandle<Result<Outcome, String>>,
    stop: Option<Arc<AtomicBool>>,
}
static TASK: Mutex<Option<Task>> = Mutex::new(None);
static COMPLETED: Mutex<Option<(String, Value)>> = Mutex::new(None);

#[cfg(any(windows, test))]
fn candidates(
    executable: Option<&std::path::Path>,
    local: Option<&std::path::Path>,
    program_files: Option<&std::path::Path>,
    path: Option<&std::ffi::OsStr>,
) -> Vec<std::path::PathBuf> {
    let mut items = Vec::new();
    if let Some(parent) = executable.and_then(std::path::Path::parent) {
        items.push(parent.join("dependencies/ollama/ollama.exe"));
    }
    if let Some(local) = local {
        items.push(local.join("Programs/Ollama/ollama.exe"));
    }
    if let Some(program_files) = program_files {
        items.push(program_files.join("Ollama/ollama.exe"));
    }
    if let Some(path) = path {
        items.extend(
            std::env::split_paths(path)
                .filter(|part| part.is_absolute())
                .map(|part| part.join("ollama.exe")),
        );
    }
    items
}

#[cfg(windows)]
fn runtime_ready(addr: std::net::SocketAddr) -> bool {
    waypoint_inference::ollama::http_request(addr, "GET", "/api/version", None, 1000)
        .ok()
        .is_some_and(|(status, bytes)| {
            status == 200
                && serde_json::from_slice::<Value>(&bytes)
                    .ok()
                    .is_some_and(|body| {
                        body["version"]
                            .as_str()
                            .is_some_and(|value| !value.is_empty() && value.len() <= 100)
                    })
        })
}

#[cfg(windows)]
fn classify_port(addr: std::net::SocketAddr) -> Result<bool, String> {
    if runtime_ready(addr) {
        return Ok(true);
    }
    if std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(500)).is_ok() {
        return Err(
            "The local runtime port is occupied by an unrecognized service; it was left unchanged"
                .into(),
        );
    }
    Ok(false)
}

#[cfg(windows)]
pub(crate) fn runtime_command(
    binary: &std::path::Path,
    addr: std::net::SocketAddr,
) -> processkit::Command {
    use processkit::{Command, Stdin, StdioMode};
    Command::new(binary)
        .arg("serve")
        .env("OLLAMA_HOST", addr.to_string())
        .env("OLLAMA_MAX_LOADED_MODELS", "1")
        .env("OLLAMA_NUM_PARALLEL", "1")
        .env("OLLAMA_NO_CLOUD", "1")
        .stdin(Stdin::empty())
        .stdout(StdioMode::Null)
        .stderr(StdioMode::Null)
        .create_no_window()
}

#[cfg(windows)]
static OWNED: Mutex<Option<crate::owned_runtime::OwnedRuntime>> = Mutex::new(None);
static SHUTTING_DOWN: AtomicBool = AtomicBool::new(false);

pub(crate) fn check_shutting_down() -> Result<(), String> {
    if SHUTTING_DOWN.load(Ordering::Acquire) {
        return Err("Smart Jobseeker is closing".into());
    }
    Ok(())
}

pub(crate) fn request_shutdown() {
    SHUTTING_DOWN.store(true, Ordering::Release);
}

pub(crate) fn shutdown() -> Result<(), String> {
    request_shutdown();
    let task = TASK
        .lock()
        .map_err(|_| "Runtime startup unavailable")?
        .take();
    let mut result = Ok(());
    if let Some(task) = task {
        // Allow native process exit, Job drain and the final ownership probes.
        let deadline = Instant::now() + Duration::from_secs(20);
        while !task.worker.is_finished() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
        if task.worker.is_finished() {
            match task.worker.join() {
                Ok(Ok(_)) => {}
                Ok(Err(error)) => eprintln!("Runtime check ended during shutdown: {error}"),
                Err(_) => result = Err("Runtime startup worker stopped unexpectedly".into()),
            }
        } else {
            result = Err("Runtime startup worker exit was not confirmed".into());
        }
    }
    #[cfg(windows)]
    if let Some(mut owner) = OWNED
        .lock()
        .map_err(|_| "Runtime ownership is unavailable")?
        .take()
    {
        if let Err(error) = owner.stop() {
            return Err(match result {
                Ok(()) => error,
                Err(prior) => format!("{prior}. {error}"),
            });
        }
    }
    result
}

#[cfg(windows)]
fn wait_for_runtime(
    addr: std::net::SocketAddr,
    child: &crate::owned_runtime::OwnedRuntime,
) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        check_shutting_down()?;
        if !child.running()? {
            return Err("The local runtime exited before it became available".into());
        }
        if runtime_ready(addr) && child.running()? {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Err("Runtime startup was not confirmed; its owned process will be stopped".into())
}

#[cfg(windows)]
fn run() -> Result<Value, String> {
    let addr = "127.0.0.1:11434"
        .parse()
        .map_err(|_| "Invalid local runtime address")?;
    if classify_port(addr)? {
        return Ok(json!({"already_running":true}));
    }
    let binary = installed_binary()
        .map(Ok)
        .unwrap_or_else(|| crate::runtime_setup::ensure(crate::runtime_setup::Tool::Ollama))?;
    if SHUTTING_DOWN.load(std::sync::atomic::Ordering::Acquire) {
        return Err("The application is shutting down".into());
    }
    let mut system = sysinfo::System::new().map_err(|_| "Cannot sample runtime memory")?;
    system.refresh_memory();
    let memory =
        crate::owned_runtime::memory_budget(system.available_memory(), system.total_memory())?;
    let mut child =
        crate::owned_runtime::OwnedRuntime::spawn(runtime_command(&binary, addr), memory)?;
    if let Err(error) = wait_for_runtime(addr, &child) {
        return match child.stop() {
            Ok(()) => Err(error),
            Err(cleanup) => Err(format!("{error}; runtime cleanup failed: {cleanup}")),
        };
    }
    let identity = child.identity();
    let result = json!({"already_running":false,"owned_by_app":true,"pid":identity.pid(),"creation_token":identity.start_time(),"executable":identity.exe_name(),"parent_pid":identity.ppid(),"process_memory_limit":memory});
    let mut owner = OWNED
        .lock()
        .map_err(|_| "Runtime ownership is unavailable")?;
    if SHUTTING_DOWN.load(std::sync::atomic::Ordering::Acquire) {
        child.stop()?;
        return Err("The application stopped during runtime startup".into());
    }
    if let Some(mut previous) = owner.take() {
        previous.stop()?;
    }
    *owner = Some(child);
    Ok(result)
}
#[cfg(windows)]
pub(crate) fn installed_binary() -> Option<std::path::PathBuf> {
    if let Some(path) = crate::runtime_setup::managed(crate::runtime_setup::Tool::Ollama) {
        return Some(path);
    }
    let executable = std::env::current_exe().ok();
    let local = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);
    let program = std::env::var_os("ProgramFiles").map(std::path::PathBuf::from);
    let path = std::env::var_os("PATH");
    candidates(
        executable.as_deref(),
        local.as_deref(),
        program.as_deref(),
        path.as_deref(),
    )
    .into_iter()
    .find(|candidate| candidate.is_absolute() && candidate.is_file())
}
#[cfg(windows)]
pub(crate) fn available() -> bool {
    installed_binary().is_some()
        || runtime_ready(std::net::SocketAddr::from(([127, 0, 0, 1], 11434)))
}
#[cfg(not(windows))]
fn run() -> Result<Value, String> {
    Err("Starting the local runtime is supported on Windows only".into())
}

/// Model installation is an explicit user action and reuses the same private
/// dependency provisioning and app-owned runtime lifecycle as the Start button.
pub(crate) fn ensure_started() -> Result<(), String> {
    run().map(|_| ())
}

pub(crate) enum Action {
    StartInstalled,
    CheckNative(Option<NativeSelection>),
    SelectNative {
        revision: u64,
        candidate: NativeCandidate,
    },
}

impl Action {
    pub(crate) fn select(ws: &Workspace, value: &Value) -> Result<Self, String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Request {
            revision: u64,
            candidate: NativeCandidate,
        }
        if !cfg!(all(windows, target_arch = "x86_64")) {
            return Err("Native model selection is available on Windows x64".into());
        }
        let request: Request = serde_json::from_value(value.clone())
            .map_err(|_| "Enter a name, two local GGUF files and a context size")?;
        request.candidate.validate()?;
        if model_preferences::native_preferences(ws)?.0 != request.revision {
            return Err("Native model settings changed. Refresh before checking the pair".into());
        }
        Ok(Self::SelectNative {
            revision: request.revision,
            candidate: request.candidate,
        })
    }

    fn run(self, stop: Option<Arc<AtomicBool>>) -> Result<Outcome, String> {
        let receipt = match self {
            Action::StartInstalled => run()?,
            Action::CheckNative(choice) => {
                #[cfg(windows)]
                {
                    crate::llama_cpp_runtime::check(choice)?
                }
                #[cfg(not(windows))]
                {
                    let _ = choice;
                    return Err(
                        "The private llama.cpp runtime check is available on Windows".into(),
                    );
                }
            }
            Action::SelectNative {
                revision,
                candidate,
            } => {
                #[cfg(windows)]
                {
                    let stop = stop.ok_or("Native selection lost its task control")?;
                    let check = Arc::new(move || {
                        if stop.load(Ordering::Acquire) {
                            Err("Native model check stopped".into())
                        } else {
                            Ok(())
                        }
                    });
                    let (choice, receipt) = crate::llama_cpp_runtime::qualify(candidate, check)?;
                    return Ok(Outcome {
                        receipt,
                        activation: Some((revision, choice)),
                    });
                }
                #[cfg(not(windows))]
                {
                    let _ = (revision, candidate, stop);
                    return Err("Native model selection is available on Windows x64".into());
                }
            }
        };
        Ok(Outcome {
            receipt,
            activation: None,
        })
    }
}

pub(crate) fn start(id: String, action: Action) -> Result<(), String> {
    check_shutting_down()?;
    let mut task = TASK.lock().map_err(|_| "Runtime startup unavailable")?;
    if task.is_some() {
        return Err("Runtime startup is running or awaiting its result".into());
    }
    let lease = crate::doc_suggest::lease()?;
    let stop =
        matches!(action, Action::SelectNative { .. }).then(|| Arc::new(AtomicBool::new(false)));
    let task_stop = stop.clone();
    let worker = thread::Builder::new()
        .name("runtime-startup".into())
        .spawn(move || {
            let _lease = lease;
            action.run(task_stop)
        })
        .map_err(|_| "Cannot start the runtime startup worker")?;
    *task = Some(Task { id, worker, stop });
    Ok(())
}
pub fn active() -> Result<Option<String>, String> {
    Ok(TASK
        .lock()
        .map_err(|_| "Runtime startup unavailable")?
        .as_ref()
        .map(|task| task.id.clone()))
}
pub fn cancel(id: &str) -> Result<(), String> {
    let tasks = TASK.lock().map_err(|_| "Runtime startup unavailable")?;
    let stop = tasks
        .as_ref()
        .filter(|task| task.id == id)
        .and_then(|task| task.stop.as_ref())
        .ok_or("Native model check not found")?;
    stop.store(true, Ordering::Release);
    Ok(())
}

pub fn poll(id: &str, ws: &Workspace) -> Result<Value, String> {
    let mut tasks = TASK.lock().map_err(|_| "Runtime startup unavailable")?;
    let Some(task) = tasks.as_ref().filter(|task| task.id == id) else {
        return COMPLETED
            .lock()
            .map_err(|_| "Runtime startup unavailable")?
            .as_ref()
            .filter(|(key, _)| key == id)
            .map(|(_, value)| value.clone())
            .ok_or_else(|| "Runtime startup not found".into());
    };
    if !task.worker.is_finished() {
        let can_cancel = task
            .stop
            .as_ref()
            .is_some_and(|stop| !stop.load(Ordering::Acquire));
        return Ok(json!({"status":"running","can_cancel":can_cancel}));
    }
    let task = tasks.take().expect("finished runtime startup task");
    let result = task.worker.join().unwrap_or_else(|_| {
        Err("Runtime startup stopped unexpectedly; check status before retrying".into())
    });
    let result = result.and_then(|mut outcome| {
        if let Some((revision, choice)) = outcome.activation {
            if task
                .stop
                .as_ref()
                .is_some_and(|stop| stop.load(Ordering::Acquire))
            {
                return Err("Native model check stopped".into());
            }
            check_shutting_down()?;
            let revision = model_preferences::save_native(ws, revision, Some(&choice))?;
            outcome.receipt["native_choice_revision"] = json!(revision);
        }
        Ok(outcome.receipt)
    });
    let result = match result {
        Ok(value) => json!({"status":"complete","result":value}),
        Err(error) => json!({"status":"failed","error":error}),
    };
    *COMPLETED
        .lock()
        .map_err(|_| "Runtime startup unavailable")? = Some((id.into(), result.clone()));
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn runtime_candidates_prioritize_bundled_then_standard_locations() {
        let executable = std::path::Path::new("C:/fixture/waypoint_web.exe");
        let local = std::path::Path::new("C:/fixture/local");
        let program = std::path::Path::new("C:/fixture/program");
        let items = candidates(Some(executable), Some(local), Some(program), None);
        assert!(items[0].ends_with("dependencies/ollama/ollama.exe"));
        assert!(items[1].ends_with("Programs/Ollama/ollama.exe"));
        assert!(items[2].ends_with("Ollama/ollama.exe"));
        assert!(candidates(None, None, None, None).is_empty());
    }
    #[cfg(windows)]
    #[test]
    fn occupied_non_runtime_port_is_not_replaced() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0u8; 1024];
            let _ = stream.read(&mut request).unwrap();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}"
            )
            .unwrap();
            let _ = listener.accept().unwrap();
        });
        assert!(classify_port(addr).unwrap_err().contains("occupied"));
        server.join().unwrap();
    }
    #[cfg(windows)]
    #[test]
    #[ignore = "starts an isolated local Ollama process without loading a model"]
    fn launches_an_isolated_runtime_without_affecting_existing_service() {
        let existing = crate::resident_model_status().unwrap();
        let local = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);
        let binary = candidates(None, local.as_deref(), None, None)
            .into_iter()
            .find(|path| path.is_file())
            .expect("installed Ollama binary");
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);
        let directory = tempfile::Builder::new()
            .prefix("runtime-test-")
            .tempdir_in(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"))
            .unwrap();
        let mut child = crate::owned_runtime::OwnedRuntime::spawn(
            runtime_command(&binary, addr).env("OLLAMA_MODELS", directory.path()),
            1024 * 1024 * 1024,
        )
        .unwrap();
        wait_for_runtime(addr, &child).unwrap();
        let (status, body) =
            waypoint_inference::ollama::http_request(addr, "GET", "/api/ps", None, 3000).unwrap();
        assert_eq!(status, 200);
        let body: Value = serde_json::from_slice(&body).unwrap();
        assert!(body["models"].as_array().is_some_and(Vec::is_empty));
        child.stop().unwrap();
        assert!(!runtime_ready(addr));
        assert_eq!(crate::resident_model_status().unwrap(), existing);
    }
    #[cfg(windows)]
    #[test]
    #[ignore = "requires a running local Ollama service; does not start or stop it"]
    fn recognizes_existing_runtime_without_replacing_it() {
        assert!(runtime_ready("127.0.0.1:11434".parse().unwrap()));
        assert_eq!(run().unwrap()["already_running"], true);
    }
}
