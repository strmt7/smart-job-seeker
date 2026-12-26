//! Retain a bounded Windows process tree until explicit shutdown or owner exit.
use crate::runtime_memory::{RuntimeMemory, RuntimeStopReason};
use processkit::{
    Command, MemberInfo, ProcessGroup, ProcessGroupOptions, ProcessResult, RunningProcess,
};
use std::{
    sync::{
        mpsc::{self, Sender},
        Arc, OnceLock,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

pub(crate) struct WorkerPipes {
    pub input: Option<processkit::ProcessStdin>,
    pub reader: tokio::io::DuplexStream,
    pub terminal: tokio::task::JoinHandle<processkit::Result<processkit::ProcessResult<String>>>,
}

/// Start an owned, hidden line-protocol worker and pump its bounded output
/// before the first request. The caller must close stdin and drain the group.
pub(crate) fn launch_piped(
    runtime: &tokio::runtime::Runtime,
    group: &ProcessGroup,
    command: Command,
) -> Result<WorkerPipes, String> {
    let (writer, reader) = tokio::io::duplex(64 * 1024);
    let command = command
        .keep_stdin_open()
        .stdout_raw_tee(writer)
        .create_no_window()
        .output_buffer(
            processkit::OutputBufferPolicy::fail_loud(usize::MAX).with_max_bytes(4 * 1024 * 1024),
        );
    let mut process = runtime
        .block_on(group.start(&command))
        .map_err(|e| e.to_string())?;
    let input = process.take_stdin();
    // ProcessKit starts the output pumps when collection is polled. Start
    // collection before the first exchange or both peers wait for each other.
    let terminal = runtime.spawn(process.output_string());
    Ok(WorkerPipes {
        input,
        reader,
        terminal,
    })
}

#[cfg(test)]
const GIB: u64 = 1024 * 1024 * 1024;
#[cfg(test)]
const DEFAULT_RESERVE: u64 = 3 * GIB;

fn host_headroom(free: u64, total: u64, reserve: u64) -> Result<(), String> {
    if crate::runtime_memory::headroom(free, total).is_err() || free < reserve {
        return Err(RuntimeStopReason::HostMemory.message().into());
    }
    Ok(())
}

fn observe_host_memory(system: &mut sysinfo::System) -> (u64, u64) {
    system.refresh_memory();
    (system.available_memory(), system.total_memory())
}

enum Request {
    Check(Sender<Result<bool, String>>),
    Stop,
}

fn root_running(group: &ProcessGroup, identity: &MemberInfo) -> Result<bool, String> {
    if !group
        .members()
        .map_err(|e| e.to_string())?
        .contains(&identity.pid())
    {
        return Ok(false);
    }
    processkit::process_is_alive(identity.pid(), identity.start_time()).map_err(|e| e.to_string())
}

pub(crate) struct OwnedRuntime {
    commands: Option<Sender<Request>>,
    worker: Option<JoinHandle<Result<Option<RuntimeMemory>, String>>>,
    identity: MemberInfo,
    stop_reason: Arc<OnceLock<RuntimeStopReason>>,
}

/// Waits within the existing shutdown bound for the owned process group to become empty.
///
/// # Errors
/// Reports unconfirmed exit or unavailable group membership.
pub(crate) fn wait_until_drained(group: &ProcessGroup) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        match group.members() {
            Ok(members) if members.is_empty() => return Ok(()),
            Ok(_) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Ok(_) => return Err("Runtime descendants did not exit".to_owned()),
            Err(error) => return Err(error.to_string()),
        }
    }
}

/// Starts the supplied command inside the owned group after the guard check and returns its
/// captured process result after guarded completion.
///
/// # Errors
/// Reports guard, process start, output or cleanup failure.
pub(crate) async fn capture_guarded(
    group: &ProcessGroup,
    command: &Command,
    check: &dyn Fn() -> Result<(), String>,
) -> Result<ProcessResult<Vec<u8>>, String> {
    check()?;
    let process = group
        .start(command)
        .await
        .map_err(|error| error.to_string())?;
    complete_guarded(group, process.output_bytes(), check).await
}

