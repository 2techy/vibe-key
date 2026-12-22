//! Windows shortcut key conversion and registered-message payload codec.

mod conflict;

use vibekey_settings::{ShortcutBinding, ShortcutKey, ShortcutModifiers};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_F1, VK_SPACE};

pub use conflict::{SystemShortcutAvailability, SystemShortcutProbeError, probe_system_shortcut};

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

pub(super) fn shortcut_key_from_virtual_key(virtual_key: u32) -> Option<ShortcutKey> {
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

#[cfg(test)]
mod tests {
    use super::*;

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
