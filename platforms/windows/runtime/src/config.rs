use vibekey_composition::EngineConfig;
use vibekey_expansion::ExpansionTable;
use vibekey_input::InputConfig;
use vibekey_settings::{
    AppLanguage, AppProfile, AppSettings, EffectiveInputConfig, HotkeyConfig, InputSettings,
    LanguageMode, TrayIconStyle,
};

use crate::RuntimeError;

/// Settings snapshot consumed by the resident typing runtime.
#[derive(Clone, Debug)]
pub struct RuntimeConfig {
    /// Vietnamese vs English typing mode (`input.language_mode`).
    pub language_mode: LanguageMode,
    pub engine_config: EngineConfig,
    pub auto_capitalize: bool,
    pub smart_restore: bool,
    /// Whether local privacy-safe diagnostic recording is enabled.
    pub diagnostics_enabled: bool,
    /// Validated product shortcut settings.
    pub hotkeys: HotkeyConfig,
    pub auto_check_updates: bool,
    pub tray_icon_style: TrayIconStyle,
    pub show_tray_status: bool,
    /// UI catalog language preference (`appearance.app_language`).
    pub app_language: AppLanguage,
    pub expansion_enabled: bool,
    pub expansion_table: ExpansionTable,
    /// Per-application input profiles.
    pub profiles: Vec<AppProfile>,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            language_mode: LanguageMode::Vietnamese,
            engine_config: EngineConfig::default(),
            auto_capitalize: false,
            smart_restore: false,
            diagnostics_enabled: false,
            hotkeys: HotkeyConfig::default(),
            auto_check_updates: true,
            tray_icon_style: TrayIconStyle::default(),
            show_tray_status: true,
            app_language: AppLanguage::System,
            expansion_enabled: false,
            expansion_table: ExpansionTable::default(),
            profiles: Vec::new(),
        }
    }
}

impl RuntimeConfig {
    pub(crate) fn session_config_with_profile(&self, profile: Option<&AppProfile>) -> InputConfig {
        let effective = EffectiveInputConfig::resolve_overrides(
            self.language_mode,
            self.expansion_enabled,
            self.auto_capitalize,
            profile,
        );
        InputConfig::from_effective(
            self.engine_config,
            self.smart_restore,
            effective,
            &self.expansion_table,
        )
    }

    fn from_session_config(config: InputConfig) -> Self {
        Self {
            language_mode: config.language_mode,
            engine_config: config.engine,
            auto_capitalize: config.auto_capitalize,
            smart_restore: config.smart_restore,
            expansion_enabled: config.expansion_enabled,
            expansion_table: config.expansion_table,
            ..Self::default()
        }
    }
}

impl TryFrom<&AppSettings> for RuntimeConfig {
    type Error = RuntimeError;

    fn try_from(settings: &AppSettings) -> Result<Self, Self::Error> {
        let session =
            InputConfig::try_from(settings).map_err(|_| RuntimeError::InvalidTextExpansion)?;
        Ok(Self {
            hotkeys: settings.hotkeys.clone(),
            auto_check_updates: settings.general.auto_check_updates,
            diagnostics_enabled: settings.diagnostics.enabled,
            tray_icon_style: settings.appearance.tray_icon_style,
            show_tray_status: settings.appearance.show_tray_status,
            app_language: settings.appearance.app_language,
            profiles: settings.app_profiles.clone(),
            ..Self::from_session_config(session)
        })
    }
}
impl TryFrom<&InputSettings> for RuntimeConfig {
    type Error = RuntimeError;

    fn try_from(settings: &InputSettings) -> Result<Self, Self::Error> {
        Ok(Self::from_session_config(InputConfig::from(settings)))
    }
}

pub(crate) const fn opposite_mode(mode: LanguageMode) -> LanguageMode {
    match mode {
        LanguageMode::Vietnamese => LanguageMode::English,
        LanguageMode::English => LanguageMode::Vietnamese,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_settings_conversion_keeps_platform_defaults() {
        let runtime = RuntimeConfig::try_from(&InputSettings::default()).unwrap();
        assert_eq!(runtime.hotkeys, HotkeyConfig::default());
        assert!(runtime.auto_check_updates);
        assert!(runtime.show_tray_status);
    }

    #[test]
    fn maps_app_settings_into_full_runtime_config() {
        let mut settings = AppSettings::default();
        settings.input.language_mode = LanguageMode::English;
        settings.input.auto_capitalize = true;
        settings.diagnostics.enabled = true;
        settings.hotkeys.switch_language = "Alt+Z".parse().unwrap();
        settings.general.auto_check_updates = false;
        settings.appearance.tray_icon_style = TrayIconStyle::Classic;
        settings.appearance.show_tray_status = false;
        settings.appearance.app_language = AppLanguage::Vietnamese;
        settings.text_expansion_enabled = true;

        settings.app_profiles.push(AppProfile {
            executable: "Code.exe".to_owned(),
            executable_path: None,
            language_mode: Some(LanguageMode::English),
            expansion_enabled: None,
            auto_capitalize: None,
        });

        let runtime = RuntimeConfig::try_from(&settings).unwrap();
        assert_eq!(runtime.profiles, settings.app_profiles);
        assert_eq!(runtime.language_mode, LanguageMode::English);
        assert!(runtime.auto_capitalize);
        assert!(runtime.diagnostics_enabled);
        assert!(!runtime.auto_check_updates);
        assert_eq!(runtime.tray_icon_style, TrayIconStyle::Classic);
        assert!(!runtime.show_tray_status);
        assert_eq!(runtime.app_language, AppLanguage::Vietnamese);
        assert!(runtime.expansion_enabled);
        assert_eq!(
            runtime.expansion_table.lookup("dc").unwrap().replacement,
            "được"
        );
        assert_eq!(runtime.hotkeys, settings.hotkeys);
    }

    #[test]
    fn maps_duplicate_expansion_to_runtime_error() {
        let mut settings = AppSettings::default();
        settings
            .text_expansions
            .push(vibekey_settings::TextExpansionEntry {
                shortcut: "DC".to_owned(),
                value: "duplicate".to_owned(),
            });
        assert!(matches!(
            RuntimeConfig::try_from(&settings),
            Err(RuntimeError::InvalidTextExpansion)
        ));
    }

    #[test]
    fn retains_expansions_for_app_profiles_when_globally_disabled() {
        let mut settings = AppSettings::default();
        settings.app_profiles.push(AppProfile {
            executable: "editor.exe".to_owned(),
            executable_path: None,
            language_mode: None,
            expansion_enabled: Some(true),
            auto_capitalize: None,
        });

        let runtime = RuntimeConfig::try_from(&settings).unwrap();
        let session = runtime.session_config_with_profile(runtime.profiles.first());

        assert!(session.expansion_enabled);
        assert_eq!(
            session.expansion_table.lookup("dc").unwrap().replacement,
            "được"
        );
        assert!(
            runtime
                .session_config_with_profile(None)
                .expansion_table
                .is_empty()
        );
    }
}
