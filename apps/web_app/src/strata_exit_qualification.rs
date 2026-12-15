//! Compiled only into the isolated Windows test binary. The production worker
//! and native engine stay unchanged. No process is selected by PID or name.
use std::sync::Mutex;

enum State {
    Idle,
    Armed,
    Drained(String),
}
static EXIT: Mutex<State> = Mutex::new(State::Idle);

pub(super) const EXIT_AFTER_TOKEN: &str = r#"
import base64, hashlib, os, sys
from pathlib import Path
directory = Path(sys.argv[1]).parent
sys.path.insert(0, str(directory))
import strata_runtime as worker
read = worker.read_reply

def leave():
    image = (directory / 'frame-1.png').read_bytes()
    digest = hashlib.sha256(base64.b64encode(image)).hexdigest()
    (directory / 'first-token.sha256').write_text(digest, encoding='ascii')
    os._exit(73)

def interrupted(stream, prompt_size, *, image, on_first_token):
    if not image or on_first_token is not None:
        raise ValueError('Expected one focused visual request')
    return read(stream, prompt_size, image=True, on_first_token=leave)

worker.read_reply = interrupted
worker.send(worker.execute(worker.receive()))
"#;

/// Only the isolated HTTP controller can arm a single visual generation.
pub(crate) fn arm() -> Result<(), String> {
    let mut state = EXIT.lock().unwrap();
    if !matches!(*state, State::Idle) {
        return Err("Repeated visual interruption".into());
    }
    *state = State::Armed;
    Ok(())
}

pub(super) fn take_request() -> bool {
    let mut state = EXIT.lock().unwrap();
    if matches!(*state, State::Armed) {
        *state = State::Idle;
        return true;
    }
    false
}

/// Publish only after the actual runtime has verified Job drain and namespace removal.
pub(super) fn confirm_drained(digest: String, root: &std::path::Path) -> Result<(), String> {
    if !super::is_digest(&serde_json::Value::String(digest.clone()))
        || !matches!(root.try_exists(), Ok(false))
    {
        return Err("Incomplete worker exit evidence".into());
    }
    *EXIT.lock().unwrap() = State::Drained(digest);
    Ok(())
}

pub(crate) fn verified(digest: &str) -> bool {
    matches!(&*EXIT.lock().unwrap(), State::Drained(image) if image == digest)
}
