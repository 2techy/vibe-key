#[cfg(all(feature = "msix-distribution", feature = "standalone-distribution"))]
compile_error!("msix-distribution and standalone-distribution cannot be enabled together");

#[cfg(not(any(feature = "msix-distribution", feature = "standalone-distribution")))]
compile_error!("one distribution feature must be enabled");

mod adapters;
mod application;
mod config;
pub mod constants;
mod diagnostics;
mod error;
mod ipc;
mod language;
mod notify;
mod resident;
mod shortcut;
mod startup;
mod tray;
mod updaters;

pub use application::{ApplicationMetadata, application_version, initialize_application};
pub use config::RuntimeConfig;
pub use constants::*;
pub use diagnostics::{diagnostics_path, diagnostics_recorder};
pub use error::RuntimeError;
pub use ipc::{
    compatibility_snapshot_changed_message, read_runtime_snapshot, runtime_reload_settings_message,
    runtime_snapshot_path, settings_snapshot_changed_message, shortcut_recording_cancel_message,
    shortcut_recording_complete_message, shortcut_recording_start_message,
};
pub use language::language_config;
pub use notify::notify_already_running;
pub use resident::TypingRuntime;
pub use resident::platform::find_runtime_window;
#[cfg(feature = "msix-distribution")]
pub use resident::platform::{RuntimeOwner, classify_runtime_from_pid};
pub use shortcut::{
    ShortcutRecordingResult, SystemShortcutAvailability, SystemShortcutProbeError,
    pack_shortcut_recording_result, probe_system_shortcut, unpack_shortcut_recording_result,
};
pub use startup::{StartupChangeResult, StartupState, request_startup_change, startup_state};
pub use updaters::{
    CheckReport, CheckStatus, CheckTrigger, UpdateState, cached_state, check_updates,
};
#[cfg(feature = "standalone-distribution")]
pub use updaters::{
    UpdateError, UpdateInfo, cleanup_update_cache, download_update, verified_update,
    verify_installer_file,
};
#[cfg(feature = "msix-distribution")]
pub use updaters::{legacy_install_detected, run_msix_migration};
