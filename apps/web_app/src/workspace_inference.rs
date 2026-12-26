//! Explicit, process-local routing for workspace inference. Never retry a failed
//! operation through a second engine or overwrite a saved selection.
use crate::{
    llama_cpp_runtime as native, model_preferences::NativeSelection, strata_runtime,
    visual_review::RequestGuard,
};
use serde_json::{json, Value};
use std::time::Instant;
use waypoint_inference::{llama_cpp::LlamaCppInference, Inference};

/// Common operations needed by mixed document and page checks. Each engine
/// owns its token accounting, image transport and response evidence.
pub(crate) trait WorkspaceModel: Inference {
    fn context(&mut self) -> Result<u32, String>;
    fn read_png(
        &mut self,
        prompt: &str,
        image: &str,
        schema: &Value,
        limit: u32,
    ) -> Result<Value, String>;
}

impl WorkspaceModel for LlamaCppInference {
    fn context(&mut self) -> Result<u32, String> {
        self.context_window_tokens().map_err(|e| e.to_string())
    }

    fn read_png(
        &mut self,
        prompt: &str,
        image: &str,
        schema: &Value,
        limit: u32,
    ) -> Result<Value, String> {
        self.generate_png_structured(prompt, image, schema, limit)
            .map(|pair| pair.0)
            .map_err(|e| e.to_string())
    }
}

/// Preserve each native operation's budget when the session profile is off.
#[derive(Clone, Copy)]
pub(crate) enum Workflow {
    Answer,
    Advice,
    Suggestion,
    Transcription,
    Document { deadline: Instant, vision: bool },
}

impl Workflow {
    pub(crate) fn document(vision: bool) -> Self {
        Self::Document {
            deadline: Instant::now() + native::DOCUMENT_WORKFLOW_TIMEOUT,
            vision,
        }
    }

    fn vision(self) -> bool {
        matches!(
            self,
            Self::Transcription | Self::Document { vision: true, .. }
        )
    }

    fn check(self, guard: &RequestGuard) -> Result<(), String> {
        guard()?;
        if let Self::Document { deadline, .. } = self {
            if Instant::now() >= deadline {
                return Err("The document workflow time budget was reached".into());
            }
        }
        Ok(())
    }
}

/// Route once while holding the caller's model lease.
pub(crate) fn run<T>(
    choice: Option<NativeSelection>,
    workflow: Workflow,
    guard: RequestGuard,
    operation: impl FnOnce(&mut dyn WorkspaceModel) -> Result<T, String>,
) -> Result<(T, Value), String> {
    if crate::strata_profile::selected(None, choice.as_ref())? {
        return strata_runtime::workspace(workflow.vision(), &|| workflow.check(&guard), operation);
    }
    let invoke = |client: &mut LlamaCppInference| operation(client);
    match workflow {
        Workflow::Answer => native::run(choice, invoke),
        Workflow::Advice => native::run_guarded(choice, guard, invoke),
        Workflow::Suggestion | Workflow::Transcription => {
            native::run_extended(choice, guard, invoke)
        }
        Workflow::Document { deadline, .. } => {
            native::run_document_workflow_until(choice, deadline, guard, |client, _| invoke(client))
        }
    }
}

/// Only ordinary native unavailability may degrade to manual page review.
pub(crate) fn page<T>(
    choice: Option<NativeSelection>,
    vision: bool,
    guard: RequestGuard,
    operation: impl FnOnce(&mut dyn WorkspaceModel) -> Result<T, String>,
) -> Result<(T, Value), native::RunFailure> {
    use native::RunFailure;
    if crate::strata_profile::selected(None, choice.as_ref()).map_err(RunFailure::Cleanup)? {
        // A Strata error may include a failed exit or cleanup. Never hide it.
        return strata_runtime::workspace(vision, &*guard, operation).map_err(RunFailure::Cleanup);
    }
    native::run_with_cleanup_status(choice, guard, |client| operation(client))
}

pub(crate) fn probe_image(client: &mut dyn WorkspaceModel) -> Result<(), String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let image = STANDARD.encode(include_bytes!("../tests/fictional-form.png"));
    let schema = json!({"type":"object","properties":{"location":{"type":"string"}},
        "required":["location"],"additionalProperties":false});
    let result = client.read_png(
        "Read the value shown in the Location control. Return the exact displayed text under location.",
        &image, &schema, 128,
    ).map_err(|error| format!("The native vision check failed. {error}"))?;
    if result != json!({"location":"Berlin"}) {
        return Err(
            "The native vision check did not read the fictional form value correctly".into(),
        );
    }
    Ok(())
}
