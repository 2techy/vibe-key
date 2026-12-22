//! Best-effort detection for shortcuts registered through Win32 global hotkeys.

use std::{error::Error, fmt};

use vibekey_settings::{ShortcutBinding, ShortcutModifiers};
use windows::Win32::{
    Foundation::ERROR_HOTKEY_ALREADY_REGISTERED, Foundation::WIN32_ERROR,
    UI::Input::KeyboardAndMouse::MOD_ALT, UI::Input::KeyboardAndMouse::MOD_CONTROL,
    UI::Input::KeyboardAndMouse::MOD_SHIFT, UI::Input::KeyboardAndMouse::MOD_WIN,
    UI::Input::KeyboardAndMouse::RegisterHotKey, UI::Input::KeyboardAndMouse::UnregisterHotKey,
};

use crate::recorder::virtual_key_from_shortcut_key;

const PROBE_HOTKEY_ID: i32 = 0x0FFF;

/// Best-effort availability of a shortcut in the Win32 global-hotkey registry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemShortcutAvailability {
    /// The shortcut was registered and immediately released successfully.
    Available,
    /// Windows reported that the shortcut is already registered.
    Occupied,
    /// The binding cannot be represented by `RegisterHotKey` for this probe.
    Unsupported,
}

/// Failure while probing or releasing a temporary Win32 hotkey registration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemShortcutProbeError {
    /// `RegisterHotKey` failed for a reason other than an existing registration.
    Register(u32),
    /// The temporary registration could not be released.
    Unregister(u32),
}

impl fmt::Display for SystemShortcutProbeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Register(code) => write!(
                formatter,
                "failed to probe the Windows shortcut registration (error {code})"
            ),
            Self::Unregister(code) => write!(
                formatter,
                "failed to release the Windows shortcut probe (error {code})"
            ),
        }
    }
}

impl Error for SystemShortcutProbeError {}

trait HotkeyApi {
    fn register(&mut self, modifiers: u32, virtual_key: u32) -> Result<(), u32>;
    fn unregister(&mut self) -> Result<(), u32>;
}

struct Win32HotkeyApi;

impl HotkeyApi for Win32HotkeyApi {
    fn register(&mut self, modifiers: u32, virtual_key: u32) -> Result<(), u32> {
        unsafe {
            RegisterHotKey(
                None,
                PROBE_HOTKEY_ID,
                windows::Win32::UI::Input::KeyboardAndMouse::HOT_KEY_MODIFIERS(modifiers),
                virtual_key,
            )
        }
        .map_err(hotkey_error)
    }

    fn unregister(&mut self) -> Result<(), u32> {
        unsafe { UnregisterHotKey(None, PROBE_HOTKEY_ID) }.map_err(hotkey_error)
    }
}

fn hotkey_error(error: windows::core::Error) -> u32 {
    WIN32_ERROR::from_error(&error).map_or(error.code().0 as u32, |code| code.0)
}

/// Temporarily registers a supported shortcut to detect an existing global hotkey.
///
/// This checks only registrations visible to `RegisterHotKey`. Application-local
/// shortcuts and low-level keyboard hooks are outside the Win32 registry and are
/// therefore not detected.
///
/// # Errors
///
/// Returns a typed Win32 error if the temporary registration or its cleanup fails.
pub fn probe_system_shortcut(
    binding: ShortcutBinding,
) -> Result<SystemShortcutAvailability, SystemShortcutProbeError> {
    probe_with(binding, &mut Win32HotkeyApi)
}

fn probe_with(
    binding: ShortcutBinding,
    api: &mut impl HotkeyApi,
) -> Result<SystemShortcutAvailability, SystemShortcutProbeError> {
    let ShortcutBinding::Chord { modifiers, key } = binding else {
        return Ok(SystemShortcutAvailability::Available);
    };
    let Some(key) = key else {
        return Ok(SystemShortcutAvailability::Unsupported);
    };
    if modifiers.is_empty() {
        return Ok(SystemShortcutAvailability::Unsupported);
    }
    let Some(virtual_key) = virtual_key_from_shortcut_key(key) else {
        return Ok(SystemShortcutAvailability::Unsupported);
    };

    match api.register(hotkey_modifiers(modifiers), virtual_key) {
        Ok(()) => {
            api.unregister()
                .map_err(SystemShortcutProbeError::Unregister)?;
            Ok(SystemShortcutAvailability::Available)
        }
        Err(code) if code == ERROR_HOTKEY_ALREADY_REGISTERED.0 => {
            Ok(SystemShortcutAvailability::Occupied)
        }
        Err(code) => Err(SystemShortcutProbeError::Register(code)),
    }
}

