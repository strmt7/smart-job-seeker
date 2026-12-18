//! Task-local timing and completion metadata for a fit assessment.

use serde::Serialize;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;
use waypoint_inference::{CapabilityReport, Inference, InferenceError, UsageReport};

// Retain recent activity without growing each status response with the task.
const RECENT_CALLS: usize = 32;

#[derive(Serialize)]
struct NativeCompletion {
    context_tokens: u32,
    finish_reason: &'static str,
    reasoning_observed: bool,
    prompt_tokens: Option<u64>,
    completion_tokens: Option<u64>,
}

#[derive(Serialize)]
struct Call {
    sequence: u64,
    schema: &'static str,
    started_ms: u64,
    native: Option<NativeCompletion>,
}

#[derive(Serialize)]
struct FinishedCall {
    #[serde(flatten)]
    call: Call,
    elapsed_ms: u64,
    outcome: &'static str,
    failure: Option<&'static str>,
    usage: Option<UsageReport>,
}

struct State {
    phase: &'static str,
    phase_started_ms: u64,
    ended_ms: Option<u64>,
    calls_started: u64,
    omitted_calls: u64,
    active: Option<Call>,
    recent: VecDeque<FinishedCall>,
}

pub(super) struct Progress {
    started: Instant,
    state: Mutex<State>,
}

impl Default for Progress {
    fn default() -> Self {
        Self {
            started: Instant::now(),
            state: Mutex::new(State {
                phase: "checking_model",
                phase_started_ms: 0,
                ended_ms: None,
                calls_started: 0,
                omitted_calls: 0,
                active: None,
                recent: VecDeque::new(),
            }),
        }
    }
}

impl Progress {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn elapsed_ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    /// Records the supplied workflow phase and resets its relative start time.
    pub(super) fn phase(&self, phase: &'static str) {
        let mut state = self.state();
        state.phase = phase;
        state.phase_started_ms = self.elapsed_ms();
    }

    fn begin_call(&self, schema: &str) {
        let (schema, phase) = describe_call(schema);
        let mut state = self.state();
        let started_ms = self.elapsed_ms();
        if state.phase != phase {
            state.phase = phase;
            state.phase_started_ms = started_ms;
        }
        state.calls_started += 1;
        state.active = Some(Call {
            sequence: state.calls_started,
            schema,
            started_ms,
            native: None,
        });
    }

    #[cfg(any(windows, test))]
    /// Records native completion metadata and context token capacity only for the matching active
    /// schema. Does not retain generated reasoning text.
    pub(super) fn observe_native(&self, schema: &str, response: &Value, context_tokens: u32) {
        let mut state = self.state();
        let Some(active) = state.active.as_mut().filter(|call| call.schema == schema) else {
            return;
        };
        let choice = &response["choices"][0];
        active.native = Some(NativeCompletion {
            context_tokens,
            finish_reason: match choice["finish_reason"].as_str() {
                Some("stop") => "stop",
                Some("length") => "length",
                Some("tool_calls") => "tool_calls",
                Some("content_filter") => "content_filter",
                _ => "unknown",
            },
            reasoning_observed: choice["message"]["reasoning_content"]
                .as_str()
                .is_some_and(|text| !text.trim().is_empty()),
            prompt_tokens: response["usage"]["prompt_tokens"].as_u64(),
            completion_tokens: response["usage"]["completion_tokens"].as_u64(),
        });
    }

    #[cfg(windows)]
    pub(super) fn observe_strata(&self, schema: &str, usage: &UsageReport) {
        let mut state = self.state();
        if let Some(active) = state.active.as_mut().filter(|call| call.schema == schema) {
            active.native = Some(NativeCompletion {
                context_tokens: crate::strata_runtime::CONTEXT_TOKENS,
                finish_reason: "stop",
                reasoning_observed: true,
                prompt_tokens: Some(usage.prompt_tokens),
                completion_tokens: Some(usage.completion_tokens),
            });
        }
    }

    fn finish_call(&self, result: &Result<(Value, UsageReport), InferenceError>) {
        let mut state = self.state();
        if let Some(call) = state.active.take() {
            let (outcome, failure, usage) = match result {
                Ok((_, usage)) => ("returned", None, Some(usage.clone())),
                Err(error) => ("failed", Some(super::inference_failure_kind(error)), None),
            };
            push_call(&mut state, call, self.elapsed_ms(), outcome, failure, usage);
        }
    }

