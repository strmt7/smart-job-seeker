//! Explicit local presets; unknown models retain the generic adapter contract.
use serde_json::{json, Value};

pub const DEFAULT_MODEL: &str = "smart-jobseeker/qwen3.8:27b-ud-q3_k_xl";
/// Adapter ceiling, not a claim that a model or host can serve this context.
/// Each caller must verify native capacity, actual allocation and host headroom.
pub const MAX_CONTEXT_TOKENS: u32 = 262_144;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenerationProfile {
    Generic,
    Qwen38,
}

/// Resolve an effort from the native model metadata. A named control takes
/// precedence over the boolean toggle, which can select the runtime default.
pub fn maximum_thinking(details: &Value) -> Result<Value, String> {
    let capable = details["capabilities"]
        .as_array()
        .is_some_and(|items| items.iter().any(|item| item == "thinking"));
    let Some(values) = details.pointer("/thinking/values") else {
        return Ok(json!(capable));
    };
    let values = values
        .as_array()
        .filter(|values| {
            values
                .iter()
                .all(|value| value.is_boolean() || value.is_string())
        })
        .ok_or("The local runtime returned invalid thinking controls")?;
    let names: std::collections::BTreeSet<_> = values
        .iter()
        .filter_map(Value::as_str)
        .filter(|name| !matches!(*name, "off" | "none"))
        .collect();
    if let Some(name) = names
        .first()
        .filter(|name| names.len() == 1 && !name.is_empty())
    {
        return Ok(json!(name));
    }
    let mut selected = None;
    for name in names {
        let rank = match name {
            "minimal" => 1,
            "low" => 2,
            "medium" => 3,
            "high" => 4,
            "xhigh" => 5,
            "max" => 6,
            _ => {
                return Err(
                    "The local runtime did not identify the order of its named thinking levels"
                        .into(),
                )
            }
        };
        if selected.is_none_or(|(higher, _)| rank > higher) {
            selected = Some((rank, name));
        }
    }
    if let Some((_, name)) = selected {
        return Ok(json!(name));
    }
    let enabled = values.contains(&Value::Bool(true));
    if capable && !enabled {
        return Err("The local runtime reports thinking but exposes no enabled level".into());
    }
    Ok(json!(enabled))
}

/// Allocation options for a runner launched and guarded by the caller.
/// Generation must carry the same options as preload.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct OwnedRunnerOptions {
    num_ctx: u32,
    num_batch: u32,
    num_thread: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    num_gpu: Option<u32>,
    // This is a server launch setting, not an option to send to Ollama's API.
    #[serde(skip)]
    kv_cache_type: Option<&'static str>,
}

impl OwnedRunnerOptions {
    pub fn for_profile(profile: GenerationProfile) -> Self {
        Self {
            num_ctx: match profile {
                GenerationProfile::Generic => profile.context_tokens(),
                GenerationProfile::Qwen38 => 65_536,
            },
            num_batch: 128,
            num_thread: 2,
            num_gpu: (profile == GenerationProfile::Generic).then_some(999),
            kv_cache_type: (profile == GenerationProfile::Qwen38).then_some("q8_0"),
        }
    }

    pub fn context_tokens(self) -> u32 {
        self.num_ctx
    }

    pub fn kv_cache_type(self) -> Option<&'static str> {
        self.kv_cache_type
    }

    pub fn bind(self, options: &mut Value, resident_context: u32) -> Result<(), String> {
        if resident_context != self.num_ctx {
            return Err("The private model context differs from the admitted runner".into());
        }
        let options = options
            .as_object_mut()
            .ok_or("Invalid generation options")?;
        options.insert("num_ctx".into(), json!(self.num_ctx));
        options.insert("num_batch".into(), json!(self.num_batch));
        options.insert("num_thread".into(), json!(self.num_thread));
        if let Some(layers) = self.num_gpu {
            options.insert("num_gpu".into(), json!(layers));
        } else {
            options.remove("num_gpu");
        }
        Ok(())
    }
}

/// Keep the request's original context through native rendering and generation.
/// The caller can explicitly repack evidence or re-admit a larger runner.
pub fn preserve_completion_context(request: &mut Value) {
    request["truncate"] = false.into();
    request["shift"] = false.into();
}

impl GenerationProfile {
    pub fn for_model(name: &str) -> Self {
        if name == DEFAULT_MODEL {
            Self::Qwen38
        } else {
            Self::Generic
        }
    }

    /// Startup context when the server's cache configuration is independent.
    pub fn context_tokens(self) -> u32 {
        match self {
            Self::Generic => 4096,
            Self::Qwen38 => 32_768,
        }
    }

    pub fn max_cpu_offload_bytes(self) -> u64 {
        (match self {
            Self::Generic => 2,
            // Allow automatic placement to accommodate a busy 16 GiB GPU.
            // Host admission, aggregate process limits and live RAM checks
            // remain independent; this ceiling is not a RAM reservation.
            Self::Qwen38 => 6,
        }) * 1024u64.pow(3)
    }

    pub fn startup_overhead_percent(self) -> u64 {
        match self {
            Self::Generic => 20,
            Self::Qwen38 => 10,
        }
    }

