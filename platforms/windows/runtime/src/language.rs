//! Windows adapter that resolves [`AppLanguage`] against the system UI language.
//!
//! Catalog lookup stays in `vibekey-localization`; this module only detects
//! whether the Windows display language is Vietnamese.

use vibekey_localization::LanguageConfig;
use vibekey_settings::AppLanguage;
use windows::Win32::Globalization::GetUserDefaultUILanguage;

const VIETNAMESE_PRIMARY_LANGUAGE_ID: u16 = 0x2a;
const PRIMARY_LANGUAGE_MASK: u16 = 0x03ff;

/// Builds a [`LanguageConfig`] from the user preference and Windows UI language.
pub fn language_config(preference: AppLanguage) -> LanguageConfig {
    LanguageConfig::from_system_language(preference, system_ui_is_vietnamese())
}

fn system_ui_is_vietnamese() -> bool {
    // SAFETY: GetUserDefaultUILanguage has no preconditions and returns a LANGID.
    let language_id = unsafe { GetUserDefaultUILanguage() };
    language_id & PRIMARY_LANGUAGE_MASK == VIETNAMESE_PRIMARY_LANGUAGE_ID
}
