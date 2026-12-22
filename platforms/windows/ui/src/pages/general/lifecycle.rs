//! Application startup, updater, and startup-repair presentation.

use reactor::{Callback, ContentDialog, ContentDialogResult, View};
use vibekey_localization::{LanguageConfig, LanguageKey};
use vibekey_settings::AppSettings;
use vibekey_windows_runtime::StartupState;

use crate::components::row::{RowContent, RowDensity, ToggleRowProps, toggle_row};
use crate::components::section::section;
use crate::styles::FluentIcon;

use super::super::PageContext;

pub(super) fn application_settings(props: &PageContext) -> View {
    let language = props.language;
    #[cfg(feature = "standalone-distribution")]
    let rows = (
        start_with_windows_setting(props, language),
        lifecycle_toggle(props, language, LifecycleToggle::ShowSettingsOnStartup),
        lifecycle_toggle(props, language, LifecycleToggle::AutoCheckUpdates),
        startup_repair_dialog(props, language),
    );
    #[cfg(feature = "msix-distribution")]
    let rows = (
        start_with_windows_setting(props, language),
        lifecycle_toggle(props, language, LifecycleToggle::ShowSettingsOnStartup),
        startup_repair_dialog(props, language),
    );

    section(language.text(LanguageKey::GeneralStartupGroup), rows)
}

fn start_with_windows_setting(props: &PageContext, language: LanguageConfig) -> View {
    let enabled = props.startup_state.is_enabled();
    toggle_row(ToggleRowProps {
        content: RowContent::new(
            Some(FluentIcon::Startup.into()),
            language.text(LanguageKey::GeneralStartWindows),
            startup_description(props.startup_state, language),
        ),
        automation_name: language
            .text(LanguageKey::GeneralStartWindowsAutomation)
            .to_owned(),
        is_on: enabled,
        on_label: language.text(LanguageKey::CommonOn).to_owned(),
        off_label: language.text(LanguageKey::CommonOff).to_owned(),
        density: RowDensity::Normal,
        on_toggled: Callback::new(crate::effects::request_startup_change),
    })
}

fn startup_repair_dialog(props: &PageContext, language: LanguageConfig) -> View {
    let close_repair = props.set_startup_repair_open.clone();
    crate::widgets::dialog(
        ContentDialog::new()
            .title(language.text(LanguageKey::GeneralStartupRepairTitle))
            .content(language.text(LanguageKey::GeneralStartupRepairDescription))
            .primary_button_text(language.text(LanguageKey::CommonReplace))
            .close_button_text(language.text(LanguageKey::CommonCancel))
            .is_open(props.startup_repair_open)
            .on_closed(move |result| {
                if result == ContentDialogResult::Primary {
                    crate::effects::confirm_startup_repair();
                } else {
                    crate::effects::cancel_startup_repair();
                }
                close_repair.call(false);
            }),
    )
}

#[derive(Clone, Copy)]
enum LifecycleToggle {
    ShowSettingsOnStartup,
    #[cfg(feature = "standalone-distribution")]
    AutoCheckUpdates,
}

impl LifecycleToggle {
    fn enabled(self, settings: &AppSettings) -> bool {
        match self {
            Self::ShowSettingsOnStartup => settings.general.show_settings_on_startup,
            #[cfg(feature = "standalone-distribution")]
            Self::AutoCheckUpdates => settings.general.auto_check_updates,
        }
    }

    fn copy(
        self,
    ) -> (
        crate::components::row::RowIcon,
        LanguageKey,
        LanguageKey,
        LanguageKey,
    ) {
        match self {
            Self::ShowSettingsOnStartup => (
                FluentIcon::OpenWindow.into(),
                LanguageKey::GeneralOpenSettings,
                LanguageKey::GeneralOpenSettingsDescription,
                LanguageKey::GeneralOpenSettingsAutomation,
            ),
            #[cfg(feature = "standalone-distribution")]
            Self::AutoCheckUpdates => (
                FluentIcon::Refresh.into(),
                LanguageKey::GeneralAutoUpdate,
                LanguageKey::GeneralAutoUpdateDescription,
                LanguageKey::GeneralAutoUpdateAutomation,
            ),
        }
    }

    fn apply(self, mut settings: AppSettings, enabled: bool) -> AppSettings {
        match self {
            Self::ShowSettingsOnStartup => settings.general.show_settings_on_startup = enabled,
            #[cfg(feature = "standalone-distribution")]
            Self::AutoCheckUpdates => settings.general.auto_check_updates = enabled,
        }
        settings
    }
}

fn lifecycle_toggle(
    props: &PageContext,
    language: LanguageConfig,
    target: LifecycleToggle,
) -> View {
    let enabled = target.enabled(&props.settings);
    let (icon, title, description, automation) = target.copy();
    let update = props.update_settings.clone();
    toggle_row(ToggleRowProps {
        content: RowContent::new(Some(icon), language.text(title), language.text(description)),
        automation_name: language.text(automation).to_owned(),
        is_on: enabled,
        on_label: language.text(LanguageKey::CommonOn).to_owned(),
        off_label: language.text(LanguageKey::CommonOff).to_owned(),
        density: RowDensity::Normal,
        on_toggled: Callback::new(move |enabled| {
            update.call(move |settings| target.apply(settings, enabled));
        }),
    })
}

fn startup_description(state: StartupState, language: LanguageConfig) -> &'static str {
    match state {
        StartupState::DisabledByUser => language.text(LanguageKey::GeneralStartupDisabledByUser),
        StartupState::DisabledByPolicy => {
            language.text(LanguageKey::GeneralStartupDisabledByPolicy)
        }
        StartupState::Unknown => language.text(LanguageKey::GeneralStartupUnknown),
        StartupState::Enabled | StartupState::Disabled => {
            language.text(LanguageKey::GeneralStartupDescription)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibekey_settings::AppLanguage;

    fn english() -> LanguageConfig {
        LanguageConfig::from_system_language(AppLanguage::English, false)
    }

    #[test]
    fn startup_description_explains_unknown_status() {
        assert_eq!(
            startup_description(StartupState::Unknown, english()),
            "Could not determine Start with Windows status."
        );
    }
}
