//! Bound archive I/O without making held files delay workspace controls.
use super::capture_child::{FileWorker, FILE_EXIT_UNCONFIRMED, FILE_TIMEOUT};
use crate::attempt_history::{self, ReadRequest, ReadResult, ReviewRevision, Route};
use crate::email_action::{self, EmailAction, PacketProof, RecordStatus, RehearsalRecord};
use crate::http_server::{Request, Response, Server};
use crate::request_error::RequestError;
use crate::workspace_read;
use crate::workspace_upload::{self, Upload};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    io::{BufRead, Read, Write},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread::{self, JoinHandle},
    time::Duration,
};
use waypoint_domain::Sha256Digest;
use waypoint_workspace::Workspace;

pub(crate) const WORKER_FLAG: &str = "--application-archive-reader";
const DATABASE: &str = "WAYPOINT_ARCHIVE_DATABASE";
const INPUT_BYTES: usize = 4096;
// Both an eight MiB answer snapshot and a six MiB PNG encoded in base64
// need room for projection metadata below the 32 MiB HTTP response budget.
const OUTPUT_BYTES: usize = 16 * 1024 * 1024;
// Leave transport capacity for Stop, workspace controls and report verification.
const WAITING: usize = 2;
const RANK_TIMEOUT: Duration = Duration::from_secs(20);
const BUSY: &str = "Saved application records are being read. Try again shortly.";
const UNAVAILABLE: &str = "The application record reader returned an invalid response.";

enum Finished {
    Listing {
        listing: crate::attempt_record::HistoryPage,
        revision: Sha256Digest,
    },
    Rebuild(Box<crate::attempt_record::HistoryRebuild>),
    Response {
        response: Response,
        profile_revision: Option<Sha256Digest>,
    },
    WorkspaceResponse(Response),
    DocumentSaved(String),
    DocumentBusy,
    SavedReview {
        value: Value,
        revision: ReviewRevision,
    },
    Packet(PacketProof),
    Rehearsal {
        id: String,
        saved: bool,
    },
    Refused(String),
}

#[derive(Deserialize, Serialize)]
enum Task {
    Read(ReadRequest),
    ReadWorkspace(workspace_read::Read),
    WriteDocument(Upload),
    VerifyPacket(EmailAction),
    SaveRehearsal(RehearsalRecord),
}

#[derive(Deserialize, Serialize)]
enum Receipt {
    Read(ReadResult),
    Packet(PacketProof),
    Rehearsal { id: String, saved: bool },
    DocumentSaved { id: String },
    DocumentBusy,
}

struct Outcome {
    result: Result<Finished, String>,
    exit_verified: bool,
}

struct Reading {
    connection: usize,
    task: Task,
    cancel: Arc<AtomicBool>,
    worker: JoinHandle<Outcome>,
}

#[derive(Default)]
pub(crate) struct Pending {
    reading: Option<Reading>,
    // At most two queued upload bodies in addition to the active file worker.
    waiting: VecDeque<(usize, Task, Vec<u8>)>,
    exit_unconfirmed: bool,
    ranking_only: bool,
}

impl Pending {
    /// Creates a fresh pending reader lane restricted to ranking requests.
    pub(crate) fn for_ranking() -> Self {
        Self {
            reading: None,
            waiting: VecDeque::new(),
            exit_unconfirmed: false,
            ranking_only: true,
        }
    }

