//! Native, authenticated llama.cpp inference over an already owned loopback listener.
use std::{
    net::{Ipv4Addr, SocketAddr},
    sync::Arc,
    time::Instant,
};

use serde_json::{json, Value};

use crate::{
    generation_profile::MAX_CONTEXT_TOKENS, runtime_http::authenticated_request,
    schemas::KNOWN_SCHEMAS, CapabilityReport, Inference, InferenceError, UsageReport,
};

const PROBE_TIMEOUT_MS: u64 = 10_000;
// Admit the longest validated saved-form workflow. The workflow guard can
// finish a request earlier when its remaining time or host resources run out.
const MAX_COMPLETION_TIMEOUT_MS: u64 = 3_600_000;
const MAX_REQUEST_BYTES: usize = 8 * 1024 * 1024;
type Guard = Arc<dyn Fn() -> Result<(), String> + Send + Sync>;
type ResponseObserver = Box<dyn FnMut(&str, &Value, &Value, u32) + Send>;

struct Capabilities {
    quantization: String,
    reasoning: ReasoningControl,
    vision: bool,
    tools: bool,
}

#[derive(Debug, PartialEq, Eq)]
enum ReasoningControl {
    Effort(String),
    Thinking,
    Automatic,
}

impl ReasoningControl {
    fn label(&self) -> &str {
        match self {
            Self::Effort(effort) => effort,
            Self::Thinking => "enabled",
            Self::Automatic => "automatic",
        }
    }

    fn apply(&self, request: &mut Value) {
        match self {
            Self::Effort(effort) => add_reasoning(request, true, Some(effort)),
            Self::Thinking => add_reasoning(request, true, None),
            Self::Automatic => {}
        }
    }
}

/// A validated proposal has no execution authority. Callers still validate
/// arguments against their task, permissions and current application evidence.
#[derive(Debug, PartialEq)]
pub struct ToolProposal {
    pub name: String,
    pub arguments: Value,
}

/// A completion spends from both the native token and elapsed-time limits.
#[derive(Clone, Copy)]
pub struct CompletionLimits {
    pub tokens: u32,
    pub timeout_ms: u64,
}

/// Native generation time and token counts from successful completions.
#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct DecodeTiming {
    pub completions: u64,
    pub tokens: u64,
    pub elapsed_ms: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drafts: Option<DraftCounts>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DraftCounts {
    pub proposed: u64,
    pub accepted: u64,
}

/// Client for a single-model server. The owning supervisor supplies an
/// ephemeral key and verifies the running process and its native listener.
pub struct LlamaCppInference {
    address: SocketAddr,
    key: String,
    model: String,
    context: u32,
    completion: CompletionLimits,
    owner_guard: Guard,
    request_guard: Option<Guard>,
    capabilities: Option<Capabilities>,
    cancelled: bool,
    verified_completions: u64,
    decode_timing: DecodeTiming,
    response_observer: Option<ResponseObserver>,
    advice_reuse: Option<crate::AdviceReuse>,
}

impl LlamaCppInference {
    /// Configures a client for the already owned runtime using its `address`,
    /// `key`, model alias, context, completion limits and ownership `guard`.
    /// Does not start a runtime, read its capabilities or send a model request.
    /// # Errors
    /// Refuses a nonlocal listener, invalid context/completion limits or model alias.
    pub fn new(
        address: SocketAddr,
        key: String,
        model: String,
        context: u32,
        completion: CompletionLimits,
        guard: Guard,
    ) -> Result<Self, InferenceError> {
        if address.ip() != Ipv4Addr::LOCALHOST || address.port() == 0 {
            return Err(InferenceError::NonLocalRuntime);
        }
        if context > MAX_CONTEXT_TOKENS
            || completion.tokens == 0
            || completion.tokens >= context
            || !(1..=MAX_COMPLETION_TIMEOUT_MS).contains(&completion.timeout_ms)
        {
            return Err(InferenceError::BudgetExceeded);
        }
        if model.trim().is_empty() || model.len() > 256 || model.chars().any(char::is_control) {
            return Err(runtime_error("Invalid local model alias"));
        }
        Ok(Self {
            address,
            key,
            model,
            context,
            completion,
            owner_guard: guard,
            request_guard: None,
            capabilities: None,
            cancelled: false,
            verified_completions: 0,
            decode_timing: DecodeTiming::default(),
            response_observer: None,
            advice_reuse: None,
        })
    }

    /// Checks ownership and the current workflow deadline without a model request.
    /// # Errors
    /// Reports cancellation or either failed ownership/workflow guard.
    pub fn verify_session(&self) -> Result<(), InferenceError> {
        if self.cancelled {
            return Err(InferenceError::Cancelled);
        }
        (self.owner_guard)().map_err(runtime_error)?;
        if let Some(guard) = &self.request_guard {
            guard().map_err(runtime_error)?;
        }
        Ok(())
    }

    /// Scope diagnostics and optional reuse to one plan on an owned session.
    /// Observers receive the native reply before validation and never participate
    /// in accepting it. The caller bounds and protects retained evidence.
    /// Returns the result of `operation`, restoring prior tracking on normal return.
    pub fn with_generation_tracking<T>(
        &mut self,
        observe: impl FnMut(&str, &Value, &Value, u32) + Send + 'static,
        reuse: Option<crate::AdviceReuse>,
        operation: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let previous_observer = self.response_observer.replace(Box::new(observe));
        let previous_reuse = std::mem::replace(&mut self.advice_reuse, reuse);
        let result = operation(self);
        self.response_observer = previous_observer;
        self.advice_reuse = previous_reuse;
        result
    }

