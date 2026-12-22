//! Native Windows bootstrap and adapters hidden behind the effects facade.

use vibekey_settings::load_or_default_settings_snapshot;

use crate::state::SettingsWindowState;

pub(crate) mod diagnostics;
pub(crate) mod interop;
pub(crate) mod main_window;
pub(crate) mod settings_sync;
pub(crate) mod shortcut_recorder;
pub(crate) mod system;
pub(crate) mod update;
pub(crate) mod window_config;

pub(crate) fn run_app() {
    let settings = load_or_default_settings_snapshot();
    diagnostics::initialize(settings.settings.diagnostics.enabled);
    let worker = match settings_sync::SettingsWorker::start(settings.clone()) {
        Ok(worker) => Some(worker),
        Err(error) => {
            eprintln!("Failed to start VibeKey settings worker: {error}");
            None
        }
    };
    settings_sync::ensure_runtime_started();
    settings_sync::notify_runtime_with_retry();
    #[cfg(feature = "msix-distribution")]
    let legacy_install_detected = vibekey_windows_runtime::legacy_install_detected();
    #[cfg(feature = "standalone-distribution")]
    let legacy_install_detected = false;
    let state = SettingsWindowState {
        settings,
        legacy_install_detected,
    };
    if main_window::run_main_window(state).is_err() {
        diagnostics::record(vibekey_diagnostics::DiagnosticEvent::new(
            vibekey_diagnostics::DiagnosticDomain::Runtime,
            vibekey_diagnostics::DiagnosticOperation::OpenSettings,
            vibekey_diagnostics::DiagnosticState::Failed,
        ));
    }
    if let Some(worker) = worker {
        worker.finish();
    }
    diagnostics::shutdown();
}
