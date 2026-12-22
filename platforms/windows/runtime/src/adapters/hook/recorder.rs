//! Fixed-size shortcut capture for low-level keyboard events.

use vibekey_settings::{ShortcutBinding, ShortcutModifiers};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VIRTUAL_KEY, VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU, VK_RCONTROL,
    VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
};

use crate::shortcut::shortcut_key_from_virtual_key;

use super::keyboard::{KeyEvent, KeyTransition, is_modifier_key};

/// Hook-time outcome while shortcut recording is active.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RecordingObservation {
    Capturing,
    Completed(ShortcutBinding),
    Cancelled,
}

/// Fixed-size recorder that never allocates while processing hook events.
pub(super) struct ShortcutRecordingState {
    active: bool,
    awaiting_release: bool,
    captured_modifiers: ShortcutModifiers,
    down: [bool; 256],
}

impl Default for ShortcutRecordingState {
    fn default() -> Self {
        Self {
            active: false,
            awaiting_release: false,
            captured_modifiers: ShortcutModifiers::default(),
            down: [false; 256],
        }
    }
}

impl ShortcutRecordingState {
    pub(super) fn start(&mut self) {
        *self = Self {
            active: true,
            ..Self::default()
        };
    }

    pub(super) const fn is_active(&self) -> bool {
        self.active
    }

    pub(super) fn cancel(&mut self) -> bool {
        let was_active = self.active;
        self.active = false;
        self.awaiting_release = false;
        self.captured_modifiers = ShortcutModifiers::default();
        self.down = [false; 256];
        was_active
    }

    pub(super) fn observe(&mut self, event: KeyEvent) -> RecordingObservation {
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
        if is_modifier_key(event.vk_code) {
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
            modifiers: held_modifiers(&self.down),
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
        let held = held_modifiers(&self.down);
        if transition == KeyTransition::Down {
            if !repeated {
                self.captured_modifiers.control |= held.control;
                self.captured_modifiers.alt |= held.alt;
                self.captured_modifiers.shift |= held.shift;
                self.captured_modifiers.windows |= held.windows;
            }
            return RecordingObservation::Capturing;
        }
        if self.captured_modifiers.is_empty() || held == self.captured_modifiers {
            return RecordingObservation::Capturing;
        }

        let binding = ShortcutBinding::Chord {
            modifiers: self.captured_modifiers,
            key: None,
        };
        self.wait_for_release();
        RecordingObservation::Completed(binding)
    }

    // Keep hook ownership between drafts; repeats and trailing modifier releases
    // must not produce duplicate or modifier-only replacement drafts.
    fn wait_for_release(&mut self) {
        self.captured_modifiers = ShortcutModifiers::default();
        self.awaiting_release = self.down.iter().any(|down| *down);
    }
}

fn held_modifiers(down: &[bool; 256]) -> ShortcutModifiers {
    let any_down = |keys: &[VIRTUAL_KEY]| {
        keys.iter()
            .any(|key| down.get(usize::from(key.0)).copied().unwrap_or(false))
    };
    ShortcutModifiers {
        control: any_down(&[VK_CONTROL, VK_LCONTROL, VK_RCONTROL]),
        alt: any_down(&[VK_MENU, VK_LMENU, VK_RMENU]),
        shift: any_down(&[VK_SHIFT, VK_LSHIFT, VK_RSHIFT]),
        windows: any_down(&[VK_LWIN, VK_RWIN]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_SPACE};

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
}