    fn request(
        &self,
        path: &str,
        body: Option<&Value>,
        timeout_ms: u64,
    ) -> Result<Value, InferenceError> {
        if self.cancelled {
            return Err(InferenceError::Cancelled);
        }
        let bytes = body.map(|value| value.to_string().into_bytes());
        if bytes
            .as_ref()
            .is_some_and(|body| body.len() > MAX_REQUEST_BYTES)
        {
            return Err(InferenceError::BudgetExceeded);
        }
        let method = if bytes.is_some() { "POST" } else { "GET" };
        let owner_guard = &self.owner_guard;
        let request_guard = &self.request_guard;
        let guard = || {
            owner_guard()?;
            if let Some(check) = request_guard {
                check()?;
            }
            Ok(())
        };
        let (status, raw) = authenticated_request(
            self.address,
            method,
            path,
            bytes.as_deref(),
            timeout_ms,
            &self.key,
            &guard,
        )
        .map_err(runtime_error)?;
        if (400..500).contains(&status) {
            if let Ok(reply) = serde_json::from_slice::<Value>(&raw) {
                if reply["error"]["type"] == "exceed_context_size_error" {
                    return Err(InferenceError::BudgetExceeded);
                }
            }
        }
        if status != 200 {
            return Err(runtime_error(format!("llama.cpp returned HTTP {status}")));
        }
        serde_json::from_slice(&raw).map_err(|_| runtime_error("Invalid llama.cpp JSON response"))
    }

    fn render(&self, thinking: bool, effort: Option<&str>) -> Result<String, InferenceError> {
        let mut request =
            json!({"messages":[{"role":"user","content":"Check reasoning configuration."}]});
        add_reasoning(&mut request, thinking, effort);
        let reply = self.request("/apply-template", Some(&request), PROBE_TIMEOUT_MS)?;
        reply["prompt"]
            .as_str()
            .filter(|prompt| !prompt.is_empty())
            .map(str::to_owned)
            .ok_or(InferenceError::ReasoningUnavailable)
    }

    /// Checks native readiness after the owner has verified the listener identity.
    /// # Errors
    /// Reports not-ready status, cancellation, guard or runtime failure.
    pub fn check_ready(&self) -> Result<(), InferenceError> {
        if self.request("/health", None, 1000)?["status"] == "ok" {
            Ok(())
        } else {
            Err(runtime_error("Native model has not finished loading"))
        }
    }

    /// Report the highest verified named effort, the verified thinking toggle,
    /// or the template's automatic behavior when neither control applies.
    /// # Errors
    /// Reports unavailable or mismatched native capability evidence.
    pub fn reasoning_effort(&mut self) -> Result<&str, InferenceError> {
        Ok(self.capabilities()?.reasoning.label())
    }

    /// Keep established named-effort profiles strict if a runtime or template
    /// changes its reported capabilities. Returns the verified named effort.
    /// # Errors
    /// Reports unavailable native capabilities or absence of a named effort.
    pub fn required_reasoning_effort(&mut self) -> Result<&str, InferenceError> {
        match &self.capabilities()?.reasoning {
            ReasoningControl::Effort(effort) => Ok(effort),
            _ => Err(InferenceError::ReasoningUnavailable),
        }
    }

    fn capabilities(&mut self) -> Result<&Capabilities, InferenceError> {
        if self.capabilities.is_none() {
            let properties = self.request("/props", None, PROBE_TIMEOUT_MS)?;
            if properties["model_alias"] != self.model
                || properties["total_slots"] != 1
                || properties["ui"] != false
                || properties["cors_proxy_enabled"] != false
            {
                return Err(runtime_error(
                    "Native server does not match its owned profile",
                ));
            }
            if properties["default_generation_settings"]["n_ctx"].as_u64()
                != Some(u64::from(self.context))
            {
                return Err(InferenceError::BudgetExceeded);
            }
            let template = &properties["chat_template_caps"];
            let reasoning =
                reasoning_control(template, |thinking, effort| self.render(thinking, effort))?;
            self.capabilities = Some(Capabilities {
                quantization: properties["model_ftype"]
                    .as_str()
                    .unwrap_or("unknown")
                    .to_owned(),
                reasoning,
                vision: properties["modalities"]["vision"] == true,
                tools: template["supports_tools"] == true
                    && template["supports_tool_calls"] == true,
            });
        }
        Ok(self.capabilities.as_ref().expect("validated capabilities"))
    }

    fn complete(
        &mut self,
        task: &str,
        body: Value,
        requested_output: u32,
    ) -> Result<NativeCompletion, InferenceError> {
        let body = self.completion_request(body, requested_output)?;
        self.send_completion(task, &body)
    }

    fn completion_request(
        &mut self,
        mut body: Value,
        requested_output: u32,
    ) -> Result<Value, InferenceError> {
        if requested_output == 0 || requested_output > self.completion.tokens {
            return Err(InferenceError::BudgetExceeded);
        }
        body["model"] = json!(self.model);
        body["stream"] = json!(false);
        // The server counts reasoning and answer tokens together. Reserve the
        // admitted total so a small structured answer can still be reasoned out.
        body["max_tokens"] = json!(self.completion.tokens);
        self.capabilities()?.reasoning.apply(&mut body);
        Ok(body)
    }

