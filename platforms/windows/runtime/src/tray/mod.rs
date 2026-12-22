//! System-tray icon, context menu, and tray message helpers for the resident runtime.

mod icon;
mod menu;
mod messages;
mod theme;

use std::mem::size_of;

use vibekey_localization::LanguageKey;
use vibekey_settings::{AppLanguage, AppSettings, LanguageMode, TrayIconStyle};
use windows::Win32::{
    Foundation::HWND, Foundation::LPARAM, Foundation::LRESULT, Foundation::WPARAM,
    UI::Shell::NIF_INFO, UI::Shell::NIIF_INFO, UI::Shell::NIM_ADD, UI::Shell::NIM_DELETE,
    UI::Shell::NIM_MODIFY, UI::Shell::NOTIFYICONDATAW, UI::Shell::Shell_NotifyIconW,
    UI::WindowsAndMessaging::DestroyWindow, UI::WindowsAndMessaging::HICON,
    UI::WindowsAndMessaging::WM_APP,
};
use windows::core::Error;

use crate::application::RuntimeCommand;

pub(crate) use messages::{
    cancel_switch, dispatch_tray_command, is_context_menu_message, is_open_settings_message,
    is_switch_message, is_switch_timer_message, is_update_notification_click, pump_window_message,
    runtime_command, schedule_switch,
};

pub(crate) const TRAY_MESSAGE: u32 = WM_APP + 1;
/// Queues shell-theme work onto the thread that owns [`TrayIcon`].
pub(crate) const TRAY_THEME_CHANGED: u32 = WM_APP + 11;
/// Queues context-menu rendering onto the thread that owns [`TrayIcon`].
pub(crate) const TRAY_SHOW_CONTEXT_MENU: u32 = WM_APP + 12;
const TRAY_COMMAND_SWITCH_INPUT_MODE: usize = 1001;
const TRAY_COMMAND_OPEN_SETTINGS: usize = 1002;
const TRAY_COMMAND_CHECK_UPDATE: usize = 1003;
const TRAY_COMMAND_QUIT: usize = 1004;
pub(crate) const TRAY_SWITCH_TIMER_ID: usize = 1;

const TRAY_UID: u32 = 1;

/// Presentation state for the Windows tray icon and its menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct TraySnapshot {
    pub(crate) input_mode: LanguageMode,
    icon_style: TrayIconStyle,
    show_status: bool,
    app_language: AppLanguage,
    pub(crate) update_available: bool,
}

impl TraySnapshot {
    /// Builds tray presentation state from validated application settings.
    pub(crate) fn from_settings(settings: &AppSettings) -> Self {
        Self {
            input_mode: settings.input.language_mode,
            icon_style: settings.appearance.tray_icon_style,
            show_status: settings.appearance.show_tray_status,
            app_language: settings.appearance.app_language,
            update_available: false,
        }
    }

    /// Refreshes settings-backed fields without discarding runtime-only status.
    pub(crate) fn apply_settings(&mut self, settings: &AppSettings) {
        let update_available = self.update_available;
        *self = Self::from_settings(settings);
        self.update_available = update_available;
    }
}

/// Notify-icon handle and its hidden message-only window.
pub(crate) struct TrayIcon {
    hwnd: HWND,
    icon: HICON,
    theme: theme::TaskbarTheme,
    update_available: bool,
    last_snapshot: Option<TraySnapshot>,
}

impl TrayIcon {
    /// Creates the tray window, loads the status icon, and registers the notify icon.
    pub(crate) fn install(
        snapshot: TraySnapshot,
        window_proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
    ) -> windows::core::Result<Self> {
        let hwnd = icon::create_message_window(window_proc)?;
        let language = crate::language_config(snapshot.app_language);
        messages::set_display_language(language.resolved());
        let theme = theme::current_theme();
        let icon = icon::load_status_icon(
            snapshot.input_mode,
            snapshot.icon_style,
            snapshot.show_status,
            theme,
        );
        let data = icon::notify_data(
            hwnd,
            icon,
            snapshot.input_mode,
            snapshot.show_status,
            language,
        );
        if !unsafe { Shell_NotifyIconW(NIM_ADD, &data) }.as_bool() {
            return Err(Error::from_thread());
        }
        Ok(Self {
            hwnd,
            icon,
            theme,
            update_available: snapshot.update_available,
            last_snapshot: Some(snapshot),
        })
    }

    /// Returns the hidden window that receives shell and session messages.
    pub(crate) const fn hwnd(&self) -> HWND {
        self.hwnd
    }

    /// Renders the tray snapshot and announces newly available updates.
    pub(crate) fn render(&mut self, snapshot: TraySnapshot) {
        if self.last_snapshot == Some(snapshot) {
            return;
        }
        let language = crate::language_config(snapshot.app_language);
        messages::set_display_language(language.resolved());
        let icon = icon::load_status_icon(
            snapshot.input_mode,
            snapshot.icon_style,
            snapshot.show_status,
            self.theme,
        );
        let data = icon::notify_data(
            self.hwnd,
            icon,
            snapshot.input_mode,
            snapshot.show_status,
            language,
        );
        let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
        icon::destroy_icon(self.icon);
        self.icon = icon;
        if snapshot.update_available && !self.update_available {
            self.show_update_available();
        }
        self.update_available = snapshot.update_available;
        self.last_snapshot = Some(snapshot);
    }

    /// Refreshes the Fluent icon only when the Windows shell theme value changed.
    pub(crate) fn refresh_theme(&mut self, snapshot: TraySnapshot) {
        let theme = theme::current_theme();
        if theme == self.theme {
            return;
        }
        self.theme = theme;
        if snapshot.icon_style != TrayIconStyle::Fluent || !snapshot.show_status {
            return;
        }
        self.last_snapshot = None;
        self.render(snapshot);
    }

    /// Shows the context menu and returns its selected product command.
    pub(crate) fn show_menu(&self, snapshot: TraySnapshot) -> Option<RuntimeCommand> {
        menu::show_menu(self.hwnd, snapshot)
    }

    /// Shows a balloon notification that an update is available.
    fn show_update_available(&self) {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: TRAY_UID,
            uFlags: NIF_INFO,
            dwInfoFlags: NIIF_INFO,
            ..NOTIFYICONDATAW::default()
        };
        let language = messages::current_language();
        icon::write_wide(
            &mut data.szInfoTitle,
            language.text(LanguageKey::TrayUpdateTitle),
        );
        icon::write_wide(
            &mut data.szInfo,
            language.text(LanguageKey::TrayUpdateMessage),
        );
        let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        let data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: TRAY_UID,
            ..NOTIFYICONDATAW::default()
        };
        let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &data) };
        let _ = unsafe { DestroyWindow(self.hwnd) };
        icon::destroy_icon(self.icon);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_snapshot_refresh_preserves_runtime_update_status() {
        let mut snapshot = TraySnapshot {
            update_available: true,
            ..TraySnapshot::default()
        };
        let mut settings = AppSettings::default();
        settings.input.language_mode = LanguageMode::English;
        settings.appearance.show_tray_status = true;

        snapshot.apply_settings(&settings);

        assert_eq!(snapshot.input_mode, LanguageMode::English);
        assert!(snapshot.show_status);
        assert!(snapshot.update_available);
    }
}
