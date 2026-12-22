//! Shortcut reducer, defaults, and conflict validation.

use vibekey_settings::{
    AppSettings, HotkeyConfig, ShortcutAction, ShortcutBinding, ShortcutConflict,
};

pub(super) const PRODUCTION_ACTIONS: [ShortcutAction; 3] = [
    ShortcutAction::SwitchLanguage,
    ShortcutAction::OpenSettings,
    ShortcutAction::RestoreRaw,
];

pub(crate) fn default_binding(action: ShortcutAction) -> ShortcutBinding {
    HotkeyConfig::default().binding(action)
}

pub(crate) fn apply_recorded_binding(
    settings: &AppSettings,
    action: ShortcutAction,
    binding: ShortcutBinding,
) -> Result<AppSettings, ShortcutConflict> {
    let candidate = set_binding(settings.clone(), action, binding);
    match candidate.hotkeys.validate() {
        Ok(()) => Ok(candidate),
        Err(conflicts) => match conflicts
            .into_iter()
            .find(|conflict| conflict.first == action || conflict.second == action)
        {
            Some(conflict) => Err(conflict),
            None => Ok(settings.clone()),
        },
    }
}

pub(crate) fn set_binding(
    mut settings: AppSettings,
    action: ShortcutAction,
    binding: ShortcutBinding,
) -> AppSettings {
    match action {
        ShortcutAction::MasterSwitch => settings.hotkeys.master_switch = binding,
        ShortcutAction::SwitchLanguage => settings.hotkeys.switch_language = binding,
        ShortcutAction::OpenSettings => settings.hotkeys.open_settings = binding,
        ShortcutAction::RestoreRaw => settings.hotkeys.restore_raw = binding,
        ShortcutAction::QuickDisable => settings.hotkeys.quick_disable = binding,
    }
    settings
}

pub(crate) fn other_action(conflict: ShortcutConflict, changed: ShortcutAction) -> ShortcutAction {
    if conflict.first == changed {
        conflict.second
    } else {
        conflict.first
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn production_catalog_contains_only_wired_actions() {
        assert_eq!(
            PRODUCTION_ACTIONS,
            [
                ShortcutAction::SwitchLanguage,
                ShortcutAction::OpenSettings,
                ShortcutAction::RestoreRaw,
            ]
        );
        assert!(!PRODUCTION_ACTIONS.contains(&ShortcutAction::MasterSwitch));
        assert!(!PRODUCTION_ACTIONS.contains(&ShortcutAction::QuickDisable));
    }

    #[test]
    fn recorded_binding_updates_only_its_action_and_rejects_conflicts() {
        let initial = AppSettings::default();
        let updated = apply_recorded_binding(
            &initial,
            ShortcutAction::RestoreRaw,
            ShortcutBinding::parse("F9").unwrap(),
        )
        .unwrap();
        assert_eq!(updated.hotkeys.restore_raw.to_string(), "F9");
        assert_eq!(
            updated.hotkeys.switch_language,
            initial.hotkeys.switch_language
        );
        assert_eq!(updated.hotkeys.open_settings, initial.hotkeys.open_settings);

        let conflict = apply_recorded_binding(
            &initial,
            ShortcutAction::RestoreRaw,
            initial.hotkeys.open_settings,
        )
        .unwrap_err();
        assert_eq!(
            other_action(conflict, ShortcutAction::RestoreRaw),
            ShortcutAction::OpenSettings
        );
    }

    #[test]
    fn reset_uses_the_typed_default_for_each_production_action() {
        let mut settings = AppSettings::default();
        settings.hotkeys.switch_language = ShortcutBinding::Disabled;
        settings.hotkeys.open_settings = ShortcutBinding::Disabled;
        settings.hotkeys.restore_raw = ShortcutBinding::parse("F8").unwrap();

        for action in PRODUCTION_ACTIONS {
            settings = apply_recorded_binding(&settings, action, default_binding(action)).unwrap();
            assert_eq!(settings.hotkeys.binding(action), default_binding(action));
        }
    }
}
