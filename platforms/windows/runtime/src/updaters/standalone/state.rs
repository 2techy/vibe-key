use std::{fs, path::PathBuf};

use super::UpdateError;

pub(super) fn update_cache_dir() -> Result<PathBuf, UpdateError> {
    let root = std::env::var_os("LOCALAPPDATA").ok_or(UpdateError::CacheUnavailable)?;
    Ok(PathBuf::from(root).join("VibeKey").join("updates"))
}

pub fn cleanup_update_cache() -> Result<(), UpdateError> {
    let directory = update_cache_dir()?;
    let Ok(entries) = fs::read_dir(&directory) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let is_installer = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with("VibeKey-") && name.ends_with("-Setup.exe"));
        if is_installer {
            let _ = fs::remove_file(path);
        }
    }
    Ok(())
}
