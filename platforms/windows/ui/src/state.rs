//! Settings-window presentation state.

use vibekey_ipc::CompatibilitySnapshot;
use vibekey_settings::{
    SettingsSnapshot, ShortcutAction, ShortcutBinding, TextExpansionImportPreview,
};

#[cfg(feature = "standalone-distribution")]
pub(crate) use vibekey_updater::UpdateOperation;
pub(crate) use vibekey_updater::{UpdateAvailability, UpdateSnapshot};

/// Update observer state enriched with persisted presentation metadata.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct UpdateViewState {
    pub(crate) snapshot: UpdateSnapshot,
    pub(crate) last_successful_check_unix: Option<u64>,
    /// Whether this Settings session explicitly requested an update operation.
    pub(crate) status_visible: bool,
}

/// Result of a diagnostics file operation shown by the Support page.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum DiagnosticsActionState {
    #[default]
    Idle,
    ReportCreated,
    ReportCreatedEmpty,
    DataCleared,
    Error,
}

/// Runtime compatibility state used to derive passive Support warnings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CompatibilityViewState {
    /// Whether the first runtime snapshot read has completed.
    pub(crate) checked: bool,
    /// Whether the resident runtime responded to the latest read.
    pub(crate) runtime_available: bool,
    /// Latest privacy-safe compatibility snapshot returned by the runtime.
    pub(crate) snapshot: CompatibilitySnapshot,
}

/// Presentation state published by background import/export work.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum TextExpansionTransferState {
    #[default]
    Idle,
    ImportReady(TextExpansionImportPreview),
    Imported,
    Exported,
    Error,
}

/// Shell-owned state for the runtime-backed shortcut recorder dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ShortcutRecorderViewState {
    pub(crate) action: ShortcutAction,
    pub(crate) origin_page: crate::pages::AppPage,
    pub(crate) draft: ShortcutBinding,
    pub(crate) status: ShortcutRecorderStatus,
}

/// Current presentation shown by the shortcut recorder dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ShortcutRecorderStatus {
    Recording,
    Conflict { other_action: ShortcutAction },
    SystemConflict,
    Ready,
    RuntimeUnavailable,
}

/// Distribution-specific update destination rendered by the Support page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UpdateDelivery {
    #[cfg(feature = "standalone-distribution")]
    Installer,
    #[cfg(feature = "msix-distribution")]
    MicrosoftStore,
}

impl UpdateDelivery {
    pub(crate) fn current() -> Self {
        #[cfg(feature = "standalone-distribution")]
        {
            Self::Installer
        }
        #[cfg(feature = "msix-distribution")]
        {
            Self::MicrosoftStore
        }
    }
}

/// Initial state assembled by the native adapter before Reactor mounts.
pub(crate) struct SettingsWindowState {
    pub(crate) settings: SettingsSnapshot,
    pub(crate) legacy_install_detected: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cases_update_ui_state_defaults_and_update_delivery_matches_feature() {
        update_ui_state_defaults();
        update_delivery_matches_feature();
    }

    fn update_ui_state_defaults() {
        let state = UpdateSnapshot::default();
        assert_eq!(state.availability, UpdateAvailability::Unknown);
        assert_eq!(state.operation, vibekey_updater::UpdateOperation::Idle);
    }

    fn update_delivery_matches_feature() {
        let delivery = UpdateDelivery::current();
        #[cfg(feature = "standalone-distribution")]
        assert_eq!(delivery, UpdateDelivery::Installer);
        #[cfg(feature = "msix-distribution")]
        assert_eq!(delivery, UpdateDelivery::MicrosoftStore);
    }
}
