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
mod hotkey;
mod injection;
mod ipc;
mod keyboard;
mod language;
mod latency;
mod notify;
mod recorder;
mod runtime;
mod startup;
mod tray;
mod updaters;

pub use application::{ApplicationMetadata, application_version, initialize_application};
pub use config::RuntimeConfig;
pub use constants::*;
pub use diagnostics::{diagnostics_path, diagnostics_recorder};
pub use error::RuntimeError;
pub use hotkey::{SystemShortcutAvailability, SystemShortcutProbeError, probe_system_shortcut};
pub use ipc::{
    compatibility_snapshot_changed_message, read_runtime_snapshot, runtime_reload_settings_message,
    runtime_snapshot_path, settings_snapshot_changed_message, shortcut_recording_cancel_message,
    shortcut_recording_complete_message, shortcut_recording_start_message,
};
pub use language::language_config;
pub use notify::notify_already_running;
pub use recorder::{
    ShortcutRecordingResult, pack_shortcut_recording_result, unpack_shortcut_recording_result,
};
pub use runtime::TypingRuntime;
pub use runtime::platform::find_runtime_window;
#[cfg(feature = "msix-distribution")]
pub use runtime::platform::{RuntimeOwner, classify_runtime_from_pid};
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
