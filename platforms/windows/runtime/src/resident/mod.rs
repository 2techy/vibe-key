//! Resident process entry point and controls for the runtime thread.

mod message_loop;
pub(crate) mod platform;
mod session_notifications;
mod settings_worker;

use vibekey_diagnostics::{
    DiagnosticDomain, DiagnosticEvent, DiagnosticOperation, DiagnosticState,
};
use vibekey_settings::SettingsSnapshot;
use windows::Win32::UI::WindowsAndMessaging::WM_APP;

use crate::{RuntimeConfig, RuntimeError, adapters::InputRuntime, constants::RUNTIME_MUTEX_NAME};

use message_loop::run_message_loop;
use platform::SingleInstance;
pub(crate) use platform::post_runtime_message;

/// Posted when an update check finds a newer release.
pub(crate) const RUNTIME_UPDATE_AVAILABLE: u32 = WM_APP + 4;
pub(super) const RUNTIME_QUIT_FOR_UPDATE: u32 = WM_APP + 5;
pub(crate) const RUNTIME_SWITCH_INPUT_MODE: u32 = WM_APP + 10;
pub(crate) const RUNTIME_OPEN_SETTINGS: u32 = WM_APP + 17;
/// Requests compatibility metadata refresh on the resident message loop.
pub(crate) const RUNTIME_COMPATIBILITY_CHANGED: u32 = WM_APP + 13;
pub(crate) const RUNTIME_FOREGROUND_CHANGED: u32 = WM_APP + 14;
pub(super) const RUNTIME_SESSION_LOCKED: u32 = WM_APP + 15;
pub(super) const RUNTIME_SESSION_UNLOCKED: u32 = WM_APP + 16;

/// Entry point for the resident Windows typing runtime.
pub struct TypingRuntime;

impl TypingRuntime {
    /// Acquires the single-instance lock and runs the resident process until quit.
    pub fn run(config: RuntimeConfig, settings: SettingsSnapshot) -> Result<(), RuntimeError> {
        let _instance = SingleInstance::acquire(RUNTIME_MUTEX_NAME)?;
        let mut recorder = crate::diagnostics_recorder(
            config.diagnostics_enabled,
            vibekey_diagnostics::ProcessRole::Runtime,
        );
        recorder.record(DiagnosticEvent::new(
            DiagnosticDomain::Process,
            DiagnosticOperation::Start,
            DiagnosticState::Started,
        ));
        let result = InputRuntime::with_session(config, settings, &mut recorder, run_message_loop);
        if let Err(error) = result
            && let Some(event) = error.diagnostic_event()
        {
            recorder.record(event);
        }
        recorder.record(DiagnosticEvent::new(
            DiagnosticDomain::Process,
            DiagnosticOperation::Stop,
            DiagnosticState::Succeeded,
        ));
        result
    }
}
