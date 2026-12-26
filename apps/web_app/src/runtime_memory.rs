//! Physical RAM admission and observations for Windows model and browser processes.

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

#[cfg(any(windows, test))]
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum InferenceMemoryRefusal {
    Unavailable,
    Pressure { available: u64, required: u64 },
}

#[cfg(any(windows, test))]
impl std::fmt::Display for InferenceMemoryRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        const MIB: u64 = 1024 * 1024;
        match *self {
            Self::Unavailable => {
                f.write_str("System memory could not be sampled reliably. Local inference paused.")
            }
            Self::Pressure {
                available,
                required,
            } => write!(
                f,
                "Local inference paused with {} MiB of system memory available. At least {} MiB is required to continue.",
                available / MIB,
                required.div_ceil(MIB)
            ),
        }
    }
}

/// Minimum free physical bytes for the 90% host ceiling, rounded up.
#[cfg(any(windows, test))]
pub(crate) fn reserve_bytes(total: u64) -> u64 {
    total.div_ceil(10)
}

/// Return the available physical bytes above the host reserve. This does
/// not measure Job commit, GPU memory, or the cost of loading a model.
/// # Errors
/// Reject inconsistent samples and readings already over the ceiling.
#[cfg(any(windows, test))]
pub(crate) fn headroom(available: u64, total: u64) -> Result<u64, InferenceMemoryRefusal> {
    if total == 0 || available > total {
        return Err(InferenceMemoryRefusal::Unavailable);
    }
    let required = reserve_bytes(total);
    available
        .checked_sub(required)
        .ok_or(InferenceMemoryRefusal::Pressure {
            available,
            required,
        })
}

/// Check current host pressure before requesting inference.
/// # Errors
/// Propagates an invalid or low physical memory sample.
#[cfg(windows)]
pub(crate) fn sample() -> Result<(), InferenceMemoryRefusal> {
    let mut system = sysinfo::System::new().map_err(|_| InferenceMemoryRefusal::Unavailable)?;
    system.refresh_memory();
    headroom(system.available_memory(), system.total_memory()).map(|_| ())
}

/// Check current host pressure for callers that report a user-facing error.
/// # Errors
/// Returns the reason inference must pause.
#[cfg(windows)]
pub(crate) fn check() -> Result<(), String> {
    sample().map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_ceiling_scales_and_rounds_up_without_overflow() {
        for total in [1, 101, 16 << 30, 64 << 30, 128 << 30, u64::MAX] {
            let required = total / 10 + u64::from(!total.is_multiple_of(10));
            assert_eq!(headroom(required, total), Ok(0));
            assert_eq!(headroom(total, total), Ok(total - required));
            assert_eq!(
                headroom(required - 1, total),
                Err(InferenceMemoryRefusal::Pressure {
                    available: required - 1,
                    required
                })
            );
        }
        for (free, total) in [(0, 0), (1, 0), (17, 16)] {
            assert_eq!(
                headroom(free, total),
                Err(InferenceMemoryRefusal::Unavailable)
            );
        }
    }
}
