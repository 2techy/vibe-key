use super::chord::HotkeyChord;
use super::matcher::{HotkeyMatch, HotkeyMatcher};
use crate::adapters::hook::keyboard::{KeyEvent, ModifierState};

/// Runtime operation produced by a matched hotkey.
///
/// New actions can be added without coupling their side effects to the hook.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HotkeyAction {
    /// Switches between Vietnamese and English input modes.
    SwitchInputMode,
    /// Opens or focuses the Settings application.
    OpenSettings,
    /// Restores raw keys retained by the active composition.
    RestoreRaw,
}

/// Where a matched shortcut action must execute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExecutionPolicy {
    /// Post the action to the resident message loop.
    Deferred,
    /// Execute immediately while the hook owns composition state.
    Inline,
}

impl HotkeyAction {
    pub(crate) const fn execution_policy(self) -> ExecutionPolicy {
        match self {
            Self::SwitchInputMode | Self::OpenSettings => ExecutionPolicy::Deferred,
            Self::RestoreRaw => ExecutionPolicy::Inline,
        }
    }
}

/// Aggregate result of observing one transition across all registered shortcuts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HotkeyObservation {
    None,
    /// A modifier-down event begins or extends an inline shortcut.
    InlinePrefix,
    /// A complete shortcut matched.
    Activated {
        action: HotkeyAction,
        policy: ExecutionPolicy,
        /// Whether the main key transition and paired key-up should be consumed.
        suppress: bool,
    },
}

/// Owns configured action/matcher pairs.
///
/// The vector is mutated only during startup or config reload. Hook-time
/// observation iterates in registration order and performs no allocation.
#[derive(Default)]
pub(crate) struct HotkeyManager {
    matchers: Vec<(HotkeyAction, HotkeyMatcher)>,
}

impl HotkeyManager {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Adds an action or atomically replaces its existing matcher state.
    pub(crate) fn register(&mut self, action: HotkeyAction, chord: Option<HotkeyChord>) {
        if let Some((_, matcher)) = self
            .matchers
            .iter_mut()
            .find(|(registered, _)| *registered == action)
        {
            matcher.replace(chord);
        } else {
            self.matchers.push((action, HotkeyMatcher::new(chord)));
        }
    }

    /// Returns the first matching action without allocating in the hook path.
    pub(crate) fn observe(
        &mut self,
        modifiers: &impl ModifierState,
        event: KeyEvent,
    ) -> HotkeyObservation {
        let mut activated = None;
        let mut inline_prefix = false;
        for (action, matcher) in &mut self.matchers {
            let policy = action.execution_policy();
            inline_prefix |=
                policy == ExecutionPolicy::Inline && matcher.is_modifier_prefix(modifiers, event);
            let matched = matcher.observe(modifiers, event);
            if activated.is_none() && matched == HotkeyMatch::Activated {
                activated = Some(HotkeyObservation::Activated {
                    action: *action,
                    policy,
                    suppress: !matcher.is_modifier_only(),
                });
            }
        }
        activated.unwrap_or(if inline_prefix {
            HotkeyObservation::InlinePrefix
        } else {
            HotkeyObservation::None
        })
    }

    /// Clears repeat protection for a main-key release consumed by suppression pairing.
    pub(crate) fn release_suppressed_key(&mut self, vk_code: u32) {
        for (_, matcher) in &mut self.matchers {
            matcher.release_suppressed_key(vk_code);
        }
    }

    /// Clears transient armed/repeat state while preserving configured chords.
    pub(crate) fn reset_all(&mut self) {
        for (_, matcher) in &mut self.matchers {
            matcher.reset();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::hook::keyboard::{KeyEvent, KeyTransition, ModifierFlags};
    use vibekey_settings::ShortcutBinding;
    use windows::Win32::{
        UI::Input::KeyboardAndMouse::VK_CONTROL, UI::Input::KeyboardAndMouse::VK_SHIFT,
    };

    fn ctrl_shift_chord() -> HotkeyChord {
        HotkeyChord::from_binding(ShortcutBinding::parse("Ctrl+Shift").unwrap()).unwrap()
    }

    #[test]
    fn cases_manager_returns_the_registered_action_and_registering_an_action_replaces_its_matcher()
    {
        manager_returns_the_registered_action();
        registering_an_action_replaces_its_matcher();
    }

    fn manager_returns_the_registered_action() {
        let mut manager = HotkeyManager::new();
        manager.register(HotkeyAction::SwitchInputMode, Some(ctrl_shift_chord()));
        let mut modifiers = ModifierFlags::CONTROL;

        assert_eq!(
            manager.observe(
                &modifiers,
                KeyEvent::new(u32::from(VK_CONTROL.0), KeyTransition::Down)
            ),
            HotkeyObservation::None
        );
        modifiers.insert(ModifierFlags::SHIFT);
        assert_eq!(
            manager.observe(
                &modifiers,
                KeyEvent::new(u32::from(VK_SHIFT.0), KeyTransition::Down)
            ),
            HotkeyObservation::None
        );
        modifiers.remove(ModifierFlags::SHIFT);
        assert_eq!(
            manager.observe(
                &modifiers,
                KeyEvent::new(u32::from(VK_SHIFT.0), KeyTransition::Up)
            ),
            HotkeyObservation::Activated {
                action: HotkeyAction::SwitchInputMode,
                policy: ExecutionPolicy::Deferred,
                suppress: false,
            }
        );
    }

    fn registering_an_action_replaces_its_matcher() {
        let mut manager = HotkeyManager::new();
        manager.register(HotkeyAction::SwitchInputMode, Some(ctrl_shift_chord()));
        manager.register(HotkeyAction::SwitchInputMode, None);

        assert_eq!(manager.matchers.len(), 1);
        assert_eq!(
            manager.observe(
                &ModifierFlags::CONTROL,
                KeyEvent::new(u32::from(VK_CONTROL.0), KeyTransition::Down)
            ),
            HotkeyObservation::None
        );
    }

    #[test]
    fn reset_all_clears_armed_matchers() {
        let mut manager = HotkeyManager::new();
        manager.register(HotkeyAction::SwitchInputMode, Some(ctrl_shift_chord()));
        let mut modifiers = ModifierFlags::CONTROL;
        manager.observe(
            &modifiers,
            KeyEvent::new(u32::from(VK_CONTROL.0), KeyTransition::Down),
        );
        modifiers.insert(ModifierFlags::SHIFT);
        manager.observe(
            &modifiers,
            KeyEvent::new(u32::from(VK_SHIFT.0), KeyTransition::Down),
        );

        manager.reset_all();
        modifiers.remove(ModifierFlags::SHIFT);

        assert_eq!(
            manager.observe(
                &modifiers,
                KeyEvent::new(u32::from(VK_SHIFT.0), KeyTransition::Up)
            ),
            HotkeyObservation::None
        );
    }
}
