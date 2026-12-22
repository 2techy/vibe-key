use vibekey_localization::LanguageKey;
use vibekey_settings::AppLanguage;
use windows::Win32::{
    UI::WindowsAndMessaging::MB_ICONINFORMATION, UI::WindowsAndMessaging::MB_OK,
    UI::WindowsAndMessaging::MessageBoxW,
};
use windows::core::HSTRING;

use crate::language_config;

pub fn notify_already_running(app_language: AppLanguage) {
    let language = language_config(app_language);
    let title = HSTRING::from(language.text(LanguageKey::RuntimeAlreadyRunningTitle));
    let message = HSTRING::from(language.text(LanguageKey::RuntimeAlreadyRunningMessage));
    // SAFETY: title and message are live HSTRING values for the MessageBoxW call.
    let _ = unsafe { MessageBoxW(None, &message, &title, MB_OK | MB_ICONINFORMATION) };
}
