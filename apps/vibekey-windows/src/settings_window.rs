//! Single-instance ownership and startup for the on-demand Settings window.

use std::process::ExitCode;

use windows::Win32::{
    Foundation::CloseHandle, Foundation::ERROR_ALREADY_EXISTS, Foundation::HANDLE,
    System::Threading::CreateMutexW, UI::WindowsAndMessaging::FindWindowW,
    UI::WindowsAndMessaging::IsIconic, UI::WindowsAndMessaging::IsWindowVisible,
    UI::WindowsAndMessaging::SW_RESTORE, UI::WindowsAndMessaging::SW_SHOW,
    UI::WindowsAndMessaging::SetForegroundWindow, UI::WindowsAndMessaging::ShowWindow,
};
use windows::core::{PCWSTR, w};

pub(crate) fn run(check_update: bool) -> ExitCode {
    let Some(_instance) = SettingsInstance::acquire() else {
        if check_update {
            vibekey_windows_ui::request_existing_update_check();
        }
        focus_existing_window();
        return ExitCode::SUCCESS;
    };

    vibekey_windows_ui::run_app();
    ExitCode::SUCCESS
}

struct SettingsInstance {
    handle: HANDLE,
}

impl SettingsInstance {
    fn acquire() -> Option<Self> {
        Self::acquire_named(w!("Local\\VibeKeySettingsWindow"))
    }

    fn acquire_named(name: PCWSTR) -> Option<Self> {
        // `name` is a valid null-terminated Windows string for the duration of
        // the call; successful creation transfers one owned handle to this guard.
        let handle = unsafe { CreateMutexW(None, true, name) };
        let Ok(handle) = handle else {
            return None;
        };
        if unsafe { windows::Win32::Foundation::GetLastError() } == ERROR_ALREADY_EXISTS {
            // The handle is valid even when the named mutex already existed.
            let _ = unsafe { CloseHandle(handle) };
            None
        } else {
            Some(Self { handle })
        }
    }
}

impl Drop for SettingsInstance {
    fn drop(&mut self) {
        // This guard exclusively owns the handle returned by `CreateMutexW`.
        let _ = unsafe { CloseHandle(self.handle) };
    }
}

fn focus_existing_window() {
    // The static title pointer remains valid for the call. A returned HWND can
    // become invalid concurrently; each Windows operation handles that race.
    let hwnd = unsafe { FindWindowW(None, w!("VibeKey")) };
    let Ok(hwnd) = hwnd else {
        return;
    };
    if unsafe { IsIconic(hwnd) }.as_bool() {
        let _ = unsafe { ShowWindow(hwnd, SW_RESTORE) };
    } else if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
        let _ = unsafe { ShowWindow(hwnd, SW_SHOW) };
    }
    let _ = unsafe { SetForegroundWindow(hwnd) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_instance_rejects_a_duplicate_window() {
        let name = w!("Local\\VibeKeySettingsWindowTest");
        let first = SettingsInstance::acquire_named(name).expect("first instance should acquire");
        assert!(SettingsInstance::acquire_named(name).is_none());
        drop(first);
        assert!(SettingsInstance::acquire_named(name).is_some());
    }
}
