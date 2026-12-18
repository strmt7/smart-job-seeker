//! Serve startup controls while the encrypted workspace is being opened.
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::thread::{self, JoinHandle};

use serde_json::{json, Value};
use waypoint_workspace::{DuplicateIndexer, Workspace, WorkspaceError};

use crate::http_server::{Request, Response, Server};

pub(crate) const STATUS: &str = "/api/workspace/status";
pub(crate) const RETRY: &str = "/api/workspace/retry";

pub(crate) struct Opened {
    pub workspace: Workspace,
    pub indexer: Option<DuplicateIndexer>,
}

enum Startup {
    Opening(JoinHandle<Result<Opened, String>>),
    Failed(String),
}

impl Startup {
    fn begin(stop: &Arc<AtomicBool>) -> Self {
        let stop = stop.clone();
        match thread::Builder::new()
            .name("workspace-opener".into())
            .spawn(move || open(&stop))
        {
            Ok(worker) => Self::Opening(worker),
            Err(error) => Self::Failed(format!("Could not start the workspace opener: {error}")),
        }
    }

    fn status(&self) -> Value {
        match self {
            Self::Opening(_) => json!({"status":"opening"}),
            Self::Failed(error) => {
                json!({"status":"failed","error":crate::startup_error_detail(error)})
            }
        }
    }

    fn respond(
        &mut self,
        request: &Request,
        stop: &Arc<AtomicBool>,
        mut response: Response,
    ) -> Response {
        match (request.method.as_str(), request.path.as_str()) {
            ("GET", "/") => crate::reply(
                &mut response,
                "200 OK",
                "text/html; charset=utf-8",
                include_str!("../web/workspace-opening.html"),
            ),
            ("GET", STATUS) => crate::json_reply(&mut response, "200 OK", self.status()),
            ("POST", RETRY) => {
                if matches!(self, Self::Failed(_)) && !stop.load(Ordering::Acquire) {
                    *self = Self::begin(stop);
                }
                crate::json_reply(&mut response, "202 Accepted", self.status());
            }
            _ if crate::reply_to_asset(&mut response, &request.method, &request.path) => {}
            _ => {
                let (code, message) = match self {
                    Self::Opening(_) => ("workspace_opening", "The workspace is opening"),
                    Self::Failed(_) => {
                        ("workspace_unavailable", "The workspace could not be opened")
                    }
                };
                crate::json_reply(
                    &mut response,
                    "503 Service Unavailable",
                    json!({"code":code,"error":message}),
                );
            }
        }
        response
    }
}

fn open(stop: &AtomicBool) -> Result<Opened, String> {
    let workspace_override = crate::storage_settings::process_override()?;
    let data = crate::storage_settings::load_with_override(
        &crate::storage_settings::control_dir()?,
        &crate::storage_settings::default_workspace()?,
        workspace_override.as_deref(),
    )?;
    open_at(&data, stop)
}

/// Open the selected directory and reconcile interrupted work before accepting requests.
pub(crate) fn open_at(data: &std::path::Path, stop: &AtomicBool) -> Result<Opened, String> {
    check_stop(stop)?;
    #[cfg(all(feature = "sqlcipher", windows))]
    let workspace = Workspace::open_encrypted(data);
    #[cfg(not(all(feature = "sqlcipher", windows)))]
    let workspace = Workspace::open(data);
    let workspace = workspace.map_err(|error| match error {
        WorkspaceError::Export(detail) => detail,
        error => error.to_string(),
    })?;
    check_stop(stop)?;
    crate::job_capture::recover_on_open(&workspace)?;
    crate::visual_review::recovery::recover(&workspace, stop)?;
    check_stop(stop)?;
    // The transport owner also serves live Stop and health requests. SQLite
    // must return contention to that owner rather than waiting on a writer.
    workspace
        .set_store_busy_timeout(std::time::Duration::ZERO)
        .map_err(|error| error.to_string())?;
    Ok(prepare_indexer(workspace))
}

fn check_stop(stop: &AtomicBool) -> Result<(), String> {
    if stop.load(Ordering::Acquire) {
        return Err("Smart Jobseeker is closing".into());
    }
    Ok(())
}

/// Returns the opened workspace with a background duplicate indexer when available, otherwise
/// retains the workspace for idle indexing.
pub(crate) fn prepare_indexer(workspace: Workspace) -> Opened {
    let indexer = match workspace.duplicate_indexer() {
        Ok(indexer) => Some(indexer),
        Err(error) => {
            eprintln!("Background duplicate indexing unavailable: {error}; using idle indexing");
            None
        }
    };
    Opened { workspace, indexer }
}

/// The same transport and session token carry through to the workspace owner.
pub(crate) fn wait(mut server: Server, stop: &Arc<AtomicBool>) -> Option<(Opened, Server)> {
    let mut startup = Startup::begin(stop);
    while !stop.load(Ordering::Acquire) {
        startup = match startup {
            Startup::Opening(worker) if worker.is_finished() => match worker.join() {
                Ok(Ok(opened)) => return Some((opened, server)),
                Ok(Err(error)) => Startup::Failed(error),
                Err(_) => Startup::Failed("The workspace opener stopped unexpectedly".into()),
            },
            state => state,
        };
        if let Err(error) = server.poll() {
            eprintln!("Local startup transport failed: {error}");
            stop.store(true, Ordering::Release);
            return None;
        }
        if let Some((id, request)) = server.next_request() {
            let response = startup.respond(&request, stop, server.response_buffer(id));
            if let Err(error) = server.respond(id, response) {
                eprintln!("Local startup response failed: {error}");
            }
        }
    }
    // The opener belongs to this app process. A blocked filesystem call
    // must not delay closing the app or publish a workspace after Exit.
    None
}

/// Writes a ready status for the recognized workspace startup status or retry request and returns
/// true; other requests are left untouched.
pub(crate) fn reply_if_ready(stream: &mut impl std::io::Write, method: &str, path: &str) -> bool {
    if !matches!((method, path), ("GET", STATUS) | ("POST", RETRY)) {
        return false;
    }
    crate::json_reply(stream, "200 OK", json!({"status":"ready"}));
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::net::{TcpListener, TcpStream};
    use std::sync::mpsc;

    fn response_text(response: Response) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        crate::http_server::write_test_response(&mut server, response).unwrap();
        drop(server);
        let mut text = String::new();
        client.read_to_string(&mut text).unwrap();
        text
    }

    fn post(path: &str) -> Request {
        Request {
            method: "POST".into(),
            path: path.into(),
            filename: String::new(),
            body: b"{}".to_vec(),
        }
    }

    #[test]
    fn held_workspace_refuses_writes_and_reuses_its_opener_for_retry() {
        let (release, pending) = mpsc::channel();
        let opener = thread::spawn(move || {
            let _ = pending.recv();
            Err("fixture ended".into())
        });
        let owner = opener.thread().id();
        let mut state = Startup::Opening(opener);
        let stop = Arc::new(AtomicBool::new(false));
        let response =
            response_text(state.respond(&post("/api/jobs/add"), &stop, Response::default()));
        assert!(response.starts_with("HTTP/1.1 503 ") && response.contains("workspace_opening"));
        let response = response_text(state.respond(&post(RETRY), &stop, Response::default()));
        assert!(response.starts_with("HTTP/1.1 202 ") && response.contains("opening"));
        let Startup::Opening(opener) = state else {
            panic!("the original opener must remain active")
        };
        assert_eq!(opener.thread().id(), owner);
        release.send(()).unwrap();
        assert!(opener.join().unwrap().is_err());
    }
}
