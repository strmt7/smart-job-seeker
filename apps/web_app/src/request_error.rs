//! Keep a contended database distinct from an invalid workspace request.
use serde_json::json;
use std::{fmt, io::Write};
use waypoint_workspace::WorkspaceError;

#[derive(Debug)]
pub(crate) enum RequestError {
    WorkspaceBusy,
    WorkspaceSnapshotLimit,
    ProfileChanged,
    ListingChanged,
    FillReviewInvalidated(String),
    FormChanged(String),
    QuestionsAdded(String),
    FillNetworkUncertain(String),
    DraftBatchJobUnavailable(&'static str),
    Message(String),
}

impl fmt::Display for RequestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WorkspaceBusy => {
                f.write_str("The workspace database is busy. Try again shortly.")
            }
            Self::WorkspaceSnapshotLimit => f.write_str("The workspace snapshot exceeds its size limit"),
            Self::ListingChanged => f.write_str("The saved listing changed. Refresh saved jobs to read its current evidence."),
            Self::ProfileChanged => {
                f.write_str("Personal details changed in another session. Compare your edits with the latest saved profile.")
            }
            Self::DraftBatchJobUnavailable(message) => f.write_str(message),
            Self::FillReviewInvalidated(message) | Self::Message(message) | Self::QuestionsAdded(message) | Self::FormChanged(message) | Self::FillNetworkUncertain(message) => f.write_str(message),
        }
    }
}

impl From<WorkspaceError> for RequestError {
    fn from(error: WorkspaceError) -> Self {
        if matches!(&error, WorkspaceError::Store(store) if waypoint_store::is_database_busy(store))
        {
            Self::WorkspaceBusy
        } else {
            Self::Message(error.to_string())
        }
    }
}

impl From<waypoint_store::StoreError> for RequestError {
    fn from(error: waypoint_store::StoreError) -> Self {
        Self::from(WorkspaceError::from(error))
    }
}

impl From<String> for RequestError {
    fn from(message: String) -> Self {
        Self::Message(message)
    }
}

impl From<&str> for RequestError {
    fn from(message: &str) -> Self {
        Self::Message(message.into())
    }
}

impl From<RequestError> for String {
    fn from(error: RequestError) -> Self {
        error.to_string()
    }
}

impl RequestError {
    /// Converts the workspace `error` and adds the `operation` to a plain message.
    /// Returns typed request errors with their original response semantics.
    pub(crate) fn workspace(operation: &str, error: WorkspaceError) -> Self {
        match Self::from(error) {
            Self::Message(message) => Self::Message(format!("{operation}: {message}")),
            other => other,
        }
    }

    /// Writes this error's status and JSON body to the HTTP response `stream`.
    /// Typed errors include a stable code for the caller's recovery action.
    pub(crate) fn reply(self, stream: &mut impl Write) {
        match self {
            Self::WorkspaceBusy => crate::json_reply(
                stream,
                "503 Service Unavailable",
                json!({"code":"workspace_busy","error":self.to_string()}),
            ),
            Self::WorkspaceSnapshotLimit => crate::json_reply(
                stream,
                "400 Bad Request",
                json!({"code":"workspace_snapshot_limit","error":self.to_string()}),
            ),
            Self::ListingChanged => crate::json_reply(
                stream,
                "409 Conflict",
                json!({"code":"listing_changed","error":self.to_string()}),
            ),
            Self::ProfileChanged => crate::json_reply(
                stream,
                "409 Conflict",
                json!({"code":"profile_changed","error":self.to_string()}),
            ),
            Self::DraftBatchJobUnavailable(message) => crate::json_reply(
                stream,
                "400 Bad Request",
                json!({"code":"draft_batch_job_unavailable","error":message}),
            ),
            Self::FillReviewInvalidated(message) => crate::json_reply(
                stream,
                "409 Conflict",
                json!({"code":"fill_review_invalidated","error":message}),
            ),
            Self::QuestionsAdded(message) => crate::json_reply(
                stream,
                "409 Conflict",
                json!({"code":"questions_added","error":message}),
            ),
            Self::FormChanged(message) => crate::json_reply(
                stream,
                "409 Conflict",
                json!({"code":"form_changed","error":message}),
            ),
            Self::FillNetworkUncertain(message) => crate::json_reply(
                stream,
                "409 Conflict",
                json!({"code":"fill_network_uncertain","error":message}),
            ),
            Self::Message(message) => {
                crate::json_reply(stream, "400 Bad Request", json!({"error":message}));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http_server::Request;
    use rusqlite::{Connection, TransactionBehavior};
    use std::time::Duration;
    use waypoint_workspace::Workspace;

    #[test]
    fn partial_fill_recovery_does_not_depend_on_message_wording() {
        for (error, code) in [
            (
                RequestError::QuestionsAdded("Review required".into()),
                "questions_added",
            ),
            (
                RequestError::FormChanged("Review required".into()),
                "form_changed",
            ),
            (
                RequestError::FillNetworkUncertain("Review required".into()),
                "fill_network_uncertain",
            ),
        ] {
            let mut response = Vec::new();
            error.reply(&mut response);
            let text = std::str::from_utf8(&response).unwrap();
            let (headers, body) = text.split_once("\r\n\r\n").unwrap();
            assert!(headers.starts_with("HTTP/1.1 409 Conflict"));
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(body).unwrap(),
                json!({"code":code,"error":"Review required"})
            );
        }
    }

    #[test]
    fn profile_change_returns_a_conflict_with_a_stable_code() {
        let mut bytes = Vec::new();
        RequestError::ProfileChanged.reply(&mut bytes);
        let response = String::from_utf8(bytes).unwrap();
        let (header, body) = response.split_once("\r\n\r\n").unwrap();
        assert!(header.starts_with("HTTP/1.1 409 Conflict"));
        let body: serde_json::Value = serde_json::from_str(body).unwrap();
        assert_eq!(body["code"], "profile_changed");
        assert!(body["error"]
            .as_str()
            .unwrap()
            .contains("Compare your edits"));
    }

    #[test]
    fn contended_job_add_reports_busy_and_can_be_retried_without_a_partial_save() {
        let directory = tempfile::tempdir().unwrap();
        let mut workspace = Workspace::open(directory.path()).unwrap();
        workspace.set_store_busy_timeout(Duration::ZERO).unwrap();
        let mut writer = Connection::open(workspace.db_path.as_ref().unwrap()).unwrap();
        let lock = writer
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .unwrap();
        let url = "https://example.invalid/jobs/fixture";
        let request = || Request {
            method: "POST".into(),
            path: "/api/jobs/add".into(),
            filename: String::new(),
            body: serde_json::to_vec(&json!({
                "url":url,"title":"Fictional role","employer":"Example"
            }))
            .unwrap(),
        };
        let mut reply = Vec::new();
        let error = crate::serve_request(&mut reply, request(), &mut workspace, &mut None, None)
            .unwrap_err();
        assert!(reply.is_empty());
        error.reply(&mut reply);
        let reply = String::from_utf8(reply).unwrap();
        assert!(reply.starts_with("HTTP/1.1 503 Service Unavailable"));
        let body: serde_json::Value =
            serde_json::from_str(reply.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(body["code"], "workspace_busy");
        assert!(workspace.job_id_by_canonical_url(url).unwrap().is_none());

        lock.rollback().unwrap();
        let mut reply = Vec::new();
        crate::serve_request(&mut reply, request(), &mut workspace, &mut None, None).unwrap();
        assert!(reply.starts_with(b"HTTP/1.1 200 OK"));
        assert!(workspace.job_id_by_canonical_url(url).unwrap().is_some());
    }
}