    fn send_completion(
        &mut self,
        task: &str,
        body: &Value,
    ) -> Result<NativeCompletion, InferenceError> {
        let start = Instant::now();
        let reply = self.request(
            "/v1/chat/completions",
            Some(body),
            self.completion.timeout_ms,
        )?;
        if let Some(observe) = &mut self.response_observer {
            observe(task, &reply, body, self.context);
        }
        let completion = decode_completion(
            reply,
            &self.model,
            self.context,
            self.completion.tokens,
            body["chat_template_kwargs"]["enable_thinking"] == true,
            start,
        )?;
        self.verified_completions += 1;
        if let Some(elapsed_ms) = completion.decode_ms {
            self.decode_timing.completions += 1;
            self.decode_timing.tokens += completion.usage.completion_tokens;
            self.decode_timing.elapsed_ms += elapsed_ms;
            if let Some(drafts) = completion.drafts {
                let total = self
                    .decode_timing
                    .drafts
                    .get_or_insert_with(Default::default);
                total.proposed = total.proposed.saturating_add(drafts.proposed);
                total.accepted = total.accepted.saturating_add(drafts.accepted);
            }
        }
        Ok(completion)
    }

    /// Returns the count of native responses with a verified stop, applicable reasoning evidence
    /// and token accounting.
    /// Task-specific parsing and correctness checks remain the caller's work.
    pub fn verified_completions(&self) -> u64 {
        self.verified_completions
    }

    /// Returns accumulated native decode timing if a completion supplied it.
    /// None means timing is unavailable, not a zero-latency model.
    pub fn decode_timing(&self) -> Option<DecodeTiming> {
        (self.decode_timing.completions > 0).then_some(self.decode_timing)
    }

    /// Returns the context allocation verified against the owned server's properties.
    /// # Errors
    /// Reports unavailable or mismatched native capability evidence.
    pub fn context_window_tokens(&mut self) -> Result<u32, InferenceError> {
        self.capabilities()?;
        Ok(self.context)
    }

    fn complete_json(
        &mut self,
        task: &str,
        content: Value,
        schema: Option<&Value>,
        max_output_tokens: u32,
    ) -> Result<(Value, UsageReport, bool), InferenceError> {
        let response_format = schema.map_or_else(
            || json!({"type":"json_object"}),
            |schema| json!({"type":"json_schema","json_schema":{"name":"result","strict":true,"schema":schema}}),
        );
        let reply = self.complete(
            task,
            json!({"messages":[{"role":"user","content":content}],"response_format":response_format}),
            max_output_tokens,
        )?;
        let output = serde_json::from_str(reply.text()?)
            .map_err(|_| output_error("Native final answer is not valid JSON"))?;
        Ok((output, reply.usage, reply.reasoning_present))
    }

    /// Sends `prompt` with one base64 PNG to the owned visual model, requesting
    /// `schema` under `max_output_tokens`. Returns parsed JSON and usage; the
    /// caller still verifies observation meaning and evidence.
    /// # Errors
    /// Reports invalid image input, unavailable vision, budget/guard/runtime
    /// failures or invalid JSON output.
    pub fn generate_png_structured(
        &mut self,
        prompt: &str,
        image_base64: &str,
        schema: &Value,
        max_output_tokens: u32,
    ) -> Result<(Value, UsageReport), InferenceError> {
        self.generate_pngs_structured(prompt, &[image_base64], schema, max_output_tokens)
    }

    /// Deliver two local images in the caller's specified order to one
    /// structured observation. Returns parsed JSON and usage under the supplied
    /// schema and token budget. The caller assigns and verifies image roles.
    /// # Errors
    /// Reports invalid images, unavailable vision, budget/guard/runtime failures
    /// or invalid JSON output.
    pub fn generate_png_pair_structured(
        &mut self,
        prompt: &str,
        images_base64: [&str; 2],
        schema: &Value,
        max_output_tokens: u32,
    ) -> Result<(Value, UsageReport), InferenceError> {
        self.generate_pngs_structured(prompt, &images_base64, schema, max_output_tokens)
    }

    fn generate_pngs_structured(
        &mut self,
        prompt: &str,
        images_base64: &[&str],
        schema: &Value,
        max_output_tokens: u32,
    ) -> Result<(Value, UsageReport), InferenceError> {
        let content = png_vision_content(prompt, images_base64)?;
        if !self.capabilities()?.vision {
            return Err(output_error("The owned model does not expose vision"));
        }
        self.complete_json(
            "visual_observation",
            content,
            Some(schema),
            max_output_tokens,
        )
        .map(|(value, usage, _)| (value, usage))
    }