/// Awaits the supplied process result while checking the guard, and confirms owned group cleanup
/// before returning its value.
///
/// # Errors
/// Reports guard, process or unconfirmed cleanup failure.
pub(crate) async fn complete_guarded<T>(
    group: &ProcessGroup,
    terminal: impl std::future::Future<Output = processkit::Result<T>>,
    check: &dyn Fn() -> Result<(), String>,
) -> Result<T, String> {
    tokio::pin!(terminal);
    let result = loop {
        tokio::select! {
            value = &mut terminal => break value.map_err(|error| error.to_string()),
            _ = tokio::time::sleep(Duration::from_millis(100)) => {
                if let Err(reason) = check() {
                    let killed = group.kill_all().map_err(|error| error.to_string());
                    let exited = tokio::time::timeout(Duration::from_secs(5), &mut terminal)
                        .await
                        .map(|_| ())
                        .map_err(|_| "Worker exit was not confirmed".to_owned());
                    let drained = wait_until_drained(group);
                    return Err(match killed.and(exited).and(drained) {
                        Ok(()) => reason,
                        Err(error) => format!("{reason}. Worker cleanup: {error}"),
                    });
                }
            }
        }
    };
    group.kill_all().map_err(|error| error.to_string())?;
    wait_until_drained(group)?;
    check()?;
    result
}

fn drain(
    runtime: &tokio::runtime::Runtime,
    group: ProcessGroup,
    process: RunningProcess,
) -> Result<Option<u64>, String> {
    let killed = group.kill_all().map_err(|e| e.to_string());
    let waited = runtime.block_on(async {
        tokio::time::timeout(Duration::from_secs(5), process.wait())
            .await
            .map_err(|_| "Runtime exit was not confirmed".to_owned())?
            .map_err(|e| e.to_string())
    });
    let drained = wait_until_drained(&group);
    killed.and(waited.map(|_| ())).and(drained)?;
    // The live Job handle retains the tree's peak committed bytes after exit.
    Ok(group
        .stats()
        .ok()
        .and_then(|stats| stats.peak_memory_bytes)
        .filter(|peak| *peak > 0))
}

impl OwnedRuntime {
    #[cfg(test)]
    pub(crate) fn spawn(command: Command, memory_limit: u64) -> Result<Self, String> {
        Self::spawn_with_admission(command, DEFAULT_RESERVE, move |_, _| Ok(memory_limit))
    }

    /// Starts the owned runtime with the supplied command, host reserve and memory-admission
    /// callback. Returns the owner and its retained identity.
    ///
    /// # Errors
    /// Rejects invalid executable, failed host admission, startup or cleanup.
    pub(crate) fn spawn_with_admission(
        command: Command,
        reserve: u64,
        admit_job_limit: impl FnOnce(u64, u64) -> Result<u64, String> + Send + 'static,
    ) -> Result<Self, String> {
        Self::spawn_with_deadline(
            command,
            reserve,
            admit_job_limit,
            Duration::from_secs(10),
            || {},
            observe_host_memory,
        )
    }

