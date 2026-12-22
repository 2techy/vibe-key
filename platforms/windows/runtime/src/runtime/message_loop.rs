//! Runtime thread message loop, tray window procedure, and settings IPC.

use std::{
    convert::TryFrom,
    sync::{atomic::Ordering, mpsc::TryRecvError},
    time::{SystemTime, UNIX_EPOCH},
};

use vibekey_diagnostics::{
    DiagnosticDomain, DiagnosticEvent, DiagnosticInputMethod, DiagnosticOperation,
    DiagnosticReason, DiagnosticState, DiagnosticsRecorder,
};
use vibekey_ipc::{RuntimeSnapshot, RuntimeStatus};
use vibekey_settings::{AppSettings, LanguageMode, SettingsSnapshot};
use windows::Win32::{
    Foundation::HWND, Foundation::LPARAM, Foundation::LRESULT, Foundation::WPARAM,
    System::Diagnostics::Debug::MessageBeep, System::Threading::GetCurrentThreadId,
    UI::Input::KeyboardAndMouse::GetKeyState, UI::Input::KeyboardAndMouse::VK_CAPITAL,
    UI::WindowsAndMessaging::DefWindowProcW, UI::WindowsAndMessaging::FindWindowW,
    UI::WindowsAndMessaging::GetForegroundWindow, UI::WindowsAndMessaging::GetMessageW,
    UI::WindowsAndMessaging::MB_OK, UI::WindowsAndMessaging::MSG,
    UI::WindowsAndMessaging::PM_NOREMOVE, UI::WindowsAndMessaging::PM_REMOVE,
    UI::WindowsAndMessaging::PeekMessageW, UI::WindowsAndMessaging::PostMessageW,
    UI::WindowsAndMessaging::PostThreadMessageW, UI::WindowsAndMessaging::WM_CLOSE,
    UI::WindowsAndMessaging::WM_COMMAND, UI::WindowsAndMessaging::WM_QUIT,
    UI::WindowsAndMessaging::WM_SETTINGCHANGE, UI::WindowsAndMessaging::WM_THEMECHANGED,
};

use crate::{
    RuntimeConfig, RuntimeError,
    application::RuntimeCommand,
    ipc::{
        runtime_reload_settings_message, shortcut_recording_cancel_message,
        shortcut_recording_start_message,
    },
    tray::{self, TrayIcon, TraySnapshot},
    updaters::{CheckReport, CheckStatus, auto_check, cached_state, open_updates},
};

use super::{
    RUNTIME_COMPATIBILITY_CHANGED, RUNTIME_FOREGROUND_CHANGED, RUNTIME_OPEN_SETTINGS,
    RUNTIME_QUIT_FOR_UPDATE, RUNTIME_SESSION_LOCKED, RUNTIME_SESSION_UNLOCKED,
    RUNTIME_SWITCH_INPUT_MODE, RUNTIME_UPDATE_AVAILABLE,
    hooks::{
        HookGuards, RUNTIME_THREAD_ID, inspect_foreground_window, runtime_slot, with_runtime_state,
    },
    platform::ConsoleHandler,
    session_notifications::{SessionNotifications, SessionTransition, transition_for_message},
    settings_worker::{
        PreparedSettings, RUNTIME_SETTINGS_READY, SettingsCompletion, SettingsRequest,
        SettingsWorkError, SettingsWorker, SnapshotNotifications, opposite_mode,
    },
    state::{RuntimeState, diagnostic_input_mode},
};

pub(super) fn run_message_loop(
    config: RuntimeConfig,
    settings_snapshot: SettingsSnapshot,
    recorder: DiagnosticsRecorder,
) -> Result<(), RuntimeError> {
    initialize_message_queue();
    let thread_id = unsafe { GetCurrentThreadId() };
    RUNTIME_THREAD_ID.store(thread_id, Ordering::Release);
    let _console = ConsoleHandler::install()?;
    RuntimeLoop::install(thread_id, config, settings_snapshot, recorder)?.run()
}

fn record_update_outcome(report: &CheckReport) {
    if let Some(event) = update_outcome_event(report.status.as_ref()) {
        with_runtime_state(|state| state.record_diagnostic(event));
    }
}

fn update_outcome_event(status: Option<&CheckStatus>) -> Option<DiagnosticEvent> {
    match status {
        Some(CheckStatus::UpToDate) => Some(DiagnosticEvent::new(
            DiagnosticDomain::Update,
            DiagnosticOperation::Check,
            DiagnosticState::UpToDate,
        )),
        Some(CheckStatus::Available { .. }) => Some(DiagnosticEvent::new(
            DiagnosticDomain::Update,
            DiagnosticOperation::Check,
            DiagnosticState::Available,
        )),
        Some(CheckStatus::Error { .. }) => Some(DiagnosticEvent::new(
            DiagnosticDomain::Update,
            DiagnosticOperation::Check,
            DiagnosticState::Failed,
        )),
        Some(CheckStatus::Unavailable) | None => None,
    }
}

