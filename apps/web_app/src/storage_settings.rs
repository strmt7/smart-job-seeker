//! Per-user pointer to the workspace. Changing it never moves existing data.
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const MAX_SETTING_BYTES: usize = 8192;

pub(crate) enum SettingReadError {
    Unreadable,
    TooLarge,
}

/// Reads up to the settings size limit from `path`. Returns None only when
/// the file does not exist.
/// # Errors
/// Distinguishes oversized files from other unreadable settings.
pub(crate) fn read_setting_bytes(path: &Path) -> Result<Option<Vec<u8>>, SettingReadError> {
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(SettingReadError::Unreadable),
    };
    let mut bytes = Vec::new();
    file.take(MAX_SETTING_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| SettingReadError::Unreadable)?;
    if bytes.len() > MAX_SETTING_BYTES {
        return Err(SettingReadError::TooLarge);
    }
    Ok(Some(bytes))
}

/// Returns the per-user directory that owns the saved workspace pointer.
/// # Errors
/// Neither APPDATA nor USERPROFILE is available.
pub fn control_dir() -> Result<PathBuf, String> {
    std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .map(|p| p.join("smart-job-seeker-control"))
        .ok_or_else(|| "User profile directory is unavailable".into())
}

/// Returns the default per-user data directory without creating it.
/// # Errors
/// Neither APPDATA nor USERPROFILE is available.
pub fn default_workspace() -> Result<PathBuf, String> {
    std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .map(|p| p.join("smart-job-seeker"))
        .ok_or_else(|| "User profile directory is unavailable".into())
}

/// Returns the explicit process workspace override, if supplied. This
/// reads rather than changes the persisted setting.
/// # Errors
/// The supplied environment value is not Unicode.
pub fn process_override() -> Result<Option<String>, String> {
    std::env::var_os("WAYPOINT_WORKSPACE_DIR")
        .map(|value| {
            value
                .into_string()
                .map_err(|_| "Workspace override is not valid Unicode".into())
        })
        .transpose()
}

/// Validates a selected folder `value` without creating or moving data.
/// # Errors
/// Rejects empty, oversized, relative, parent-traversing or non-folder paths.
fn checked(value: &str) -> Result<PathBuf, String> {
    if value.is_empty() || value.len() > 2048 || value.chars().any(char::is_control) {
        return Err("Enter an absolute folder path".into());
    }
    let path = PathBuf::from(value);
    if !path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err("Enter an absolute folder path without parent traversal".into());
    }
    if path.exists() && !path.is_dir() {
        return Err("The chosen path is not a folder".into());
    }
    Ok(path)
}

/// Returns the validated `override_path` when supplied, otherwise the saved
/// folder in `control`, falling back to `default` if no setting exists.
/// An explicit process override never changes the persisted preference.
/// # Errors
/// Returns invalid folder or unreadable saved setting errors.
pub fn load_with_override(
    control: &Path,
    default: &Path,
    override_path: Option<&str>,
) -> Result<PathBuf, String> {
    match override_path {
        Some(path) => checked(path),
        None => load_at(control, default),
    }
}

/// Reads the workspace pointer from `control`, returning `default` only
/// when the setting file is missing.
/// # Errors
/// Rejects unreadable, oversized or malformed settings and invalid paths.
pub fn load_at(control: &Path, default: &Path) -> Result<PathBuf, String> {
    let bytes = match read_setting_bytes(&control.join("workspace.json")) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return Ok(default.to_path_buf()),
        Err(SettingReadError::Unreadable) => return Err("Cannot read workspace setting".into()),
        Err(SettingReadError::TooLarge) => return Err("Workspace setting is too large".into()),
    };
    let value: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|_| "Workspace setting is invalid")?;
    checked(
        value["data_dir"]
            .as_str()
            .ok_or("Workspace setting is missing its folder")?,
    )
}

/// Validates `value` and atomically replaces the saved pointer in `control`.
/// Returns the configured path for the next restart, without creating the
/// destination, moving existing data or changing the active workspace.
/// # Errors
/// Returns invalid path or settings directory/write failures.
pub fn save_at(control: &Path, value: &str) -> Result<PathBuf, String> {
    let path = checked(value)?;
    std::fs::create_dir_all(control).map_err(|_| "Cannot create settings folder")?;
    let mut tmp =
        tempfile::NamedTempFile::new_in(control).map_err(|_| "Cannot write workspace setting")?;
    let data = serde_json::to_vec(&serde_json::json!({"data_dir":path.to_string_lossy()}))
        .map_err(|_| "Cannot encode workspace setting")?;
    tmp.write_all(&data)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|_| "Cannot write workspace setting")?;
    tmp.persist(control.join("workspace.json"))
        .map_err(|_| "Cannot save workspace setting")?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn setting_is_persistent_and_does_not_move_existing_data() {
        let root = tempfile::tempdir().unwrap();
        let control = root.path().join("control");
        let default = root.path().join("default");
        let selected = root.path().join("selected");
        assert_eq!(load_at(&control, &default).unwrap(), default);
        save_at(&control, selected.to_str().unwrap()).unwrap();
        assert_eq!(load_at(&control, &default).unwrap(), selected);
        assert!(!selected.exists());
        assert!(save_at(&control, "relative").is_err());
        let isolated = root.path().join("isolated");
        assert_eq!(
            load_with_override(&control, &default, Some(isolated.to_str().unwrap())).unwrap(),
            isolated
        );
        assert_eq!(
            load_with_override(&control, &default, None).unwrap(),
            selected
        );
        assert!(load_with_override(&control, &default, Some("relative")).is_err());
    }

    #[test]
    fn oversized_setting_requires_a_valid_replacement_before_opening() {
        let root = tempfile::tempdir().unwrap();
        let control = root.path().join("control");
        let default = root.path().join("default");
        let chosen = root.path().join("chosen");
        save_at(&control, chosen.to_str().unwrap()).unwrap();
        let path = control.join("workspace.json");
        let mut bytes = std::fs::read(&path).unwrap();
        bytes.resize(MAX_SETTING_BYTES, b' ');
        std::fs::write(&path, &bytes).unwrap();
        assert_eq!(load_at(&control, &default).unwrap(), chosen);
        bytes.push(b' ');
        std::fs::write(&path, &bytes).unwrap();
        assert_eq!(
            load_at(&control, &default).unwrap_err(),
            "Workspace setting is too large"
        );
        save_at(&control, chosen.to_str().unwrap()).unwrap();
        assert_eq!(load_at(&control, &default).unwrap(), chosen);
    }
}
