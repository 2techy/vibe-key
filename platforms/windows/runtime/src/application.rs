//! Commands and process-wide metadata for the Windows application.

use std::sync::OnceLock;

/// Command dispatched by the resident Windows message loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RuntimeCommand {
    /// Switch between Vietnamese and English input modes.
    ToggleInputMode,
    /// Load and apply a newer revision from the settings repository.
    ReloadSettings,
    /// Open or focus the settings window.
    OpenSettings,
    /// Start a distribution-appropriate manual update action.
    CheckForUpdates,
    /// Shut down the resident runtime.
    Exit,
}

/// Immutable identity of the Windows application supplied by the executable.
///
/// Internal crates use technical package versions. Subsystems that expose the
/// product version obtain it from this metadata.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApplicationMetadata {
    version: &'static str,
}

impl ApplicationMetadata {
    /// Creates metadata for the application package being executed.
    pub const fn new(version: &'static str) -> Self {
        Self { version }
    }

    /// Returns the user-visible application version.
    pub const fn version(self) -> &'static str {
        self.version
    }
}

static APPLICATION: OnceLock<ApplicationMetadata> = OnceLock::new();

/// Initializes application metadata for the current process.
///
/// Repeating initialization with the same metadata is harmless. A different
/// value is rejected so every runtime and UI subsystem observes one identity.
pub fn initialize_application(metadata: ApplicationMetadata) -> bool {
    match APPLICATION.set(metadata) {
        Ok(()) => true,
        Err(metadata) => APPLICATION.get() == Some(&metadata),
    }
}

/// Returns the application version injected by the executable.
pub fn application_version() -> Option<&'static str> {
    APPLICATION.get().copied().map(ApplicationMetadata::version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_identical_initialization_is_accepted() {
        let metadata = ApplicationMetadata::new("1.8.2");
        assert!(initialize_application(metadata));
        assert!(initialize_application(metadata));
        assert_eq!(application_version(), Some("1.8.2"));
    }
}
