//! Tray icon loading, message-window creation, and notify-icon tip helpers.

use std::mem::size_of;

use vibekey_localization::{LanguageConfig, LanguageKey};
use vibekey_settings::{LanguageMode, TrayIconStyle};
use windows::Win32::{
    Foundation::HINSTANCE, Foundation::HWND, Foundation::LPARAM, Foundation::LRESULT,
    Foundation::WPARAM, System::LibraryLoader::GetModuleHandleW, UI::HiDpi::GetDpiForSystem,
    UI::Shell::NIF_ICON, UI::Shell::NIF_MESSAGE, UI::Shell::NIF_TIP, UI::Shell::NOTIFYICONDATAW,
    UI::WindowsAndMessaging::CS_HREDRAW, UI::WindowsAndMessaging::CS_VREDRAW,
    UI::WindowsAndMessaging::CW_USEDEFAULT, UI::WindowsAndMessaging::DestroyIcon,
    UI::WindowsAndMessaging::HICON, UI::WindowsAndMessaging::IMAGE_ICON,
    UI::WindowsAndMessaging::LoadImageW, UI::WindowsAndMessaging::RegisterClassW,
    UI::WindowsAndMessaging::WNDCLASSW, UI::WindowsAndMessaging::WS_OVERLAPPED,
};
use windows::core::{Error, PCWSTR, w};

use super::{TRAY_MESSAGE, TRAY_UID, theme::TaskbarTheme};
use crate::constants::RUNTIME_WINDOW_CLASS;

const WINDOW_CLASS: PCWSTR = RUNTIME_WINDOW_CLASS;
const TRAY_FLUENT_V_ON_DARK_ICON_RESOURCE_ID: usize = 2;
const TRAY_FLUENT_E_ON_DARK_ICON_RESOURCE_ID: usize = 3;
const TRAY_CLASSIC_V_ICON_RESOURCE_ID: usize = 4;
const TRAY_CLASSIC_E_ICON_RESOURCE_ID: usize = 5;
const TRAY_LOGO_RESOURCE_ID: usize = 6;
const TRAY_FLUENT_V_ON_LIGHT_ICON_RESOURCE_ID: usize = 7;
const TRAY_FLUENT_E_ON_LIGHT_ICON_RESOURCE_ID: usize = 8;
pub(super) fn create_message_window(
    window_proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
) -> windows::core::Result<HWND> {
    let module = unsafe { GetModuleHandleW(None) };
    let Ok(module) = module else {
        return Err(Error::from_thread());
    };
    let instance = HINSTANCE(module.0);
    let class = WNDCLASSW {
        style: (CS_HREDRAW | CS_VREDRAW),
        lpfnWndProc: Some(window_proc),
        hInstance: instance,
        lpszClassName: WINDOW_CLASS,
        ..WNDCLASSW::default()
    };

    unsafe {
        let _ = RegisterClassW(&class);
        windows::Win32::UI::WindowsAndMessaging::CreateWindowExW(
            Default::default(),
            WINDOW_CLASS,
            w!("VibeKey Runtime"),
            WS_OVERLAPPED,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            None,
            None,
            Some(instance),
            None,
        )
    }
}

pub(super) fn load_status_icon(
    language_mode: LanguageMode,
    style: TrayIconStyle,
    show_status: bool,
    taskbar_theme: TaskbarTheme,
) -> HICON {
    let module = unsafe { GetModuleHandleW(None) };
    let Ok(module) = module else {
        return Default::default();
    };
    let instance = HINSTANCE(module.0);
    let resource =
        PCWSTR(tray_icon_resource(language_mode, style, show_status, taskbar_theme) as *const u16);
    unsafe {
        // SM_CXSMICON is DPI-virtualized and may stay at 16 even on a 150%
        // taskbar. Request the physical pixel size so Windows can select the
        // matching ICO frame instead of enlarging a blurry 16 px bitmap.
        let size = tray_icon_size_for_dpi(GetDpiForSystem());
        let handle = LoadImageW(
            Some(instance),
            resource,
            IMAGE_ICON,
            size,
            size,
            Default::default(),
        );
        handle.map(|h| HICON(h.0)).unwrap_or_default()
    }
}

const fn tray_icon_size_for_dpi(dpi: u32) -> i32 {
    let dpi = if dpi < 96 { 96 } else { dpi };
    ((16 * dpi + 48) / 96) as i32
}

pub(super) fn notify_data(
    hwnd: HWND,
    icon: HICON,
    language_mode: LanguageMode,
    show_status: bool,
    language: LanguageConfig,
) -> NOTIFYICONDATAW {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_UID,
        uFlags: (NIF_MESSAGE | NIF_ICON | NIF_TIP),
        uCallbackMessage: TRAY_MESSAGE,
        hIcon: icon,
        ..NOTIFYICONDATAW::default()
    };
    write_tip(&mut data, status_tip(language_mode, show_status, language));
    data
}