    /// Requests advisory tool proposals for `prompt` using only the supplied
    /// `tools` and output token budget. Returns parsed proposals and usage;
    /// does not execute them or establish authorization.
    /// # Errors
    /// Rejects invalid or duplicate tool definitions, unavailable tool support,
    /// invalid/unoffered proposals and budget, guard or runtime failures.
    pub fn propose_tools(
        &mut self,
        prompt: &str,
        tools: &[Value],
        max_output_tokens: u32,
    ) -> Result<(Vec<ToolProposal>, UsageReport), InferenceError> {
        let offered = tools
            .iter()
            .map(|tool| {
                (tool["type"] == "function" && tool["function"]["parameters"].is_object())
                    .then(|| tool["function"]["name"].as_str())
                    .flatten()
                    .filter(|name| !name.is_empty() && name.len() <= 64)
            })
            .collect::<Option<std::collections::BTreeSet<_>>>()
            .filter(|names| !names.is_empty() && names.len() == tools.len())
            .ok_or_else(|| output_error("Invalid or duplicate local tool definitions"))?;
        if !self.capabilities()?.tools {
            return Err(output_error(
                "The owned model does not expose tool proposals",
            ));
        }
        let reply = self.complete(
            "tool_proposal",
            json!({"messages":[{"role":"user","content":prompt}],"tools":tools,"tool_choice":"auto"}),
            max_output_tokens,
        )?;
        if reply.finish_reason != "tool_calls" {
            return Err(output_error("Native completion contained no tool proposal"));
        }
        let calls = reply.message["tool_calls"]
            .as_array()
            .filter(|calls| !calls.is_empty() && calls.len() <= offered.len())
            .ok_or_else(|| output_error("Invalid native tool proposal count"))?;
        let proposals = calls
            .iter()
            .map(|call| {
                let function = &call["function"];
                let name = function["name"]
                    .as_str()
                    .filter(|name| call["type"] == "function" && offered.contains(name))
                    .ok_or_else(|| output_error("Native model proposed an unoffered tool"))?;
                let arguments = function["arguments"]
                    .as_str()
                    .and_then(|text| serde_json::from_str::<Value>(text).ok())
                    .filter(Value::is_object)
                    .ok_or_else(|| output_error("Native tool arguments are not a JSON object"))?;
                Ok(ToolProposal {
                    name: name.to_owned(),
                    arguments,
                })
            })
            .collect::<Result<Vec<_>, InferenceError>>()?;
        Ok((proposals, reply.usage))
    }
}

impl Inference for LlamaCppInference {
    fn advice_token_budget(&self) -> u32 {
        self.completion.tokens
    }

    fn set_request_guard(&mut self, guard: Guard) {
        self.request_guard = Some(guard);
    }

    fn probe(&mut self) -> Result<CapabilityReport, InferenceError> {
        let quantization = self.capabilities()?.quantization.clone();
        let schema = json!({"type":"object","properties":{"ready":{"type":"boolean"}},
                            "required":["ready"],"additionalProperties":false});
        let (result, _, reasoning_present) = self.complete_json(
            "capability_probe",
            json!("Return the field ready with the boolean value true."),
            Some(&schema),
            self.completion.tokens,
        )?;
        if result != json!({"ready":true}) {
            return Err(output_error(
                "Native capability probe returned an unexpected answer",
            ));
        }
        Ok(CapabilityReport {
            backend: "llama.cpp".into(),
            model_name: self.model.clone(),
            quantization,
            context_window_tokens: self.context,
            supports_reasoning: reasoning_present,
            supports_structured_output: true,
            cpu_offload_bytes: None,
            gpu_reserved_bytes: None,
        })
    }

    fn generate_structured(
        &mut self,
        schema_name: &str,
        prompt: &str,
        max_output_tokens: u32,
    ) -> Result<(Value, UsageReport), InferenceError> {
        let schema = KNOWN_SCHEMAS
            .iter()
            .find(|(name, _)| *name == schema_name)
            .map(|(_, raw)| serde_json::from_str(raw))
            .transpose()
            .map_err(|_| output_error("Invalid registered task schema"))?;
        self.complete_json(
            schema_name,
            json!(prompt),
            schema.as_ref(),
            max_output_tokens,
        )
        .map(|(value, usage, _)| (value, usage))
    }

    fn generate_structured_with_schema(
        &mut self,
        schema_name: &str,
        prompt: &str,
        max_output_tokens: u32,
        schema: &Value,
    ) -> Result<(Value, UsageReport), InferenceError> {
        self.complete_json(schema_name, json!(prompt), Some(schema), max_output_tokens)
            .map(|(value, usage, _)| (value, usage))
    }

    fn generate_advice(
        &mut self,
        purpose: &str,
        prompt: &str,
        max_output_tokens: u32,
    ) -> Result<Option<(String, UsageReport)>, InferenceError> {
        self.verify_session()?;
        let body = self.completion_request(
            json!({"messages":[{"role":"user","content":prompt}]}),
            max_output_tokens,
        )?;
        if let Some(text) = self
            .advice_reuse
            .as_ref()
            .and_then(|reuse| reuse.get(self.address, purpose, &body))
        {
            self.verify_session()?;
            return Ok(Some((
                text,
                UsageReport {
                    prompt_tokens: 0,
                    completion_tokens: 0,
                    wall_time_ms: 0,
                },
            )));
        }
        let reply = self.send_completion(purpose, &body)?;
        let text = reply.text()?.to_owned();
        if text.len() <= 2048 {
            if let Some(reuse) = &self.advice_reuse {
                reuse.remember(self.address, purpose, body, &text);
            }
        }
        Ok(Some((text, reply.usage)))
    }

