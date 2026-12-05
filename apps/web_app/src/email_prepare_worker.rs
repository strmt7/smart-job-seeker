//! Run local MIME and audit-record preparation in a bounded Windows Job.
use super::capture_child::{FileWorker, FILE_EXIT_UNCONFIRMED};
use crate::email_prepare::{Preparation, Receipt, SavedDraft, DRAFT_BYTES};
use crate::http_server::{Request, Response, Server};
use serde_json::json;
use std::{
    io::{Read, Write},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread::{self, JoinHandle},
    time::Duration,
};
use waypoint_workspace::Workspace;

pub(crate) const WORKER_FLAG: &str = "--email-draft-worker";
const DATABASE: &str = "WAYPOINT_EMAIL_PREPARATION_DATABASE";
const INPUT_BYTES: usize = 256 * 1024;
const RECEIPT_BYTES: usize = 4096;
// Leave room in the 30-second HTTP deadline for response admission and Job drain.
const PREPARE_TIMEOUT: Duration = Duration::from_secs(15);
const BAD_RECEIPT: &str = "The saved email draft receipt could not be verified.";

enum WorkerReply {
    Saved(Receipt, Response),
    Refused(String),
}

struct Outcome {
    result: Result<WorkerReply, String>,
    exit_verified: bool,
}

struct Running {
    connection: usize,
    preparation: Preparation,
    stop: Arc<AtomicBool>,
    worker: JoinHandle<Outcome>,
}

#[derive(Default)]
pub(crate) struct Pending {
    running: Option<Running>,
    exit_unconfirmed: bool,
}

impl Pending {
    /// Admits a draft-preparation POST `request` using the current `ws`.
    /// Returns true if it gained ownership of `connection`, either by replying
    /// through `server` or by starting the preparation worker. Returns false for
    /// unrelated routes.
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
                "/api/email-draft" | "/api/gmail/prepare-application"
            )
        {
            return false;
        }
        if self.exit_unconfirmed {
            respond_error(
                server,
                connection,
                "503 Service Unavailable",
                FILE_EXIT_UNCONFIRMED,
            );
            return true;
        }
        if self.running.is_some() {
            respond_error(
                server,
                connection,
                "503 Service Unavailable",
                "An email draft is being prepared. Try again shortly.",
            );
            return true;
        }
        let prepared = if request.body.len() > INPUT_BYTES {
            Err("The email draft request exceeds its size limit".into())
        } else {
            serde_json::from_slice(&request.body)
                .map_err(|_| "invalid JSON".to_owned())
                .and_then(|value| {
                    Preparation::admit(ws, &value, request.path == "/api/gmail/prepare-application")
                })
        };
        match prepared {
            Err(error) => respond_error(server, connection, "400 Bad Request", &error),
            Ok(preparation) => match launch(ws, connection, preparation) {
                Ok(running) => self.running = Some(running),
                Err(error) => respond_error(server, connection, "503 Service Unavailable", &error),
            },
        }
        true
    }

    /// Collects the active worker result and checks its saved receipt against `ws`.
    /// Replies through `server` only while the original connection is waiting.
    /// Requests worker stop if that connection has gone away.
    pub(crate) fn poll(&mut self, ws: &Workspace, server: &mut Server) {
        let Some(running) = &self.running else { return };
        if !server.is_handling(running.connection) {
            running.stop.store(true, Ordering::Release);
        }
        if !running.worker.is_finished() {
            return;
        }
        let running = self.running.take().expect("finished email draft worker");
        let outcome = running.worker.join().unwrap_or_else(|_| Outcome {
            result: Err(FILE_EXIT_UNCONFIRMED.into()),
            exit_verified: false,
        });
        self.exit_unconfirmed = !outcome.exit_verified;
        if self.exit_unconfirmed {
            eprintln!("{FILE_EXIT_UNCONFIRMED}");
        }
        if !server.is_handling(running.connection) {
            return;
        }
        match outcome.result {
            Ok(WorkerReply::Saved(receipt, response)) => {
                match running.preparation.acknowledge(ws, &receipt) {
                    Ok(()) => respond(server, running.connection, response),
                    Err(error) => respond_error(server, running.connection, "409 Conflict", &error),
                }
            }
            Ok(WorkerReply::Refused(error)) => {
                respond_error(server, running.connection, "400 Bad Request", &error)
            }
            Err(error) => respond_error(
                server,
                running.connection,
                "503 Service Unavailable",
                &error,
            ),
        }
    }
}

