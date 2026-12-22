//! Process lifetime helpers: single-instance mutex and console control handler.

#[cfg(feature = "msix-distribution")]
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

use windows::Win32::{
    Foundation::CloseHandle, Foundation::ERROR_ALREADY_EXISTS, Foundation::GetLastError,
    Foundation::HANDLE, Foundation::LPARAM, Foundation::WPARAM, System::Console::CTRL_BREAK_EVENT,
    System::Console::CTRL_C_EVENT, System::Console::CTRL_CLOSE_EVENT,
    System::Console::SetConsoleCtrlHandler, System::Threading::CreateMutexW,
    UI::WindowsAndMessaging::FindWindowW, UI::WindowsAndMessaging::GetWindowThreadProcessId,
    UI::WindowsAndMessaging::PostThreadMessageW, UI::WindowsAndMessaging::WM_QUIT,
};
use windows::core::{BOOL, PCWSTR};

#[cfg(feature = "msix-distribution")]
use windows::Win32::{
    Foundation::APPMODEL_ERROR_NO_PACKAGE, Foundation::ERROR_INSUFFICIENT_BUFFER,
    Foundation::ERROR_SUCCESS, Storage::Packaging::Appx::GetPackageFamilyName,
    System::Threading::OpenProcess, System::Threading::PROCESS_QUERY_LIMITED_INFORMATION,
    System::Threading::QueryFullProcessImageNameW,
};
#[cfg(feature = "msix-distribution")]
use windows::core::PWSTR;

use crate::RuntimeError;
#[cfg(feature = "msix-distribution")]
use crate::constants::MSIX_PACKAGE_FAMILY_NAME;
use crate::constants::RUNTIME_WINDOW_CLASS;

static RUNTIME_THREAD_ID: AtomicU32 = AtomicU32::new(0);

const CONSOLE_CTRL_C: u32 = CTRL_C_EVENT;
const CONSOLE_CTRL_BREAK: u32 = CTRL_BREAK_EVENT;
const CONSOLE_CTRL_CLOSE: u32 = CTRL_CLOSE_EVENT;

/// Posts `WM_QUIT` on console close/Ctrl+C so the message loop can exit cleanly.
pub(super) struct ConsoleHandler;

impl ConsoleHandler {
    pub(super) fn install(thread_id: u32) -> Result<Self, RuntimeError> {
        RUNTIME_THREAD_ID.store(thread_id, Ordering::Release);
        if unsafe { SetConsoleCtrlHandler(Some(console_control), true) }.is_err() {
            RUNTIME_THREAD_ID.store(0, Ordering::Release);
            return Err(RuntimeError::HookInstall("console control"));
        }
        Ok(Self)
    }
}

impl Drop for ConsoleHandler {
    fn drop(&mut self) {
        let _ = unsafe { SetConsoleCtrlHandler(Some(console_control), false) };
        RUNTIME_THREAD_ID.store(0, Ordering::Release);
    }
}

unsafe extern "system" fn console_control(control: u32) -> BOOL {
    if !is_shutdown_control(control) {
        return BOOL(0);
    }
    BOOL::from(post_runtime_message(WM_QUIT))
}

const fn is_shutdown_control(control: u32) -> bool {
    matches!(
        control,
        CONSOLE_CTRL_C | CONSOLE_CTRL_BREAK | CONSOLE_CTRL_CLOSE
    )
}

/// Queues work for the resident thread without waiting for it.
pub(crate) fn post_runtime_message(message: u32) -> bool {
    let thread_id = RUNTIME_THREAD_ID.load(Ordering::Acquire);
    thread_id != 0
        && unsafe { PostThreadMessageW(thread_id, message, WPARAM(0), LPARAM(0)) }.is_ok()
}

/// Named-mutex guard that rejects a second resident-runtime process.
pub(super) struct SingleInstance(HANDLE);

impl SingleInstance {
    pub(super) fn acquire(name: &str) -> Result<Self, RuntimeError> {
        let wide_name = name.encode_utf16().chain([0]).collect::<Vec<_>>();
        let handle = unsafe { CreateMutexW(None, false, PCWSTR(wide_name.as_ptr())) };
        let Ok(handle) = handle else {
            return Err(RuntimeError::AlreadyRunning);
        };
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            let _ = unsafe { CloseHandle(handle) };
            return Err(RuntimeError::AlreadyRunning);
        }
        Ok(Self(handle))
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Classification of which distribution owns a running runtime process.
#[cfg(feature = "msix-distribution")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeOwner {
    Msix,
    LegacyStandalone,
    Unknown,
}

/// Classifies the runtime owner by process ID.
/// Returns the distribution type if identifiable.
#[cfg(feature = "msix-distribution")]
pub fn classify_runtime_from_pid(process_id: u32) -> Result<RuntimeOwner, RuntimeError> {
    let process = ProcessHandle::open(process_id)?;
    classify_runtime_owner(&process)
}

#[cfg(feature = "msix-distribution")]
fn classify_runtime_owner(process: &ProcessHandle) -> Result<RuntimeOwner, RuntimeError> {
    let package_family = process.package_family()?;
    if let Some(family) = package_family.as_deref() {
        return Ok(classify_runtime_identity(Some(family), None, Path::new("")));
    }
    let Some(local_app_data) = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from)
    else {
        return Ok(RuntimeOwner::Unknown);
    };
    let path = process.image_path()?;
    Ok(classify_runtime_identity(
        None,
        Some(&path),
        &local_app_data,
    ))
}