fn initialize_message_queue() {
    unsafe {
        let mut message = MSG::default();
        let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
    }
}

fn next_message() -> Result<Option<MSG>, RuntimeError> {
    let mut message = MSG::default();
    match unsafe { GetMessageW(&mut message, None, 0, 0) }.0 {
        -1 => Err(RuntimeError::MessageLoop),
        0 => Ok(None),
        _ => Ok(Some(message)),
    }
}

struct RuntimeLoop {
    // Hooks are removed before the worker drains accepted operations on drop.
    hooks: HookGuards,
    _session_notifications: SessionNotifications,
    settings_snapshot: SettingsSnapshot,
    tray: TrayIcon,
    tray_snapshot: TraySnapshot,
    recorder: DiagnosticsRecorder,
    pending_toggles: PendingToggles,
    settings_worker: SettingsWorker,
}

#[derive(Default)]
struct PendingToggles(usize);

impl PendingToggles {
    fn mode(&self, committed: LanguageMode) -> LanguageMode {
        // The finished prefix is in the applied snapshot. The outstanding
        // suffix changes that mode only when it contains an odd number of flips.
        if self.0.is_multiple_of(2) {
            committed
        } else {
            opposite_mode(committed)
        }
    }

    fn enqueue(&mut self) {
        self.0 += 1;
    }

    fn complete(&mut self) {
        self.0 = self.0.saturating_sub(1);
    }
}

impl RuntimeLoop {
    fn install(
        thread_id: u32,
        config: RuntimeConfig,
        settings_snapshot: SettingsSnapshot,
        recorder: DiagnosticsRecorder,
    ) -> Result<Self, RuntimeError> {
        let settings_worker =
            SettingsWorker::spawn(thread_id, recorder.clone()).map_err(|error| {
                eprintln!("Failed to start VibeKey settings worker: {error}");
                RuntimeError::SettingsWorker
            })?;
        let mut tray_snapshot = TraySnapshot::from_settings(&settings_snapshot.settings);
        tray_snapshot.update_available = cached_state().snapshot.update_available();
        let hooks = HookGuards::install()?;
        let tray = TrayIcon::install(tray_snapshot, tray_window_proc)
            .map_err(|_| RuntimeError::HookInstall("tray"))?;
        let session_notifications = SessionNotifications::register(tray.hwnd())?;
        auto_check(config.auto_check_updates, move |report| {
            record_update_outcome(&report);
        });
        let installed = Self {
            hooks,
            _session_notifications: session_notifications,
            settings_snapshot,
            tray,
            tray_snapshot,
            recorder,
            pending_toggles: PendingToggles::default(),
            settings_worker,
        };
        installed.publish(SnapshotNotifications::SETTINGS);
        Ok(installed)
    }

    fn run(&mut self) -> Result<(), RuntimeError> {
        while let Some(message) = next_message()? {
            self.handle_message(&message);
            self.collect_settings_completions();
        }
        Ok(())
    }

    fn handle_message(&mut self, message: &MSG) {
        match message.message {
            value if value == runtime_reload_settings_message() => {
                self.handle_command(RuntimeCommand::ReloadSettings)
            }
            value if value == shortcut_recording_start_message() => {
                with_runtime_state(|state| state.start_shortcut_recording());
            }
            value if value == shortcut_recording_cancel_message() => {
                with_runtime_state(|state| state.cancel_shortcut_recording());
            }
            RUNTIME_SWITCH_INPUT_MODE => {
                self.handle_command(RuntimeCommand::ToggleInputMode);
                play_hotkey_switch_sound();
            }
            RUNTIME_OPEN_SETTINGS => self.handle_command(RuntimeCommand::OpenSettings),
            RUNTIME_SETTINGS_READY => {}
            RUNTIME_UPDATE_AVAILABLE => {
                self.tray_snapshot.update_available = cached_state().snapshot.update_available();
                self.render_tray();
            }
            RUNTIME_COMPATIBILITY_CHANGED => {
                self.publish(SnapshotNotifications::COMPATIBILITY);
            }
            RUNTIME_FOREGROUND_CHANGED => {
                drain_pending_foreground_messages();
                refresh_foreground();
                self.tray_snapshot.input_mode = current_effective_language_mode();
                self.render_tray();
                self.publish(SnapshotNotifications::BOTH);
            }
            RUNTIME_SESSION_LOCKED => self.reset_after_session_change(),
            RUNTIME_SESSION_UNLOCKED => self.recover_after_session_unlock(),
            tray::TRAY_THEME_CHANGED => self.tray.refresh_theme(self.tray_snapshot),
            tray::TRAY_SHOW_CONTEXT_MENU => self.show_tray_menu(),
            RUNTIME_QUIT_FOR_UPDATE => quit_runtime(),
            value if value == WM_COMMAND => self.handle_native_command(message),
            _ => tray::pump_window_message(message),
        }
    }