    /// Total native generation limit, including thinking and the final answer.
    /// Allocation and deadlines still come from the admitted runner and task.
    pub fn generation_budget(self, requested: u32, thinking: bool) -> u32 {
        if !thinking {
            return requested;
        }
        requested.max(match self {
            Self::Generic => 2048,
            Self::Qwen38 => 8192,
        })
    }

    /// `budget` remains the complete native generation limit, never an
    /// unreported extra reasoning allowance on top of a caller's token budget.
    pub fn options(self, thinking: bool, budget: u32) -> Value {
        match self {
            Self::Generic => json!({"num_predict":budget,"temperature":0.0}),
            Self::Qwen38 => json!({"num_predict":budget,"temperature":if thinking {1.0} else {0.7},
                "top_p":if thinking {0.95} else {0.8},"top_k":20,"min_p":0.0,
                "presence_penalty":if thinking {0.0} else {1.5},"repeat_penalty":1.0}),
        }
    }

    pub fn validate_details(self, details: &Value) -> Result<(), String> {
        if self == Self::Generic {
            return Ok(());
        }
        let capabilities = details["capabilities"].as_array();
        if details["renderer"] != "qwen3.8"
            || details["parser"] != "qwen3.5"
            || !capabilities.is_some_and(|items| {
                ["vision", "thinking", "tools"]
                    .iter()
                    .all(|required| items.iter().any(|item| item.as_str() == Some(*required)))
            })
            || !maximum_thinking(details).is_ok_and(|effort| effort == "xhigh" || effort == "max")
        {
            return Err("The default Qwen model needs its native vision, tool and highest-effort reasoning configuration; install or repair it in Settings".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_profile_keeps_other_models_generic_and_bounds_generation() {
        assert_eq!(
            GenerationProfile::for_model(DEFAULT_MODEL),
            GenerationProfile::Qwen38
        );
        assert_eq!(
            GenerationProfile::for_model("future-model:vision"),
            GenerationProfile::Generic
        );
        let qwen = GenerationProfile::Qwen38;
        assert_eq!(qwen.generation_budget(128, true), 8192);
        assert_eq!(qwen.generation_budget(128, false), 128);
        assert_eq!(qwen.context_tokens(), 32_768);
        let owned = OwnedRunnerOptions::for_profile(qwen);
        assert_eq!(owned.context_tokens(), 65_536);
        assert_eq!(owned.kv_cache_type(), Some("q8_0"));
        assert_eq!(
            serde_json::to_value(owned).unwrap(),
            json!({"num_ctx":65_536,"num_batch":128,"num_thread":2})
        );
        let generic = OwnedRunnerOptions::for_profile(GenerationProfile::Generic);
        assert_eq!(generic.context_tokens(), 4096);
        assert_eq!(generic.kv_cache_type(), None);
        assert_eq!(qwen.max_cpu_offload_bytes(), 6 * 1024u64.pow(3));
        assert_eq!(
            GenerationProfile::Generic.max_cpu_offload_bytes(),
            2 * 1024u64.pow(3)
        );
        assert_eq!(qwen.options(true, 4096)["num_predict"], 4096);
        assert_eq!(qwen.options(true, 4096)["temperature"], 1.0);
        assert_eq!(qwen.options(false, 256)["num_predict"], 256);
        assert_eq!(qwen.options(false, 256)["presence_penalty"], 1.5);
    }
    #[test]
    fn named_thinking_beats_default_and_uses_exact_supported_level() {
        for (values, expected) in [
            (json!([false, "xhigh", "low", "medium"]), json!("xhigh")),
            (json!(["low", "max", "xhigh", true]), json!("max")),
            (json!([false, true]), json!(true)),
            (json!([false]), json!(false)),
            (json!([false, "extended"]), json!("extended")),
        ] {
            assert_eq!(
                maximum_thinking(&json!({"thinking":{"values":values,"default":"medium"}}))
                    .unwrap(),
                expected
            );
        }
        for details in [
            json!({"thinking":{"values":["deep","more"]}}),
            json!({"thinking":{"values":["max","deep"]}}),
            json!({"capabilities":["thinking"],"thinking":{"values":[false]}}),
            json!({"capabilities":["thinking"],"thinking":{"values":"xhigh"}}),
        ] {
            assert!(maximum_thinking(&details).is_err());
        }
        assert_eq!(
            maximum_thinking(&json!({"capabilities":["thinking"]})).unwrap(),
            true
        );
    }
    #[test]
    fn advertised_capabilities_without_native_controls_do_not_qualify_default() {
        let valid = json!({"renderer":"qwen3.8","parser":"qwen3.5","capabilities":["vision","thinking","tools"],"thinking":{"values":[false,"low","medium","xhigh"]}});
        assert!(GenerationProfile::Qwen38.validate_details(&valid).is_ok());
        let mut maximum = valid.clone();
        maximum["thinking"]["values"] = json!([false, "low", "medium", "max"]);
        assert!(GenerationProfile::Qwen38.validate_details(&maximum).is_ok());
        for key in ["renderer", "parser", "capabilities", "thinking"] {
            let mut wrong = valid.clone();
            wrong.as_object_mut().unwrap().remove(key);
            assert!(GenerationProfile::Qwen38.validate_details(&wrong).is_err());
        }
        assert!(GenerationProfile::Generic
            .validate_details(&json!({}))
            .is_ok());
    }
}
