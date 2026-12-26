//! Use the installed Muse Glimmer profile. Preserve prior choices in storage.
use crate::model_preferences::NativeSelection;
use std::ffi::OsStr;

const PROFILE: &str = "SJS_STRATA_PROFILE";

#[cfg(any(windows, test))]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Family {
    Qwen,
    Glimmer,
}

#[cfg(any(windows, test))]
impl Family {
    fn parse(value: Option<&OsStr>) -> Result<Self, String> {
        match value {
            None => Ok(Self::Glimmer),
            Some(id) if id == "qwen4-35b-a3b-compact" => Ok(Self::Qwen),
            Some(id) if id == "glimmer-gsq-rco-iq3_xxs" => Ok(Self::Glimmer),
            _ => Err("Unknown SJS_STRATA_MODEL. Select the installed Muse Glimmer profile".into()),
        }
    }

    #[cfg(windows)]
    pub(crate) fn registration(self) -> &'static str {
        match self {
            Self::Qwen => "qwen4-35b-a3b-compact",
            Self::Glimmer => "glimmer-gsq-rco-iq3_xxs",
        }
    }

    #[cfg(windows)]
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Qwen => "Qwen4-35B-A3B-Unbound-Compact",
            Self::Glimmer => "Muse-Glimmer-1.5-30B-GSQ-RCO-IQ3_XXS",
        }
    }

    #[cfg(windows)]
    pub(crate) fn display(self) -> &'static str {
        match self {
            Self::Qwen => "Qwen4 35B A3B Unbound Compact",
            Self::Glimmer => "Muse Glimmer 1.5 30B",
        }
    }
}

#[cfg(windows)]
pub(crate) fn family() -> Result<Family, String> {
    let family = Family::parse(std::env::var_os("SJS_STRATA_MODEL").as_deref())?;
    if family != Family::Glimmer {
        return Err(
            "This workspace requires Muse Glimmer. Clear SJS_STRATA_MODEL to use the default."
                .into(),
        );
    }
    Ok(family)
}

#[cfg(windows)]
pub(crate) fn explicit() -> Result<bool, String> {
    selected(None, None)
}

#[cfg(windows)]
pub(crate) fn installed_config() -> Result<Option<std::path::PathBuf>, String> {
    use std::path::PathBuf;
    let family = family()?;
    let explicit = std::env::var_os("SJS_STRATA_INSTALL");
    if [
        "SJS_STRATA_ENGINE",
        "SJS_STRATA_PYTHON",
        "SJS_STRATA_PACK",
        "SJS_STRATA_VISION_DIR",
    ]
    .iter()
    .any(|key| std::env::var_os(key).is_some())
    {
        return Err("Muse needs its installed Strata profile. Remove legacy Lite paths".into());
    }
    let directory = if let Some(path) = &explicit {
        PathBuf::from(path)
    } else if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        PathBuf::from(local).join("Strata/install")
    } else {
        return Err("Cannot locate the selected Strata installation".into());
    };
    let file = directory.join(format!("strata-{}.json", family.registration()));
    Ok(Some(file))
}

fn choose(profile: Option<&OsStr>, task: Option<(&str, &OsStr)>) -> Result<bool, String> {
    for (name, value) in profile.map(|v| (PROFILE, v)).into_iter().chain(task) {
        if value != "1" {
            return Err(format!("Set {name} to 1 or leave it unset"));
        }
    }
    Ok(profile.is_some() || task.is_some())
}

/// Keep historical selections in storage. Never switch models when Muse is missing.
pub(crate) fn selected(
    task: Option<&str>,
    _choice: Option<&NativeSelection>,
) -> Result<bool, String> {
    let flag = task.and_then(|key| std::env::var_os(key).map(|value| (key, value)));
    let requested = choose(
        std::env::var_os(PROFILE).as_deref(),
        flag.as_ref().map(|(key, value)| (*key, value.as_os_str())),
    )?;
    #[cfg(windows)]
    {
        let _ = requested;
        family()?;
        Ok(true)
    }
    #[cfg(not(windows))]
    Ok(requested)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_flags_and_keeps_muse_as_the_windows_default() {
        let on = OsStr::new("1");
        let bad = OsStr::new("0");
        assert!(!choose(None, None).unwrap());
        assert!(choose(Some(on), None).unwrap());
        assert!(choose(None, Some(("task", on))).unwrap());
        assert!(choose(Some(on), Some(("task", bad))).is_err());
        assert!(choose(Some(bad), Some(("task", on))).is_err());
        #[cfg(windows)]
        assert!(selected(None, None).unwrap());
    }

    #[test]
    fn family_rejects_empty_or_unknown_ids_and_never_uses_them_as_paths() {
        assert_eq!(Family::parse(None).unwrap(), Family::Glimmer);
        assert_eq!(
            Family::parse(Some(OsStr::new("glimmer-gsq-rco-iq3_xxs"))).unwrap(),
            Family::Glimmer
        );
        for id in ["", "../profile", "glimmer", "qwen4-35b-a3b-compact.json"] {
            assert!(Family::parse(Some(OsStr::new(id))).is_err());
        }
    }
}
