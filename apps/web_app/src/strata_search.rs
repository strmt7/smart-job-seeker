//! Explicit Windows HIP profile for local search suggestions only.
use serde_json::{json, Value};
use std::{
    cell::Cell,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

const GIB: u64 = 1024u64.pow(3);
const MIB: u64 = 1024u64.pow(2);

fn path(key: &str) -> Result<PathBuf, String> {
    let path = std::env::var_os(key)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| format!("Set {key} to an absolute local path"))?;
    if !matches!(path.components().next(), Some(std::path::Component::Prefix(prefix))
        if matches!(prefix.kind(), std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)))
    {
        return Err("Use a local Windows drive for Strata".into());
    }
    Ok(path)
}

fn device(sample: &Value) -> Result<(u64, u64), String> {
    let card = &sample["adapters"][0];
    if sample["state"] != "sampled"
        || sample["reported_adapters"] != 1
        || card["name"] != "AMD Radeon RX 9070 XT"
    {
        return Err("This Strata profile needs one verified RX 9070 XT adapter".into());
    }
    let used = card["used_bytes"]
        .as_u64()
        .ok_or("Missing dedicated memory usage")?;
    let total = card["total_bytes"]
        .as_u64()
        .ok_or("Missing dedicated memory capacity")?
        .min(16 * GIB);
    if used.saturating_add(GIB) > total {
        return Err("Strata requires 1 GiB of dedicated memory in reserve".into());
    }
    Ok((used, total))
}

/// Generates search advice under a private process group with no network listener.
/// The caller applies the same privacy and phrase checks as other inference paths.
/// # Errors
/// Returns an explicit failure on missing assets, resource pressure, cancellation,
/// incomplete model output or failed teardown. Never tries a second model.
pub(super) fn run(prompt: &str, cancelled: &AtomicBool) -> Result<(Value, Value), String> {
    let python = path("SJS_STRATA_PYTHON")?;
    let engine = path("SJS_STRATA_ENGINE")?;
    let pack = path("SJS_STRATA_PACK")?;
    let (baseline, total) = device(&crate::gpu_resources::sample())?;
    let reserve = baseline.div_ceil(MIB) + 2304;
    let last = Cell::new(Instant::now());
    let peak = Cell::new(baseline);
    let check = || {
        crate::runtime_start::check_shutting_down()?;
        if cancelled.load(Ordering::Acquire) {
            return Err(super::STOPPED.into());
        }
        if last.get().elapsed() >= Duration::from_millis(500) {
            let (used, capacity) = device(&crate::gpu_resources::sample())?;
            if total != capacity {
                return Err("GPU capacity changed during search planning".into());
            }
            peak.set(peak.get().max(used));
            last.set(Instant::now());
        }
        Ok(())
    };
    let scratch = tempfile::Builder::new()
        .prefix("sjs-strata-")
        .tempdir()
        .map_err(|_| "Cannot create the Strata work folder")?;
    let script = scratch.path().join("strata_search.py");
    std::fs::write(&script, include_bytes!("strata_search.py"))
        .and_then(|_| {
            std::fs::write(
                scratch.path().join("local_model_worker.py"),
                include_bytes!("local_model_worker.py"),
            )
        })
        .map_err(|_| "Cannot stage the private Strata worker")?;
    let outcome = crate::private_inference::strata_worker(
        &python,
        &script,
        &json!({"engine":engine,"pack":pack,"prompt":prompt,"reserve_mib":reserve}),
        &check,
    );
    scratch
        .close()
        .map_err(|_| "Strata scratch cleanup failed")?;
    let mut result = outcome?;
    let mut receipt = result["inference"].take();
    if receipt["stopped"] != true
        || receipt["engine"] != "Strata"
        || receipt["context_tokens"] != 32768
        || receipt["reasoning_effort"] != "xhigh"
        || receipt["reasoning_present"] != true
    {
        return Err("Strata inference evidence was incomplete".into());
    }
    receipt["baseline_gpu_bytes"] = json!(baseline);
    receipt["peak_sampled_gpu_bytes"] = json!(peak.get());
    Ok((result["response"].take(), receipt))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn device_requires_a_known_single_adapter_and_headroom() {
        let mut sample = json!({"state":"sampled","reported_adapters":1,"adapters":[{"name":"AMD Radeon RX 9070 XT","total_bytes":16*GIB,"used_bytes":15*GIB}]});
        assert!(device(&sample).is_ok());
        sample["adapters"][0]["used_bytes"] = json!(15 * GIB + 1);
        assert!(device(&sample).is_err());
        sample["adapters"][0]["used_bytes"] = json!(0);
        sample["reported_adapters"] = json!(2);
        assert!(device(&sample).is_err());
    }
}
