use crate::adapters::hook::keyboard::ModifierState;
use crate::shortcut::virtual_key_from_shortcut_key;
use vibekey_settings::{ShortcutBinding, ShortcutModifiers};

/// Validated, immutable hotkey representation used by the hook-time matcher.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct HotkeyChord {
    pub(super) modifiers: ShortcutModifiers,
    pub(super) key: Option<u32>,
}

impl HotkeyChord {
    /// Converts config data to the supported Windows virtual-key subset.
    ///
    /// `None` represents either an empty chord or an unsupported main key.
    pub(crate) fn from_binding(binding: ShortcutBinding) -> Option<Self> {
        let ShortcutBinding::Chord { modifiers, key } = binding else {
            return None;
        };
        if modifiers.is_empty() && key.is_none() {
            return None;
        }

        let key = match key {
            Some(key) => Some(virtual_key_from_shortcut_key(key)?),
            None => None,
        };
        Some(Self { modifiers, key })
    }

    pub(super) fn is_modifier_only(&self) -> bool {
        self.key.is_none()
    }

    pub(super) fn modifiers_match(&self, state: &impl ModifierState) -> bool {
        state.matches_exact(self.modifiers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::{
        UI::Input::KeyboardAndMouse::VK_ESCAPE, UI::Input::KeyboardAndMouse::VK_F1,
        UI::Input::KeyboardAndMouse::VK_SPACE,
    };

    fn binding(value: &str) -> ShortcutBinding {
        ShortcutBinding::parse(value).unwrap()
    }

    #[test]
    fn converts_typed_bindings_to_windows_virtual_keys() {
        let chord = HotkeyChord::from_binding(binding("Ctrl+Alt+V")).unwrap();
        assert_eq!(chord.key, Some(b'V' as u32));
        assert!(chord.modifiers.control);
        assert!(chord.modifiers.alt);
        for (value, expected) in [
            ("7", u32::from(b'7')),
            ("Space", u32::from(VK_SPACE.0)),
            ("Escape", u32::from(VK_ESCAPE.0)),
            ("F1", u32::from(VK_F1.0)),
            ("F12", u32::from(VK_F1.0) + 11),
        ] {
            assert_eq!(
                HotkeyChord::from_binding(binding(value)).unwrap().key,
                Some(expected)
            );
        }
    }

    #[test]
    fn modifier_only_and_disabled_bindings_map_without_ambiguity() {
        assert!(
            HotkeyChord::from_binding(binding("Ctrl+Shift"))
                .unwrap()
                .is_modifier_only()
        );
        assert_eq!(HotkeyChord::from_binding(ShortcutBinding::Disabled), None);
        assert_eq!(
            HotkeyChord::from_binding(ShortcutBinding::Chord {
                modifiers: ShortcutModifiers::default(),
                key: None,
            }),
            None
        );
    }
}
