//! Read committed capture evidence without holding the workspace owner.
use super::{capture_child, read_verified_report, status, SelectedReport, Status};
use crate::http_server::{Request, Response, Server};
use processkit::{ProcessGroup, ProcessGroupOptions};
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread::JoinHandle,
    time::Duration,
};
use tokio::{io::AsyncReadExt, time};
use waypoint_store::source_runs::SourceRun;
use waypoint_workspace::Workspace;

pub(crate) const WORKER_FLAG: &str = "--job-source-report-worker";
const WORKSPACE_ROOT: &str = "WAYPOINT_SOURCE_REPORT_WORKSPACE";
const INPUT_BYTES: usize = 64 * 1024;
const WORKER_MEMORY: u64 = 512 * 1024 * 1024;
// Leave room in the HTTP deadline to verify exit and return an explicit result.
const READ_TIMEOUT: Duration = Duration::from_secs(5);
const WAITERS: usize = 3;
const REPORT_UNAVAILABLE: &str =
    "The saved page report could not be verified. Available files remain in the application record.";
const EXIT_UNCONFIRMED: &str = "The report reader could not be closed. Reopen Smart Jobseeker.";

struct Outcome {
    result: Result<Value, String>,
    exit_verified: bool,
}

struct Reading {
    waiters: Vec<(usize, SelectedReport)>,
    cancelled: Arc<AtomicBool>,
    worker: JoinHandle<Outcome>,
}

#[derive(Default)]
pub(crate) struct Pending {
    reading: Option<Reading>,
    exit_unconfirmed: bool,
}

impl Pending {
    pub(crate) fn handle(
        &mut self,
        ws: &Workspace,
        server: &mut Server,
        connection: usize,
        request: &Request,
    ) -> bool {
        if request.method != "POST"
            || !matches!(
                request.path.as_str(),
                "/api/job-source/pending" | "/api/job-source/status"
            )
        {
            return false;
        }
        let selection = (|| {
            let body: Value = serde_json::from_slice(&request.body).map_err(|_| "invalid JSON")?;
            let id = if request.path == "/api/job-source/status" {
                Some(
                    body["task_id"]
                        .as_str()
                        .ok_or("Missing page-copy identity")?,
                )
            } else {
                None
            };
            status(ws, id)
        })();
        match selection {
            Ok(Status::Immediate(value)) => respond(server, connection, Ok(value)),
            Ok(Status::Report(report)) => match self.start(ws, connection, report) {
                Ok(()) => {}
                Err(error) => send(
                    server,
                    connection,
                    "503 Service Unavailable",
                    json!({"error":error}),
                ),
            },
            Err(error) => respond(server, connection, Err(error)),
        }
        true
    }