    /// Admits a framed `request` for this worker lane using the current `ws`.
    /// Returns true if it replied through `server` or queued work for `connection`.
    /// An admitted upload transfers its raw body into the queue. A request
    /// outside this lane returns false with its body intact.
    pub(crate) fn handle(
        &mut self,
        ws: &Workspace,
        server: &mut Server,
        connection: usize,
        request: &mut Request,
    ) -> bool {
        let workspace = workspace_read::Route::select(request);
        if self.ranking_only != matches!(workspace, Some(workspace_read::Route::RankedPage)) {
            return false;
        }
        if workspace.is_none() && request.method != "POST" {
            return false;
        }
        let read = Route::select(&request.path);
        let email = email_action::Route::select(&request.path);
        let upload = request.path == workspace_upload::PATH;
        if workspace.is_none() && read.is_none() && email.is_none() && !upload {
            return false;
        }
        if self.exit_unconfirmed || self.waiting.len() >= WAITING {
            let reason = if self.exit_unconfirmed {
                FILE_EXIT_UNCONFIRMED
            } else {
                BUSY
            };
            respond(server, connection, unavailable(reason));
            return true;
        }
        let parsed = if upload {
            Upload::bind(request)
                .map(Task::WriteDocument)
                .map_err(|error| error.to_string())
        } else if let Some(route) = workspace {
            route
                .bind(ws, request)
                .map(Task::ReadWorkspace)
                .map_err(|error| error.to_string())
        } else if request.body.len() > INPUT_BYTES {
            Err("Application record request exceeds its size limit".into())
        } else {
            serde_json::from_slice(&request.body)
                .map_err(|_| "invalid JSON".to_owned())
                .and_then(|body| match read {
                    Some(route) => ReadRequest::prepare(ws, route, &body).map(Task::Read),
                    None => EmailAction::admit(ws, email.expect("email route selected"), &body)
                        .map(Task::VerifyPacket),
                })
        };
        match parsed {
            Ok(task) => {
                let payload = if upload {
                    std::mem::take(&mut request.body)
                } else {
                    Vec::new()
                };
                self.waiting.push_back((connection, task, payload));
            }
            Err(error) => respond(server, connection, bad_request(error)),
        }
        true
    }

    /// Advances pending work and finalizes completed results against `ws`.
    /// Uses `server` to identify disconnected waiters and reply to live ones.
    /// Refuses queued work if the previous worker's exit is unconfirmed.
    pub(crate) fn poll(&mut self, ws: &mut Workspace, server: &mut Server) {
        self.waiting
            .retain(|(connection, _, _)| server.is_handling(*connection));
        if let Some(reading) = &self.reading {
            if !server.is_handling(reading.connection) {
                reading.cancel.store(true, Ordering::Release);
            }
            if !reading.worker.is_finished() {
                return;
            }
        }
        if let Some(reading) = self.reading.take() {
            let outcome = reading.worker.join().unwrap_or_else(|_| Outcome {
                result: Err(FILE_EXIT_UNCONFIRMED.into()),
                exit_verified: false,
            });
            self.exit_unconfirmed = !outcome.exit_verified;
            if self.exit_unconfirmed {
                eprintln!("{FILE_EXIT_UNCONFIRMED}");
            }
            if server.is_handling(reading.connection) {
                self.complete(ws, server, reading.connection, reading.task, outcome.result);
            }
        }
        while let Some((connection, task, payload)) = self.waiting.pop_front() {
            if self.exit_unconfirmed {
                respond(server, connection, task.start_failed(FILE_EXIT_UNCONFIRMED));
                continue;
            }
            match launch(ws, connection, task, payload) {
                Ok(reading) => {
                    self.reading = Some(reading);
                    break;
                }
                Err(response) => respond(server, connection, response),
            }
        }
    }

    fn complete(
        &mut self,
        ws: &mut Workspace,
        server: &mut Server,
        connection: usize,
        task: Task,
        result: Result<Finished, String>,
    ) {
        if let Task::SaveRehearsal(record) = task {
            let status = match result {
                Ok(Finished::Rehearsal { id, saved }) if id == record.id => {
                    if saved {
                        RecordStatus::Saved
                    } else {
                        RecordStatus::Failed
                    }
                }
                _ => RecordStatus::Unconfirmed,
            };
            respond(
                server,
                connection,
                json_response("200 OK", record.reply(status)),
            );
            return;
        }
        let response = match (task, result) {
            (Task::WriteDocument(upload), Ok(Finished::DocumentSaved(id))) if id == upload.id => {
                json_response("200 OK", json!({"id":id}))
            }
            (Task::WriteDocument(_), Ok(Finished::DocumentBusy)) => {
                let mut response = Response::default();
                RequestError::WorkspaceBusy.reply(&mut response);
                response
            }
            (Task::WriteDocument(_), _) => json_response(
                "503 Service Unavailable",
                json!({"code":"upload_unconfirmed","error":"The upload outcome could not be confirmed. Refresh Documents before retrying."}),
            ),
            (_, Err(error)) => unavailable(&error),
            (_, Ok(Finished::Refused(error))) => bad_request(error),
            (Task::Read(request), Ok(finished)) => finish_read(ws, &request, finished),
            (Task::ReadWorkspace(_), Ok(Finished::WorkspaceResponse(response))) => response,
            (Task::VerifyPacket(action), Ok(Finished::Packet(proof))) => {
                match action.finish(ws, proof) {
                    Ok(email_action::Completion::Approved(value)) => json_response("200 OK", value),
                    Ok(email_action::Completion::Rehearsed(record)) => {
                        self.waiting.push_front((
                            connection,
                            Task::SaveRehearsal(record),
                            Vec::new(),
                        ));
                        return;
                    }
                    Err(error) => bad_request(error),
                }
            }
            _ => unavailable(UNAVAILABLE),
        };
        respond(server, connection, response);
    }
}

