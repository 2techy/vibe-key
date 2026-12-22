//! Resident typing runtime: hooks, message loop, and composition orchestration.

mod hooks;
mod message_loop;
pub(crate) mod platform;
mod session_notifications;
mod settings_worker;
mod state;

use vibekey_diagnostics::{
    DiagnosticDomain, DiagnosticEvent, DiagnosticOperation, DiagnosticState, DiagnosticTarget,
};
use vibekey_input::ContextInvalidation;
use vibekey_settings::SettingsSnapshot;
use windows::Win32::{
    UI::Input::KeyboardAndMouse::GetKeyState, UI::Input::KeyboardAndMouse::VK_CAPITAL,
    UI::WindowsAndMessaging::GetForegroundWindow, UI::WindowsAndMessaging::WM_APP,
};

use crate::constants::RUNTIME_MUTEX_NAME;
use crate::{RuntimeConfig, RuntimeError};

use hooks::runtime_slot;
use message_loop::run_message_loop;
use platform::SingleInstance;
use state::{RuntimeState, diagnostic_input_method, diagnostic_input_mode};

/// Posted when an update check finds a newer release.
pub(crate) const RUNTIME_UPDATE_AVAILABLE: u32 = WM_APP + 4;
pub(super) const RUNTIME_QUIT_FOR_UPDATE: u32 = WM_APP + 5;
pub(super) const RUNTIME_SWITCH_INPUT_MODE: u32 = WM_APP + 10;
pub(super) const RUNTIME_OPEN_SETTINGS: u32 = WM_APP + 17;
/// Requests compatibility metadata refresh on the resident message loop.
pub(super) const RUNTIME_COMPATIBILITY_CHANGED: u32 = WM_APP + 13;
pub(super) const RUNTIME_FOREGROUND_CHANGED: u32 = WM_APP + 14;
pub(super) const RUNTIME_SESSION_LOCKED: u32 = WM_APP + 15;
pub(super) const RUNTIME_SESSION_UNLOCKED: u32 = WM_APP + 16;

/// Entry point for the resident Windows typing runtime.
pub struct TypingRuntime;

impl TypingRuntime {
    /// Acquires the single-instance lock, installs hooks, and runs until quit.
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
        let result = run_runtime(config, settings, &mut recorder);
        record_runtime_failure(&recorder, &result);
        recorder.record(DiagnosticEvent::new(
            DiagnosticDomain::Process,
            DiagnosticOperation::Stop,
            DiagnosticState::Succeeded,
        ));
        result
    }
}

fn run_runtime(
    config: RuntimeConfig,
    settings: SettingsSnapshot,
    recorder: &mut vibekey_diagnostics::DiagnosticsRecorder,
) -> Result<(), RuntimeError> {
    let foreground = unsafe { GetForegroundWindow() };
    let inspection = hooks::inspect_foreground_window(
        foreground,
        diagnostic_input_mode(config.language_mode),
        diagnostic_input_method(config.engine_config.input_method),
        config.diagnostics_enabled,
    );
    let initial_profile = inspection
        .executable
        .as_deref()
        .and_then(|executable| settings.settings.find_profile(executable));
    let caps_lock = unsafe { GetKeyState(i32::from(VK_CAPITAL.0)) & 1 != 0 };
    let mut state = RuntimeState::new(
        config.session_config_with_profile(initial_profile),
        state::RuntimeInitialization {
            caps_lock,
            output_profile: inspection.output_profile,
            input_method: config.engine_config.input_method,
            base_config: config.clone(),
            active_executable: inspection.executable,
        },
    )
    .map_err(|_| RuntimeError::UnsupportedInputMethod)?;

    {
        let mut slot = runtime_slot()
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        state.set_diagnostics_recorder(recorder.clone());
        state.update_compatibility(inspection.compatibility, inspection.output_profile);
        *slot = Some(state);
    }

    let result = crate::latency::profile_runtime(|| {
        run_message_loop(config, settings, std::mem::take(recorder))
    });

    let mut slot = runtime_slot()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    if let Some(state) = slot.as_mut() {
        state.invalidate(ContextInvalidation::Shutdown);
        *recorder = state.diagnostics_recorder();
    }
    *slot = None;
    result
}

fn record_runtime_failure(
    recorder: &vibekey_diagnostics::DiagnosticsRecorder,
    result: &Result<(), RuntimeError>,
) {
    if let Some(event) = runtime_failure_event(result) {
        recorder.record(event);
    }
}

fn runtime_failure_event(result: &Result<(), RuntimeError>) -> Option<DiagnosticEvent> {
    let Err(error) = result else { return None };
    match error {
        RuntimeError::HookInstall(hook) => Some(
            DiagnosticEvent::new(
                DiagnosticDomain::Hook,
                DiagnosticOperation::Install,
                DiagnosticState::Failed,
            )
            .with_target(hook_target(hook)),
        ),
        RuntimeError::UnsupportedInputMethod => Some(DiagnosticEvent::new(
            DiagnosticDomain::Runtime,
            DiagnosticOperation::Initialize,
            DiagnosticState::Failed,
        )),
        RuntimeError::AlreadyRunning => None,
        _ => Some(DiagnosticEvent::new(
            DiagnosticDomain::Runtime,
            DiagnosticOperation::RunLoop,
            DiagnosticState::Failed,
        )),
    }
}

fn hook_target(value: &str) -> DiagnosticTarget {
    match value {
        "module" => DiagnosticTarget::Module,
        "keyboard" => DiagnosticTarget::Keyboard,
        "mouse" => DiagnosticTarget::Mouse,
        "foreground" => DiagnosticTarget::Foreground,
        "tray" => DiagnosticTarget::Tray,
        "console control" => DiagnosticTarget::ConsoleControl,
        _ => DiagnosticTarget::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cases_runtime_failures_keep_the_most_specific_safe_category_and_unknown_hook_names_do_not_leak_dynamic_values()
     {
        runtime_failures_keep_the_most_specific_safe_category();
        unknown_hook_names_do_not_leak_dynamic_values();
    }

    fn runtime_failures_keep_the_most_specific_safe_category() {
        assert_eq!(
            runtime_failure_event(&Err(RuntimeError::HookInstall("keyboard"))),
            Some(
                DiagnosticEvent::new(
                    DiagnosticDomain::Hook,
                    DiagnosticOperation::Install,
                    DiagnosticState::Failed,
                )
                .with_target(DiagnosticTarget::Keyboard),
            )
        );
        assert_eq!(
            runtime_failure_event(&Err(RuntimeError::UnsupportedInputMethod)),
            Some(DiagnosticEvent::new(
                DiagnosticDomain::Runtime,
                DiagnosticOperation::Initialize,
                DiagnosticState::Failed,
            ))
        );
        assert_eq!(
            runtime_failure_event(&Err(RuntimeError::MessageLoop)),
            Some(DiagnosticEvent::new(
                DiagnosticDomain::Runtime,
                DiagnosticOperation::RunLoop,
                DiagnosticState::Failed,
            ))
        );
        assert_eq!(
            runtime_failure_event(&Err(RuntimeError::AlreadyRunning)),
            None
        );
    }

    fn unknown_hook_names_do_not_leak_dynamic_values() {
        assert_eq!(
            hook_target("third-party hook name"),
            DiagnosticTarget::Other
        );
    }
}
