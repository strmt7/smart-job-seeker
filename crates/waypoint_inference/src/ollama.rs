//! T007 production adapter: Ollama over loopback HTTP, std-only.
//!
//! Design rules enforced structurally:
//! - The runtime origin must be a literal `http://127.0.0.1:<port>`. Anything
//!   else (https, other hosts, DNS names) is refused — there is no code path
//!   that could dial a cloud model, so "no silent cloud fallback" is a
//!   property of the type, not a promise in a prompt.
//! - Structured output uses Ollama's JSON-schema `format` when the caller
//!   names a registered schema, else strict `json` mode.
//! - Reasoning is probed with an adequate token budget; a model that can only
//!   produce an empty answer under `think:true` is unqualified (recorded G1
//!   pitfall: small `num_predict` silently yields an empty final answer).
//! - Cancel is honored between requests and via socket timeouts within one.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::generation_profile::{OwnedRunnerOptions, MAX_CONTEXT_TOKENS};
use crate::{CapabilityReport, Inference, InferenceError, UsageReport};

/// Registered local JSON schemas include handoff and task-specific schemas.
/// Passing any other name falls back to generic JSON mode.
pub const KNOWN_SCHEMAS: &[(&str, &str)] = &[
    (
        "dialog_action",
        r#"{"type":"object","properties":{"decision":{"type":"string","enum":["dismiss_optional","review"]},"control":{"type":["string","null"],"pattern":"^control-[0-9]{1,2}$"},"reason":{"type":"string","minLength":1,"maxLength":200}},"required":["decision","control","reason"],"additionalProperties":false}"#,
    ),
    (
        "attachment_mapping",
        r#"{"type":"object","properties":{"decisions":{"type":"array","maxItems":16,"items":{"type":"object","properties":{"field":{"type":"string","pattern":"^upload-[0-9]{1,2}$"},"document":{"type":"string","minLength":1,"maxLength":48,"pattern":"^[a-z][a-z0-9_-]*$"}},"required":["field","document"],"additionalProperties":false}}},"required":["decisions"],"additionalProperties":false}"#,
    ),
    (
        "template_edit_plan",
        include_str!("template_edit_plan.schema.json"),
    ),
    (
        "document_content_check",
        r#"{"type":"object","properties":{"items":{"type":"array","minItems":1,"maxItems":7,"items":{"type":"object","properties":{"id":{"type":"integer","minimum":1,"maximum":16},"verdict":{"type":"string","enum":["confirmed","not_issue","suggestion","unknown","unsupported_change"]},"reason":{"type":"string","minLength":1,"maxLength":250}},"required":["id","verdict","reason"],"additionalProperties":false}}},"required":["items"],"additionalProperties":false}"#,
    ),
    (
        "cover_letter_framing",
        r#"{"type":"object","properties":{"opening":{"type":"string","minLength":1,"maxLength":200},"closing":{"type":"string","minLength":1,"maxLength":200}},"required":["opening","closing"],"additionalProperties":false}"#,
    ),
    (
        "cover_letter_output_repair",
        include_str!("document_draft.schema.json"),
    ),
    (
        "cover_letter_draft",
        include_str!("document_draft.schema.json"),
    ),
    (
        "cover_letter_style",
        include_str!("document_draft.schema.json"),
    ),
    (
        "history_form_answer_check",
        include_str!("history_form_answer_check.schema.json"),
    ),
    (
        "history_form_mapping",
        include_str!("history_form_mapping.schema.json"),
    ),
    (
        "history_section_intent",
        include_str!("history_section_intent.schema.json"),
    ),
    (
        "history_field_mapping",
        include_str!("history_mapping.schema.json"),
    ),
    (
        "fit_grouped_support_check",
        r#"{"type":"object","properties":{"items":{"type":"array","items":{"type":"object","properties":{"id":{"type":"integer","minimum":1,"maximum":12},"relation":{"type":"string","enum":["all","any","uncertain"]},"components":{"type":"array","items":{"type":"object","properties":{"requirement_quote":{"type":"string","minLength":1},"fact_quote":{"type":["string","null"]}},"required":["requirement_quote","fact_quote"],"additionalProperties":false},"minItems":2,"maxItems":12}},"required":["id","relation","components"],"additionalProperties":false},"minItems":1,"maxItems":1}},"required":["items"],"additionalProperties":false}"#,
    ),
    (
        "fit_qualification_check",
        r#"{"type":"object","properties":{"items":{"type":"array","items":{"type":"object","properties":{"id":{"type":"integer","minimum":1,"maximum":12},"status":{"type":"string","enum":["supported","contradicted","unknown"]}},"required":["id","status"],"additionalProperties":false},"minItems":1,"maxItems":12}},"required":["items"],"additionalProperties":false}"#,
    ),
    (
        "fit_preference_comparison",
        r#"{"type":"object","properties":{"items":{"type":"array","items":{"type":"object","properties":{"id":{"type":"integer","minimum":1,"maximum":12},"status":{"type":"string","enum":["supported","contradicted","unknown"]},"quote":{"type":["string","null"]},"explanation":{"type":"string","minLength":1,"maxLength":800}},"required":["id","status","quote","explanation"],"additionalProperties":false},"minItems":1,"maxItems":6}},"required":["items"],"additionalProperties":false}"#,
    ),
    (
        "document_evidence_check",
        r#"{"type":"object","properties":{"items":{"type":"array","items":{"type":"object","properties":{"id":{"type":"integer","minimum":1,"maximum":8},"status":{"type":"string","enum":["supported","unsupported","uncertain"]},"explanation":{"type":"string","minLength":1,"maxLength":500}},"required":["id","status","explanation"],"additionalProperties":false},"minItems":1,"maxItems":8}},"required":["items"],"additionalProperties":false}"#,
    ),
    (
        "application_link_ranking",
        r#"{"type":"object","properties":{"indices":{"type":"array","items":{"type":"integer","minimum":0,"maximum":29},"maxItems":5}},"required":["indices"],"additionalProperties":false}"#,
    ),
    (
        "claim",
        include_str!("../../../docs/waypoint-handoff/schemas/claim.schema.json"),
    ),
    (
        "approval_grant",
        include_str!("../../../docs/waypoint-handoff/schemas/approval_grant.schema.json"),
    ),
    (
        "job_observation",
        include_str!("../../../docs/waypoint-handoff/schemas/job_observation.schema.json"),
    ),
    (
        "application_intent",
        include_str!("../../../docs/waypoint-handoff/schemas/application_intent.schema.json"),
    ),
    (
        "receipt",
        include_str!("../../../docs/waypoint-handoff/schemas/receipt.schema.json"),
    ),
    (
        "reasoning_run",
        include_str!("../../../docs/waypoint-handoff/schemas/reasoning_run.schema.json"),
    ),
];

const PROBE_TIMEOUT_MS: u64 = 20_000;
const GENERATION_PROBE_TIMEOUT_MS: u64 = 90_000;
const GENERATE_TIMEOUT_MS: u64 = 300_000;

type ResponseObserver = Box<dyn FnMut(&str, &Value, &Value) + Send>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Context {
    Default,
    Explicit(u32),
    Resident,
    Owned(OwnedRunnerOptions),
}

/// One completed advisory response retained by its owned workflow.
#[derive(Clone, Default)]
pub struct AdviceReuse(Arc<Mutex<AdviceReuseState>>);

#[derive(Default)]
struct AdviceReuseState {
    entry: Option<CompletedAdvice>,
    hits: u64,
}

struct CompletedAdvice {
    addr: SocketAddr,
    purpose: String,
    request: Value,
    text: String,
}

impl AdviceReuse {
    pub fn hit_count(&self) -> u64 {
        self.0.lock().map(|state| state.hits).unwrap_or(0)
    }

    fn get(&self, addr: SocketAddr, purpose: &str, request: &Value) -> Option<String> {
        let mut state = self.0.lock().ok()?;
        let entry = state.entry.as_ref()?;
        if entry.addr != addr || entry.purpose != purpose || &entry.request != request {
            return None;
        }
        let text = entry.text.clone();
        state.hits = state.hits.saturating_add(1);
        Some(text)
    }
}

pub struct OllamaInference {
    addr: SocketAddr,
    model: String,
    context: Context,
    cancel_flag: Arc<AtomicBool>,
    request_guard: Option<Arc<dyn Fn() -> Result<(), String> + Send + Sync>>,
    response_observer: Option<ResponseObserver>,
    advice_reuse: Option<AdviceReuse>,
    profile: crate::generation_profile::GenerationProfile,
    thinking: Option<Value>,
}