    fn spawn_with_deadline(
        command: Command,
        reserve: u64,
        admit_job_limit: impl FnOnce(u64, u64) -> Result<u64, String> + Send + 'static,
        ready_timeout: Duration,
        before_handoff: impl FnOnce() + Send + 'static,
        sample_memory: impl Fn(&mut sysinfo::System) -> (u64, u64) + Send + 'static,
    ) -> Result<Self, String> {
        let expected = std::path::PathBuf::from(command.program());
        if !expected.is_absolute() || !expected.is_file() {
            return Err("Runtime executable is invalid".into());
        }
        let (commands, receive) = mpsc::channel();
        let (ready, started) = mpsc::sync_channel(1);
        let stop_reason = Arc::new(OnceLock::new());
        let worker_stop_reason = Arc::clone(&stop_reason);
        let worker = std::thread::Builder::new()
            .name("smart-jobseeker-runtime-owner".into())
            .spawn(move || {
                let setup = || -> Result<_, String> {
                    let mut system =
                        sysinfo::System::new().map_err(|_| "Cannot monitor runtime memory")?;
                    let (available, total) = sample_memory(&mut system);
                    let reserve = reserve.max(crate::runtime_memory::reserve_bytes(total));
                    host_headroom(available, total, reserve)?;
                    let memory_limit = admit_job_limit(available, total)?;
                    if memory_limit == 0 {
                        return Err("Runtime memory budget is invalid".into());
                    }
                    let runtime = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| e.to_string())?;
                    let group = ProcessGroup::with_options(
                        ProcessGroupOptions::default().max_memory(memory_limit),
                    )
                    .map_err(|e| e.to_string())?;
                    let process = runtime.block_on(async {
                        tokio::time::timeout(Duration::from_secs(5), group.start(&command))
                            .await
                            .map_err(|_| "Runtime process creation timed out".to_owned())?
                            .map_err(|e| e.to_string())
                    })?;
                    Ok((
                        runtime,
                        group,
                        process,
                        system,
                        memory_limit,
                        available,
                        reserve,
                    ))
                };
                let (runtime, group, process, mut system, memory_limit, available, reserve) =
                    match setup() {
                        Ok(owned) => owned,
                        Err(error) => {
                            let _ = ready.send(Err(error));
                            return Ok(None);
                        }
                    };
                let identify = || -> Result<MemberInfo, String> {
                    let pid = process.pid().ok_or("Runtime PID is unavailable")?;
                    let identity = group
                        .members_info()
                        .map_err(|e| e.to_string())?
                        .into_iter()
                        .find(|member| member.pid() == pid)
                        .ok_or("Runtime containment identity is unavailable")?;
                    if identity.start_time().is_none()
                        || identity.ppid() != Some(std::process::id())
                        || identity.exe_name().is_none_or(|name| {
                            expected.file_name().is_none_or(|file| {
                                !name.eq_ignore_ascii_case(&file.to_string_lossy())
                            })
                        })
                    {
                        return Err("Runtime creation identity could not be verified".into());
                    }
                    Ok(identity)
                };
                let identity = match identify() {
                    Ok(identity) => identity,
                    Err(error) => {
                        let result = drain(&runtime, group, process);
                        let message = match &result {
                            Ok(_) => error,
                            Err(cleanup) => format!("{error}; cleanup failed: {cleanup}"),
                        };
                        let _ = ready.send(Err(message));
                        return result.map(|_| None);
                    }
                };
                before_handoff();
                if ready.send(Ok(identity.clone())).is_err() {
                    return drain(&runtime, group, process).map(|_| None);
                }
                let mut memory = RuntimeMemory {
                    job_commit_limit_bytes: memory_limit,
                    peak_job_commit_bytes: None,
                    minimum_sampled_host_free_bytes: available,
                    host_reserve_bytes: reserve,
                    host_sample_count: 1,
                    stop_reason: None,
                    gpu_process_sample: None,
                };
                let mut sampled = Instant::now();
                let reason = loop {
                    match receive.recv_timeout(Duration::from_secs(1)) {
                        Ok(Request::Stop) => break None,
                        Ok(Request::Check(reply)) => {
                            let state = root_running(&group, &identity);
                            let running = state.as_ref().is_ok_and(|alive| *alive);
                            let _ = reply.send(state);
                            if !running {
                                break Some(RuntimeStopReason::RootUnavailable);
                            }
                        }
                        Err(mpsc::RecvTimeoutError::Disconnected) => {
                            break Some(RuntimeStopReason::OwnerReleased)
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                    }
                    if sampled.elapsed() >= Duration::from_secs(1) {
                        let (free, total) = sample_memory(&mut system);
                        sampled = Instant::now();
                        if total > 0 && free <= total {
                            memory.minimum_sampled_host_free_bytes =
                                memory.minimum_sampled_host_free_bytes.min(free);
                            memory.host_sample_count = memory.host_sample_count.saturating_add(1);
                        }
                        if host_headroom(free, total, reserve).is_err() {
                            break Some(RuntimeStopReason::HostMemory);
                        }
                    }
                    if !root_running(&group, &identity).unwrap_or(false) {
                        break Some(RuntimeStopReason::RootUnavailable);
                    }
                };
                if let Some(reason) = reason {
                    let _ = worker_stop_reason.set(reason);
                }
                let result = drain(&runtime, group, process);
                if let (Some(reason), Err(error)) = (reason, &result) {
                    eprintln!("{}; cleanup failed: {error}", reason.message());
                }
                result.map(|peak| {
                    memory.peak_job_commit_bytes = peak;
                    memory.stop_reason = reason;
                    Some(memory)
                })
            })
            .map_err(|e| e.to_string())?;
        match started.recv_timeout(ready_timeout) {
            Ok(Ok(identity)) => Ok(Self {
                commands: Some(commands),
                worker: Some(worker),
                identity,
                stop_reason,
            }),
            result => {
                drop(commands);
                worker
                    .join()
                    .map_err(|_| "Runtime startup owner failed during cleanup")??;
                Err(match result {
                    Ok(Err(error)) => error,
                    _ => "Runtime ownership setup timed out".into(),
                })
            }
        }
    }

