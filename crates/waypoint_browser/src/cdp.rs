//! Minimal Chrome DevTools Protocol transport.
//!
//! Scope is deliberately small: launch a browser with a private profile, talk
//! WebSocket to it, and issue protocol calls. All protocol *semantics* live in
//! `lib.rs`; keeping the transport boring makes the driver auditable.
//!
//! Notable choices:
//! - The debugging port is discovered from the browser's own
//!   `DevToolsActivePort` file rather than picked by us, so there is no port
//!   race and no fixed port for another process to target.
//! - The profile directory is a private temp dir, so the user's real browser
//!   profile (cookies, sessions) is never touched or exposed.
//! - Flat sessions: every call carries the `sessionId` of the page we own.

mod node_resolution;

use std::net::TcpStream;
use std::path::{Path, PathBuf};
#[cfg(not(windows))]
use std::process::Child;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{json, Value};
use tungstenite::{Message, WebSocket};

#[cfg(windows)]
const ISOLATED_TEST_BROWSER_ONLY: &str = "WAYPOINT_ISOLATED_BROWSER_TESTS_ONLY";
#[cfg(windows)]
const ISOLATED_TEST_BROWSER_REQUIRED: &str =
    "Windows desktop tests require the isolated browser rehearsal";

// Only the DOM reply may use the deeper decoder, and only after a lexical
// nesting check. The separate bounded stack avoids exhausting the caller's
// stack during parsing; other uses of Value still require the depth ceiling.
const MAX_DOM_JSON_DEPTH: usize = 224;
fn bounded_json_depth(raw: &str, limit: usize) -> bool {
    let mut depth = 0usize;
    let mut string = false;
    let mut escaped = false;
    for byte in raw.bytes() {
        if string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                string = false;
            }
        } else {
            match byte {
                b'"' => string = true,
                b'{' | b'[' => {
                    depth += 1;
                    if depth > limit {
                        return false;
                    }
                }
                b'}' | b']' => {
                    let Some(next) = depth.checked_sub(1) else {
                        return false;
                    };
                    depth = next;
                }
                _ => {}
            }
        }
    }
    !string && depth == 0
}

fn parse_protocol_message(raw: &str, allow_deeper_dom: bool) -> Result<Value, String> {
    match serde_json::from_str(raw) {
        Ok(value) => Ok(value),
        Err(error)
            if allow_deeper_dom && error.to_string().contains("recursion limit exceeded") =>
        {
            if raw.len() > MAX_PROTOCOL_MESSAGE || !bounded_json_depth(raw, MAX_DOM_JSON_DEPTH) {
                return Err("browser response exceeds the bounded DOM nesting limit".into());
            }
            std::thread::scope(|scope| {
                std::thread::Builder::new()
                    .name("waypoint-dom-decode".into())
                    .stack_size(8 * 1024 * 1024)
                    .spawn_scoped(scope, || {
                        let mut decoder = serde_json::Deserializer::from_str(raw);
                        decoder.disable_recursion_limit();
                        let value = Value::deserialize(&mut decoder).map_err(|e| e.to_string())?;
                        decoder.end().map_err(|e| e.to_string())?;
                        Ok(value)
                    })
                    .map_err(|_| "could not start bounded DOM decoder".to_owned())?
                    .join()
                    .map_err(|_| "bounded DOM decoder failed".to_owned())?
            })
        }
        Err(error) => Err(error.to_string()),
    }
}

pub type Ws = WebSocket<tungstenite::stream::MaybeTlsStream<TcpStream>>;
const MAX_PROTOCOL_MESSAGE: usize = 16 * 1024 * 1024;
const MAX_EVENT_BYTES: usize = 64 * 1024;
const MAX_EVENTS: usize = 64;

#[derive(Debug)]
pub struct CdpError(pub String);

/// Result of a bounded servicing window; neither outcome means interception is
/// active after the method returns.
#[derive(Debug, PartialEq, Eq)]
pub struct PauseServiceOutcome {
    pub rejected: usize,
    pub budget_exhausted: bool,
    pub pending: usize,
}

/// Stable discovery failure, separate from errors while starting a browser.
pub const NO_BROWSER: &str = "no Chromium-family browser found (Edge/Chrome/Chromium)";

impl std::fmt::Display for CdpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for CdpError {}

fn err<T>(m: impl Into<String>) -> Result<T, CdpError> {
    Err(CdpError(m.into()))
}

fn candidate_binaries(
    explicit: Option<PathBuf>,
    root: Option<&Path>,
    discovered: Vec<PathBuf>,
) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(path) = explicit {
        candidates.push(path);
    }
    // Explicit overrides win; the app-private engine precedes optional host
    // browsers so a clean machine and an upgraded host use the same default.
    if let Some(root) = root {
        candidates.push(root.join("dependencies/chromium/chrome-headless-shell.exe"));
        candidates.push(root.join("dependencies/chromium/chrome.exe"));
    }
    candidates.extend(discovered);
    let mut found: Vec<PathBuf> = Vec::new();
    for path in candidates {
        if path.is_file()
            && !found
                .iter()
                .any(|existing| same_binary_path(existing, &path))
        {
            found.push(path);
        }
    }
    found.truncate(12);
    found
}

fn same_binary_path(first: &Path, second: &Path) -> bool {
    #[cfg(windows)]
    {
        first.to_string_lossy().replace('/', "\\").to_lowercase()
            == second.to_string_lossy().replace('/', "\\").to_lowercase()
    }
    #[cfg(not(windows))]
    {
        first == second
    }
}

fn candidate_budget(remaining: Duration, index: usize, total: usize) -> Duration {
    if index + 1 == total {
        return remaining;
    }
    let reserve = (remaining / 2).min(Duration::from_secs(5));
    ((remaining - reserve) / (total - index - 1) as u32).min(Duration::from_secs(5))
}

#[cfg(windows)]
fn parse_registered_browser(output: &[u8], expected_name: &str) -> Option<PathBuf> {
    let text = std::str::from_utf8(output).ok()?;
    let mut candidates = text.lines().filter_map(|line| {
        let (prefix, value) = line.split_once("REG_SZ")?;
        if prefix.trim().is_empty() || !value.starts_with(char::is_whitespace) {
            return None;
        }
        let value = value.trim().trim_matches('"');
        if value.is_empty() || value.chars().any(char::is_control) {
            return None;
        }
        let path = PathBuf::from(value);
        (path.is_absolute()
            && path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.eq_ignore_ascii_case(expected_name)))
        .then_some(path)
    });
    let candidate = candidates.next()?;
    if candidates.next().is_some() {
        None
    } else {
        Some(candidate)
    }
}

/// Query only fixed Windows App Paths entries. Each OS process has a short
/// deadline and a bounded output reader; no shell or browser profile is used.
#[cfg(windows)]
fn registered_browsers() -> Vec<PathBuf> {
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    let Some(system_root) = std::env::var_os("SystemRoot") else {
        return Vec::new();
    };
    let reg = PathBuf::from(system_root).join("System32/reg.exe");
    if !reg.is_file() {
        return Vec::new();
    }
    let mut paths = Vec::new();
    for hive in ["HKCU", "HKLM"] {
        for name in ["msedge.exe", "chrome.exe", "chromium.exe"] {
            let key = format!(r"{hive}\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{name}");
            let Ok(mut child) = Command::new(&reg)
                .args(["query", &key, "/ve"])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .creation_flags(0x08000000)
                .spawn()
            else {
                continue;
            };
            let Some(stdout) = child.stdout.take() else {
                let _ = child.kill();
                continue;
            };
            let (sender, receiver) = std::sync::mpsc::channel();
            // Discovery is optional: stop the query and skip this entry
            // if the bounded reader cannot be launched.
            if std::thread::Builder::new()
                .name("browser-registry-reader".into())
                .spawn(move || {
                    let mut data = Vec::new();
                    let result = stdout.take(16 * 1024).read_to_end(&mut data).map(|_| data);
                    let _ = sender.send(result);
                })
                .is_err()
            {
                let _ = child.kill();
                continue;
            }
            let deadline = Instant::now() + Duration::from_millis(800);
            let success = loop {
                match child.try_wait() {
                    Ok(Some(status)) => break status.success(),
                    Ok(None) if Instant::now() < deadline => {
                        std::thread::sleep(Duration::from_millis(10))
                    }
                    _ => {
                        let _ = child.kill();
                        break false;
                    }
                }
            };
            if success {
                if let Ok(Ok(data)) = receiver.recv_timeout(Duration::from_millis(100)) {
                    if let Some(path) = parse_registered_browser(&data, name) {
                        paths.push(path);
                    }
                }
            }
        }
    }
    paths
}

/// A browser process owned by us, with a private profile.
pub struct BrowserProcess {
    child: OwnedBrowserChild,
    shutdown_result: Option<Result<(), String>>,
    pub port: u16,
    pub ws_url: String,
    pub user_data_dir: PathBuf,
}

#[derive(Debug)]
enum BrowserLaunchError {
    Startup(String),
    Cleanup { startup: String, cleanup: String },
}

impl BrowserLaunchError {
    fn after_cleanup(startup: String, result: Result<(), String>) -> Self {
        match result {
            Ok(()) => Self::Startup(startup),
            Err(cleanup) => Self::Cleanup { startup, cleanup },
        }
    }
}

struct BrowserProfile {
    directory: tempfile::TempDir,
    canonical: PathBuf,
}

impl BrowserProfile {
    fn create(parent: &Path) -> Result<Self, String> {
        let expected_parent = parent
            .canonicalize()
            .map_err(|error| format!("Cannot identify the browser profile parent: {error}"))?;
        let mut directory = tempfile::Builder::new()
            .prefix("waypoint-profile-")
            .tempdir_in(parent)
            .map_err(|error| format!("Cannot create a private browser profile: {error}"))?;
        directory.disable_cleanup(true);
        let canonical = directory
            .path()
            .canonicalize()
            .map_err(|error| format!("Cannot identify the private browser profile: {error}"))?;
        if canonical.parent() != Some(expected_parent.as_path()) {
            return Err("The browser profile changed during creation".into());
        }
        directory.disable_cleanup(false);
        Ok(Self {
            directory,
            canonical,
        })
    }