    fn start(
        &mut self,
        ws: &Workspace,
        connection: usize,
        report: SelectedReport,
    ) -> Result<(), String> {
        if self.exit_unconfirmed {
            return Err(EXIT_UNCONFIRMED.into());
        }
        if let Some(reading) = &mut self.reading {
            if reading.waiters.first().is_some_and(|(_, existing)| {
                existing.run.task_id == report.run.task_id
                    && existing.run.receipt == report.run.receipt
            }) && reading.waiters.len() < WAITERS
            {
                reading.waiters.push((connection, report));
                return Ok(());
            }
            return Err("A saved page report is being checked. Try again shortly.".into());
        }
        let root = ws
            .db_path
            .as_deref()
            .and_then(Path::parent)
            .ok_or("Page copy directory is unavailable")?
            .to_owned();
        let request =
            serde_json::to_vec(&report.run).map_err(|_| "Cannot encode report request")?;
        if request.len() > INPUT_BYTES {
            return Err("Report request exceeds its size limit".into());
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = cancelled.clone();
        let worker = std::thread::Builder::new()
            .name("source-report-verification".into())
            .spawn(move || {
                let mut exit_verified = true;
                let result = read(root, request, &stop, &mut exit_verified);
                Outcome {
                    result,
                    exit_verified,
                }
            })
            .map_err(|_| "Cannot start report verification")?;
        self.reading = Some(Reading {
            waiters: vec![(connection, report)],
            cancelled,
            worker,
        });
        Ok(())
    }

    pub(crate) fn poll(&mut self, ws: &Workspace, server: &mut Server) {
        let Some(reading) = &mut self.reading else {
            return;
        };
        reading.waiters.retain(|(id, _)| server.is_handling(*id));
        if reading.waiters.is_empty() {
            reading.cancelled.store(true, Ordering::Release);
        }
        if !reading.worker.is_finished() {
            return;
        }
        let reading = self.reading.take().expect("finished report reader");
        let result = reading.worker.join().unwrap_or_else(|_| Outcome {
            result: Err(EXIT_UNCONFIRMED.into()),
            exit_verified: false,
        });
        if !result.exit_verified {
            self.exit_unconfirmed = true;
            eprintln!("{EXIT_UNCONFIRMED}");
        }
        for (id, report) in reading.waiters {
            respond(server, id, report.finish(ws, result.result.clone()));
        }
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        if let Some(reading) = self.reading.take() {
            reading.cancelled.store(true, Ordering::Release);
            if !reading
                .worker
                .join()
                .is_ok_and(|outcome| outcome.exit_verified)
            {
                eprintln!("{EXIT_UNCONFIRMED}");
            }
        }
    }
}

fn respond(server: &mut Server, id: usize, result: Result<Value, String>) {
    match result {
        Ok(value) => send(server, id, "200 OK", value),
        Err(error) => send(server, id, "400 Bad Request", json!({"error":error})),
    }
}

fn send(server: &mut Server, id: usize, status: &str, value: Value) {
    let mut response = Response::default();
    crate::json_reply(&mut response, status, value);
    if let Err(error) = server.respond(id, response) {
        eprintln!("Local report response failed: {error}");
    }
}

fn read(
    root: PathBuf,
    request: Vec<u8>,
    stop: &AtomicBool,
    exit_verified: &mut bool,
) -> Result<Value, String> {
    let mut memory =
        sysinfo::System::new().map_err(|_| "Cannot sample memory for report verification")?;
    memory.refresh_memory();
    super::host_reserve(
        memory.available_memory().saturating_sub(WORKER_MEMORY),
        memory.total_memory(),
    )
    .map_err(|_| "Report verification is paused to preserve host memory. Try again shortly.")?;
    let exe = std::env::current_exe().map_err(|_| "Cannot locate the report worker")?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "Cannot start the report worker runtime")?;
    runtime.block_on(async {
        if stop.load(Ordering::Acquire) {
            return Err("The report check was stopped".into());
        }
        let group = ProcessGroup::with_options(ProcessGroupOptions::default().max_memory(WORKER_MEMORY))
            .map_err(|_| "Cannot contain the report worker")?;
        let mut child = capture_child::gated_command(&exe)
            .arg(WORKER_FLAG)
            .env(WORKSPACE_ROOT, root)
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Cannot start the report worker")?;
        *exit_verified = false;
        let mut contained = false;
        let result = async {
            let pid = child.id().ok_or("The report worker has no process identity")?;
            group.adopt(&child).map_err(|_| "Cannot assign the report worker to its owned group")?;
            contained = true;
            capture_child::verify_member(&group, pid)?;
            let verify = async {
                capture_child::send(&mut child, &request)
                    .await.map_err(|_| "Cannot request report verification")?;
                let mut output = Vec::new();
                child.stdout.take().ok_or("The report worker has no result pipe")?
                    .take(super::SOURCE_SUMMARY_BYTES as u64 + 1)
                    .read_to_end(&mut output).await.map_err(|_| REPORT_UNAVAILABLE)?;
                if output.len() > super::SOURCE_SUMMARY_BYTES {
                    return Err("The verified report exceeds its size limit");
                }
                if !child.wait().await.map_err(|_| REPORT_UNAVAILABLE)?.success() {
                    return Err(REPORT_UNAVAILABLE);
                }
                Ok(output)
            };
            let cancelled = async {
                while !stop.load(Ordering::Acquire) {
                    time::sleep(Duration::from_millis(50)).await;
                }
            };
            tokio::select! {
                output = time::timeout(READ_TIMEOUT, verify) => {
                    output.map_err(|_| "Report verification timed out. Try again to check the saved report.")?
                        .map_err(str::to_owned)
                }
                _ = cancelled => Err("The report check was stopped".into()),
            }
        }.await;
        capture_child::drain(&group, &mut child, contained)
            .await.map_err(|_| EXIT_UNCONFIRMED)?;
        *exit_verified = true;
        serde_json::from_slice(&result?).map_err(|_| REPORT_UNAVAILABLE.into())
    })
}

pub(crate) fn worker_main() -> i32 {
    // The parent releases input only after Job admission. EOF exits before
    // inspecting the workspace, including if the launcher itself is lost.
    let mut bytes = Vec::new();
    if std::io::stdin()
        .take(INPUT_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .is_err()
        || bytes.is_empty()
        || bytes.len() > INPUT_BYTES
    {
        return 1;
    }
    let result = (|| {
        let run: SourceRun = serde_json::from_slice(&bytes).ok()?;
        if !super::checked_id(&run.task_id) || run.state.active() || run.receipt.is_none() {
            return None;
        }
        let root = PathBuf::from(std::env::var_os(WORKSPACE_ROOT)?);
        if !root.is_absolute() {
            return None;
        }
        let value = read_verified_report(&root, &run).ok()?;
        let mut output = std::io::stdout().lock();
        serde_json::to_writer(&mut output, &value).ok()?;
        output.flush().ok()
    })();
    i32::from(result.is_none())
}