    /// Idempotently marks workflow progress ended and records an unfinished active call as a
    /// worker-ended failure.
    pub(super) fn finish(&self) {
        let mut state = self.state();
        if state.ended_ms.is_some() {
            return;
        }
        let end = self.elapsed_ms();
        if let Some(call) = state.active.take() {
            push_call(&mut state, call, end, "failed", Some("worker_ended"), None);
        }
        state.ended_ms = Some(end);
    }

    /// Returns a progress snapshot containing phase, elapsed milliseconds, call counts, optional
    /// active call and bounded recent call evidence.
    pub(super) fn snapshot(&self) -> Value {
        let state = self.state();
        let elapsed_ms = state.ended_ms.unwrap_or_else(|| self.elapsed_ms());
        let active = state.active.as_ref().map(|call| {
            json!({"sequence":call.sequence,"schema":call.schema,"started_ms":call.started_ms,
                "elapsed_ms":elapsed_ms - call.started_ms})
        });
        json!({"phase":state.phase,"elapsed_ms":elapsed_ms,
            "phase_elapsed_ms":elapsed_ms - state.phase_started_ms,
            "calls_started":state.calls_started,"omitted_calls":state.omitted_calls,
            "active_call":active,"recent_calls":state.recent})
    }
}

fn push_call(
    state: &mut State,
    call: Call,
    end_ms: u64,
    outcome: &'static str,
    failure: Option<&'static str>,
    usage: Option<UsageReport>,
) {
    if state.recent.len() == RECENT_CALLS {
        state.recent.pop_front();
        state.omitted_calls += 1;
    }
    let elapsed_ms = end_ms - call.started_ms;
    state.recent.push_back(FinishedCall {
        call,
        elapsed_ms,
        outcome,
        failure,
        usage,
    });
}

fn describe_call(schema: &str) -> (&'static str, &'static str) {
    match schema {
        "fit_fact_selection" => ("fit_fact_selection", "selecting_evidence"),
        "fit_fact_cross_check" => ("fit_fact_cross_check", "selecting_evidence"),
        "job_fit" => ("job_fit", "building_rubric"),
        "fit_isolated_kind_check" => ("fit_isolated_kind_check", "building_rubric"),
        "fit_isolated_listing" => ("fit_isolated_listing", "building_rubric"),
        "fit_qualification_check" => ("fit_qualification_check", "checking_qualifications"),
        "fit_qualification_tiebreak" => ("fit_qualification_tiebreak", "checking_qualifications"),
        "fit_find_unknown_evidence" => ("fit_find_unknown_evidence", "checking_qualifications"),
        "fit_qualification_evidence" => ("fit_qualification_evidence", "checking_qualifications"),
        "fit_grouped_support_check" => {
            ("fit_grouped_support_check", "checking_grouped_requirements")
        }
        "fit_preference_comparison" => ("fit_preference_comparison", "checking_preferences"),
        "fit_preference_audit" => ("fit_preference_audit", "checking_preferences"),
        "fit_requirement_audit" => ("fit_requirement_audit", "auditing_rubric"),
        "fit_redundancy_review" => ("fit_redundancy_review", "auditing_rubric"),
        _ => ("other", "assessing"),
    }
}

pub(super) struct ObservedModel<'a> {
    pub(super) model: &'a mut dyn Inference,
    pub(super) progress: &'a Progress,
}

