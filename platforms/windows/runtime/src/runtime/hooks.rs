//! Low-level keyboard/mouse/foreground hooks and runtime-state accessors.

use std::{
    path::Path,
    sync::{
        Mutex, TryLockError,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
};

use windows::Win32::{
    Foundation::CloseHandle, Foundation::HINSTANCE, Foundation::HWND, Foundation::LPARAM,
    Foundation::LRESULT, Foundation::WPARAM, System::LibraryLoader::GetModuleHandleW,
    System::SystemInformation::IMAGE_FILE_MACHINE_AMD64,
    System::SystemInformation::IMAGE_FILE_MACHINE_ARM64,
    System::SystemInformation::IMAGE_FILE_MACHINE_UNKNOWN, System::Threading::IsWow64Process2,
    System::Threading::OpenProcess, System::Threading::PROCESS_QUERY_LIMITED_INFORMATION,
    System::Threading::QueryFullProcessImageNameW, UI::Accessibility::HWINEVENTHOOK,
    UI::Accessibility::SetWinEventHook, UI::Accessibility::UnhookWinEvent,
    UI::WindowsAndMessaging::CallNextHookEx, UI::WindowsAndMessaging::EVENT_SYSTEM_FOREGROUND,
    UI::WindowsAndMessaging::GetClassNameW, UI::WindowsAndMessaging::GetWindowThreadProcessId,
    UI::WindowsAndMessaging::HHOOK, UI::WindowsAndMessaging::KBDLLHOOKSTRUCT,
    UI::WindowsAndMessaging::PostThreadMessageW, UI::WindowsAndMessaging::SetWindowsHookExW,
    UI::WindowsAndMessaging::UnhookWindowsHookEx, UI::WindowsAndMessaging::WH_KEYBOARD_LL,
    UI::WindowsAndMessaging::WH_MOUSE_LL, UI::WindowsAndMessaging::WINEVENT_OUTOFCONTEXT,
    UI::WindowsAndMessaging::WM_KEYDOWN, UI::WindowsAndMessaging::WM_KEYUP,
    UI::WindowsAndMessaging::WM_LBUTTONDOWN, UI::WindowsAndMessaging::WM_MBUTTONDOWN,
    UI::WindowsAndMessaging::WM_MOUSEHWHEEL, UI::WindowsAndMessaging::WM_MOUSEWHEEL,
    UI::WindowsAndMessaging::WM_RBUTTONDOWN, UI::WindowsAndMessaging::WM_SYSKEYDOWN,
    UI::WindowsAndMessaging::WM_SYSKEYUP, UI::WindowsAndMessaging::WM_XBUTTONDOWN,
};
use windows::core::PWSTR;

use crate::{
    RuntimeError,
    hotkey::HotkeyAction,
    injection::{OutputProfile, should_filter_input},
    keyboard::{KeyTransition, KeyboardState},
};
use vibekey_diagnostics::{
    CompatibilityContext, DiagnosticInputMethod, DiagnosticInputMode, DiagnosticOutputProfile,
    ProcessArchitecture,
};
use vibekey_input::ContextInvalidation;

use super::{RUNTIME_OPEN_SETTINGS, RUNTIME_SWITCH_INPUT_MODE, state::RuntimeState};

pub(super) static RUNTIME_THREAD_ID: AtomicU32 = AtomicU32::new(0);
static RUNTIME_STATE: RuntimeAccess<RuntimeState> = RuntimeAccess {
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

/// UTF-16 form of `Chrome_WidgetWin_`; matched without allocating a `String`.
const CHROME_CLASS_PREFIX: &[u16] = &[
    b'C' as u16,
    b'h' as u16,
    b'r' as u16,
    b'o' as u16,
    b'm' as u16,
    b'e' as u16,
    b'_' as u16,
    b'W' as u16,
    b'i' as u16,
    b'd' as u16,
    b'g' as u16,
    b'e' as u16,
    b't' as u16,
    b'W' as u16,
    b'i' as u16,
    b'n' as u16,
    b'_' as u16,
];

pub(super) fn runtime_slot() -> &'static Mutex<Option<RuntimeState>> {
    &RUNTIME_STATE.slot
}

/// Runs `action` if the runtime lock is free; otherwise returns `T::default()`.
pub(super) fn with_runtime_state_result<T: Default>(
    action: impl FnOnce(&mut RuntimeState) -> T,
) -> T {
    RUNTIME_STATE.try_with(false, recover_input_context, action)
}

fn with_hook_state<T: Default>(action: impl FnOnce(&mut RuntimeState) -> T) -> T {
    RUNTIME_STATE.try_with(true, recover_input_context, action)
}

fn recover_input_context(state: &mut RuntimeState) {
    state.recover_after_lost_event(KeyboardState::snapshot());
}

/// Like [`with_runtime_state_result`], discarding any return value.
pub(super) fn with_runtime_state(action: impl FnOnce(&mut RuntimeState)) {
    with_runtime_state_result(action);
}

fn post_hotkey_action(action: HotkeyAction) {
    let message = match action {
        HotkeyAction::SwitchInputMode => RUNTIME_SWITCH_INPUT_MODE,
        HotkeyAction::OpenSettings => RUNTIME_OPEN_SETTINGS,
        HotkeyAction::RestoreRaw => return,
    };
    post_runtime_message(message);
}

/// Posts a control message to the runtime thread when it is available.
pub(super) fn post_runtime_message(message: u32) {
    let thread_id = RUNTIME_THREAD_ID.load(Ordering::Acquire);
    if thread_id == 0 {
        return;
    }
    // The hook never waits for runtime side effects; a failed post safely leaves
    // the current mode unchanged.
    let _ = unsafe { PostThreadMessageW(thread_id, message, WPARAM(0), LPARAM(0)) };
}

/// Aggregate foreground window inspection result collected in a single pass.
#[derive(Clone, Debug)]
pub(super) struct ForegroundInspection {
    pub(super) executable: Option<String>,
    pub(super) output_profile: OutputProfile,
    pub(super) compatibility: CompatibilityContext,
}

/// Inspects the foreground window in a single pass, collecting profile and privacy-safe metadata.
pub(super) fn inspect_foreground_window(
    hwnd: HWND,
    input_mode: DiagnosticInputMode,
    input_method: DiagnosticInputMethod,
    include_identity: bool,
) -> ForegroundInspection {
    let (executable, architecture, emulated) = process_compatibility(hwnd, include_identity);
    let (window_class, output_profile) =
        class_and_profile(hwnd, include_identity, executable.as_deref());
    let compatibility = CompatibilityContext {
        executable_name: if include_identity {
            executable.clone()
        } else {
            None
        },
        window_class: if include_identity { window_class } else { None },
        process_architecture: if include_identity {
            architecture
        } else {
            ProcessArchitecture::Unknown
        },
        emulated: if include_identity { emulated } else { false },
        input_mode,
        input_method,
        output_profile: match output_profile {
            OutputProfile::Default => DiagnosticOutputProfile::Default,
            OutputProfile::Chromium => DiagnosticOutputProfile::Chromium,
        },
    };
    ForegroundInspection {
        executable,
        output_profile,
        compatibility,
    }
}

fn class_and_profile(
    hwnd: HWND,
    include_identity: bool,
    executable: Option<&str>,
) -> (Option<String>, OutputProfile) {
    if hwnd.0.is_null() {
        return (None, OutputProfile::Default);
    }
    let mut class = [0_u16; 64];
    let len = unsafe { GetClassNameW(hwnd, &mut class) };
    if len <= 0 {
        return (None, OutputProfile::Default);
    }
    let class = &class[..len as usize];
    (
        include_identity.then(|| String::from_utf16_lossy(class)),
        profile_for_identity(class, executable),
    )
}

fn process_compatibility(
    hwnd: HWND,
    include_identity: bool,
) -> (Option<String>, ProcessArchitecture, bool) {
    if hwnd.0.is_null() {
        return (None, ProcessArchitecture::Unknown, false);
    }
    let mut process_id = 0_u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut process_id)) };
    if process_id == 0 {
        return (None, ProcessArchitecture::Unknown, false);
    }
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id) };
    let Ok(process) = process else {
        return (None, ProcessArchitecture::Unknown, false);
    };
    let mut path = [0_u16; 1024];
    let mut length = path.len() as u32;
    let executable_name = unsafe {
        QueryFullProcessImageNameW(
            process,
            Default::default(),
            PWSTR(path.as_mut_ptr()),
            &mut length,
        )
    }
    .is_ok()
    .then(|| String::from_utf16_lossy(&path[..length as usize]))
    .and_then(|path| executable_basename(&path));
    if !include_identity {
        let _ = unsafe { CloseHandle(process) };
        return (executable_name, ProcessArchitecture::Unknown, false);
    }
    let mut process_machine = IMAGE_FILE_MACHINE_UNKNOWN;
    let mut native_machine = IMAGE_FILE_MACHINE_UNKNOWN;
    let architecture_known = unsafe {
        IsWow64Process2(process, &mut process_machine, Some(&mut native_machine)).is_ok()
    };
    let _ = unsafe { CloseHandle(process) };
    if !architecture_known {
        return (executable_name, ProcessArchitecture::Unknown, false);
    }
    let emulated = process_machine != IMAGE_FILE_MACHINE_UNKNOWN;
    let machine = if emulated {
        process_machine
    } else {
        native_machine
    };
    let architecture = match machine {
        IMAGE_FILE_MACHINE_AMD64 => ProcessArchitecture::X64,
        IMAGE_FILE_MACHINE_ARM64 => ProcessArchitecture::Arm64,
        _ => ProcessArchitecture::Unknown,
    };
    (executable_name, architecture, emulated)
}

