//! Versioned VibeKey settings models, validation, and persistence repositories.
#![warn(missing_docs)]

mod enums;
mod error;
mod profile;
mod settings;
mod settings_store;
mod shortcut;
mod text_expansion;

pub use enums::{
    AccentColor, AppLanguage, Encoding, LanguageMode, ThemeMode, TonePlacement, TrayIconStyle,
    TypingMethod,
};
pub use error::SettingsError;
pub use settings_store::{
    FileSettingsRepository, InMemorySettingsRepository, SETTINGS_SCHEMA_VERSION,
    SettingsRepository, SettingsRevision, SettingsSnapshot, SettingsWarning, load_app_settings,
    load_or_default_app_settings, load_or_default_settings_snapshot, load_settings_snapshot,
    save_app_settings, save_settings_snapshot, settings_path,
};

pub use profile::{EffectiveInputConfig, find_app_profile};
pub use settings::{
    AppProfile, AppSettings, AppearanceSettings, DiagnosticsSettings, GeneralSettings,
    HotkeyConfig, InputSettings, TextExpansionEntry,
};
pub use shortcut::{
    ShortcutAction, ShortcutBinding, ShortcutConflict, ShortcutKey, ShortcutModifiers,
    ShortcutParseError,
};
pub use text_expansion::{
    TextExpansionConflictPolicy, TextExpansionFileError, TextExpansionImportFormat,
    TextExpansionImportPreview, TextExpansionValidationError, apply_text_expansion_import,
    export_text_expansions_yaml, parse_text_expansion_import, prepare_text_expansion_import,
    validate_text_expansion,
};

/// Microsoft Store product identifier for VibeKey.
pub const STORE_PRODUCT_ID: &str = "9PJ4SGJ4SW4R";
/// URI that opens the VibeKey product page in Microsoft Store.
pub const STORE_PRODUCT_URI: &str = "ms-windows-store://pdp/?productid=9PJ4SGJ4SW4R";
/// Web URL for the VibeKey Microsoft Store product page.
pub const STORE_PRODUCT_URL: &str = "https://apps.microsoft.com/detail/9PJ4SGJ4SW4R";
