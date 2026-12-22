//! Fixed-size shortcut recording state and Win32 message payload codec.

use vibekey_settings::{ShortcutBinding, ShortcutKey, ShortcutModifiers};
use windows::Win32::{
    UI::Input::KeyboardAndMouse::VK_CONTROL, UI::Input::KeyboardAndMouse::VK_ESCAPE,
    UI::Input::KeyboardAndMouse::VK_F1, UI::Input::KeyboardAndMouse::VK_LCONTROL,
    UI::Input::KeyboardAndMouse::VK_LMENU, UI::Input::KeyboardAndMouse::VK_LSHIFT,
    UI::Input::KeyboardAndMouse::VK_LWIN, UI::Input::KeyboardAndMouse::VK_MENU,
    UI::Input::KeyboardAndMouse::VK_RCONTROL, UI::Input::KeyboardAndMouse::VK_RMENU,
    UI::Input::KeyboardAndMouse::VK_RSHIFT, UI::Input::KeyboardAndMouse::VK_RWIN,
    UI::Input::KeyboardAndMouse::VK_SHIFT, UI::Input::KeyboardAndMouse::VK_SPACE,
};

use crate::keyboard::{KeyEvent, KeyTransition};

const CONTROL_MASK: u8 = 1 << 0;
const ALT_MASK: u8 = 1 << 1;
const SHIFT_MASK: u8 = 1 << 2;
const WINDOWS_MASK: u8 = 1 << 3;
const ALL_MODIFIER_MASKS: u8 = CONTROL_MASK | ALT_MASK | SHIFT_MASK | WINDOWS_MASK;

/// Result delivered from the resident runtime to the Settings process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutRecordingResult {
    /// Recording ended without producing a chord.
    Cancelled,
    /// Recording produced a draft; capture continues until explicitly cancelled.
    Completed(ShortcutBinding),
}

/// Hook-time outcome while shortcut recording is active.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RecordingObservation {
    Capturing,
    Completed(ShortcutBinding),
    Cancelled,
}

/// Fixed-size recorder that never allocates while processing hook events.
pub(crate) struct ShortcutRecordingState {
    active: bool,
    awaiting_release: bool,
    captured_modifiers: u8,
    down: [bool; 256],
}

impl Default for ShortcutRecordingState {
    fn default() -> Self {
        Self {
            active: false,
            awaiting_release: false,
            captured_modifiers: 0,
            down: [false; 256],
        }
    }
}

impl ShortcutRecordingState {
    pub(crate) fn start(&mut self) {
        *self = Self {
            active: true,
            ..Self::default()
        };
    }

    pub(crate) const fn is_active(&self) -> bool {
        self.active
    }

    pub(crate) fn cancel(&mut self) -> bool {
        let was_active = self.active;
        self.active = false;
        self.awaiting_release = false;
        self.captured_modifiers = 0;
        self.down = [false; 256];
        was_active
    }

    pub(crate) fn observe(&mut self, event: KeyEvent) -> RecordingObservation {
        let Some(index) = usize::try_from(event.vk_code)
            .ok()
            .filter(|index| *index < self.down.len())
        else {
            self.cancel();
            return RecordingObservation::Cancelled;
        };

        let repeated = self.down[index] && event.transition == KeyTransition::Down;
        self.down[index] = event.transition == KeyTransition::Down;
        if self.awaiting_release {
            self.awaiting_release = self.down.iter().any(|down| *down);
            return RecordingObservation::Capturing;
        }
        let modifier = modifier_mask_for_key(event.vk_code);
        if modifier != 0 {
            return self.observe_modifier(event.transition, repeated);
        }
        if event.transition == KeyTransition::Up || repeated {
            return RecordingObservation::Capturing;
        }

        let Some(key) = shortcut_key_from_virtual_key(event.vk_code) else {
            self.wait_for_release();
            return RecordingObservation::Capturing;
        };
        let binding = ShortcutBinding::Chord {
            modifiers: modifiers_from_mask(held_modifier_mask(&self.down)),
            key: Some(key),
        };
        self.wait_for_release();
        RecordingObservation::Completed(binding)
    }

    fn observe_modifier(
        &mut self,
        transition: KeyTransition,
        repeated: bool,
    ) -> RecordingObservation {
        let held = held_modifier_mask(&self.down);
        if transition == KeyTransition::Down {
            if !repeated {
                self.captured_modifiers |= held;
            }
            return RecordingObservation::Capturing;
        }
        if self.captured_modifiers == 0 || held == self.captured_modifiers {
            return RecordingObservation::Capturing;
        }

        let binding = ShortcutBinding::Chord {
            modifiers: modifiers_from_mask(self.captured_modifiers),
            key: None,
        };
        self.wait_for_release();
        RecordingObservation::Completed(binding)
    }

    // Keep hook ownership between drafts; repeats and trailing modifier releases
    // must not produce duplicate or modifier-only replacement drafts.
    fn wait_for_release(&mut self) {
        self.captured_modifiers = 0;
        self.awaiting_release = self.down.iter().any(|down| *down);
    }
}