impl Pending {
    /// Requests cancellation of the running email preparation worker if present, without joining
    /// it.
    pub(crate) fn request_stop(&self) {
        if let Some(running) = &self.running {
            running.stop.store(true, Ordering::Release);
        }
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        self.request_stop();
        if let Some(running) = self.running.take() {
            if !running
                .worker
                .join()
                .is_ok_and(|outcome| outcome.exit_verified)
            {
                eprintln!("{FILE_EXIT_UNCONFIRMED}");
            }
        }
    }
}

fn launch(ws: &Workspace, connection: usize, preparation: Preparation) -> Result<Running, String> {
    let path = ws
        .db_path
        .clone()
        .ok_or("Email draft requires a disk-backed workspace")?;
    let request =
        serde_json::to_vec(&preparation).map_err(|_| "Cannot encode email preparation request")?;
    if request.len() > INPUT_BYTES {
        return Err("The email draft request exceeds its size limit".into());
    }
    let stop = Arc::new(AtomicBool::new(false));
    let cancel = stop.clone();
    let worker = thread::Builder::new()
        .name("email-draft-preparation".into())
        .spawn(move || {
            let mut exit_verified = true;
            let result = FileWorker {
                flag: WORKER_FLAG,
                path_env: DATABASE,
                output_bytes: DRAFT_BYTES + RECEIPT_BYTES + 1,
                timeout: PREPARE_TIMEOUT,
            }
            .read(path, request, &cancel, &mut exit_verified)
            .and_then(|output| decode(&output));
            Outcome {
                result,
                exit_verified,
            }
        })
        .map_err(|_| "Cannot start email draft preparation")?;
    Ok(Running {
        connection,
        preparation,
        stop,
        worker,
    })
}

fn decode(output: &[u8]) -> Result<WorkerReply, String> {
    let split = output
        .iter()
        .take(RECEIPT_BYTES + 1)
        .position(|byte| *byte == b'\n')
        .ok_or(BAD_RECEIPT)?;
    let receipt: Result<Receipt, String> =
        serde_json::from_slice(&output[..split]).map_err(|_| BAD_RECEIPT)?;
    let mime = &output[split + 1..];
    let receipt = match receipt {
        Ok(receipt) => receipt,
        Err(error) if mime.is_empty() => return Ok(WorkerReply::Refused(error)),
        Err(_) => return Err(BAD_RECEIPT.into()),
    };
    if mime.is_empty()
        || mime.len() > DRAFT_BYTES
        || mime.len() != receipt.mime_bytes
        || waypoint_domain::sha256_hex(mime) != receipt.mime_sha256
    {
        return Err(BAD_RECEIPT.into());
    }
    let mut response = Response::default();
    crate::email_document_reply(&mut response, mime, receipt.evidence_status());
    Ok(WorkerReply::Saved(receipt, response))
}

fn respond(server: &mut Server, connection: usize, response: Response) {
    if let Err(error) = server.respond(connection, response) {
        eprintln!("Local email draft response failed: {error}");
    }
}

fn respond_error(server: &mut Server, connection: usize, status: &str, detail: &str) {
    let mut response = Response::default();
    crate::json_reply(&mut response, status, json!({"error":detail}));
    respond(server, connection, response);
}

/// Reads one bounded preparation request, saves its unsent draft evidence and writes the receipt
/// and MIME result to stdout. Returns zero for completed output, one for worker failure.
pub(crate) fn worker_main() -> i32 {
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
        let preparation: Preparation = serde_json::from_slice(&bytes).ok()?;
        let path = PathBuf::from(std::env::var_os(DATABASE)?);
        if !path.is_absolute() {
            return None;
        }
        let result = Workspace::open_archive_reader(&path)
            .map_err(|_| {
                "The active workspace could not be opened for email draft preparation".into()
            })
            .and_then(|ws| preparation.save(&ws));
        let (receipt, mime): (Result<Receipt, String>, Vec<u8>) = match result {
            Ok(SavedDraft { receipt, mime }) => (Ok(receipt), mime),
            Err(error) => (Err(error), Vec::new()),
        };
        let mut output = std::io::stdout().lock();
        serde_json::to_writer(&mut output, &receipt).ok()?;
        output.write_all(b"\n").ok()?;
        output.write_all(&mime).ok()?;
        output.flush().ok()
    })();
    i32::from(result.is_none())
}