impl OllamaInference {
    fn verify_generation_profile(&mut self) -> Result<Value, InferenceError> {
        if let Some(thinking) = &self.thinking {
            return Ok(thinking.clone());
        }
        let details =
            self.post_json("/api/show", &serde_json::json!({"model":self.model}), 3000)?;
        self.profile
            .validate_details(&details)
            .map_err(InferenceError::StructuredOutputFailed)?;
        let thinking = crate::generation_profile::maximum_thinking(&details)
            .map_err(InferenceError::StructuredOutputFailed)?;
        self.thinking = Some(thinking.clone());
        Ok(thinking)
    }
    /// `origin` must be exactly `http://127.0.0.1:<port>`.
    pub fn new(origin: &str, model: impl Into<String>) -> Result<Self, InferenceError> {
        let addr = parse_loopback_origin(origin)?;
        let model = model.into();
        let profile = crate::generation_profile::GenerationProfile::for_model(&model);
        Ok(Self {
            addr,
            model,
            context: Context::Default,
            cancel_flag: Arc::new(AtomicBool::new(false)),
            request_guard: None,
            response_observer: None,
            advice_reuse: None,
            profile,
            thinking: None,
        })
    }

    /// Request an explicit context size. The caller is responsible for checking
    /// that the resident model and machine have sufficient resources.
    pub fn with_context_window(mut self, tokens: u32) -> Result<Self, InferenceError> {
        if !(1024..=MAX_CONTEXT_TOKENS).contains(&tokens) {
            return Err(InferenceError::BudgetExceeded);
        }
        self.context = Context::Explicit(tokens);
        self.advice_reuse = None;
        Ok(self)
    }

    /// Reuse the context of the single eligible resident model for each
    /// request. This is a snapshot, not a reservation against other clients.
    pub fn with_resident_context(mut self) -> Self {
        self.context = Context::Resident;
        self.advice_reuse = None;
        self
    }

    /// Bind generation to a runner preloaded and supervised by the caller.
    pub fn with_owned_runner(mut self, options: OwnedRunnerOptions) -> Self {
        self.context = Context::Owned(options);
        self
    }

    /// Retain completed advice across plans in the same supervised runner.
    pub fn set_advice_reuse(&mut self, reuse: AdviceReuse) {
        if matches!(self.context, Context::Owned(_)) && self.request_guard.is_some() {
            self.advice_reuse = Some(reuse);
        }
    }

    /// Opt-in native generation diagnostics, before completion/JSON validation.
    /// The caller must bound and protect retained data. No prompt is supplied;
    /// observation never changes validation or grants permission to act.
    pub fn set_response_observer(
        &mut self,
        mut observer: impl FnMut(&str, &Value) + Send + 'static,
    ) {
        self.set_generation_observer(move |name, native, _| observer(name, native));
    }

    /// Observe the native response and the unchanged JSON request used for it.
    pub fn set_generation_observer(
        &mut self,
        observer: impl FnMut(&str, &Value, &Value) + Send + 'static,
    ) {
        self.response_observer = Some(Box::new(observer));
    }

    /// Share an operation's cancellation without replacing its resource guard.
    pub fn with_cancel_flag(mut self, flag: Arc<AtomicBool>) -> Self {
        self.cancel_flag = flag;
        self
    }

    pub fn cancel_handle(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.cancel_flag)
    }

    fn cancelled(&self) -> bool {
        self.cancel_flag.load(Ordering::Relaxed)
    }

    fn post_json(
        &self,
        path: &str,
        body: &Value,
        timeout_ms: u64,
    ) -> Result<Value, InferenceError> {
        let payload = serde_json::to_vec(body)
            .map_err(|e| InferenceError::StructuredOutputFailed(e.to_string()))?;
        let (status, bytes) = http_request_guarded(
            self.addr,
            "POST",
            path,
            Some(&payload),
            timeout_ms,
            Some(&self.cancel_flag),
            self.request_guard.as_deref(),
        )
        .map_err(|error| {
            if self.cancelled() {
                InferenceError::Cancelled
            } else {
                InferenceError::RuntimeUnreachable(error)
            }
        })?;
        if !(200..300).contains(&status) {
            return Err(InferenceError::RuntimeUnreachable(runtime_status_error(
                status, &bytes,
            )));
        }
        serde_json::from_slice(&bytes)
            .map_err(|e| InferenceError::StructuredOutputFailed(e.to_string()))
    }

    fn post_generation(&self, body: &mut Value, timeout_ms: u64) -> Result<Value, InferenceError> {
        crate::generation_profile::preserve_completion_context(body);
        self.post_json("/api/generate", body, timeout_ms)
    }

    fn get_json(&self, path: &str, timeout_ms: u64) -> Result<Value, InferenceError> {
        let (status, bytes) = http_request_guarded(
            self.addr,
            "GET",
            path,
            None,
            timeout_ms,
            Some(&self.cancel_flag),
            self.request_guard.as_deref(),
        )
        .map_err(|error| {
            if self.cancelled() {
                InferenceError::Cancelled
            } else {
                InferenceError::RuntimeUnreachable(error)
            }
        })?;
        if !(200..300).contains(&status) {
            return Err(InferenceError::RuntimeUnreachable(runtime_status_error(
                status, &bytes,
            )));
        }
        serde_json::from_slice(&bytes)
            .map_err(|e| InferenceError::StructuredOutputFailed(e.to_string()))
    }
    fn generation_options(&self, thinking: bool, budget: u32) -> Result<Value, InferenceError> {
        let budget = self.profile.generation_budget(budget, thinking);
        let mut options = self.profile.options(thinking, budget);
        let context = match self.context {
            Context::Default => return Ok(options),
            Context::Explicit(context) => context,
            Context::Resident | Context::Owned(_) => {
                resident_context_from_ps(&self.get_json("/api/ps", 3000)?, &self.model)
                    .map_err(InferenceError::RuntimeUnreachable)?
            }
        };
        if let Context::Owned(runner) = self.context {
            runner
                .bind(&mut options, context)
                .map_err(InferenceError::RuntimeUnreachable)?;
        } else {
            options["num_ctx"] = context.into();
        }
        Ok(options)
    }

    fn generate_formatted(
        &mut self,
        schema_name: &str,
        prompt: &str,
        max_output_tokens: u32,
        format: Value,
    ) -> Result<(Value, UsageReport), InferenceError> {
        if self.cancelled() {
            return Err(InferenceError::Cancelled);
        }
        if max_output_tokens == 0 {
            return Err(InferenceError::BudgetExceeded);
        }
        let thinking = self.verify_generation_profile()?;
        let enabled = thinking != false;
        let mut body = serde_json::json!({
            "model": self.model,
            "prompt": prompt,
            "stream": false,
            "format": format,
            "think": thinking,
            "options": self.generation_options(enabled, max_output_tokens)?,
        });
        let out = self.post_generation(&mut body, self.generation_timeout())?;
        if let Some(observer) = &mut self.response_observer {
            observer(schema_name, &out, &body);
        }
        if self.cancelled() {
            return Err(InferenceError::Cancelled);
        }
        require_natural_stop(&out)?;
        let text = out
            .get("response")
            .and_then(|r| r.as_str())
            .ok_or_else(|| InferenceError::StructuredOutputFailed("no response field".into()))?;
        let parsed: Value = serde_json::from_str(text.trim()).map_err(|e| {
            InferenceError::StructuredOutputFailed(format!("model output not valid JSON: {e}"))
        })?;
        let usage = UsageReport {
            prompt_tokens: out
                .get("prompt_eval_count")
                .and_then(|v| v.as_u64())
                .unwrap_or(0),
            completion_tokens: out.get("eval_count").and_then(|v| v.as_u64()).unwrap_or(0),
            wall_time_ms: out
                .get("total_duration")
                .and_then(|v| v.as_u64())
                .map(|ns| ns / 1_000_000)
                .unwrap_or(0),
        };
        Ok((parsed, usage))
    }

    fn generation_timeout(&self) -> u64 {
        if self.profile == crate::generation_profile::GenerationProfile::Qwen38 {
            900_000
        } else {
            GENERATE_TIMEOUT_MS
        }
    }
}

