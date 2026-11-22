//! Bound archive I/O without making held files delay workspace controls.
use super::capture_child::{FileWorker, FILE_EXIT_UNCONFIRMED, FILE_TIMEOUT};
use crate::attempt_history::{self, ReadRequest, ReadResult, ReviewRevision, Route};
use crate::http_server::{Request, Response, Server};
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    io::{Read, Write},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread::{self, JoinHandle},
};
use waypoint_domain::{JobIdentityId, Sha256Digest};
use waypoint_workspace::Workspace;

pub(crate) const WORKER_FLAG: &str = "--application-archive-reader";
const DATABASE: &str = "WAYPOINT_ARCHIVE_DATABASE";
const INPUT_BYTES: usize = 4096;
// Both an eight MiB answer snapshot and a six MiB PNG encoded in base64
// need room for projection metadata below the 32 MiB HTTP response budget.
const OUTPUT_BYTES: usize = 16 * 1024 * 1024;
// Leave transport capacity for Stop, workspace controls and report verification.
const WAITING: usize = 2;
const BUSY: &str = "Saved application records are being read. Try again shortly.";
const UNAVAILABLE: &str = "The application record reader returned an invalid response.";

enum Finished {
    Listing {
        listing: Value,
        revision: Sha256Digest,
    },
    Response {
        response: Response,
        profile_revision: Option<Sha256Digest>,
    },
    SavedReview {
        value: Value,
        revision: ReviewRevision,
    },
}

struct Outcome {
    result: Result<Finished, String>,
    exit_verified: bool,
}

struct Reading {
    connection: usize,
    job: JobIdentityId,
    cancel: Arc<AtomicBool>,
    worker: JoinHandle<Outcome>,
}

#[derive(Default)]
pub(crate) struct Pending {
    reading: Option<Reading>,
    waiting: VecDeque<(usize, ReadRequest)>,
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
        let Some(route) = Route::select(&request.path).filter(|_| request.method == "POST") else {
            return false;
        };
        if self.exit_unconfirmed || self.waiting.len() >= WAITING {
            let reason = if self.exit_unconfirmed {
                FILE_EXIT_UNCONFIRMED
            } else {
                BUSY
            };
            respond(server, connection, unavailable(reason));
            return true;
        }
        let parsed = if request.body.len() > INPUT_BYTES {
            Err("Application record request exceeds its size limit".into())
        } else {
            serde_json::from_slice(&request.body)
                .map_err(|_| "invalid JSON".to_owned())
                .and_then(|body| ReadRequest::prepare(ws, route, &body))
        };
        match parsed {
            Ok(request) => self.waiting.push_back((connection, request)),
            Err(error) => respond(server, connection, bad_request(error)),
        }
        true
    }

    pub(crate) fn poll(&mut self, ws: &Workspace, server: &mut Server) {
        self.waiting
            .retain(|(connection, _)| server.is_handling(*connection));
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
                let response = match outcome.result {
                    Ok(Finished::Listing { listing, revision }) => {
                        match attempt_history::finish_listing(ws, &reading.job, listing, revision) {
                            Ok(value) => json_response("200 OK", value),
                            Err(error) => unavailable(&error),
                        }
                    }
                    Ok(Finished::Response {
                        response,
                        profile_revision,
                    }) => match attempt_history::check_answer_profile(ws, profile_revision) {
                        Ok(()) => response,
                        Err(error) => unavailable(&error),
                    },
                    Ok(Finished::SavedReview { value, revision }) => {
                        match attempt_history::finish_saved_review(
                            ws,
                            &reading.job,
                            value,
                            revision,
                        ) {
                            Ok(value) => json_response("200 OK", value),
                            Err(error) => unavailable(&error),
                        }
                    }
                    Err(error) => unavailable(&error),
                };
                respond(server, reading.connection, response);
            }
        }
        while let Some((connection, request)) = self.waiting.pop_front() {
            if self.exit_unconfirmed {
                respond(server, connection, unavailable(FILE_EXIT_UNCONFIRMED));
                continue;
            }
            match launch(ws, connection, request) {
                Ok(reading) => {
                    self.reading = Some(reading);
                    break;
                }
                Err(error) => respond(server, connection, unavailable(&error)),
            }
        }
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        if let Some(reading) = self.reading.take() {
            reading.cancel.store(true, Ordering::Release);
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

fn launch(ws: &Workspace, connection: usize, request: ReadRequest) -> Result<Reading, String> {
    let path = ws
        .db_path
        .clone()
        .ok_or("Application record database is unavailable")?;
    let bytes =
        serde_json::to_vec(&request).map_err(|_| "Cannot encode application record request")?;
    if bytes.len() > INPUT_BYTES {
        return Err("Application record request exceeds its size limit".into());
    }
    let cancel = Arc::new(AtomicBool::new(false));
    let stop = cancel.clone();
    let worker = thread::Builder::new()
        .name("application-archive-read".into())
        .spawn(move || {
            let mut exit_verified = true;
            let result = FileWorker {
                flag: WORKER_FLAG,
                path_env: DATABASE,
                output_bytes: OUTPUT_BYTES,
                timeout: FILE_TIMEOUT,
            }
            .read(path, bytes, &stop, &mut exit_verified)
            .and_then(|bytes| decode(&bytes));
            Outcome {
                result,
                exit_verified,
            }
        })
        .map_err(|_| "Cannot start the application record reader")?;
    Ok(Reading {
        connection,
        job: request.job,
        cancel,
        worker,
    })
}

fn decode(bytes: &[u8]) -> Result<Finished, String> {
    let receipt: Result<ReadResult, String> =
        serde_json::from_slice(bytes).map_err(|_| UNAVAILABLE)?;
    Ok(match receipt {
        Ok(ReadResult::Listing { listing, revision }) => Finished::Listing { listing, revision },
        Ok(ReadResult::Attempt {
            value,
            profile_revision,
        }) => Finished::Response {
            response: json_response("200 OK", value),
            profile_revision,
        },
        Ok(ReadResult::SavedReview { value, revision }) => {
            Finished::SavedReview { value, revision }
        }
        Err(error) => Finished::Response {
            response: bad_request(error),
            profile_revision: None,
        },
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

pub(crate) fn worker_main() -> i32 {
    // The parent sends the request only after the child is in its owned Job.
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
        let request: ReadRequest = serde_json::from_slice(&bytes).ok()?;
        let path = PathBuf::from(std::env::var_os(DATABASE)?);
        if !path.is_absolute() {
            return None;
        }
        let result = request.execute_from_disk(&path);
        let mut output = std::io::stdout().lock();
        serde_json::to_writer(&mut output, &result).ok()?;
        output.flush().ok()
    })();
    i32::from(result.is_none())
}
