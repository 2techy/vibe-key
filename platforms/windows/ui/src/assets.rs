//! Embedded and development-time visual assets used by Settings.

use std::path::PathBuf;

pub(crate) fn logo_path() -> PathBuf {
    installed_assets_root()
        .map(|root| root.join("icons").join("logo.png"))
        .filter(|path| path.is_file())
        .unwrap_or_else(|| source_assets_root().join("icons").join("logo.png"))
}

pub(crate) fn logo_uri() -> String {
    format!(
        "file:///{}",
        logo_path().to_string_lossy().replace('\\', "/")
    )
}

fn installed_assets_root() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()?
        .parent()
        .map(|directory| directory.join("assets"))
}

fn source_assets_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("..")
        .join("assets")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_logo_exists_for_development_builds() {
        assert!(
            source_assets_root()
                .join("icons")
                .join("logo.png")
                .is_file()
        );
    }
}
