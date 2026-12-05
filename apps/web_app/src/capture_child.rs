//! Windows capture child launch and its bounded private pipes.
use super::{RunControl, CAPTURE_DRAIN_TIMEOUT};
use processkit::ProcessGroup;
use std::{
    io,
    path::{Path, PathBuf},
    process::{ExitStatus, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStderr, ChildStdout, Command},
    time::{sleep, timeout_at, Instant},
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const PIPE_BYTES: usize = 16 * 1024;
const FILE_WORKER_MEMORY: u64 = 512 * 1024 * 1024;
pub(super) const FILE_TIMEOUT: Duration = Duration::from_secs(5);

pub(super) const FILE_EXIT_UNCONFIRMED: &str =
    "The saved record reader could not be closed. Reopen Smart Jobseeker.";

pub(super) struct FileWorker {
    pub flag: &'static str,
    pub path_env: &'static str,
    pub output_bytes: usize,
    pub timeout: Duration,
}

impl FileWorker {
    /// Consumes the worker bounds and executes the supplied owned record-read request without an
    /// additional payload. Returns its bounded response and exit verification.
    ///
    /// # Errors
    /// Reports refused admission, worker/protocol failure or unconfirmed cleanup.
    pub fn read(
        self,
        path: PathBuf,
        request: Vec<u8>,
        stop: &AtomicBool,
        exit_verified: &mut bool,
    ) -> Result<Vec<u8>, String> {
        self.exchange(path, request, Vec::new(), stop, exit_verified)
    }

    /// Runs the bounded owned worker exchange with the supplied request, payload and cancellation
    /// flag; sets exit verification only after cleanup is confirmed.
    ///
    /// # Errors
    /// Reports invalid request, unavailable host admission, cancellation, worker/protocol failure
    /// or unconfirmed cleanup.
    pub fn exchange(
        self,
        path: PathBuf,
        request: Vec<u8>,
        payload: Vec<u8>,
        stop: &AtomicBool,
        exit_verified: &mut bool,
    ) -> Result<Vec<u8>, String> {
        const UNAVAILABLE: &str = "The saved record could not be read.";
        let mut memory =
            sysinfo::System::new().map_err(|_| "Cannot check memory for the reader")?;
        memory.refresh_memory();
        // Archive reads, report verification and draft preparation can overlap.
        super::host_reserve(
            memory
                .available_memory()
                .saturating_sub(3 * FILE_WORKER_MEMORY),
            memory.total_memory(),
        )
        .map_err(|_| {
            "Saved record checks are paused to preserve host memory. Try again shortly."
        })?;
        let exe = std::env::current_exe().map_err(|_| "Cannot locate the saved record reader")?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| "Cannot start the saved record reader runtime")?;
        runtime.block_on(async {
            if stop.load(Ordering::Acquire) {
                return Err("The saved record check was stopped".into());
            }
            let group = ProcessGroup::with_options(
                processkit::ProcessGroupOptions::default().max_memory(FILE_WORKER_MEMORY),
            )
            .map_err(|_| "Cannot contain the saved record reader")?;
            let mut child = gated_command(&exe)
                .arg(self.flag)
                .env(self.path_env, path)
                .stderr(Stdio::null())
                .spawn()
                .map_err(|_| "Cannot start the saved record reader")?;
            *exit_verified = false;
            let mut contained = false;
            let result = async {
                let pid = child
                    .id()
                    .ok_or("The saved record reader has no process identity")?;
                group
                    .adopt(&child)
                    .map_err(|_| "Cannot assign the saved record reader to its owned group")?;
                contained = true;
                verify_member(&group, pid)?;
                let verify = async {
                    send_parts(&mut child, &request, &payload)
                        .await
                        .map_err(|_| "Cannot request a saved record check")?;
                    let mut output = Vec::new();
                    child
                        .stdout
                        .take()
                        .ok_or("The saved record reader has no result pipe")?
                        .take(self.output_bytes as u64 + 1)
                        .read_to_end(&mut output)
                        .await
                        .map_err(|_| UNAVAILABLE)?;
                    if output.len() > self.output_bytes {
                        return Err("The saved record response exceeds its size limit");
                    }
                    if !child.wait().await.map_err(|_| UNAVAILABLE)?.success() {
                        return Err(UNAVAILABLE);
                    }
                    Ok(output)
                };
                let cancelled = async {
                    while !stop.load(Ordering::Acquire) {
                        sleep(Duration::from_millis(50)).await;
                    }
                };
                tokio::select! {
                    output = tokio::time::timeout(self.timeout, verify) => {
                        output.map_err(|_| "The saved record check timed out. Try again shortly.")?
                            .map_err(str::to_owned)
                    }
                    _ = cancelled => Err("The saved record check was stopped".into()),
                }
            }
            .await;
            drain(&group, &mut child, contained)
                .await
                .map_err(|_| FILE_EXIT_UNCONFIRMED)?;
            *exit_verified = true;
            result
        })
    }
}

