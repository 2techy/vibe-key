use super::chord::HotkeyChord;
use crate::adapters::hook::keyboard::{KeyEvent, KeyTransition, ModifierState, is_modifier_key};

/// Represents the result of a hotkey matching operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HotkeyMatch {
    None,
    Activated,
}

/// Evaluates keystroke events against a target [`HotkeyChord`] to detect trigger activations.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct HotkeyMatcher {
    chord: Option<HotkeyChord>,
    // Modifier-only chords arm on exact key-down state and fire on release.
    armed: bool,
    // Keyed chords track the main key to reject auto-repeat key-down events.
    key_down: bool,
}

impl HotkeyMatcher {
    /// Creates a new [`HotkeyMatcher`] for the specified optional [`HotkeyChord`].
    pub(super) fn new(chord: Option<HotkeyChord>) -> Self {
        Self {
            chord,
            armed: false,
            key_down: false,
        }
    }

    /// Replaces the active chord and resets the matcher state.
    pub(super) fn replace(&mut self, chord: Option<HotkeyChord>) {
        self.chord = chord;
        self.reset();
    }

    /// Resets internal armed and key-pressed states.
    pub(super) fn reset(&mut self) {
        self.armed = false;
        self.key_down = false;
    }

    /// Returns whether a modifier-down transition is a valid prefix for this chord.
    pub(super) fn is_modifier_prefix(
        &self,
        modifiers: &impl ModifierState,
        event: KeyEvent,
    ) -> bool {
        event.transition == KeyTransition::Down
            && is_modifier_key(event.vk_code)
            && self
                .chord
                .is_some_and(|chord| modifiers.matches_prefix(chord.modifiers))
    }

    /// Releases repeat protection when a suppressed main-key release bypasses matching.
    pub(super) fn release_suppressed_key(&mut self, vk_code: u32) {
        if self.chord.is_some_and(|chord| chord.key == Some(vk_code)) {
            self.key_down = false;
        }
    }

    pub(super) fn is_modifier_only(&self) -> bool {
        self.chord.is_some_and(|chord| chord.is_modifier_only())
    }

    /// Observes a single key transition and evaluates if it triggers the hotkey.
    pub(super) fn observe(
        &mut self,
        modifiers: &impl ModifierState,
        event: KeyEvent,
    ) -> HotkeyMatch {
        let Some(chord) = self.chord else {
            return HotkeyMatch::None;
        };

        if chord.is_modifier_only() {
            self.observe_modifier_only(chord, modifiers, event)
        } else {
            self.observe_keyed(chord, modifiers, event)
        }
    }

    /// Arms an exact modifier chord and activates once when it starts releasing.
    ///
    /// Any regular key or unexpected modifier disarms the chord, preventing
    /// combinations such as Ctrl+Shift+A from toggling the input mode.
    fn observe_modifier_only(
        &mut self,
        chord: HotkeyChord,
        modifiers: &impl ModifierState,
        event: KeyEvent,
    ) -> HotkeyMatch {
        match event.transition {
            KeyTransition::Down => {
                if is_modifier_key(event.vk_code) {
                    self.armed = chord.modifiers_match(modifiers);
                } else {
                    self.armed = false;
                }
                HotkeyMatch::None
            }

            KeyTransition::Up => {
                if is_modifier_key(event.vk_code) && self.armed && !chord.modifiers_match(modifiers)
                {
                    self.armed = false;
                    HotkeyMatch::Activated
                } else {
                    HotkeyMatch::None
                }
            }
        }
    }

