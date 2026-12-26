//! Persist the user's chosen local vision model independently of candidate facts.
use crate::request_error::RequestError;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use waypoint_workspace::Workspace;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Choice {
    pub name: String,
    pub digest: String,
    pub size_bytes: u64,
    pub directory: Option<PathBuf>,
}

pub(crate) const DEFAULT_CONTEXT_TOKENS: u32 = 65_536;
pub(crate) const MAX_NATIVE_ARTIFACT_BYTES: u64 = 20 * 1024u64.pow(3);

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NativeCandidate {
    pub name: String,
    pub weights: PathBuf,
    pub projector: PathBuf,
    pub context_tokens: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ModelFile {
    pub path: PathBuf,
    pub size: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NativeChoice {
    pub name: String,
    pub weights: ModelFile,
    pub projector: ModelFile,
    pub context_tokens: u32,
}

#[derive(Clone)]
pub(crate) enum NativeSelection {
    Reviewed(Choice),
    Custom(NativeChoice),
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct NativeBinding {
    revision: u64,
    comparison_revision: Option<u64>,
}

pub(crate) struct NativeConfiguration {
    binding: NativeBinding,
    pub selection: Option<NativeSelection>,
}

impl NativeConfiguration {
    fn needs_selection(&self) -> bool {
        matches!(&self.selection, Some(NativeSelection::Reviewed(choice))
            if crate::model_install::validate_default(choice).is_err())
    }

    fn name_and_context(&self) -> (&str, u32) {
        match &self.selection {
            Some(NativeSelection::Custom(choice)) => (&choice.name, choice.context_tokens),
            _ => (
                waypoint_inference::generation_profile::DEFAULT_MODEL,
                DEFAULT_CONTEXT_TOKENS,
            ),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct NativeCheck {
    engine: String,
    model: String,
    version: String,
    device: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    backend: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    device_target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    device_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    device_reported_total_mib: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    device_reported_free_mib: Option<u64>,
    weights_sha256: String,
    projector_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    runtime_inventory_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    launch_args_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    runtime_allocator: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    allocator_env_sha256: Option<String>,
    context_tokens: u32,
    reasoning_effort: String,
    verified_completions: u32,
    vision_verified: bool,
    stopped: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    decode_timing: Option<waypoint_inference::llama_cpp::DecodeTiming>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    memory: Option<crate::runtime_memory::RuntimeMemory>,
}

impl NativeCheck {
    fn verifies(&self, configuration: &NativeConfiguration) -> Result<bool, String> {
        let (name, context) = configuration.name_and_context();
        if configuration.needs_selection()
            || self.engine != "llama.cpp"
            || !self.stopped
            || !self.vision_verified
            || self.verified_completions < 2
            || self.model != name
            || self.context_tokens != context
        {
            return Ok(false);
        }
        match &configuration.selection {
            Some(NativeSelection::Custom(choice)) => Ok(self.weights_sha256
                == choice.weights.sha256
                && self.projector_sha256 == choice.projector.sha256),
            _ => {
                #[cfg(windows)]
                {
                    let catalogue = crate::native_model_install::catalogue()?;
                    Ok(self.weights_sha256 == catalogue.weights.sha256
                        && self.projector_sha256 == catalogue.projector.sha256)
                }
                #[cfg(not(windows))]
                {
                    Ok(false)
                }
            }
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct VerifiedNativeCheck {
    binding: NativeBinding,
    checked_at: i64,
    result: NativeCheck,
}

fn native_paths(
    name: &str,
    context_tokens: u32,
    weights: &Path,
    projector: &Path,
) -> Result<(), String> {
    if name.is_empty()
        || name.trim() != name
        || name.len() > 120
        || name.chars().any(char::is_control)
    {
        return Err("Enter a model name of up to 120 bytes".into());
    }
    if !matches!(context_tokens, 32_768 | DEFAULT_CONTEXT_TOKENS) {
        return Err("Choose the available 32K or 64K context profile".into());
    }
    validate_pair_paths(weights, projector)
}

/// Checks that the two supplied model paths are distinct and meet the local absolute-path shape
/// contract. Does not open or fingerprint the files.
/// # Errors
/// Rejects invalid or unsupported path shape.
pub(crate) fn validate_pair_paths(weights: &Path, projector: &Path) -> Result<(), String> {
    if weights == projector {
        return Err("Choose separate GGUF weights and vision projector files".into());
    }
    for path in [weights, projector] {
        if !path.is_absolute()
            || path.file_name().is_none()
            || path.to_string_lossy().len() > 1024
            || path.to_string_lossy().chars().any(char::is_control)
        {
            return Err("Enter absolute local paths for both GGUF files".into());
        }
        #[cfg(windows)]
        if !matches!(path.components().next(), Some(std::path::Component::Prefix(prefix))
            if matches!(prefix.kind(), std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)))
        {
            return Err("GGUF files must be on a local Windows drive".into());
        }
    }
    Ok(())
}

impl NativeCandidate {
    /// Checks the candidate model name, requested context and two local artifact paths. Does not
    /// load the model.
    /// # Errors
    /// Rejects invalid configuration values.
    pub(crate) fn validate(&self) -> Result<(), String> {
        native_paths(
            &self.name,
            self.context_tokens,
            &self.weights,
            &self.projector,
        )
    }
}

impl NativeChoice {
    /// Checks the retained native choice’s name, context, paths, artifact size bounds and digest
    /// syntax. Does not re-read artifact bytes.
    /// # Errors
    /// Rejects invalid configuration or fingerprint metadata.
    pub(crate) fn validate(&self) -> Result<(), String> {
        native_paths(
            &self.name,
            self.context_tokens,
            &self.weights.path,
            &self.projector.path,
        )?;
        if self.weights.size.saturating_add(self.projector.size) > MAX_NATIVE_ARTIFACT_BYTES
            || [&self.weights, &self.projector].iter().any(|file| {
                file.size == 0
                    || file.sha256.len() != 64
                    || !file
                        .sha256
                        .bytes()
                        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
            })
        {
            return Err("The native model files do not have a valid size and fingerprint".into());
        }
        Ok(())
    }
}

/// Returns the retained native settings revision and optional decoded/validated choice. Does not
/// load the model.
/// # Errors
/// Reports saved setting read or validation failure.
pub(crate) fn native_preferences(
    ws: &Workspace,
) -> Result<(u64, Option<NativeChoice>), RequestError> {
    let (revision, bytes) = ws.native_model_preferences()?;
    let choice = bytes
        .map(|bytes| {
            let choice: NativeChoice = serde_json::from_slice(&bytes)
                .map_err(|_| "Saved native model settings are invalid")?;
            choice.validate()?;
            Ok::<_, String>(choice)
        })
        .transpose()?;
    Ok((revision, choice))
}

/// Returns the current native selection revision, optional choice and whether a previous legacy
/// selection requires review. Does not run inference.
/// # Errors
/// Reports unavailable or invalid saved settings.
pub(crate) fn native_status(ws: &Workspace) -> Result<Value, RequestError> {
    let (revision, choice) = native_preferences(ws)?;
    let needs_native_choice = revision == 0
        && read(ws)?
            .1
            .is_some_and(|choice| crate::model_install::validate_default(&choice).is_err());
    Ok(json!({"revision":revision,"choice":choice,"needs_native_choice":needs_native_choice}))
}

/// Saves or clears the validated native choice at the expected settings revision, returning the
/// new revision.
/// # Errors
/// Rejects invalid choice, stale revision or persistence failure.
pub(crate) fn save_native(
    ws: &Workspace,
    revision: u64,
    choice: Option<&NativeChoice>,
) -> Result<u64, RequestError> {
    if let Some(choice) = choice {
        choice.validate()?;
    }
    let bytes = choice
        .map(serde_json::to_vec)
        .transpose()
        .map_err(|_| "Cannot prepare native model settings")?;
    ws.save_native_model_preferences(revision, bytes.as_deref())?
        .ok_or_else(|| {
            "Native model settings changed during the check. Refresh before trying again".into()
        })
}

/// Return a file selection only for a runtime that consumes those files.
/// An installed Strata profile owns its assets. Historical paths and choices
/// remain in settings and must never be copied into new worker requests.
/// # Errors
/// Reports invalid active profile settings or an unreadable native choice.
pub(crate) fn for_native(ws: &Workspace) -> Result<Option<NativeSelection>, String> {
    if crate::strata_profile::selected(None)? {
        return Ok(None);
    }
    Ok(current_native(ws)?.selection)
}

/// Returns the current settings binding and optional native selection, retaining an unacknowledged
/// earlier model choice when applicable.
/// # Errors
/// Reports unavailable or invalid saved settings.
pub(crate) fn current_native(ws: &Workspace) -> Result<NativeConfiguration, String> {
    let (revision, choice) = native_preferences(ws)?;
    let mut binding = NativeBinding {
        revision,
        comparison_revision: None,
    };
    let selection = if let Some(choice) = choice {
        Some(NativeSelection::Custom(choice))
    } else if revision == 0 {
        let (comparison_revision, legacy) = read(ws)?;
        // Preserve the warning for an unacknowledged earlier model choice.
        binding.comparison_revision = legacy.as_ref().map(|_| comparison_revision);
        legacy.map(NativeSelection::Reviewed)
    } else {
        None
    };
    Ok(NativeConfiguration { binding, selection })
}

/// Returns the native runtime status projection for the current configuration, including its last
/// matching verified check and caller-supplied checking flag. Does not run a check.
/// # Errors
/// Reports unavailable/invalid settings or unreadable verification receipt.
pub(crate) fn runtime_status(ws: &Workspace, checking: bool) -> Result<Value, String> {
    let configuration = current_native(ws)?;
    #[cfg(windows)]
    if crate::strata_profile::selected(None)? {
        let family = crate::strata_profile::family()?;
        return Ok(json!({"engine":"Strata","model":family.name(),
            "display_name":family.display(),"requested_context_tokens":crate::strata_runtime::CONTEXT_TOKENS,
            "checking":checking,"selection_required":false,"last_check":null}));
    }
    saved_native_status(ws, checking, &configuration)
}

fn saved_native_status(
    ws: &Workspace,
    checking: bool,
    configuration: &NativeConfiguration,
) -> Result<Value, String> {
    let last_check = ws
        .native_model_check()
        .map_err(|error| error.to_string())?
        .map(|bytes| serde_json::from_slice::<VerifiedNativeCheck>(&bytes))
        .transpose()
        .map_err(|_| "The saved native model check could not be read")?;
    let latest = match last_check {
        Some(check)
            if check.checked_at > 0
                && check.binding == configuration.binding
                && check.result.verifies(configuration)? =>
        {
            Some(check)
        }
        _ => None,
    };
    let (model, context) = configuration.name_and_context();
    let needs_selection = configuration.needs_selection();
    let display_name = match &configuration.selection {
        Some(NativeSelection::Custom(choice)) => &choice.name,
        _ => "Reviewed Qwen 3.8 27B",
    };
    Ok(
        json!({"engine":"llama.cpp","model":(!needs_selection).then_some(model),
        "display_name":(!needs_selection).then_some(display_name),
        "requested_context_tokens":(!needs_selection).then_some(context),"checking":checking,
        "selection_required":needs_selection,"last_check":latest.map(|check| json!({
            "checked_at":check.checked_at,"result":check.result
        }))}),
    )
}

fn check_record(
    configuration: &NativeConfiguration,
    receipt: &Value,
    checked_at: i64,
) -> Result<Vec<u8>, String> {
    let result: NativeCheck = serde_json::from_value(receipt.clone())
        .map_err(|_| "The native model check is incomplete")?;
    if checked_at <= 0 || !result.verifies(configuration)? {
        return Err(
            "The native model check did not verify the requested model and its shutdown".into(),
        );
    }
    serde_json::to_vec(&VerifiedNativeCheck {
        binding: configuration.binding,
        checked_at,
        result,
    })
    .map_err(|_| "Cannot encode the native model check".into())
}

/// Stores the verified model check receipt for the still-current configuration at the supplied
/// check time.
/// # Errors
/// Rejects changed settings binding, invalid receipt or persistence failure.
pub(crate) fn record_check(
    ws: &Workspace,
    previous: &NativeConfiguration,
    receipt: &Value,
    checked_at: i64,
) -> Result<(), String> {
    let current = current_native(ws)?;
    if current.binding != previous.binding {
        return Err(
            "The native model selection changed during the check. Run the check again".into(),
        );
    }
    #[cfg(windows)]
    if crate::strata_profile::selected(None)? {
        // This profile expires with the process. Its check must never replace
        // a persisted result for a different engine or saved pair.
        if receipt["engine"] != "Strata"
            || receipt["stopped"] != true
            || receipt["vision_verified"] != true
            || receipt["verified_completions"] != 2
            || receipt["model"] != crate::strata_profile::family()?.name()
        {
            return Err("The Strata workspace check is incomplete".into());
        }
        return Ok(());
    }
    record_native_check(ws, &current, receipt, checked_at)
}

fn record_native_check(
    ws: &Workspace,
    current: &NativeConfiguration,
    receipt: &Value,
    checked_at: i64,
) -> Result<(), String> {
    ws.save_native_model_check(&check_record(current, receipt, checked_at)?)
        .map_err(|error| error.to_string())
}

/// Atomically publishes the validated native choice and matching check receipt at the expected
/// revision, returning its new revision.
/// # Errors
/// Rejects invalid choice or receipt, exhausted or stale revision, or persistence failure.
pub(crate) fn save_checked_native(
    ws: &Workspace,
    revision: u64,
    choice: NativeChoice,
    receipt: &Value,
    checked_at: i64,
) -> Result<u64, String> {
    choice.validate()?;
    let next_revision = revision
        .checked_add(1)
        .ok_or("Invalid native settings revision")?;
    let bytes = serde_json::to_vec(&choice).map_err(|_| "Cannot prepare native model settings")?;
    let config = NativeConfiguration {
        binding: NativeBinding {
            revision: next_revision,
            comparison_revision: None,
        },
        selection: Some(NativeSelection::Custom(choice)),
    };
    let check = check_record(&config, receipt, checked_at)?;
    ws.save_checked_native_model_preferences(revision, &bytes, &check)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| {
            "Native model settings changed during the check. Refresh before trying again".into()
        })
}

pub(crate) struct ModelSelection(pub(crate) Option<NativeSelection>);

impl ModelSelection {
    /// Returns the current model selection wrapper for the supplied workspace, without loading a
    /// runtime.
    /// # Errors
    /// Reports unavailable or invalid saved configuration.
    pub(crate) fn configured(ws: &Workspace) -> Result<Self, String> {
        Ok(Self(for_native(ws)?))
    }

    /// Consumes this selection and runs the supplied guarded advisory operation in the native
    /// runtime. Returns its value and runtime receipt on Windows.
    /// # Errors
    /// Reports unavailable platform/runtime, guard, operation or cleanup failure.
    pub(crate) fn run_advisory<T>(
        self,
        check: crate::visual_review::RequestGuard,
        operation: impl FnOnce(&mut dyn waypoint_inference::Inference) -> Result<T, String>,
    ) -> Result<(T, Option<Value>), String> {
        #[cfg(windows)]
        {
            let (result, receipt) = crate::workspace_inference::run(
                self.0,
                crate::workspace_inference::Workflow::Advice,
                check,
                |model| operation(model),
            )?;
            Ok((result, Some(receipt)))
        }
        #[cfg(not(windows))]
        {
            let _ = (self, check, operation);
            Err("Native model tasks are available on Windows".into())
        }
    }

    /// Borrows the selected model name or the reviewed default name when no selection is retained.
    pub(crate) fn name(&self) -> &str {
        #[cfg(windows)]
        if crate::strata_profile::selected(None).unwrap_or(false) {
            return crate::strata_profile::family().map_or("Strata", |model| model.name());
        }
        self.0.as_ref().map_or(
            waypoint_inference::generation_profile::DEFAULT_MODEL,
            |choice| match choice {
                NativeSelection::Reviewed(choice) => &choice.name,
                NativeSelection::Custom(choice) => &choice.name,
            },
        )
    }
}

impl Choice {
    /// Checks the retained earlier model selection’s name, digest, size and optional local
    /// directory shape. Does not verify installed model files.
    /// # Errors
    /// Rejects invalid saved setting values.
    pub(crate) fn validate(&self) -> Result<(), String> {
        let safe_parts = self.name.rsplit_once(':').is_some_and(|(name, tag)| {
            !tag.is_empty()
                && !matches!(tag, "." | "..")
                && !tag.contains('/')
                && !name.contains(':')
                && name
                    .split('/')
                    .all(|part| !part.is_empty() && !matches!(part, "." | ".."))
        });
        if self.name.is_empty()
            || self.name.len() > 256
            || !safe_parts
            || self
                .name
                .bytes()
                .any(|c| !c.is_ascii_alphanumeric() && !b"._-/:".contains(&c))
            || self.name.to_ascii_lowercase().contains("cloud")
            || self.digest.len() != 64
            || !self.digest.bytes().all(|c| c.is_ascii_hexdigit())
            || !(1024u64.pow(3)..=16 * 1024u64.pow(3)).contains(&self.size_bytes)
            || self.directory.as_ref().is_some_and(|path| {
                !path.is_absolute()
                    || path.to_string_lossy().len() > 1024
                    || path.to_string_lossy().chars().any(char::is_control)
            })
        {
            return Err("Saved model settings are invalid".into());
        }
        #[cfg(windows)]
        if self.directory.as_ref().is_some_and(|path| !matches!(path.components().next(),
            Some(std::path::Component::Prefix(prefix)) if matches!(prefix.kind(), std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)))) {
            return Err("Model storage must use a local drive".into());
        }
        Ok(())
    }
}

/// Returns the earlier saved model settings revision and optional validated choice. Does not load
/// the model.
/// # Errors
/// Reports workspace read, decoding or validation failure.
pub(crate) fn read(ws: &Workspace) -> Result<(u64, Option<Choice>), String> {
    let (revision, content) = ws.model_preferences().map_err(|e| e.to_string())?;
    let choice = content
        .map(|bytes| -> Result<Choice, String> {
            let choice: Choice =
                serde_json::from_slice(&bytes).map_err(|_| "Saved model settings are invalid")?;
            choice.validate()?;
            Ok(choice)
        })
        .transpose()?;
    Ok((revision, choice))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn native_status_only_reports_closed_checks_for_the_current_selection() {
        let dir = tempfile::tempdir().unwrap();
        let ws = Workspace::open(dir.path()).unwrap();
        let catalogue = crate::native_model_install::catalogue().unwrap();
        let initial = current_native(&ws).unwrap();
        let mut receipt = json!({"engine":"llama.cpp","model":waypoint_inference::generation_profile::DEFAULT_MODEL,
            "version":"b12631","device":"Vulkan0","context_tokens":65536,
            "reasoning_effort":"xhigh","weights_sha256":catalogue.weights.sha256,
            "projector_sha256":catalogue.projector.sha256,"stopped":false,
            "vision_verified":true,"verified_completions":2});
        assert!(record_native_check(&ws, &initial, &receipt, 1).is_err());
        receipt["stopped"] = json!(true);
        receipt["context_tokens"] = json!(32_768);
        assert!(record_native_check(&ws, &initial, &receipt, 1).is_err());
        assert!(
            saved_native_status(&ws, true, &current_native(&ws).unwrap()).unwrap()["last_check"]
                .is_null()
        );
        receipt["context_tokens"] = json!(65_536);
        record_native_check(&ws, &initial, &receipt, 2).unwrap();
        let old = saved_native_status(&ws, false, &current_native(&ws).unwrap()).unwrap();
        assert!(old["last_check"]["result"].get("memory").is_none());
        assert!(old["last_check"]["result"]
            .get("launch_args_sha256")
            .is_none());
        let gib = 1024u64.pow(3);
        receipt["memory"] = json!({"job_commit_limit_bytes":20*gib,"peak_job_commit_bytes":16*gib,
            "minimum_sampled_host_free_bytes":11*gib,"host_reserve_bytes":6*gib,"host_sample_count":40});
        record_native_check(&ws, &initial, &receipt, 3).unwrap();
        let status = saved_native_status(&ws, false, &current_native(&ws).unwrap()).unwrap();
        assert_eq!(status["last_check"]["result"]["memory"], receipt["memory"]);
        receipt["memory"]["gpu_process_sample"] = json!({
            "sampled_at_unix_ms":3_500, "dedicated_bytes":13*gib, "shared_bytes":null
        });
        receipt["device_name"] = json!("Fictional graphics adapter");
        receipt["backend"] = json!("Vulkan");
        receipt["runtime_allocator"] = json!("default");
        receipt["allocator_env_sha256"] = json!(waypoint_domain::sha256_hex(b"[]"));
        receipt["device_reported_total_mib"] = json!(16_304);
        receipt["device_reported_free_mib"] = json!(15_419);
        receipt["decode_timing"] = json!({"completions":2,"tokens":80,"elapsed_ms":4250.5});
        receipt["runtime_inventory_sha256"] = json!("b".repeat(64));
        receipt["launch_args_sha256"] = json!("c".repeat(64));
        record_native_check(&ws, &initial, &receipt, 4).unwrap();
        drop(ws);

        let ws = Workspace::open(dir.path()).unwrap();
        let status = saved_native_status(&ws, false, &current_native(&ws).unwrap()).unwrap();
        assert_eq!(status["last_check"]["checked_at"], 4);
        assert_eq!(status["last_check"]["result"]["reasoning_effort"], "xhigh");
        assert_eq!(status["last_check"]["result"]["memory"], receipt["memory"]);
        assert_eq!(
            status["last_check"]["result"]["device_name"],
            receipt["device_name"]
        );
        assert_eq!(
            status["last_check"]["result"]["decode_timing"],
            receipt["decode_timing"]
        );
        for key in [
            "runtime_inventory_sha256",
            "launch_args_sha256",
            "runtime_allocator",
            "allocator_env_sha256",
            "backend",
            "device_reported_total_mib",
            "device_reported_free_mib",
        ] {
            assert_eq!(status["last_check"]["result"][key], receipt[key]);
        }
        save_native(&ws, 0, None).unwrap();
        assert!(
            saved_native_status(&ws, false, &current_native(&ws).unwrap()).unwrap()["last_check"]
                .is_null()
        );
        assert!(record_check(&ws, &initial, &receipt, 5).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn muse_uses_its_own_assets_and_preserves_a_previous_custom_selection() {
        let dir = tempfile::tempdir().unwrap();
        let ws = Workspace::open(dir.path()).unwrap();
        let file = |name| ModelFile {
            path: dir.path().join(name),
            size: 1,
            sha256: "a".repeat(64),
        };
        let prior = NativeChoice {
            name: "Previous local pair".into(),
            weights: file("weights.gguf"),
            projector: file("vision.gguf"),
            context_tokens: DEFAULT_CONTEXT_TOKENS,
        };
        save_native(&ws, 0, Some(&prior)).unwrap();
        let saved = ws.native_model_preferences().unwrap();
        let current = current_native(&ws).unwrap();
        assert!(matches!(
            current.selection,
            Some(NativeSelection::Custom(_))
        ));
        assert!(for_native(&ws).unwrap().is_none());
        let status = runtime_status(&ws, false).unwrap();
        assert_eq!(status["engine"], "Strata");
        assert_eq!(
            status["model"],
            crate::strata_profile::Family::Glimmer.name()
        );
        assert_eq!(status["selection_required"], false);
        assert!(status["last_check"].is_null());
        let check = json!({"engine":"Strata","model":status["model"],"stopped":true,
                           "vision_verified":true,"verified_completions":2});
        record_check(&ws, &current, &check, 1).unwrap();
        assert_eq!(saved, ws.native_model_preferences().unwrap());
        assert!(ws.native_model_check().unwrap().is_none());
        let mut wrong = check.clone();
        wrong["model"] = json!(prior.name);
        assert!(record_check(&ws, &current, &wrong, 2).is_err());
        save_native(&ws, saved.0, None).unwrap();
        assert!(record_check(&ws, &current, &check, 3).is_err());
    }

    #[test]
    fn choice_rejects_unknown_or_unsafe_identity_and_remote_paths() {
        let good = Choice {
            name: "fictional:vision".into(),
            digest: "a".repeat(64),
            size_bytes: 2 * 1024u64.pow(3),
            directory: None,
        };
        assert!(good.validate().is_ok());
        for name in [
            "",
            "fictional:cloud",
            "fictional\n",
            "fictional;write",
            "../fictional:tag",
            "fictional:../tag",
        ] {
            let mut invalid = good.clone();
            invalid.name = name.into();
            assert!(invalid.validate().is_err());
        }
        let mut invalid = good.clone();
        invalid.directory = Some("relative/models".into());
        assert!(invalid.validate().is_err());
        let mut invalid = good;
        invalid.digest = "a".repeat(63);
        assert!(invalid.validate().is_err());
    }
}