    fn path(&self) -> &Path {
        self.directory.path()
    }

    /// Removes this profile after confirming that its original directory is
    /// still at the owned path. A missing directory is already clean.
    fn remove(&self) -> std::io::Result<()> {
        let metadata = match self.path().symlink_metadata() {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if metadata.file_attributes() & 0x400 != 0 {
                return Err(std::io::Error::other(
                    "The private browser profile became a reparse point",
                ));
            }
        }
        if !metadata.is_dir() || self.path().canonicalize()? != self.canonical {
            return Err(std::io::Error::other(
                "The private browser profile changed before cleanup",
            ));
        }
        std::fs::remove_dir_all(self.path())
    }

    /// Closes this profile after its browser has exited. Brief Windows file
    /// locks are retried within the owner deadline. Returns a cleanup error
    /// if the directory has changed or remains unavailable.
    fn close(mut self) -> Result<(), String> {
        self.directory.disable_cleanup(true);
        let result = self.remove();
        #[cfg(windows)]
        let result = {
            let deadline = Instant::now() + Duration::from_millis(750);
            let mut result = result;
            // ERROR_SHARING_VIOLATION and ERROR_LOCK_VIOLATION are temporary
            // while the operating system releases the drained profile files.
            while let Some(32 | 33) = result.as_ref().err().and_then(std::io::Error::raw_os_error) {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    break;
                }
                std::thread::sleep(remaining.min(Duration::from_millis(25)));
                result = self.remove();
            }
            result
        };
        result.map_err(|error| {
            format!(
                "Could not remove the private browser profile at {}: {error}",
                self.path().display()
            )
        })
    }
}

#[cfg(not(windows))]
struct OwnedBrowserChild {
    child: Child,
    profile: Option<BrowserProfile>,
}

#[cfg(not(windows))]
impl OwnedBrowserChild {
    fn spawn(
        command: &mut Command,
        _timeout: Duration,
        mut profile: BrowserProfile,
    ) -> Result<Self, BrowserLaunchError> {
        let child = command
            .spawn()
            .map_err(|error| BrowserLaunchError::Startup(error.to_string()))?;
        profile.directory.disable_cleanup(true);
        Ok(Self {
            child,
            profile: Some(profile),
        })
    }
    fn exited(&mut self) -> Result<bool, String> {
        self.child
            .try_wait()
            .map(|status| status.is_some())
            .map_err(|e| e.to_string())
    }
    fn stop(&mut self) -> Result<(), String> {
        if !self.exited()? {
            self.child.kill().map_err(|error| error.to_string())?;
        }
        self.child.wait().map_err(|error| error.to_string())?;
        self.profile.take().map_or(Ok(()), BrowserProfile::close)
    }
}

#[cfg(windows)]
type BrowserStatusReply = std::sync::mpsc::Sender<Result<Vec<u32>, String>>;

#[cfg(windows)]
struct OwnedBrowserChild {
    pid: Option<u32>,
    checks: Option<std::sync::mpsc::Sender<BrowserStatusReply>>,
    completion: std::sync::mpsc::Receiver<Result<(), String>>,
    worker: Option<std::thread::JoinHandle<()>>,
}

#[cfg(all(windows, test))]
thread_local! {
    static TEST_OWNER_READY_DELAY_MS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

#[cfg(windows)]
fn owned_group_command(command: &Command) -> processkit::Command {
    use processkit::{Command as GroupCommand, Stdin, StdioMode};
    let program = command.get_program().to_owned();
    let args: Vec<_> = command.get_args().map(std::ffi::OsStr::to_owned).collect();
    let environment: Vec<_> = command
        .get_envs()
        .map(|(key, value)| (key.to_owned(), value.map(std::ffi::OsStr::to_owned)))
        .collect();
    let current_dir = command.get_current_dir().map(std::path::Path::to_owned);
    let mut command = GroupCommand::new(program)
        .args(args)
        .stdin(Stdin::empty())
        .stdout(StdioMode::Null)
        .stderr(StdioMode::Null)
        .create_no_window();
    for (key, value) in environment {
        command = match value {
            Some(value) => command.env(key, value),
            None => command.env_remove(key),
        };
    }
    if let Some(folder) = current_dir {
        command = command.current_dir(folder);
    }
    command
}

#[cfg(windows)]
impl OwnedBrowserChild {
    fn spawn(
        command: &mut Command,
        timeout: Duration,
        mut profile: BrowserProfile,
    ) -> Result<Self, BrowserLaunchError> {
        use processkit::ProcessGroup;
        let command = owned_group_command(command);
        let (checks, receiver) = std::sync::mpsc::channel::<BrowserStatusReply>();
        let (ready, started) = std::sync::mpsc::sync_channel(1);
        let (completed, completion) = std::sync::mpsc::sync_channel(1);
        #[cfg(test)]
        let delay = TEST_OWNER_READY_DELAY_MS.with(|value| value.replace(0));
        let worker = std::thread::Builder::new()
            .name("waypoint-browser-owner".into())
            .spawn(move || {
                let setup = || -> Result<_, String> {
                    let runtime = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| e.to_string())?;
                    let group = ProcessGroup::new().map_err(|e| e.to_string())?;
                    Ok((runtime, group))
                };
                let (runtime, group) = match setup() {
                    Ok(owned) => owned,
                    Err(error) => {
                        let _ = ready.send(Err(error));
                        let _ = completed.send(profile.close());
                        return;
                    }
                };
                // A dropped owner must retain the profile unless the job has
                // drained. Only the worker can perform its verified removal.
                profile.directory.disable_cleanup(true);
                let process = match runtime.block_on(group.start(&command)) {
                    Ok(process) => Some(process),
                    Err(error) => {
                        let _ = ready.send(Err(error.to_string()));
                        None
                    }
                };
                let mut root_identity = None;
                if let Some(process) = &process {
                    if let Some(pid) = process.pid() {
                        let creation_time = processkit::process_info(pid)
                            .ok()
                            .flatten()
                            .and_then(|info| info.start_time())
                            .filter(|time| *time > 0);
                        root_identity = Some((pid, creation_time));
                        #[cfg(test)]
                        if delay != 0 {
                            std::thread::sleep(Duration::from_millis(delay));
                        }
                        if ready.send(Ok(pid)).is_ok() {
                            for reply in receiver {
                                let state = group.members().map_err(|error| error.to_string());
                                let _ = reply.send(state);
                            }
                        }
                    } else {
                        let _ = ready.send(Err("Browser process identity unavailable".into()));
                    }
                }
                let stopped = drain_browser_job(&runtime, group, process, root_identity);
                drop(runtime);
                let _ = completed.send(stopped.and_then(|()| profile.close()));
            })
            .map_err(|error| {
                BrowserLaunchError::Startup(format!(
                    "Cannot start browser ownership worker: {error}"
                ))
            })?;
        let mut owner = Self {
            pid: None,
            checks: Some(checks),
            completion,
            worker: Some(worker),
        };
        let startup = started
            .recv_timeout(timeout.min(Duration::from_secs(5)))
            .map_err(|error| format!("Browser ownership setup did not complete: {error}"))
            .and_then(|result| result);
        drop(started);
        match startup {
            Ok(pid) => {
                owner.pid = Some(pid);
                Ok(owner)
            }
            Err(error) => Err(BrowserLaunchError::after_cleanup(error, owner.stop())),
        }
    }

    fn exited(&mut self) -> Result<bool, String> {
        let pid = self.pid.ok_or("Browser process identity is unavailable")?;
        Ok(!self.members()?.contains(&pid))
    }

    fn members(&self) -> Result<Vec<u32>, String> {
        let (reply, response) = std::sync::mpsc::channel();
        self.checks
            .as_ref()
            .ok_or("Browser ownership is closing")?
            .send(reply)
            .map_err(|_| "Browser ownership worker stopped")?;
        response
            .recv_timeout(Duration::from_secs(1))
            .map_err(|_| "Browser ownership check timed out".to_string())?
    }
    fn stop(&mut self) -> Result<(), String> {
        // Disconnecting the only control sender signals shutdown even if the
        // owner has not finished starting.
        drop(self.checks.take());
        let completed = self
            .completion
            .recv_timeout(Duration::from_secs(5))
            .map_err(|error| format!("Browser cleanup was not confirmed: {error}"))?;
        if self
            .worker
            .take()
            .is_some_and(|worker| worker.join().is_err())
        {
            return Err("Browser ownership worker stopped unexpectedly".into());
        }
        completed
    }
}

#[cfg(windows)]
fn confirms_browser_root_exit(identity: Option<(u32, Option<u64>)>) -> bool {
    let Some((pid, creation_time)) = identity else {
        return false;
    };
    match processkit::process_info(pid) {
        Ok(None) => true,
        Ok(Some(info)) => {
            creation_time
                .zip(info.start_time())
                .is_some_and(|(original, current)| {
                    // A query handle may still exist after the process has left the
                    // snapshot. An earlier creation token binds the process we owned.
                    current != original || info.ppid().is_none()
                })
        }
        Err(_) => false,
    }
}

#[cfg(any(windows, test))]
fn wait_for_browser_drain(
    deadline: Instant,
    mut job_empty: impl FnMut() -> Result<bool, String>,
    mut root_exited: impl FnMut() -> bool,
) -> Result<(), String> {
    loop {
        let empty = job_empty()?;
        if empty && root_exited() {
            return Ok(());
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(if empty {
                "The browser job was empty at the end of the drain deadline.".into()
            } else {
                "Browser job still had live descendants".into()
            });
        }
        std::thread::sleep(remaining.min(Duration::from_millis(20)));
    }
}

