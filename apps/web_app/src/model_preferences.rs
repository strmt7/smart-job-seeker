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
    weights_sha256: String,
    projector_sha256: String,
    context_tokens: u32,
    reasoning_effort: String,
    verified_completions: u32,
    vision_verified: bool,
    stopped: bool,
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

pub(crate) fn native_status(ws: &Workspace) -> Result<Value, RequestError> {
    let (revision, choice) = native_preferences(ws)?;
    let needs_native_choice = revision == 0
        && read(ws)?
            .1
            .is_some_and(|choice| crate::model_install::validate_default(&choice).is_err());
    Ok(json!({"revision":revision,"choice":choice,"needs_native_choice":needs_native_choice}))
}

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

pub(crate) fn for_native(ws: &Workspace) -> Result<Option<NativeSelection>, String> {
    Ok(current_native(ws)?.selection)
}

pub(crate) fn current_native(ws: &Workspace) -> Result<NativeConfiguration, String> {
    let (revision, choice) = native_preferences(ws)?;
    let mut binding = NativeBinding {
        revision,
        comparison_revision: None,
    };
    let selection = if let Some(choice) = choice {
        Some(NativeSelection::Custom(choice))
    } else {
        let (comparison_revision, legacy) = read(ws)?;
        // An explicit default keeps a reviewed Qwen source override and leaves
        // other saved choices available for comparison.
        let reviewed = legacy.filter(|choice| {
            revision == 0 || crate::model_install::validate_default(choice).is_ok()
        });
        binding.comparison_revision = reviewed.as_ref().map(|_| comparison_revision);
        reviewed.map(NativeSelection::Reviewed)
    };
    Ok(NativeConfiguration { binding, selection })
}

pub(crate) fn runtime_status(ws: &Workspace, checking: bool) -> Result<Value, String> {
    let configuration = current_native(ws)?;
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
                && check.result.verifies(&configuration)? =>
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
    ws.save_native_model_check(&check_record(&current, receipt, checked_at)?)
        .map_err(|error| error.to_string())
}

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

pub(crate) enum ModelSelection {
    Native(Option<NativeSelection>),
    #[cfg(test)]
    LegacyFixture(String),
}

impl ModelSelection {
    pub(crate) fn configured(ws: &Workspace) -> Result<Self, String> {
        Ok(Self::Native(for_native(ws)?))
    }

    pub(crate) fn run_advisory<T>(
        self,
        check: crate::visual_review::RequestGuard,
        operation: impl FnOnce(&mut dyn waypoint_inference::Inference) -> Result<T, String>,
    ) -> Result<(T, Option<Value>), String> {
        match self {
            #[cfg(windows)]
            Self::Native(choice) => {
                let (result, receipt) =
                    crate::llama_cpp_runtime::run_guarded(choice, check, |model| operation(model))?;
                Ok((result, Some(receipt)))
            }
            #[cfg(not(windows))]
            Self::Native(_) => {
                let _ = (check, operation);
                Err("Native model tasks are available on Windows".into())
            }
            #[cfg(test)]
            Self::LegacyFixture(name) => {
                use waypoint_inference::Inference;

                check()?;
                let llm = waypoint_inference::OllamaInference::new("http://127.0.0.1:11434", &name)
                    .map_err(|error| error.to_string())?
                    .with_resident_context();
                let mut llm = crate::resident_inference::ResidentInference::new(
                    llm,
                    name,
                    crate::resident_model_identity,
                );
                llm.set_request_guard(check);
                Ok((operation(&mut llm)?, None))
            }
        }
    }

    pub(crate) fn name(&self) -> &str {
        match self {
            Self::Native(choice) => choice.as_ref().map_or(
                waypoint_inference::generation_profile::DEFAULT_MODEL,
                |choice| match choice {
                    NativeSelection::Reviewed(choice) => &choice.name,
                    NativeSelection::Custom(choice) => &choice.name,
                },
            ),
            #[cfg(test)]
            Self::LegacyFixture(name) => name,
        }
    }
}

pub(crate) fn for_documents(ws: &Workspace) -> Result<ModelSelection, String> {
    #[cfg(all(test, windows))]
    if let Some(runtime) = crate::document_ui_qualification::owned_document_runtime()? {
        (runtime.binding.guard)()?;
        return crate::resident_model_identity_at(runtime.address)?
            .map(|identity| ModelSelection::LegacyFixture(identity.name))
            .ok_or_else(|| "The owned document fixture model is unavailable".into());
    }
    // The old document journey runner supplies a separately owned Ollama
    // runtime. Keep the same controlled baseline for paired qualification.
    #[cfg(test)]
    if std::env::var("WAYPOINT_DOCUMENT_UI_CONTAINED").as_deref() == Ok("1") {
        return crate::resident_model()?
            .map(ModelSelection::LegacyFixture)
            .ok_or_else(|| "No eligible legacy fixture model is available".into());
    }
    ModelSelection::configured(ws)
}

impl Choice {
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