    /// Borrows the retained root process identity; does not recheck liveness.
    pub(crate) fn identity(&self) -> &MemberInfo {
        &self.identity
    }

    /// Requests a current root-runtime liveness observation from the owner.
    ///
    /// # Errors
    /// Reports stopped runtime, unavailable owner or unconfirmed state.
    pub(crate) fn running(&self) -> Result<bool, String> {
        if let Some(reason) = self.stop_reason.get() {
            return Err(reason.message().into());
        }
        let owner_error = |fallback| {
            self.stop_reason
                .get()
                .map_or(fallback, |reason| reason.message())
                .to_owned()
        };
        let (send, receive) = mpsc::channel();
        self.commands
            .as_ref()
            .ok_or("Runtime owner was released")?
            .send(Request::Check(send))
            .map_err(|_| owner_error("Runtime ownership worker stopped"))?;
        receive
            .recv_timeout(Duration::from_secs(3))
            .map_err(|_| owner_error("Runtime state could not be verified"))?
    }

    /// Requests owned runtime shutdown and discards the optional final memory receipt.
    ///
    /// # Errors
    /// Reports worker or cleanup failure.
    pub(crate) fn stop(&mut self) -> Result<(), String> {
        self.stop_with_memory().map(|_| ())
    }

    /// Stops and joins the owned runtime worker, returning its optional final memory receipt.
    /// Returns None if already released.
    ///
    /// # Errors
    /// Reports worker or cleanup failure.
    pub(crate) fn stop_with_memory(&mut self) -> Result<Option<RuntimeMemory>, String> {
        if let Some(commands) = self.commands.take() {
            // A disconnected receiver may mean the root already exited. The
            // joined worker result proves whether its tree actually drained.
            let _ = commands.send(Request::Stop);
            drop(commands);
        }
        if let Some(worker) = self.worker.take() {
            return worker
                .join()
                .map_err(|_| "Runtime ownership worker failed during teardown")?;
        }
        Ok(None)
    }
}

