//! Theme, application language, and tray appearance controls.

mod model;

use reactor::{Callback, View};
use vibekey_localization::{LanguageConfig, LanguageKey, ResolvedLanguage};
use vibekey_settings::{AppLanguage, AppSettings, ThemeMode, TrayIconStyle};

use crate::components::page::{PageLayoutProps, page_layout};
use crate::components::row::{
    RowContent, RowDensity, SelectRowProps, ToggleRowProps, select_row, toggle_row,
};
use crate::components::section::section;
use crate::styles::FluentIcon;

use super::PageContext;

pub(crate) fn appearance_page(props: &PageContext, _cx: &mut crate::hooks::RenderCx) -> View {
    let language = props.language;
    page_layout(
        PageLayoutProps {
            key: "app-page-appearance",
            title: language.text(LanguageKey::NavAppearance),
            subtitle: language.text(LanguageKey::AppearanceSubtitle),
        },
        (
            section(
                language.text(LanguageKey::AppearancePersonalizationGroup),
                (
                    choice_row(props, ChoiceTarget::Theme(props.settings.appearance.theme)),
                    choice_row(
                        props,
                        ChoiceTarget::AppLanguage(props.settings.appearance.app_language),
                    ),
                ),
            ),
            section(
                language.text(LanguageKey::AppearanceTrayGroup),
                (
                    tray_status_row(props),
                    choice_row(
                        props,
                        ChoiceTarget::TrayStyle(props.settings.appearance.tray_icon_style),
                    ),
                ),
            ),
        ),
    )
}

#[derive(Clone, Copy)]
enum ChoiceTarget {
    Theme(ThemeMode),
    AppLanguage(AppLanguage),
    TrayStyle(TrayIconStyle),
}

impl ChoiceTarget {
    fn content(self, language: LanguageConfig) -> RowContent {
        let (icon, title, description) = match self {
            Self::Theme(_) => (
                FluentIcon::Personalize,
                LanguageKey::AppearanceThemeTitle,
                LanguageKey::AppearanceThemeDescription,
            ),
            Self::AppLanguage(_) => (
                FluentIcon::World,
                LanguageKey::AppearanceLanguageTitle,
                LanguageKey::AppearanceLanguageDescription,
            ),
            Self::TrayStyle(_) => (
                FluentIcon::Pin,
                LanguageKey::AppearanceTrayStyleTitle,
                LanguageKey::AppearanceTrayStyleDescription,
            ),
        };
        RowContent::new(
            Some(icon.into()),
            language.text(title),
            language.text(description),
        )
    }

    fn options(self, language: LanguageConfig) -> Vec<String> {
        let options: &[LanguageKey] = match self {
            Self::Theme(_) => &[
                LanguageKey::AppearanceThemeSystem,
                LanguageKey::AppearanceThemeLight,
                LanguageKey::AppearanceThemeDark,
            ],
            Self::AppLanguage(_) => &[
                LanguageKey::AppearanceLanguageSystem,
                LanguageKey::AppearanceLanguageEnglish,
                LanguageKey::AppearanceLanguageVietnamese,
            ],
            Self::TrayStyle(_) => &[
                LanguageKey::AppearanceTrayStyleModern,
                LanguageKey::AppearanceTrayStyleClassic,
            ],
        };
        options
            .iter()
            .map(|key| language.text(*key).to_owned())
            .collect()
    }

    fn selected_index(self) -> i32 {
        match self {
            Self::Theme(value) => model::theme_index(value),
            Self::AppLanguage(value) => model::app_language_index(value),
            Self::TrayStyle(value) => model::tray_icon_style_index(value),
        }
    }

    fn control_key(self, language: LanguageConfig) -> String {
        let base = match self {
            Self::Theme(_) => "appearance-theme",
            Self::AppLanguage(_) => "appearance-language",
            Self::TrayStyle(_) => "appearance-tray-style",
        };
        localized_control_key(base, language)
    }

    fn automation_name(self, language: LanguageConfig) -> String {
        match self {
            Self::Theme(_) => language
                .text(LanguageKey::AppearanceThemeAutomation)
                .to_owned(),
            Self::AppLanguage(_) => language
                .text(LanguageKey::AppearanceLanguageAutomation)
                .to_owned(),
            Self::TrayStyle(_) => language
                .text(LanguageKey::AppearanceTrayStyleAutomation)
                .to_owned(),
        }
    }

    fn enabled(self, settings: &AppSettings) -> bool {
        !matches!(self, Self::TrayStyle(_)) || settings.appearance.show_tray_status
    }

    fn apply(self, settings: AppSettings, index: i32) -> AppSettings {
        match self {
            Self::Theme(_) => model::update_theme(settings, model::theme_from_index(index)),
            Self::AppLanguage(_) => {
                model::update_app_language(settings, model::app_language_from_index(index))
            }
            Self::TrayStyle(_) => {
                model::update_tray_icon_style(settings, model::tray_icon_style_from_index(index))
            }
        }
    }
}

fn choice_row(props: &PageContext, target: ChoiceTarget) -> View {
    let language = props.language;
    let update = props.update_settings.clone();
    select_row(SelectRowProps {
        content: target.content(language),
        automation_name: target.automation_name(language),
        options: target.options(language),
        selected_index: target.selected_index(),
        enabled: target.enabled(&props.settings),
        control_key: Some(target.control_key(language)),
        density: RowDensity::Normal,
        on_selection_changed: Some(Callback::new(move |index| {
            update.call(move |settings| target.apply(settings, index));
        })),
    })
}

fn tray_status_row(props: &PageContext) -> View {
    let language = props.language;
    let enabled = props.settings.appearance.show_tray_status;
    let update = props.update_settings.clone();
    toggle_row(ToggleRowProps {
        content: RowContent::new(
            Some(FluentIcon::EyeView.into()),
            language.text(LanguageKey::AppearanceTrayStatusTitle),
            language.text(LanguageKey::AppearanceTrayStatusDescription),
        ),
        automation_name: language
            .text(LanguageKey::AppearanceTrayStatusAutomation)
            .to_owned(),
        is_on: enabled,
        on_label: language.text(LanguageKey::CommonOn).to_owned(),
        off_label: language.text(LanguageKey::CommonOff).to_owned(),
        density: RowDensity::Normal,
        on_toggled: Callback::new(move |enabled| {
            update.call(move |settings| model::update_tray_status(settings, enabled));
        }),
    })
}

fn localized_control_key(base: &str, language: LanguageConfig) -> String {
    let locale = match language.resolved() {
        ResolvedLanguage::English => "en",
        ResolvedLanguage::Vietnamese => "vi",
    };
    format!("{base}-{locale}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn localized_controls_use_distinct_keys() {
        let english = LanguageConfig::from_resolved(ResolvedLanguage::English);
        let vietnamese = LanguageConfig::from_resolved(ResolvedLanguage::Vietnamese);

        assert_ne!(
            localized_control_key("appearance-language", english),
            localized_control_key("appearance-language", vietnamese)
        );
    }
}