/// Starts the application worker running so a closed request pipe can end it
/// even if the parent exits before it assigns the worker to a Job.
pub(super) fn gated_command(exe: &Path) -> Command {
    let mut command = Command::new(exe);
    command
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    command
}

/// Writes the supplied request bytes to the worker input and closes that input.
///
/// # Errors
/// Reports unavailable pipe or write/close failure.
pub(super) async fn send(child: &mut Child, bytes: &[u8]) -> io::Result<()> {
    send_parts(child, bytes, &[]).await
}

async fn send_parts(child: &mut Child, command: &[u8], payload: &[u8]) -> io::Result<()> {
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| io::Error::other("Worker input pipe is unavailable"))?;
    stdin.write_all(command).await?;
    stdin.write_all(payload).await?;
    stdin.shutdown().await
}

/// Checks that the supplied worker identity is retained in its owned process group.
///
/// # Errors
/// Reports unavailable containment observation or missing member.
pub(super) fn verify_member(group: &ProcessGroup, pid: u32) -> Result<(), String> {
    if group
        .members()
        .map_err(|_| "Worker process containment is unavailable")?
        .contains(&pid)
    {
        Ok(())
    } else {
        Err("Worker process is outside its owned group".into())
    }
}

/// Stops the owned worker and verifies its process-group exit.
///
/// # Errors
/// Reports process or unconfirmed cleanup failure.
pub(super) async fn drain(
    group: &ProcessGroup,
    child: &mut Child,
    contained: bool,
) -> Result<(), String> {
    drop(child.stdin.take());
    let stopped = group
        .kill_all()
        .map_err(|_| "Worker process tree could not be stopped".to_owned());
    let deadline = Instant::now() + CAPTURE_DRAIN_TIMEOUT;
    let exited = async {
        if !contained
            && child
                .try_wait()
                .map_err(|_| "Cannot inspect worker process exit")?
                .is_none()
        {
            child
                .start_kill()
                .map_err(|_| "Could not stop the unassigned worker")?;
        }
        timeout_at(deadline, child.wait())
            .await
            .map_err(|_| "Worker process exit was not confirmed")?
            .map_err(|_| "Worker process wait failed")?;
        Ok::<_, String>(())
    }
    .await;
    let empty = loop {
        match group.members() {
            Ok(members) if members.is_empty() => break Ok(()),
            Ok(_) if Instant::now() < deadline => sleep(std::time::Duration::from_millis(20)).await,
            Ok(_) => break Err("Worker process tree did not drain".to_owned()),
            Err(_) => break Err("Worker process tree teardown could not be verified".to_owned()),
        }
    };
    stopped.and(exited).and(empty)
}

/// Collects the bounded worker receipt and progress observations, returning the exit status and
/// receipt bytes.
///
/// # Errors
/// Reports unavailable pipes, invalid output or unconfirmed worker exit.
pub(super) async fn output(
    child: &mut Child,
    control: &RunControl,
    task: &str,
) -> Result<(ExitStatus, Vec<u8>), &'static str> {
    let stdout = child
        .stdout
        .take()
        .ok_or("Capture result pipe is unavailable")?;
    let stderr = child
        .stderr
        .take()
        .ok_or("Capture progress pipe is unavailable")?;
    let pipes = async {
        let (out, ()) = tokio::try_join!(
            read_receipt(stdout),
            observe_progress(stderr, control, task)
        )?;
        Ok::<_, &'static str>(out)
    };
    tokio::pin!(pipes);
    tokio::select! {
        result = child.wait() => {
            let exit = result.map_err(|_| "Cannot confirm capture process exit")?;
            let bytes = tokio::time::timeout(CAPTURE_DRAIN_TIMEOUT, pipes.as_mut())
                .await
                .map_err(|_| "Capture output pipes did not close")??;
            Ok((exit, bytes))
        }
        result = pipes.as_mut() => {
            let bytes = result?;
            let exit = child.wait().await.map_err(|_| "Cannot confirm capture process exit")?;
            Ok((exit, bytes))
        }
    }
}

async fn read_receipt(stdout: ChildStdout) -> Result<Vec<u8>, &'static str> {
    let mut bytes = Vec::new();
    stdout
        .take(PIPE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .await
        .map_err(|_| "Cannot read the capture result pipe")?;
    check_size(bytes.len())?;
    Ok(bytes)
}

async fn observe_progress(
    stderr: ChildStderr,
    control: &RunControl,
    task: &str,
) -> Result<(), &'static str> {
    let mut reader = BufReader::new(stderr.take(PIPE_BYTES as u64 + 1));
    let mut line = Vec::new();
    let mut size = 0;
    loop {
        let count = reader
            .read_until(b'\n', &mut line)
            .await
            .map_err(|_| "Cannot read the capture progress pipe")?;
        if count == 0 {
            return Ok(());
        }
        size += count;
        check_size(size)?;
        if let Ok(text) = std::str::from_utf8(&line) {
            control.observe_worker_progress(text.trim_end_matches(['\r', '\n']), task);
        }
        line.clear();
    }
}

