//! Distribution-specific startup and existing-runtime compatibility policy.

use vibekey_settings::AppLanguage;
#[cfg(feature = "standalone-distribution")]
use vibekey_windows_runtime::cleanup_update_cache;
#[cfg(feature = "msix-distribution")]
use vibekey_windows_runtime::{RuntimeOwner, classify_runtime_from_pid};
#[cfg(feature = "msix-distribution")]
use windows::Win32::{
    UI::WindowsAndMessaging::MB_ICONWARNING, UI::WindowsAndMessaging::MB_OK,
    UI::WindowsAndMessaging::MessageBoxW,
};
#[cfg(feature = "msix-distribution")]
use windows::core::HSTRING;

use crate::command::AppMode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExistingRuntimeAction {
    OpenSettings,
    #[cfg(feature = "msix-distribution")]
    ShowConflict,
}

pub(crate) fn initialize(mode: AppMode, updated: bool) {
    #[cfg(feature = "msix-distribution")]
    let _ = updated;

    #[cfg(feature = "msix-distribution")]
    if mode == AppMode::Normal {
        vibekey_windows_runtime::run_msix_migration();
    }

    #[cfg(feature = "standalone-distribution")]
    if mode == AppMode::Normal || updated {
        let _ = cleanup_update_cache();
    }
}

#[cfg(feature = "standalone-distribution")]
pub(crate) fn handle_existing_runtime(
    _runtime_pid: u32,
    _app_language: AppLanguage,
) -> ExistingRuntimeAction {
    // Standalone cannot reliably identify the other distribution. Opening
    // Settings avoids a false conflict for the common standalone case.
    ExistingRuntimeAction::OpenSettings
}

#[cfg(feature = "msix-distribution")]
pub(crate) fn handle_existing_runtime(
    runtime_pid: u32,
    app_language: AppLanguage,
) -> ExistingRuntimeAction {
    match existing_runtime_decision(classify_runtime_from_pid(runtime_pid).ok()) {
        ExistingRuntimeDecision::OpenSettings => ExistingRuntimeAction::OpenSettings,
        ExistingRuntimeDecision::ShowConflict(running) => {
            show_conflict_dialog(app_language, running);
            ExistingRuntimeAction::ShowConflict
        }
    }
}

#[cfg(feature = "msix-distribution")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExistingRuntimeDecision {
    OpenSettings,
    ShowConflict(&'static str),
}

#[cfg(feature = "msix-distribution")]
fn existing_runtime_decision(owner: Option<RuntimeOwner>) -> ExistingRuntimeDecision {
    match owner {
        Some(RuntimeOwner::Msix) => ExistingRuntimeDecision::OpenSettings,
        Some(RuntimeOwner::LegacyStandalone) => ExistingRuntimeDecision::ShowConflict("Standalone"),
        Some(RuntimeOwner::Unknown) | None => ExistingRuntimeDecision::ShowConflict("Unknown"),
    }
}

#[cfg(feature = "msix-distribution")]
fn show_conflict_dialog(app_language: AppLanguage, running: &str) {
    let (title, message) = match app_language {
        AppLanguage::English | AppLanguage::System => (
            format!("VibeKey {running} Already Running"),
            format!(
                "VibeKey {running} runtime is already active in the system tray.\n\n\
                Please quit the running instance from the tray before starting MSIX version."
            ),
        ),
        AppLanguage::Vietnamese => (
            format!("VibeKey {running} Đang Chạy"),
            format!(
                "VibeKey {running} runtime đang hoạt động trong khay hệ thống.\n\n\
                Vui lòng thoát phiên bản đang chạy từ khay hệ thống trước khi khởi động bản MSIX."
            ),
        ),
    };

    let title_wide = HSTRING::from(title);
    let message_wide = HSTRING::from(message);
    // The HSTRING values own valid UTF-16 buffers through this synchronous call.
    unsafe {
        let _ = MessageBoxW(None, &message_wide, &title_wide, MB_OK | MB_ICONWARNING);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "standalone-distribution")]
    #[test]
    fn standalone_opens_settings_for_an_existing_runtime() {
        assert_eq!(
            handle_existing_runtime(42, AppLanguage::English),
            ExistingRuntimeAction::OpenSettings
        );
    }

    #[cfg(feature = "msix-distribution")]
    #[test]
    fn msix_maps_runtime_ownership_to_compatibility_policy() {
        assert_eq!(
            existing_runtime_decision(Some(RuntimeOwner::Msix)),
            ExistingRuntimeDecision::OpenSettings
        );
        assert_eq!(
            existing_runtime_decision(Some(RuntimeOwner::LegacyStandalone)),
            ExistingRuntimeDecision::ShowConflict("Standalone")
        );
        assert_eq!(
            existing_runtime_decision(Some(RuntimeOwner::Unknown)),
            ExistingRuntimeDecision::ShowConflict("Unknown")
        );
        assert_eq!(
            existing_runtime_decision(None),
            ExistingRuntimeDecision::ShowConflict("Unknown")
        );
    }
}