    /// Activates a keyed chord on its first main-key down transition.
    fn observe_keyed(
        &mut self,
        chord: HotkeyChord,
        modifiers: &impl ModifierState,
        event: KeyEvent,
    ) -> HotkeyMatch {
        let Some(expected_key) = chord.key else {
            return HotkeyMatch::None;
        };

        if event.vk_code != expected_key {
            return HotkeyMatch::None;
        }

        match event.transition {
            KeyTransition::Down => {
                if self.key_down {
                    return HotkeyMatch::None;
                }

                self.key_down = true;

                if chord.modifiers_match(modifiers) {
                    HotkeyMatch::Activated
                } else {
                    HotkeyMatch::None
                }
            }

            KeyTransition::Up => {
                self.key_down = false;
                HotkeyMatch::None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::hook::keyboard::ModifierFlags;
    use vibekey_settings::ShortcutBinding;
    use windows::Win32::{
        UI::Input::KeyboardAndMouse::VK_CONTROL, UI::Input::KeyboardAndMouse::VK_MENU,
        UI::Input::KeyboardAndMouse::VK_SHIFT,
    };

    fn modifier_only_chord() -> HotkeyChord {
        HotkeyChord::from_binding(ShortcutBinding::parse("Ctrl+Shift").unwrap()).unwrap()
    }

    fn keyed_chord() -> HotkeyChord {
        HotkeyChord::from_binding(ShortcutBinding::parse("Ctrl+Alt+V").unwrap()).unwrap()
    }

    fn event(vk_code: u32, transition: KeyTransition) -> KeyEvent {
        KeyEvent::new(vk_code, transition)
    }

    #[test]
    fn cases_modifier_only_disarms_on_regular_key_down_and_extra_modifier_disarms_hotkey() {
        modifier_only_disarms_on_regular_key_down();
        extra_modifier_disarms_hotkey();
    }

    fn modifier_only_disarms_on_regular_key_down() {
        let mut matcher = HotkeyMatcher::new(Some(modifier_only_chord()));
        let mut state = ModifierFlags::CONTROL;

        let r = matcher.observe(&state, event(VK_CONTROL.0 as u32, KeyTransition::Down));
        assert_eq!(r, HotkeyMatch::None);

        state.insert(ModifierFlags::SHIFT);
        let r = matcher.observe(&state, event(VK_SHIFT.0 as u32, KeyTransition::Down));
        assert_eq!(r, HotkeyMatch::None);
        assert!(matcher.armed);

        let r = matcher.observe(&state, event(b'A' as u32, KeyTransition::Down));
        assert_eq!(r, HotkeyMatch::None);
        assert!(!matcher.armed);

        state.remove(ModifierFlags::SHIFT);
        let r = matcher.observe(&state, event(VK_SHIFT.0 as u32, KeyTransition::Up));
        assert_eq!(r, HotkeyMatch::None);
    }

    fn extra_modifier_disarms_hotkey() {
        let mut matcher = HotkeyMatcher::new(Some(modifier_only_chord()));
        let mut state = ModifierFlags::CONTROL;

        matcher.observe(&state, event(VK_CONTROL.0 as u32, KeyTransition::Down));

        state.insert(ModifierFlags::SHIFT);
        matcher.observe(&state, event(VK_SHIFT.0 as u32, KeyTransition::Down));
        assert!(matcher.armed);

        state.insert(ModifierFlags::ALT);
        let r = matcher.observe(&state, event(VK_MENU.0 as u32, KeyTransition::Down));
        assert_eq!(r, HotkeyMatch::None);
        assert!(!matcher.armed);

        state.remove(ModifierFlags::SHIFT);
        let r = matcher.observe(&state, event(VK_SHIFT.0 as u32, KeyTransition::Up));
        assert_eq!(r, HotkeyMatch::None);
    }

    #[test]
    fn cases_modifier_only_hotkey_activates_once_on_release_and_modifier_only_hotkey_rearms_after_release()
     {
        modifier_only_hotkey_activates_once_on_release();
        modifier_only_hotkey_rearms_after_release();
    }

    fn modifier_only_hotkey_activates_once_on_release() {
        let mut matcher = HotkeyMatcher::new(Some(modifier_only_chord()));
        let mut state = ModifierFlags::CONTROL;
        matcher.observe(&state, event(u32::from(VK_CONTROL.0), KeyTransition::Down));
        state.insert(ModifierFlags::SHIFT);
        matcher.observe(&state, event(u32::from(VK_SHIFT.0), KeyTransition::Down));

        state.remove(ModifierFlags::SHIFT);
        assert_eq!(
            matcher.observe(&state, event(u32::from(VK_SHIFT.0), KeyTransition::Up)),
            HotkeyMatch::Activated
        );
        state.remove(ModifierFlags::CONTROL);
        assert_eq!(
            matcher.observe(&state, event(u32::from(VK_CONTROL.0), KeyTransition::Up)),
            HotkeyMatch::None
        );
    }

    fn modifier_only_hotkey_rearms_after_release() {
        let mut matcher = HotkeyMatcher::new(Some(modifier_only_chord()));

        for _ in 0..2 {
            let mut state = ModifierFlags::CONTROL;
            matcher.observe(&state, event(u32::from(VK_CONTROL.0), KeyTransition::Down));
            state.insert(ModifierFlags::SHIFT);
            matcher.observe(&state, event(u32::from(VK_SHIFT.0), KeyTransition::Down));
            state.remove(ModifierFlags::SHIFT);
            assert_eq!(
                matcher.observe(&state, event(u32::from(VK_SHIFT.0), KeyTransition::Up)),
                HotkeyMatch::Activated
            );
            state.remove(ModifierFlags::CONTROL);
            matcher.observe(&state, event(u32::from(VK_CONTROL.0), KeyTransition::Up));
        }
    }

    #[test]
    fn cases_keyed_hotkey_activates_on_main_key_down_and_keyed_hotkey_ignores_repeat_and_rearms_on_key_up()
     {
        keyed_hotkey_activates_on_main_key_down();
        keyed_hotkey_ignores_repeat_and_rearms_on_key_up();
    }

    fn keyed_hotkey_activates_on_main_key_down() {
        let mut matcher = HotkeyMatcher::new(Some(keyed_chord()));
        let modifiers = {
            let mut flags = ModifierFlags::CONTROL;
            flags.insert(ModifierFlags::ALT);
            flags
        };

        assert_eq!(
            matcher.observe(&modifiers, event(u32::from(b'V'), KeyTransition::Down)),
            HotkeyMatch::Activated
        );
    }

    fn keyed_hotkey_ignores_repeat_and_rearms_on_key_up() {
        let mut matcher = HotkeyMatcher::new(Some(keyed_chord()));
        let modifiers = {
            let mut flags = ModifierFlags::CONTROL;
            flags.insert(ModifierFlags::ALT);
            flags
        };

        assert_eq!(
            matcher.observe(&modifiers, event(u32::from(b'V'), KeyTransition::Down)),
            HotkeyMatch::Activated
        );
        assert_eq!(
            matcher.observe(&modifiers, event(u32::from(b'V'), KeyTransition::Down)),
            HotkeyMatch::None
        );
        assert_eq!(
            matcher.observe(&modifiers, event(u32::from(b'V'), KeyTransition::Up)),
            HotkeyMatch::None
        );
        assert_eq!(
            matcher.observe(&modifiers, event(u32::from(b'V'), KeyTransition::Down)),
            HotkeyMatch::Activated
        );
    }

    #[test]
    fn cases_keyed_hotkey_rejects_wrong_modifiers_and_keys_and_disabled_matcher_never_activates() {
        keyed_hotkey_rejects_wrong_modifiers_and_keys();
        disabled_matcher_never_activates();
    }

    fn keyed_hotkey_rejects_wrong_modifiers_and_keys() {
        let mut matcher = HotkeyMatcher::new(Some(keyed_chord()));

        assert_eq!(
            matcher.observe(
                &ModifierFlags::CONTROL,
                event(u32::from(b'V'), KeyTransition::Down)
            ),
            HotkeyMatch::None
        );
        matcher.observe(
            &ModifierFlags::CONTROL,
            event(u32::from(b'V'), KeyTransition::Up),
        );

        let mut modifiers = ModifierFlags::CONTROL;
        modifiers.insert(ModifierFlags::ALT);
        assert_eq!(
            matcher.observe(&modifiers, event(u32::from(b'X'), KeyTransition::Down)),
            HotkeyMatch::None
        );
    }

    fn disabled_matcher_never_activates() {
        let mut matcher = HotkeyMatcher::new(None);

        assert_eq!(
            matcher.observe(
                &ModifierFlags::CONTROL,
                event(u32::from(VK_CONTROL.0), KeyTransition::Down)
            ),
            HotkeyMatch::None
        );
    }
}