fn check_size(size: usize) -> Result<(), &'static str> {
    if size > PIPE_BYTES {
        return Err("Page capture output exceeded its budget; partial files were retained");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use processkit::{ProcessGroup, ProcessGroupOptions};
    use serde_json::{json, Value};
    use std::{io::Read, time::Duration};
    use tokio::io::AsyncWriteExt;
    use tokio::time::{sleep, timeout, Instant};

    const FIXTURE: &str = "job_capture::capture_child::tests::launch_fixture";
    const ROLE: &str = "WAYPOINT_CAPTURE_LAUNCH_FIXTURE_ROLE";
    const FOLDER: &str = "WAYPOINT_CAPTURE_LAUNCH_FIXTURE_FOLDER";
    const CREATE_SUSPENDED: u32 = 0x4;

    fn fixture_command(role: &str, folder: &Path) -> Command {
        let mut command = gated_command(&std::env::current_exe().unwrap());
        command
            .args(["--ignored", "--exact", FIXTURE])
            .env(ROLE, role)
            .env(FOLDER, folder);
        command
    }

    #[test]
    #[ignore = "launches only as a contained child of the owner-loss test"]
    fn launch_fixture() {
        let Some(role) = std::env::var_os(ROLE) else {
            return;
        };
        if role == "worker" {
            std::process::exit(super::super::worker_main());
        }
        assert!(role == "suspended" || role == "gated");
        let mut ready = [0];
        if std::io::stdin().read_exact(&mut ready).is_err() {
            return;
        }
        assert_eq!(ready, [1]);
        let folder = std::path::PathBuf::from(std::env::var_os(FOLDER).unwrap());
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let mut command = fixture_command("worker", &folder);
            if role == "suspended" {
                command.creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED);
            }
            let child = command.spawn().unwrap();
            let pid = child.id().unwrap();
            let process = processkit::process_info(pid).unwrap().unwrap();
            assert_eq!(process.ppid(), Some(std::process::id()));
            std::fs::write(
                folder.join("spawning.json"),
                json!({"pid":pid,"creation_token":process.start_time().unwrap()}).to_string(),
            )
            .unwrap();
            std::fs::rename(folder.join("spawning.json"), folder.join("spawned.json")).unwrap();
            // Retain the empty request pipe and keep the process unassigned to
            // any app job until the test terminates this launcher.
            let _ = std::io::stdin().read(&mut [0u8; 1]);
            drop(child);
        });
    }

    #[test]
    fn unassigned_capture_gate_exits_after_launcher_death() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            for role in ["suspended", "gated"] {
                let folder = tempfile::tempdir().unwrap();
                let harness = ProcessGroup::with_options(
                    ProcessGroupOptions::default().max_memory(256 << 20),
                )
                .unwrap();
                let mut launcher = fixture_command(role, folder.path()).spawn().unwrap();
                harness.adopt(&launcher).unwrap();
                launcher
                    .stdin
                    .as_mut()
                    .unwrap()
                    .write_all(&[1])
                    .await
                    .unwrap();
                let ready = folder.path().join("spawned.json");
                let identity: Value = timeout(Duration::from_secs(5), async {
                    loop {
                        if let Ok(bytes) = std::fs::read(&ready) {
                            break serde_json::from_slice(&bytes).unwrap();
                        }
                        assert!(launcher.try_wait().unwrap().is_none());
                        sleep(Duration::from_millis(20)).await;
                    }
                })
                .await
                .unwrap();
                let pid = u32::try_from(identity["pid"].as_u64().unwrap()).unwrap();
                let created = identity["creation_token"].as_u64().unwrap();
                assert!(harness.members().unwrap().contains(&pid));
                assert!(processkit::process_is_alive(pid, Some(created)).unwrap());
                launcher.start_kill().unwrap();
                timeout(Duration::from_secs(5), launcher.wait())
                    .await
                    .unwrap()
                    .unwrap();
                if role == "suspended" {
                    sleep(Duration::from_millis(200)).await;
                    assert!(processkit::process_is_alive(pid, Some(created)).unwrap());
                    harness.kill_all().unwrap();
                }
                let deadline = Instant::now() + Duration::from_secs(5);
                // Windows can still return a creation stamp briefly after the
                // process has left the job. Observe both under one deadline.
                while !harness.members().unwrap().is_empty()
                    || processkit::process_is_alive(pid, Some(created)).unwrap()
                {
                    assert!(Instant::now() < deadline, "{role} fixture did not drain");
                    sleep(Duration::from_millis(20)).await;
                }
            }
        });
    }
}