impl Inference for OllamaInference {
    fn advice_token_budget(&self) -> u32 {
        if self.profile == crate::generation_profile::GenerationProfile::Qwen38 {
            8192
        } else {
            1536
        }
    }
    fn set_request_guard(&mut self, guard: Arc<dyn Fn() -> Result<(), String> + Send + Sync>) {
        self.request_guard = Some(guard);
    }
    fn probe(&mut self) -> Result<CapabilityReport, InferenceError> {
        let thinking = self.verify_generation_profile()?;
        let enabled = thinking != false;
        // 1. Runtime reachable.
        let version = self.get_json("/api/version", PROBE_TIMEOUT_MS)?;
        let _ = version
            .get("version")
            .and_then(|v| v.as_str())
            .ok_or_else(|| {
                InferenceError::StructuredOutputFailed("runtime did not report a version".into())
            })?;
        let probe_options = |thinking, budget| {
            if matches!(self.context, Context::Owned(_)) {
                self.generation_options(thinking, budget)
            } else {
                Ok(self
                    .profile
                    .options(thinking, self.profile.generation_budget(budget, thinking)))
            }
        };

        // 2. Verify strict JSON at the same effort used by normal requests.
        let structured = self.post_generation(
            &mut serde_json::json!({
                "model": self.model,
                "prompt": "Return exactly this JSON object and nothing else: {\"ok\": true}",
                "stream": false,
                "format": "json",
                "think": thinking,
                "options": probe_options(enabled, 48)?,
            }),
            GENERATION_PROBE_TIMEOUT_MS,
        )?;
        if !verified_structured_probe(&structured) {
            return Err(InferenceError::StructuredOutputFailed(
                "runtime failed the strict-JSON probe".into(),
            ));
        }
        if !enabled {
            return Err(InferenceError::ReasoningUnavailable);
        }

        // 3. Reasoning probe with an adequate budget (learned pitfall: a tiny
        // num_predict under think:true yields an empty final answer and would
        // fake "reasoning unavailable"). A correct final answer alone does not
        // establish that thinking controls worked. Require completed, separately
        // observable thinking or a complete inline block plus the final answer.
        // This is a capability probe, not a model intelligence benchmark.
        let reasoning = self.post_generation(
            &mut serde_json::json!({
                "model": self.model,
                "prompt": "Compute 17 * 23. Think briefly. Put only the final integer in your final answer.",
                "stream": false,
                "think": thinking,
                "options": probe_options(true, 2048)?,
            }),
            GENERATION_PROBE_TIMEOUT_MS,
        )?;
        if !verified_reasoning_probe(&reasoning) {
            return Err(InferenceError::ReasoningUnavailable);
        }

        // 4. Report the resident instance, not a model's theoretical maximum.
        let ps = self.get_json("/api/ps", PROBE_TIMEOUT_MS)?;
        let served = ps
            .get("models")
            .and_then(|m| m.as_array())
            .and_then(|models| {
                models.iter().find(|m| {
                    m.get("name")
                        .and_then(|n| n.as_str())
                        .is_some_and(|n| n == self.model)
                })
            });
        let (gpu_bytes, cpu_bytes) = resident_memory(served);
        let quantization = match served {
            Some(m) => m
                .pointer("/details/quantization_level")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown")
                .to_string(),
            None => "unknown".to_string(),
        };
        let context = served.and_then(|m| m.get("context_length").and_then(Value::as_u64));

        Ok(CapabilityReport {
            backend: "ollama".into(),
            model_name: self.model.clone(),
            quantization,
            context_window_tokens: context.unwrap_or(0).min(u32::MAX as u64) as u32,
            supports_reasoning: true,
            supports_structured_output: true,
            cpu_offload_bytes: cpu_bytes,
            gpu_reserved_bytes: gpu_bytes,
        })
    }

    fn generate_structured(
        &mut self,
        schema_name: &str,
        prompt: &str,
        max_output_tokens: u32,
    ) -> Result<(Value, UsageReport), InferenceError> {
        let format: Value = match KNOWN_SCHEMAS.iter().find(|(n, _)| *n == schema_name) {
            Some((_, schema_json)) => serde_json::from_str(schema_json)
                .map_err(|e| InferenceError::StructuredOutputFailed(e.to_string()))?,
            None => Value::String("json".into()),
        };
        self.generate_formatted(schema_name, prompt, max_output_tokens, format)
    }

    fn generate_structured_with_schema(
        &mut self,
        schema_name: &str,
        prompt: &str,
        max_output_tokens: u32,
        schema: &Value,
    ) -> Result<(Value, UsageReport), InferenceError> {
        if schema["type"] != "object" || schema.to_string().len() > 16 * 1024 {
            return Err(InferenceError::BudgetExceeded);
        }
        self.generate_formatted(schema_name, prompt, max_output_tokens, schema.clone())
    }

    fn generate_advice(
        &mut self,
        purpose: &str,
        prompt: &str,
        max_output_tokens: u32,
    ) -> Result<Option<(String, UsageReport)>, InferenceError> {
        if self.cancelled() {
            return Err(InferenceError::Cancelled);
        }
        let limit = if self.profile == crate::generation_profile::GenerationProfile::Qwen38 {
            8192
        } else {
            2048
        };
        if !(768..=limit).contains(&max_output_tokens) || prompt.len() > 8000 {
            return Err(InferenceError::BudgetExceeded);
        }
        let thinking = self.verify_generation_profile()?;
        let enabled = thinking != false;
        let mut body = serde_json::json!({"model":self.model,"prompt":prompt,
            "stream":false,"think":thinking,
            "options":self.generation_options(enabled,max_output_tokens)?});
        crate::generation_profile::preserve_completion_context(&mut body);
        if let Some(reuse) = &self.advice_reuse {
            if let Some(guard) = &self.request_guard {
                guard().map_err(InferenceError::RuntimeUnreachable)?;
            }
            if self.cancelled() {
                return Err(InferenceError::Cancelled);
            }
            if let Some(text) = reuse.get(self.addr, purpose, &body) {
                return Ok(Some((
                    text,
                    UsageReport {
                        prompt_tokens: 0,
                        completion_tokens: 0,
                        wall_time_ms: 0,
                    },
                )));
            }
        }
        let out = self.post_json("/api/generate", &body, self.generation_timeout())?;
        if let Some(observer) = &mut self.response_observer {
            observer(purpose, &out, &body);
        }
        if self.cancelled() {
            return Err(InferenceError::Cancelled);
        }
        require_natural_stop(&out)?;
        // Never substitute the thinking field for a missing final response,
        // or truncate an assessment into apparently complete advice.
        let text = out
            .get("response")
            .and_then(Value::as_str)
            .filter(|text| !text.trim().is_empty())
            .ok_or_else(|| InferenceError::StructuredOutputFailed("no final assessment".into()))?;
        if text.len() > 2048 {
            return Err(InferenceError::BudgetExceeded);
        }
        if let Some(reuse) = &self.advice_reuse {
            if let Ok(mut state) = reuse.0.lock() {
                state.entry = Some(CompletedAdvice {
                    addr: self.addr,
                    purpose: purpose.to_owned(),
                    request: body,
                    text: text.to_owned(),
                });
            }
        }
        Ok(Some((
            text.to_owned(),
            UsageReport {
                prompt_tokens: out
                    .get("prompt_eval_count")
                    .and_then(Value::as_u64)
                    .unwrap_or(0),
                completion_tokens: out.get("eval_count").and_then(Value::as_u64).unwrap_or(0),
                wall_time_ms: out
                    .get("total_duration")
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
                    / 1_000_000,
            },
        )))
    }

    fn cancel(&mut self) -> Result<(), InferenceError> {
        self.cancel_flag.store(true, Ordering::Relaxed);
        Ok(())
    }
}

/// Preserve a bounded diagnostic from a failed loopback runtime call.
pub fn runtime_status_error(status: u16, body: &[u8]) -> String {
    let message = format!("local runtime returned HTTP {status}");
    if body.len() > 4096 {
        return message;
    }
    let Ok(value) = serde_json::from_slice::<Value>(body) else {
        return message;
    };
    let Some(error) = value["error"].as_str() else {
        return message;
    };
    let detail: String = error
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(180)
        .collect();
    let detail = detail.trim();
    if detail.is_empty() {
        return message;
    }
    format!("{message} ({detail})")
}

/// Query the local runtime immediately before generation. Refuse missing,
/// ambiguous, over-budget, or contextless resident models.
pub fn resident_context(addr: SocketAddr, model: &str) -> Result<u32, String> {
    if addr.ip() != std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST) {
        return Err("runtime must use literal IPv4 loopback".into());
    }
    let (status, bytes) = http_request(addr, "GET", "/api/ps", None, 3000)?;
    if status != 200 {
        return Err(runtime_status_error(status, &bytes));
    }
    let value: Value =
        serde_json::from_slice(&bytes).map_err(|_| "invalid resident model response")?;
    resident_context_from_ps(&value, model)
}

/// Validate the runtime's reported allocation; this is not a memory reservation.
pub fn bounded_resident_allocation(model: &Value) -> Result<(u64, u64), String> {
    const GIB: u64 = 1024 * 1024 * 1024;
    let size = model["size"]
        .as_u64()
        .filter(|size| *size > 0)
        .ok_or("resident model size unavailable")?;
    let gpu = model["size_vram"]
        .as_u64()
        .filter(|gpu| *gpu > 0 && *gpu <= size)
        .ok_or("resident GPU allocation unavailable")?;
    let cpu = size - gpu;
    let profile = crate::generation_profile::GenerationProfile::for_model(
        model["name"].as_str().unwrap_or_default(),
    );
    if gpu > 16 * GIB || cpu > profile.max_cpu_offload_bytes() {
        return Err("resident model allocation exceeds the GPU or system memory budget".into());
    }
    Ok((gpu, cpu))
}

fn resident_context_from_ps(value: &Value, model: &str) -> Result<u32, String> {
    let models = value["models"]
        .as_array()
        .ok_or("resident model list unavailable")?;
    if models.len() != 1 || models[0]["name"].as_str() != Some(model) {
        return Err("eligible resident model changed".into());
    }
    bounded_resident_allocation(&models[0])?;
    let context = models[0]["context_length"]
        .as_u64()
        .filter(|n| (1024..=u64::from(MAX_CONTEXT_TOKENS)).contains(n))
        .ok_or("resident context unavailable or outside supported bounds")?;
    Ok(context as u32)
}

