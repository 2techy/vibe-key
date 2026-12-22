//! Tray window messages, click/timer helpers, and display-language state.

use std::sync::atomic::{AtomicU8, Ordering};

use vibekey_localization::{LanguageConfig, ResolvedLanguage};
use windows::Win32::{
    Foundation::HWND, Foundation::LPARAM, Foundation::WPARAM, UI::Shell::NIN_BALLOONUSERCLICK,
    UI::WindowsAndMessaging::DispatchMessageW, UI::WindowsAndMessaging::KillTimer,
    UI::WindowsAndMessaging::MSG, UI::WindowsAndMessaging::PostMessageW,
    UI::WindowsAndMessaging::SetTimer, UI::WindowsAndMessaging::TranslateMessage,
    UI::WindowsAndMessaging::WM_COMMAND, UI::WindowsAndMessaging::WM_LBUTTONDBLCLK,
    UI::WindowsAndMessaging::WM_LBUTTONUP, UI::WindowsAndMessaging::WM_TIMER,
    UI::WindowsAndMessaging::WM_USER,
};

use crate::application::RuntimeCommand;

use super::{
    TRAY_COMMAND_CHECK_UPDATE, TRAY_COMMAND_OPEN_SETTINGS, TRAY_COMMAND_QUIT,
    TRAY_COMMAND_SWITCH_INPUT_MODE, TRAY_SWITCH_TIMER_ID,
};

const TRAY_SWITCH_DELAY_MS: u32 = 250;

static DISPLAY_LANGUAGE: AtomicU8 = AtomicU8::new(0);

pub(super) fn set_display_language(language: ResolvedLanguage) {
    DISPLAY_LANGUAGE.store(
        match language {
            ResolvedLanguage::English => 0,
            ResolvedLanguage::Vietnamese => 1,
        },
        Ordering::Release,
    );
}

pub(super) fn current_language() -> LanguageConfig {
    let resolved = match DISPLAY_LANGUAGE.load(Ordering::Acquire) {
        1 => ResolvedLanguage::Vietnamese,
        _ => ResolvedLanguage::English,
    };
    LanguageConfig::from_resolved(resolved)
}

/// Schedules a deferred input-mode switch so double-clicks can cancel it.
pub(crate) fn schedule_switch(hwnd: HWND) {
    let _ = unsafe { SetTimer(Some(hwnd), TRAY_SWITCH_TIMER_ID, TRAY_SWITCH_DELAY_MS, None) };
}

/// Cancels a pending deferred input-mode switch timer.
pub(crate) fn cancel_switch(hwnd: HWND) {
    let _ = unsafe { KillTimer(Some(hwnd), TRAY_SWITCH_TIMER_ID) };
}

/// Maps a native tray command identifier to a platform-neutral runtime command.
pub(crate) const fn runtime_command(command: usize) -> Option<RuntimeCommand> {
    match command {
        TRAY_COMMAND_SWITCH_INPUT_MODE => Some(RuntimeCommand::ToggleInputMode),
        TRAY_COMMAND_OPEN_SETTINGS => Some(RuntimeCommand::OpenSettings),
        TRAY_COMMAND_CHECK_UPDATE => Some(RuntimeCommand::CheckForUpdates),
        TRAY_COMMAND_QUIT => Some(RuntimeCommand::Exit),
        _ => None,
    }
}

const fn command_id(command: RuntimeCommand) -> Option<usize> {
    match command {
        RuntimeCommand::ToggleInputMode => Some(TRAY_COMMAND_SWITCH_INPUT_MODE),
        RuntimeCommand::OpenSettings => Some(TRAY_COMMAND_OPEN_SETTINGS),
        RuntimeCommand::CheckForUpdates => Some(TRAY_COMMAND_CHECK_UPDATE),
        RuntimeCommand::Exit => Some(TRAY_COMMAND_QUIT),
        RuntimeCommand::ReloadSettings => None,
    }
}

/// Posts a product command onto the tray window's message queue.
pub(crate) fn dispatch_tray_command(hwnd: HWND, command: RuntimeCommand) {
    let Some(command) = command_id(command) else {
        return;
    };
    let _ = unsafe { PostMessageW(Some(hwnd), WM_COMMAND, WPARAM(command), LPARAM(0)) };
}

/// Translates and dispatches a Windows message for the tray window.
pub(crate) fn pump_window_message(message: &MSG) {
    unsafe {
        let _ = TranslateMessage(message);
        DispatchMessageW(message);
    }
}

/// Left-click that should schedule a deferred input-mode switch.
pub(crate) const fn is_switch_message(message: u32) -> bool {
    message == WM_LBUTTONUP
}

/// Double-click that should open settings instead of switching modes.
pub(crate) const fn is_open_settings_message(message: u32) -> bool {
    message == WM_LBUTTONDBLCLK
}

/// Timer fired after a single click, used to distinguish double-clicks.
pub(crate) const fn is_switch_timer_message(message: u32, timer_id: usize) -> bool {
    message == WM_TIMER && timer_id == TRAY_SWITCH_TIMER_ID
}

/// Right-click / context-menu callback from the notify icon.
pub(crate) const fn is_context_menu_message(message: u32) -> bool {
    message == WM_USER + 4 || message == windows::Win32::UI::WindowsAndMessaging::WM_RBUTTONUP
}

/// Balloon notification click that should open the updater.
pub(crate) const fn is_update_notification_click(message: u32) -> bool {
    message == NIN_BALLOONUSERCLICK
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::{
        UI::WindowsAndMessaging::WM_LBUTTONDBLCLK, UI::WindowsAndMessaging::WM_LBUTTONUP,
    };

    #[test]
    fn cases_tray_messages_match_expected_actions_and_native_commands_map_to_runtime_intents() {
        tray_messages_match_expected_actions();
        native_commands_map_to_runtime_intents();
    }

    fn tray_messages_match_expected_actions() {
        assert!(is_switch_message(WM_LBUTTONUP));
        assert!(is_open_settings_message(WM_LBUTTONDBLCLK));
        assert!(!is_switch_message(WM_LBUTTONDBLCLK));
        assert!(!is_open_settings_message(WM_LBUTTONUP));
    }

    fn native_commands_map_to_runtime_intents() {
        assert_eq!(
            runtime_command(TRAY_COMMAND_SWITCH_INPUT_MODE),
            Some(RuntimeCommand::ToggleInputMode)
        );
        assert_eq!(
            runtime_command(TRAY_COMMAND_CHECK_UPDATE),
            Some(RuntimeCommand::CheckForUpdates)
        );
        assert_eq!(runtime_command(usize::MAX), None);
    }
}