impl Pending {
    /// Requests cancellation of the active archive reader if present; does not join it.
    pub(crate) fn request_stop(&self) {
        if let Some(reading) = &self.reading {
            reading.cancel.store(true, Ordering::Release);
        }
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        self.request_stop();
        if let Some(reading) = self.reading.take() {
            if !reading
                .worker
                .join()
                .is_ok_and(|outcome| outcome.exit_verified)
            {
                eprintln!("{FILE_EXIT_UNCONFIRMED}");
            }
        }
    }
}

impl Task {
    fn start_failed(&self, reason: &str) -> Response {
        match self {
            Self::SaveRehearsal(record) => {
                json_response("200 OK", record.reply(RecordStatus::Failed))
            }
            _ => unavailable(reason),
        }
    }

    fn execute_from_disk(self, database: &std::path::Path) -> Result<Receipt, String> {
        let root = database
            .parent()
            .ok_or("Application record directory is unavailable")?;
        match self {
            Self::Read(request) => request.execute_from_disk(database).map(Receipt::Read),
            Self::ReadWorkspace(_) | Self::WriteDocument(_) => Err(UNAVAILABLE.into()),
            Self::VerifyPacket(action) => action.verify(root).map(Receipt::Packet),
            Self::SaveRehearsal(record) => {
                let saved = record.save(root).is_ok();
                Ok(Receipt::Rehearsal {
                    id: record.id,
                    saved,
                })
            }
        }
    }
}

fn finish_read(ws: &Workspace, request: &ReadRequest, finished: Finished) -> Response {
    let value = match finished {
        Finished::Listing { listing, revision } => {
            attempt_history::finish_listing(ws, &request.job, listing, revision)
        }
        Finished::Rebuild(read) => attempt_history::finish_history_rebuild(ws, &request.job, *read),
        Finished::SavedReview { value, revision } => {
            attempt_history::finish_saved_review(ws, &request.job, value, revision)
        }
        Finished::Response {
            response,
            profile_revision,
        } => {
            return match attempt_history::check_answer_profile(ws, profile_revision) {
                Ok(()) => response,
                Err(error) => unavailable(&error),
            };
        }
        _ => return unavailable(UNAVAILABLE),
    };
    match value {
        Ok(value) => json_response("200 OK", value),
        Err(error) => unavailable(&error),
    }
}

fn launch(
    ws: &Workspace,
    connection: usize,
    task: Task,
    payload: Vec<u8>,
) -> Result<Reading, Response> {
    let path = ws
        .db_path
        .clone()
        .ok_or_else(|| task.start_failed("Application record database is unavailable"))?;
    let mut bytes = serde_json::to_vec(&task)
        .map_err(|_| task.start_failed("Cannot encode application record request"))?;
    if matches!(&task, Task::WriteDocument(_)) {
        bytes.push(b'\n');
    }
    if bytes.len() > INPUT_BYTES {
        return Err(task.start_failed("Application record request exceeds its size limit"));
    }
    let workspace_reply = matches!(&task, Task::ReadWorkspace(_));
    let ranked_page = matches!(
        &task,
        Task::ReadWorkspace(workspace_read::Read::RankedPage(_))
    );
    let cancel = Arc::new(AtomicBool::new(false));
    let stop = cancel.clone();
    let worker = thread::Builder::new()
        .name("application-archive-read".into())
        .spawn(move || {
            let mut exit_verified = true;
            let result = FileWorker {
                flag: WORKER_FLAG,
                path_env: DATABASE,
                output_bytes: if workspace_reply {
                    Response::MAX_WORKER_REPLY_BYTES
                } else {
                    OUTPUT_BYTES
                },
                timeout: if ranked_page {
                    RANK_TIMEOUT
                } else {
                    FILE_TIMEOUT
                },
            }
            .exchange(path, bytes, payload, &stop, &mut exit_verified)
            .and_then(|bytes| {
                if workspace_reply {
                    Response::from_worker_reply(bytes)
                        .map(Finished::WorkspaceResponse)
                        .ok_or_else(|| UNAVAILABLE.to_owned())
                } else {
                    decode(&bytes)
                }
            });
            Outcome {
                result,
                exit_verified,
            }
        })
        .map_err(|_| task.start_failed("Cannot start the application record worker"))?;
    Ok(Reading {
        connection,
        task,
        cancel,
        worker,
    })
}