fn resident_memory(model: Option<&Value>) -> (Option<u64>, Option<u64>) {
    let Some(model) = model else {
        return (None, None);
    };
    let gpu = model.get("size_vram").and_then(Value::as_u64);
    let size = model.get("size").and_then(Value::as_u64);
    match (size, gpu) {
        (Some(total), Some(gpu)) if total > 0 && gpu <= total => (Some(gpu), Some(total - gpu)),
        _ => (None, None),
    }
}

fn require_natural_stop(out: &Value) -> Result<(), InferenceError> {
    if out.get("done").and_then(Value::as_bool) != Some(true)
        || out.get("done_reason").and_then(Value::as_str) != Some("stop")
    {
        return Err(InferenceError::StructuredOutputFailed(
            "generation did not finish with a natural stop".into(),
        ));
    }
    Ok(())
}

fn verified_structured_probe(out: &Value) -> bool {
    require_natural_stop(out).is_ok()
        && out["response"].as_str().is_some_and(|text| {
            serde_json::from_str::<Value>(text.trim())
                .is_ok_and(|value| value == serde_json::json!({"ok": true}))
        })
}

fn verified_reasoning_probe(out: &Value) -> bool {
    if require_natural_stop(out).is_err() {
        return false;
    }
    let Some(response) = out["response"].as_str() else {
        return false;
    };
    let (observed, answer) = if let Some(inline) = response.trim().strip_prefix("<think>") {
        let Some((thinking, answer)) = inline.split_once("</think>") else {
            return false;
        };
        (
            !thinking.trim().is_empty() && !thinking.contains("<think>"),
            answer,
        )
    } else {
        (
            out["thinking"]
                .as_str()
                .is_some_and(|text| !text.trim().is_empty()),
            response,
        )
    };
    observed && answer.trim() == "391"
}

/* ------------------------------ origin guard ------------------------------- */

fn parse_loopback_origin(origin: &str) -> Result<SocketAddr, InferenceError> {
    let rest = origin
        .strip_prefix("http://")
        .ok_or(InferenceError::NonLocalRuntime)?;
    let (host, port) = rest
        .rsplit_once(':')
        .ok_or(InferenceError::NonLocalRuntime)?;
    if host != "127.0.0.1" || rest.contains('/') {
        return Err(InferenceError::NonLocalRuntime);
    }
    let port: u16 = port.parse().map_err(|_| InferenceError::NonLocalRuntime)?;
    if port == 0 {
        return Err(InferenceError::NonLocalRuntime);
    }
    Ok(SocketAddr::from(([127, 0, 0, 1], port)))
}

/* --------------------------- minimal HTTP/1.1 ------------------------------- */

/// Blocking HTTP/1.1 over a fresh loopback connection. Supports
/// Content-Length and chunked responses. std-only by design: the inference
/// runtime is loopback, so no TLS stack is pulled into the supply chain.
pub fn http_request(
    addr: SocketAddr,
    method: &str,
    path: &str,
    body: Option<&[u8]>,
    timeout_ms: u64,
) -> Result<(u16, Vec<u8>), String> {
    http_request_guarded(addr, method, path, body, timeout_ms, None, None)
}

/// Issue a request while periodically rechecking a caller-supplied guard.
/// A failed guard closes this connection; it does not unload the runtime model.
pub fn http_request_with_guard(
    addr: SocketAddr,
    method: &str,
    path: &str,
    body: Option<&[u8]>,
    timeout_ms: u64,
    guard: &(dyn Fn() -> Result<(), String> + Send + Sync),
) -> Result<(u16, Vec<u8>), String> {
    http_request_guarded(addr, method, path, body, timeout_ms, None, Some(guard))
}

fn write_guarded(
    stream: &mut impl Write,
    mut bytes: &[u8],
    timeout: Duration,
    check: &impl Fn() -> Result<(), String>,
) -> Result<(), String> {
    let mut last_progress = Instant::now();
    while !bytes.is_empty() {
        check()?;
        match stream.write(bytes) {
            Ok(0) => return Err("write: connection closed".into()),
            Ok(n) => {
                bytes = &bytes[n..];
                last_progress = Instant::now();
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                if last_progress.elapsed() >= timeout {
                    return Err("timeout writing to runtime".into());
                }
            }
            Err(e) => return Err(format!("write: {e}")),
        }
    }
    Ok(())
}

fn http_request_guarded(
    addr: SocketAddr,
    method: &str,
    path: &str,
    body: Option<&[u8]>,
    timeout_ms: u64,
    cancel: Option<&AtomicBool>,
    guard: Option<&(dyn Fn() -> Result<(), String> + Send + Sync)>,
) -> Result<(u16, Vec<u8>), String> {
    let timeout = Duration::from_millis(timeout_ms);
    let started = Instant::now();
    let check = || -> Result<(), String> {
        if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return Err("request cancelled".into());
        }
        if let Some(guard) = guard {
            guard()?;
        }
        if started.elapsed() >= timeout {
            return Err("local runtime request deadline exceeded".into());
        }
        Ok(())
    };
    check()?;
    let mut stream = TcpStream::connect_timeout(&addr, timeout.min(Duration::from_secs(10)))
        .map_err(|e| format!("connect {addr}: {e}"))?;
    stream
        .set_read_timeout(Some(timeout.min(Duration::from_millis(500))))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(timeout.min(Duration::from_millis(500))))
        .map_err(|e| e.to_string())?;

    let body_bytes = body.unwrap_or(&[]);
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body_bytes.len()
    );
    write_guarded(&mut stream, head.as_bytes(), timeout, &check)?;
    write_guarded(&mut stream, body_bytes, timeout, &check)?;

    let mut raw = Vec::with_capacity(8 * 1024);
    const MAX_RESPONSE_BYTES: usize = 8 * 1024 * 1024;
    let mut buf = [0u8; 16 * 1024];
    loop {
        check()?;
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                raw.extend_from_slice(&buf[..n]);
                if raw.len() > MAX_RESPONSE_BYTES {
                    return Err("runtime response exceeds the 8 MiB limit".into());
                }
                if let Some(split) = find_headers_end(&raw) {
                    let headers = String::from_utf8_lossy(&raw[..split]).to_ascii_lowercase();
                    if headers.contains("transfer-encoding: chunked") {
                        // chunked: stop when the terminating chunk is present
                        if body_complete_chunked(&raw[split + 4..]) {
                            break;
                        }
                    } else if let Some(len) = content_length(&headers) {
                        if raw.len().saturating_sub(split + 4) >= len {
                            break;
                        }
                    }
                }
            }
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut => {}
            Err(e) => return Err(format!("read: {e}")),
        }
    }
    // Pressure or cancellation can arise while the final read is blocked.
    // Recheck before accepting a complete response, including short responses
    // that arrive between two periodic checks.
    check()?;
    let split = find_headers_end(&raw).ok_or("malformed HTTP response")?;
    let status: u16 = String::from_utf8_lossy(&raw[..split])
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse().ok())
        .ok_or("malformed status line")?;
    let headers = String::from_utf8_lossy(&raw[..split]).to_ascii_lowercase();
    let body_raw = &raw[split + 4..];
    let bytes = if headers.contains("transfer-encoding: chunked") {
        decode_chunked(body_raw).ok_or("invalid chunked body")?
    } else {
        match content_length(&headers) {
            Some(len) if body_raw.len() >= len => body_raw[..len].to_vec(),
            Some(_) => return Err("incomplete content-length body".into()),
            None => body_raw.to_vec(),
        }
    };
    Ok((status, bytes))
}

fn find_headers_end(raw: &[u8]) -> Option<usize> {
    raw.windows(4).position(|w| w == b"\r\n\r\n")
}

fn content_length(headers: &str) -> Option<usize> {
    for line in headers.lines() {
        if let Some(v) = line.strip_prefix("content-length:") {
            return v.trim().parse().ok();
        }
    }
    None
}

fn body_complete_chunked(body: &[u8]) -> bool {
    decode_chunked(body).is_some()
}

/// Decodes a chunked body; returns None while incomplete/corrupt.
fn decode_chunked(body: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut pos = 0;
    loop {
        let line_end = body
            .get(pos..)?
            .windows(2)
            .position(|w| w == b"\r\n")?
            .checked_add(pos)?;
        let size_str = std::str::from_utf8(&body[pos..line_end]).ok()?;
        let size = usize::from_str_radix(size_str.trim().split(';').next()?, 16).ok()?;
        pos = line_end + 2;
        if size == 0 {
            let remainder = body.get(pos..)?;
            return (remainder.starts_with(b"\r\n")
                || remainder.windows(4).any(|w| w == b"\r\n\r\n"))
            .then_some(out);
        }
        let end = pos.checked_add(size)?;
        let next = end.checked_add(2)?;
        if body.get(end..next)? != b"\r\n" {
            return None;
        }
        out.extend_from_slice(body.get(pos..end)?);
        pos = next;
    }
}

