//! Normal-mode orchestration that selects Settings or the resident process.

use std::process::ExitCode;

use vibekey_settings::load_or_default_app_settings;
use vibekey_windows_runtime::find_runtime_window;

use crate::distribution::ExistingRuntimeAction;

pub(crate) fn run(check_update: bool) -> ExitCode {
    let settings = load_or_default_app_settings();

    if let Some(runtime_pid) = find_runtime_window() {
        return match crate::distribution::handle_existing_runtime(
            runtime_pid,
            settings.appearance.app_language,
        ) {
            ExistingRuntimeAction::OpenSettings => crate::settings_window::run(check_update),
            #[cfg(feature = "msix-distribution")]
            ExistingRuntimeAction::ShowConflict => ExitCode::FAILURE,
        };
    }

    if settings.general.show_settings_on_startup {
        crate::settings_window::run(check_update)
    } else {
        crate::resident::spawn();
        ExitCode::SUCCESS
    }
}