impl Inference for ObservedModel<'_> {
    fn advice_token_budget(&self) -> u32 {
        self.model.advice_token_budget()
    }

    fn set_context_tags(&mut self, tags: &[&str]) {
        self.model.set_context_tags(tags);
    }

    fn set_request_guard(
        &mut self,
        guard: std::sync::Arc<dyn Fn() -> Result<(), String> + Send + Sync>,
    ) {
        self.model.set_request_guard(guard);
    }

    fn probe(&mut self) -> Result<CapabilityReport, InferenceError> {
        self.model.probe()
    }

    fn generate_advice(
        &mut self,
        purpose: &str,
        prompt: &str,
        tokens: u32,
    ) -> Result<Option<(String, UsageReport)>, InferenceError> {
        self.model.generate_advice(purpose, prompt, tokens)
    }

    fn cancel(&mut self) -> Result<(), InferenceError> {
        self.model.cancel()
    }

    fn generate_structured(
        &mut self,
        schema: &str,
        prompt: &str,
        tokens: u32,
    ) -> Result<(Value, UsageReport), InferenceError> {
        self.progress.begin_call(schema);
        let result = self.model.generate_structured(schema, prompt, tokens);
        self.progress.finish_call(&result);
        result
    }

    fn generate_structured_with_schema(
        &mut self,
        name: &str,
        prompt: &str,
        tokens: u32,
        schema: &Value,
    ) -> Result<(Value, UsageReport), InferenceError> {
        self.progress.begin_call(name);
        let result = self
            .model
            .generate_structured_with_schema(name, prompt, tokens, schema);
        self.progress.finish_call(&result);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejected_native_reply_retains_only_timing_and_terminal_metadata() {
        struct Model<'a>(&'a Progress);

        impl Inference for Model<'_> {
            fn probe(&mut self) -> Result<CapabilityReport, InferenceError> {
                unreachable!()
            }

            fn generate_structured(
                &mut self,
                _: &str,
                _: &str,
                _: u32,
            ) -> Result<(Value, UsageReport), InferenceError> {
                unreachable!()
            }

            fn generate_structured_with_schema(
                &mut self,
                name: &str,
                prompt: &str,
                tokens: u32,
                schema: &Value,
            ) -> Result<(Value, UsageReport), InferenceError> {
                assert_eq!(name, "fit_qualification_evidence");
                assert_eq!(prompt, "fixture private prompt");
                assert_eq!(tokens, 600);
                assert_eq!(schema, &json!({"type":"object"}));
                let active = self.0.snapshot();
                assert_eq!(active["phase"], "checking_qualifications");
                assert_eq!(active["active_call"]["sequence"], 1);
                self.0.observe_native(
                    name,
                    &json!({"choices":[{"finish_reason":"length","message":{
                        "content":"fixture private content","reasoning_content":"fixture private reasoning"
                    }}],"usage":{"prompt_tokens":350,"completion_tokens":8192}}),
                    65_536,
                );
                Err(InferenceError::StructuredOutputFailed(
                    "fixture private error".into(),
                ))
            }
        }

        let progress = Progress::default();
        let mut model = Model(&progress);
        let mut observed = ObservedModel {
            model: &mut model,
            progress: &progress,
        };
        assert_eq!(
            observed
                .generate_structured_with_schema(
                    "fit_qualification_evidence",
                    "fixture private prompt",
                    600,
                    &json!({"type":"object"}),
                )
                .unwrap_err(),
            InferenceError::StructuredOutputFailed("fixture private error".into())
        );
        progress.finish();
        let trace = progress.snapshot();
        let call = &trace["recent_calls"][0];
        assert_eq!(call["outcome"], "failed");
        assert_eq!(call["failure"], "invalid_output");
        assert_eq!(call["native"]["finish_reason"], "length");
        assert_eq!(call["native"]["context_tokens"], 65_536);
        assert_eq!(call["native"]["reasoning_observed"], true);
        assert_eq!(call["native"]["completion_tokens"], 8192);
        assert!(trace["active_call"].is_null());
        assert!(!trace.to_string().contains("fixture private"));
        assert_eq!(progress.snapshot(), trace);
    }

    #[test]
    fn progress_bounds_history_and_counts_unfinished_calls() {
        let progress = Progress::default();
        let checked = Ok((
            json!({}),
            UsageReport {
                prompt_tokens: 12,
                completion_tokens: 35,
                wall_time_ms: 10,
            },
        ));
        for _ in 0..RECENT_CALLS {
            progress.begin_call("fit_grouped_support_check");
            progress.finish_call(&checked);
        }
        progress.begin_call("fit_requirement_audit");
        progress.finish();
        let trace = progress.snapshot();
        let calls = trace["recent_calls"].as_array().unwrap();
        assert_eq!(calls.len(), RECENT_CALLS);
        assert_eq!(trace["calls_started"], RECENT_CALLS + 1);
        assert_eq!(trace["omitted_calls"], 1);
        assert_eq!(calls[0]["sequence"], 2);
        assert_eq!(calls[0]["usage"]["completion_tokens"], 35);
        assert_eq!(calls.last().unwrap()["failure"], "worker_ended");
        assert_eq!(trace["phase"], "auditing_rubric");
    }
}