impl Drop for OwnedRuntime {
    fn drop(&mut self) {
        if let Err(error) = self.stop() {
            eprintln!("Runtime cleanup failed: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use std::path::{Path, PathBuf};

    fn folder() -> tempfile::TempDir {
        tempfile::Builder::new()
            .prefix("runtime-owner-test-")
            .tempdir_in(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"))
            .unwrap()
    }

    fn command(folder: &Path, role: &str) -> Command {
        use processkit::{Stdin, StdioMode};
        Command::new(std::env::current_exe().unwrap())
            .args([
                "owned_runtime::tests::child_fixture",
                "--ignored",
                "--exact",
                "--nocapture",
            ])
            .env("SJS_RUNTIME_FIXTURE", folder)
            .env("SJS_RUNTIME_FIXTURE_ROLE", role)
            .stdin(Stdin::empty())
            .stdout(StdioMode::Null)
            .stderr(StdioMode::Null)
            .create_no_window()
    }

    fn wait_file(path: &Path) -> Value {
        let deadline = Instant::now() + Duration::from_secs(8);
        while !path.is_file() {
            assert!(
                Instant::now() < deadline,
                "Fixture did not create {}",
                path.display()
            );
            std::thread::sleep(Duration::from_millis(20));
        }
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
    }

    fn identity(pid: u32) -> Value {
        let info = processkit::process_info(pid).unwrap().unwrap();
        assert!(info.start_time().is_some());
        json!({"pid":pid,"start":info.start_time(),"parent":info.ppid(),"executable":info.exe_name()})
    }

    struct FixtureProcess(std::process::Child);
    impl Drop for FixtureProcess {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    fn fixture_process(folder: &Path, role: &str) -> FixtureProcess {
        use std::os::windows::process::CommandExt;
        FixtureProcess(
            std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "owned_runtime::tests::child_fixture",
                    "--ignored",
                    "--exact",
                ])
                .env("SJS_RUNTIME_FIXTURE", folder)
                .env("SJS_RUNTIME_FIXTURE_ROLE", role)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .creation_flags(0x0800_0000)
                .spawn()
                .unwrap(),
        )
    }

    fn gone(member: &Value) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while processkit::process_is_alive(
            member["pid"].as_u64().unwrap() as u32,
            member["start"].as_u64(),
        )
        .unwrap()
        {
            assert!(
                Instant::now() < deadline,
                "Owned fixture survived teardown: {member}"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn explicit_process_limits_can_only_increase_the_physical_reserve() {
        assert!(host_headroom(7 * GIB, 80 * GIB, 3 * GIB).is_err());
        assert!(host_headroom(8 * GIB, 80 * GIB, 3 * GIB).is_ok());
        assert!(host_headroom(8 * GIB, 80 * GIB, 9 * GIB).is_err());
        for (free, total) in [(0, 0), (17 * GIB, 16 * GIB)] {
            assert!(host_headroom(free, total, 0).is_err());
        }
    }

    #[test]
    fn explicit_stop_drains_descendants_and_is_idempotent() {
        let folder = folder();
        let mut owner = OwnedRuntime::spawn_with_admission(
            command(folder.path(), "root"),
            DEFAULT_RESERVE,
            |available, total| {
                assert!(available >= DEFAULT_RESERVE && available <= total);
                Ok(GIB)
            },
        )
        .unwrap();
        let members = wait_file(&folder.path().join("tree.json"));
        assert_eq!(members["root"]["pid"], owner.identity().pid());
        assert!(owner.running().unwrap());
        let memory = owner.stop_with_memory().unwrap().unwrap();
        assert_eq!(memory.job_commit_limit_bytes, GIB);
        assert!(memory.host_reserve_bytes >= DEFAULT_RESERVE);
        assert!(memory.minimum_sampled_host_free_bytes >= memory.host_reserve_bytes);
        assert!(memory.host_sample_count > 0);
        assert!(memory.peak_job_commit_bytes.is_some_and(|peak| peak > 0));
        assert!(memory.stop_reason.is_none());
        assert!(owner.stop_with_memory().unwrap().is_none());
        gone(&members["root"]);
        gone(&members["child"]);
    }

    #[test]
    fn memory_admission_refusal_does_not_start_a_process() {
        let folder = folder();
        let result = OwnedRuntime::spawn_with_admission(
            command(folder.path(), "root"),
            DEFAULT_RESERVE,
            |_, _| Err("Model startup memory unavailable".into()),
        );
        assert_eq!(
            result.err().as_deref(),
            Some("Model startup memory unavailable")
        );
        assert!(!folder.path().join("tree.json").exists());
    }

    #[test]
    fn reports_host_memory_stop_and_drains_the_owned_tree() {
        use std::sync::atomic::{AtomicBool, Ordering};

        let folder = folder();
        let pressured = Arc::new(AtomicBool::new(false));
        let sample_pressured = Arc::clone(&pressured);
        let reserve = 6 * GIB;
        let mut owner = OwnedRuntime::spawn_with_deadline(
            command(folder.path(), "root"),
            reserve,
            |_, _| Ok(GIB),
            Duration::from_secs(10),
            || {},
            move |_| {
                let free = if sample_pressured.load(Ordering::Acquire) {
                    reserve - 1
                } else {
                    16 * GIB
                };
                (free, 32 * GIB)
            },
        )
        .unwrap();
        let members = wait_file(&folder.path().join("tree.json"));
        assert_eq!(members["root"]["pid"], owner.identity().pid());
        assert!(owner.running().unwrap());

        pressured.store(true, Ordering::Release);
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match owner.running() {
                Err(reason) => {
                    assert_eq!(reason, RuntimeStopReason::HostMemory.message());
                    break;
                }
                Ok(true) => {}
                Ok(false) => panic!("Runtime exited without reporting the host RAM stop"),
            }
            assert!(
                Instant::now() < deadline,
                "Runtime did not observe memory pressure"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
        let memory = owner.stop_with_memory().unwrap().unwrap();
        assert_eq!(memory.minimum_sampled_host_free_bytes, reserve - 1);
        assert_eq!(memory.host_reserve_bytes, reserve);
        assert_eq!(memory.stop_reason, Some(RuntimeStopReason::HostMemory));
        assert_eq!(json!(memory)["stop_reason"], "host_memory");
        gone(&members["root"]);
        gone(&members["child"]);
    }

    #[test]
    fn abandoned_handoff_drains_the_started_tree() {
        let folder = folder();
        let observed = folder.path().join("tree.json");
        let wait = observed.clone();
        let result = OwnedRuntime::spawn_with_deadline(
            command(folder.path(), "root"),
            DEFAULT_RESERVE,
            |_, _| Ok(GIB),
            Duration::from_millis(1),
            move || {
                wait_file(&wait);
            },
            observe_host_memory,
        );
        assert!(result.is_err());
        let members = wait_file(&observed);
        gone(&members["root"]);
        gone(&members["child"]);
    }

    #[test]
    fn root_exit_does_not_leave_its_child_running() {
        let folder = folder();
        let mut owner = OwnedRuntime::spawn(command(folder.path(), "root"), GIB).unwrap();
        let members = wait_file(&folder.path().join("tree.json"));
        std::fs::write(folder.path().join("exit-root"), b"exit").unwrap();
        gone(&members["root"]);
        gone(&members["child"]);
        owner.stop().unwrap();
    }

    #[test]
    fn stop_after_observed_root_exit_uses_the_owner_teardown_result() {
        let folder = folder();
        let mut owner = OwnedRuntime::spawn(command(folder.path(), "root"), GIB).unwrap();
        let members = wait_file(&folder.path().join("tree.json"));
        std::fs::write(folder.path().join("exit-root"), b"exit").unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while owner.running().unwrap_or(false) {
            assert!(Instant::now() < deadline, "Fixture root did not exit");
            std::thread::sleep(Duration::from_millis(10));
        }
        let memory = owner.stop_with_memory().unwrap().unwrap();
        assert_eq!(memory.stop_reason, Some(RuntimeStopReason::RootUnavailable));
        gone(&members["root"]);
        gone(&members["child"]);
    }

    #[test]
    fn owner_process_exit_closes_its_job_and_preserves_an_unrelated_process() {
        let folder = folder();
        let mut owner = fixture_process(folder.path(), "owner");
        let owner_identity = identity(owner.0.id());
        let unrelated = fixture_process(folder.path(), "child");
        let unrelated_identity = identity(unrelated.0.id());
        wait_file(&folder.path().join("owner.json"));
        let members = wait_file(&folder.path().join("tree.json"));
        owner.0.kill().unwrap();
        owner.0.wait().unwrap();
        drop(owner);
        gone(&owner_identity);
        gone(&members["root"]);
        gone(&members["child"]);
        assert!(processkit::process_is_alive(
            unrelated.0.id(),
            unrelated_identity["start"].as_u64()
        )
        .unwrap());
        drop(unrelated);
        gone(&unrelated_identity);
    }

    #[test]
    #[ignore = "owned subprocess fixture; run only with an explicit private fixture directory"]
    fn child_fixture() {
        let folder = PathBuf::from(
            std::env::var_os("SJS_RUNTIME_FIXTURE").expect("Private fixture directory required"),
        );
        let target = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .canonicalize()
            .unwrap();
        assert!(folder.canonicalize().unwrap().starts_with(target));
        assert!(folder
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("runtime-owner-test-"));
        let role = std::env::var("SJS_RUNTIME_FIXTURE_ROLE").unwrap();
        if role == "owner" {
            let _owned = OwnedRuntime::spawn(command(&folder, "root"), GIB).unwrap();
            wait_file(&folder.join("tree.json"));
            std::fs::write(folder.join("owner.json"), b"{}").unwrap();
            loop {
                std::thread::sleep(Duration::from_secs(1));
            }
        } else if role == "root" {
            use std::os::windows::process::CommandExt;
            let mut child = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "owned_runtime::tests::child_fixture",
                    "--ignored",
                    "--exact",
                ])
                .env("SJS_RUNTIME_FIXTURE_ROLE", "child")
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .creation_flags(0x0800_0000)
                .spawn()
                .unwrap();
            let data = json!({"root":identity(std::process::id()),"child":identity(child.id())});
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            std::fs::write(folder.join("tree.tmp"), serde_json::to_vec(&data).unwrap()).unwrap();
            std::fs::rename(folder.join("tree.tmp"), folder.join("tree.json")).unwrap();
            while !folder.join("exit-root").is_file() {
                std::thread::sleep(Duration::from_millis(25));
            }
            // Deliberately leave the child to the production job owner.
        } else {
            assert_eq!(role, "child");
            loop {
                std::thread::sleep(Duration::from_secs(1));
            }
        }
    }
}
