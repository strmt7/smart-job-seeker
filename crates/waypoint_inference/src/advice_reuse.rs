use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use serde_json::Value;

/// One completed advisory response retained by its owned workflow.
#[derive(Clone, Default)]
pub struct AdviceReuse(Arc<Mutex<State>>);

#[derive(Default)]
struct State {
    entry: Option<CompletedAdvice>,
    hits: u64,
}

struct CompletedAdvice {
    address: SocketAddr,
    purpose: String,
    request: Value,
    text: String,
}

impl AdviceReuse {
    pub fn hit_count(&self) -> u64 {
        self.0.lock().map(|state| state.hits).unwrap_or(0)
    }

    pub(crate) fn get(
        &self,
        address: SocketAddr,
        purpose: &str,
        request: &Value,
    ) -> Option<String> {
        let mut state = self.0.lock().ok()?;
        let entry = state.entry.as_ref()?;
        if entry.address != address || entry.purpose != purpose || &entry.request != request {
            return None;
        }
        let text = entry.text.clone();
        state.hits = state.hits.saturating_add(1);
        Some(text)
    }

    pub(crate) fn remember(&self, address: SocketAddr, purpose: &str, request: Value, text: &str) {
        if let Ok(mut state) = self.0.lock() {
            state.entry = Some(CompletedAdvice {
                address,
                purpose: purpose.to_owned(),
                request,
                text: text.to_owned(),
            });
        }
    }
}
