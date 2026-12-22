use crate::{AppProfile, AppSettings, LanguageMode};

/// Finds a profile by exact executable basename, ignoring surrounding
/// whitespace and ASCII case.
pub fn find_app_profile<'a>(
    profiles: &'a [AppProfile],
    executable: &str,
) -> Option<&'a AppProfile> {
    let executable = executable.trim();
    profiles
        .iter()
        .find(|profile| profile.executable.trim().eq_ignore_ascii_case(executable))
}

/// Effective input settings after applying an optional application profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectiveInputConfig {
    /// Effective Vietnamese/English mode.
    pub language_mode: LanguageMode,
    /// Whether text expansion is active.
    pub expansion_enabled: bool,
    /// Whether sentence-start capitalization is active.
    pub auto_capitalize: bool,
}

impl EffectiveInputConfig {
    /// Resolves profile overrides against global application settings.
    pub fn resolve(settings: &AppSettings, profile: Option<&AppProfile>) -> Self {
        Self::resolve_overrides(
            settings.input.language_mode,
            settings.text_expansion_enabled,
            settings.input.auto_capitalize,
            profile,
        )
    }

    /// Resolves profile overrides against already-mapped global values.
    pub fn resolve_overrides(
        language_mode: LanguageMode,
        expansion_enabled: bool,
        auto_capitalize: bool,
        profile: Option<&AppProfile>,
    ) -> Self {
        Self {
            language_mode: profile
                .and_then(|profile| profile.language_mode)
                .unwrap_or(language_mode),
            expansion_enabled: profile
                .and_then(|profile| profile.expansion_enabled)
                .unwrap_or(expansion_enabled),
            auto_capitalize: profile
                .and_then(|profile| profile.auto_capitalize)
                .unwrap_or(auto_capitalize),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_global_and_partial_profile_overrides() {
        let mut settings = AppSettings::default();
        settings.input.language_mode = LanguageMode::English;
        settings.text_expansion_enabled = true;
        settings.input.auto_capitalize = true;
        let profile = AppProfile {
            executable: "editor.exe".to_owned(),
            executable_path: None,
            language_mode: Some(LanguageMode::Vietnamese),
            expansion_enabled: None,
            auto_capitalize: Some(false),
        };
        assert_eq!(
            EffectiveInputConfig::resolve(&settings, None),
            EffectiveInputConfig {
                language_mode: LanguageMode::English,
                expansion_enabled: true,
                auto_capitalize: true
            }
        );
        assert_eq!(
            EffectiveInputConfig::resolve(&settings, Some(&profile)),
            EffectiveInputConfig {
                language_mode: LanguageMode::Vietnamese,
                expansion_enabled: true,
                auto_capitalize: false
            }
        );
    }
}
