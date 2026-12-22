//! Live page summaries and navigation links for the General dashboard.

use reactor::{Callback, View};
use vibekey_localization::{LanguageConfig, LanguageKey};
use vibekey_settings::{AppLanguage, AppSettings, ThemeMode};

use crate::components::row::{LinkRowProps, RowContent, link_row};
use crate::components::section::section;

use super::super::{AppPage, PageContext, input};

const DASHBOARD_PAGES: [AppPage; 5] = [
    AppPage::Input,
    AppPage::TextExpansion,
    AppPage::Profiles,
    AppPage::Shortcuts,
    AppPage::Appearance,
];

pub(super) fn settings_links(props: &PageContext) -> View {
    let language = props.language;
    let links = DASHBOARD_PAGES.map(|target| {
        let description = summary(target, &props.settings, language);
        page_link(props, target, description)
    });

    section(language.text(LanguageKey::GeneralSettingsGroup), links)
}

fn page_link(props: &PageContext, target: AppPage, description: String) -> View {
    let language = props.language;
    let navigate = props.navigate.clone();
    let page_label = target.label(language);
    let automation = language.format(
        LanguageKey::GeneralOpenPageAutomation,
        &[("page", page_label)],
    );
    link_row(LinkRowProps {
        content: RowContent::new(Some(target.fluent_icon().into()), page_label, description),
        button_label: language.text(LanguageKey::CommonOpen).to_owned(),
        automation_name: automation,
        on_click: Callback::new(move |()| navigate.call(target)),
    })
}

fn summary(target: AppPage, settings: &AppSettings, language: LanguageConfig) -> String {
    match target {
        AppPage::Input => input_summary(settings, language),
        AppPage::TextExpansion => text_expansion_summary(settings, language),
        AppPage::Profiles => profiles_summary(settings, language),
        AppPage::Shortcuts => shortcut_summary(settings, language),
        AppPage::Appearance => appearance_summary(settings, language),
        AppPage::General | AppPage::Support => String::new(),
    }
}

fn input_summary(settings: &AppSettings, language: LanguageConfig) -> String {
    let method = input::typing_method_label(settings.input.typing_method, language);
    let tone = input::tone_placement_label(settings.input.tone_placement, language);
    language.format(
        LanguageKey::GeneralInputSummary,
        &[("method", method), ("tone", tone)],
    )
}

fn text_expansion_summary(settings: &AppSettings, language: LanguageConfig) -> String {
    let status = language.text(if settings.text_expansion_enabled {
        LanguageKey::CommonOn
    } else {
        LanguageKey::CommonOff
    });
    let count = settings.text_expansions.len().to_string();
    language.format(
        LanguageKey::GeneralTextExpansionSummary,
        &[("status", status), ("count", &count)],
    )
}

fn profiles_summary(settings: &AppSettings, language: LanguageConfig) -> String {
    let count = settings.app_profiles.len();
    if count == 0 {
        language
            .text(LanguageKey::GeneralProfilesSummaryEmpty)
            .to_owned()
    } else {
        let count_str = count.to_string();
        language.format(
            LanguageKey::GeneralProfilesSummary,
            &[("count", &count_str)],
        )
    }
}

fn shortcut_summary(settings: &AppSettings, language: LanguageConfig) -> String {
    if settings.hotkeys.switch_language.is_disabled() {
        language
            .text(LanguageKey::GeneralShortcutsSummaryDisabled)
            .to_owned()
    } else {
        let key = settings.hotkeys.switch_language.to_string();
        language.format(LanguageKey::GeneralShortcutsSummary, &[("key", &key)])
    }
}

fn appearance_summary(settings: &AppSettings, language: LanguageConfig) -> String {
    language.format(
        LanguageKey::GeneralAppearanceSummary,
        &[
            ("theme", theme_label(settings.appearance.theme, language)),
            (
                "language",
                app_language_label(settings.appearance.app_language, language),
            ),
        ],
    )
}

fn theme_label(theme: ThemeMode, language: LanguageConfig) -> &'static str {
    match theme {
        ThemeMode::System => language.text(LanguageKey::AppearanceThemeSystem),
        ThemeMode::Light => language.text(LanguageKey::AppearanceThemeLight),
        ThemeMode::Dark => language.text(LanguageKey::AppearanceThemeDark),
    }
}

fn app_language_label(language_setting: AppLanguage, language: LanguageConfig) -> &'static str {
    match language_setting {
        AppLanguage::System => language.text(LanguageKey::AppearanceLanguageSystem),
        AppLanguage::English => language.text(LanguageKey::AppearanceLanguageEnglish),
        AppLanguage::Vietnamese => language.text(LanguageKey::AppearanceLanguageVietnamese),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn english() -> LanguageConfig {
        LanguageConfig::from_system_language(AppLanguage::English, false)
    }

    #[test]
    fn cases_dashboard_links_target_the_detail_pages_and_dashboard_summaries_reflect_settings() {
        dashboard_links_target_the_detail_pages();
        dashboard_summaries_reflect_settings();
    }

    fn dashboard_links_target_the_detail_pages() {
        assert_eq!(
            DASHBOARD_PAGES,
            [
                AppPage::Input,
                AppPage::TextExpansion,
                AppPage::Profiles,
                AppPage::Shortcuts,
                AppPage::Appearance,
            ]
        );
    }

    fn dashboard_summaries_reflect_settings() {
        let defaults = AppSettings::default();
        let settings = AppSettings {
            text_expansion_enabled: true,
            hotkeys: vibekey_settings::HotkeyConfig {
                switch_language: "Alt+Z".parse().unwrap(),
                ..defaults.hotkeys.clone()
            },
            appearance: vibekey_settings::AppearanceSettings {
                theme: ThemeMode::Dark,
                app_language: AppLanguage::Vietnamese,
                ..defaults.appearance.clone()
            },
            ..defaults
        };

        assert_eq!(input_summary(&settings, english()), "Telex · Traditional");
        assert_eq!(
            text_expansion_summary(&settings, english()),
            "On · 4 configured"
        );
        assert_eq!(
            profiles_summary(&settings, english()),
            "Shared across all apps"
        );
        assert_eq!(
            shortcut_summary(&settings, english()),
            "Language toggle: Alt+Z"
        );
        assert_eq!(
            appearance_summary(&settings, english()),
            "Dark theme · Vietnamese"
        );
    }

    #[test]
    fn disabled_shortcut_is_localized() {
        let mut settings = AppSettings::default();
        settings.hotkeys.switch_language = "Disabled".parse().unwrap();
        assert_eq!(
            shortcut_summary(&settings, english()),
            "No shortcut configured"
        );
    }
}
