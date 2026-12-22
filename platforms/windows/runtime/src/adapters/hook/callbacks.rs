//! Native keyboard, mouse, and foreground hooks and callback state access.

use std::sync::{
    Mutex, TryLockError,
    atomic::{AtomicBool, Ordering},
};

use vibekey_input::ContextInvalidation;
use windows::Win32::{
    Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
    UI::WindowsAndMessaging::{
        CallNextHookEx, EVENT_SYSTEM_FOREGROUND, HHOOK, KBDLLHOOKSTRUCT, SetWindowsHookExW,
        UnhookWindowsHookEx, WH_KEYBOARD_LL, WH_MOUSE_LL, WINEVENT_OUTOFCONTEXT, WM_KEYDOWN,
        WM_KEYUP, WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_MOUSEHWHEEL, WM_MOUSEWHEEL, WM_RBUTTONDOWN,
        WM_SYSKEYDOWN, WM_SYSKEYUP, WM_XBUTTONDOWN,
    },
};

use crate::{
    RuntimeError,
    resident::{
        RUNTIME_FOREGROUND_CHANGED, RUNTIME_OPEN_SETTINGS, RUNTIME_SWITCH_INPUT_MODE,
        post_runtime_message,
    },
};

use super::{
    hotkey::HotkeyAction,
    injection::should_filter_input,
    keyboard::{KeyTransition, KeyboardState},
    latency,
    state::HookState,
};

static RUNTIME_STATE: RuntimeAccess<HookState> = RuntimeAccess {
    slot: Mutex::new(None),
    pending_input_reset: AtomicBool::new(false),
};

struct RuntimeAccess<S> {
    slot: Mutex<Option<S>>,
    pending_input_reset: AtomicBool,
}

impl<S> RuntimeAccess<S> {
    fn try_with<T: Default>(
        &self,
        physical_event: bool,
        recover: impl FnOnce(&mut S),
        action: impl FnOnce(&mut S) -> T,
    ) -> T {
        let mut slot = match self.slot.try_lock() {
            Ok(slot) => slot,
            Err(TryLockError::Poisoned(poison)) => poison.into_inner(),
            Err(TryLockError::WouldBlock) => {
                if physical_event {
                    self.pending_input_reset.store(true, Ordering::Release);
                }
                return T::default();
            }
        };
        slot.as_mut()
            .map(|state| {
                if self.pending_input_reset.load(Ordering::Acquire)
                    && self.pending_input_reset.swap(false, Ordering::AcqRel)
                {
                    recover(state);
                }
                action(state)
            })
            .unwrap_or_default()
    }
}

pub(super) fn runtime_slot() -> &'static Mutex<Option<HookState>> {
    &RUNTIME_STATE.slot
}

/// Runs `action` if the runtime lock is free; otherwise returns `T::default()`.
pub(super) fn with_runtime_state_result<T: Default>(action: impl FnOnce(&mut HookState) -> T) -> T {
    RUNTIME_STATE.try_with(false, recover_input_context, action)
}

fn with_hook_state<T: Default>(action: impl FnOnce(&mut HookState) -> T) -> T {
    RUNTIME_STATE.try_with(true, recover_input_context, action)
}

fn recover_input_context(state: &mut HookState) {
    state.recover_after_lost_event(KeyboardState::snapshot());
}

fn post_hotkey_action(action: HotkeyAction) {
    let message = match action {
        HotkeyAction::SwitchInputMode => RUNTIME_SWITCH_INPUT_MODE,
        HotkeyAction::OpenSettings => RUNTIME_OPEN_SETTINGS,
        HotkeyAction::RestoreRaw => return,
    };
    let _ = post_runtime_message(message);
}

unsafe extern "system" fn keyboard_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code < 0 {
        return unsafe { CallNextHookEx(None, code, wparam, lparam) };
    }

    // SAFETY: for HC_ACTION-compatible callbacks Windows supplies a valid
    // KBDLLHOOKSTRUCT pointer for the duration of this call.
    let event = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
    if should_filter_input(event.flags.0, event.dwExtraInfo) {
        return unsafe { CallNextHookEx(None, code, wparam, lparam) };
    }

    let transition = match wparam.0 as u32 {
        WM_KEYDOWN | WM_SYSKEYDOWN => Some(KeyTransition::Down),
        WM_KEYUP | WM_SYSKEYUP => Some(KeyTransition::Up),
        _ => None,
    };

    let decision = transition
        .map(|transition| {
            latency::measure_hook(|| {
                with_hook_state(|state| state.handle_key_event(event.vkCode, transition))
            })
        })
        .unwrap_or_default();

    if let Some(action) = decision.action {
        post_hotkey_action(action);
    }
    if let Some(result) = decision.recording_result {
        crate::ipc::post_shortcut_recording_result(result);
    }

    if decision.suppress {
        LRESULT(1)
    } else {
        unsafe { CallNextHookEx(None, code, wparam, lparam) }
    }
}

