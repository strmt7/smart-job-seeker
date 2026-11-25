//! Default native selection and maximum supported context.
pub const DEFAULT_MODEL: &str = "smart-jobseeker/qwen3.8:27b-ud-q3_k_xl";
/// Adapter ceiling, not a claim that a model or host can serve this context.
/// Each caller must verify native capacity, actual allocation and host headroom.
pub const MAX_CONTEXT_TOKENS: u32 = 262_144;