fn executable_basename(path: &str) -> Option<String> {
    Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
}

// VS Code shares Chrome's top-level class but its editor does not need the
// omnibox workaround. Keep the prefix for unknown hosts and failed lookups.
fn profile_for_identity(class: &[u16], executable: Option<&str>) -> OutputProfile {
    if !class.starts_with(CHROME_CLASS_PREFIX)
        || executable.is_some_and(|name| name.eq_ignore_ascii_case("Code.exe"))
    {
        OutputProfile::Default
    } else {
        OutputProfile::Chromium
    }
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
            crate::latency::measure_hook(|| {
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
    hwnd: HWND,
    _object_id: i32,
    _child_id: i32,
    _event_thread: u32,
    _event_time: u32,
) {
    let _ = hwnd;
    post_runtime_message(super::RUNTIME_FOREGROUND_CHANGED);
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
    use super::*;
    use crate::injection::should_filter_input;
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
        assert!(should_filter_input(
            LLKHF_INJECTED.0,
            crate::injection::VIBEKEY_INPUT_MARKER
        ));
        assert!(!should_filter_input(LLKHF_INJECTED.0, 0));
        assert!(!should_filter_input(0, usize::MAX));
    }

    #[test]
    fn only_verified_editors_skip_the_chromium_autocomplete_prefix() {
        use OutputProfile::{Chromium, Default};
        let class: Vec<u16> = "Chrome_WidgetWin_1".encode_utf16().collect();
        for (name, expected) in [
            (Some("Code.exe"), Default),
            (Some("CODE.EXE"), Default),
            (Some("Code - Insiders.exe"), Chromium),
            (Some("chrome.exe"), Chromium),
            (Some("msedge.exe"), Chromium),
            (Some("unknown.exe"), Chromium),
            (None, Chromium),
        ] {
            assert_eq!(profile_for_identity(&class, name), expected, "{name:?}");
        }
        let native: Vec<u16> = "Notepad".encode_utf16().collect();
        assert_eq!(profile_for_identity(&native, None), Default);
    }

    #[test]
    fn executable_metadata_discards_the_full_path() {
        assert_eq!(
            executable_basename(r"C:\Program Files\Editor\Code.exe"),
            Some("Code.exe".to_owned())
        );
    }
}
