//! Explicit interactive smoke test. Never submit a replacement to an existing editor.

use super::{KeyTransition, SendInputSink, test_state};
use crate::adapters::hook::{callbacks, injection::VIBEKEY_INPUT_MARKER, latency};
use std::{
    cell::Cell,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        UI::{
            Input::KeyboardAndMouse::{
                GetAsyncKeyState, GetFocus, SetFocus, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN,
                VK_SHIFT,
            },
            WindowsAndMessaging::{
                CallNextHookEx, CreateWindowExW, DestroyWindow, DispatchMessageW,
                GetForegroundWindow, GetWindowTextW, HHOOK, KBDLLHOOKSTRUCT, MSG, PM_REMOVE,
                PeekMessageW, SendMessageW, SetForegroundWindow, SetWindowTextW, SetWindowsHookExW,
                TranslateMessage, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_CHAR, WS_BORDER,
                WS_POPUP, WS_VISIBLE,
            },
        },
    },
    core::w,
};

const ROUNDS: usize = 256;

thread_local! {
    static TARGET: Cell<Option<HWND>> = const { Cell::new(None) };
}

fn focused(edit: HWND) -> bool {
    !edit.0.is_null() && unsafe { GetForegroundWindow() } == edit && unsafe { GetFocus() } == edit
}

// Recheck focus at dispatch too. Only our test thread arms this guard, and
// only for the duration of a synchronous synthetic replacement.
unsafe extern "system" fn guard(code: i32, key: WPARAM, data: LPARAM) -> LRESULT {
    if code >= 0 {
        // SAFETY: Windows supplies the event for the lifetime of this callback.
        let event = unsafe { &*(data.0 as *const KBDLLHOOKSTRUCT) };
        if event.dwExtraInfo == VIBEKEY_INPUT_MARKER
            && TARGET.get().is_some_and(|edit| !focused(edit))
        {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, key, data) }
}

struct Scratch(HWND);
impl Drop for Scratch {
    fn drop(&mut self) {
        // SAFETY: the test thread owns this private control.
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

struct FocusGuard(HHOOK);
impl Drop for FocusGuard {
    fn drop(&mut self) {
        TARGET.set(None);
        let _ = unsafe { UnhookWindowsHookEx(self.0) };
        *callbacks::runtime_slot()
            .lock()
            .unwrap_or_else(|err| err.into_inner()) = None;
    }
}

fn scratch_edit() -> Scratch {
    // SAFETY: EDIT is a built-in window class. No borrowed creation data.
    let edit = Scratch(
        unsafe {
            CreateWindowExW(
                Default::default(),
                w!("EDIT"),
                w!(""),
                WS_POPUP | WS_BORDER | WS_VISIBLE,
                100,
                100,
                280,
                48,
                None,
                None,
                None,
                None,
            )
        }
        .unwrap(),
    );
    let _ = unsafe { SetForegroundWindow(edit.0) };
    let _ = unsafe { SetFocus(Some(edit.0)) };
    assert!(
        focused(edit.0),
        "scratch edit did not obtain focus, no input sent"
    );
    edit
}

fn text_is(edit: HWND, expected: char) -> bool {
    let mut text = [0u16; 3];
    let count = unsafe { GetWindowTextW(edit, &mut text) };
    count == 1 && text[0] == expected as u16
}

fn await_replacement(edit: HWND) {
    let deadline = Instant::now() + Duration::from_secs(1);
    let mut message = MSG::default();
    while !text_is(edit, 'à') {
        assert!(focused(edit), "scratch edit lost focus");
        assert!(
            Instant::now() < deadline,
            "expected exactly one composed character"
        );
        if unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            // SAFETY: dispatch the message just removed from this thread's queue.
            let _ = unsafe { TranslateMessage(&message) };
            unsafe { DispatchMessageW(&message) };
        } else {
            std::thread::yield_now();
        }
    }
}

fn key_event(key: u8, transition: KeyTransition) -> bool {
    latency::measure_hook(|| {
        callbacks::with_runtime_state_result(|state| {
            state.handle_key_event(u32::from(key), transition).suppress
        })
    })
}

fn replace_once(edit: HWND) -> Duration {
    assert!(focused(edit));
    // Seed the control locally, without putting 'a' on the system input stream.
    unsafe { SetWindowTextW(edit, w!("")) }.unwrap();
    unsafe { SendMessageW(edit, WM_CHAR, Some(WPARAM(b'a' as usize)), None) };
    assert!(text_is(edit, 'a'));
    assert!(!key_event(b'A', KeyTransition::Down));
    assert!(!key_event(b'A', KeyTransition::Up));
    for modifier in [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN] {
        assert!(
            unsafe { GetAsyncKeyState(modifier.0.into()) } >= 0,
            "modifier held"
        );
    }
    assert!(focused(edit));
    TARGET.set(Some(edit));
    let start = Instant::now();
    assert!(key_event(b'F', KeyTransition::Down));
    await_replacement(edit);
    let elapsed = start.elapsed();
    TARGET.set(None);
    assert!(key_event(b'F', KeyTransition::Up));
    assert!(!key_event(b' ', KeyTransition::Down));
    assert!(!key_event(b' ', KeyTransition::Up));
    elapsed
}

#[test]
#[ignore = "requires an interactive Windows desktop and sends real input to a private EDIT window"]
fn live_win32_replacement_latency() {
    let edit = scratch_edit();
    // SAFETY: the static callback is valid until the guard uninstalls it.
    let _guard =
        FocusGuard(unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(guard), None, 0) }.unwrap());
    *callbacks::runtime_slot().lock().unwrap() = Some(test_state(SendInputSink::default()));
    let mut samples = Vec::with_capacity(ROUNDS);
    let mut csv = Vec::new();
    let (_, written) = latency::profile_to(&mut csv, || {
        for _ in 0..ROUNDS {
            samples.push(replace_once(edit.0));
        }
    });
    written.unwrap();
    latency::write_stage(&mut csv, "edit_text_observed", &mut samples, |elapsed| {
        *elapsed
    })
    .unwrap();
    let report = String::from_utf8(csv).unwrap();
    assert!(report.contains(&format!("hook_to_send_complete,{ROUNDS},")));
    println!("{report}");
}