unsafe extern "system" fn mouse_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0
        && matches!(
            wparam.0 as u32,
            WM_LBUTTONDOWN
                | WM_RBUTTONDOWN
                | WM_MBUTTONDOWN
                | WM_XBUTTONDOWN
                | WM_MOUSEWHEEL
                | WM_MOUSEHWHEEL
        )
    {
        with_hook_state(|state| state.invalidate(ContextInvalidation::Mouse));
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

unsafe extern "system" fn win_event_hook(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    _object_id: i32,
    _child_id: i32,
    _event_thread: u32,
    _event_time: u32,
) {
    let _ = post_runtime_message(RUNTIME_FOREGROUND_CHANGED);
}

/// RAII guards for the keyboard, mouse, and foreground-change hooks.
pub(super) struct HookGuards {
    keyboard: HHOOK,
    mouse: HHOOK,
    foreground: HWINEVENTHOOK,
}

impl HookGuards {
    /// Installs all hooks; uninstalls any already-installed ones on failure.
    pub(super) fn install() -> Result<Self, RuntimeError> {
        let module = unsafe { GetModuleHandleW(None) };
        let Ok(module) = module else {
            return Err(RuntimeError::HookInstall("module"));
        };
        let instance = HINSTANCE(module.0);

        let keyboard =
            unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), Some(instance), 0) };
        let Ok(keyboard) = keyboard else {
            return Err(RuntimeError::HookInstall("keyboard"));
        };
        let mouse = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), Some(instance), 0) };
        let Ok(mouse) = mouse else {
            let _ = unsafe { UnhookWindowsHookEx(keyboard) };
            return Err(RuntimeError::HookInstall("mouse"));
        };

        let foreground = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(win_event_hook),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        if foreground.0.is_null() {
            let _ = unsafe { UnhookWindowsHookEx(mouse) };
            let _ = unsafe { UnhookWindowsHookEx(keyboard) };
            return Err(RuntimeError::HookInstall("foreground"));
        }

        Ok(Self {
            keyboard,
            mouse,
            foreground,
        })
    }

    /// Replaces the hook set after Windows returns from the secure desktop.
    ///
    /// The replacement is fully installed before the previous handles are
    /// released, so a transient install failure keeps any surviving hooks.
    pub(super) fn reinstall(&mut self) -> Result<(), RuntimeError> {
        let replacement = Self::install()?;
        *self = replacement;
        Ok(())
    }
}

impl Drop for HookGuards {
    fn drop(&mut self) {
        unsafe {
            let _ = UnhookWinEvent(self.foreground);
            let _ = UnhookWindowsHookEx(self.mouse);
            let _ = UnhookWindowsHookEx(self.keyboard);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::injection::VIBEKEY_INPUT_MARKER;
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::LLKHF_INJECTED;

    #[test]
    fn only_missed_physical_events_schedule_one_reset_before_the_next_action() {
        let access = RuntimeAccess {
            slot: Mutex::new(Some(7)),
            pending_input_reset: AtomicBool::new(false),
        };
        let recover = |state: &mut i32| *state = 0;
        let advance = |state: &mut i32| {
            *state += 1;
            Some(*state)
        };

        let guard = access.slot.lock().unwrap();
        assert_eq!(access.try_with(false, recover, advance), None);
        drop(guard);
        assert_eq!(access.try_with(true, recover, advance), Some(8));

        let guard = access.slot.lock().unwrap();
        for _ in 0..2 {
            assert_eq!(access.try_with(true, recover, advance), None);
        }
        drop(guard);
        assert_eq!(access.try_with(true, recover, advance), Some(1));
        assert_eq!(access.try_with(true, recover, advance), Some(2));
    }

    #[test]
    fn only_vibekey_input_is_filtered_before_runtime_processing() {
        assert!(should_filter_input(LLKHF_INJECTED.0, VIBEKEY_INPUT_MARKER));
        assert!(!should_filter_input(LLKHF_INJECTED.0, 0));
        assert!(!should_filter_input(0, usize::MAX));
    }
}
