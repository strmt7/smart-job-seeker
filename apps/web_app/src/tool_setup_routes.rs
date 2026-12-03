//! HTTP routes for inspecting and provisioning application-private desktop tools.

use crate::{document_convert, json_reply, pdf_extract, pdf_probe_task, pdf_setup, random_id};
use crate::{request_error::RequestError, runtime_setup, storage_settings};
use serde_json::{json, Value};
use std::io::Write;

/// Returns the currently resolved PDF, browser and LibreOffice candidates.
/// The LibreOffice setting includes its saved path and any read error.
/// This read does not run the tools or download missing dependencies.
pub(crate) fn status() -> Value {
    let office = document_convert::office_path();
    let office_setting = storage_settings::control_dir()
        .map(|control| document_convert::office_setting_status(&control))
        .unwrap_or_else(|error| json!({"path":null,"available":false,"error":error}));
    let browser = runtime_setup::browser_path();
    json!({
        "libreoffice": office.map(|path| path.display().to_string()),
        "office_setting": office_setting,
        "browser": browser.map(|path| path.display().to_string()),
        "pdf_python": pdf_extract::python_path().map(|path| path.display().to_string()),
    })
}

/// Handles a desktop tool POST to `path` with its parsed JSON `body`.
/// Returns `None` for another route. A successful response writes the saved
/// setting, task identity, pending identity or exact task result to `stream`.
/// Depending on the route, the operation saves a local preference, starts an
/// owned worker, or reads its status.
///
/// # Errors
/// A handled route can reject malformed settings, unavailable tools and task
/// references, or setup that cannot start.
pub(crate) fn reply(
    stream: &mut impl Write,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let outcome = match path {
        "/api/office-path" => set_office_path(body),
        "/api/tools-setup/start" => start_tools(body),
        "/api/tools-setup/status" => poll(body, runtime_setup::poll),
        "/api/tools-setup/pending" => runtime_setup::active()
            .map(|id| json!({"task_id":id}))
            .map_err(Into::into),
        "/api/pdf-probe/start" => start_pdf_probe(),
        "/api/pdf-probe/status" => poll(body, pdf_probe_task::poll),
        "/api/pdf-probe/pending" => pdf_probe_task::pending()
            .map(|id| json!({"task_id":id}))
            .map_err(Into::into),
        "/api/pdf-setup/start" => start_pdf_setup(body),
        "/api/pdf-setup/status" => poll(body, pdf_setup::poll),
        "/api/pdf-setup/pending" => pdf_setup::pending()
            .map(|id| json!({"task_id":id}))
            .map_err(Into::into),
        _ => return None,
    };
    Some(outcome.map(|value| json_reply(stream, "200 OK", value)))
}

/// Reads the task named in `body` using the relevant owner's `read_status`.
/// Returns the native status or the owner's error unchanged.
fn poll(
    body: &Value,
    read_status: impl FnOnce(&str) -> Result<Value, String>,
) -> Result<Value, RequestError> {
    let task = body["task_id"].as_str().ok_or("missing task id")?;
    Ok(read_status(task)?)
}

/// Saves or clears the LibreOffice path in `body` and returns the resolved candidate.
fn set_office_path(body: &Value) -> Result<Value, RequestError> {
    let value = body["path"].as_str().ok_or("Missing LibreOffice path")?;
    document_convert::set_office_path(&storage_settings::control_dir()?, value)?;
    let active = document_convert::office_path().map(|path| path.display().to_string());
    Ok(json!({"active":active}))
}

/// Starts the local setup component in `body`. With no component it checks
/// missing tools. Returns the new task ID.
fn start_tools(body: &Value) -> Result<Value, RequestError> {
    let id = random_id()?;
    runtime_setup::start(id.clone(), body["component"].as_str().unwrap_or("missing"))?;
    Ok(json!({"task_id":id}))
}

/// Starts a read-only check of the resolved PDF dependencies and returns its task ID.
fn start_pdf_probe() -> Result<Value, RequestError> {
    let id = random_id()?;
    pdf_probe_task::start(id.clone())?;
    Ok(json!({"task_id":id}))
}

/// Starts PDF setup with the interpreter and repair flag in `body`.
/// When the interpreter is omitted, the PDF owner chooses a private runtime.
/// Returns the new task ID.
fn start_pdf_setup(body: &Value) -> Result<Value, RequestError> {
    let python = body["python"].as_str().unwrap_or("").to_owned();
    let id = random_id()?;
    let repair = body["repair"].as_bool().unwrap_or(false);
    pdf_setup::start(id.clone(), python, repair)?;
    Ok(json!({"task_id":id}))
}