    fn reset_after_session_change(&mut self) {
        with_runtime_state(|state| state.reset_for_session_change(caps_lock_active()));
    }

    fn recover_after_session_unlock(&mut self) {
        if let Err(error) = self.hooks.reinstall() {
            eprintln!("Failed to reinstall VibeKey hooks after session unlock: {error}");
            self.recorder.record(DiagnosticEvent::new(
                DiagnosticDomain::Hook,
                DiagnosticOperation::Install,
                DiagnosticState::Failed,
            ));
        }
        self.reset_after_session_change();
        refresh_foreground();
        self.publish(SnapshotNotifications::BOTH);
    }

    fn handle_native_command(&mut self, message: &MSG) {
        if let Some(command) = tray::runtime_command(message.wParam.0) {
            self.handle_command(command);
        } else {
            tray::pump_window_message(message);
        }
    }

    fn handle_command(&mut self, command: RuntimeCommand) {
        match command {
            RuntimeCommand::ToggleInputMode => self.switch_input_mode(),
            RuntimeCommand::ReloadSettings => self.request_settings_reload(),
            RuntimeCommand::OpenSettings => open_settings_app(&self.recorder),
            RuntimeCommand::CheckForUpdates => open_updates(),
            RuntimeCommand::Exit => {
                close_settings_app();
                quit_runtime();
            }
        }
    }

    fn switch_input_mode(&mut self) {
        let profiled = with_loop_state(|state| {
            if state.has_active_profile() {
                state.toggle_transient_language();
                true
            } else {
                false
            }
        });
        if !profiled {
            if let Err(error) = self.settings_worker.request(SettingsRequest::Toggle) {
                error.record(&self.recorder);
                return;
            }
            self.pending_toggles.enqueue();
            self.reconcile_pending_mode();
        }
        self.tray_snapshot.input_mode = current_effective_language_mode();
        self.render_tray();
        if profiled {
            self.publish(SnapshotNotifications::SETTINGS);
        }
    }

    fn request_settings_reload(&self) {
        if let Err(error) = self
            .settings_worker
            .request(SettingsRequest::Reload(self.settings_snapshot.revision))
        {
            error.record(&self.recorder);
        }
    }

