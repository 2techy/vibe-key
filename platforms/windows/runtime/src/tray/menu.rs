//! Tray context menu construction and localized menu labels.

use vibekey_localization::{LanguageConfig, LanguageKey};
use vibekey_settings::LanguageMode;
use windows::Win32::{
    Foundation::HWND, UI::WindowsAndMessaging::CreatePopupMenu,
    UI::WindowsAndMessaging::DestroyMenu, UI::WindowsAndMessaging::GetCursorPos,
    UI::WindowsAndMessaging::MF_STRING, UI::WindowsAndMessaging::SetForegroundWindow,
    UI::WindowsAndMessaging::TPM_LEFTALIGN, UI::WindowsAndMessaging::TPM_RETURNCMD,
    UI::WindowsAndMessaging::TPM_RIGHTBUTTON, UI::WindowsAndMessaging::TrackPopupMenu,
};
use windows::core::PCWSTR;

use crate::application::RuntimeCommand;

use super::{
    TRAY_COMMAND_CHECK_UPDATE, TRAY_COMMAND_OPEN_SETTINGS, TRAY_COMMAND_QUIT,
    TRAY_COMMAND_SWITCH_INPUT_MODE, TraySnapshot, icon::wide_null, messages::current_language,
};

/// Shows the tray context menu and returns the selected product command, if any.
pub(crate) fn show_menu(hwnd: HWND, snapshot: TraySnapshot) -> Option<RuntimeCommand> {
    let language = current_language();
    let menu = unsafe { CreatePopupMenu() };
    let Ok(menu) = menu else {
        return None;
    };
    let toggle = wide_null(input_mode_menu_label(snapshot.input_mode, language));
    let settings = wide_null(language.text(LanguageKey::TrayOpenSettings));
    let check_update = wide_null(update_menu_label(language));
    let quit = wide_null(language.text(LanguageKey::TrayQuit));
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::AppendMenuW(
            menu,
            MF_STRING,
            TRAY_COMMAND_SWITCH_INPUT_MODE,
            PCWSTR(toggle.as_ptr()),
        );
        let _ = windows::Win32::UI::WindowsAndMessaging::AppendMenuW(
            menu,
            MF_STRING,
            TRAY_COMMAND_OPEN_SETTINGS,
            PCWSTR(settings.as_ptr()),
        );
        let _ = windows::Win32::UI::WindowsAndMessaging::AppendMenuW(
            menu,
            MF_STRING,
            TRAY_COMMAND_CHECK_UPDATE,
            PCWSTR(check_update.as_ptr()),
        );
        let _ = windows::Win32::UI::WindowsAndMessaging::AppendMenuW(
            menu,
            MF_STRING,
            TRAY_COMMAND_QUIT,
            PCWSTR(quit.as_ptr()),
        );
        let _ = SetForegroundWindow(hwnd);
    }

    let mut point = Default::default();
    if unsafe { GetCursorPos(&mut point) }.is_err() {
        let _ = unsafe { DestroyMenu(menu) };
        return None;
    }
    let command = unsafe {
        TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD,
            point.x,
            point.y,
            None,
            hwnd,
            None,
        )
    };
    let _ = unsafe { DestroyMenu(menu) };
    super::runtime_command(command.0 as usize)
}

/// Localized label for switching between Vietnamese and English input modes.
pub(crate) fn input_mode_menu_label(
    language_mode: LanguageMode,
    language: LanguageConfig,
) -> &'static str {
    if language_mode == LanguageMode::Vietnamese {
        language.text(LanguageKey::TrayDisableVietnamese)
    } else {
        language.text(LanguageKey::TrayEnableVietnamese)
    }
}

fn update_menu_label(language: LanguageConfig) -> &'static str {
    #[cfg(feature = "msix-distribution")]
    {
        language.text(LanguageKey::TrayOpenStore)
    }
    #[cfg(feature = "standalone-distribution")]
    {
        language.text(LanguageKey::TrayCheckUpdates)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibekey_localization::ResolvedLanguage;

    fn language(resolved: ResolvedLanguage) -> LanguageConfig {
        LanguageConfig::from_resolved(resolved)
    }

    #[test]
    fn cases_input_mode_menu_label_matches_language_mode_and_update_menu_label_matches_distribution_channel()
     {
        input_mode_menu_label_matches_language_mode();
        update_menu_label_matches_distribution_channel();
    }

    fn input_mode_menu_label_matches_language_mode() {
        assert_eq!(
            input_mode_menu_label(
                LanguageMode::Vietnamese,
                language(ResolvedLanguage::Vietnamese)
            ),
            "Tắt tiếng Việt"
        );
        assert_eq!(
            input_mode_menu_label(LanguageMode::English, language(ResolvedLanguage::English)),
            "Enable Vietnamese input"
        );
    }

    fn update_menu_label_matches_distribution_channel() {
        let english = language(ResolvedLanguage::English);
        #[cfg(feature = "msix-distribution")]
        assert_eq!(update_menu_label(english), "Open Microsoft Store");
        #[cfg(feature = "standalone-distribution")]
        assert_eq!(update_menu_label(english), "Check for updates");
    }
}
