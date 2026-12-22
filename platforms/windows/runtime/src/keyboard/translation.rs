use super::{KeyEvent, KeyTransition, KeyboardState, ModifierState, is_modifier_key};
use vibekey_expansion::BoundaryKind;
use windows::Win32::{
    UI::Input::KeyboardAndMouse::VK_BACK, UI::Input::KeyboardAndMouse::VK_CAPITAL,
    UI::Input::KeyboardAndMouse::VK_ESCAPE, UI::Input::KeyboardAndMouse::VK_LSHIFT,
    UI::Input::KeyboardAndMouse::VK_RETURN, UI::Input::KeyboardAndMouse::VK_RSHIFT,
    UI::Input::KeyboardAndMouse::VK_SHIFT, UI::Input::KeyboardAndMouse::VK_SPACE,
    UI::Input::KeyboardAndMouse::VK_TAB,
};

const NAMED_KEY_ACTIONS: [(u16, TypingAction); 5] = [
    (VK_BACK.0, TypingAction::Backspace),
    (VK_ESCAPE.0, TypingAction::ResetContext),
    (VK_SPACE.0, TypingAction::Boundary(BoundaryKind::Space)),
    (VK_RETURN.0, TypingAction::Boundary(BoundaryKind::Enter)),
    (VK_TAB.0, TypingAction::Boundary(BoundaryKind::Tab)),
];
const SHIFT_KEYS: [u16; 3] = [VK_SHIFT.0, VK_LSHIFT.0, VK_RSHIFT.0];

/// Normal-typing interpretation of a physical key event.
///
/// This is intentionally separate from `HotkeyAction`: the same event may
/// produce a hotkey action while also resetting or passing through typing state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TypingAction {
    /// Leave typing state and visible input unchanged.
    PassThrough,
    /// Clear composition/expansion context without suppressing the physical key.
    ResetContext,
    Character(char),
    /// An unshifted digit from the keyboard's main number row.
    TopRowDigit(char),
    Backspace,
    Boundary(BoundaryKind),
}

impl KeyboardState {
    /// Classifies an event using physical state updated by [`KeyboardState::observe`].
    ///
    /// Callers must invoke `observe(event)` first. Keeping this method immutable
    /// makes the ordering visible in the runtime and lets hotkey matching read
    /// the exact same state snapshot.
    pub(crate) fn classify(&self, event: KeyEvent) -> TypingAction {
        if let Some(action) = self.control_action(event) {
            return action;
        }

        if let Some(character) = self.latin_character(event.vk_code) {
            return TypingAction::Character(character);
        }

        if let Some(action) = named_key_action(event.vk_code) {
            return action;
        }

        self.classify_printable(event.vk_code)
    }

    fn control_action(&self, event: KeyEvent) -> Option<TypingAction> {
        if is_shift(event.vk_code) {
            return Some(self.shift_action(event.transition));
        }

        if is_modifier_key(event.vk_code) || event.vk_code == u32::from(VK_CAPITAL.0) {
            return Some(TypingAction::ResetContext);
        }

        if event.transition == KeyTransition::Up {
            return Some(TypingAction::PassThrough);
        }

        // Command shortcuts must never feed letters into the composer; clearing
        // context also prevents a partially composed word leaking past Ctrl/Alt/Win.
        if self.has_command_modifier() {
            return Some(TypingAction::ResetContext);
        }

        None
    }

    fn shift_action(&self, transition: KeyTransition) -> TypingAction {
        // Shift release can complete an Alt+Shift or Ctrl+Shift layout switch.
        // A held prefix must still allow an inline shortcut.
        match transition {
            KeyTransition::Up if self.alt_down() || self.control_down() => {
                TypingAction::ResetContext
            }
            _ => TypingAction::PassThrough,
        }
    }

    fn latin_character(&self, vk_code: u32) -> Option<char> {
        if (u32::from(b'A')..=u32::from(b'Z')).contains(&vk_code) {
            let uppercase = self.shift_down() ^ self.caps_lock();
            let ascii = char::from_u32(vk_code).expect("virtual-key A-Z must be valid ASCII");
            return Some(if uppercase {
                ascii
            } else {
                ascii.to_ascii_lowercase()
            });
        }
        None
    }

    fn classify_printable(&self, vk_code: u32) -> TypingAction {
        if (u32::from(b'0')..=u32::from(b'9')).contains(&vk_code) && !self.shift_down() {
            let character = char::from_u32(vk_code).expect("virtual-key 0-9 must be valid ASCII");
            return TypingAction::TopRowDigit(character);
        }

        if let Some(character) = printable_ascii(vk_code, self.shift_down()) {
            return if character.is_ascii_alphanumeric() {
                TypingAction::Character(character)
            } else {
                TypingAction::Boundary(BoundaryKind::Punctuation(character))
            };
        }

        TypingAction::ResetContext
    }
}

fn named_key_action(vk_code: u32) -> Option<TypingAction> {
    let key = u16::try_from(vk_code).ok()?;
    NAMED_KEY_ACTIONS
        .iter()
        .find_map(|(candidate, action)| (*candidate == key).then_some(*action))
}

