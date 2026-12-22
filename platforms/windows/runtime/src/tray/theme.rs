//! Read-only Windows shell theme detection for tray icon contrast.

use std::mem::size_of;

use windows::Win32::{
    System::Registry::HKEY_CURRENT_USER, System::Registry::RRF_RT_REG_DWORD,
    System::Registry::RegGetValueW,
};
use windows::core::PCWSTR;

const PERSONALIZE_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";
const SYSTEM_USES_LIGHT_THEME_VALUE: &str = "SystemUsesLightTheme";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TaskbarTheme {
    Light,
    Dark,
}

/// Reads the shell color mode without modifying user or system state.
///
/// A missing or unreadable value falls back to the white-on-dark icon, which
/// preserves the application's previous behavior.
pub(super) fn current_theme() -> TaskbarTheme {
    if system_uses_light_theme().unwrap_or(false) {
        TaskbarTheme::Light
    } else {
        TaskbarTheme::Dark
    }
}

fn system_uses_light_theme() -> Option<bool> {
    // The shell owns this value. Treat it as optional implementation state and
    // never write, create, or repair the key from the application.
    let key_path = wide_null(PERSONALIZE_KEY);
    let value_name = wide_null(SYSTEM_USES_LIGHT_THEME_VALUE);
    let mut value = 0_u32;
    let mut byte_count = size_of::<u32>() as u32;
    // SAFETY: both names are NUL-terminated and `value` is a writable
    // DWORD-sized buffer that remains valid for the duration of the call.
    (unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key_path.as_ptr()),
            PCWSTR(value_name.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&mut byte_count),
        )
    }
    .0 == 0)
        .then_some(value != 0)
}

fn wide_null(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}
