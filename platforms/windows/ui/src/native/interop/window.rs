//! WinUI window setup and subclass lifetime on the owning dispatcher.

use windows::Win32::{
    Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
    UI::WindowsAndMessaging::{
        GWL_STYLE, GetWindowLongPtrW, ICON_BIG, ICON_SMALL, IMAGE_ICON, LoadImageW,
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SendMessageW,
        SetWindowLongPtrW, SetWindowPos, WM_NCDESTROY, WM_SETICON, WS_MAXIMIZEBOX, WS_THICKFRAME,
    },
};
use windows::core::PCWSTR;

const APP_ICON_RESOURCE_ID: usize = 1;
const SETTINGS_SUBCLASS_ID: usize = 1;

pub(crate) fn polish_main_window(window: reactor::WindowHandle<'_>) {
    let hwnd = HWND(window.as_raw());
    make_fixed_size(hwnd);
    set_window_icons(hwnd);
    install_settings_reload_handler(hwnd);
}

fn make_fixed_size(hwnd: HWND) {
    // SAFETY: Reactor lends the live HWND on its owner thread. Read and update
    // the style here so a worker cannot overwrite a concurrent visibility change.
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) };
    let fixed_style = style & !(WS_MAXIMIZEBOX.0 as isize) & !(WS_THICKFRAME.0 as isize);
    if style == fixed_style {
        return;
    }
    // SAFETY: GWL_STYLE changes only frame flags on the same live window.
    if unsafe { SetWindowLongPtrW(hwnd, GWL_STYLE, fixed_style) } == 0 {
        eprintln!("Failed to set Settings window style");
        return;
    }
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED | SWP_NOACTIVATE;
    // SAFETY: Recalculate the frame without moving or activating this window.
    if let Err(error) = unsafe { SetWindowPos(hwnd, None, 0, 0, 0, 0, flags) } {
        eprintln!("Failed to refresh Settings window frame: {error}");
    }
}

fn set_window_icons(hwnd: HWND) {
    // SAFETY: A null name selects this executable, which owns the icon resource.
    let module = match unsafe { GetModuleHandleW(None) } {
        Ok(module) => module,
        Err(error) => {
            eprintln!("Failed to locate Settings icon module: {error}");
            return;
        }
    };
    let resource = PCWSTR(APP_ICON_RESOURCE_ID as *const u16);
    for (kind, size) in [(ICON_SMALL, 32), (ICON_BIG, 256)] {
        // SAFETY: The resource is an integer ID in the current module.
        let icon = unsafe {
            LoadImageW(
                Some(HINSTANCE(module.0)),
                resource,
                IMAGE_ICON,
                size,
                size,
                Default::default(),
            )
        };
        match icon {
            Ok(icon) => {
                // SAFETY: The Settings window and its icons share the UI process lifetime.
                unsafe {
                    SendMessageW(
                        hwnd,
                        WM_SETICON,
                        Some(WPARAM(kind as usize)),
                        Some(LPARAM(icon.0 as isize)),
                    );
                }
            }
            Err(error) => eprintln!("Failed to load {size}px Settings icon: {error}"),
        }
    }
}

fn install_settings_reload_handler(hwnd: HWND) {
    // SAFETY: Called on the HWND owner thread. The callback is static and
    // stores no borrowed data. DefSubclassProc preserves WinUI's handler chain.
    if !unsafe { SetWindowSubclass(hwnd, Some(settings_window_proc), SETTINGS_SUBCLASS_ID, 0) }
        .as_bool()
    {
        eprintln!("Failed to install Settings window message handler");
        return;
    }
    super::post_initial_messages(hwnd);
}

unsafe extern "system" fn settings_window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass_id: usize,
    _data: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        // SAFETY: The system supplies the window and ID of this registration.
        let _ = unsafe { RemoveWindowSubclass(hwnd, Some(settings_window_proc), subclass_id) };
    } else if super::dispatch_settings_message(message, wparam, lparam) {
        return LRESULT(0);
    }
    // SAFETY: Forward the unmodified message while inside its subclass callback.
    unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
}