    fn collect_settings_completions(&mut self) {
        loop {
            match self.settings_worker.try_completion() {
                Ok(completion) => self.complete_settings_request(completion),
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    if self.pending_toggles.0 != 0 {
                        self.pending_toggles = PendingToggles::default();
                        SettingsWorkError::WorkerUnavailable(DiagnosticOperation::Save)
                            .record(&self.recorder);
                        self.reconcile_pending_mode();
                        self.tray_snapshot.input_mode = current_effective_language_mode();
                        self.render_tray();
                    }
                    return;
                }
            }
        }
    }

    fn complete_settings_request(&mut self, completion: SettingsCompletion) {
        let toggled = completion.request == SettingsRequest::Toggle;
        if toggled {
            self.pending_toggles.complete();
        }
        let applied = completion
            .settings
            .is_some_and(|settings| self.apply_settings(settings));
        if toggled && !applied {
            self.reconcile_pending_mode();
        }
        if toggled || applied {
            self.tray_snapshot.input_mode = current_effective_language_mode();
            self.render_tray();
            self.publish(if applied {
                SnapshotNotifications::BOTH
            } else {
                SnapshotNotifications::SETTINGS
            });
        }
    }

    fn reconcile_pending_mode(&self) {
        let mode = self
            .pending_toggles
            .mode(self.settings_snapshot.settings.input.language_mode);
        with_loop_state(|state| state.set_global_language_mode(mode));
    }

    fn apply_settings(&mut self, mut settings: PreparedSettings) -> bool {
        if settings.snapshot.revision <= self.settings_snapshot.revision {
            self.settings_worker.retire_recorder(settings.recorder);
            return false;
        }
        let config_changed = settings_changed_beyond_mode(
            &self.settings_snapshot.settings,
            &mut settings.snapshot.settings,
        );
        settings.config.language_mode = self.pending_toggles.mode(settings.config.language_mode);
        let applied = with_loop_state(|state| {
            if config_changed {
                if state.apply_config(&settings.config).is_err() {
                    return false;
                }
            } else {
                // An acknowledged optimistic toggle can match the active
                // session exactly. Preserve input and profile overrides in that case.
                state.set_global_language_mode(settings.config.language_mode);
            }
            state.set_diagnostics_recorder(settings.recorder.clone());
            true
        });
        if !applied {
            self.settings_worker.retire_recorder(settings.recorder);
            self.recorder.record(
                DiagnosticEvent::new(
                    DiagnosticDomain::Settings,
                    DiagnosticOperation::Apply,
                    DiagnosticState::Failed,
                )
                .with_reason(DiagnosticReason::InvalidConfiguration),
            );
            return false;
        }
        let diagnostics_changed = self.recorder.is_enabled() != settings.recorder.is_enabled();
        let retired = std::mem::replace(&mut self.recorder, settings.recorder);
        self.settings_worker.retire_recorder(retired);
        self.settings_snapshot = settings.snapshot;
        if config_changed || diagnostics_changed {
            refresh_foreground();
        }
        self.recorder.record(DiagnosticEvent::new(
            DiagnosticDomain::Settings,
            DiagnosticOperation::Apply,
            DiagnosticState::Succeeded,
        ));
        self.tray_snapshot
            .apply_settings(&self.settings_snapshot.settings);
        true
    }

    fn publish(&self, notifications: SnapshotNotifications) {
        let (input_mode, compatibility) = with_loop_state(|state| {
            (
                state.effective_language_mode(),
                state.compatibility_snapshot(unix_now_ms()),
            )
        });
        let snapshot = RuntimeSnapshot {
            revision: self.settings_snapshot.revision,
            runtime: RuntimeStatus {
                enabled: true,
                input_mode,
            },
            settings: (&self.settings_snapshot).into(),
            compatibility,
        };
        if let Err(error) = self.settings_worker.publish(snapshot, notifications) {
            error.record(&self.recorder);
        }
    }

    fn render_tray(&mut self) {
        self.tray.render(self.tray_snapshot);
    }

    fn show_tray_menu(&mut self) {
        if let Some(command) = self.tray.show_menu(self.tray_snapshot) {
            self.handle_command(command);
        }
    }
}

fn caps_lock_active() -> bool {
    unsafe { GetKeyState(i32::from(VK_CAPITAL.0)) & 1 != 0 }
}

fn quit_runtime() {
    let _ = unsafe { PostThreadMessageW(GetCurrentThreadId(), WM_QUIT, WPARAM(0), LPARAM(0)) };
}

fn play_hotkey_switch_sound() {
    // SAFETY: MessageBeep does not retain pointers or require caller-owned resources.
    let _ = unsafe { MessageBeep(MB_OK) };
}

fn current_effective_language_mode() -> LanguageMode {
    with_loop_state(|state| state.effective_language_mode())
}

fn with_loop_state<T: Default>(action: impl FnOnce(&mut RuntimeState) -> T) -> T {
    // Only the outer message loop uses this accessor. Hook callbacks continue
    // to use try_lock and never wait for it.
    let mut slot = runtime_slot()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    slot.as_mut().map(action).unwrap_or_default()
}

fn settings_changed_beyond_mode(active: &AppSettings, incoming: &mut AppSettings) -> bool {
    let incoming_mode = std::mem::replace(
        &mut incoming.input.language_mode,
        active.input.language_mode,
    );
    let changed = active != incoming;
    incoming.input.language_mode = incoming_mode;
    changed
}

