//! Foreground application identity and output profile selection.

use std::path::Path;

use vibekey_diagnostics::{
    CompatibilityContext, DiagnosticInputMethod, DiagnosticInputMode, DiagnosticOutputProfile,
    ProcessArchitecture,
};
use windows::Win32::{
    Foundation::{CloseHandle, HANDLE, HWND},
    System::SystemInformation::{
        IMAGE_FILE_MACHINE_AMD64, IMAGE_FILE_MACHINE_ARM64, IMAGE_FILE_MACHINE_UNKNOWN,
    },
    System::Threading::{
        IsWow64Process2, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    },
    UI::WindowsAndMessaging::{GetClassNameW, GetWindowThreadProcessId},
};
use windows::core::PWSTR;

use super::injection::OutputProfile;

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
        process_architecture: architecture,
        emulated,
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
    let (architecture, emulated) = if include_identity {
        process_architecture(process)
    } else {
        (ProcessArchitecture::Unknown, false)
    };
    let _ = unsafe { CloseHandle(process) };
    (executable_name, architecture, emulated)
}

fn process_architecture(process: HANDLE) -> (ProcessArchitecture, bool) {
    let mut process_machine = IMAGE_FILE_MACHINE_UNKNOWN;
    let mut native_machine = IMAGE_FILE_MACHINE_UNKNOWN;
    if unsafe { IsWow64Process2(process, &mut process_machine, Some(&mut native_machine)) }.is_err()
    {
        return (ProcessArchitecture::Unknown, false);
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
    (architecture, emulated)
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

#[cfg(test)]
mod tests {
    use super::*;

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