    fn cancel(&mut self) -> Result<(), InferenceError> {
        self.cancelled = true;
        Ok(())
    }
}

fn add_reasoning(request: &mut Value, thinking: bool, effort: Option<&str>) {
    request["chat_template_kwargs"] = json!({"enable_thinking":thinking});
    if let Some(effort) = effort {
        request["reasoning_effort"] = json!(effort);
        request["chat_template_kwargs"]["reasoning_effort"] = json!(effort);
    }
}

fn png_vision_content(prompt: &str, images_base64: &[&str]) -> Result<Value, InferenceError> {
    let mut remaining = MAX_REQUEST_BYTES;
    for image in images_base64 {
        remaining = remaining
            .checked_sub(image.len())
            .ok_or(InferenceError::BudgetExceeded)?;
        if !image.starts_with("iVBORw0KGgo")
            || !image
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'='))
        {
            return Err(output_error("Vision requires a local base64 PNG"));
        }
    }
    // request() also checks the final encoded body, including the schema,
    // prompt and data-URI overhead, against the same cap.
    let mut content = vec![json!({"type":"text","text":prompt})];
    for image in images_base64 {
        content.push(json!({"type":"image_url","image_url":{"url":format!("data:image/png;base64,{image}")}}));
    }
    Ok(Value::Array(content))
}

fn reasoning_control(
    template: &Value,
    render: impl Fn(bool, Option<&str>) -> Result<String, InferenceError>,
) -> Result<ReasoningControl, InferenceError> {
    let levels = reasoning_levels(template)?;
    if let Some(highest) = levels.last() {
        let rendered = render(true, Some(highest))?;
        if let Some(lower) = levels.iter().rev().nth(1) {
            if render(true, Some(lower))? == rendered {
                return Err(InferenceError::ReasoningUnavailable);
            }
        }
        Ok(ReasoningControl::Effort((*highest).to_owned()))
    } else if render(true, None)? != render(false, None)? {
        Ok(ReasoningControl::Thinking)
    } else {
        Ok(ReasoningControl::Automatic)
    }
}

fn reasoning_levels(template: &Value) -> Result<Vec<&str>, InferenceError> {
    let advertised = &template["reasoning_effort_levels"];
    let levels = match template["supports_reasoning_effort"].as_bool() {
        Some(true) => advertised
            .as_array()
            .filter(|levels| (1..=16).contains(&levels.len()))
            .ok_or(InferenceError::ReasoningUnavailable)?,
        Some(false) if advertised.is_null() || advertised.as_array().is_some_and(Vec::is_empty) => {
            return Ok(Vec::new());
        }
        _ => return Err(InferenceError::ReasoningUnavailable),
    };
    let mut ordered = Vec::with_capacity(levels.len());
    for level in levels {
        let name = level
            .as_str()
            .filter(|name| {
                !name.is_empty()
                    && name.len() <= 24
                    && !matches!(*name, "off" | "none" | "default")
                    && name.bytes().all(|byte| {
                        byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-'
                    })
            })
            .ok_or(InferenceError::ReasoningUnavailable)?;
        if ordered.contains(&name) {
            return Err(InferenceError::ReasoningUnavailable);
        }
        ordered.push(name);
    }
    Ok(ordered)
}

struct NativeCompletion {
    message: Value,
    finish_reason: String,
    usage: UsageReport,
    reasoning_present: bool,
    decode_ms: Option<f64>,
    drafts: Option<DraftCounts>,
}

impl NativeCompletion {
    fn text(&self) -> Result<&str, InferenceError> {
        let tools = &self.message["tool_calls"];
        if self.finish_reason != "stop"
            || !(tools.is_null() || tools.as_array().is_some_and(Vec::is_empty))
        {
            return Err(output_error(
                "Native completion did not finish its final answer",
            ));
        }
        self.message["content"]
            .as_str()
            .filter(|text| !text.trim().is_empty())
            .ok_or_else(|| output_error("Native completion had no final answer"))
    }
}

