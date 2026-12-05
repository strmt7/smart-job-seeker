//! Bounded private native-response evidence for saved-copy contact planning.
//! No prompt, context tokens, request headers or unknown runtime fields are kept.
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
const RECORDS: usize = 16;
const RESPONSE_BYTES: usize = 8192;
const SERIALIZED_BYTES: usize = 64 * 1024;
#[derive(Default)]
struct State {
    records: Vec<Value>,
    bytes: usize,
    omitted: u64,
}
#[derive(Clone, Default)]
pub(crate) struct Capture(Arc<Mutex<State>>);
impl Capture {
    #[cfg(test)]
    pub(crate) fn observe(&self, schema: &str, native: &Value, request: &Value) {
        let thinking = native["thinking"].as_str();
        let mut record = json!({"done":native["done"].as_bool(),
            "done_reason":native["done_reason"].as_str().map(|s|s.chars().take(64).collect::<String>()),
            "thinking_bytes":thinking.map(str::len),
            "thinking_observed":thinking.is_some_and(|s|!s.trim().is_empty())});
        let decoding: serde_json::Map<String, Value> = [
            "temperature",
            "top_p",
            "top_k",
            "min_p",
            "presence_penalty",
            "repeat_penalty",
            "seed",
            "num_predict",
            "num_ctx",
        ]
        .into_iter()
        .filter_map(|field| {
            let value = &request["options"][field];
            value.is_number().then(|| (field.into(), value.clone()))
        })
        .collect();
        let thinking = match &request["think"] {
            value @ Value::Bool(_) => value.clone(),
            value @ Value::String(text)
                if matches!(
                    text.as_str(),
                    "minimal" | "low" | "medium" | "high" | "xhigh" | "max"
                ) =>
            {
                value.clone()
            }
            _ => Value::Null,
        };
        record["request"] = json!({
            "sha256":serde_json::to_vec(request).ok().map(|bytes|waypoint_domain::sha256_hex(&bytes)),
            "prompt_sha256":request["prompt"].as_str().map(|text|waypoint_domain::sha256_hex(text.as_bytes())),
            "requested_decoding":decoding,
            "requested_thinking":thinking,
        });
        for key in [
            "eval_count",
            "prompt_eval_count",
            "total_duration",
            "load_duration",
            "eval_duration",
            "prompt_eval_duration",
        ] {
            record[key] = json!(native[key].as_u64());
        }
        self.retain(schema, native["response"].as_str(), record);
    }

    #[cfg(any(windows, test))]
    /// Retains bounded llama.cpp completion and request metadata for the supplied schema and
    /// context-token count, using digests for request and prompt instead of retaining their text.
    pub(crate) fn observe_llama_cpp(
        &self,
        schema: &str,
        native: &Value,
        request: &Value,
        context: u32,
    ) {
        let choice = &native["choices"][0];
        let stop = choice["finish_reason"].as_str();
        let thinking = choice["message"]["reasoning_content"].as_str();
        let record = json!({"engine":"llama.cpp","done":stop.is_some_and(|s|matches!(s,"stop"|"tool_calls")),
            "done_reason":stop.map(|s|s.chars().take(64).collect::<String>()),
            "thinking_bytes":thinking.map(str::len),"thinking_observed":thinking.is_some_and(|s|!s.trim().is_empty()),
            "eval_count":native["usage"]["completion_tokens"].as_u64(),
            "prompt_eval_count":native["usage"]["prompt_tokens"].as_u64(),
            "request":{"sha256":serde_json::to_vec(request).ok().map(|bytes|waypoint_domain::sha256_hex(&bytes)),
                "prompt_sha256":request["messages"][0]["content"].as_str().map(|s|waypoint_domain::sha256_hex(s.as_bytes())),
                "requested_decoding":{"num_ctx":context,"num_predict":request["max_tokens"].as_u64()},
                "requested_thinking":request["reasoning_effort"].as_str().map(|s|s.chars().take(24).collect::<String>())}});
        self.retain(schema, choice["message"]["content"].as_str(), record);
    }

    fn retain(&self, schema: &str, response: Option<&str>, mut record: Value) {
        let Ok(mut state) = self.0.lock() else { return };
        if state.records.len() == RECORDS {
            state.omitted = state.omitted.saturating_add(1);
            return;
        }
        let prefix = response.map(|s| {
            let mut end = s.len().min(RESPONSE_BYTES);
            while !s.is_char_boundary(end) {
                end -= 1;
            }
            &s[..end]
        });
        record["schema"] = json!(schema.chars().take(96).collect::<String>());
        record["response"] = json!(prefix);
        record["response_bytes"] = json!(response.map(str::len));
        record["response_sha256"] =
            json!(response.map(|s| waypoint_domain::sha256_hex(s.as_bytes())));
        record["response_truncated"] =
            json!(response.is_some_and(|s| s.len() > prefix.unwrap_or("").len()));
        let mut bytes = record.to_string().len();
        if bytes > SERIALIZED_BYTES - state.bytes {
            record["response"] = Value::Null;
            record["response_truncated"] = json!(response.is_some());
            record["response_omitted"] = json!("serialized_budget");
            bytes = record.to_string().len();
        }
        if bytes > SERIALIZED_BYTES - state.bytes {
            state.omitted = state.omitted.saturating_add(1);
            return;
        }
        state.bytes += bytes;
        state.records.push(record);
    }