#[cfg(feature = "msix-distribution")]
fn classify_runtime_identity(
    package_family: Option<&str>,
    image_path: Option<&Path>,
    local_app_data: &Path,
) -> RuntimeOwner {
    match package_family {
        Some(family) if family.eq_ignore_ascii_case(MSIX_PACKAGE_FAMILY_NAME) => RuntimeOwner::Msix,
        Some(_) => RuntimeOwner::Unknown,
        None if image_path.is_some_and(|path| is_legacy_executable(path, local_app_data)) => {
            RuntimeOwner::LegacyStandalone
        }
        None => RuntimeOwner::Unknown,
    }
}

#[cfg(feature = "msix-distribution")]
fn is_legacy_executable(path: &Path, local_app_data: &Path) -> bool {
    if !path
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("vibekey-windows.exe"))
    {
        return false;
    }
    let expected = local_app_data
        .join("Programs")
        .join("VibeKey")
        .join("vibekey-windows.exe");
    if path
        .to_string_lossy()
        .eq_ignore_ascii_case(&expected.to_string_lossy())
    {
        return true;
    }
    match (std::fs::canonicalize(path), std::fs::canonicalize(expected)) {
        (Ok(actual), Ok(expected)) => actual
            .to_string_lossy()
            .eq_ignore_ascii_case(&expected.to_string_lossy()),
        _ => false,
    }
}

#[cfg(feature = "msix-distribution")]
struct ProcessHandle(HANDLE);

#[cfg(feature = "msix-distribution")]
impl ProcessHandle {
    fn open(process_id: u32) -> Result<Self, RuntimeError> {
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id) };
        handle.map(Self).map_err(|_| RuntimeError::AlreadyRunning)
    }

    fn package_family(&self) -> Result<Option<String>, RuntimeError> {
        let mut length = 0_u32;
        let first = unsafe { GetPackageFamilyName(self.0, &mut length, None) };
        if first == APPMODEL_ERROR_NO_PACKAGE {
            return Ok(None);
        }
        if first != ERROR_INSUFFICIENT_BUFFER || length == 0 {
            return Err(RuntimeError::AlreadyRunning);
        }
        let mut buffer = vec![0_u16; length as usize];
        let result =
            unsafe { GetPackageFamilyName(self.0, &mut length, Some(PWSTR(buffer.as_mut_ptr()))) };
        if result != ERROR_SUCCESS || length == 0 {
            return Err(RuntimeError::AlreadyRunning);
        }
        buffer.truncate(length.saturating_sub(1) as usize);
        String::from_utf16(&buffer)
            .map(Some)
            .map_err(|_| RuntimeError::AlreadyRunning)
    }

    fn image_path(&self) -> Result<std::path::PathBuf, RuntimeError> {
        let mut buffer = vec![0_u16; 32_768];
        let mut length = buffer.len() as u32;
        unsafe {
            QueryFullProcessImageNameW(
                self.0,
                Default::default(),
                PWSTR(buffer.as_mut_ptr()),
                &mut length,
            )
        }
        .map_err(|_| RuntimeError::AlreadyRunning)?;
        buffer.truncate(length as usize);
        Ok(std::path::PathBuf::from(
            String::from_utf16_lossy(&buffer).trim_end_matches('\0'),
        ))
    }
}

#[cfg(feature = "msix-distribution")]
impl Drop for ProcessHandle {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Returns Some(pid) if a runtime window is found, None otherwise.
pub fn find_runtime_window() -> Option<u32> {
    let hwnd = unsafe { FindWindowW(RUNTIME_WINDOW_CLASS, None) };
    let Ok(hwnd) = hwnd else {
        return None;
    };
    let mut process_id = 0_u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut process_id)) };
    if process_id == 0 {
        None
    } else {
        Some(process_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_only_shutdown_console_controls() {
        assert!(is_shutdown_control(CONSOLE_CTRL_C));
        assert!(is_shutdown_control(CONSOLE_CTRL_BREAK));
        assert!(is_shutdown_control(CONSOLE_CTRL_CLOSE));
        assert!(!is_shutdown_control(u32::MAX));
    }

    #[test]
    fn named_mutex_rejects_a_second_instance() {
        let name = format!(
            "Local\\VibeKeyRuntimeTest-{}-{}",
            unsafe { windows::Win32::System::Threading::GetCurrentProcessId() },
            line!()
        );
        let first = SingleInstance::acquire(&name).unwrap();
        assert!(matches!(
            SingleInstance::acquire(&name),
            Err(RuntimeError::AlreadyRunning)
        ));
        drop(first);
        assert!(SingleInstance::acquire(&name).is_ok());
    }

    #[cfg(feature = "msix-distribution")]
    #[test]
    fn runtime_identity_distinguishes_msix_legacy_and_unknown_processes() {
        use crate::constants::MSIX_PACKAGE_FAMILY_NAME;
        use std::path::Path;
        let local = Path::new(r"C:\Users\test\AppData\Local");
        let legacy = Path::new(r"C:\Users\test\AppData\Local\Programs\VibeKey\vibekey-windows.exe");
        assert_eq!(
            classify_runtime_identity(Some(MSIX_PACKAGE_FAMILY_NAME), None, local),
            RuntimeOwner::Msix
        );
        assert_eq!(
            classify_runtime_identity(None, Some(legacy), local),
            RuntimeOwner::LegacyStandalone
        );
        assert_eq!(
            classify_runtime_identity(Some("Other.Package_family"), Some(legacy), local),
            RuntimeOwner::Unknown
        );
        assert_eq!(
            classify_runtime_identity(None, Some(Path::new(r"C:\Temp\vibekey-windows.exe")), local),
            RuntimeOwner::Unknown
        );
    }
}
