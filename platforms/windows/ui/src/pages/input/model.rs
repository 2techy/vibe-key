//! Pure Input-page mappings, localized copy selection, and settings reducers.

use vibekey_localization::{LanguageConfig, LanguageKey};
use vibekey_settings::{AppSettings, LanguageMode, TonePlacement, TypingMethod};

pub(super) const fn language_mode_index(mode: LanguageMode) -> i32 {
    match mode {
        LanguageMode::Vietnamese => 0,
        LanguageMode::English => 1,
    }
}

pub(super) const fn language_mode_from_index(index: i32) -> LanguageMode {
    if index == 1 {
        LanguageMode::English
    } else {
        LanguageMode::Vietnamese
    }
}

pub(super) const fn typing_method_index(method: TypingMethod) -> i32 {
    match method {
        TypingMethod::Telex => 0,
        TypingMethod::SimpleTelex => 1,
        TypingMethod::VNI => 2,
    }
}

pub(super) const fn typing_method_from_index(index: i32) -> TypingMethod {
    match index {
        1 => TypingMethod::SimpleTelex,
        2 => TypingMethod::VNI,
        _ => TypingMethod::Telex,
    }
}

pub(super) const fn tone_placement_index(placement: TonePlacement) -> i32 {
    match placement {
        TonePlacement::Traditional => 0,
        TonePlacement::Modern => 1,
    }
}

pub(super) const fn tone_placement_from_index(index: i32) -> TonePlacement {
    if index == 1 {
        TonePlacement::Modern
    } else {
        TonePlacement::Traditional
    }
}

pub(super) fn typing_method_label(method: TypingMethod, language: LanguageConfig) -> &'static str {
    match method {
        TypingMethod::Telex => "Telex",
        TypingMethod::SimpleTelex => language.text(LanguageKey::InputTypingMethodSimpleTelex),
        TypingMethod::VNI => "VNI",
    }
}

pub(super) fn tone_placement_label(
    placement: TonePlacement,
    language: LanguageConfig,
) -> &'static str {
    language.text(tone_placement_copy(placement).0)
}

pub(super) fn typing_method_description(
    method: TypingMethod,
    language: LanguageConfig,
) -> &'static str {
    match method {
        TypingMethod::Telex => language.text(LanguageKey::InputTypingMethodTelexDescription),
        TypingMethod::SimpleTelex => language.text(LanguageKey::InputTypingMethodSimpleDescription),
        TypingMethod::VNI => language.text(LanguageKey::InputTypingMethodVniDescription),
    }
}

pub(super) fn tone_placement_description(
    placement: TonePlacement,
    language: LanguageConfig,
) -> &'static str {
    language.text(tone_placement_copy(placement).1)
}

fn tone_placement_copy(placement: TonePlacement) -> (LanguageKey, LanguageKey) {
    match placement {
        TonePlacement::Traditional => (
            LanguageKey::InputTonePlacementTraditional,
            LanguageKey::InputTonePlacementTraditionalDescription,
        ),
        TonePlacement::Modern => (
            LanguageKey::InputTonePlacementModern,
            LanguageKey::InputTonePlacementModernDescription,
        ),
    }
}

pub(super) fn language_mode_description(
    mode: LanguageMode,
    language: LanguageConfig,
) -> &'static str {
    match mode {
        LanguageMode::Vietnamese => language.text(LanguageKey::InputModeVietnameseDescription),
        LanguageMode::English => language.text(LanguageKey::InputModeEnglishDescription),
    }
}

pub(super) fn update_language_mode(mut settings: AppSettings, mode: LanguageMode) -> AppSettings {
    settings.input.language_mode = mode;
    settings
}

pub(super) fn update_typing_method(mut settings: AppSettings, method: TypingMethod) -> AppSettings {
    settings.input.typing_method = method;
    settings
}

pub(super) fn update_tone_placement(
    mut settings: AppSettings,
    placement: TonePlacement,
) -> AppSettings {
    settings.input.tone_placement = placement;
    settings
}

pub(super) fn update_auto_capitalize(mut settings: AppSettings, enabled: bool) -> AppSettings {
    settings.input.auto_capitalize = enabled;
    settings
}

pub(super) fn update_smart_restore(mut settings: AppSettings, enabled: bool) -> AppSettings {
    settings.input.smart_restore = enabled;
    settings
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibekey_settings::AppLanguage;

    fn vi() -> LanguageConfig {
        LanguageConfig::from_system_language(AppLanguage::Vietnamese, false)
    }

    #[test]
    fn cases_dropdown_mappings_round_trip_and_reducers_only_update_owned_input_fields() {
        dropdown_mappings_round_trip();
        reducers_only_update_owned_input_fields();
    }

    fn dropdown_mappings_round_trip() {
        for mode in [LanguageMode::Vietnamese, LanguageMode::English] {
            assert_eq!(language_mode_from_index(language_mode_index(mode)), mode);
        }
        for method in [
            TypingMethod::Telex,
            TypingMethod::SimpleTelex,
            TypingMethod::VNI,
        ] {
            assert_eq!(
                typing_method_from_index(typing_method_index(method)),
                method
            );
        }
        for placement in [TonePlacement::Traditional, TonePlacement::Modern] {
            assert_eq!(
                tone_placement_from_index(tone_placement_index(placement)),
                placement
            );
        }
    }

    fn reducers_only_update_owned_input_fields() {
        let initial = AppSettings::default();
        let language = update_language_mode(initial.clone(), LanguageMode::English);
        let method = update_typing_method(initial.clone(), TypingMethod::VNI);
        let tone = update_tone_placement(initial.clone(), TonePlacement::Modern);
        let capitalize = update_auto_capitalize(initial.clone(), true);
        let smart_restore = update_smart_restore(capitalize.clone(), true);

        assert_eq!(language.input.language_mode, LanguageMode::English);
        assert_eq!(method.input.typing_method, TypingMethod::VNI);
        assert_eq!(tone.input.tone_placement, TonePlacement::Modern);
        assert!(capitalize.input.auto_capitalize);
        let mut expected = capitalize.clone();
        expected.input.smart_restore = true;
        assert_eq!(smart_restore, expected);
        assert_eq!(update_smart_restore(smart_restore, false), capitalize);
        for updated in [language, method, tone, capitalize] {
            assert_eq!(updated.hotkeys, initial.hotkeys);
            assert_eq!(updated.general, initial.general);
        }
    }

    #[test]
    fn descriptions_explain_method_and_tone_behavior() {
        assert_eq!(
            typing_method_description(TypingMethod::Telex, vi()),
            "Telex đầy đủ; W đứng riêng tạo Ư."
        );
        assert!(
            typing_method_description(TypingMethod::SimpleTelex, vi()).contains("Giữ nguyên W")
        );
        assert!(typing_method_description(TypingMethod::VNI, vi()).contains("1–5"));
        assert!(tone_placement_description(TonePlacement::Traditional, vi()).contains("hòa"));
        assert!(tone_placement_description(TonePlacement::Modern, vi()).contains("hoà"));
    }
}