#[cfg(windows)]
fn drain_browser_job(
    runtime: &tokio::runtime::Runtime,
    group: processkit::ProcessGroup,
    process: Option<processkit::RunningProcess>,
    root_identity: Option<(u32, Option<u64>)>,
) -> Result<(), String> {
    let killed = group
        .kill_all()
        .map_err(|error| format!("Could not stop the browser job: {error}"));
    let waited = process.map(|mut process| {
        runtime.block_on(async {
            // The browser has closed stdin and discards both output streams.
            // The borrowed wait observes the root without a full stream drain.
            let mut processes = [&mut process];
            tokio::time::timeout(Duration::from_secs(2), processkit::wait_any(&mut processes)).await
        })
    });
    let wait_timed_out = matches!(&waited, Some(Err(_)));
    // The job can empty before the process snapshot reflects the root's exit.
    // Use the rest of the drain window to observe both.
    let drained = wait_for_browser_drain(
        Instant::now() + Duration::from_secs(1),
        || {
            group
                .members()
                .map(|members| members.is_empty())
                .map_err(|error| format!("Could not verify the empty browser job: {error}"))
        },
        || !wait_timed_out || killed.is_err() || confirms_browser_root_exit(root_identity),
    );
    // Close the kill-on-close handle even when exit verification fails.
    drop(group);
    killed?;
    if let Some(Ok(Err(error))) = waited {
        return Err(format!("Could not observe browser process exit: {error}"));
    }
    if wait_timed_out {
        drained.map_err(|error| format!("Browser process exit was not observed. {error}"))
    } else {
        drained
    }
}

