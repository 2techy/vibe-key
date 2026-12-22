//! Native bridge for the runtime-owned shortcut recorder.

use crate::hooks::SetState;
use windows::Win32::{
    Foundation::LPARAM, Foundation::WPARAM, UI::WindowsAndMessaging::FindWindowW,
    UI::WindowsAndMessaging::PostMessageW,
};
use windows::core::PCWSTR;

use vibekey_windows_runtime::{
    ShortcutRecordingResult, SystemShortcutAvailability, SystemShortcutProbeError,
    constants::RUNTIME_WINDOW_CLASS, shortcut_recording_cancel_message,
    shortcut_recording_complete_message, shortcut_recording_start_message,
    unpack_shortcut_recording_result,
};

thread_local! {
    static RESULT_UPDATER: std::cell::RefCell<Option<SetState<Option<ShortcutRecordingResult>>>> = const { std::cell::RefCell::new(None) };
}

/// Registers the shell-owned result state updated by the Settings window procedure.
pub(crate) fn register_result_updater(updater: SetState<Option<ShortcutRecordingResult>>) {
    RESULT_UPDATER.with(|slot| *slot.borrow_mut() = Some(updater));
}

/// Asks the resident runtime to start recording through its existing keyboard hook.
#[allow(dead_code)]
pub(crate) fn start() -> bool {
    post_runtime_message(shortcut_recording_start_message())
}

/// Cancels an active recording session in the resident runtime.
#[allow(dead_code)]
pub(crate) fn cancel() -> bool {
    post_runtime_message(shortcut_recording_cancel_message())
}

/// Checks the Win32 global-hotkey registry without retaining the registration.
pub(crate) fn probe_system_shortcut(
    binding: vibekey_settings::ShortcutBinding,
) -> Result<SystemShortcutAvailability, SystemShortcutProbeError> {
    vibekey_windows_runtime::probe_system_shortcut(binding)
}

/// Handles the registered completion message in the Settings window procedure.
pub(crate) fn handle_message(message: u32, wparam: WPARAM, lparam: LPARAM) -> bool {
    if message != shortcut_recording_complete_message() {
        return false;
    }

    if let Some(result) = unpack_shortcut_recording_result(wparam.0, lparam.0) {
        RESULT_UPDATER.with(|slot| {
            if let Some(updater) = slot.borrow().as_ref() {
                updater.call(Some(result));
            }
        });
    }
    true
}

fn post_runtime_message(message: u32) -> bool {
    let hwnd = unsafe { FindWindowW(RUNTIME_WINDOW_CLASS, PCWSTR::null()) };
    let Ok(hwnd) = hwnd else {
        return false;
    };

    unsafe { PostMessageW(Some(hwnd), message, WPARAM(0), LPARAM(0)) }.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibekey_settings::ShortcutBinding;

    #[test]
    fn completion_message_is_consumed_by_the_native_bridge() {
        let binding = ShortcutBinding::parse("Ctrl+Alt+R").unwrap();
        let (modifiers, virtual_key) = vibekey_windows_runtime::pack_shortcut_recording_result(
            ShortcutRecordingResult::Completed(binding),
        );

        assert!(handle_message(
            shortcut_recording_complete_message(),
            WPARAM(modifiers),
            LPARAM(virtual_key),
        ));
        assert!(!handle_message(0, WPARAM(0), LPARAM(0)));
    }
}
