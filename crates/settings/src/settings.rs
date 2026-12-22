use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, hash_map::Entry};

use crate::{
    AccentColor, AppLanguage, Encoding, LanguageMode, ThemeMode, TonePlacement, TrayIconStyle,
    TypingMethod,
    shortcut::{ShortcutAction, ShortcutBinding, ShortcutConflict},
};

/// Configurable keyboard shortcuts exposed by the Settings application.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HotkeyConfig {
    /// Shortcut that enables or disables all input processing.
    pub master_switch: ShortcutBinding,
    /// Shortcut that switches between Vietnamese and English input.
    pub switch_language: ShortcutBinding,
    /// Shortcut that opens the Settings application.
    pub open_settings: ShortcutBinding,
    /// Shortcut that restores raw keys retained by the active composition.
    pub restore_raw: ShortcutBinding,
    /// Shortcut that temporarily disables input processing.
    pub quick_disable: ShortcutBinding,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            master_switch: ShortcutBinding::Disabled,
            switch_language: binding("Ctrl+Shift"),
            open_settings: binding("Ctrl+Alt+V"),
            restore_raw: binding("Escape"),
            quick_disable: binding("Ctrl+Alt+D"),
        }
    }
}

fn binding(value: &str) -> ShortcutBinding {
    ShortcutBinding::parse(value).expect("built-in shortcut defaults must be valid")
}

impl HotkeyConfig {
    /// Returns all conflicting active shortcut assignments in stable product order.
    pub fn conflicts(&self) -> Vec<ShortcutConflict> {
        let mut assigned = HashMap::<ShortcutBinding, ShortcutAction>::new();
        ShortcutAction::ALL
            .into_iter()
            .filter_map(|action| self.conflict_for(action, &mut assigned))
            .collect()
    }

    fn conflict_for(
        &self,
        action: ShortcutAction,
        assigned: &mut HashMap<ShortcutBinding, ShortcutAction>,
    ) -> Option<ShortcutConflict> {
        let binding = self.binding(action);
        if binding.is_disabled() {
            return None;
        }
        match assigned.entry(binding) {
            Entry::Occupied(entry) => Some(ShortcutConflict {
                first: *entry.get(),
                second: action,
                binding,
            }),
            Entry::Vacant(entry) => {
                entry.insert(action);
                None
            }
        }
    }

    /// Validates that every active product action has a unique chord.
    ///
    /// # Errors
    ///
    /// Returns all detected conflicts when two or more actions share a chord.
    pub fn validate(&self) -> Result<(), Vec<ShortcutConflict>> {
        let conflicts = self.conflicts();
        if conflicts.is_empty() {
            Ok(())
        } else {
            Err(conflicts)
        }
    }

    /// Returns the binding assigned to one product action.
    pub const fn binding(&self, action: ShortcutAction) -> ShortcutBinding {
        match action {
            ShortcutAction::MasterSwitch => self.master_switch,
            ShortcutAction::SwitchLanguage => self.switch_language,
            ShortcutAction::OpenSettings => self.open_settings,
            ShortcutAction::RestoreRaw => self.restore_raw,
            ShortcutAction::QuickDisable => self.quick_disable,
        }
    }
}

/// General application lifecycle and update preferences.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralSettings {
    /// Whether VibeKey starts when the user signs in.
    pub start_with_windows: bool,
    /// Whether the previous input state is restored at startup.
    pub restore_previous_state: bool,
    /// Whether the Settings window is shown at startup.
    pub show_settings_on_startup: bool,
    /// Whether standalone builds check for updates automatically.
    pub auto_check_updates: bool,
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            start_with_windows: false,
            restore_previous_state: true,
            show_settings_on_startup: true,
            auto_check_updates: true,
        }
    }
}

/// Visual and localization preferences for VibeKey UI surfaces.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceSettings {
    /// Theme used by the Settings application.
    pub theme: ThemeMode,
    /// Language used by application UI text.
    pub app_language: AppLanguage,
    /// Accent color used by application controls.
    pub accent_color: AccentColor,
    /// Visual style of the notification-area icon.
    pub tray_icon_style: TrayIconStyle,
    /// Whether the tray icon displays the active input mode.
    pub show_tray_status: bool,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::default(),
            app_language: AppLanguage::default(),
            accent_color: AccentColor::default(),
            tray_icon_style: TrayIconStyle::default(),
            show_tray_status: true,
        }
    }
}