fn hotkey_modifiers(modifiers: ShortcutModifiers) -> u32 {
    [
        (modifiers.control, MOD_CONTROL),
        (modifiers.alt, MOD_ALT),
        (modifiers.shift, MOD_SHIFT),
        (modifiers.windows, MOD_WIN),
    ]
    .into_iter()
    .filter_map(|(enabled, flag)| enabled.then_some(flag.0))
    .fold(0, |mask, flag| mask | flag)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeHotkeyApi {
        register_result: Result<(), u32>,
        unregister_result: Result<(), u32>,
        registration: Option<(u32, u32)>,
        unregister_calls: usize,
    }

    impl Default for FakeHotkeyApi {
        fn default() -> Self {
            Self {
                register_result: Ok(()),
                unregister_result: Ok(()),
                registration: None,
                unregister_calls: 0,
            }
        }
    }

    impl HotkeyApi for FakeHotkeyApi {
        fn register(&mut self, modifiers: u32, virtual_key: u32) -> Result<(), u32> {
            self.registration = Some((modifiers, virtual_key));
            self.register_result
        }

        fn unregister(&mut self) -> Result<(), u32> {
            self.unregister_calls += 1;
            self.unregister_result
        }
    }

    fn binding(value: &str) -> ShortcutBinding {
        ShortcutBinding::parse(value).unwrap()
    }

    #[test]
    fn supported_binding_maps_modifiers_and_releases_successful_probe() {
        for (chord, expected_mask) in [
            ("Ctrl+V", MOD_CONTROL),
            ("Alt+V", MOD_ALT),
            ("Shift+V", MOD_SHIFT),
            ("Win+V", MOD_WIN),
            ("Ctrl+Alt+V", MOD_CONTROL | MOD_ALT),
            ("Shift+Win+V", MOD_SHIFT | MOD_WIN),
            (
                "Ctrl+Alt+Shift+Win+V",
                MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_WIN,
            ),
        ] {
            let mut api = FakeHotkeyApi::default();

            assert_eq!(
                probe_with(binding(chord), &mut api),
                Ok(SystemShortcutAvailability::Available),
                "{chord}"
            );
            assert_eq!(
                api.registration,
                Some((expected_mask.0, u32::from(b'V'))),
                "{chord}"
            );
            assert_eq!(api.unregister_calls, 1, "{chord}");
        }
    }

    #[test]
    fn occupied_and_other_registration_failures_are_distinguished() {
        let mut occupied = FakeHotkeyApi {
            register_result: Err(ERROR_HOTKEY_ALREADY_REGISTERED.0),
            ..FakeHotkeyApi::default()
        };
        assert_eq!(
            probe_with(binding("Ctrl+Alt+V"), &mut occupied),
            Ok(SystemShortcutAvailability::Occupied)
        );
        assert_eq!(occupied.unregister_calls, 0);

        let mut failed = FakeHotkeyApi {
            register_result: Err(5),
            ..FakeHotkeyApi::default()
        };
        assert_eq!(
            probe_with(binding("Ctrl+Alt+V"), &mut failed),
            Err(SystemShortcutProbeError::Register(5))
        );
        assert_eq!(failed.unregister_calls, 0);
    }

    #[test]
    fn cleanup_failure_is_returned_after_successful_registration() {
        let mut api = FakeHotkeyApi {
            unregister_result: Err(6),
            ..FakeHotkeyApi::default()
        };

        assert_eq!(
            probe_with(binding("Ctrl+Alt+V"), &mut api),
            Err(SystemShortcutProbeError::Unregister(6))
        );
        assert_eq!(api.unregister_calls, 1);
    }

    #[test]
    fn disabled_and_unrepresentable_bindings_do_not_touch_win32() {
        for (binding, expected) in [
            (
                ShortcutBinding::Disabled,
                SystemShortcutAvailability::Available,
            ),
            (
                binding("Ctrl+Shift"),
                SystemShortcutAvailability::Unsupported,
            ),
            (binding("Escape"), SystemShortcutAvailability::Unsupported),
        ] {
            let mut api = FakeHotkeyApi::default();
            assert_eq!(probe_with(binding, &mut api), Ok(expected));
            assert_eq!(api.registration, None);
            assert_eq!(api.unregister_calls, 0);
        }
    }
}