/// Packs one completion result into registered-message payload words.
pub fn pack_shortcut_recording_result(result: ShortcutRecordingResult) -> (usize, isize) {
    match result {
        ShortcutRecordingResult::Cancelled => (0, 0),
        ShortcutRecordingResult::Completed(ShortcutBinding::Disabled) => (0, 0),
        ShortcutRecordingResult::Completed(ShortcutBinding::Chord { modifiers, key }) => (
            usize::from(modifier_mask(modifiers)),
            key.and_then(virtual_key_from_shortcut_key)
                .and_then(|key| isize::try_from(key).ok())
                .unwrap_or(0),
        ),
    }
}

/// Decodes and validates registered-message payload words.
pub fn unpack_shortcut_recording_result(
    modifiers: usize,
    virtual_key: isize,
) -> Option<ShortcutRecordingResult> {
    if modifiers == 0 && virtual_key == 0 {
        return Some(ShortcutRecordingResult::Cancelled);
    }
    let modifiers = u8::try_from(modifiers).ok()?;
    if modifiers & !ALL_MODIFIER_MASKS != 0 || virtual_key < 0 {
        return None;
    }
    let key = if virtual_key == 0 {
        None
    } else {
        Some(shortcut_key_from_virtual_key(
            u32::try_from(virtual_key).ok()?,
        )?)
    };
    Some(ShortcutRecordingResult::Completed(ShortcutBinding::Chord {
        modifiers: modifiers_from_mask(modifiers),
        key,
    }))
}

pub(crate) fn virtual_key_from_shortcut_key(key: ShortcutKey) -> Option<u32> {
    match key {
        ShortcutKey::Character(character)
            if character.is_ascii_alphabetic() || character.is_ascii_digit() =>
        {
            Some(character.to_ascii_uppercase() as u32)
        }
        ShortcutKey::Character(_) => None,
        ShortcutKey::Space => Some(u32::from(VK_SPACE.0)),
        ShortcutKey::Escape => Some(u32::from(VK_ESCAPE.0)),
        ShortcutKey::Function(number) if (1..=12).contains(&number) => {
            Some(u32::from(VK_F1.0) + u32::from(number - 1))
        }
        ShortcutKey::Function(_) => None,
    }
}

fn shortcut_key_from_virtual_key(virtual_key: u32) -> Option<ShortcutKey> {
    if (u32::from(b'A')..=u32::from(b'Z')).contains(&virtual_key)
        || (u32::from(b'0')..=u32::from(b'9')).contains(&virtual_key)
    {
        return char::from_u32(virtual_key).map(ShortcutKey::Character);
    }
    if virtual_key == u32::from(VK_SPACE.0) {
        return Some(ShortcutKey::Space);
    }
    if virtual_key == u32::from(VK_ESCAPE.0) {
        return Some(ShortcutKey::Escape);
    }
    let function = virtual_key.checked_sub(u32::from(VK_F1.0))? + 1;
    u8::try_from(function)
        .ok()
        .filter(|number| (1..=12).contains(number))
        .map(ShortcutKey::Function)
}

const fn modifier_mask(modifiers: ShortcutModifiers) -> u8 {
    (if modifiers.control { CONTROL_MASK } else { 0 })
        | (if modifiers.alt { ALT_MASK } else { 0 })
        | (if modifiers.shift { SHIFT_MASK } else { 0 })
        | (if modifiers.windows { WINDOWS_MASK } else { 0 })
}

const fn modifiers_from_mask(mask: u8) -> ShortcutModifiers {
    ShortcutModifiers {
        control: mask & CONTROL_MASK != 0,
        alt: mask & ALT_MASK != 0,
        shift: mask & SHIFT_MASK != 0,
        windows: mask & WINDOWS_MASK != 0,
    }
}

fn held_modifier_mask(down: &[bool; 256]) -> u8 {
    let mut mask = 0;
    for (keys, modifier) in [
        ([VK_CONTROL, VK_LCONTROL, VK_RCONTROL], CONTROL_MASK),
        ([VK_MENU, VK_LMENU, VK_RMENU], ALT_MASK),
        ([VK_SHIFT, VK_LSHIFT, VK_RSHIFT], SHIFT_MASK),
        ([VK_LWIN, VK_RWIN, Default::default()], WINDOWS_MASK),
    ] {
        if keys
            .into_iter()
            .any(|key| down.get(usize::from(key.0)).copied().unwrap_or(false))
        {
            mask |= modifier;
        }
    }
    mask
}