fn printable_ascii(vk_code: u32, shift: bool) -> Option<char> {
    if (0x60..=0x69).contains(&vk_code) {
        return char::from_u32(u32::from(b'0') + vk_code - 0x60);
    }

    if let Some(character) = match vk_code {
        0x6A => Some('*'),
        0x6B => Some('+'),
        0x6D => Some('-'),
        0x6E => Some('.'),
        0x6F => Some('/'),
        _ => None,
    } {
        return Some(character);
    }

    if (u32::from(b'0')..=u32::from(b'9')).contains(&vk_code) {
        let index = usize::try_from(vk_code - u32::from(b'0')).ok()?;
        return Some(if shift {
            ")!@#$%^&*(".chars().nth(index)?
        } else {
            char::from_u32(vk_code)?
        });
    }

    let pair = match vk_code {
        0xBA => ";:",
        0xBB => "=+",
        0xBC => ",<",
        0xBD => "-_",
        0xBE => ".>",
        0xBF => "/?",
        0xC0 => "`~",
        0xDB => "[{",
        0xDC => "\\|",
        0xDD => "]}",
        0xDE => "'\"",
        _ => return None,
    };
    pair.chars().nth(usize::from(shift))
}

fn is_shift(vk_code: u32) -> bool {
    u16::try_from(vk_code).is_ok_and(|key| SHIFT_KEYS.contains(&key))
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_LCONTROL;

    fn classify(
        state: &mut KeyboardState,
        vk_code: u32,
        transition: KeyTransition,
    ) -> TypingAction {
        let event = KeyEvent::new(vk_code, transition);
        state.observe(event);
        state.classify(event)
    }

    fn down(state: &mut KeyboardState, vk_code: u16) -> TypingAction {
        classify(state, u32::from(vk_code), KeyTransition::Down)
    }

    fn up(state: &mut KeyboardState, vk_code: u16) -> TypingAction {
        classify(state, u32::from(vk_code), KeyTransition::Up)
    }

    #[test]
    fn cases_maps_latin_keys_with_shift_and_caps_lock_and_command_shortcuts_reset_instead_of_becoming_typing_input()
     {
        maps_latin_keys_with_shift_and_caps_lock();
        command_shortcuts_reset_instead_of_becoming_typing_input();
    }

    fn maps_latin_keys_with_shift_and_caps_lock() {
        let mut state = KeyboardState::new(false);
        assert_eq!(down(&mut state, b'A'.into()), TypingAction::Character('a'));

        down(&mut state, VK_LSHIFT.0);
        assert_eq!(down(&mut state, b'A'.into()), TypingAction::Character('A'));
        up(&mut state, VK_LSHIFT.0);

        down(&mut state, VK_CAPITAL.0);
        up(&mut state, VK_CAPITAL.0);
        assert_eq!(down(&mut state, b'A'.into()), TypingAction::Character('A'));
    }

    fn command_shortcuts_reset_instead_of_becoming_typing_input() {
        let mut state = KeyboardState::new(false);
        assert_eq!(down(&mut state, VK_LCONTROL.0), TypingAction::ResetContext);
        assert_eq!(down(&mut state, b'C'.into()), TypingAction::ResetContext);
        assert_eq!(up(&mut state, VK_LCONTROL.0), TypingAction::ResetContext);
        assert_eq!(up(&mut state, b'C'.into()), TypingAction::PassThrough);
        assert_eq!(down(&mut state, VK_BACK.0), TypingAction::Backspace);
        assert_eq!(down(&mut state, VK_ESCAPE.0), TypingAction::ResetContext);
    }

    #[test]
    fn cases_maps_named_keys_and_unknown_navigation_and_maps_top_row_and_numpad_keys() {
        maps_named_keys_and_unknown_navigation();
        maps_top_row_and_numpad_keys();
    }

    fn maps_named_keys_and_unknown_navigation() {
        let mut state = KeyboardState::new(false);
        let cases = [
            (VK_BACK.0, TypingAction::Backspace),
            (VK_ESCAPE.0, TypingAction::ResetContext),
            (VK_SPACE.0, TypingAction::Boundary(BoundaryKind::Space)),
            (VK_RETURN.0, TypingAction::Boundary(BoundaryKind::Enter)),
            (VK_TAB.0, TypingAction::Boundary(BoundaryKind::Tab)),
        ];
        for (key, expected) in cases {
            assert_eq!(down(&mut state, key), expected);
        }
        assert_eq!(down(&mut state, 0x25), TypingAction::ResetContext);
    }

    fn maps_top_row_and_numpad_keys() {
        let mut state = KeyboardState::new(false);
        assert_eq!(
            down(&mut state, b'1'.into()),
            TypingAction::TopRowDigit('1')
        );
        assert_eq!(down(&mut state, VK_LSHIFT.0), TypingAction::PassThrough);
        assert_eq!(
            down(&mut state, b'1'.into()),
            TypingAction::Boundary(BoundaryKind::Punctuation('!'))
        );
        assert_eq!(up(&mut state, VK_LSHIFT.0), TypingAction::PassThrough);

        for (key, character) in (0x60_u16..=0x69).zip('0'..='9') {
            assert_eq!(down(&mut state, key), TypingAction::Character(character));
        }
        for (key, character) in [
            (0x6A, '*'),
            (0x6B, '+'),
            (0x6D, '-'),
            (0x6E, '.'),
            (0x6F, '/'),
        ] {
            assert_eq!(
                down(&mut state, key),
                TypingAction::Boundary(BoundaryKind::Punctuation(character))
            );
        }
    }

    #[test]
    fn maps_oem_punctuation_with_and_without_shift() {
        let cases = [
            (0xBA, ';', ':'),
            (0xBB, '=', '+'),
            (0xBC, ',', '<'),
            (0xBD, '-', '_'),
            (0xBE, '.', '>'),
            (0xBF, '/', '?'),
            (0xC0, '`', '~'),
            (0xDB, '[', '{'),
            (0xDC, '\\', '|'),
            (0xDD, ']', '}'),
            (0xDE, '\'', '"'),
        ];
        for (key, plain, shifted) in cases {
            assert_eq!(printable_ascii(key, false), Some(plain));
            assert_eq!(printable_ascii(key, true), Some(shifted));
        }
    }
}
