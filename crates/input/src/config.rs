use vibekey_composition::{EngineConfig, InputMethod, TonePlacement};
use vibekey_expansion::{ExpansionRule, ExpansionTable, RuleError};
use vibekey_settings::{
    AppProfile, AppSettings, EffectiveInputConfig, InputSettings, LanguageMode,
    TonePlacement as SettingsTonePlacement, TypingMethod,
};

/// Typing configuration shared by input adapters.
#[derive(Clone, Debug)]
pub struct InputConfig {
    pub language_mode: LanguageMode,
    pub engine: EngineConfig,
    pub auto_capitalize: bool,
    pub smart_restore: bool,
    pub expansion_enabled: bool,
    pub expansion_table: ExpansionTable,
}

impl Default for InputConfig {
    fn default() -> Self {
        Self {
            language_mode: LanguageMode::Vietnamese,
            engine: EngineConfig::default(),
            auto_capitalize: false,
            smart_restore: false,
            expansion_enabled: false,
            expansion_table: ExpansionTable::default(),
        }
    }
}

impl From<&InputSettings> for InputConfig {
    fn from(settings: &InputSettings) -> Self {
        let input_method = match settings.typing_method {
            TypingMethod::Telex => InputMethod::Telex,
            TypingMethod::SimpleTelex => InputMethod::SimpleTelex,
            TypingMethod::VNI => InputMethod::Vni,
        };
        let tone_placement = match settings.tone_placement {
            SettingsTonePlacement::Traditional => TonePlacement::Traditional,
            SettingsTonePlacement::Modern => TonePlacement::Modern,
        };

        Self {
            language_mode: settings.language_mode,
            engine: EngineConfig {
                input_method,
                tone_placement,
            },
            auto_capitalize: settings.auto_capitalize,
            smart_restore: settings.smart_restore,
            ..Self::default()
        }
    }
}

impl TryFrom<&AppSettings> for InputConfig {
    type Error = RuleError;

    /// Prepares global typing settings, validating all expansion rules.
    ///
    /// The compiled table is retained even when global expansion is disabled,
    /// so an application profile can enable it via [`Self::with_profile`].
    fn try_from(settings: &AppSettings) -> Result<Self, Self::Error> {
        let rules = settings
            .text_expansions
            .iter()
            .map(|entry| ExpansionRule::new(entry.shortcut.clone(), entry.value.clone()))
            .collect::<Result<Vec<_>, _>>()?;

        Ok(Self {
            expansion_enabled: settings.text_expansion_enabled,
            expansion_table: ExpansionTable::new(rules)?,
            ..Self::from(&settings.input)
        })
    }
}

impl InputConfig {
    /// Applies an optional profile to the global typing configuration.
    pub fn with_profile(&self, profile: Option<&AppProfile>) -> Self {
        let effective = EffectiveInputConfig::resolve_overrides(
            self.language_mode,
            self.expansion_enabled,
            self.auto_capitalize,
            profile,
        );
        Self::from_effective(
            self.engine,
            self.smart_restore,
            effective,
            &self.expansion_table,
        )
    }

    /// Builds an active session config using resolved input settings.
    pub fn from_effective(
        engine: EngineConfig,
        smart_restore: bool,
        effective: EffectiveInputConfig,
        expansion_table: &ExpansionTable,
    ) -> Self {
        Self {
            language_mode: effective.language_mode,
            engine,
            auto_capitalize: effective.auto_capitalize,
            smart_restore,
            expansion_enabled: effective.expansion_enabled,
            expansion_table: if effective.expansion_enabled {
                expansion_table.clone()
            } else {
                ExpansionTable::default()
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_input_methods_and_tone_placement() {
        let cases = [
            (TypingMethod::Telex, InputMethod::Telex),
            (TypingMethod::SimpleTelex, InputMethod::SimpleTelex),
            (TypingMethod::VNI, InputMethod::Vni),
        ];
        for (typing_method, input_method) in cases {
            let settings = InputSettings {
                typing_method,
                tone_placement: SettingsTonePlacement::Modern,
                language_mode: LanguageMode::English,
                auto_capitalize: true,
                smart_restore: true,
                ..InputSettings::default()
            };
            let config = InputConfig::from(&settings);

            assert_eq!(config.engine.input_method, input_method);
            assert_eq!(config.engine.tone_placement, TonePlacement::Modern);
            assert_eq!(config.language_mode, LanguageMode::English);
            assert!(config.auto_capitalize);
            assert!(config.smart_restore);
            assert!(!config.expansion_enabled);
            assert!(config.expansion_table.is_empty());
        }
    }
}
