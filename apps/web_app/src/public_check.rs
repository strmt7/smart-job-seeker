//! Receive a public lookup off-thread and keep its result until the workspace
//! owner can commit it, even if the initiating browser tab closes.
use crate::request_error::RequestError;
use serde_json::{json, Value};
use std::sync::mpsc;

/// Reads the optional local admission identity from the request `body`.
/// Returns `None` for a caller without an identity and therefore no replay.
///
/// # Errors
/// Returns a request error when a supplied identity is not 32 hexadecimal characters.
pub(crate) fn request_id(body: &Value) -> Result<Option<&str>, RequestError> {
    body.get("request_id")
        .map(|value| {
            value
                .as_str()
                .filter(|id| id.len() == 32 && id.bytes().all(|byte| byte.is_ascii_hexdigit()))
                .ok_or_else(|| "Invalid public check request identity".into())
        })
        .transpose()
}

pub enum State<T> {
    Fetching(mpsc::Receiver<T>),
    Ready(T),
    Complete(Value),
}

impl<T> State<T> {
    /// Returns the retained terminal report, or running status until the observation is settled.
    pub fn status(&self) -> Value {
        match self {
            Self::Complete(report) => report.clone(),
            _ => json!({"status":"running"}),
        }
    }

    /// Collects one available public check result and settles it through the supplied finalizer. A
    /// disconnected worker becomes the supplied stopped error; workspace contention retains the
    /// ready result.
    ///
    /// # Errors
    /// Propagates workspace contention for a later collection attempt; other finalizer errors
    /// become terminal failed status.
    pub fn collect(
        &mut self,
        stopped: &str,
        finish: impl FnOnce(&T) -> Result<Value, RequestError>,
    ) -> Result<(), RequestError> {
        if let Self::Fetching(pending) = self {
            *self = match pending.try_recv() {
                Ok(result) => Self::Ready(result),
                Err(mpsc::TryRecvError::Empty) => return Ok(()),
                Err(mpsc::TryRecvError::Disconnected) => {
                    Self::Complete(json!({"status":"failed","error":stopped}))
                }
            };
        }
        if let Self::Ready(report) = self {
            *self = Self::Complete(match finish(report) {
                Ok(result) => result,
                Err(RequestError::WorkspaceBusy) => return Err(RequestError::WorkspaceBusy),
                Err(error) => json!({"status":"failed","error":error.to_string()}),
            });
        }
        Ok(())
    }
}
