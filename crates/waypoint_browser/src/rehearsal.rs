//! Experimental Windows-only, checksum-bound local browser rehearsal.
//!
//! This transport does not qualify a general submission boundary. It must not
//! be used to interact with real application forms until qualification closes
//! the remaining channels and lifecycle cases. No unrestricted fallback exists.
use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub const CAPTURE_RECOVERY_ID_ENV: &str = "WAYPOINT_REHEARSAL_CAPTURE_ID";
/// Maximum duration accepted by the isolated browser protocol.
pub const MAX_SESSION_SECONDS: u64 = 3600;
#[cfg(windows)]
const RECOVERY_EXECUTION_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);
#[cfg(windows)]
const RECOVERY_DRAIN_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);
#[cfg(windows)]
pub const PROFILE_RECOVERY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(
    RECOVERY_EXECUTION_TIMEOUT.as_secs() + RECOVERY_DRAIN_TIMEOUT.as_secs(),
);

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RehearsalConfig {
    pub schema: u32,
    pub engine_root: PathBuf,
    pub engine_files: BTreeMap<String, String>,
    pub content_root: PathBuf,
    pub content_files: BTreeMap<String, String>,
    pub entry: String,
    pub seconds: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replay_manifest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachments: Option<RehearsalAttachments>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RehearsalAttachments {
    pub root: PathBuf,
    pub files: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReplayReady {
    pub manifest_sha256: String,
    pub resources: u32,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LoopbackObservation {
    AccessDenied,
    ConnectionTimedOut,
    LoopbackUnavailable,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct NetworkIsolationReady {
    pub loopback_exempt: bool,
    pub ipv4: LoopbackObservation,
    pub ipv6: LoopbackObservation,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RehearsalReady {
    #[serde(rename = "type")]
    kind: String,
    pub schema: u32,
    pub appcontainer: bool,
    pub capabilities: u32,
    pub network_isolation: NetworkIsolationReady,
    pub pid: u32,
    pub content_root: PathBuf,
    pub entry: String,
    pub profile_name: String,
    pub entry_url: String,
    pub job_memory_limit: u64,
    pub recovered_profiles: u32,
    pub recovery_pending: u32,
    #[serde(default)]
    pub replay: Option<ReplayReady>,
}

#[cfg(any(windows, test))]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplayIsolationRecheck {
    browser_pid: u32,
    profile_name: String,
    manifest_sha256: String,
    sample: u64,
    loopback_exempt: bool,
}

impl RehearsalReady {
    /// Checks the retained rehearsal readiness receipt against its declared contract. Does not
    /// start a browser.
    /// # Errors
    /// Rejects incomplete or invalid readiness evidence.
    pub fn validate(&self) -> Result<(), super::cdp::CdpError> {
        let name = self.profile_name.strip_prefix("SmartJobseeker.Rehearsal.");
        if self.kind != "ready"
            || !match (&self.replay, self.schema) {
                (None, 1) => self.entry_url.starts_with("file:///"),
                (Some(replay), 2 | 3) => {
                    replay.manifest_sha256.len() == 64
                        && replay
                            .manifest_sha256
                            .bytes()
                            .all(|b| b.is_ascii_hexdigit())
                        && (1..=512).contains(&replay.resources)
                        && self.entry_url.len() <= 4096
                        && !self.entry_url.chars().any(char::is_control)
                        && waypoint_net::parse_url(&self.entry_url)
                            .is_ok_and(|url| url.https && url.port == 443)
                }
                _ => false,
            }
            || !self.appcontainer
            || self.capabilities != 0
            || self.network_isolation.loopback_exempt
            || self.network_isolation.ipv4 == LoopbackObservation::LoopbackUnavailable
            || self.pid == 0
            || self.job_memory_limit != 2 * 1024 * 1024 * 1024
            || self.recovered_profiles > 256
            || self.recovery_pending > 256
            || !self.content_root.is_absolute()
            || !name.is_some_and(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err(super::cdp::CdpError(
                "Invalid isolated-browser readiness evidence".into(),
            ));
        }
        Ok(())
    }

    #[cfg(any(windows, test))]
    fn verify_replay_isolation(
        &self,
        report: &serde_json::Value,
        previous_sample: u64,
    ) -> Result<u64, super::cdp::CdpError> {
        let invalid =
            || super::cdp::CdpError("Replay lacks current network isolation evidence".into());
        let recheck = ReplayIsolationRecheck::deserialize(&report["isolation_recheck"])
            .map_err(|_| invalid())?;
        let admission = NetworkIsolationReady::deserialize(&report["network_isolation"])
            .map_err(|_| invalid())?;
        if report["schema"] != 1
            || report["mode"] != "offline_response_replay"
            || recheck.loopback_exempt
            || recheck.sample <= previous_sample
            || recheck.browser_pid != self.pid
            || recheck.profile_name != self.profile_name
            || !self
                .replay
                .as_ref()
                .is_some_and(|archive| archive.manifest_sha256 == recheck.manifest_sha256)
            || admission != self.network_isolation
        {
            return Err(invalid());
        }
        Ok(recheck.sample)
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use crate::cdp::CdpError;
    use processkit::{
        Command, OutputBufferPolicy, ProcessGroup, ProcessGroupOptions, Stdin, StdioMode,
    };
    use std::sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{self, Receiver, SyncSender},
        Arc, Mutex,
    };
    use std::time::{Duration, Instant};
    use tokio::sync::mpsc as command_queue;
    use tokio_stream::StreamExt;

    const SETUP_WRITE_TIMEOUT: Duration = Duration::from_secs(2);
    const READINESS_TIMEOUT: Duration = Duration::from_secs(60);
    // Startup can only report a rejected session after profile recovery.
    const STARTUP_RESULT_TIMEOUT: Duration = Duration::from_secs(
        SETUP_WRITE_TIMEOUT.as_secs()
            + READINESS_TIMEOUT.as_secs()
            + PROFILE_RECOVERY_TIMEOUT.as_secs()
            + 3,
    );
    const MAX_FRAME: usize = 16 * 1024 * 1024;
    // ProcessKit's fail-loud policy limits cumulative output, not its current
    // backlog. Keep a separate session ceiling and inspect it while streaming;
    // the consumer queue below independently limits outstanding data to 64 MiB.
    const MAX_SESSION_LINES: usize = 100_000;
    const MAX_SESSION_BYTES: usize = 256 * 1024 * 1024;
    static ACTIVE: AtomicBool = AtomicBool::new(false);
    #[cfg(test)]
    std::thread_local! {
        static STARTUP_RECOVERY_DELAY: std::cell::Cell<Duration> = const { std::cell::Cell::new(Duration::ZERO) };
    }

    struct Admission;
    impl Drop for Admission {
        fn drop(&mut self) {
            ACTIVE.store(false, Ordering::Release);
        }
    }

    enum OwnerCommand {
        Send(String, SyncSender<Result<(), String>>),
        Stop(SyncSender<Result<(), String>>),
    }

    enum RelayActivity {
        Command(Option<OwnerCommand>),
        Output(Option<String>),
        CheckBudgets,
    }

    pub struct RehearsalOwner {
        commands: Option<command_queue::Sender<OwnerCommand>>,
        failure: Arc<Mutex<Option<String>>>,
        replay_isolation: Option<(RehearsalReady, u64)>,
    }

    pub struct PipeTransport {
        commands: command_queue::Sender<OwnerCommand>,
        events: Receiver<String>,
        failure: Arc<Mutex<Option<String>>>,
        queued_bytes: Arc<AtomicUsize>,
    }

    fn failure(state: &Arc<Mutex<Option<String>>>, message: impl Into<String>) {
        if let Ok(mut slot) = state.lock() {
            slot.get_or_insert(message.into());
        }
    }

    fn cleanup_error(state: &Arc<Mutex<Option<String>>>, fallback: &str) -> CdpError {
        let detail = state.lock().ok().and_then(|state| state.clone());
        CdpError(match detail {
            Some(detail) => format!("{fallback}: {detail}"),
            None => fallback.to_owned(),
        })
    }

    #[test]
    fn failed_cleanup_preserves_the_native_owner_failure() {
        let state = Arc::new(Mutex::new(None));
        assert_eq!(
            cleanup_error(&state, "Cleanup not confirmed").0,
            "Cleanup not confirmed"
        );
        failure(&state, "Native worker exit was incomplete");
        assert_eq!(
            cleanup_error(&state, "Cleanup not confirmed").0,
            "Cleanup not confirmed: Native worker exit was incomplete"
        );
    }
    fn recover_after_failure(
        python: &std::path::Path,
        script: &std::path::Path,
    ) -> Result<(), String> {
        let scope = std::env::var_os(CAPTURE_RECOVERY_ID_ENV)
            .map(|value| {
                value
                    .into_string()
                    .map_err(|_| "Invalid capture recovery identity")
            })
            .transpose()?;
        recover_profiles(python, script, scope.as_deref())
    }

    fn recover_profiles(
        python: &std::path::Path,
        script: &std::path::Path,
        scope: Option<&str>,
    ) -> Result<(), String> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        let group = ProcessGroup::with_options(
            ProcessGroupOptions::default().max_memory(256 * 1024 * 1024),
        )
        .map_err(|e| e.to_string())?;
        let mut command = Command::new(python)
            .args(["-I", "-B", "-u"])
            .arg(script)
            .arg("--recover")
            .create_no_window()
            .stdin(Stdin::empty())
            .stderr(StdioMode::Null)
            .timeout(RECOVERY_EXECUTION_TIMEOUT)
            .output_buffer(OutputBufferPolicy::fail_loud(4).with_max_bytes(8192));
        if let Some(scope) = scope {
            command = command.arg(scope);
        }
        let output = runtime.block_on(async {
            let output = {
                let process = group.start(&command).await.map_err(|e| e.to_string())?;
                process.output_string().await.map_err(|e| e.to_string())
            };
            group
                .kill_all()
                .map_err(|_| "Profile recovery process tree could not be stopped")?;
            let deadline = Instant::now() + RECOVERY_DRAIN_TIMEOUT;
            loop {
                match group.members() {
                    Ok(members) if members.is_empty() => return output,
                    Ok(_) if Instant::now() < deadline => {
                        tokio::time::sleep(Duration::from_millis(20)).await;
                    }
                    Ok(_) => return Err("Profile recovery worker did not exit".into()),
                    Err(_) => return Err("Profile recovery exit could not be verified".into()),
                }
            }
        })?;
        if output.code() != Some(0) || output.timed_out() || output.truncated() {
            return Err("Automatic profile recovery failed".into());
        }
        let report: serde_json::Value = serde_json::from_str(output.stdout())
            .map_err(|_| "Invalid automatic recovery report")?;
        if report["type"] != "recovery"
            || report["schema"] != 1
            || report["retained"] != 0
            || report.get("capture_scope").map(serde_json::Value::as_str) != scope.map(Some)
            || report["recovered"].as_u64().is_none_or(|count| count > 256)
        {
            return Err("Automatic profile recovery has pending records".into());
        }
        Ok(())
    }

    /// Reconcile only receipts from a verified, drained capture process tree.
    pub fn recover_capture_profiles(
        scope: &str,
        scratch: &std::path::Path,
        python: &std::path::Path,
    ) -> Result<(), String> {
        if scope.len() != 32
            || !scope
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
        {
            return Err("Invalid capture recovery identity".into());
        }
        if !python.is_absolute() || !python.is_file() {
            return Err(
                "The managed Python runtime for capture profile recovery is unavailable".into(),
            );
        }
        let directory = tempfile::Builder::new()
            .prefix("capture-recovery-")
            .tempdir_in(scratch)
            .map_err(|_| "Cannot stage capture profile recovery")?;
        let script = directory.path().join("rehearsal_worker.py");
        std::fs::write(&script, include_bytes!("rehearsal_worker.py"))
            .map_err(|_| "Cannot stage capture profile recovery")?;
        recover_profiles(python, &script, Some(scope))?;
        directory
            .close()
            .map_err(|_| "Capture profile recovery files could not be removed".into())
    }

    impl RehearsalOwner {
        /// Starts the owned rehearsal runtime with the supplied configuration and Python runtime.
        /// Returns its owner, protocol transport and readiness receipt.
        /// # Errors
        /// Reports invalid configuration, unavailable runtime or unqualified startup/cleanup
        /// evidence.
        pub fn start(
            python: &std::path::Path,
            config: RehearsalConfig,
        ) -> Result<(Self, PipeTransport, RehearsalReady), CdpError> {
            if ACTIVE
                .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                .is_err()
            {
                return Err(CdpError("Another isolated rehearsal is active".into()));
            }
            let admission = Admission;
            if !python.is_absolute()
                || !python.is_file()
                || !matches!(
                    (config.schema, config.replay_manifest.is_some()),
                    (1, false) | (2 | 3, true)
                )
                || (config.attachments.is_some() && config.schema != 2)
                || !(5..=MAX_SESSION_SECONDS).contains(&config.seconds)
            {
                return Err(CdpError("Invalid isolated-browser setup".into()));
            }
            let encoded = serde_json::to_string(&config)
                .map_err(|_| CdpError("Invalid rehearsal configuration".into()))?;
            if encoded.len() > 1024 * 1024 {
                return Err(CdpError(
                    "Rehearsal configuration exceeds its budget".into(),
                ));
            }
            let folder = std::env::temp_dir().join(format!(
                "smart-jobseeker-rehearsal-worker-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_err(|_| CdpError("Clock unavailable".into()))?
                    .as_nanos()
            ));
            std::fs::create_dir(&folder)
                .map_err(|e| CdpError(format!("Cannot prepare rehearsal worker: {e}")))?;
            let script = folder.join("rehearsal_worker.py");
            if let Err(error) = std::fs::write(&script, include_bytes!("rehearsal_worker.py")) {
                let _ = std::fs::remove_dir(&folder);
                return Err(CdpError(format!(
                    "Cannot prepare rehearsal worker: {error}"
                )));
            }
            let python = python.to_owned();
            if let Err(error) = std::fs::write(
                folder.join("rehearsal_replay.py"),
                include_bytes!("rehearsal_replay.py"),
            ) {
                let _ = std::fs::remove_file(folder.join("rehearsal_replay.py"));
                let _ = std::fs::remove_file(&script);
                let _ = std::fs::remove_dir(&folder);
                return Err(CdpError(format!("Cannot prepare replay worker: {error}")));
            }
            let owned_folder = folder.clone();
            let lifetime = Duration::from_secs(config.seconds + 60);
            let (commands, mut command_rx) = command_queue::channel(4);
            let (events, event_rx) = mpsc::sync_channel(256);
            let (ready, startup) = mpsc::sync_channel(1);
            let state = Arc::new(Mutex::new(None));
            let worker_state = state.clone();
            let queued_bytes = Arc::new(AtomicUsize::new(0));
            let worker_bytes = queued_bytes.clone();
            #[cfg(test)]
            let recovery_delay = STARTUP_RECOVERY_DELAY.with(std::cell::Cell::take);
            let spawn = std::thread::Builder::new()
                .name("smart-jobseeker-rehearsal-owner".into())
                .spawn(move || {
                    let mut work = || -> Result<Option<SyncSender<Result<(), String>>>, String> {
                        let runtime = tokio::runtime::Builder::new_current_thread()
                            .enable_all()
                            .build()
                            .map_err(|e| e.to_string())?;
                        // ProcessKit constructs its line-stream timer eagerly,
                        // before the first poll inside block_on.
                        let _context = runtime.enter();
                        let group = ProcessGroup::with_options(
                            ProcessGroupOptions::default().max_memory(3 * 1024 * 1024 * 1024),
                        )
                        .map_err(|e| e.to_string())?;
                        let command = Command::new(&python).args(["-I", "-B", "-u"]);
                        // Only the rendered-workspace qualification uses two
                        // profiles under one admission and the same Job limit.
                        #[cfg(feature = "paired-ui-test")]
                        let command = if std::env::var("WAYPOINT_LIVE_REVIEW_UI").as_deref()==Ok("1")
                            && std::env::var("WAYPOINT_HISTORY_DRAFT_CONTAINED").as_deref()==Ok("1") {
                            command.arg(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                                .join("../../tools/qualify_ui_pair.py"))
                        } else { command };
                        let command = command.arg(&script)
                            .create_no_window()
                            .keep_stdin_open()
                            .stderr(StdioMode::Null)
                            .timeout(lifetime)
                            .output_buffer(
                                OutputBufferPolicy::fail_loud(MAX_SESSION_LINES)
                                    .with_max_bytes(MAX_SESSION_BYTES),
                            );
                        let mut process = runtime
                            .block_on(group.start(&command))
                            .map_err(|e| e.to_string())?;
                        let mut input =
                            process.take_stdin().ok_or("Rehearsal stdin unavailable")?;
                        let mut lines = process.stdout_lines().map_err(|e| e.to_string())?;
                        runtime.block_on(async {
                            tokio::time::timeout(SETUP_WRITE_TIMEOUT, input.write_line(&encoded))
                                .await
                                .map_err(|_| "Rehearsal setup write timed out")?
                                .map_err(|e| e.to_string())
                        })?;
                        let first = runtime.block_on(async {
                            tokio::time::timeout(READINESS_TIMEOUT, lines.next())
                                .await
                                .map_err(|_| "Rehearsal startup timed out")?
                                .ok_or("Rehearsal worker ended before readiness")
                        })?;
                        if first.len() > 8192 {
                            return Err("Invalid rehearsal readiness message".into());
                        }
                        let initial: serde_json::Value = serde_json::from_str(&first)
                            .map_err(|_| "Invalid rehearsal startup protocol")?;
                        if initial["type"] == "worker_error" {
                            return Err(format!(
                                "Rehearsal setup failed: {}",
                                initial["code"].as_str().unwrap_or("unknown")
                            ));
                        }
                        let evidence: RehearsalReady =
                            serde_json::from_value(initial).map_err(|_| {
                                "Rehearsal worker did not produce valid readiness evidence"
                            })?;
                        evidence.validate().map_err(|e| e.to_string())?;
                        if evidence.schema != config.schema
                            || evidence.entry != config.entry
                            || evidence.replay.as_ref().map(|r| r.manifest_sha256.as_str())
                                != config.replay_manifest.as_ref().and_then(|name| {
                                    config.content_files.get(name).map(String::as_str)
                                })
                        {
                            return Err("Readiness does not match the requested rehearsal".into());
                        }
                        if ready.send(Ok(evidence)).is_err() {
                            return Err("Rehearsal startup was abandoned".into());
                        }
                        let deadline = Instant::now() + lifetime;
                        let mut stopping: Option<(Instant, SyncSender<Result<(), String>>)> = None;
                        let mut clean = false;
                        loop {
                            if process.stdout_line_count() > MAX_SESSION_LINES
                                || process.stdout_bytes_seen() > MAX_SESSION_BYTES
                            {
                                return Err("Rehearsal session output budget exhausted".into());
                            }
                            if Instant::now() >= deadline {
                                return Err("Rehearsal session budget exhausted".into());
                            }
                            if stopping
                                .as_ref()
                                .is_some_and(|(deadline, _)| Instant::now() >= *deadline)
                            {
                                return Err("Rehearsal shutdown timed out".into());
                            }
                            // A command or a complete line wakes the relay immediately.
                            // Periodic checks also cover output without a complete line.
                            let next_check = stopping
                                .as_ref()
                                .map_or(deadline, |(stop, _)| deadline.min(*stop))
                                .min(Instant::now() + Duration::from_millis(250));
                            let activity = runtime.block_on(async {
                                tokio::select! {
                                    _ = tokio::time::sleep_until(next_check.into()) => RelayActivity::CheckBudgets,
                                    command = command_rx.recv() => RelayActivity::Command(command),
                                    line = lines.next() => RelayActivity::Output(line),
                                }
                            });
                            match activity {
                                RelayActivity::Command(Some(OwnerCommand::Send(message, reply))) => {
                                    let result = runtime.block_on(async {
                                        tokio::time::timeout(
                                            Duration::from_secs(2),
                                            input.write_line(&message),
                                        )
                                        .await
                                        .map_err(|_| {
                                            "Rehearsal command write timed out".to_string()
                                        })?
                                        .map_err(|e| e.to_string())
                                    });
                                    let failed = result.is_err();
                                    let _ = reply.send(result);
                                    if failed {
                                        return Err("Rehearsal command write failed".into());
                                    }
                                }
                                RelayActivity::Command(Some(OwnerCommand::Stop(reply))) => {
                                    runtime.block_on(async {
                                        tokio::time::timeout(
                                            Duration::from_secs(1),
                                            input.write_line("{\"op\":\"close\"}"),
                                        )
                                        .await
                                        .map_err(|_| "Rehearsal close write timed out")?
                                        .map_err(|e| e.to_string())
                                    })?;
                                    stopping =
                                        Some((Instant::now() + Duration::from_secs(6), reply));
                                }
                                RelayActivity::Command(None) => {
                                    return Err("Rehearsal owner disconnected".into())
                                }
                                RelayActivity::CheckBudgets => (),
                                RelayActivity::Output(None) => break,
                                RelayActivity::Output(Some(line)) => {
                                    if line.len() > MAX_FRAME {
                                        return Err("Rehearsal response exceeds its budget".into());
                                    }
                                    // Browser DOM responses use the CDP parser's own
                                    // bounded deeper decoder, not serde's default
                                    // recursion limit in this forwarding layer.
                                    let control: Option<serde_json::Value> = if line
                                        .starts_with("{\"type\":")
                                    {
                                        Some(
                                            serde_json::from_str(&line)
                                                .map_err(|_| "Invalid rehearsal control message")?,
                                        )
                                    } else {
                                        None
                                    };
                                    match control.as_ref().and_then(|v| v["type"].as_str()) {
                                        Some("closed") => {
                                            clean = control
                                                .as_ref()
                                                .is_some_and(|v| v["cleanup_complete"] == true)
                                        }
                                        Some("worker_error") => {
                                            return Err(format!(
                                                "Rehearsal worker failed: {}",
                                                control
                                                    .as_ref()
                                                    .and_then(|v| v["code"].as_str())
                                                    .unwrap_or("unknown")
                                            ))
                                        }
                                        _ => {
                                            let size = line.len();
                                            if worker_bytes
                                                .try_update(
                                                    Ordering::AcqRel,
                                                    Ordering::Acquire,
                                                    |used| {
                                                        used.checked_add(size)
                                                            .filter(|n| *n <= 64 * 1024 * 1024)
                                                    },
                                                )
                                                .is_err()
                                            {
                                                return Err(
                                                    "Rehearsal event byte budget exhausted".into(),
                                                );
                                            }
                                            if let Err(error) = events.try_send(line) {
                                                worker_bytes.fetch_sub(size, Ordering::AcqRel);
                                                return Err(match error {
                                                    mpsc::TrySendError::Full(_) => {
                                                        "Rehearsal event budget exhausted"
                                                    }
                                                    mpsc::TrySendError::Disconnected(_) => {
                                                        "Rehearsal event consumer disconnected"
                                                    }
                                                }
                                                .into());
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        let outcome = runtime.block_on(async {
                            tokio::time::timeout(Duration::from_secs(2), process.wait())
                                .await
                                .map_err(|_| "Rehearsal exit timed out")?
                                .map_err(|e| e.to_string())
                        })?;
                        if !clean || outcome.code() != Some(0) {
                            return Err("Rehearsal cleanup or worker exit was incomplete".into());
                        }
                        if let Some((_, reply)) = stopping {
                            Ok(Some(reply))
                        } else {
                            failure(
                                &worker_state,
                                "Rehearsal browser ended without a close request",
                            );
                            Ok(None)
                        }
                    };
                    let (completed, rejected) = match work() {
                        Ok(reply) => (reply, None),
                        Err(mut error) => {
                            failure(&worker_state, error.clone());
                            #[cfg(test)]
                            std::thread::sleep(recovery_delay);
                            // The old process group has already dropped and closed
                            // its owned tree. A fresh bounded worker queries durable
                            // identities; it never kills by an old PID.
                            if let Err(recovery) = recover_after_failure(&python, &script) {
                                error.push_str("; ");
                                error.push_str(&recovery);
                                if let Ok(mut slot) = worker_state.lock() {
                                    *slot = Some(error.clone());
                                }
                            }
                            (None, Some(error))
                        }
                    };
                    // Only this newly created controller directory is removed here.
                    // The worker owns its separate AppContainer profile lifecycle.
                    let _ = std::fs::remove_file(owned_folder.join("rehearsal_worker.py"));
                    let _ = std::fs::remove_file(owned_folder.join("rehearsal_replay.py"));
                    let _ = std::fs::remove_dir(&owned_folder);
                    // Both Close and a rejected startup must permit the caller
                    // to retry after the owner releases its admission.
                    drop(admission);
                    if let Some(error) = rejected {
                        let _ = ready.try_send(Err(error));
                    }
                    if let Some(reply) = completed {
                        let _ = reply.send(Ok(()));
                    }
                });
            if let Err(error) = spawn {
                let _ = std::fs::remove_file(folder.join("rehearsal_worker.py"));
                let _ = std::fs::remove_file(folder.join("rehearsal_replay.py"));
                let _ = std::fs::remove_dir(&folder);
                return Err(CdpError(format!("Cannot start rehearsal owner: {error}")));
            }
            let mut owner = Self {
                commands: Some(commands.clone()),
                failure: state.clone(),
                replay_isolation: None,
            };
            let evidence = match startup.recv_timeout(STARTUP_RESULT_TIMEOUT) {
                Ok(Ok(evidence)) => evidence,
                Ok(Err(error)) => {
                    // The owner has already retired and reported its outcome.
                    owner.commands = None;
                    return Err(CdpError(error));
                }
                Err(_) => {
                    let _ = owner.shutdown();
                    return Err(CdpError("Rehearsal startup did not complete".into()));
                }
            };
            if evidence.schema == 2 {
                owner.replay_isolation = Some((evidence.clone(), 0));
            }
            Ok((
                owner,
                PipeTransport {
                    commands,
                    events: event_rx,
                    failure: state,
                    queued_bytes,
                },
                evidence,
            ))
        }

        /// Checks the supplied replay report against the retained admission and prior isolation
        /// sample, updating that sample after a successful check.
        /// # Errors
        /// Rejects unavailable or inconsistent replay isolation evidence.
        pub(crate) fn verify_replay_report(
            &mut self,
            report: &serde_json::Value,
        ) -> Result<(), CdpError> {
            let Some((admission, sample)) = self.replay_isolation.as_mut() else {
                return Err(CdpError("Replay isolation evidence is unavailable".into()));
            };
            *sample = admission.verify_replay_isolation(report, *sample)?;
            Ok(())
        }

        /// Requests the owned runtime to stop and waits for its cleanup acknowledgement. Returns
        /// without a new request if the command channel was already taken.
        /// # Errors
        /// Reports unavailable owner or absent/failed cleanup acknowledgement.
        pub fn shutdown(&mut self) -> Result<(), CdpError> {
            let Some(commands) = self.commands.take() else {
                return Ok(());
            };
            let (reply, received) = mpsc::sync_channel(1);
            commands
                .try_send(OwnerCommand::Stop(reply))
                .map_err(|_| cleanup_error(&self.failure, "Rehearsal owner is unavailable"))?;
            received
                .recv_timeout(Duration::from_secs(8))
                .map_err(|_| cleanup_error(&self.failure, "Rehearsal cleanup was not confirmed"))?
                .map_err(CdpError)
        }
    }

    impl Drop for RehearsalOwner {
        fn drop(&mut self) {
            if let Err(error) = self.shutdown() {
                eprintln!("Isolated browser cleanup: {error}");
            }
            // The owner thread alone removes its controller after recovery.
            // Removing the embedded script here could race that operation.
        }
    }

    impl PipeTransport {
        fn check(&self) -> Result<(), CdpError> {
            match self.failure.lock() {
                Ok(state) => state
                    .as_ref()
                    .map_or(Ok(()), |error| Err(CdpError(error.clone()))),
                Err(_) => Err(CdpError("Rehearsal state unavailable".into())),
            }
        }
        /// Queues a bounded protocol message to the owned runtime and waits for delivery to its
        /// transport to be acknowledged.
        /// # Errors
        /// Rejects failed owner state, oversized message, unavailable queue or absent/failed
        /// acknowledgement.
        pub fn send(&mut self, message: String) -> Result<(), CdpError> {
            self.check()?;
            if message.len() > MAX_FRAME {
                return Err(CdpError("Rehearsal command exceeds its budget".into()));
            }
            let (reply, response) = mpsc::sync_channel(1);
            self.commands
                .try_send(OwnerCommand::Send(message, reply))
                .map_err(|_| CdpError("Rehearsal command queue unavailable".into()))?;
            response
                .recv_timeout(Duration::from_secs(3))
                .map_err(|_| CdpError("Rehearsal command was not acknowledged".into()))?
                .map_err(CdpError)
        }
        /// Receives one queued protocol message within the supplied duration. None indicates a
        /// timeout, not closure.
        /// # Errors
        /// Reports failed owner state or closed protocol transport.
        pub fn receive(&mut self, timeout: Duration) -> Result<Option<String>, CdpError> {
            self.check()?;
            match self.events.recv_timeout(timeout) {
                Ok(value) => {
                    self.queued_bytes.fetch_sub(value.len(), Ordering::AcqRel);
                    self.check()?;
                    Ok(Some(value))
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    self.check()?;
                    Ok(None)
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    self.check()?;
                    Err(CdpError("Rehearsal protocol connection closed".into()))
                }
            }
        }
    }

    #[cfg(test)]
    mod qualification {
        use super::*;

        #[test]
        #[ignore = "explicit isolated engine and fictional snapshot; rejects before browser launch"]
        fn startup_refusal_releases_admission_before_return() {
            let (mut config, folder, python) =
                crate::capture_session::qualification::qualification_config();
            assert!(config.engine_files.remove("icudtl.dat").is_some());
            // Recovery can take longer than the ordinary close reply window.
            STARTUP_RECOVERY_DELAY.with(|delay| delay.set(Duration::from_secs(9)));

            let refusal = RehearsalOwner::start(&python, config.clone())
                .err()
                .expect("The incomplete engine inventory must be refused");
            let released = !ACTIVE.load(Ordering::Acquire);
            let prefix = format!("smart-jobseeker-rehearsal-worker-{}-", std::process::id());
            let pending_controllers = std::fs::read_dir(std::env::temp_dir())
                .unwrap()
                .map(|entry| entry.unwrap().file_name())
                .filter(|name| name.to_string_lossy().starts_with(&prefix))
                .count();
            crate::rehearsal_capture::write_new(
                &folder,
                "startup-refusal.private.json",
                &serde_json::to_vec(&serde_json::json!({
                    "failure": refusal.0, "admission_released": released,
                    "pending_controllers": pending_controllers,
                }))
                .unwrap(),
            )
            .unwrap();

            // Let an older controller release its job even if the observation
            // above demonstrated that it returned to the caller too soon.
            let deadline = Instant::now() + PROFILE_RECOVERY_TIMEOUT + Duration::from_secs(2);
            while ACTIVE.load(Ordering::Acquire) && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(20));
            }
            assert_eq!(
                refusal.0,
                "Rehearsal setup failed: source_inventory_mismatch"
            );
            assert!(released && pending_controllers == 0);
            let retry = RehearsalOwner::start(&python, config)
                .err()
                .expect("The same engine inventory must still be refused");
            assert_eq!(retry.0, refusal.0);
            assert!(!ACTIVE.load(Ordering::Acquire));
        }

        #[test]
        #[ignore = "explicit isolated engine and fictional snapshot; immediate session reuse"]
        fn confirmed_shutdown_releases_admission_before_return() {
            let (config, folder, python) =
                crate::capture_session::qualification::qualification_config();
            let mut samples = Vec::new();
            for _ in 0..3 {
                let (mut owner, pipe, ready) =
                    RehearsalOwner::start(&python, config.clone()).unwrap();
                assert!(ready.appcontainer && ready.capabilities == 0);
                assert!(ACTIVE.load(Ordering::Acquire));
                assert!(RehearsalOwner::start(&python, config.clone()).is_err());
                let closed = owner.shutdown();
                let released = !ACTIVE.load(Ordering::Acquire);
                samples.push(
                    serde_json::json!({"closed":closed.is_ok(),"admission_released":released}),
                );
                // Retain each observation before an assertion can terminate the run.
                crate::rehearsal_capture::write_new(
                    &folder,
                    &format!("shutdown-reuse-{}.private.json", samples.len()),
                    &serde_json::to_vec(&samples).unwrap(),
                )
                .unwrap();
                closed.unwrap();
                assert!(released, "Successful Close retained the session admission");
                drop(pipe);
            }
        }

        #[test]
        #[ignore = "requires an explicitly supplied headless engine and fictional snapshot"]
        fn consumer_failure_recovers_the_profile_before_releasing_admission() {
            let root = std::fs::canonicalize(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"),
            )
            .unwrap();
            let file = std::fs::canonicalize(
                std::env::var_os("WAYPOINT_REHEARSAL_CONFIG")
                    .expect("explicit fictional configuration"),
            )
            .unwrap();
            assert!(file.starts_with(root));
            let bytes = std::fs::read(file).unwrap();
            assert!(bytes.len() <= 1024 * 1024);
            assert_eq!(
                waypoint_domain::sha256_hex(&bytes),
                std::env::var("WAYPOINT_REHEARSAL_CONFIG_SHA256").unwrap()
            );
            let config: RehearsalConfig = serde_json::from_slice(&bytes).unwrap();
            let python = PathBuf::from(
                std::env::var_os("WAYPOINT_REHEARSAL_PYTHON").expect("explicit Python"),
            );
            let (mut owner, pipe, ready) = RehearsalOwner::start(&python, config).unwrap();
            let folder = ready.content_root.parent().unwrap().to_owned();
            let receipt = folder
                .ancestors()
                .nth(3)
                .unwrap()
                .join("SmartJobseeker/rehearsal-state-v1")
                .join(format!(
                    "{}.json",
                    ready
                        .profile_name
                        .strip_prefix("SmartJobseeker.Rehearsal.")
                        .unwrap()
                ));
            assert!(
                folder.is_dir() && receipt.is_file(),
                "missing live cleanup baseline"
            );
            let failure = pipe.failure.clone();
            let commands = pipe.commands.clone();
            drop(pipe.events);
            owner.commands.take(); // Simulate losing the consumer, not normal Close.
            let (reply, acknowledged) = mpsc::sync_channel(1);
            commands
                .try_send(OwnerCommand::Send(
                    r#"{"id":1,"method":"Browser.getVersion","params":{}}"#.into(),
                    reply,
                ))
                .unwrap();
            acknowledged
                .recv_timeout(Duration::from_secs(3))
                .unwrap()
                .unwrap();
            let deadline = Instant::now() + Duration::from_secs(22);
            while ACTIVE.load(Ordering::Acquire) && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(20));
            }
            assert!(
                !ACTIVE.load(Ordering::Acquire),
                "failure recovery did not finish"
            );
            let failure = failure.lock().unwrap().clone().unwrap();
            assert!(failure.contains("consumer disconnected"), "{failure}");
            assert!(
                !failure.contains("recovery failed") && !failure.contains("pending records"),
                "{failure}"
            );
            assert!(
                !folder.exists() && !receipt.exists(),
                "failure retained owned profile data"
            );
        }
    }
}

#[cfg(windows)]
pub use windows::recover_capture_profiles;
#[cfg(windows)]
pub(crate) use windows::{PipeTransport, RehearsalOwner};

#[cfg(test)]
mod tests {
    use super::*;

    fn isolation() -> serde_json::Value {
        serde_json::json!({"loopback_exempt":false,"ipv4":"connection_timed_out","ipv6":"access_denied"})
    }

    fn replay_admission() -> serde_json::Value {
        serde_json::json!({"type":"ready","schema":2,"appcontainer":true,"capabilities":0,
            "network_isolation":isolation(),
            "pid":1,"content_root":std::env::temp_dir(),"entry":"index.html","entry_url":"https://fixture.invalid/form#application",
            "profile_name":"SmartJobseeker.Rehearsal.0123456789abcdef0123456789abcdef","job_memory_limit":2147483648u64,
            "recovered_profiles":0,"recovery_pending":0,"replay":{"manifest_sha256":"a".repeat(64),"resources":8}})
    }

    #[test]
    fn readiness_rejects_capabilities_and_unrelated_profile_identities() {
        let good = serde_json::json!({"type":"ready","schema":1,"appcontainer":true,"capabilities":0,
            "network_isolation":isolation(),
            "pid":1,"content_root":std::env::temp_dir(),"entry":"index.html","entry_url":"file:///fictional/index.html",
            "profile_name":"SmartJobseeker.Rehearsal.0123456789abcdef0123456789abcdef","job_memory_limit":2147483648u64,
            "recovered_profiles":0,"recovery_pending":0});
        assert!(serde_json::from_value::<RehearsalReady>(good.clone())
            .unwrap()
            .validate()
            .is_ok());
        for (key, value) in [
            ("capabilities", serde_json::json!(1)),
            ("appcontainer", serde_json::json!(false)),
            ("profile_name", serde_json::json!("unrelated")),
            ("pid", serde_json::json!(0)),
        ] {
            let mut changed = good.clone();
            changed[key] = value;
            assert!(serde_json::from_value::<RehearsalReady>(changed)
                .unwrap()
                .validate()
                .is_err());
        }
    }
    #[test]
    fn replay_readiness_requires_bound_manifest_https_and_exact_mode() {
        let good = replay_admission();
        assert!(serde_json::from_value::<RehearsalReady>(good.clone())
            .unwrap()
            .validate()
            .is_ok());
        for (key, value) in [
            ("schema", serde_json::json!(1)),
            ("replay", serde_json::Value::Null),
            (
                "entry_url",
                serde_json::json!("http://fixture.invalid/form"),
            ),
            (
                "entry_url",
                serde_json::json!("file:///fictional/index.html"),
            ),
            (
                "entry_url",
                serde_json::json!("https://fixture.invalid:444/form"),
            ),
        ] {
            let mut changed = good.clone();
            changed[key] = value;
            assert!(serde_json::from_value::<RehearsalReady>(changed)
                .unwrap()
                .validate()
                .is_err());
        }
        for (key, value) in [
            ("manifest_sha256", serde_json::json!("bad")),
            ("resources", serde_json::json!(0)),
            ("resources", serde_json::json!(513)),
        ] {
            let mut changed = good.clone();
            changed["replay"][key] = value;
            assert!(serde_json::from_value::<RehearsalReady>(changed)
                .unwrap()
                .validate()
                .is_err());
        }
    }

    #[test]
    fn replay_report_requires_fresh_policy_evidence_from_its_browser_and_archive() {
        use serde_json::json;

        let ready: RehearsalReady = serde_json::from_value(replay_admission()).unwrap();
        let report = json!({
            "schema":1,"mode":"offline_response_replay","network_isolation":isolation(),
            "isolation_recheck":{"profile_name":ready.profile_name,"browser_pid":ready.pid,
                "manifest_sha256":"a".repeat(64),"loopback_exempt":false,"sample":10}
        });
        assert_eq!(ready.verify_replay_isolation(&report, 9).unwrap(), 10);
        assert!(ready.verify_replay_isolation(&report, 10).is_err());
        assert!(ready.verify_replay_isolation(&report, 11).is_err());
        for (pointer, replacement) in [
            ("/schema", json!(2)),
            ("/mode", json!("resource_discovery")),
            ("/network_isolation/ipv4", json!("access_denied")),
            ("/isolation_recheck", serde_json::Value::Null),
            ("/isolation_recheck/profile_name", json!("another profile")),
            ("/isolation_recheck/browser_pid", json!(2)),
            ("/isolation_recheck/manifest_sha256", json!("b".repeat(64))),
            ("/isolation_recheck/loopback_exempt", json!(true)),
            ("/isolation_recheck/sample", json!("10")),
        ] {
            let mut invalid = report.clone();
            *invalid.pointer_mut(pointer).unwrap() = replacement;
            assert!(
                ready.verify_replay_isolation(&invalid, 9).is_err(),
                "{pointer}"
            );
        }
    }

    #[test]
    fn readiness_requires_native_loopback_observation_and_no_exception() {
        let good = serde_json::json!({"type":"ready","schema":1,"appcontainer":true,"capabilities":0,
            "network_isolation":{"loopback_exempt":false,"ipv4":"access_denied","ipv6":"loopback_unavailable"},
            "pid":1,"content_root":std::env::temp_dir(),"entry":"index.html","entry_url":"file:///fictional/index.html",
            "profile_name":"SmartJobseeker.Rehearsal.0123456789abcdef0123456789abcdef","job_memory_limit":2147483648u64,
            "recovered_profiles":0,"recovery_pending":0});
        assert!(serde_json::from_value::<RehearsalReady>(good.clone())
            .unwrap()
            .validate()
            .is_ok());
        for observation in [
            serde_json::Value::Null,
            serde_json::json!({"loopback_exempt":true,"ipv4":"access_denied","ipv6":"access_denied"}),
            serde_json::json!({"loopback_exempt":false,"ipv4":"loopback_unavailable","ipv6":"access_denied"}),
            serde_json::json!({"loopback_exempt":false,"ipv4":"connection_refused","ipv6":"access_denied"}),
        ] {
            let mut changed = good.clone();
            changed["network_isolation"] = observation;
            assert!(serde_json::from_value::<RehearsalReady>(changed)
                .and_then(|ready| ready.validate().map_err(serde::de::Error::custom))
                .is_err());
        }
    }
}
