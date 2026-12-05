//! Memory observations for the owned Windows model process tree.

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum RuntimeStopReason {
    HostMemory,
    RootUnavailable,
    OwnerReleased,
}

impl RuntimeStopReason {
    /// Returns the user-facing explanation for this owned runtime stop reason.
    pub(crate) fn message(self) -> &'static str {
        match self {
            Self::HostMemory => "The owned runtime stopped to preserve host RAM",
            Self::RootUnavailable => "Runtime root exited or its identity could not be verified",
            Self::OwnerReleased => "Runtime owner was released",
        }
    }
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct RuntimeMemory {
    pub(crate) job_commit_limit_bytes: u64,
    pub(crate) peak_job_commit_bytes: Option<u64>,
    pub(crate) minimum_sampled_host_free_bytes: u64,
    pub(crate) host_reserve_bytes: u64,
    pub(crate) host_sample_count: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) stop_reason: Option<RuntimeStopReason>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) gpu_process_sample: Option<GpuProcessMemory>,
}

/// One WDDM observation of the owned model process across its GPU adapters.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct GpuProcessMemory {
    pub(crate) sampled_at_unix_ms: u64,
    pub(crate) dedicated_bytes: Option<u64>,
    pub(crate) shared_bytes: Option<u64>,
}