/* -------------------------------- tests ------------------------------------ */

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_status_retains_bounded_native_error() {
        let detail = serde_json::json!({"error":"Runner allocation failed\nRetry later"});
        assert_eq!(
            runtime_status_error(500, &serde_json::to_vec(&detail).unwrap()),
            "local runtime returned HTTP 500 (Runner allocation failed Retry later)"
        );
        assert_eq!(
            runtime_status_error(502, b"not JSON"),
            "local runtime returned HTTP 502"
        );
        assert_eq!(
            runtime_status_error(503, &[b'x'; 4097]),
            "local runtime returned HTTP 503"
        );
    }

    #[test]
    fn default_qwen_offload_is_bounded_and_does_not_expand_other_model_budgets() {
        let gib = 1024u64.pow(3);
        let mut model = serde_json::json!({"name":crate::generation_profile::DEFAULT_MODEL,"size":14*gib,"size_vram":10*gib});
        assert_eq!(
            bounded_resident_allocation(&model).unwrap(),
            (10 * gib, 4 * gib)
        );
        model["size_vram"] = (8 * gib).into();
        assert_eq!(
            bounded_resident_allocation(&model).unwrap(),
            (8 * gib, 6 * gib)
        );
        model["size_vram"] = (8 * gib - 1).into();
        assert!(bounded_resident_allocation(&model).is_err());
        model["size_vram"] = (10 * gib).into();
        model["name"] = "future:local".into();
        assert!(bounded_resident_allocation(&model).is_err());
        model["name"] = crate::generation_profile::DEFAULT_MODEL.into();
        model["size_vram"] = 0.into();
        assert!(bounded_resident_allocation(&model).is_err());
    }

    #[test]
    fn capability_probes_require_completed_expected_outputs() {
        let good = serde_json::json!({"done":true,"done_reason":"stop","response":"{\"ok\":true}"});
        assert!(verified_structured_probe(&good));
        for response in [
            "{}",
            "{\"ok\":false}",
            "{\"ok\":true,\"extra\":1}",
            "not json",
        ] {
            let mut bad = good.clone();
            bad["response"] = response.into();
            assert!(!verified_structured_probe(&bad));
        }
        for (key, value) in [
            ("done", Value::Bool(false)),
            ("done_reason", "length".into()),
        ] {
            let mut bad = good.clone();
            bad[key] = value;
            assert!(!verified_structured_probe(&bad));
        }
    }

    #[test]
    fn capability_probe_does_not_mistake_an_answer_for_enabled_thinking() {
        let good = serde_json::json!({"done":true,"done_reason":"stop","thinking":"Arithmetic checked.","response":"391"});
        assert!(verified_reasoning_probe(&good));
        for thinking in [Value::Null, "".into(), " \n\t".into(), Value::Bool(true)] {
            let mut bad = good.clone();
            bad["thinking"] = thinking;
            assert!(!verified_reasoning_probe(&bad));
        }
        for response in [
            "2391",
            "3910",
            "391 is incorrect; use 388",
            "",
            "391\nunfinished",
        ] {
            let mut bad = good.clone();
            bad["response"] = response.into();
            assert!(!verified_reasoning_probe(&bad));
        }
        let mut bad = good.clone();
        bad["done_reason"] = "length".into();
        assert!(!verified_reasoning_probe(&bad));
        bad["done_reason"] = "stop".into();
        bad["done"] = false.into();
        assert!(!verified_reasoning_probe(&bad));
    }

    #[test]
    fn capability_probe_requires_complete_inline_thinking_and_a_separate_answer() {
        for response in [
            "<think>Arithmetic checked.</think>391",
            " <think>Checked.</think>\n391\n",
        ] {
            assert!(verified_reasoning_probe(
                &serde_json::json!({"done":true,"done_reason":"stop","response":response})
            ));
        }
        for response in [
            "<think>391",
            "<think></think>391",
            "<think> \n </think>391",
            "<think>391</think>388",
            "<think><think>Checked.</think>391",
            "<think>Checked.</think><think>More</think>391",
        ] {
            assert!(
                !verified_reasoning_probe(
                    &serde_json::json!({"done":true,"done_reason":"stop","response":response})
                ),
                "{response}"
            );
        }
    }

    #[test]
    fn capability_probe_qualifies_the_native_protocol_and_refuses_answer_only() {
        for mode in ["separate_thinking", "answer_only", "wrong_json"] {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let addr = listener.local_addr().unwrap();
            let server = std::thread::spawn(move || {
                advertise_thinking(
                    &listener,
                    serde_json::json!([false, "medium", "xhigh", "max"]),
                );
                let requests = match mode {
                    "wrong_json" => 2,
                    "answer_only" => 3,
                    _ => 4,
                };
                for step in 0..requests {
                    let deadline = Instant::now() + Duration::from_secs(3);
                    let mut stream = loop {
                        match listener.accept() {
                            Ok((stream, _)) => break stream,
                            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                                assert!(Instant::now() < deadline, "missing probe request");
                                std::thread::sleep(Duration::from_millis(5));
                            }
                            Err(error) => panic!("probe fixture accept failed: {error}"),
                        }
                    };
                    let raw = read_fixture_request(&mut stream);
                    let response = match step {
                        0 => serde_json::json!({"version":"fictional"}),
                        1 | 2 => {
                            let end = find_headers_end(&raw).unwrap();
                            let request: Value = serde_json::from_slice(&raw[end + 4..]).unwrap();
                            assert_eq!(request["think"], "max");
                            assert_eq!(request["truncate"], false);
                            assert_eq!(request["shift"], false);
                            if step == 1 {
                                assert_eq!(request["format"], "json");
                                serde_json::json!({"done":true,"done_reason":"stop","response":if mode == "wrong_json" {"{}"} else {"{\"ok\":true}"}})
                            } else {
                                assert!(request.get("format").is_none());
                                assert!(request["options"]["num_predict"].as_u64().unwrap() >= 2048);
                                let mut response = serde_json::json!({"done":true,"done_reason":"stop","response":"391"});
                                if mode == "separate_thinking" {
                                    response["thinking"] = "Arithmetic checked.".into();
                                }
                                response
                            }
                        }
                        _ => serde_json::json!({"models":[{"name":"local","size":1000,"size_vram":1000,"context_length":4096}]}),
                    }.to_string();
                    write!(
                        stream,
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        response.len(),
                        response
                    )
                    .unwrap();
                }
            });
            let mut inference = OllamaInference::new(&format!("http://{addr}"), "local").unwrap();
            let result = inference.probe();
            server.join().unwrap();
            match mode {
                "separate_thinking" => assert!(result.unwrap().supports_reasoning),
                "answer_only" => assert_eq!(result, Err(InferenceError::ReasoningUnavailable)),
                _ => assert!(matches!(
                    result,
                    Err(InferenceError::StructuredOutputFailed(_))
                )),
            }
        }
    }

    fn read_fixture_request(stream: &mut TcpStream) -> Vec<u8> {
        stream
            .set_read_timeout(Some(Duration::from_millis(100)))
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut request = Vec::new();
        let mut buffer = [0u8; 2048];
        loop {
            assert!(Instant::now() < deadline, "incomplete fixture request");
            match stream.read(&mut buffer) {
                Ok(0) => panic!("truncated fixture request"),
                Ok(n) => request.extend_from_slice(&buffer[..n]),
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    continue
                }
                Err(error) => panic!("fixture request failed: {error}"),
            }
            assert!(request.len() <= 16 * 1024, "fixture request exceeds budget");
            if let Some(end) = find_headers_end(&request) {
                let headers = std::str::from_utf8(&request[..end])
                    .unwrap()
                    .to_ascii_lowercase();
                assert!(!headers.contains("transfer-encoding:"));
                let length = content_length(&headers).expect("fixture Content-Length");
                assert!(length <= 8192, "fixture body exceeds budget");
                if request.len() >= end + 4 + length {
                    return request;
                }
            }
        }
    }

    #[test]
    fn fixture_reader_waits_for_fragmented_headers_and_body() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let request = read_fixture_request(&mut stream);
            tx.send(request).unwrap();
        });
        let mut client = TcpStream::connect(addr).unwrap();
        client.write_all(b"PO").unwrap();
        assert!(rx.recv_timeout(Duration::from_millis(30)).is_err());
        client
            .write_all(b"ST /fictional HTTP/1.1\r\nContent-Length: 7\r\n\r\nfix")
            .unwrap();
        assert!(rx.recv_timeout(Duration::from_millis(30)).is_err());
        client.write_all(b"ture").unwrap();
        assert!(rx
            .recv_timeout(Duration::from_secs(3))
            .unwrap()
            .ends_with(b"fixture"));
        server.join().unwrap();
    }

    #[test]
    fn pressure_interrupts_a_partially_written_request() {
        struct SlowWriter(usize);
        impl Write for SlowWriter {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0 += 1;
                if self.0 == 1 {
                    Ok(bytes.len().min(2))
                } else {
                    Err(std::io::ErrorKind::TimedOut.into())
                }
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let checks = std::cell::Cell::new(0);
        let check = || {
            checks.set(checks.get() + 1);
            if checks.get() >= 3 {
                Err("memory pressure".into())
            } else {
                Ok(())
            }
        };
        let mut writer = SlowWriter(0);
        assert_eq!(
            write_guarded(&mut writer, b"abcdef", Duration::from_secs(10), &check).unwrap_err(),
            "memory pressure"
        );
        assert_eq!(writer.0, 2);
    }

    #[test]
    fn guard_is_rechecked_when_final_response_arrives() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let pressured = Arc::new(AtomicBool::new(false));
        let server_pressure = pressured.clone();
        let (ready, wait) = std::sync::mpsc::channel();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            // Closing a socket with an unread request can reset it on Windows,
            // preventing the client from reaching its final-response guard.
            read_fixture_request(&mut stream);
            wait.recv_timeout(Duration::from_secs(3)).unwrap();
            server_pressure.store(true, Ordering::Relaxed);
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}")
                .unwrap();
        });
        let checks = std::sync::atomic::AtomicUsize::new(0);
        let guard = || {
            // The third check precedes the response read (no request body).
            if checks.fetch_add(1, Ordering::Relaxed) == 2 {
                ready.send(()).unwrap();
                return Ok(());
            }
            if pressured.load(Ordering::Relaxed) {
                Err("memory pressure".to_owned())
            } else {
                Ok(())
            }
        };
        assert_eq!(
            http_request_with_guard(addr, "GET", "/", None, 3000, &guard).unwrap_err(),
            "memory pressure"
        );
        server.join().unwrap();
    }

    #[test]
    fn in_flight_guard_closes_only_its_request() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut bytes = [0u8; 2048];
            assert!(stream.read(&mut bytes).unwrap() > 0);
            tx.send(()).unwrap();
            loop {
                match stream.read(&mut bytes) {
                    Ok(0) => break,
                    Ok(_) => continue,
                    Err(error) => panic!("request did not close: {error}"),
                }
            }
        });
        let pressured = Arc::new(AtomicBool::new(false));
        let flag = pressured.clone();
        let client = std::thread::spawn(move || {
            let guard = || {
                if flag.load(Ordering::Relaxed) {
                    Err("memory pressure".to_owned())
                } else {
                    Ok(())
                }
            };
            http_request_with_guard(addr, "POST", "/api/generate", Some(b"{}"), 5000, &guard)
        });
        rx.recv_timeout(Duration::from_secs(3)).unwrap();
        pressured.store(true, Ordering::Relaxed);
        assert_eq!(client.join().unwrap().unwrap_err(), "memory pressure");
        server.join().unwrap();
    }

    fn accept_fixture(listener: &std::net::TcpListener) -> TcpStream {
        listener.set_nonblocking(true).unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            match listener.accept() {
                Ok((stream, _)) => return stream,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(Instant::now() < deadline, "Fixture never connected");
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(e) => panic!("Fixture accept: {e}"),
            }
        }
    }

    fn advertise_thinking(listener: &std::net::TcpListener, values: Value) {
        let mut stream = accept_fixture(listener);
        assert!(read_fixture_request(&mut stream).starts_with(b"POST /api/show "));
        let body = serde_json::json!({"thinking":{"values":values}}).to_string();
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
    }

    #[test]
    fn resident_context_read_honors_cancel_and_closes_without_generation() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let cancelled = Arc::new(AtomicBool::new(false));
        let (started, ready) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            let server = scope.spawn(|| {
                advertise_thinking(&listener, serde_json::json!([false]));
                let mut stream = accept_fixture(&listener);
                assert!(read_fixture_request(&mut stream).starts_with(b"GET /api/ps "));
                started.send(()).unwrap();
                let end = Instant::now() + Duration::from_secs(3);
                let mut byte = [0];
                loop {
                    assert!(Instant::now() < end, "Context client did not close");
                    match stream.read(&mut byte) {
                        Ok(0) => break,
                        Ok(_) => panic!("Unexpected context request data"),
                        Err(e)
                            if matches!(
                                e.kind(),
                                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                            ) => {}
                        Err(e)
                            if matches!(
                                e.kind(),
                                std::io::ErrorKind::ConnectionReset
                                    | std::io::ErrorKind::ConnectionAborted
                            ) =>
                        {
                            break
                        }
                        Err(e) => panic!("Context read: {e}"),
                    }
                }
            });
            let flag = cancelled.clone();
            let client = scope.spawn(move || {
                OllamaInference::new(&origin, "fictional")
                    .unwrap()
                    .with_resident_context()
                    .with_cancel_flag(flag)
                    .generate_structured("fixture", "Return a fictional result", 32)
            });
            ready.recv_timeout(Duration::from_secs(2)).unwrap();
            let started = Instant::now();
            cancelled.store(true, Ordering::Release);
            assert!(matches!(
                client.join().unwrap(),
                Err(InferenceError::Cancelled)
            ));
            assert!(started.elapsed() < Duration::from_secs(2));
            server.join().unwrap();
        });
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock,
            "A generation request followed cancelled context observation"
        );
    }

    #[test]
    fn trickling_runtime_response_cannot_extend_total_deadline() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        std::thread::scope(|scope| {
            let server = scope.spawn(|| {
                let mut stream = accept_fixture(&listener);
                read_fixture_request(&mut stream);
                stream
                    .set_write_timeout(Some(Duration::from_millis(100)))
                    .unwrap();
                stream
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4096\r\n\r\n")
                    .unwrap();
                let end = Instant::now() + Duration::from_secs(1);
                while Instant::now() < end {
                    if stream.write_all(b" ").is_err() {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
            });
            let started = Instant::now();
            let error = http_request(address, "GET", "/api/ps", None, 100).unwrap_err();
            assert!(error.contains("deadline"), "{error}");
            assert!(started.elapsed() < Duration::from_secs(1));
            server.join().unwrap();
        });
    }

    #[test]
    fn cancelled_request_never_connects() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let flag = AtomicBool::new(true);
        let shared = Arc::new(AtomicBool::new(true));
        let mut model = OllamaInference::new(
            &format!("http://{}", listener.local_addr().unwrap()),
            "fixture",
        )
        .unwrap()
        .with_cancel_flag(shared);
        assert!(matches!(
            model.generate_structured("fixture", "fixture", 10),
            Err(InferenceError::Cancelled)
        ));
        assert_eq!(
            http_request_guarded(
                listener.local_addr().unwrap(),
                "GET",
                "/",
                None,
                1000,
                Some(&flag),
                None
            )
            .unwrap_err(),
            "request cancelled"
        );
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }

    #[test]
    #[ignore = "requires a preloaded local qwen3.5:9b model and resource preflight"]
    fn live_disconnect_guard_then_make_another_request() {
        use std::sync::atomic::AtomicUsize;
        let addr = "127.0.0.1:11434".parse().unwrap();
        assert_eq!(resident_context(addr, "qwen3.5:9b").unwrap(), 4096);
        let checks = Arc::new(AtomicUsize::new(0));
        let pressured = Arc::new(AtomicBool::new(false));
        let checks_for_guard = checks.clone();
        let pressure_for_guard = pressured.clone();
        let mut model = OllamaInference::new("http://127.0.0.1:11434", "qwen3.5:9b")
            .unwrap()
            .with_context_window(4096)
            .unwrap();
        model.set_request_guard(Arc::new(move || {
            checks_for_guard.fetch_add(1, Ordering::Relaxed);
            if pressure_for_guard.load(Ordering::Relaxed) {
                Err("simulated pressure".into())
            } else {
                Ok(())
            }
        }));
        let worker = std::thread::spawn(move || {
            model.generate_structured(
                "test",
                "Return JSON with an array of 300 distinct short fictional planet names.",
                1600,
            )
        });
        let deadline = Instant::now() + Duration::from_secs(10);
        while checks.load(Ordering::Relaxed) < 2 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(
            checks.load(Ordering::Relaxed) >= 2,
            "request did not enter read loop"
        );
        std::thread::sleep(Duration::from_millis(700));
        let started = Instant::now();
        pressured.store(true, Ordering::Relaxed);
        let result = worker.join().unwrap();
        assert!(
            matches!(result, Err(InferenceError::RuntimeUnreachable(ref e)) if e == "simulated pressure")
        );
        println!(
            "Fictional request disconnected after simulated pressure in {:?}",
            started.elapsed()
        );
        let mut followup = OllamaInference::new("http://127.0.0.1:11434", "qwen3.5:9b")
            .unwrap()
            .with_context_window(4096)
            .unwrap();
        let started = Instant::now();
        let (value, _) = followup
            .generate_structured("test", "Return exactly this JSON: {\"ok\":true}", 32)
            .unwrap();
        assert_eq!(value["ok"], true);
        println!("Independent follow-up completed in {:?}", started.elapsed());
    }

    #[test]
    fn resident_context_requires_a_single_matching_gpu_model() {
        let valid = serde_json::json!({"models":[{"name":"local","size":1000,"size_vram":1000,"context_length":4096}]});
        assert_eq!(resident_context_from_ps(&valid, "local").unwrap(), 4096);
        let at_limit = serde_json::json!({"models":[{"name":"local","size":16u64*1024*1024*1024,"size_vram":16u64*1024*1024*1024,"context_length":4096}]});
        assert_eq!(resident_context_from_ps(&at_limit, "local").unwrap(), 4096);
        let partial = serde_json::json!({"models":[{"name":"local","size":18u64*1024*1024*1024,"size_vram":16u64*1024*1024*1024,"context_length":4096}]});
        assert_eq!(resident_context_from_ps(&partial, "local").unwrap(), 4096);
        for invalid in [
            serde_json::json!({"models":[]}),
            serde_json::json!({"models":[{"name":"other","size":1000,"size_vram":1000,"context_length":4096}]}),
            serde_json::json!({"models":[{"name":"local","size":3u64*1024*1024*1024+1,"size_vram":1024u64*1024*1024,"context_length":4096}]}),
            serde_json::json!({"models":[{"name":"local","size":1000,"size_vram":0,"context_length":4096}]}),
            serde_json::json!({"models":[{"name":"local","size":1000,"size_vram":1000}]}),
            serde_json::json!({"models":[{"name":"local","size":1000,"size_vram":1000,"context_length":4096},{"name":"other"}]}),
            serde_json::json!({"models":[{"name":"local","size":16u64*1024*1024*1024+1,"size_vram":16u64*1024*1024*1024+1,"context_length":4096}]}),
        ] {
            assert!(resident_context_from_ps(&invalid, "local").is_err());
        }
    }

    #[test]
    fn resident_generation_reuses_reported_context() {
        use std::io::{BufRead, BufReader};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            advertise_thinking(&listener, serde_json::json!([false]));
            for step in 0..2 {
                let mut stream = accept_fixture(&listener);
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                assert!(line.contains(if step == 0 {
                    "/api/ps"
                } else {
                    "/api/generate"
                }));
                let mut length = 0;
                loop {
                    line.clear();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" {
                        break;
                    }
                    if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        length = value.trim().parse().unwrap();
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                let response = if step == 0 {
                    serde_json::json!({"models":[{"name":"local","size":1000,"size_vram":1000,"context_length":MAX_CONTEXT_TOKENS}]})
                } else {
                    let body: Value = serde_json::from_slice(&body).unwrap();
                    assert_eq!(body["options"]["num_ctx"], MAX_CONTEXT_TOKENS);
                    for option in ["num_batch", "num_thread", "num_gpu"] {
                        assert!(body["options"].get(option).is_none());
                    }
                    serde_json::json!({"done":true,"done_reason":"stop","response":"{\"ok\":true}"})
                }.to_string();
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    response.len(),
                    response
                )
                .unwrap();
            }
        });
        let mut model = OllamaInference::new(&format!("http://{addr}"), "local")
            .unwrap()
            .with_resident_context();
        assert_eq!(
            model
                .generate_structured("fixture", "fictional", 100)
                .unwrap()
                .0["ok"],
            true
        );
        server.join().unwrap();
    }

    #[test]
    fn owned_generation_keeps_runner_settings_and_refuses_changed_context() {
        use crate::generation_profile::GenerationProfile;
        let runner = OwnedRunnerOptions::for_profile(GenerationProfile::Generic);
        let preload = serde_json::json!(runner);
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            advertise_thinking(&listener, serde_json::json!([false, "high", "max"]));
            for (index, context) in [4096, 4096, 4096, 4096, 8192].into_iter().enumerate() {
                let mut lookup = accept_fixture(&listener);
                assert!(read_fixture_request(&mut lookup).starts_with(b"GET /api/ps "));
                let reply = serde_json::json!({"models":[{"name":"local","size":1000,"size_vram":1000,"context_length":context}]}).to_string();
                write!(
                    lookup,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                    reply.len()
                )
                .unwrap();
                if index == 2 {
                    continue;
                }
                if index == 4 {
                    break;
                }
                let mut generation = accept_fixture(&listener);
                let request = read_fixture_request(&mut generation);
                assert!(request.starts_with(b"POST /api/generate "));
                let end = find_headers_end(&request).unwrap();
                let body: Value = serde_json::from_slice(&request[end + 4..]).unwrap();
                for (key, value) in preload.as_object().unwrap() {
                    assert_eq!(&body["options"][key], value);
                }
                assert_eq!(body["think"], "max");
                let text = match index {
                    0 => "{\"ok\":true}",
                    1 => "Fictional advice",
                    _ => "Changed question advice",
                };
                let reply = serde_json::json!({"done":true,"done_reason":"stop","response":text})
                    .to_string();
                write!(
                    generation,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                    reply.len()
                )
                .unwrap();
            }
        });
        let mut model = OllamaInference::new(&format!("http://{addr}"), "local")
            .unwrap()
            .with_owned_runner(runner);
        let reuse = AdviceReuse::default();
        model.set_request_guard(Arc::new(|| Ok(())));
        model.set_advice_reuse(reuse.clone());
        assert_eq!(
            model
                .generate_structured("fixture", "fictional", 100)
                .unwrap()
                .0["ok"],
            true
        );
        assert_eq!(
            model
                .generate_advice("fixture", "fictional", 768)
                .unwrap()
                .unwrap()
                .0,
            "Fictional advice"
        );
        let (cached, usage) = model
            .generate_advice("fixture", "fictional", 768)
            .unwrap()
            .unwrap();
        assert_eq!(cached, "Fictional advice");
        assert_eq!(usage.completion_tokens, 0);
        assert_eq!(reuse.hit_count(), 1);
        assert_eq!(
            model
                .generate_advice("fixture", "different question", 768)
                .unwrap()
                .unwrap()
                .0,
            "Changed question advice"
        );
        assert!(matches!(
            model.generate_structured("fixture", "fictional", 100),
            Err(InferenceError::RuntimeUnreachable(message)) if message.contains("differs from the admitted runner")
        ));
        server.join().unwrap();
    }

    #[test]
    fn explicit_context_window_is_bounded() {
        let model = || OllamaInference::new("http://127.0.0.1:11434", "test").unwrap();
        for size in [1024, 4096, 16_384, 131_072, 262_144] {
            let adapter = model().with_context_window(size).unwrap();
            assert_eq!(adapter.context, Context::Explicit(size));
        }
        for size in [0, 1023, 262_145, u32::MAX] {
            assert!(model().with_context_window(size).is_err());
        }
    }

    #[test]
    fn residency_reports_actual_gpu_and_unknown_incomplete_data() {
        let model = serde_json::json!({"size": 1000, "size_vram": 700});
        assert_eq!(resident_memory(Some(&model)), (Some(700), Some(300)));
        let full = serde_json::json!({"size": 1000, "size_vram": 1000});
        assert_eq!(resident_memory(Some(&full)), (Some(1000), Some(0)));
        for invalid in [
            serde_json::json!({"size":1000}),
            serde_json::json!({"size":1000,"size_vram":1001}),
            serde_json::json!({"size":0,"size_vram":0}),
        ] {
            assert_eq!(resident_memory(Some(&invalid)), (None, None));
        }
        assert_eq!(resident_memory(None), (None, None));
    }

    #[test]
    fn structured_generation_requires_explicit_natural_completion() {
        assert!(
            require_natural_stop(&serde_json::json!({"done":true,"done_reason":"stop"})).is_ok()
        );
        for response in [
            serde_json::json!({"done":true,"done_reason":"length"}),
            serde_json::json!({"done":false,"done_reason":"stop"}),
            serde_json::json!({"done":true}),
            serde_json::json!({}),
        ] {
            assert!(require_natural_stop(&response).is_err());
        }
    }

    #[test]
    fn native_observer_preserves_incomplete_and_invalid_responses_without_accepting_them() {
        for (reason, text, accepted) in [
            ("stop", "{\"ok\":true}", true),
            ("length", "{broken", false),
            ("stop", "not json", false),
        ] {
            let native = serde_json::json!({"response":text,"done":true,"done_reason":reason,"eval_count":512,"context":[7,8]});
            let expected = native.clone();
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let server = std::thread::spawn(move || {
                advertise_thinking(&listener, serde_json::json!([false]));
                let mut stream = accept_fixture(&listener);
                read_fixture_request(&mut stream);
                let body = native.to_string();
                write!(stream,"HTTP/1.1 200 Fictional\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
            });
            let observed = Arc::new(std::sync::Mutex::new(Vec::new()));
            let sink = observed.clone();
            let mut inference = OllamaInference::new(&format!("http://{addr}"), "local").unwrap();
            inference.set_response_observer(move |schema, native| {
                sink.lock()
                    .unwrap()
                    .push((schema.to_owned(), native.clone()))
            });
            let result = inference.generate_structured("fictional_schema", "Fictional prompt", 512);
            assert_eq!(result.is_ok(), accepted);
            server.join().unwrap();
            assert_eq!(
                *observed.lock().unwrap(),
                vec![("fictional_schema".into(), expected)]
            );
        }
    }

    #[test]
    fn advice_requires_a_complete_bounded_final_response_and_retains_failures() {
        for (reason, answer, accepted) in [
            ("stop", "The question asks for a contact fact.", true),
            ("stop", "", false),
            ("length", "An incomplete assessment", false),
            ("stop", " ", false),
            ("stop", &"x".repeat(2049), false),
        ] {
            let native = serde_json::json!({"done":true,"done_reason":reason,"response":answer,
                "thinking":"Private intermediate reasoning is not final advice", "eval_count":900});
            let expected = native.clone();
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let server = std::thread::spawn(move || {
                advertise_thinking(&listener, serde_json::json!([false, true]));
                let mut stream = accept_fixture(&listener);
                let request = read_fixture_request(&mut stream);
                let split = find_headers_end(&request).unwrap();
                let body: Value = serde_json::from_slice(&request[split + 4..]).unwrap();
                assert_eq!(body["think"], true);
                assert!(body.get("format").is_none());
                assert_eq!(body["options"]["num_predict"], 2048);
                assert_eq!(body["options"]["num_ctx"], 4096);
                let reply = native.to_string();
                write!(
                    stream,
                    "HTTP/1.1 200 Fictional\r\nContent-Length: {}\r\n\r\n{reply}",
                    reply.len()
                )
                .unwrap();
            });
            let observed = Arc::new(std::sync::Mutex::new(Vec::new()));
            let sink = observed.clone();
            let mut inference = OllamaInference::new(&format!("http://{addr}"), "local")
                .unwrap()
                .with_context_window(4096)
                .unwrap();
            inference.set_response_observer(move |purpose, native| {
                sink.lock()
                    .unwrap()
                    .push((purpose.to_owned(), native.clone()));
            });
            let result =
                inference.generate_advice("fictional_analysis", "Fictional question", 1536);
            assert_eq!(result.is_ok(), accepted);
            if accepted {
                let (text, usage) = result.unwrap().unwrap();
                assert_eq!(text, answer);
                assert_eq!(usage.completion_tokens, 900);
            }
            server.join().unwrap();
            assert_eq!(
                *observed.lock().unwrap(),
                vec![("fictional_analysis".into(), expected)]
            );
        }
    }

    #[test]
    fn advice_rejects_invalid_budgets_and_cancellation_before_connection() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let mut inference = OllamaInference::new(
            &format!("http://{}", listener.local_addr().unwrap()),
            "local",
        )
        .unwrap();
        for tokens in [0, 767, 2049] {
            assert!(matches!(
                inference.generate_advice("fixture", "Question", tokens),
                Err(InferenceError::BudgetExceeded)
            ));
        }
        assert!(matches!(
            inference.generate_advice("fixture", &"x".repeat(8001), 1536),
            Err(InferenceError::BudgetExceeded)
        ));
        inference.cancel().unwrap();
        assert!(matches!(
            inference.generate_advice("fixture", "Question", 1536),
            Err(InferenceError::Cancelled)
        ));
        assert!(matches!(listener.accept(),Err(e) if e.kind()==std::io::ErrorKind::WouldBlock));
    }

    #[test]
    fn caller_schema_reaches_native_request_and_invalid_schema_never_connects() {
        let schema = serde_json::json!({"type":"object","properties":{"field":{"type":"string","enum":["field-A"]}},"required":["field"],"additionalProperties":false});
        let expected = schema.clone();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            advertise_thinking(&listener, serde_json::json!([false]));
            let mut stream = accept_fixture(&listener);
            let request = read_fixture_request(&mut stream);
            let split = find_headers_end(&request).unwrap();
            let body: Value = serde_json::from_slice(&request[split + 4..]).unwrap();
            assert_eq!(body["format"], expected);
            assert_eq!(body["think"], false);
            assert_eq!(body["options"]["num_predict"], 512);
            let reply=serde_json::json!({"done":true,"done_reason":"stop","response":"{\"field\":\"field-A\"}"}).to_string();
            write!(stream,"HTTP/1.1 200 Fictional\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{reply}",reply.len()).unwrap();
        });
        let mut inference = OllamaInference::new(&format!("http://{addr}"), "local").unwrap();
        assert_eq!(
            inference
                .generate_structured_with_schema(
                    "fictional_schema",
                    "Fictional prompt",
                    512,
                    &schema
                )
                .unwrap()
                .0["field"],
            "field-A"
        );
        server.join().unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let mut inference = OllamaInference::new(
            &format!("http://{}", listener.local_addr().unwrap()),
            "local",
        )
        .unwrap();
        for schema in [
            Value::Null,
            serde_json::json!({"type":"object","description":"x".repeat(17000)}),
        ] {
            assert!(matches!(
                inference.generate_structured_with_schema(
                    "fictional_schema",
                    "Fictional",
                    512,
                    &schema
                ),
                Err(InferenceError::BudgetExceeded)
            ));
        }
        assert!(matches!(listener.accept(),Err(e) if e.kind()==std::io::ErrorKind::WouldBlock));
    }

    #[test]
    fn origin_guard_refuses_everything_but_loopback_literal() {
        assert!(parse_loopback_origin("http://127.0.0.1:11434").is_ok());
        assert_eq!(
            parse_loopback_origin("https://127.0.0.1:11434").unwrap_err(),
            InferenceError::NonLocalRuntime
        );
        assert_eq!(
            parse_loopback_origin("http://localhost:11434").unwrap_err(),
            InferenceError::NonLocalRuntime
        );
        assert_eq!(
            parse_loopback_origin("http://0.0.0.0:11434").unwrap_err(),
            InferenceError::NonLocalRuntime
        );
        assert_eq!(
            parse_loopback_origin("http://api.openai.com:443").unwrap_err(),
            InferenceError::NonLocalRuntime
        );
        assert_eq!(
            parse_loopback_origin("http://127.0.0.1").unwrap_err(),
            InferenceError::NonLocalRuntime
        );
        assert_eq!(
            parse_loopback_origin("http://127.0.0.1:0").unwrap_err(),
            InferenceError::NonLocalRuntime
        );
    }

    #[test]
    fn known_schemas_embed_and_parse() {
        for (name, raw) in KNOWN_SCHEMAS {
            let v: Value = serde_json::from_str(raw)
                .unwrap_or_else(|e| panic!("schema {name} does not parse: {e}"));
            assert!(v.get("type").is_some(), "schema {name} missing type");
        }
    }

    fn spawn_server(response: &'static [u8]) -> (SocketAddr, std::thread::JoinHandle<()>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            if let Ok((mut conn, _)) = listener.accept() {
                read_fixture_request(&mut conn);
                conn.write_all(response).unwrap();
            }
        });
        (addr, server)
    }

    #[test]
    fn http_parses_content_length_responses() {
        let (addr,server) = spawn_server(
            b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 12\r\n\r\n{\"ok\":true}\n",
        );
        let (status, body) = http_request(addr, "GET", "/x", None, 2000).unwrap();
        assert_eq!(status, 200);
        let v: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(v["ok"], true);
        server.join().unwrap();
    }

    #[test]
    fn http_parses_chunked_responses() {
        let (addr,server) = spawn_server(
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n9\r\n{\"ok\": tr\r\n3\r\nue}\r\n0\r\n\r\n",
        );
        let (status, body) = http_request(addr, "GET", "/x", None, 2000).unwrap();
        assert_eq!(status, 200);
        let v: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(v["ok"], true);
        server.join().unwrap();
    }

    #[test]
    fn fragmented_chunks_are_incomplete_until_the_terminator() {
        let body = b"3\r\nabc\r\n2\r\nde\r\n0\r\n\r\n";
        for end in 0..body.len() {
            assert!(
                decode_chunked(&body[..end]).is_none(),
                "prefix length {end}"
            );
        }
        assert_eq!(decode_chunked(body).unwrap(), b"abcde");
        assert!(decode_chunked(b"3\r\nabcXX0\r\n\r\n").is_none());
        assert!(decode_chunked(b"ffffffffffffffff\r\n").is_none());
    }

    #[test]
    fn short_content_length_response_is_an_error() {
        let (addr, server) = spawn_server(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nshort");
        assert_eq!(
            http_request(addr, "GET", "/x", None, 2000).unwrap_err(),
            "incomplete content-length body"
        );
        server.join().unwrap();
    }

    #[test]
    fn http_surfaces_connection_failures() {
        // bind then drop = refused port
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);
        assert!(http_request(addr, "GET", "/x", None, 2000).is_err());
    }

    /// Live probe against the local runtime. Run with:
    /// `cargo test -p waypoint_inference -- --ignored`
    #[test]
    #[ignore = "requires a local Ollama runtime with qwen3.5:9b"]
    fn live_probe_qualifies_local_model() {
        let mut rt = OllamaInference::new("http://127.0.0.1:11434", "qwen3.5:9b").unwrap();
        let cap = rt.probe().expect("probe");
        println!("{cap:#?}");
        assert!(cap.supports_structured_output);
        assert!(cap.supports_reasoning);
        let (v, usage) = rt
            .generate_structured("claim", "Create one truthful claim about a fictional candidate 'Alex Test': JSON with summary.", 512)
            .expect("structured generate");
        assert!(v.is_object());
        assert!(usage.completion_tokens > 0);
    }
}