fn decode(bytes: &[u8]) -> Result<Finished, String> {
    let receipt: Result<Receipt, String> =
        serde_json::from_slice(bytes).map_err(|_| UNAVAILABLE)?;
    Ok(match receipt {
        Ok(Receipt::Read(ReadResult::Listing { listing, revision })) => {
            Finished::Listing { listing, revision }
        }
        Ok(Receipt::Read(ReadResult::Rebuild(read))) => Finished::Rebuild(read),
        Ok(Receipt::Read(ReadResult::Attempt {
            value,
            profile_revision,
        })) => Finished::Response {
            response: json_response("200 OK", value),
            profile_revision,
        },
        Ok(Receipt::Read(ReadResult::SavedReview { value, revision })) => {
            Finished::SavedReview { value, revision }
        }
        Ok(Receipt::Packet(proof)) => Finished::Packet(proof),
        Ok(Receipt::Rehearsal { id, saved }) => Finished::Rehearsal { id, saved },
        Ok(Receipt::DocumentSaved { id }) => Finished::DocumentSaved(id),
        Ok(Receipt::DocumentBusy) => Finished::DocumentBusy,
        Err(error) => Finished::Refused(error),
    })
}

fn respond(server: &mut Server, connection: usize, response: Response) {
    if let Err(error) = server.respond(connection, response) {
        eprintln!("Local application record response failed: {error}");
    }
}

fn unavailable(reason: &str) -> Response {
    json_response("503 Service Unavailable", json!({"error":reason}))
}

fn bad_request(error: String) -> Response {
    json_response("400 Bad Request", json!({"error":error}))
}

fn json_response(status: &str, value: Value) -> Response {
    let mut response = Response::default();
    crate::json_reply(&mut response, status, value);
    response
}

/// Reads one bounded framed worker request and returns its route-specific response or write
/// receipt through stdout. Returns zero for successful response output, one for incomplete worker
/// execution.
pub(crate) fn worker_main() -> i32 {
    // The parent sends the request only after the child is in its owned Job.
    let mut input = std::io::stdin().lock();
    let mut bytes = Vec::new();
    if input
        .by_ref()
        .take(INPUT_BYTES as u64 + 1)
        .read_until(b'\n', &mut bytes)
        .is_err()
        || bytes.is_empty()
        || bytes.len() > INPUT_BYTES
    {
        return 1;
    }
    let result = (|| {
        let request: Task = serde_json::from_slice(&bytes).ok()?;
        let path = PathBuf::from(std::env::var_os(DATABASE)?);
        if !path.is_absolute() {
            return None;
        }
        let mut output = std::io::stdout().lock();
        match request {
            Task::ReadWorkspace(read) => {
                let mut response = Response::default();
                let workspace = if matches!(&read, workspace_read::Read::RankedPage(_)) {
                    Workspace::open_workspace_rank_worker(&path)
                } else {
                    Workspace::open_workspace_reader_nowait(&path)
                };
                let result = workspace
                    .map_err(RequestError::from)
                    .and_then(|workspace| read.reply(&workspace, &mut response));
                if let Err(error) = result {
                    response = Response::default();
                    error.reply(&mut response);
                }
                output.write_all(&response.finish()).ok()?;
            }
            Task::WriteDocument(upload) => {
                let result = match upload.save_from_pipe(&path, &mut input) {
                    Ok(()) => Ok(Receipt::DocumentSaved { id: upload.id }),
                    Err(RequestError::WorkspaceBusy) => Ok(Receipt::DocumentBusy),
                    Err(error) => Err(error.to_string()),
                };
                serde_json::to_writer(&mut output, &result).ok()?;
            }
            archive => {
                let result = archive.execute_from_disk(&path);
                serde_json::to_writer(&mut output, &result).ok()?;
            }
        }
        output.flush().ok()
    })();
    i32::from(result.is_none())
}
