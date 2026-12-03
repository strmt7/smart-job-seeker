//! Receive a public lookup off-thread and keep its result until the workspace
//! owner can commit it, even if the initiating browser tab closes.
use crate::request_error::RequestError;
use serde_json::{json, Value};
use std::sync::mpsc;

pub enum State<T> {
    Fetching(mpsc::Receiver<T>),
    Ready(T),
    Complete(Value),
}

impl<T> State<T> {
    pub fn status(&self) -> Value {
        match self {
            Self::Complete(report) => report.clone(),
            _ => json!({"status":"running"}),
        }
    }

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
