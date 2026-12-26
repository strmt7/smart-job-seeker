//! Prefer the installed Qwen profile for a new workspace. Explicit Lite
//! paths are reserved for reproducing earlier measurements.
use crate::model_preferences::NativeSelection;
use std::ffi::OsStr;

#[cfg(windows)]
pub(crate) const MODEL: &str = "Qwen4-35B-A3B-Unbound-Compact";
const PROFILE: &str = "SJS_STRATA_PROFILE";

#[cfg(windows)]
pub(crate) fn explicit() -> Result<bool, String> {
    choose(std::env::var_os(PROFILE).as_deref(), None, false)
}

#[cfg(windows)]
pub(crate) fn installed_config() -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    if [
        "SJS_STRATA_ENGINE",
        "SJS_STRATA_PYTHON",
        "SJS_STRATA_PACK",
        "SJS_STRATA_VISION_DIR",
    ]
    .iter()
    .any(|key| std::env::var_os(key).is_some())
    {
        return None;
    }
    let explicit = std::env::var_os("SJS_STRATA_INSTALL");
    let directory = if let Some(path) = &explicit {
        PathBuf::from(path)
    } else {
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Strata/install")
    };
    let file = directory.join("strata-qwen4-35b-a3b-compact.json");
    (explicit.is_some() || file.try_exists().unwrap_or(true)).then_some(file)
}

fn choose(
    profile: Option<&OsStr>,
    task: Option<(&str, &OsStr)>,
    saved: bool,
) -> Result<bool, String> {
    for (name, value) in profile.map(|v| (PROFILE, v)).into_iter().chain(task) {
        if value != "1" {
            return Err(format!("Set {name} to 1 or leave it unset"));
        }
    }
    if saved && profile.is_some() {
        return Err("The Strata workspace profile conflicts with a saved model selection".into());
    }
    Ok(profile.is_some() || task.is_some())
}

/// The global profile respects stored preferences. Individual overrides
/// retain their existing behavior for isolated model comparisons.
pub(crate) fn selected(
    task: Option<&str>,
    choice: Option<&NativeSelection>,
) -> Result<bool, String> {
    let flag = task.and_then(|key| std::env::var_os(key).map(|value| (key, value)));
    let requested = choose(
        std::env::var_os(PROFILE).as_deref(),
        flag.as_ref().map(|(key, value)| (*key, value.as_os_str())),
        choice.is_some(),
    )?;
    #[cfg(windows)]
    if !requested && choice.is_none() {
        return Ok(installed_config().is_some());
    }
    Ok(requested)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_profile_is_explicit_and_never_ignores_invalid_or_saved_settings() {
        let on = OsStr::new("1");
        let bad = OsStr::new("0");
        assert!(!choose(None, None, false).unwrap());
        assert!(!choose(None, None, true).unwrap());
        assert!(choose(Some(on), None, false).unwrap());
        assert!(choose(None, Some(("task", on)), false).unwrap());
        assert!(choose(Some(on), Some(("task", on)), false).unwrap());
        assert!(choose(Some(on), None, true).is_err());
        assert!(choose(Some(on), Some(("task", bad)), false).is_err());
        assert!(choose(Some(bad), Some(("task", on)), false).is_err());
    }
}
