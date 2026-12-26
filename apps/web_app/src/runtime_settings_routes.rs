//! Local runtime selection, owned model installation and workspace folder settings.
use crate::{
    json_reply, model_install, model_preferences, random_id, request_error::RequestError,
    runtime_start, storage_settings,
};
use serde_json::{json, Value};
use std::io::Write;
use waypoint_workspace::Workspace;

/// Handles runtime and model Settings readback for the supplied `method` and `path`.
/// Returns None for unrelated routes or non-GET requests.
/// # Errors
/// Returns existing runtime status, native selection or task ownership failures.
pub(crate) fn read_reply(
    stream: &mut impl Write,
    ws: &Workspace,
    method: &str,
    path: &str,
) -> Option<Result<(), RequestError>> {
    if method != "GET" {
        return None;
    }
    let result = match path {
        "/api/model-status" => runtime_status(ws),
        "/api/runtime-start/active" => runtime_start::active()
            .map(|id| json!({"task_id":id}))
            .map_err(RequestError::from),
        "/api/model-install/active" => model_install::active()
            .map(|id| json!({"task_id":id}))
            .map_err(RequestError::from),
        "/api/native-model-preferences" => model_preferences::native_status(ws),
        _ => return None,
    };
    Some(result.map(|value| json_reply(stream, "200 OK", value)))
}

/// Returns runtime status, including whether the current native check is pending.
/// # Errors
/// Returns existing runtime task or native selection read failures.
fn runtime_status(ws: &Workspace) -> Result<Value, RequestError> {
    let checking = runtime_start::native_check_pending(ws)?;
    Ok(model_preferences::runtime_status(ws, checking)?)
}

/// Handles one local Settings POST at `path` with `body`.
/// Returns None for unrelated routes. Returns the original task, setting
/// or status JSON for handled routes, without changing worker ownership.
/// # Errors
/// Invalid settings, unavailable platform/worker, stale revision or storage
/// failures retain their existing response semantics.
pub(crate) fn reply(
    stream: &mut impl Write,
    ws: &Workspace,
    path: &str,
    body: &Value,
) -> Option<Result<(), RequestError>> {
    let result = match path {
        "/api/runtime-start/start" => start_runtime(ws, body),
        "/api/runtime-start/status" => {
            task_id(body).and_then(|id| runtime_start::poll(id, ws).map_err(RequestError::from))
        }
        "/api/runtime-start/cancel" => cancel(body, runtime_start::cancel),
        "/api/native-model-preferences" => reset_native_preferences(ws, body),
        "/api/model-install/start" => start_install(body),
        "/api/model-install/status" => {
            task_id(body).and_then(|id| model_install::poll(id).map_err(RequestError::from))
        }
        "/api/model-install/cancel" => cancel(body, model_install::cancel),
        "/api/storage/status" => storage_status(ws),
        "/api/storage/configure" => configure_storage(body),
        _ => return None,
    };
    Some(result.map(|value| json_reply(stream, "200 OK", value)))
}

/// Admits a local runtime check or exact reviewed native selection in `body`.
/// Returns the worker's generated task ID only after successful admission.
/// # Errors
/// Rejects unknown runtime checks, invalid selection or unavailable worker.
fn start_runtime(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    let current = model_preferences::current_native(ws)?;
    #[cfg(windows)]
    let profile = crate::strata_profile::selected(None)?;
    #[cfg(not(windows))]
    let profile = false;
    let action = match body.get("engine") {
        None if body.get("selection").is_none() => runtime_start::Action::CheckNative(current),
        Some(engine) if profile && engine == "Strata" && body.get("selection").is_none() => {
            runtime_start::Action::CheckNative(current)
        }
        Some(engine) if !profile && engine == "llama.cpp" => match body.get("selection") {
            Some(input) => runtime_start::Action::select(ws, input)?,
            None => runtime_start::Action::CheckNative(current),
        },
        _ => return Err("Unknown local runtime check".into()),
    };
    let id = random_id()?;
    runtime_start::start(id.clone(), ws, action)?;
    Ok(json!({"task_id":id}))
}