/// Hover tip text for the notify icon.
pub(crate) fn status_tip(
    language_mode: LanguageMode,
    show_status: bool,
    language: LanguageConfig,
) -> &'static str {
    if !show_status {
        "VibeKey"
    } else if language_mode == LanguageMode::Vietnamese {
        language.text(LanguageKey::TrayTipVietnamese)
    } else {
        language.text(LanguageKey::TrayTipEnglish)
    }
}

fn write_tip(data: &mut NOTIFYICONDATAW, tip: &str) {
    write_wide(&mut data.szTip, tip);
}

pub(super) fn write_wide<const N: usize>(destination: &mut [u16; N], value: &str) {
    for (slot, unit) in destination.iter_mut().zip(value.encode_utf16().chain([0])) {
        *slot = unit;
    }
}

pub(super) fn wide_null(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}

pub(super) fn destroy_icon(icon: HICON) {
    if !icon.0.is_null() {
        // SAFETY: the HICON was created by LoadImageW and is owned by TrayIcon.
        let _ = unsafe { DestroyIcon(icon) };
    }
}

/// Resource id for the tray icon matching style, status visibility, and mode.
pub(crate) const fn tray_icon_resource(
    language_mode: LanguageMode,
    style: TrayIconStyle,
    show_status: bool,
    taskbar_theme: TaskbarTheme,
) -> usize {
    match (style, show_status, language_mode, taskbar_theme) {
        (_, false, _, _) => TRAY_LOGO_RESOURCE_ID,
        (TrayIconStyle::Fluent, true, LanguageMode::Vietnamese, TaskbarTheme::Light) => {
            TRAY_FLUENT_V_ON_LIGHT_ICON_RESOURCE_ID
        }
        (TrayIconStyle::Fluent, true, LanguageMode::English, TaskbarTheme::Light) => {
            TRAY_FLUENT_E_ON_LIGHT_ICON_RESOURCE_ID
        }
        (TrayIconStyle::Fluent, true, LanguageMode::Vietnamese, TaskbarTheme::Dark) => {
            TRAY_FLUENT_V_ON_DARK_ICON_RESOURCE_ID
        }
        (TrayIconStyle::Fluent, true, LanguageMode::English, TaskbarTheme::Dark) => {
            TRAY_FLUENT_E_ON_DARK_ICON_RESOURCE_ID
        }
        (TrayIconStyle::Classic, true, LanguageMode::Vietnamese, _) => {
            TRAY_CLASSIC_V_ICON_RESOURCE_ID
        }
        (TrayIconStyle::Classic, true, LanguageMode::English, _) => TRAY_CLASSIC_E_ICON_RESOURCE_ID,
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
    fn cases_status_tip_matches_language_mode_and_tray_icon_size_uses_physical_dpi_pixels() {
        status_tip_matches_language_mode();
        tray_icon_size_uses_physical_dpi_pixels();
    }

    fn status_tip_matches_language_mode() {
        assert_eq!(
            status_tip(
                LanguageMode::Vietnamese,
                true,
                language(ResolvedLanguage::Vietnamese)
            ),
            "VibeKey - Tiếng Việt"
        );
        assert_eq!(
            status_tip(
                LanguageMode::English,
                true,
                language(ResolvedLanguage::English)
            ),
            "VibeKey - English"
        );
        assert_eq!(
            status_tip(
                LanguageMode::Vietnamese,
                false,
                language(ResolvedLanguage::English)
            ),
            "VibeKey"
        );
    }

    fn tray_icon_size_uses_physical_dpi_pixels() {
        assert_eq!(tray_icon_size_for_dpi(96), 16);
        assert_eq!(tray_icon_size_for_dpi(120), 20);
        assert_eq!(tray_icon_size_for_dpi(144), 24);
        assert_eq!(tray_icon_size_for_dpi(168), 28);
        assert_eq!(tray_icon_size_for_dpi(192), 32);
    }

    #[test]
    fn tray_icon_resource_matches_style_status_and_language_mode() {
        use LanguageMode::{English as E, Vietnamese as V};
        use TaskbarTheme::{Dark as D, Light as L};
        use TrayIconStyle::{Classic as C, Fluent as F};

        let cases = [
            (V, F, true, D, TRAY_FLUENT_V_ON_DARK_ICON_RESOURCE_ID),
            (E, F, true, D, TRAY_FLUENT_E_ON_DARK_ICON_RESOURCE_ID),
            (V, F, true, L, TRAY_FLUENT_V_ON_LIGHT_ICON_RESOURCE_ID),
            (E, F, true, L, TRAY_FLUENT_E_ON_LIGHT_ICON_RESOURCE_ID),
            (V, C, true, L, TRAY_CLASSIC_V_ICON_RESOURCE_ID),
            (E, C, true, D, TRAY_CLASSIC_E_ICON_RESOURCE_ID),
            (V, F, false, L, TRAY_LOGO_RESOURCE_ID),
            (E, C, false, D, TRAY_LOGO_RESOURCE_ID),
        ];

        for (mode, style, show_status, theme, expected) in cases {
            assert_eq!(
                tray_icon_resource(mode, style, show_status, theme),
                expected
            );
        }
    }
}