    #[cfg(any(windows, test))]
    /// Returns the last retained completion summary, including requested and observed reasoning
    /// indicators and token counts; None when unavailable.
    pub(crate) fn last_completion(&self) -> Option<Value> {
        let state = self.0.lock().ok()?;
        let row = state.records.last()?;
        Some(
            json!({"engine":row["engine"],"thinking_requested":row["request"]["requested_thinking"],
            "thinking_observed":row["thinking_observed"], "context_tokens":row["request"]["requested_decoding"]["num_ctx"],
            "output_budget":row["request"]["requested_decoding"]["num_predict"],
            "done":row["done"],"done_reason":row["done_reason"],"output_tokens":row["eval_count"]}),
        )
    }
    /// Returns a snapshot of retained native-generation diagnostics and omission and budget
    /// counts, or an unavailable state.
    pub(crate) fn finish(&self) -> Value {
        match self.0.lock() {
            Ok(state) => {
                json!({"status":"retained","scope":"native_generation_without_prompt_or_context","records":state.records,"omitted_records":state.omitted,"record_limit":RECORDS,"response_byte_limit":RESPONSE_BYTES,"serialized_records_byte_limit":SERIALIZED_BYTES})
            }
            Err(_) => json!({"status":"unavailable","reason":"diagnostic_lock_unavailable"}),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_response_and_completion_are_retained_without_private_context() {
        let capture = Capture::default();
        let native = json!({"response":"{broken","done":true,"done_reason":"length","eval_count":512,"thinking":"private internal text","context":[1,2,3],"prompt":"private prompt","headers":{"secret":"must not retain"}});
        let request = json!({"prompt":"private request prompt","think":"max",
            "options":{"temperature":0.7,"num_ctx":16384,"unrecognized":"private option"}});
        capture.observe("form_mapping", &native, &request);
        let value = capture.finish();
        let row = &value["records"][0];
        assert_eq!(row["response"], "{broken");
        assert_eq!(row["done_reason"], "length");
        assert_eq!(row["eval_count"], 512);
        assert_eq!(
            row["response_sha256"],
            waypoint_domain::sha256_hex(b"{broken")
        );
        assert_eq!(
            row["request"]["sha256"],
            waypoint_domain::sha256_hex(&serde_json::to_vec(&request).unwrap())
        );
        assert_eq!(
            row["request"]["prompt_sha256"],
            waypoint_domain::sha256_hex(b"private request prompt")
        );
        assert_eq!(
            row["request"]["requested_decoding"],
            json!({"temperature":0.7,"num_ctx":16384})
        );
        assert_eq!(row["request"]["requested_thinking"], "max");
        for secret in [
            "private internal text",
            "private prompt",
            "must not retain",
            "context",
            "private request prompt",
            "private option",
        ] {
            assert!(!value["records"].to_string().contains(secret));
        }
    }
    #[test]
    fn llama_cpp_diagnostics_keep_failed_native_stop_and_effort_without_reasoning_text() {
        let capture = Capture::default();
        let native = json!({"choices":[{"finish_reason":"length","message":{"content":"partial answer",
            "reasoning_content":"private reasoning"}}],"usage":{"prompt_tokens":40,"completion_tokens":8192}});
        let request = json!({"messages":[{"role":"user","content":"private prompt"}],
            "reasoning_effort":"xhigh","max_tokens":8192});
        capture.observe_llama_cpp("recorded_section_intent", &native, &request, 65536);
        let result = capture.finish();
        let row = &result["records"][0];
        assert_eq!(row["response"], "partial answer");
        assert_eq!(row["prompt_eval_count"], 40);
        assert_eq!(
            row["request"]["sha256"],
            waypoint_domain::sha256_hex(&serde_json::to_vec(&request).unwrap())
        );
        assert_eq!(
            capture.last_completion().unwrap(),
            json!({"engine":"llama.cpp","thinking_requested":"xhigh",
            "thinking_observed":true,"context_tokens":65536,"output_budget":8192,"done":false,
            "done_reason":"length","output_tokens":8192})
        );
        let saved = result.to_string();
        assert!(!saved.contains("private reasoning") && !saved.contains("private prompt"));
    }
    #[test]
    fn diagnostic_bytes_records_and_utf8_are_bounded_without_changing_native_input() {
        let capture = Capture::default();
        let native = json!({"response":"é".repeat(12000),"done":false});
        let original = native.clone();
        for _ in 0..RECORDS + 3 {
            capture.observe("form_mapping", &native, &Value::Null);
        }
        let result = capture.finish();
        let rows = result["records"].as_array().unwrap();
        assert!(!rows.is_empty() && rows.len() <= RECORDS);
        assert_eq!(
            rows.len() as u64 + result["omitted_records"].as_u64().unwrap(),
            (RECORDS + 3) as u64
        );
        assert_eq!(native, original);
        assert!(rows.iter().all(|r| r["response_truncated"] == true));
        assert!(rows
            .iter()
            .filter_map(|r| r["response"].as_str())
            .all(|s| s.len() <= RESPONSE_BYTES));
        assert!(rows.iter().map(|r| r.to_string().len()).sum::<usize>() <= SERIALIZED_BYTES);
        assert!(rows
            .iter()
            .any(|r| r["response_omitted"] == "serialized_budget"));
    }
}