fn decode_completion(
    mut reply: Value,
    model: &str,
    context: u32,
    completion_budget: u32,
    require_reasoning: bool,
    start: Instant,
) -> Result<NativeCompletion, InferenceError> {
    if reply["model"] != model {
        return Err(output_error("Native response selected an unexpected model"));
    }
    let usage = &reply["usage"];
    let prompt = usage["prompt_tokens"]
        .as_u64()
        .filter(|value| *value > 0)
        .ok_or_else(|| output_error("Native completion is missing prompt usage"))?;
    let completion = usage["completion_tokens"]
        .as_u64()
        .filter(|value| *value > 0)
        .ok_or_else(|| output_error("Native completion is missing output usage"))?;
    if completion > u64::from(completion_budget)
        || prompt.saturating_add(completion) > u64::from(context)
        || usage["total_tokens"].as_u64() != prompt.checked_add(completion)
    {
        return Err(InferenceError::BudgetExceeded);
    }
    let choices = reply["choices"]
        .as_array_mut()
        .filter(|choices| choices.len() == 1)
        .ok_or_else(|| output_error("Native response must contain one completion"))?;
    let choice = &mut choices[0];
    let finish_reason = match choice["finish_reason"].as_str() {
        Some("stop") => "stop",
        Some("tool_calls") => "tool_calls",
        Some("length") => {
            return Err(output_error(
                "generation did not finish with a natural stop",
            ));
        }
        _ => {
            return Err(output_error(
                "Native completion did not report a verified stop",
            ))
        }
    };
    let mut message = choice["message"].take();
    if message["role"] != "assistant" {
        return Err(output_error(
            "Native completion did not contain an assistant message",
        ));
    }
    let reasoning_present = match message["reasoning_content"].take() {
        Value::Null => false,
        Value::String(reasoning) => !reasoning.trim().is_empty(),
        _ => return Err(output_error("Native reasoning content has the wrong type")),
    };
    if require_reasoning && !reasoning_present {
        return Err(InferenceError::ReasoningUnavailable);
    }
    let elapsed = start.elapsed();
    let timings = &reply["timings"];
    let decode_ms = timings["predicted_ms"].as_f64().filter(|ms| {
        timings["predicted_n"].as_u64() == Some(completion)
            && *ms > 0.0
            && *ms <= elapsed.as_secs_f64() * 1000.0
    });
    let drafts = decode_ms.and_then(|_| {
        let proposed = timings["draft_n"].as_u64()?;
        let accepted = timings["draft_n_accepted"].as_u64()?;
        (proposed > 0
            && u32::try_from(proposed).is_ok()
            && accepted <= proposed
            && accepted <= completion)
            .then_some(DraftCounts { proposed, accepted })
    });
    Ok(NativeCompletion {
        message,
        finish_reason: finish_reason.to_owned(),
        reasoning_present,
        decode_ms,
        drafts,
        usage: UsageReport {
            prompt_tokens: prompt,
            completion_tokens: completion,
            wall_time_ms: elapsed.as_millis().try_into().unwrap_or(u64::MAX),
        },
    })
}

fn runtime_error(message: impl Into<String>) -> InferenceError {
    InferenceError::RuntimeUnreachable(message.into())
}

