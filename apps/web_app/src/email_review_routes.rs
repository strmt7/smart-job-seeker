//! Existing reviewed email preparation, advisory answer and handoff reconciliation routes.
use crate::{
    attempt_record, email_answer, email_worker, json_reply, now, request_error::RequestError,
};
#[cfg(any(test, not(windows)))]
use crate::{email_document_reply, email_prepare};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_domain::JobIdentityId;
use waypoint_workspace::Workspace;

/// Handles the original email review routes and their response formats. The Windows
/// preparation worker remains owned by its existing outer dispatcher.
/// # Errors
/// Reports invalid review scope, unavailable saved evidence or preparation/record failures.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &mut Workspace,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    match path {
        #[cfg(any(test, not(windows)))]
        "/api/email-draft" | "/api/gmail/prepare-application" => {
            Some(prepare(stream, ws, path, body))
        }
        "/api/email-answer/start" => {
            Some(email_answer::start(ws, body).map(|value| json_reply(stream, "200 OK", value)))
        }
        "/api/email-answer/status" => {
            Some(email_answer::status(ws, body).map(|value| json_reply(stream, "200 OK", value)))
        }
        "/api/gmail/reconcile-handoff" => {
            Some(reconcile(ws, body).map(|value| json_reply(stream, "200 OK", value)))
        }
        _ => None,
    }
}

/// Admits and saves the existing reviewed unsent draft, acknowledges its receipt,
/// and writes the original MIME response. No message is sent by this route.
/// # Errors
/// Reports invalid preparation, save or acknowledgement failures.
#[cfg(any(test, not(windows)))]
fn prepare(
    stream: &mut impl Write,
    ws: &Workspace,
    path: &str,
    body: &Value,
) -> Result<(), RequestError> {
    let preparation =
        email_prepare::Preparation::admit(ws, body, path == "/api/gmail/prepare-application")?;
    let draft = preparation.save(ws)?;
    preparation.acknowledge(ws, &draft.receipt)?;
    email_document_reply(stream, &draft.mime, draft.receipt.evidence_status());
    Ok(())
}

/// Records the user's explicit mailbox reconciliation decision for the saved handoff.
/// Returns the original record outcome without sending a message.
/// # Errors
/// Rejects absent confirmation, active worker, invalid handoff or persistence failure.
fn reconcile(ws: &mut Workspace, body: &Value) -> Result<Value, RequestError> {
    if body["reviewed"].as_bool() != Some(true) {
        return Err("Confirm that you checked the mailbox first".into());
    }
    if email_worker::busy() {
        return Err(
            "Wait for the active email worker and collect its result before reconciling".into(),
        );
    }
    let job = JobIdentityId::new(body["id"].as_str().ok_or("missing job id")?)
        .map_err(|e| e.to_string())?;
    let attempt = body["attempt_id"].as_str().ok_or("missing handoff id")?;
    let (decision, label) = match body["decision"].as_str() {
        Some("sent") => (
            waypoint_store::email_handoff::EmailReconciliation::UserReportsSent,
            "user_reports_sent",
        ),
        Some("not_sent") => (
            waypoint_store::email_handoff::EmailReconciliation::UserReportsNotSent,
            "user_reports_not_sent",
        ),
        _ => return Err("Choose whether you found evidence of sending".into()),
    };
    let timestamp = now();
    ws.reconcile_email_handoff(&job, attempt, decision, timestamp, true)?;
    let record_saved =
        attempt_record::record_email_reconciliation(ws, &job, attempt, label, timestamp).is_ok();
    Ok(json!({"ok":true,"record_saved":record_saved,"email_sent_by_action":false}))
}
