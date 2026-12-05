//! Existing Gmail connection, mailbox and explicitly confirmed test routes.
use crate::{
    gmail_connect, gmail_mailbox, gmail_password, gmail_self_test, json_reply, random_id,
    request_error::RequestError,
};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_workspace::Workspace;

/// Handles the decoded Gmail operation at `path`, using the supplied workspace.
/// Returns None for unrelated routes and writes the original outcome when handled.
/// # Errors
/// Reports invalid requests, unavailable connection/task state and existing provider failures.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &Workspace,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let response = match path {
        "/api/gmail/connect-start" => connect_start(ws, body),
        "/api/gmail/password-start" => password_start(ws, body),
        "/api/gmail/password-status" => {
            task_id(body).and_then(|id| gmail_password::poll(id, ws).map_err(Into::into))
        }
        "/api/gmail/password-cancel" => task_id(body).and_then(|id| {
            gmail_password::cancel(id)?;
            Ok(json!({"ok":true}))
        }),
        "/api/gmail/inbox-start" => inbox_start(ws),
        "/api/gmail/inbox-status" => {
            task_id(body).and_then(|id| gmail_mailbox::poll(id, ws).map_err(Into::into))
        }
        "/api/gmail/self-test-start" => self_test_start(ws, body),
        "/api/gmail/self-test-status" => {
            task_id(body).and_then(|id| gmail_self_test::poll(id).map_err(Into::into))
        }
        "/api/gmail/connect-status" => {
            task_id(body).and_then(|id| gmail_connect::poll(id, ws).map_err(Into::into))
        }
        "/api/gmail/connect-cancel" => task_id(body).and_then(|id| {
            gmail_connect::cancel(id)?;
            Ok(json!({"ok":true}))
        }),
        "/api/gmail/status" => status(ws),
        "/api/gmail/disconnect" => disconnect(ws),
        _ => return None,
    };
    Some(response.map(|value| json_reply(stream, "200 OK", value)))
}

/// Reads the original task identity from `body` without normalizing it.
/// # Errors
/// Reports the existing missing-task error for omitted or non-string values.
fn task_id(body: &Value) -> Result<&str, RequestError> {
    body["task_id"]
        .as_str()
        .ok_or_else(|| "missing task id".into())
}

/// Admits the existing connection worker and returns its task identity.
/// # Errors
/// Rejects missing client JSON or worker admission failure.
fn connect_start(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let client = body["client_json"]
        .as_str()
        .ok_or("missing OAuth client JSON")?;
    let id = random_id()?;
    gmail_connect::start(id.clone(), client.as_bytes().to_vec(), ws)?;
    Ok(json!({"task_id":id}))
}

/// Admits the existing password connection worker with its provided inputs.
/// # Errors
/// Rejects missing address/password or worker admission failure.
fn password_start(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let email = body["email"].as_str().ok_or("missing Gmail address")?;
    let password = body["password"].as_str().ok_or("missing app password")?;
    let id = random_id()?;
    gmail_password::start(id.clone(), email.to_owned(), password.to_owned(), ws)?;
    Ok(json!({"task_id":id}))
}

/// Admits the existing mailbox read task and returns its task identity.
/// # Errors
/// Reports worker admission failure or unavailable workspace connection.
fn inbox_start(ws: &Workspace) -> Result<Value, RequestError> {
    let id = random_id()?;
    gmail_mailbox::start(id.clone(), ws)?;
    Ok(json!({"task_id":id}))
}

/// Admits the existing test-message worker only after the original explicit confirmation.
/// # Errors
/// Rejects absent confirmation or unavailable worker/connection.
fn self_test_start(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    if body["reviewed"].as_bool() != Some(true) {
        return Err("Explicit confirmation is required to send a test email".into());
    }
    let id = random_id()?;
    gmail_self_test::start(id.clone(), ws)?;
    Ok(json!({"task_id":id}))
}

/// Returns saved connection presence and storage availability, not credential contents.
/// # Errors
/// Reports unreadable saved connection state.
fn status(ws: &Workspace) -> Result<Value, RequestError> {
    let credentials = ws
        .gmail_credentials()
        .map_err(|_| "Cannot read Gmail credentials")?
        .map(zeroize::Zeroizing::new);
    let connected = credentials.is_some();
    Ok(
        json!({"connected":connected,"secure_storage":ws.can_store_gmail_credentials(),"sending_available":false}),
    )
}

/// Clears the saved connection only when the original connection workers are idle.
/// # Errors
/// Refuses active connection work or failed workspace clearing.
fn disconnect(ws: &Workspace) -> Result<Value, RequestError> {
    if gmail_connect::busy() || gmail_password::busy() {
        return Err("Cancel the active Gmail connection and wait for it to finish".into());
    }
    ws.clear_gmail_credentials()
        .map_err(|_| "Cannot clear Gmail credentials")?;
    Ok(json!({"ok":true}))
}