fn drain_pending_foreground_messages() {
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

fn open_settings_app(recorder: &DiagnosticsRecorder) {
    let Ok(path) = std::env::current_exe() else {
        recorder.record(DiagnosticEvent::new(
            DiagnosticDomain::Runtime,
            DiagnosticOperation::OpenSettings,
            DiagnosticState::Failed,
        ));
        return;
    };
    if let Err(error) = std::process::Command::new(path).arg("--settings").spawn() {
        eprintln!("Failed to open VibeKey settings: {error}");
        recorder.record(DiagnosticEvent::new(
            DiagnosticDomain::Runtime,
            DiagnosticOperation::OpenSettings,
            DiagnosticState::Failed,
        ));
    }
}

fn close_settings_app() {
    let hwnd = unsafe { FindWindowW(None, windows::core::w!("VibeKey")) };
    if let Ok(hwnd) = hwnd {
        let _ = unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
}

fn unix_now_ms() -> u64 {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    u64::try_from(millis).unwrap_or(u64::MAX)
}

unsafe extern "system" fn tray_window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if let Some(transition) = transition_for_message(message, wparam.0) {
        let runtime_message = match transition {
            SessionTransition::Lock => RUNTIME_SESSION_LOCKED,
            SessionTransition::Unlock => RUNTIME_SESSION_UNLOCKED,
        };
        super::hooks::post_runtime_message(runtime_message);
        return LRESULT(0);
    }
    if message == tray::TRAY_MESSAGE && handle_tray_notification(hwnd, lparam.0 as u32) {
        return LRESULT(0);
    }
    if tray::is_switch_timer_message(message, wparam.0) {
        tray::cancel_switch(hwnd);
        tray::dispatch_tray_command(hwnd, RuntimeCommand::ToggleInputMode);
        return LRESULT(0);
    }
    if is_theme_change_message(message) {
        // System setting broadcasts enter WindowProc as sent messages, not
        // as values returned by GetMessageW. Queue the work so TrayIcon
        // remains exclusively owned by the outer runtime message loop.
        post_tray_message(hwnd, tray::TRAY_THEME_CHANGED);
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

fn handle_tray_notification(hwnd: HWND, notification: u32) -> bool {
    if tray::is_update_notification_click(notification) {
        tray::dispatch_tray_command(hwnd, RuntimeCommand::CheckForUpdates);
    } else if tray::is_open_settings_message(notification) {
        tray::cancel_switch(hwnd);
        tray::dispatch_tray_command(hwnd, RuntimeCommand::OpenSettings);
    } else if tray::is_switch_message(notification) {
        tray::schedule_switch(hwnd);
    } else if tray::is_context_menu_message(notification) {
        post_tray_message(hwnd, tray::TRAY_SHOW_CONTEXT_MENU);
    } else {
        return false;
    }
    true
}

const fn is_theme_change_message(message: u32) -> bool {
    message == WM_SETTINGCHANGE || message == WM_THEMECHANGED
}

fn post_tray_message(hwnd: HWND, message: u32) {
    let _ = unsafe { PostMessageW(Some(hwnd), message, WPARAM(0), LPARAM(0)) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_toggles_reconcile_against_the_latest_commit_or_failure() {
        let mut pending = PendingToggles::default();
        let mut committed = LanguageMode::Vietnamese;
        pending.enqueue();
        assert_eq!(pending.mode(committed), LanguageMode::English);

        pending.enqueue();
        assert_eq!(pending.mode(committed), LanguageMode::Vietnamese);

        pending.complete();
        committed = LanguageMode::English;
        assert_eq!(pending.mode(committed), LanguageMode::Vietnamese);

        // The second write failed, so only the first switch persists.
        pending.complete();
        assert_eq!(pending.mode(committed), LanguageMode::English);
    }

    #[test]
    fn saved_toggle_requires_a_config_update_when_it_includes_a_concurrent_edit() {
        let active = AppSettings::default();
        let mut saved = active.clone();
        saved.input.language_mode = opposite_mode(active.input.language_mode);
        assert!(!settings_changed_beyond_mode(&active, &mut saved));

        saved.input.typing_method = vibekey_settings::TypingMethod::VNI;
        assert!(settings_changed_beyond_mode(&active, &mut saved));
        assert_ne!(saved.input.language_mode, active.input.language_mode);
    }

    #[test]
    fn cases_update_failures_discard_provider_messages_and_skipped_update_checks_do_not_emit_outcomes()
     {
        update_failures_discard_provider_messages();
        skipped_update_checks_do_not_emit_outcomes();
    }

    fn update_failures_discard_provider_messages() {
        let status = CheckStatus::Error {
            message: "response body with sensitive context".to_owned(),
        };
        assert_eq!(
            update_outcome_event(Some(&status)),
            Some(DiagnosticEvent::new(
                DiagnosticDomain::Update,
                DiagnosticOperation::Check,
                DiagnosticState::Failed,
            ))
        );
    }

    fn skipped_update_checks_do_not_emit_outcomes() {
        assert_eq!(update_outcome_event(None), None);
        assert_eq!(update_outcome_event(Some(&CheckStatus::Unavailable)), None);
    }

    #[test]
    fn recognizes_only_theme_change_messages() {
        assert!(is_theme_change_message(WM_SETTINGCHANGE));
        assert!(is_theme_change_message(WM_THEMECHANGED));
        assert!(!is_theme_change_message(WM_COMMAND));
    }
}