    #[cfg(test)]
    pub(crate) fn matches(&self, identity: &crate::resident_inference::ResidentIdentity) -> bool {
        self.name == identity.name && self.digest.eq_ignore_ascii_case(&identity.digest)
    }
}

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

pub(crate) fn status(ws: &Workspace) -> Result<Value, String> {
    let (revision, choice) = read(ws)?;
    Ok(
        json!({"revision":revision,"choice":choice,"default_model":waypoint_inference::generation_profile::DEFAULT_MODEL}),
    )
}

pub(crate) fn save(ws: &Workspace, body: &Value) -> Result<Value, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        revision: u64,
        model: Option<String>,
        directory: Option<PathBuf>,
    }
    let input: Input =
        serde_json::from_value(body.clone()).map_err(|_| "Invalid model settings request")?;
    let choice = if let Some(model) = input.model {
        let addr = "127.0.0.1:11434"
            .parse()
            .map_err(|_| "Invalid local runtime address")?;
        let (code, tags) =
            waypoint_inference::ollama::http_request(addr, "GET", "/api/tags", None, 3000)?;
        if code != 200 {
            return Err("Installed local models could not be read".into());
        }
        let tags: Value =
            serde_json::from_slice(&tags).map_err(|_| "Invalid local model inventory")?;
        let (size_bytes, digest) = crate::model_start::startup_binding(&tags, &model)?;
        let choice = Choice {
            name: model,
            digest: digest.to_ascii_lowercase(),
            size_bytes,
            directory: input.directory,
        };
        choice.validate()?;
        let request =
            serde_json::to_vec(&json!({"model":choice.name})).map_err(|_| "Invalid model name")?;
        let (code, details) = waypoint_inference::ollama::http_request(
            addr,
            "POST",
            "/api/show",
            Some(&request),
            3000,
        )?;
        let details: Value =
            serde_json::from_slice(&details).map_err(|_| "Invalid local model details")?;
        if code != 200
            || !details["capabilities"]
                .as_array()
                .is_some_and(|values| values.iter().any(|v| v == "vision"))
        {
            return Err(
                "Rehearsal requires an installed local model with vision capability".into(),
            );
        }
        Some(choice)
    } else {
        if input.directory.is_some() {
            return Err("Choose a model before setting its folder".into());
        }
        None
    };
    let bytes = choice
        .as_ref()
        .map(serde_json::to_vec)
        .transpose()
        .map_err(|_| "Cannot prepare model settings")?;
    let revision = ws
        .save_model_preferences(input.revision, bytes.as_deref())
        .map_err(|e| e.to_string())?
        .ok_or("Model settings changed in another window; refresh them before saving")?;
    Ok(
        json!({"revision":revision,"choice":choice,"default_model":waypoint_inference::generation_profile::DEFAULT_MODEL}),
    )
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
        assert!(record_check(&ws, &initial, &receipt, 1).is_err());
        receipt["stopped"] = json!(true);
        receipt["context_tokens"] = json!(32_768);
        assert!(record_check(&ws, &initial, &receipt, 1).is_err());
        assert!(runtime_status(&ws, true).unwrap()["last_check"].is_null());
        receipt["context_tokens"] = json!(65_536);
        record_check(&ws, &initial, &receipt, 2).unwrap();
        let old = runtime_status(&ws, false).unwrap();
        assert!(old["last_check"]["result"].get("memory").is_none());
        let gib = 1024u64.pow(3);
        receipt["memory"] = json!({"job_commit_limit_bytes":20*gib,"peak_job_commit_bytes":16*gib,
            "minimum_sampled_host_free_bytes":11*gib,"host_reserve_bytes":6*gib,"host_sample_count":40});
        record_check(&ws, &initial, &receipt, 3).unwrap();
        let status = runtime_status(&ws, false).unwrap();
        assert_eq!(status["last_check"]["result"]["memory"], receipt["memory"]);
        receipt["memory"]["gpu_process_sample"] = json!({
            "sampled_at_unix_ms":3_500, "dedicated_bytes":13*gib, "shared_bytes":null
        });
        record_check(&ws, &initial, &receipt, 4).unwrap();
        drop(ws);

        let ws = Workspace::open(dir.path()).unwrap();
        let status = runtime_status(&ws, false).unwrap();
        assert_eq!(status["last_check"]["checked_at"], 4);
        assert_eq!(status["last_check"]["result"]["reasoning_effort"], "xhigh");
        assert_eq!(status["last_check"]["result"]["memory"], receipt["memory"]);
        save_native(&ws, 0, None).unwrap();
        assert!(runtime_status(&ws, false).unwrap()["last_check"].is_null());
        assert!(record_check(&ws, &initial, &receipt, 5).is_err());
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
        let matching = crate::resident_inference::ResidentIdentity {
            name: good.name.clone(),
            digest: good.digest.clone(),
        };
        assert!(good.matches(&matching));
        assert!(!good.matches(&crate::resident_inference::ResidentIdentity {
            name: matching.name,
            digest: "b".repeat(64)
        }));
    }
}