fn output_error(message: &str) -> InferenceError {
    InferenceError::StructuredOutputFailed(message.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_vision_content_keeps_image_order_and_checks_each_png() {
        let first = "iVBORw0KGgoAAAAA";
        let second = "iVBORw0KGgoBBBBB";
        let pair = png_vision_content("Describe both images", &[first, second]).unwrap();
        assert_eq!(pair[0]["text"], "Describe both images");
        assert_eq!(
            pair[1]["image_url"]["url"],
            format!("data:image/png;base64,{first}")
        );
        assert_eq!(
            pair[2]["image_url"]["url"],
            format!("data:image/png;base64,{second}")
        );
        assert_eq!(
            png_vision_content("Describe one image", &[first]).unwrap()[1],
            pair[1]
        );
        assert!(
            png_vision_content("Inspect", &[first, "https://example.invalid/photo.png"]).is_err()
        );
        let large = format!("iVBORw0KGgo{}", "A".repeat(MAX_REQUEST_BYTES / 2));
        assert!(matches!(
            png_vision_content("Inspect", &[&large, &large]),
            Err(InferenceError::BudgetExceeded)
        ));
    }

    #[test]
    fn native_client_refuses_a_lost_owner_and_cancellation_before_connecting() {
        let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        socket.set_nonblocking(true).unwrap();
        let address = socket.local_addr().unwrap();
        let limits = CompletionLimits {
            tokens: 40,
            timeout_ms: 500,
        };
        assert!(matches!(
            LlamaCppInference::new(
                ([127, 0, 0, 2], address.port()).into(),
                "fixture".into(),
                "fixture".into(),
                100,
                limits,
                Arc::new(|| Ok(())),
            ),
            Err(InferenceError::NonLocalRuntime)
        ));
        let mut runtime = LlamaCppInference::new(
            address,
            "fixture".into(),
            "fixture".into(),
            100,
            limits,
            Arc::new(|| Err("Owned listener was replaced".into())),
        )
        .unwrap();
        assert!(runtime
            .check_ready()
            .unwrap_err()
            .to_string()
            .contains("Owned listener was replaced"));
        runtime.cancel().unwrap();
        assert!(matches!(
            runtime.check_ready(),
            Err(InferenceError::Cancelled)
        ));
        assert_eq!(
            socket.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }

    #[test]
    fn authenticated_health_reply_is_discarded_if_the_owner_changes() {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::time::Duration;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let owner = Arc::new(AtomicBool::new(true));
        let changed = owner.clone();
        let server = std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(2);
            let mut client = loop {
                match listener.accept() {
                    Ok((stream, _)) => break stream,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(
                            Instant::now() < deadline,
                            "Native fixture was not contacted"
                        );
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    Err(error) => panic!("Native fixture accept: {error}"),
                }
            };
            // Winsock can pass the listener's nonblocking mode to the accepted socket.
            client.set_nonblocking(false).unwrap();
            client
                .set_read_timeout(Some(Duration::from_secs(1)))
                .unwrap();
            let mut bytes = Vec::new();
            let mut chunk = [0; 512];
            loop {
                let count = client.read(&mut chunk).unwrap();
                assert!(count > 0, "The readiness request ended before its headers");
                bytes.extend_from_slice(&chunk[..count]);
                assert!(bytes.len() <= 4096 && Instant::now() < deadline);
                if bytes.windows(4).any(|part| part == b"\r\n\r\n") {
                    break;
                }
            }
            assert!(bytes.starts_with(b"GET /health HTTP/1.1\r\n"));
            assert!(bytes
                .windows(b"Authorization: Bearer local-fixture\r\n".len())
                .any(|part| part == b"Authorization: Bearer local-fixture\r\n"));
            changed.store(false, Ordering::Release);
            let _ = client.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Length: 15\r\nConnection: close\r\n\r\n{\"status\":\"ok\"}",
            );
        });
        let runtime = LlamaCppInference::new(
            address,
            "local-fixture".into(),
            "fixture".into(),
            100,
            CompletionLimits {
                tokens: 40,
                timeout_ms: 1000,
            },
            Arc::new(move || {
                owner
                    .load(Ordering::Acquire)
                    .then_some(())
                    .ok_or_else(|| "Owned listener was replaced".into())
            }),
        )
        .unwrap();
        let error = runtime.check_ready().unwrap_err();
        server.join().unwrap();
        assert!(error.to_string().contains("Owned listener was replaced"));
    }

    fn example_reply() -> Value {
        json!({
            "model":"fixture",
            "choices":[{"finish_reason":"stop","message":{
                "role":"assistant","content":"{\"ready\":true}","reasoning_content":"Separate deliberation."
            }}],
            "usage":{"prompt_tokens":10,"completion_tokens":20,"total_tokens":30},
        })
    }

    #[test]
    fn records_only_native_decode_time_that_agrees_with_output_usage() {
        let decode = |reply| {
            let started = Instant::now() - std::time::Duration::from_secs(2);
            decode_completion(reply, "fixture", 100, 40, true, started)
                .unwrap()
                .decode_ms
        };
        assert_eq!(decode(example_reply()), None);

        let mut reply = example_reply();
        reply["timings"] =
            json!({"predicted_n":20,"predicted_ms":1120.5,"predicted_per_second":999.0});
        assert_eq!(decode(reply.clone()), Some(1120.5));
        reply["timings"]["predicted_n"] = json!(19);
        assert_eq!(decode(reply.clone()), None);
        reply["timings"] = json!({"predicted_n":20,"predicted_ms":60_000});
        assert_eq!(decode(reply.clone()), None);
        reply["timings"]["predicted_ms"] = json!(0);
        assert_eq!(decode(reply), None);
    }

    #[test]
    fn draft_counts_require_verified_decode_and_consistent_totals() {
        let decode = |reply| {
            let started = Instant::now() - std::time::Duration::from_secs(2);
            decode_completion(reply, "fixture", 100, 40, true, started)
                .unwrap()
                .drafts
        };
        let mut reply = example_reply();
        reply["timings"] =
            json!({"predicted_n":20,"predicted_ms":1200,"draft_n":27,"draft_n_accepted":13});
        assert_eq!(
            decode(reply.clone()),
            Some(DraftCounts {
                proposed: 27,
                accepted: 13,
            })
        );
        reply["timings"]["draft_n_accepted"] = json!(28);
        assert_eq!(decode(reply.clone()), None);
        reply["timings"]["draft_n_accepted"] = json!(21);
        assert_eq!(decode(reply.clone()), None);
        reply["timings"]["draft_n_accepted"] = json!(13);
        reply["timings"]["predicted_n"] = json!(13);
        assert_eq!(decode(reply.clone()), None);
        reply["timings"]["predicted_n"] = json!(20);
        reply["timings"]["draft_n"] = Value::Null;
        assert_eq!(decode(reply), None);
    }

    #[test]
    fn native_reply_requires_binding_usage_and_a_complete_final_answer() {
        let decode = |value| decode_completion(value, "fixture", 100, 40, true, Instant::now());
        let valid = decode(example_reply()).unwrap();
        assert_eq!(valid.text().unwrap(), r#"{"ready":true}"#);
        assert!(valid.message["reasoning_content"].is_null());
        assert!(valid.reasoning_present);

        let mut unavailable = example_reply();
        unavailable["choices"][0]["message"]["reasoning_content"] = json!("");
        assert!(matches!(
            decode(unavailable.clone()),
            Err(InferenceError::ReasoningUnavailable)
        ));
        let automatic = decode_completion(unavailable, "fixture", 100, 40, false, Instant::now());
        assert!(!automatic.unwrap().reasoning_present);
        let mut truncated = example_reply();
        truncated["choices"][0]["finish_reason"] = json!("length");
        assert!(matches!(
            decode(truncated),
            Err(InferenceError::StructuredOutputFailed(message))
                if message == "generation did not finish with a natural stop"
        ));
        let mut overflow = example_reply();
        overflow["usage"]["prompt_tokens"] = json!(120);
        overflow["usage"]["total_tokens"] = json!(140);
        assert!(matches!(
            decode(overflow),
            Err(InferenceError::BudgetExceeded)
        ));
        let mut wrong_model = example_reply();
        wrong_model["model"] = json!("wrong");
        assert!(decode(wrong_model).is_err());
    }

    #[test]
    fn native_effort_uses_the_published_template_order() {
        let template = json!({"supports_reasoning_effort":true,
                              "reasoning_effort_levels":["low","medium","xhigh"]});
        assert_eq!(reasoning_levels(&template).unwrap().last(), Some(&"xhigh"));
        assert!(reasoning_levels(&json!({"supports_reasoning_effort":true,
                                      "reasoning_effort_levels":["high","high"]}))
        .is_err());
        assert!(reasoning_levels(&json!({"supports_reasoning_effort":false,
                                      "reasoning_effort_levels":["xhigh"]}))
        .is_err());
    }

    #[test]
    fn native_reasoning_uses_the_control_verified_by_rendering() {
        let template = json!({"supports_reasoning_effort":true,
                              "reasoning_effort_levels":["high","xhigh","max"]});
        let named = reasoning_control(&template, |enabled, effort| {
            assert!(enabled);
            Ok(effort.unwrap().into())
        })
        .unwrap();
        assert_eq!(named, ReasoningControl::Effort("max".into()));
        assert!(reasoning_control(&template, |_, _| Ok("unchanged".into())).is_err());

        let template = json!({"supports_reasoning_effort":false,"reasoning_effort_levels":[]});
        let thinking = reasoning_control(&template, |enabled, effort| {
            assert!(effort.is_none());
            Ok(enabled.to_string())
        })
        .unwrap();
        assert_eq!(thinking, ReasoningControl::Thinking);
        let automatic = reasoning_control(&template, |_, _| Ok("unchanged".into())).unwrap();
        assert_eq!(automatic, ReasoningControl::Automatic);
        let mut body = json!({});
        automatic.apply(&mut body);
        assert_eq!(body, json!({}));
        thinking.apply(&mut body);
        assert_eq!(
            body,
            json!({"chat_template_kwargs":{"enable_thinking":true}})
        );
        named.apply(&mut body);
        assert_eq!(body["reasoning_effort"], "max");
        assert_eq!(body["chat_template_kwargs"]["reasoning_effort"], "max");
    }

    #[test]
    fn native_completion_time_must_be_positive_and_bounded() {
        let make_client = |timeout_ms| {
            LlamaCppInference::new(
                SocketAddr::from((Ipv4Addr::LOCALHOST, 8080)),
                "fixture".into(),
                "fixture".into(),
                65_536,
                CompletionLimits {
                    tokens: 8192,
                    timeout_ms,
                },
                Arc::new(|| Ok(())),
            )
        };
        assert!(matches!(
            make_client(0),
            Err(InferenceError::BudgetExceeded)
        ));
        assert!(matches!(
            make_client(MAX_COMPLETION_TIMEOUT_MS + 1),
            Err(InferenceError::BudgetExceeded)
        ));
        assert_eq!(make_client(600_000).unwrap().completion.timeout_ms, 600_000);
        assert_eq!(
            make_client(2_400_000).unwrap().completion.timeout_ms,
            2_400_000,
        );
    }

    #[test]
    #[ignore = "requires an explicitly provisioned, owned llama.cpp and fictional vision fixture"]
    fn native_llama_cpp_provider_contract() {
        let fixture_path = std::env::var_os("WAYPOINT_LLAMA_CPP_TEST_FIXTURE").unwrap();
        let fixture: Value = serde_json::from_slice(&std::fs::read(fixture_path).unwrap()).unwrap();
        let port = u16::try_from(fixture["port"].as_u64().unwrap()).unwrap();
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let mut client = LlamaCppInference::new(
            address,
            std::fs::read_to_string(fixture["key_file"].as_str().unwrap())
                .unwrap()
                .trim()
                .into(),
            fixture["model"].as_str().unwrap().into(),
            65_536,
            CompletionLimits {
                tokens: 2048,
                timeout_ms: 300_000,
            },
            Arc::new(|| Ok(())),
        )
        .unwrap();
        let capabilities = client.probe().unwrap();
        assert_eq!(capabilities.backend, "llama.cpp");
        assert_eq!(capabilities.context_window_tokens, 65_536);
        assert!(capabilities.supports_reasoning);
        assert_eq!(
            client.reasoning_effort().unwrap(),
            fixture["reasoning_effort"].as_str().unwrap_or("xhigh")
        );

        let heading = json!({"type":"object","properties":{"heading":{"type":"string"}},
                            "required":["heading"],"additionalProperties":false});
        let (vision, usage) = client
            .generate_png_structured(
                "Read the first heading exactly. Return it in the heading key. Use only the image.",
                fixture["image_base64"].as_str().unwrap(),
                &heading,
                256,
            )
            .unwrap();
        assert_eq!(vision, json!({"heading":"Review your application"}));
        let visual_prompt_floor = fixture["visual_prompt_floor"].as_u64().unwrap_or(1000);
        assert!(usage.prompt_tokens > visual_prompt_floor);

        let tools = [json!({
            "type":"function",
            "function":{"name":"lookup_qualification",
                "description":"Retrieve a named entry from the fictional qualification catalogue.",
                "parameters":{"type":"object","properties":{"key":{"type":"string"}},"required":["key"],"additionalProperties":false}}
        })];
        let (proposals, _) = client.propose_tools(
            "Request lookup of the fictional qualification entry with key beech-32. Wait for its result before giving an answer.",
            &tools,
            256,
        ).unwrap();
        assert_eq!(
            proposals,
            vec![ToolProposal {
                name: "lookup_qualification".into(),
                arguments: json!({"key":"beech-32"}),
            }]
        );
        client.cancel().unwrap();
        assert!(matches!(
            client.generate_advice("cancelled fixture", "This request must not run.", 256),
            Err(InferenceError::Cancelled)
        ));
    }
}