/// Returns the task identity supplied by a worker status or cancel request.
fn task_id(body: &Value) -> Result<&str, RequestError> {
    Ok(body["task_id"].as_str().ok_or("missing task id")?)
}

/// Requests cancellation through the original worker owner for the exact ID.
fn cancel(
    body: &Value,
    request_cancel: impl FnOnce(&str) -> Result<(), String>,
) -> Result<Value, RequestError> {
    request_cancel(task_id(body)?)?;
    Ok(json!({"cancel_requested":true}))
}

/// Restores the reviewed native model choice at the observed settings revision.
/// Returns its new revision and null custom choice.
/// # Errors
/// Rejects incomplete or stale revision and workspace failure.
fn reset_native_preferences(ws: &Workspace, body: &Value) -> Result<Value, RequestError> {
    require_file_model_settings()?;
    let revision = body["revision"]
        .as_u64()
        .filter(|_| body.as_object().is_some_and(|body| body.len() == 1))
        .ok_or("A native settings revision is required to use reviewed Qwen")?;
    let revision = model_preferences::save_native(ws, revision, None)?;
    Ok(json!({"revision":revision,"choice":null}))
}

/// Admits the selected owned model installation and optional local file pair.
/// Returns a generated task ID only after successful worker admission.
/// # Errors
/// Rejects missing model, malformed local pair or unavailable installation.
fn start_install(body: &Value) -> Result<Value, RequestError> {
    require_file_model_settings()?;
    let model = body["model"].as_str().ok_or("missing model")?;
    let source = body
        .get("source")
        .cloned()
        .map(serde_json::from_value)
        .transpose()
        .map_err(|_| "Choose both local model files")?;
    let id = random_id()?;
    model_install::start(id.clone(), model, source)?;
    Ok(json!({"task_id":id}))
}

// An old Settings tab must not reset a saved choice or download an unrelated
// model after the workspace switches to a Strata-managed installation.
fn require_file_model_settings() -> Result<(), RequestError> {
    if crate::strata_profile::selected(None)? {
        return Err("Manage the active model in Strata.".into());
    }
    Ok(())
}

/// Returns the active, configured and default workspace paths and override state.
/// # Errors
/// Returns an unreadable or unavailable settings path error.
fn storage_status(ws: &Workspace) -> Result<Value, RequestError> {
    let control = storage_settings::control_dir()?;
    let default = storage_settings::default_workspace()?;
    let workspace_override = storage_settings::process_override()?;
    let configured =
        storage_settings::load_with_override(&control, &default, workspace_override.as_deref())?;
    let active = ws
        .db_path
        .as_ref()
        .and_then(|path| path.parent())
        .map(|path| path.to_string_lossy().into_owned());
    Ok(
        json!({"active":active,"configured":configured.to_string_lossy(),
        "default":default.to_string_lossy(),"process_override":workspace_override.is_some()}),
    )
}

/// Saves the selected workspace path for the next restart.
/// # Errors
/// Rejects process override, missing path or invalid/unwritable saved setting.
fn configure_storage(body: &Value) -> Result<Value, RequestError> {
    if storage_settings::process_override()?.is_some() {
        return Err("Workspace is set for this process; restart without the override to change the saved folder".into());
    }
    let value = body["path"].as_str().ok_or("missing folder")?;
    let selected = storage_settings::save_at(&storage_settings::control_dir()?, value)?;
    Ok(json!({"configured":selected.to_string_lossy(),"restart_required":true}))
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn stale_settings_tab_cannot_change_managed_assets() {
        let dir = tempfile::tempdir().unwrap();
        let ws = Workspace::open(dir.path()).unwrap();
        let before = ws.native_model_preferences().unwrap();
        assert!(reset_native_preferences(&ws, &json!({"revision":before.0})).is_err());
        assert_eq!(ws.native_model_preferences().unwrap(), before);
        assert!(require_file_model_settings().is_err());
        assert!(start_runtime(&ws, &json!({"engine":"llama.cpp"})).is_err());
    }
}