fn modifier_mask_for_key(virtual_key: u32) -> u8 {
    match windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY(
        u16::try_from(virtual_key).unwrap_or_default(),
    ) {
        VK_CONTROL | VK_LCONTROL | VK_RCONTROL => CONTROL_MASK,
        VK_MENU | VK_LMENU | VK_RMENU => ALT_MASK,
        VK_SHIFT | VK_LSHIFT | VK_RSHIFT => SHIFT_MASK,
        VK_LWIN | VK_RWIN => WINDOWS_MASK,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(key: i32, transition: KeyTransition) -> KeyEvent {
        KeyEvent::new(key as u32, transition)
    }

    #[test]
    fn records_keyed_and_modifier_only_chords() {
        let mut recorder = ShortcutRecordingState::default();
        recorder.start();
        assert_eq!(
            recorder.observe(event(i32::from(VK_LCONTROL.0), KeyTransition::Down)),
            RecordingObservation::Capturing
        );
        assert_eq!(
            recorder.observe(event(i32::from(VK_LSHIFT.0), KeyTransition::Down)),
            RecordingObservation::Capturing
        );
        assert_eq!(
            recorder.observe(KeyEvent::new(u32::from(b'R'), KeyTransition::Down)),
            RecordingObservation::Completed(ShortcutBinding::parse("Ctrl+Shift+R").unwrap())
        );

        recorder.start();
        recorder.observe(event(i32::from(VK_LCONTROL.0), KeyTransition::Down));
        recorder.observe(event(i32::from(VK_LSHIFT.0), KeyTransition::Down));
        assert_eq!(
            recorder.observe(event(i32::from(VK_LSHIFT.0), KeyTransition::Up)),
            RecordingObservation::Completed(ShortcutBinding::parse("Ctrl+Shift").unwrap())
        );
    }

    #[test]
    fn accepts_escape_and_win_chords_and_ignores_unsupported_keys() {
        let mut recorder = ShortcutRecordingState::default();
        recorder.start();
        assert_eq!(
            recorder.observe(event(i32::from(VK_ESCAPE.0), KeyTransition::Down)),
            RecordingObservation::Completed(ShortcutBinding::parse("Escape").unwrap())
        );

        recorder.start();
        recorder.observe(event(i32::from(VK_LWIN.0), KeyTransition::Down));
        assert_eq!(
            recorder.observe(event(i32::from(VK_SPACE.0), KeyTransition::Down)),
            RecordingObservation::Completed(ShortcutBinding::parse("Win+Space").unwrap())
        );

        recorder.start();
        assert_eq!(
            recorder.observe(KeyEvent::new(0x70 + 12, KeyTransition::Down)),
            RecordingObservation::Capturing
        );
        assert!(recorder.is_active());
    }

    #[test]
    fn continues_after_full_release_without_repeat_or_phantom_drafts() {
        let mut recorder = ShortcutRecordingState::default();
        recorder.start();
        for (name, keys, binding) in [
            (
                "keyed",
                vec![i32::from(VK_LCONTROL.0), b'R' as i32],
                "Ctrl+R",
            ),
            ("modifier-only", vec![i32::from(VK_LSHIFT.0)], "Shift"),
            ("plain key", vec![i32::from(VK_ESCAPE.0)], "Escape"),
        ] {
            assert_eq!(
                record_with_repeat_and_release(&mut recorder, &keys),
                [ShortcutBinding::parse(binding).unwrap()],
                "{name}"
            );
            assert!(recorder.is_active());
        }
        // Unsupported chords must neither close the editor nor turn into a
        // modifier-only draft when their modifiers are released.
        for key in [i32::from(VK_LCONTROL.0), 0x7c] {
            assert_eq!(
                recorder.observe(event(key, KeyTransition::Down)),
                RecordingObservation::Capturing
            );
        }
        for key in [0x7c, i32::from(VK_LCONTROL.0)] {
            assert_eq!(
                recorder.observe(event(key, KeyTransition::Up)),
                RecordingObservation::Capturing
            );
        }
        assert_eq!(
            recorder.observe(event(i32::from(VK_SPACE.0), KeyTransition::Down)),
            RecordingObservation::Completed(ShortcutBinding::parse("Space").unwrap())
        );
        assert!(recorder.cancel());
        assert!(!recorder.is_active());
    }

    fn record_with_repeat_and_release(
        recorder: &mut ShortcutRecordingState,
        keys: &[i32],
    ) -> Vec<ShortcutBinding> {
        let mut completed = Vec::new();
        for transition in [KeyTransition::Down, KeyTransition::Down, KeyTransition::Up] {
            for key in keys {
                match recorder.observe(event(*key, transition)) {
                    RecordingObservation::Completed(binding) => completed.push(binding),
                    RecordingObservation::Capturing => {}
                    RecordingObservation::Cancelled => panic!("unexpected cancellation"),
                }
            }
        }
        completed
    }

    #[test]
    fn payload_codec_round_trips_completed_and_cancelled_results() {
        for result in [
            ShortcutRecordingResult::Cancelled,
            ShortcutRecordingResult::Completed(ShortcutBinding::parse("Ctrl+Alt+F12").unwrap()),
            ShortcutRecordingResult::Completed(ShortcutBinding::parse("Ctrl+Shift").unwrap()),
            ShortcutRecordingResult::Completed(ShortcutBinding::parse("Escape").unwrap()),
        ] {
            let (modifiers, key) = pack_shortcut_recording_result(result);
            assert_eq!(
                unpack_shortcut_recording_result(modifiers, key),
                Some(result)
            );
        }
        assert_eq!(unpack_shortcut_recording_result(1 << 8, 0), None);
        assert_eq!(unpack_shortcut_recording_result(0, -1), None);
    }
}
