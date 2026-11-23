//! Read-only GPU memory observations. A sample does not reserve memory.
use serde_json::{json, Value};

#[cfg(any(windows, test))]
fn report(adapters: Vec<Value>, reported: usize) -> Value {
    let complete = reported == adapters.len()
        && !adapters.is_empty()
        && adapters.iter().all(|adapter| {
            let total = adapter["total_bytes"].as_u64();
            let used = adapter["used_bytes"].as_u64();
            matches!((total, used), (Some(total), Some(used)) if total > 0 && used <= total)
        });
    let state = if adapters.is_empty() {
        "unavailable"
    } else if complete {
        "sampled"
    } else {
        "incomplete"
    };
    json!({"state":state,"reported_adapters":reported,"adapters":adapters})
}

#[cfg(windows)]
pub fn sample() -> Value {
    use gpuviewer_core::{wddm::WddmBackend, GpuBackend};
    let Ok(mut backend) = WddmBackend::init() else {
        return report(vec![], 0);
    };
    let devices = backend.devices();
    let reported = devices.len();
    let mut adapters = Vec::new();
    for device in devices.iter().take(16) {
        let info = backend.static_info(device).ok();
        let dynamic = backend.refresh_dynamic(device).ok();
        let name = info
            .as_ref()
            .map(|value| value.name.chars().take(200).collect::<String>());
        adapters.push(json!({"name":name,"total_bytes":info.and_then(|value| value.mem_total_bytes),"used_bytes":dynamic.and_then(|value| value.mem_used_bytes)}));
    }
    report(adapters, reported)
}

#[cfg(not(windows))]
pub fn sample() -> Value {
    json!({"state":"unsupported","reported_adapters":0,"adapters":[]})
}

#[cfg(windows)]
fn process_memory_bytes(
    readings: &[(gpuviewer_core::wddm::pdh::ParsedInstance, f64)],
    pid: u32,
) -> Option<u64> {
    let mut bytes = None::<u64>;
    for (instance, value) in readings
        .iter()
        .filter(|(instance, _)| instance.pid == Some(pid))
    {
        if instance.luid.is_none()
            || !(0.0..u64::MAX as f64).contains(value)
            || value.fract() != 0.0
        {
            return None;
        }
        bytes = Some(bytes.unwrap_or(0).checked_add(*value as u64)?);
    }
    bytes
}

#[cfg(windows)]
fn process_memory_from_snapshot(
    snapshot: &gpuviewer_core::wddm::pdh::PdhSnapshot,
    pid: u32,
    owned_since_ms: u64,
    now_ms: u64,
) -> Option<crate::runtime_memory::GpuProcessMemory> {
    // The provider may reuse its cache for 250 ms. Exclude older frames,
    // including any observation from before the caller verified ownership.
    if snapshot.at_ms <= owned_since_ms || now_ms.checked_sub(snapshot.at_ms)? > 250 {
        return None;
    }
    let dedicated_bytes = process_memory_bytes(&snapshot.proc_dedicated, pid);
    let shared_bytes = process_memory_bytes(&snapshot.proc_shared, pid);
    (dedicated_bytes.is_some() || shared_bytes.is_some()).then_some(
        crate::runtime_memory::GpuProcessMemory {
            sampled_at_unix_ms: snapshot.at_ms,
            dedicated_bytes,
            shared_bytes,
        },
    )
}

#[cfg(windows)]
pub(crate) fn sample_process_memory(
    pid: u32,
    owned_since_ms: u64,
) -> Option<crate::runtime_memory::GpuProcessMemory> {
    let now_ms = gpuviewer_core::model::now_ms();
    let snapshot = gpuviewer_core::wddm::pdh::shared().snapshot(now_ms)?;
    process_memory_from_snapshot(&snapshot, pid, owned_since_ms, now_ms)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_or_inconsistent_memory_is_not_reported_complete() {
        assert_eq!(report(vec![], 0)["state"], "unavailable");
        assert_eq!(
            report(vec![json!({"total_bytes":100,"used_bytes":40})], 1)["state"],
            "sampled"
        );
        assert_eq!(
            report(vec![json!({"total_bytes":100,"used_bytes":null})], 1)["state"],
            "incomplete"
        );
        assert_eq!(
            report(vec![json!({"total_bytes":100,"used_bytes":101})], 1)["state"],
            "incomplete"
        );
        assert_eq!(
            report(vec![json!({"total_bytes":100,"used_bytes":40})], 2)["state"],
            "incomplete"
        );
    }

    #[cfg(windows)]
    #[test]
    fn process_memory_excludes_other_pids_and_preserves_missing_streams() {
        use gpuviewer_core::wddm::pdh::{parse_instance, PdhSnapshot};
        let reading = |name, bytes| (parse_instance(name).unwrap(), bytes);
        let mut snapshot = PdhSnapshot {
            at_ms: 1_000,
            proc_dedicated: vec![
                reading("pid_40_luid_0x0_0x1_phys_0", 780.0),
                reading("pid_40_luid_0x0_0x2_phys_0", 220.0),
                reading("pid_400_luid_0x0_0x1_phys_0", 9_000.0),
            ],
            proc_shared: vec![reading("pid_40_luid_0x0_0x1_phys_0", 0.0)],
            ..Default::default()
        };
        let sample = process_memory_from_snapshot(&snapshot, 40, 990, 1_010).unwrap();
        assert_eq!(sample.sampled_at_unix_ms, 1_000);
        assert_eq!(sample.dedicated_bytes, Some(1_000));
        assert_eq!(sample.shared_bytes, Some(0));
        assert!(process_memory_from_snapshot(&snapshot, 4, 990, 1_010).is_none());
        assert!(process_memory_from_snapshot(&snapshot, 40, 1_000, 1_010).is_none());
        assert!(process_memory_from_snapshot(&snapshot, 40, 990, 1_251).is_none());
        assert!(process_memory_from_snapshot(&snapshot, 40, 990, 999).is_none());
        snapshot.proc_shared[0].1 = -1.0;
        let sample = process_memory_from_snapshot(&snapshot, 40, 990, 1_010).unwrap();
        assert_eq!(sample.shared_bytes, None);
        snapshot.proc_dedicated.clear();
        assert!(process_memory_from_snapshot(&snapshot, 40, 990, 1_010).is_none());
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "requires a Windows host with GPU performance counters"]
    fn windows_gpu_sample_has_observed_memory() {
        let result = sample();
        assert_eq!(
            result["state"], "sampled",
            "GPU memory unavailable: {result}"
        );
        let adapters = result["adapters"].as_array().unwrap();
        assert!(adapters
            .iter()
            .any(|adapter| adapter["total_bytes"].as_u64().unwrap_or(0) > 0));
        if let Ok(expected) = std::env::var("WAYPOINT_GPU_EXPECTED_USED_BYTES") {
            let expected: u64 = expected.parse().unwrap();
            assert_eq!(adapters.len(), 1, "comparison requires a single adapter");
            let used = adapters[0]["used_bytes"].as_u64().unwrap();
            assert!(
                used.abs_diff(expected) <= 1024 * 1024 * 1024,
                "independent GPU samples differ by more than 1 GiB"
            );
        }
    }
}
