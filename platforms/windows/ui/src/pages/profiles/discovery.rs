//! Win32 discovery of running executables and file open dialog.

use windows::Win32::{
    Foundation::CloseHandle, Foundation::HWND, Foundation::LPARAM, System::Threading::OpenProcess,
    System::Threading::PROCESS_QUERY_LIMITED_INFORMATION,
    System::Threading::QueryFullProcessImageNameW, UI::Controls::Dialogs::GetOpenFileNameW,
    UI::Controls::Dialogs::OFN_EXPLORER, UI::Controls::Dialogs::OFN_FILEMUSTEXIST,
    UI::Controls::Dialogs::OFN_HIDEREADONLY, UI::Controls::Dialogs::OFN_NOCHANGEDIR,
    UI::Controls::Dialogs::OFN_PATHMUSTEXIST, UI::Controls::Dialogs::OPENFILENAMEW,
    UI::WindowsAndMessaging::EnumWindows, UI::WindowsAndMessaging::GetWindowThreadProcessId,
    UI::WindowsAndMessaging::IsWindowVisible,
};
use windows::core::{PCWSTR, PWSTR};

/// Represents an active desktop application found by enumerating top-level windows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RunningApp {
    pub(crate) executable: String,
    pub(crate) path: String,
}

/// Enumerate visible top-level windows to find unique running application executables.
pub(crate) fn running_executables() -> Vec<RunningApp> {
    let mut apps = Vec::<RunningApp>::new();
    let current = std::env::current_exe().ok().and_then(|path| {
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
    });

    unsafe extern "system" fn collect(hwnd: HWND, data: LPARAM) -> windows::core::BOOL {
        if !unsafe { IsWindowVisible(hwnd).as_bool() } {
            return windows::core::BOOL(1);
        }
        // SAFETY: EnumWindows invokes this callback synchronously on the calling
        // thread. `data` points to the stack-owned `apps` vector in
        // `running_executables`, which remains alive until enumeration returns.
        let apps = unsafe { &mut *(data.0 as *mut Vec<RunningApp>) };
        let mut process_id = 0_u32;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut process_id));
        }
        if process_id == 0 {
            return windows::core::BOOL(1);
        }
        let Ok(process) =
            (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id) })
        else {
            return windows::core::BOOL(1);
        };
        let mut path = [0_u16; 1024];
        let mut length = path.len() as u32;
        let ok = unsafe {
            QueryFullProcessImageNameW(
                process,
                Default::default(),
                PWSTR(path.as_mut_ptr()),
                &mut length,
            )
        }
        .is_ok();
        if ok {
            let path = String::from_utf16_lossy(&path[..length as usize]).to_owned();
            if let Some(name) = std::path::Path::new(&path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                && !apps
                    .iter()
                    .any(|item| item.executable.eq_ignore_ascii_case(&name))
            {
                apps.push(RunningApp {
                    executable: name,
                    path,
                });
            }
        }
        let _ = unsafe { CloseHandle(process) };
        windows::core::BOOL(1)
    }

    let _ = unsafe {
        EnumWindows(
            Some(collect),
            LPARAM((&mut apps as *mut Vec<RunningApp>) as isize),
        )
    };

    if let Some(current) = current {
        apps.retain(|app| !app.executable.eq_ignore_ascii_case(&current));
    }
    apps.sort_unstable_by_key(|app| app.executable.to_ascii_lowercase());
    apps
}

/// Prompt the user to browse for an executable (`.exe`) via native File Explorer.
pub(crate) fn browse_executable() -> Option<(String, String)> {
    let mut file = [0_u16; 1024];
    let filter = "Executables (*.exe)\0*.exe\0All files (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect::<Vec<_>>();
    let mut dialog = OPENFILENAMEW {
        lStructSize: u32::try_from(std::mem::size_of::<OPENFILENAMEW>()).ok()?,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(file.as_mut_ptr()),
        nMaxFile: u32::try_from(file.len()).ok()?,
        Flags: OFN_EXPLORER
            | OFN_FILEMUSTEXIST
            | OFN_PATHMUSTEXIST
            | OFN_HIDEREADONLY
            | OFN_NOCHANGEDIR,
        ..OPENFILENAMEW::default()
    };
    // SAFETY: The dialog receives valid NUL-terminated filter text and a
    // writable file buffer that remains alive until the synchronous call ends.
    if !unsafe { GetOpenFileNameW(&mut dialog) }.as_bool() {
        return None;
    }
    let length = file.iter().position(|unit| *unit == 0)?;
    let path = std::path::PathBuf::from(String::from_utf16_lossy(&file[..length]));
    let executable = path.file_name()?.to_string_lossy().into_owned();
    Some((executable, path.to_string_lossy().into_owned()))
}
