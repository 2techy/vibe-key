//! Pure Appearance-page index mappings and settings reducers.

use vibekey_settings::{AppLanguage, AppSettings, ThemeMode, TrayIconStyle};

pub(super) const fn theme_index(value: ThemeMode) -> i32 {
    match value {
        ThemeMode::System => 0,
        ThemeMode::Light => 1,
        ThemeMode::Dark => 2,
    }
}

pub(super) const fn theme_from_index(index: i32) -> ThemeMode {
    match index {
        1 => ThemeMode::Light,
        2 => ThemeMode::Dark,
        _ => ThemeMode::System,
    }
}

pub(super) const fn app_language_index(language: AppLanguage) -> i32 {
    match language {
        AppLanguage::System => 0,
        AppLanguage::English => 1,
        AppLanguage::Vietnamese => 2,
    }
}

pub(super) const fn app_language_from_index(index: i32) -> AppLanguage {
    match index {
        1 => AppLanguage::English,
        2 => AppLanguage::Vietnamese,
        _ => AppLanguage::System,
    }
}

pub(super) const fn tray_icon_style_index(value: TrayIconStyle) -> i32 {
    match value {
        TrayIconStyle::Fluent => 0,
        TrayIconStyle::Classic => 1,
    }
}

pub(super) const fn tray_icon_style_from_index(index: i32) -> TrayIconStyle {
    if index == 1 {
        TrayIconStyle::Classic
    } else {
        TrayIconStyle::Fluent
    }
}

pub(super) fn update_theme(mut settings: AppSettings, value: ThemeMode) -> AppSettings {
    settings.appearance.theme = value;
    settings
}

pub(super) fn update_app_language(mut settings: AppSettings, value: AppLanguage) -> AppSettings {
    settings.appearance.app_language = value;
    settings
}

pub(super) fn update_tray_status(mut settings: AppSettings, enabled: bool) -> AppSettings {
    settings.appearance.show_tray_status = enabled;
    settings
}

pub(super) fn update_tray_icon_style(
    mut settings: AppSettings,
    value: TrayIconStyle,
) -> AppSettings {
    settings.appearance.tray_icon_style = value;
    settings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cases_dropdown_mappings_round_trip_and_reducers_only_update_owned_appearance_fields() {
        dropdown_mappings_round_trip();
        reducers_only_update_owned_appearance_fields();
    }

    fn dropdown_mappings_round_trip() {
        for value in [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark] {
            assert_eq!(theme_from_index(theme_index(value)), value);
        }
        for language in [
            AppLanguage::System,
            AppLanguage::English,
            AppLanguage::Vietnamese,
        ] {
            assert_eq!(
                app_language_from_index(app_language_index(language)),
                language
            );
        }
        for style in [TrayIconStyle::Fluent, TrayIconStyle::Classic] {
            assert_eq!(
                tray_icon_style_from_index(tray_icon_style_index(style)),
                style
            );
        }
    }

    fn reducers_only_update_owned_appearance_fields() {
        let initial = AppSettings::default();
        let theme = update_theme(initial.clone(), ThemeMode::Dark);
        let language = update_app_language(initial.clone(), AppLanguage::English);
        let status = update_tray_status(initial.clone(), false);
        let style = update_tray_icon_style(initial.clone(), TrayIconStyle::Classic);

        assert_eq!(theme.appearance.theme, ThemeMode::Dark);
        assert_eq!(language.appearance.app_language, AppLanguage::English);
        assert!(!status.appearance.show_tray_status);
        assert_eq!(style.appearance.tray_icon_style, TrayIconStyle::Classic);
        for updated in [theme, language, status, style] {
            assert_eq!(updated.input, initial.input);
            assert_eq!(updated.general, initial.general);
        }
    }
}