/// Settings that configure Vietnamese input processing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct InputSettings {
    /// Currently selected input language mode.
    pub language_mode: LanguageMode,
    /// Encoding used for generated text.
    pub encoding: Encoding,
    /// Typing convention used by the composition engine.
    pub typing_method: TypingMethod,
    /// Tone placement convention used by the composition engine.
    pub tone_placement: TonePlacement,
    /// Whether the first letter after a sentence boundary is capitalized.
    pub auto_capitalize: bool,
    /// Restore composed text when a clear URL, email, path, or identifier marker is typed.
    pub smart_restore: bool,
}

/// Per-application input overrides. Fields set to `None` inherit global settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppProfile {
    /// Executable basename used for matching, such as `notepad.exe`.
    pub executable: String,
    /// Full executable path used by the settings UI for app icons.
    /// This field is not used for runtime matching.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub executable_path: Option<String>,
    /// Per-application language mode override.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language_mode: Option<LanguageMode>,
    /// Per-application text expansion override.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expansion_enabled: Option<bool>,
    /// Per-application auto-capitalization override.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_capitalize: Option<bool>,
}

/// Privacy-preserving local diagnostic preferences.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiagnosticsSettings {
    /// Whether VibeKey records typed operational events on this device.
    pub enabled: bool,
}

/// A shortcut and its replacement text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextExpansionEntry {
    /// Text that triggers the expansion.
    pub shortcut: String,
    /// Text inserted when the shortcut is committed.
    pub value: String,
}

/// Complete user-configurable settings document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    /// Lifecycle and update preferences.
    pub general: GeneralSettings,
    /// UI appearance and language preferences.
    pub appearance: AppearanceSettings,
    /// Vietnamese input preferences.
    pub input: InputSettings,
    /// Local diagnostic recording preferences.
    pub diagnostics: DiagnosticsSettings,
    /// Configurable keyboard shortcuts.
    pub hotkeys: HotkeyConfig,
    /// Whether text expansion rules are active.
    pub text_expansion_enabled: bool,
    /// Ordered text expansion rules.
    pub text_expansions: Vec<TextExpansionEntry>,
    /// Per-application input profiles.
    #[serde(default)]
    pub app_profiles: Vec<AppProfile>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            general: GeneralSettings::default(),
            appearance: AppearanceSettings::default(),
            input: InputSettings::default(),
            diagnostics: DiagnosticsSettings::default(),
            hotkeys: HotkeyConfig::default(),
            text_expansion_enabled: false,
            text_expansions: default_text_expansions(),
            app_profiles: Vec::new(),
        }
    }
}

impl AppSettings {
    /// Validates all settings that have cross-field or product constraints.
    ///
    /// # Errors
    ///
    /// Returns [`crate::SettingsError::InvalidValue`] when shortcut bindings
    /// conflict, a text expansion is invalid or duplicated, or a profile is invalid.
    pub fn validate(&self) -> Result<(), crate::SettingsError> {
        self.hotkeys
            .validate()
            .map_err(|_| crate::SettingsError::InvalidValue)?;
        validate_text_expansion_entries(&self.text_expansions)?;
        validate_app_profiles(&self.app_profiles)?;
        Ok(())
    }

    /// Finds a profile by exact executable basename, ignoring surrounding
    /// whitespace and ASCII case.
    pub fn find_profile(&self, executable: &str) -> Option<&AppProfile> {
        crate::find_app_profile(&self.app_profiles, executable)
    }
}

fn validate_text_expansion_entries(
    entries: &[TextExpansionEntry],
) -> Result<(), crate::SettingsError> {
    let mut shortcuts = HashSet::with_capacity(entries.len());
    for entry in entries {
        let validated = crate::validate_text_expansion(&entry.shortcut, &entry.value)
            .map_err(|_| crate::SettingsError::InvalidValue)?;
        if !shortcuts.insert(validated.shortcut) {
            return Err(crate::SettingsError::InvalidValue);
        }
    }
    Ok(())
}

fn validate_app_profiles(profiles: &[AppProfile]) -> Result<(), crate::SettingsError> {
    let mut executables = HashSet::with_capacity(profiles.len());
    for profile in profiles {
        let executable = profile.executable.trim();
        if executable.is_empty() || executable.contains(['\\', '/']) {
            return Err(crate::SettingsError::InvalidValue);
        }
        if !executables.insert(executable.to_ascii_lowercase()) {
            return Err(crate::SettingsError::InvalidValue);
        }
    }
    Ok(())
}

fn default_text_expansions() -> Vec<TextExpansionEntry> {
    [
        ("dc", "được"),
        ("ko", "không"),
        ("tg", "thời gian"),
        ("vs", "với"),
    ]
    .into_iter()
    .map(|(shortcut, value)| TextExpansionEntry {
        shortcut: shortcut.to_owned(),
        value: value.to_owned(),
    })
    .collect()
}
