//! Low-level-hook input runtime and its resident-facing controls.

mod callbacks;
mod delivery;
mod foreground;
mod hotkey;
mod injection;
mod keyboard;
mod latency;
mod recorder;
mod state;

use vibekey_diagnostics::{
    DiagnosticDomain, DiagnosticEvent, DiagnosticInputMethod, DiagnosticOperation, DiagnosticState,
    DiagnosticsRecorder,
};
use vibekey_input::ContextInvalidation;
use vibekey_ipc::CompatibilitySnapshot;
use vibekey_settings::{LanguageMode, SettingsSnapshot};
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{GetKeyState, VK_CAPITAL},
    WindowsAndMessaging::{GetForegroundWindow, MSG, PM_REMOVE, PeekMessageW},
};

use crate::{
    RuntimeConfig, RuntimeError,
    resident::{RUNTIME_COMPATIBILITY_CHANGED, RUNTIME_FOREGROUND_CHANGED},
};

use self::{
    callbacks::{HookGuards, runtime_slot, with_runtime_state_result},
    foreground::inspect_foreground_window,
    state::{HookInitialization, HookState, diagnostic_input_method, diagnostic_input_mode},
};

/// Installed hook set, owned by the resident message loop.
pub(crate) struct HookRuntime {
    hooks: HookGuards,
}

impl HookRuntime {
    /// Initializes callback state before the loop installs hooks and clears it after teardown.
    pub(crate) fn with_session(
        config: RuntimeConfig,
        settings: SettingsSnapshot,
        recorder: &mut DiagnosticsRecorder,
        run: impl FnOnce(
            RuntimeConfig,
            SettingsSnapshot,
            DiagnosticsRecorder,
        ) -> Result<(), RuntimeError>,
    ) -> Result<(), RuntimeError> {
        let foreground = unsafe { GetForegroundWindow() };
        let inspection = inspect_foreground_window(
            foreground,
            diagnostic_input_mode(config.language_mode),
            diagnostic_input_method(config.engine_config.input_method),
            config.diagnostics_enabled,
        );
        let initial_profile = inspection
            .executable
            .as_deref()
            .and_then(|executable| settings.settings.find_profile(executable));
        let mut state = HookState::new(
            config.session_config_with_profile(initial_profile),
            HookInitialization {
                caps_lock: caps_lock_active(),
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

        let result = latency::profile_runtime(|| run(config, settings, std::mem::take(recorder)));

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

    pub(crate) fn install() -> Result<Self, RuntimeError> {
        Ok(Self {
            hooks: HookGuards::install()?,
        })
    }

    pub(crate) fn set_shortcut_recording(&self, recording: bool) {
        with_runtime_state_result(|state| {
            if recording {
                state.start_shortcut_recording();
            } else {
                state.cancel_shortcut_recording();
            }
        });
    }

    pub(crate) fn reset_after_session_change(&self) {
        with_runtime_state_result(|state| state.reset_for_session_change(caps_lock_active()));
    }

    pub(crate) fn session_unlocked(&mut self, recorder: &DiagnosticsRecorder) {
        if let Err(error) = self.hooks.reinstall() {
            eprintln!("Failed to reinstall VibeKey hooks after session unlock: {error}");
            recorder.record(DiagnosticEvent::new(
                DiagnosticDomain::Hook,
                DiagnosticOperation::Install,
                DiagnosticState::Failed,
            ));
        }
        self.reset_after_session_change();
        refresh_foreground();
    }

    pub(crate) fn foreground_changed(&self) {
        let mut message = MSG::default();
        unsafe {
            while PeekMessageW(
                &mut message,
                None,
                RUNTIME_FOREGROUND_CHANGED,
                RUNTIME_FOREGROUND_CHANGED,
                PM_REMOVE,
            )
            .as_bool()
            {}
        }
        refresh_foreground();
    }

    pub(crate) fn toggle_profile_mode(&self) -> bool {
        with_loop_state(|state| {
            if !state.has_active_profile() {
                return false;
            }
            state.toggle_transient_language();
            true
        })
    }

    pub(crate) fn input_mode(&self) -> LanguageMode {
        with_loop_state(|state| state.effective_language_mode())
    }

    pub(crate) fn set_global_language_mode(&self, mode: LanguageMode) {
        with_loop_state(|state| state.set_global_language_mode(mode));
    }

    pub(crate) fn apply_settings(
        &self,
        config: &RuntimeConfig,
        config_changed: bool,
        recorder: &DiagnosticsRecorder,
    ) -> bool {
        let refresh = with_loop_state(|state| {
            if config_changed {
                state.apply_config(config).ok()?;
            } else {
                // An acknowledged optimistic toggle can match the active
                // session exactly. Preserve input and profile overrides in that case.
                state.set_global_language_mode(config.language_mode);
            }
            let diagnostics_changed = state.diagnostics_enabled() != recorder.is_enabled();
            state.set_diagnostics_recorder(recorder.clone());
            Some(config_changed || diagnostics_changed)
        });
        let Some(refresh) = refresh else {
            return false;
        };
        if refresh {
            refresh_foreground();
        }
        true
    }

    pub(crate) fn snapshot(
        &self,
        updated_at_unix_ms: u64,
    ) -> (LanguageMode, CompatibilitySnapshot) {
        with_loop_state(|state| {
            (
                state.effective_language_mode(),
                state.compatibility_snapshot(updated_at_unix_ms),
            )
        })
    }

    /// Records an event on the currently consented recorder from a background task.
    pub(crate) fn record_diagnostic(event: DiagnosticEvent) {
        with_runtime_state_result(|state| state.record_diagnostic(event));
    }
}

fn caps_lock_active() -> bool {
    unsafe { GetKeyState(i32::from(VK_CAPITAL.0)) & 1 != 0 }
}

fn with_loop_state<T: Default>(action: impl FnOnce(&mut HookState) -> T) -> T {
    // Only the outer message loop uses this accessor. Hook callbacks continue
    // to use try_lock and never wait for it.
    let mut slot = runtime_slot()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    slot.as_mut().map(action).unwrap_or_default()
}

fn refresh_foreground() {
    let hwnd = unsafe { GetForegroundWindow() };
    let (include_identity, effective_mode) =
        with_loop_state(|state| (state.diagnostics_enabled(), state.effective_language_mode()));
    let inspection = inspect_foreground_window(
        hwnd,
        diagnostic_input_mode(effective_mode),
        DiagnosticInputMethod::default(),
        include_identity,
    );
    with_loop_state(|state| {
        state.reset_for_foreground(inspection.output_profile, inspection.executable);
        state.update_compatibility(inspection.compatibility, inspection.output_profile);
    });
}