impl BrowserProcess {
    /// Candidate executables, most-preferred first. Only paths that exist are
    /// returned, so a missing browser is reported rather than guessed at.
    pub fn discover_binaries() -> Vec<PathBuf> {
        let mut discovered = vec![];
        let mut push = |path: PathBuf| discovered.push(path);
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            push(PathBuf::from(format!(
                "{local}\\Microsoft\\Edge\\Application\\msedge.exe"
            )));
            push(PathBuf::from(format!(
                "{local}\\Google\\Chrome\\Application\\chrome.exe"
            )));
            push(PathBuf::from(format!(
                "{local}\\Chromium\\Application\\chrome.exe"
            )));
        }
        if let Ok(pf) = std::env::var("PROGRAMFILES") {
            push(PathBuf::from(format!(
                "{pf}\\Google\\Chrome\\Application\\chrome.exe"
            )));
            push(PathBuf::from(format!(
                "{pf}\\Microsoft\\Edge\\Application\\msedge.exe"
            )));
        }
        if let Ok(pf86) = std::env::var("PROGRAMFILES(X86)") {
            push(PathBuf::from(format!(
                "{pf86}\\Microsoft\\Edge\\Application\\msedge.exe"
            )));
            push(PathBuf::from(format!(
                "{pf86}\\Google\\Chrome\\Application\\chrome.exe"
            )));
        }
        for p in [
            "/usr/bin/chromium",
            "/usr/bin/chromium-browser",
            "/usr/bin/google-chrome",
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        ] {
            push(PathBuf::from(p));
        }
        #[cfg(windows)]
        for path in registered_browsers() {
            push(path);
        }
        if let Some(path) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&path) {
                for name in ["chrome.exe", "msedge.exe", "chromium.exe"] {
                    push(dir.join(name));
                }
            }
        }
        let executable = std::env::current_exe().ok();
        candidate_binaries(
            std::env::var_os("WAYPOINT_BROWSER").map(PathBuf::from),
            executable.as_deref().and_then(Path::parent),
            discovered,
        )
    }

    /// Launch with a throwaway profile and wait until it is actually talking.
    pub fn launch(timeout: Duration) -> Result<Self, CdpError> {
        Self::launch_with_mode(timeout, false)
    }

    /// Launches a discovered browser in the requested visible or hidden mode under the supplied
    /// timeout, returning its owned runtime.
    /// # Errors
    /// Reports unavailable browser or failed startup.
    pub fn launch_with_mode(timeout: Duration, visible: bool) -> Result<Self, CdpError> {
        let binaries = Self::discover_binaries();
        Self::launch_candidates(&binaries, timeout, visible)
    }

    /// Use a caller-selected private runtime without changing process-wide settings.
    pub fn launch_with_binary(
        binary: &Path,
        timeout: Duration,
        visible: bool,
    ) -> Result<Self, CdpError> {
        Self::launch_candidates(&[binary.to_path_buf()], timeout, visible)
    }

    fn launch_candidates(
        binaries: &[PathBuf],
        timeout: Duration,
        visible: bool,
    ) -> Result<Self, CdpError> {
        #[cfg(windows)]
        if std::env::var_os(ISOLATED_TEST_BROWSER_ONLY).is_some() {
            return err(ISOLATED_TEST_BROWSER_REQUIRED);
        }
        Self::try_candidates(binaries, timeout, |exe, budget| {
            Self::launch_one(exe, budget, visible)
        })
    }

    // Keep launch policy at the process boundary. Candidate selection and
    // cleanup failures can be exercised without starting a browser.
    fn try_candidates(
        binaries: &[PathBuf],
        timeout: Duration,
        mut attempt: impl FnMut(&Path, Duration) -> Result<Self, BrowserLaunchError>,
    ) -> Result<Self, CdpError> {
        if binaries.is_empty() {
            return err(NO_BROWSER);
        }
        let deadline = Instant::now() + timeout;
        let candidates = &binaries[..binaries.len().min(12)];
        let mut failures = Vec::with_capacity(candidates.len());
        for (index, exe) in candidates.iter().enumerate() {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            let budget = candidate_budget(remaining, index, candidates.len());
            match attempt(exe, budget) {
                Ok(browser) => return Ok(browser),
                Err(BrowserLaunchError::Startup(error)) => {
                    failures.push(format!("{}: {error}", exe.display()));
                }
                Err(BrowserLaunchError::Cleanup { startup, cleanup }) => {
                    return err(format!(
                        "{}: {startup}. Browser cleanup incomplete. {cleanup}",
                        exe.display()
                    ));
                }
            }
        }
        let detail = if failures.is_empty() {
            "browser startup timed out".into()
        } else {
            failures.join(" | ")
        };
        Err(CdpError(format!(
            "{detail} (tried {} of {} browser candidates)",
            failures.len(),
            binaries.len()
        )))
    }

    fn launch_one(
        exe: &Path,
        timeout: Duration,
        visible: bool,
    ) -> Result<Self, BrowserLaunchError> {
        let profile =
            BrowserProfile::create(&std::env::temp_dir()).map_err(BrowserLaunchError::Startup)?;
        let user_data_dir = profile.path().to_owned();

        let mut cmd = Command::new(exe);
        if !visible {
            cmd.arg("--headless=new");
        }
        cmd.arg("--remote-debugging-port=0")
            .arg("--enable-logging=stderr")
            .arg(format!("--user-data-dir={}", user_data_dir.display()))
            .env(
                "CHROME_LOG_FILE",
                user_data_dir.join("browser-diagnostics.log"),
            )
            .arg(format!(
                "--log-file={}",
                user_data_dir.join("browser-diagnostics.log").display()
            ))
            .arg("--no-first-run")
            .arg("--no-default-browser-check")
            .arg("--disable-extensions")
            .arg("--disable-background-networking")
            .arg("--disable-sync")
            .arg("--disable-gpu")
            .arg("--window-size=1280,900");
        // Container CI images often cannot use the Chromium sandbox. This is
        // opt-in through the environment, so a normal desktop run keeps it on.
        if std::env::var("WAYPOINT_BROWSER_NO_SANDBOX").is_ok_and(|v| v == "1") {
            cmd.arg("--no-sandbox");
        }
        cmd.arg("about:blank")
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let child = OwnedBrowserChild::spawn(&mut cmd, timeout, profile)?;
        // Own the child immediately, so every later error path runs Drop.
        let mut browser = Self {
            child,
            shutdown_result: None,
            port: 0,
            ws_url: String::new(),
            user_data_dir,
        };
        browser.initialize(timeout)?;
        Ok(browser)
    }

    fn initialize(&mut self, timeout: Duration) -> Result<(), BrowserLaunchError> {
        self.initialize_endpoint(timeout).map_err(|startup| {
            BrowserLaunchError::after_cleanup(startup.0, self.shutdown().map_err(|error| error.0))
        })
    }

    fn initialize_endpoint(&mut self, timeout: Duration) -> Result<(), CdpError> {
        let port_file = self.user_data_dir.join("DevToolsActivePort");
        let deadline = Instant::now() + timeout;
        let mut port = 0u16;
        while Instant::now() < deadline {
            match self.child.exited() {
                Ok(true) => return err("browser exited before its debugging endpoint was ready"),
                Ok(false) => {}
                Err(error) => {
                    return err(format!("could not inspect browser startup: {error}"));
                }
            }
            if let Ok(text) = std::fs::read_to_string(&port_file) {
                if let Some(first) = text.lines().next() {
                    if let Ok(p) = first.trim().parse::<u16>() {
                        port = p;
                        break;
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        if port == 0 {
            return err("browser did not report a debugging port in time");
        }
        self.port = port;

        // Ask the browser itself for the WebSocket endpoint.
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
        let version = loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return err("browser debugging endpoint not ready before the startup deadline");
            }
            let request_timeout_ms = remaining.as_millis().clamp(1, 2_000) as u64;
            match waypoint_net::request_loopback(
                addr,
                "GET",
                "/json/version",
                None,
                request_timeout_ms,
                64 * 1024,
            ) {
                Ok(resp) if resp.status == 200 => break resp,
                other => {
                    if Instant::now() >= deadline {
                        return err(format!(
                            "browser debugging endpoint not ready: {:?}",
                            other.map(|r| r.status).map_err(|e| e.to_string())
                        ));
                    }
                    match self.child.exited() {
                        Ok(true) => {
                            return err("browser exited after reporting its debugging port")
                        }
                        Ok(false) => {}
                        Err(error) => {
                            return err(format!("could not inspect browser startup: {error}"))
                        }
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
        };
        let parsed: Value = serde_json::from_slice(&version.body)
            .map_err(|e| CdpError(format!("/json/version: {e}")))?;
        self.ws_url = parsed
            .get("webSocketDebuggerUrl")
            .and_then(|v| v.as_str())
            .ok_or_else(|| CdpError("no webSocketDebuggerUrl reported".into()))?
            .to_string();

        Ok(())
    }

    /// Opens the protocol connection for this owned browser with message bounds and a best-effort
    /// plain-stream read timeout.
    /// # Errors
    /// Reports connection establishment failure.
    pub fn connect(&self) -> Result<Ws, CdpError> {
        let (mut ws, _resp) = tungstenite::connect(self.ws_url.as_str())
            .map_err(|e| CdpError(format!("websocket connect: {e}")))?;
        ws.set_config(|config| {
            config.max_message_size = Some(MAX_PROTOCOL_MESSAGE);
            config.max_frame_size = Some(MAX_PROTOCOL_MESSAGE);
        });
        // Bound every read so a wedged browser cannot hang the app forever.
        if let tungstenite::stream::MaybeTlsStream::Plain(tcp) = ws.get_ref() {
            let _ = tcp.set_read_timeout(Some(Duration::from_secs(20)));
        }
        Ok(ws)
    }

    /// Stop the owned browser before deleting its private profile.
    pub fn shutdown(&mut self) -> Result<(), CdpError> {
        if let Some(result) = &self.shutdown_result {
            return result.clone().map_err(CdpError);
        }
        // Ask the owned browser to close its own process tree before falling
        // back to a forced kill. Bound the handshake and wait: an unhealthy
        // browser must never hold the app open indefinitely.
        if self.port != 0 && !self.ws_url.is_empty() && matches!(self.child.exited(), Ok(false)) {
            let prefix = format!("ws://127.0.0.1:{}/", self.port);
            if self.ws_url.starts_with(&prefix) {
                let address = std::net::SocketAddr::from(([127, 0, 0, 1], self.port));
                if let Ok(socket) = TcpStream::connect_timeout(&address, Duration::from_millis(250))
                {
                    let _ = socket.set_read_timeout(Some(Duration::from_millis(250)));
                    let _ = socket.set_write_timeout(Some(Duration::from_millis(250)));
                    if let Ok((mut ws, _)) = tungstenite::client(self.ws_url.as_str(), socket) {
                        let _ = ws.send(Message::Text(
                            json!({"id":1,"method":"Browser.close"}).to_string().into(),
                        ));
                    }
                }
            }
            let deadline = Instant::now() + Duration::from_millis(1500);
            while Instant::now() < deadline {
                match self.child.exited() {
                    Ok(true) | Err(_) => break,
                    Ok(false) => std::thread::sleep(Duration::from_millis(25)),
                }
            }
        }
        self.ws_url.clear();
        let result = self.child.stop();
        self.shutdown_result = Some(result.clone());
        result.map_err(CdpError)
    }
}

impl Drop for BrowserProcess {
    fn drop(&mut self) {
        if self.shutdown_result.is_none() {
            if let Err(error) = self.shutdown() {
                eprintln!("Browser cleanup was not confirmed: {error}");
            }
        }
    }
}

enum ProtocolTransport {
    WebSocket(Box<Ws>),
    #[cfg(windows)]
    Rehearsal(crate::rehearsal::PipeTransport),
}

impl ProtocolTransport {
    fn send(&mut self, message: String) -> Result<(), CdpError> {
        match self {
            Self::WebSocket(ws) => ws
                .send(Message::Text(message.into()))
                .map_err(|e| CdpError(format!("send: {e}"))),
            #[cfg(windows)]
            Self::Rehearsal(pipe) => pipe.send(message),
        }
    }

    fn receive(&mut self, timeout: Duration) -> Result<Option<String>, CdpError> {
        match self {
            #[cfg(windows)]
            Self::Rehearsal(pipe) => pipe.receive(timeout),
            Self::WebSocket(ws) => {
                let deadline = Instant::now() + timeout;
                loop {
                    if Instant::now() >= deadline {
                        return Ok(None);
                    }
                    if let tungstenite::stream::MaybeTlsStream::Plain(tcp) = ws.get_ref() {
                        tcp.set_read_timeout(Some(
                            deadline
                                .saturating_duration_since(Instant::now())
                                .max(Duration::from_millis(1)),
                        ))
                        .map_err(|e| CdpError(format!("cannot set browser timeout: {e}")))?;
                    }
                    match ws.read() {
                        Ok(Message::Text(text)) => return Ok(Some(text.to_string())),
                        Ok(Message::Binary(bytes)) => {
                            return String::from_utf8(bytes.to_vec())
                                .map(Some)
                                .map_err(|_| CdpError("invalid browser protocol encoding".into()))
                        }
                        Ok(Message::Close(_)) => return err("browser protocol connection closed"),
                        Ok(_) => (),
                        Err(tungstenite::Error::Io(error))
                            if matches!(
                                error.kind(),
                                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                            ) =>
                        {
                            return Ok(None)
                        }
                        Err(error) => return err(format!("browser protocol read: {error}")),
                    }
                }
            }
        }
    }
}

/// One CDP session: request/response correlation plus event buffering.
pub struct Cdp {
    transport: ProtocolTransport,
    next_id: u64,
    pub session: String,
    /// Events observed while waiting for replies, newest last. Kept because a
    /// driver legitimately needs them (e.g. `Page.loadEventFired`).
    pub events: Vec<(String, Value)>,
    pub timeout: Duration,
    observed_non_read_requests: u64,
    #[cfg(windows)]
    replay_refusals: u64,
    paused_event_lost: bool,
    #[cfg(windows)]
    call_timings: Option<CallTimings>,
}

#[cfg(windows)]
#[derive(Default, serde::Serialize)]
pub(crate) struct CallTimings {
    methods: std::collections::BTreeMap<String, MethodTiming>,
    omitted: u64,
}

#[cfg(windows)]
#[derive(Default, serde::Serialize)]
struct MethodTiming {
    calls: u64,
    failed: u64,
    total_micros: u128,
    max_micros: u128,
}

#[cfg(windows)]
impl CallTimings {
    fn record(&mut self, method: &str, failed: bool, elapsed: Duration) {
        let sample = if let Some(sample) = self.methods.get_mut(method) {
            sample
        } else if self.methods.len() < 128 && method.len() <= 128 {
            self.methods.entry(method.to_owned()).or_default()
        } else {
            self.omitted += 1;
            return;
        };
        let micros = elapsed.as_micros();
        sample.calls += 1;
        sample.failed += u64::from(failed);
        sample.total_micros += micros;
        sample.max_micros = sample.max_micros.max(micros);
    }
}

fn is_non_read_request(value: &Value) -> bool {
    match value.get("method").and_then(Value::as_str) {
        Some("Network.webSocketFrameSent") => true,
        Some("Network.requestWillBeSent") => value
            .pointer("/params/request/method")
            .and_then(Value::as_str)
            .is_some_and(|method| {
                !method.is_empty()
                    && !method.eq_ignore_ascii_case("GET")
                    && !method.eq_ignore_ascii_case("HEAD")
            }),
        _ => false,
    }
}

// Returns true if a paused request cannot be retained for servicing.
fn retain_event(events: &mut Vec<(String, Value)>, value: Value, raw_len: usize) -> bool {
    let Some(name) = value
        .get("method")
        .and_then(Value::as_str)
        .map(str::to_owned)
    else {
        return false;
    };
    // Keep only bounded metadata and a request URL digest for document responses.
    let value = if name.starts_with("Network.") {
        if name != "Network.responseReceived"
            || value.pointer("/params/type").and_then(Value::as_str) != Some("Document")
        {
            return false;
        }
        let identifier = |path: &str| {
            value
                .pointer(path)
                .and_then(Value::as_str)
                .filter(|id| !id.is_empty() && id.len() <= 512 && !id.chars().any(char::is_control))
        };
        let url_sha256 = value
            .pointer("/params/response/url")
            .and_then(Value::as_str)
            .and_then(crate::rehearsal_capture::document_request_digest)
            .map(|(_, digest)| digest);
        json!({"params":{"frameId":identifier("/params/frameId"),"loaderId":identifier("/params/loaderId"),
            "requestId":identifier("/params/requestId"),"status":value.pointer("/params/response/status"),
            "url_sha256":url_sha256}})
    } else if name == "Fetch.requestPaused" {
        // A paused request can contain credentials, URLs and form data. Keep
        // only bounded protocol identifiers and classification, never payload.
        let Some(id) = value
            .pointer("/params/requestId")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty() && s.len() <= 512 && !s.chars().any(char::is_control))
        else {
            return true;
        };
        let method = value
            .pointer("/params/request/method")
            .and_then(Value::as_str)
            .filter(|s| {
                !s.is_empty() && s.len() <= 32 && s.bytes().all(|b| b.is_ascii_alphabetic())
            });
        let session = value
            .get("sessionId")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty() && s.len() <= 512 && !s.chars().any(char::is_control));
        if value.get("sessionId").is_some() && session.is_none() {
            return true;
        }
        let response_status = value
            .pointer("/params/responseStatusCode")
            .and_then(Value::as_u64)
            .filter(|s| (100..=599).contains(s));
        json!({"sessionId":session,"params":{"requestId":id,"request":{"method":method},"responseStatusCode":response_status}})
    } else {
        if raw_len > MAX_EVENT_BYTES {
            return false;
        }
        value
    };
    if name == "Page.loadEventFired" {
        let session = value.get("sessionId");
        events.retain(|(event, prior)| {
            event != "Page.loadEventFired" || prior.get("sessionId") != session
        });
    }
    if events.len() >= MAX_EVENTS {
        let oldest_non_load = events
            .iter()
            .position(|(event, _)| {
                event != "Page.loadEventFired"
                    && event != "Network.responseReceived"
                    && event != "Fetch.requestPaused"
            })
            .or_else(|| {
                events
                    .iter()
                    .position(|(event, _)| event != "Fetch.requestPaused")
            });
        if let Some(index) = oldest_non_load {
            events.remove(index);
        } else {
            return name == "Fetch.requestPaused";
        }
    }
    events.push((name, value));
    false
}

impl Cdp {
    /// Consumes the supplied browser connection and initializes its blank page protocol session.
    /// # Errors
    /// Reports protocol or page initialization failure.
    pub fn new(ws: Ws) -> Result<Self, CdpError> {
        Self::from_transport(ProtocolTransport::WebSocket(Box::new(ws)))
    }

    #[cfg(windows)]
    /// Consumes the owned rehearsal transport and initializes its blank page protocol session.
    /// # Errors
    /// Reports protocol or page initialization failure.
    pub(crate) fn new_rehearsal(pipe: crate::rehearsal::PipeTransport) -> Result<Self, CdpError> {
        Self::from_transport(ProtocolTransport::Rehearsal(pipe))
    }

    fn from_transport(transport: ProtocolTransport) -> Result<Self, CdpError> {
        let mut cdp = Self {
            transport,
            next_id: 0,
            session: String::new(),
            events: vec![],
            timeout: Duration::from_secs(20),
            observed_non_read_requests: 0,
            #[cfg(windows)]
            replay_refusals: 0,
            paused_event_lost: false,
            #[cfg(windows)]
            call_timings: None,
        };
        let target = cdp.call_browser("Target.createTarget", json!({ "url": "about:blank" }))?;
        let target_id = target
            .get("targetId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| CdpError("Target.createTarget returned no targetId".into()))?
            .to_string();
        // Bring the controlled tab forward in visible review sessions.
        cdp.call_browser("Target.activateTarget", json!({ "targetId": target_id }))?;
        let attached = cdp.call_browser(
            "Target.attachToTarget",
            json!({ "targetId": target_id, "flatten": true }),
        )?;
        cdp.session = attached
            .get("sessionId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| CdpError("Target.attachToTarget returned no sessionId".into()))?
            .to_string();
        Ok(cdp)
    }

    /// A call without a session (browser-scoped commands).
    pub fn call_browser(&mut self, method: &str, params: Value) -> Result<Value, CdpError> {
        self.call_inner(method, params, None)
    }

    /// A call scoped to our page.
    pub fn call(&mut self, method: &str, params: Value) -> Result<Value, CdpError> {
        let session = self.session.clone();
        self.call_inner(method, params, Some(session))
    }

    /// A call scoped to an explicitly attached child target owned by this page.
    pub fn call_session(
        &mut self,
        session: &str,
        method: &str,
        params: Value,
    ) -> Result<Value, CdpError> {
        self.call_inner(method, params, Some(session.to_owned()))
    }

    #[cfg(windows)]
    /// Starts a fresh local protocol-call timing collection, replacing any prior collection.
    pub(crate) fn begin_call_timing(&mut self) {
        self.call_timings = Some(CallTimings::default());
    }

    #[cfg(windows)]
    /// Returns and clears the current timing collection, or None when none was started.
    pub(crate) fn take_call_timing(&mut self) -> Option<CallTimings> {
        self.call_timings.take()
    }

    fn call_inner(
        &mut self,
        method: &str,
        params: Value,
        session: Option<String>,
    ) -> Result<Value, CdpError> {
        #[cfg(windows)]
        let start = self.call_timings.as_ref().map(|_| Instant::now());
        let result = self.call_inner_impl(method, params, session);
        #[cfg(windows)]
        if let (Some(start), Some(timings)) = (start, self.call_timings.as_mut()) {
            timings.record(method, result.is_err(), start.elapsed());
        }
        // A failed command may have consumed or lost protocol events. Do not
        // allow subsequent interception servicing to assert a complete view.
        if result.is_err() {
            self.paused_event_lost = true;
        }
        result
    }

    fn observe_protocol_event(&mut self, value: Value, size: usize) {
        #[cfg(windows)]
        if value.get("method").and_then(Value::as_str)
            == Some("SmartJobseeker.replayRequestRefused")
        {
            self.replay_refusals = self.replay_refusals.saturating_add(1);
            return;
        }
        if is_non_read_request(&value) {
            self.observed_non_read_requests = self.observed_non_read_requests.saturating_add(1);
        }
        self.paused_event_lost |= retain_event(&mut self.events, value, size);
    }

    fn call_inner_impl(
        &mut self,
        method: &str,
        params: Value,
        session: Option<String>,
    ) -> Result<Value, CdpError> {
        self.next_id += 1;
        let id = self.next_id;
        let mut msg = json!({ "id": id, "method": method, "params": params });
        if let Some(s) = session {
            msg["sessionId"] = Value::String(s);
        }
        self.transport
            .send(msg.to_string())
            .map_err(|e| CdpError(format!("send {method}: {e}")))?;

        let deadline = Instant::now() + self.timeout;
        loop {
            if Instant::now() >= deadline {
                return err(format!("{method}: timed out waiting for a reply"));
            }
            let raw = self
                .transport
                .receive(deadline.saturating_duration_since(Instant::now()))
                .map_err(|error| CdpError(format!("{method}: {error}")))?
                .ok_or_else(|| CdpError(format!("{method}: timed out waiting for a reply")))?;
            let value =
                parse_protocol_message(&raw, method == "DOM.getDocument").map_err(|error| {
                    CdpError(format!(
                        "{method}: invalid or too deeply nested browser response: {error}"
                    ))
                })?;
            if value.get("id").and_then(|v| v.as_u64()) == Some(id) {
                if let Some(e) = value.get("error") {
                    return err(format!("{method}: protocol error {e}"));
                }
                return Ok(value.get("result").cloned().unwrap_or(Value::Null));
            }
            self.observe_protocol_event(value, raw.len());
        }
    }

    /// Drain the socket for `duration`, recording any events that arrive.
    /// Used to wait for a load without blocking forever.
    pub fn pump(&mut self, duration: Duration) {
        let _ = self.pump_checked(duration);
    }

    /// Drain events while distinguishing an ordinary idle timeout from loss of
    /// the protocol stream. This does not itself continuously service Fetch.
    pub fn pump_checked(&mut self, duration: Duration) -> Result<(), CdpError> {
        let deadline = Instant::now() + duration;
        while Instant::now() < deadline {
            let raw = match self
                .transport
                .receive(deadline.saturating_duration_since(Instant::now()))
            {
                Ok(Some(text)) => text,
                Ok(None) => return Ok(()),
                Err(_) => {
                    self.paused_event_lost = true;
                    return err("browser event connection failed");
                }
            };
            let value = match parse_protocol_message(&raw, false) {
                Ok(value) => value,
                Err(_) => {
                    self.paused_event_lost = true;
                    return err("invalid browser event");
                }
            };
            self.observe_protocol_event(value, raw.len());
        }
        Ok(())
    }

    /// Returns and clears buffered ordinary events, retaining pending request events with the
    /// protocol owner.
    pub fn take_events(&mut self) -> Vec<(String, Value)> {
        let (paused, other): (Vec<_>, Vec<_>) = std::mem::take(&mut self.events)
            .into_iter()
            .partition(|(name, _)| name == "Fetch.requestPaused");
        self.events = paused;
        other
    }

    /// Fail one already-buffered Fetch pause in its originating session.
    ///
    /// This is a protocol primitive, not a continuous interception guard:
    /// callers must separately arrange attachment, interception and servicing.
    /// A failed protocol command leaves the event available for diagnosis.
    pub fn fail_next_paused_request(&mut self) -> Result<bool, CdpError> {
        if self.paused_event_lost {
            return err("paused request event lost; interception state is incomplete");
        }
        let Some((_, event)) = self
            .events
            .iter()
            .find(|(name, _)| name == "Fetch.requestPaused")
        else {
            return Ok(false);
        };
        let request_id = event
            .pointer("/params/requestId")
            .and_then(Value::as_str)
            .ok_or_else(|| CdpError("paused request has no request identifier".into()))?
            .to_owned();
        let session = event
            .get("sessionId")
            .and_then(Value::as_str)
            .map(str::to_owned);
        self.call_inner(
            "Fetch.failRequest",
            json!({"requestId":request_id,"errorReason":"BlockedByClient"}),
            session.clone(),
        )?;
        if self.paused_event_lost {
            return err("paused request event lost; interception state is incomplete");
        }
        if let Some(index) = self.events.iter().position(|(name, event)| {
            name == "Fetch.requestPaused"
                && event.pointer("/params/requestId").and_then(Value::as_str)
                    == Some(request_id.as_str())
                && event.get("sessionId").and_then(Value::as_str) == session.as_deref()
        }) {
            self.events.remove(index);
        }
        Ok(true)
    }

    /// Service pauses for a bounded window. This is not a background guard:
    /// it does not attach targets, establish Fetch, or cover other channels.
    pub fn service_paused_requests(
        &mut self,
        duration: Duration,
        request_budget: usize,
    ) -> Result<PauseServiceOutcome, CdpError> {
        if duration.is_zero()
            || duration > Duration::from_secs(30)
            || request_budget == 0
            || request_budget > MAX_EVENTS
        {
            return err("invalid paused request servicing budget");
        }
        let deadline = Instant::now() + duration;
        let mut rejected = 0;
        while Instant::now() < deadline {
            if rejected == request_budget {
                return Ok(PauseServiceOutcome {
                    rejected,
                    budget_exhausted: true,
                    pending: self
                        .events
                        .iter()
                        .filter(|(name, _)| name == "Fetch.requestPaused")
                        .count(),
                });
            }
            let previous_timeout = self.timeout;
            self.timeout = previous_timeout.min(deadline.saturating_duration_since(Instant::now()));
            let result = self.fail_next_paused_request();
            self.timeout = previous_timeout;
            if result? {
                rejected += 1;
            } else {
                self.pump_checked(
                    deadline
                        .saturating_duration_since(Instant::now())
                        .min(Duration::from_millis(50)),
                )?;
            }
        }
        if self.paused_event_lost {
            return err("paused request event lost; interception state is incomplete");
        }
        Ok(PauseServiceOutcome {
            rejected,
            budget_exhausted: rejected == request_budget,
            pending: self
                .events
                .iter()
                .filter(|(name, _)| name == "Fetch.requestPaused")
                .count(),
        })
    }

    /// Count refusal decisions independently of the bounded protocol event history.
    /// The replay report separately counts browser acknowledgments.
    #[cfg(windows)]
    pub(crate) fn observed_replay_refusals(&self) -> u64 {
        self.replay_refusals
    }

    /// Returns the accumulated observed non-read request count. This is not delivery evidence.
    pub fn observed_non_read_requests(&self) -> u64 {
        self.observed_non_read_requests
    }

    /// Returns whether an event with the supplied name is currently retained. Does not establish
    /// current document identity.
    pub fn saw_event(&self, name: &str) -> bool {
        self.events.iter().any(|(e, _)| e == name)
    }
    /// A retained event in one flat session. This alone is not proof of a new
    /// navigation: callers must also verify the intended current document.
    pub fn saw_event_for_session(&self, name: &str, session: &str) -> bool {
        !session.is_empty()
            && self.events.iter().any(|(event, value)| {
                event == name && value.get("sessionId").and_then(Value::as_str) == Some(session)
            })
    }
}

/// Windows-safe temporary directory helper used by tests and the driver.
pub fn ensure_dir(path: &Path) -> Result<(), CdpError> {
    std::fs::create_dir_all(path).map_err(|e| CdpError(format!("{}: {e}", path.display())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn browser_profile_cleanup_retries_a_brief_windows_file_lock() {
        use std::os::windows::fs::OpenOptionsExt;

        let parent = tempfile::tempdir().unwrap();
        let profile = BrowserProfile::create(parent.path()).unwrap();
        let path = profile.path().to_path_buf();
        let locked = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(path.join("brief-lock"))
            .unwrap();
        assert!(matches!(
            profile.remove().unwrap_err().raw_os_error(),
            Some(32 | 33)
        ));
        let release = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            drop(locked);
        });
        let removed = profile.close();
        release.join().unwrap();
        removed.unwrap();
        assert!(!path.exists());
    }

    #[cfg(windows)]
    #[test]
    fn desktop_test_mode_refuses_unrestricted_browser_start() {
        use std::os::windows::process::CommandExt;

        if std::env::var_os(ISOLATED_TEST_BROWSER_ONLY).is_none() {
            let output = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "cdp::tests::desktop_test_mode_refuses_unrestricted_browser_start",
                ])
                .env(ISOLATED_TEST_BROWSER_ONLY, "1")
                .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
                .output()
                .unwrap();
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(
                output.status.success() && stdout.contains("1 passed"),
                "{stdout}"
            );
            return;
        }

        // Empty candidates make this test safe even if the desktop guard fails.
        for visible in [false, true] {
            let error = BrowserProcess::launch_candidates(&[], Duration::ZERO, visible)
                .err()
                .expect("unrestricted launch must be refused");
            assert_eq!(error.0, ISOLATED_TEST_BROWSER_REQUIRED);
        }
    }

    #[cfg(windows)]
    #[test]
    fn owned_browser_command_preserves_environment_and_working_directory() {
        let mut original = Command::new("fictional-browser.exe");
        original
            .arg("--headless")
            .env("CHROME_LOG_FILE", "fictional-profile/browser.log")
            .env_remove("FICTIONAL_REMOVED_VARIABLE")
            .current_dir("fictional-profile");
        let owned = owned_group_command(&original);
        assert_eq!(owned.working_dir(), Some(Path::new("fictional-profile")));
        assert!(owned.env_overrides().contains(&(
            "CHROME_LOG_FILE".into(),
            Some("fictional-profile/browser.log".into())
        )));
        assert!(owned
            .env_overrides()
            .contains(&("FICTIONAL_REMOVED_VARIABLE".into(), None)));
        assert_eq!(owned.command_line(), "fictional-browser.exe --headless");
    }

    #[test]
    fn checked_pump_distinguishes_idle_from_invalid_protocol() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let worker = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut socket = tungstenite::accept(stream).unwrap();
            std::thread::sleep(Duration::from_millis(120));
            socket.send(Message::Text("invalid-json".into())).unwrap();
        });
        let (socket, _) = tungstenite::connect(format!("ws://{addr}")).unwrap();
        let mut cdp = Cdp {
            transport: ProtocolTransport::WebSocket(Box::new(socket)),
            next_id: 0,
            session: String::new(),
            events: vec![],
            timeout: Duration::from_secs(2),
            observed_non_read_requests: 0,
            #[cfg(windows)]
            replay_refusals: 0,
            paused_event_lost: false,
            #[cfg(windows)]
            call_timings: None,
        };
        assert!(cdp.pump_checked(Duration::from_millis(30)).is_ok());
        assert!(!cdp.paused_event_lost);
        assert!(cdp.pump_checked(Duration::from_secs(1)).is_err());
        assert!(cdp.fail_next_paused_request().is_err());
        worker.join().unwrap();
    }

    #[test]
    fn paused_requests_are_preserved_and_overflow_is_reported() {
        let mut events = Vec::new();
        for index in 0..MAX_EVENTS {
            assert!(!retain_event(
                &mut events,
                json!({"method":"Fetch.requestPaused","sessionId":"s","params":{"requestId":format!("r{index}"),"request":{"method":"GET"}}}),
                100
            ));
        }
        assert!(!retain_event(
            &mut events,
            json!({"method":"Other.event"}),
            100
        ));
        assert_eq!(events.len(), MAX_EVENTS);
        assert!(events.iter().all(|(name, _)| name == "Fetch.requestPaused"));
        assert!(retain_event(
            &mut events,
            json!({"method":"Fetch.requestPaused","sessionId":"s","params":{"requestId":"overflow"}}),
            100
        ));
        assert!(retain_event(
            &mut events,
            json!({"method":"Fetch.requestPaused","sessionId":"","params":{"requestId":"bad-session"}}),
            100
        ));
        assert_eq!(events.len(), MAX_EVENTS);
    }

    #[cfg(windows)]
    #[test]
    fn late_browser_owner_cleans_its_unclaimed_profile() {
        let parent = tempfile::tempdir().unwrap();
        let profile = BrowserProfile::create(parent.path()).unwrap();
        let path = profile.path().to_owned();
        let mut command = browser_owner_fixture_command(&path, "leaf");
        TEST_OWNER_READY_DELAY_MS.with(|delay| delay.set(200));
        let result = OwnedBrowserChild::spawn(&mut command, Duration::from_millis(25), profile);
        assert!(
            matches!(result, Err(BrowserLaunchError::Startup(_))),
            "the owner should time out and confirm cleanup"
        );
        assert!(
            !path.exists(),
            "startup returned before the late owner removed its private profile"
        );
    }

    #[cfg(windows)]
    fn browser_owner_fixture_command(profile: &Path, role: &str) -> Command {
        use std::os::windows::process::CommandExt;

        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args([
                "cdp::tests::browser_owner_process_fixture",
                "--ignored",
                "--exact",
            ])
            .env("WAYPOINT_BROWSER_OWNER_FIXTURE", profile)
            .env("WAYPOINT_BROWSER_OWNER_FIXTURE_ROLE", role)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(0x0800_0000);
        command
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "owned subprocess fixture only; no browser or network"]
    fn browser_owner_process_fixture() {
        let profile = PathBuf::from(std::env::var_os("WAYPOINT_BROWSER_OWNER_FIXTURE").unwrap());
        match std::env::var("WAYPOINT_BROWSER_OWNER_FIXTURE_ROLE")
            .unwrap()
            .as_str()
        {
            "root" => {
                let mut child = browser_owner_fixture_command(&profile, "leaf")
                    .spawn()
                    .unwrap();
                let pids = json!([std::process::id(), child.id()]);
                let staged = profile.join("pids.pending");
                std::fs::write(&staged, pids.to_string()).unwrap();
                std::fs::rename(staged, profile.join("pids.json")).unwrap();
                let deadline = Instant::now() + Duration::from_secs(20);
                while !profile.join("exit-root").is_file() && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(10));
                }
                if profile.join("exit-root").is_file() {
                    // Exercise a still-live descendant after the root exits.
                    std::process::exit(0);
                }
                child.wait().unwrap();
            }
            "leaf" => std::thread::sleep(Duration::from_secs(20)),
            _ => panic!("Unexpected owned fixture role"),
        }
    }

    #[cfg(windows)]
    #[test]
    fn browser_shutdown_drains_descendants_and_reports_profile_errors() {
        use std::os::windows::fs::OpenOptionsExt;

        for keep_file_open in [false, true] {
            let parent = tempfile::tempdir().unwrap();
            let profile = BrowserProfile::create(parent.path()).unwrap();
            let path = profile.path().to_owned();
            let mut command = browser_owner_fixture_command(&path, "root");
            let mut browser = BrowserProcess {
                child: OwnedBrowserChild::spawn(&mut command, Duration::from_secs(5), profile)
                    .unwrap(),
                shutdown_result: None,
                port: 0,
                ws_url: "unused fixture endpoint".into(),
                user_data_dir: path.clone(),
            };
            let deadline = Instant::now() + Duration::from_secs(5);
            let pids: [u32; 2] = loop {
                if let Ok(bytes) = std::fs::read(path.join("pids.json")) {
                    break serde_json::from_slice(&bytes).unwrap();
                }
                assert!(Instant::now() < deadline, "Browser fixture did not start");
                std::thread::sleep(Duration::from_millis(10));
            };
            let identities = pids.map(|pid| {
                let start = processkit::process_info(pid).unwrap().unwrap().start_time();
                assert!(start.is_some());
                (pid, start)
            });
            // Queryable process handles can outlive exit on Windows. The
            // snapshot-backed parent PID proves presence in the process table.
            let alive = |(pid, start)| {
                processkit::process_info(pid)
                    .unwrap()
                    .is_some_and(|info| info.start_time() == start && info.ppid().is_some())
            };
            assert!(identities.iter().copied().all(alive));
            let original_root = Some(identities[0]);
            assert!(!confirms_browser_root_exit(original_root));
            assert!(!confirms_browser_root_exit(None));
            let members = browser.child.members().unwrap();
            assert!(pids.iter().all(|pid| members.contains(pid)));

            if !keep_file_open {
                std::fs::write(path.join("exit-root"), b"exit").unwrap();
                let deadline = Instant::now() + Duration::from_secs(5);
                while !browser.child.exited().unwrap() || !confirms_browser_root_exit(original_root)
                {
                    assert!(Instant::now() < deadline, "Fixture root did not exit");
                    std::thread::sleep(Duration::from_millis(10));
                }
                assert!(alive(identities[1]));
                assert!(browser.child.members().unwrap().contains(&pids[1]));
            }

            let locked = keep_file_open.then(|| {
                std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .share_mode(0)
                    .open(path.join("locked.txt"))
                    .unwrap()
            });
            if keep_file_open {
                let error = browser.initialize(Duration::ZERO).unwrap_err();
                let BrowserLaunchError::Cleanup { startup, cleanup } = error else {
                    panic!("The startup error lost its cleanup failure: {error:?}");
                };
                assert!(startup.contains("debugging port"), "{startup}");
                assert!(
                    cleanup.contains("Could not remove the private browser profile"),
                    "{cleanup}"
                );
                assert!(path.exists());
                assert_eq!(browser.shutdown().unwrap_err().0, cleanup);
            } else {
                browser.shutdown().unwrap();
                assert!(!path.exists());
                browser.shutdown().unwrap();
            }
            let deadline = Instant::now() + Duration::from_secs(2);
            while identities.iter().copied().any(alive) {
                assert!(
                    Instant::now() < deadline,
                    "An owned process remained in the process table after shutdown"
                );
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(confirms_browser_root_exit(original_root));
            assert!(browser.ws_url.is_empty());
            drop(locked);
        }
    }

    #[test]
    fn browser_drain_waits_for_a_later_root_observation() {
        let mut job_checks = 0;
        let mut root_checks = 0;
        wait_for_browser_drain(
            Instant::now() + Duration::from_secs(2),
            || {
                job_checks += 1;
                Ok(job_checks > 1)
            },
            || {
                root_checks += 1;
                root_checks > 1
            },
        )
        .unwrap();
        assert_eq!((job_checks, root_checks), (3, 2));
    }

    #[test]
    fn browser_drain_reports_which_evidence_is_missing_at_the_deadline() {
        let missing_root = wait_for_browser_drain(Instant::now(), || Ok(true), || false);
        assert!(missing_root.unwrap_err().contains("job was empty"));
        let descendants = wait_for_browser_drain(
            Instant::now(),
            || Ok(false),
            || panic!("An observed root exit cannot stand in for an empty job"),
        );
        assert!(descendants.unwrap_err().contains("live descendants"));
    }

    #[test]
    fn non_read_observation_does_not_retain_request_contents() {
        let request = json!({"method":"Network.requestWillBeSent","params":{"request":{"method":"POST","url":"https://example.invalid/private","headers":{"Authorization":"fictional-secret"},"postData":"fictional-body"}}});
        assert!(is_non_read_request(&request));
        let mut events = Vec::new();
        retain_event(&mut events, request, 100);
        assert!(events.is_empty());
        for method in ["GET", "head"] {
            assert!(!is_non_read_request(
                &json!({"method":"Network.requestWillBeSent","params":{"request":{"method":method}}})
            ));
        }
        let frame = json!({"method":"Network.webSocketFrameSent","params":{"response":{"payloadData":"fictional-private-data"}}});
        assert!(is_non_read_request(&frame));
        retain_event(&mut events, frame, 100);
        assert!(events.is_empty());
        assert!(!is_non_read_request(
            &json!({"method":"Network.webSocketFrameReceived"})
        ));
    }

    #[test]
    fn paused_request_retains_only_bounded_routing_metadata() {
        let mut events = Vec::new();
        let event = json!({"method":"Fetch.requestPaused","sessionId":"session-1","params":{"requestId":"req-1","request":{"method":"POST","url":"https://example.invalid/private","headers":{"Authorization":"fictional-secret"},"postData":"fictional-body"}}});
        retain_event(&mut events, event, 100);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].1["params"]["requestId"], "req-1");
        assert_eq!(events[0].1["params"]["request"]["method"], "POST");
        assert_eq!(events[0].1["sessionId"], "session-1");
        let stored = events[0].1.to_string();
        assert!(
            !stored.contains("fictional-secret")
                && !stored.contains("fictional-body")
                && !stored.contains("example.invalid")
        );
        retain_event(
            &mut events,
            json!({"method":"Fetch.requestPaused","params":{"requestId":"x".repeat(513)}}),
            600,
        );
        assert_eq!(events.len(), 1);
    }

    #[test]
    fn deeper_dom_decoder_is_bounded_and_ignores_brackets_in_strings() {
        let quoted = r#"{"value":"[{}] \" ["}"#;
        assert!(bounded_json_depth(quoted, 1));
        assert!(parse_protocol_message(quoted, true).is_ok());
        let nested = format!("{}0{}", "[".repeat(160), "]".repeat(160));
        assert!(parse_protocol_message(&nested, false).is_err());
        assert!(parse_protocol_message(&nested, true).is_ok());
        let excessive = format!(
            "{}0{}",
            "[".repeat(MAX_DOM_JSON_DEPTH + 1),
            "]".repeat(MAX_DOM_JSON_DEPTH + 1)
        );
        assert!(parse_protocol_message(&excessive, true)
            .unwrap_err()
            .contains("nesting limit"));
        assert!(!bounded_json_depth("[}", 224) || parse_protocol_message("[}", true).is_err());
        assert!(!bounded_json_depth("[\"unterminated", 224));
    }

    #[cfg(windows)]
    #[test]
    fn registered_browser_values_are_bounded_to_matching_absolute_executables() {
        let valid = b"HKEY_LOCAL_MACHINE\\fixture\r\n    (Default)    REG_SZ    C:\\Custom Browser\\Application\\msedge.exe\r\n";
        assert_eq!(
            parse_registered_browser(valid, "msedge.exe"),
            Some(PathBuf::from(r"C:\Custom Browser\Application\msedge.exe"))
        );
        assert!(parse_registered_browser(valid, "chrome.exe").is_none());
        assert!(parse_registered_browser(
            b"    (Default)    REG_SZ    relative\\chrome.exe\r\n",
            "chrome.exe"
        )
        .is_none());
        assert!(parse_registered_browser(
            b"    (Default)    REG_EXPAND_SZ    %LOCALAPPDATA%\\chrome.exe\r\n",
            "chrome.exe"
        )
        .is_none());
        assert!(parse_registered_browser(b"    (Default)    REG_SZ    C:\\a\\chrome.exe\r\n    (Default)    REG_SZ    C:\\b\\chrome.exe\r\n", "chrome.exe").is_none());
        assert!(parse_registered_browser(&[0xff, 0xfe], "chrome.exe").is_none());
        assert!(same_binary_path(
            Path::new(r"C:\Browser\CHROME.EXE"),
            Path::new("c:/browser/chrome.exe")
        ));
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "reads this Windows host's browser App Paths registry entries"]
    fn live_registered_browser_discovery_reads_windows_app_paths() {
        let paths = registered_browsers();
        println!("Registered browser paths: {paths:?}");
        assert!(
            paths.iter().any(|path| path.is_file()),
            "no existing registered browser on this host"
        );
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "starts one registered local browser using a temporary profile"]
    fn live_registered_browser_starts_with_private_profile() {
        let paths: Vec<_> = registered_browsers()
            .into_iter()
            .filter(|path| path.is_file())
            .collect();
        let browser =
            BrowserProcess::launch_candidates(&paths, Duration::from_secs(20), false).unwrap();
        assert_ne!(browser.port, 0);
        assert!(browser.user_data_dir.is_dir());
    }

    #[test]
    fn reports_each_failed_browser_candidate() {
        let directory = tempfile::tempdir().unwrap();
        let first = directory.path().join("fictional-chromium.exe");
        let second = directory.path().join("fictional-fallback.exe");
        let paths = [first, second];
        let mut attempted = Vec::new();
        let error =
            BrowserProcess::try_candidates(&paths, Duration::from_secs(5), |exe, budget| {
                assert!(!budget.is_zero());
                attempted.push(exe.to_owned());
                let missing = std::fs::metadata(exe).unwrap_err();
                assert_eq!(missing.kind(), std::io::ErrorKind::NotFound);
                Err(BrowserLaunchError::Startup(missing.to_string()))
            })
            .err()
            .expect("neither browser exists");
        assert_eq!(attempted, paths);
        assert!(error.0.contains("fictional-chromium.exe:"));
        assert!(error.0.contains("fictional-fallback.exe:"));
        assert!(error.0.contains("tried 2 of 2 browser candidates"));
    }

    #[test]
    fn incomplete_cleanup_prevents_launching_a_fallback() {
        let paths = [PathBuf::from("first"), PathBuf::from("second")];
        let error = BrowserProcess::try_candidates(&paths, Duration::from_secs(5), |exe, _| {
            assert_eq!(exe, paths[0]);
            Err(BrowserLaunchError::Cleanup {
                startup: "start failed".into(),
                cleanup: "profile retained".into(),
            })
        })
        .err()
        .expect("cleanup must stop the sequence");
        assert!(error.0.contains("first: start failed"));
        assert!(error.0.contains("profile retained"));
    }

    #[cfg(unix)]
    #[test]
    fn a_browser_that_exits_after_reporting_its_port_stops_waiting_for_startup() {
        use std::{net::TcpListener, os::unix::fs::PermissionsExt};

        let directory = tempfile::tempdir().unwrap();
        let executable = directory.path().join("fictional-browser");
        let gate = directory.path().join("fictional-browser.release");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let script = r#"#!/bin/sh
for argument do
    case "$argument" in --user-data-dir=*) profile=${argument#*=} ;; esac
done
printf '%s\n' FIXTURE_PORT > "$profile/DevToolsActivePort"
while [ ! -f "$0.release" ]; do sleep 0.05; done
"#;
        std::fs::write(
            &executable,
            script.replace("FIXTURE_PORT", &port.to_string()),
        )
        .unwrap();
        std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o700)).unwrap();
        let fixture = std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(5);
            while Instant::now() < deadline {
                if listener.accept().is_ok() {
                    std::fs::write(&gate, b"exit").unwrap();
                    return true;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            false
        });
        let error = BrowserProcess::launch_with_binary(&executable, Duration::from_secs(5), false)
            .err()
            .expect("the fictional browser never serves a version response");
        assert!(fixture.join().unwrap());
        assert!(
            error
                .0
                .contains("browser exited after reporting its debugging port"),
            "{error}"
        );
    }

    #[test]
    #[ignore = "starts a locally installed browser with a temporary profile"]
    fn falls_back_after_invalid_browser_executable() {
        let actual = BrowserProcess::discover_binaries()
            .into_iter()
            .next()
            .expect("a local browser is required");
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .join(format!("waypoint-invalid-browser-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let invalid = root.join("invalid.exe");
        std::fs::write(&invalid, b"not an executable").unwrap();
        let browser =
            BrowserProcess::launch_candidates(&[invalid, actual], Duration::from_secs(20), false)
                .unwrap();
        assert_ne!(browser.port, 0);
        drop(browser);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn discovery_prefers_explicit_then_bundled_and_retains_host_fallback() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .join(format!(
                "waypoint-browser-discovery-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
        let bundled = root.join("dependencies/chromium/chrome.exe");
        let explicit = root.join("custom.exe");
        let installed = root.join("installed.exe");
        std::fs::create_dir_all(bundled.parent().unwrap()).unwrap();
        std::fs::write(&bundled, b"fixture").unwrap();
        std::fs::write(&explicit, b"fixture").unwrap();
        std::fs::write(&installed, b"fixture").unwrap();
        let found = candidate_binaries(
            Some(explicit.clone()),
            Some(&root),
            vec![installed.clone(), bundled.clone(), root.join("missing.exe")],
        );
        assert_eq!(found, vec![explicit, bundled, installed]);
        let many: Vec<_> = (0..15)
            .map(|n| {
                let path = root.join(format!("installed-{n}.exe"));
                std::fs::write(&path, b"fixture").unwrap();
                path
            })
            .collect();
        let found = candidate_binaries(None, Some(&root), many);
        assert_eq!(found.len(), 12);
        assert_eq!(
            found.first(),
            Some(&root.join("dependencies/chromium/chrome.exe"))
        );
        let headless = root.join("dependencies/chromium/chrome-headless-shell.exe");
        std::fs::write(&headless, b"fixture").unwrap();
        assert_eq!(
            candidate_binaries(None, Some(&root), vec![]).first(),
            Some(&headless)
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn browser_startup_budget_reserves_time_for_fallback() {
        let remaining = Duration::from_secs(20);
        let first = candidate_budget(remaining, 0, 12);
        assert!(first > Duration::ZERO);
        assert!(first * 11 <= Duration::from_secs(15));
        assert_eq!(
            candidate_budget(Duration::from_secs(5), 11, 12),
            Duration::from_secs(5)
        );
    }

    #[test]
    fn event_buffer_is_bounded_and_retains_a_load_signal() {
        let mut events = Vec::new();
        retain_event(&mut events, json!({"method":"Page.loadEventFired"}), 100);
        for index in 0..(MAX_EVENTS * 3) {
            retain_event(
                &mut events,
                json!({"method":"Runtime.event","index":index}),
                100,
            );
        }
        assert_eq!(events.len(), MAX_EVENTS);
        assert!(events.iter().any(|(name, _)| name == "Page.loadEventFired"));
        assert_eq!(
            events.last().unwrap().1["index"],
            (MAX_EVENTS * 3 - 1) as u64
        );
        retain_event(
            &mut events,
            json!({"method":"oversized"}),
            MAX_EVENT_BYTES + 1,
        );
        assert_eq!(events.len(), MAX_EVENTS);
        assert!(!events.iter().any(|(name, _)| name == "oversized"));
    }

    #[test]
    fn load_events_coalesce_only_within_their_actual_flat_session() {
        let mut events = Vec::new();
        for (session, timestamp) in [("first", 1), ("second", 2), ("first", 3)] {
            retain_event(
                &mut events,
                json!({"method":"Page.loadEventFired","sessionId":session,"params":{"timestamp":timestamp}}),
                100,
            );
        }
        assert_eq!(events.len(), 2);
        assert!(events
            .iter()
            .any(|(_, event)| event["sessionId"] == "first" && event["params"]["timestamp"] == 3));
        assert!(events
            .iter()
            .any(|(_, event)| event["sessionId"] == "second" && event["params"]["timestamp"] == 2));
        retain_event(
            &mut events,
            json!({"method":"Page.loadEventFired","params":{"timestamp":4}}),
            100,
        );
        assert_eq!(
            events.len(),
            3,
            "an unscoped event cannot erase scoped evidence"
        );
    }
    #[test]
    fn document_status_survives_event_flood_without_storing_headers_or_urls() {
        let mut events = Vec::new();
        retain_event(
            &mut events,
            json!({"method":"Network.responseReceived","params":{"type":"Document","frameId":"frame","loaderId":"loader","response":{"status":404,"url":"https://example.invalid/private","headers":{"Authorization":"secret"}}}}),
            MAX_EVENT_BYTES + 1,
        );
        for index in 0..MAX_EVENTS * 3 {
            retain_event(
                &mut events,
                json!({"method":"Runtime.event","index":index}),
                100,
            );
        }
        assert_eq!(events.len(), MAX_EVENTS);
        let event = events
            .iter()
            .find(|(name, _)| name == "Network.responseReceived")
            .unwrap();
        assert_eq!(event.1.pointer("/params/status"), Some(&json!(404)));
        assert_eq!(
            event.1.pointer("/params/url_sha256"),
            Some(&json!(waypoint_domain::sha256_hex(
                b"https://example.invalid/private"
            )))
        );
        let serialized = event.1.to_string();
        assert!(!serialized.contains("secret"));
        assert!(!serialized.contains("example.invalid"));
        retain_event(
            &mut events,
            json!({"method":"Network.responseReceived","params":{"type":"Image","response":{"status":404}}}),
            100,
        );
        assert_eq!(
            events
                .iter()
                .filter(|(name, _)| name == "Network.responseReceived")
                .count(),
            1
        );
    }

    #[test]
    fn command_timeout_is_not_inherited_from_short_event_poll() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let worker = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut socket = tungstenite::accept(stream).unwrap();
            let request = socket.read().unwrap().into_text().unwrap();
            let request: Value = serde_json::from_str(&request).unwrap();
            std::thread::sleep(Duration::from_millis(250));
            socket
                .send(Message::Text(
                    json!({"id":request["id"],"result":{"ok":true}})
                        .to_string()
                        .into(),
                ))
                .unwrap();
        });
        let (socket, _) = tungstenite::connect(format!("ws://{addr}")).unwrap();
        let mut cdp = Cdp {
            transport: ProtocolTransport::WebSocket(Box::new(socket)),
            next_id: 0,
            session: String::new(),
            events: vec![],
            timeout: Duration::from_secs(2),
            observed_non_read_requests: 0,
            #[cfg(windows)]
            replay_refusals: 0,
            paused_event_lost: false,
            #[cfg(windows)]
            call_timings: None,
        };
        cdp.pump(Duration::from_millis(40));
        let response = cdp
            .call_browser("Test.delayed", json!({}))
            .expect("the command gets its own timeout");
        assert_eq!(response["ok"], true);
        worker.join().unwrap();
    }

    #[test]
    fn unparseable_response_is_reported_without_waiting_for_another_reply() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let worker = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut socket = tungstenite::accept(stream).unwrap();
            let request: Value =
                serde_json::from_str(&socket.read().unwrap().into_text().unwrap()).unwrap();
            let nested = format!("{}0{}", "[".repeat(140), "]".repeat(140));
            socket
                .send(Message::Text(
                    format!("{{\"id\":{},\"result\":{nested}}}", request["id"]).into(),
                ))
                .unwrap();
        });
        let (socket, _) = tungstenite::connect(format!("ws://{addr}")).unwrap();
        let mut cdp = Cdp {
            transport: ProtocolTransport::WebSocket(Box::new(socket)),
            next_id: 0,
            session: String::new(),
            events: vec![],
            timeout: Duration::from_secs(2),
            observed_non_read_requests: 0,
            #[cfg(windows)]
            replay_refusals: 0,
            paused_event_lost: false,
            #[cfg(windows)]
            call_timings: None,
        };
        let error = cdp.call_browser("Test.deep", json!({})).unwrap_err();
        assert!(
            error
                .0
                .contains("invalid or too deeply nested browser response"),
            "{error}"
        );
        assert!(cdp.fail_next_paused_request().is_err());
        worker.join().unwrap();
    }
}
