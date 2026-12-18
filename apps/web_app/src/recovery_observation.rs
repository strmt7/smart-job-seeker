//! Debug-only process totals for headless workspace recovery qualification.
//! Count admissions without collecting payloads, endpoints or user identifiers.
//! A capture child owns separate counters. The parent records its launch path.
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

pub(crate) static CAPTURE_START: AtomicUsize = AtomicUsize::new(0);
pub(crate) static CAPTURE_CANCEL: AtomicUsize = AtomicUsize::new(0);
pub(crate) static CAPTURE_WORKER: AtomicUsize = AtomicUsize::new(0);
pub(crate) static BROWSER_LAUNCH: AtomicUsize = AtomicUsize::new(0);
pub(crate) static NATIVE_SESSION: AtomicUsize = AtomicUsize::new(0);
pub(crate) static STRATA_SESSION: AtomicUsize = AtomicUsize::new(0);
pub(crate) static STRATA_REQUEST: AtomicUsize = AtomicUsize::new(0);
pub(crate) static MAIL_HTTP_CLIENT: AtomicUsize = AtomicUsize::new(0);
pub(crate) static MAIL_SOCKET: AtomicUsize = AtomicUsize::new(0);

/// Read once after shutdown. The supervisor rejects missing or extra fields.
pub(crate) fn snapshot() -> serde_json::Value {
    let (public, local) = waypoint_net::debug_request_counts();
    serde_json::json!({
        "capture_start": CAPTURE_START.load(Relaxed),
        "capture_cancel": CAPTURE_CANCEL.load(Relaxed),
        "capture_worker": CAPTURE_WORKER.load(Relaxed),
        "browser_launch": BROWSER_LAUNCH.load(Relaxed),
        "native_session": NATIVE_SESSION.load(Relaxed),
        "strata_session": STRATA_SESSION.load(Relaxed),
        "strata_request": STRATA_REQUEST.load(Relaxed),
        "mail_http_client": MAIL_HTTP_CLIENT.load(Relaxed),
        "mail_socket": MAIL_SOCKET.load(Relaxed),
        "public_fetch": public,
        "loopback_request": local,
        "inference_http": waypoint_inference::debug_http_requests(),
    })
}
