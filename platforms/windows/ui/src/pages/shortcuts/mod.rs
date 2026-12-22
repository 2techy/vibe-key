//! User-facing keyboard shortcut controls.

mod model;

use reactor::{Callback, View};
use vibekey_localization::{LanguageConfig, LanguageKey};
use vibekey_settings::ShortcutAction;

use crate::components::page::{PageLayoutProps, page_layout};
use crate::components::row::{RowContent, ShortcutRowProps, shortcut_row};
use crate::components::section::section;
use crate::styles::FluentIcon;

use super::PageContext;

pub(crate) fn shortcuts_page(props: &PageContext, _cx: &mut crate::hooks::RenderCx) -> View {
    let language = props.language;
    page_layout(
        PageLayoutProps {
            key: "app-page-shortcuts",
            title: language.text(LanguageKey::NavShortcuts),
            subtitle: language.text(LanguageKey::ShortcutsSubtitle),
        },
        (section(
            language.text(LanguageKey::ShortcutsGroup),
            model::PRODUCTION_ACTIONS.map(|action| shortcut_row_for(props, language, action)),
        ),),
    )
}

pub(crate) fn shortcut_row_for(
    props: &PageContext,
    language: LanguageConfig,
    action: ShortcutAction,
) -> View {
    let binding = props.settings.hotkeys.binding(action);
    let Some((icon, title, description, automation)) = action_copy(action) else {
        return crate::widgets::empty();
    };
    let open_recorder = props.open_shortcut_recorder.clone();

    shortcut_row(ShortcutRowProps {
        content: RowContent::new(
            Some(icon.into()),
            language.text(title),
            language.text(description),
        ),
        binding,
        disabled_label: language.text(LanguageKey::CommonDisabled).to_owned(),
        change_automation_name: language.text(automation).to_owned(),
        on_record: Callback::new(move |()| open_recorder.call(action)),
    })
}

pub(crate) fn action_label(action: ShortcutAction) -> LanguageKey {
    match action {
        ShortcutAction::MasterSwitch => LanguageKey::ShortcutsMasterSwitchTitle,
        ShortcutAction::SwitchLanguage => LanguageKey::ShortcutsSwitchTitle,
        ShortcutAction::OpenSettings => LanguageKey::ShortcutsOpenSettingsTitle,
        ShortcutAction::RestoreRaw => LanguageKey::ShortcutsRestoreRawTitle,
        ShortcutAction::QuickDisable => LanguageKey::ShortcutsQuickDisableTitle,
    }
}

fn action_copy(
    action: ShortcutAction,
) -> Option<(FluentIcon, LanguageKey, LanguageKey, LanguageKey)> {
    match action {
        ShortcutAction::SwitchLanguage => Some((
            FluentIcon::Shortcuts,
            LanguageKey::ShortcutsSwitchTitle,
            LanguageKey::ShortcutsSwitchDescription,
            LanguageKey::ShortcutsSwitchAutomation,
        )),
        ShortcutAction::OpenSettings => Some((
            FluentIcon::Settings,
            LanguageKey::ShortcutsOpenSettingsTitle,
            LanguageKey::ShortcutsOpenSettingsDescription,
            LanguageKey::ShortcutsOpenSettingsAutomation,
        )),
        ShortcutAction::RestoreRaw => Some((
            FluentIcon::Refresh,
            LanguageKey::ShortcutsRestoreRawTitle,
            LanguageKey::ShortcutsRestoreRawDescription,
            LanguageKey::ShortcutsRestoreRawAutomation,
        )),
        ShortcutAction::MasterSwitch | ShortcutAction::QuickDisable => None,
    }
}

pub(crate) use model::{apply_recorded_binding, default_binding, other_action, set_binding};
