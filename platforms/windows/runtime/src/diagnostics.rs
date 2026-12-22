//! Windows ownership for diagnostics storage and recorder initialization.

use std::path::PathBuf;

use vibekey_diagnostics::{DiagnosticEnvironment, DiagnosticsRecorder, ProcessRole};
use windows::Wdk::System::SystemServices::RtlGetVersion;
use windows::Win32::{
    System::Registry::HKEY_LOCAL_MACHINE, System::Registry::RRF_RT_REG_DWORD,
    System::Registry::RRF_RT_REG_SZ, System::Registry::RegGetValueW,
    System::SystemInformation::OSVERSIONINFOW,
};
use windows::core::PCWSTR;

const WINDOWS_CURRENT_VERSION_KEY: &str = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
const WINDOWS_DISPLAY_VERSION: &str = "DisplayVersion";
const WINDOWS_CURRENT_BUILD: &str = "CurrentBuildNumber";
const WINDOWS_UPDATE_BUILD_REVISION: &str = "UBR";

/// Returns the product-local directory used for diagnostic files.
pub fn diagnostics_path() -> PathBuf {
    vibekey_settings::settings_path().parent().map_or_else(
        || PathBuf::from("diagnostics"),
        |path| path.join("diagnostics"),
    )
}

/// Creates a process-scoped recorder when the user has opted into diagnostics.
pub fn diagnostics_recorder(enabled: bool, process_role: ProcessRole) -> DiagnosticsRecorder {
    if !enabled {
        return DiagnosticsRecorder::disabled();
    }
    DiagnosticsRecorder::start(
        diagnostics_path(),
        crate::application_version().unwrap_or("unknown"),
        process_role,
        diagnostic_environment(),
    )
    .unwrap_or_else(|error| {
        eprintln!("Failed to start VibeKey diagnostics: {error}");
        DiagnosticsRecorder::disabled()
    })
}

fn diagnostic_environment() -> DiagnosticEnvironment {
    let kernel = kernel_version();
    let release = windows_release(&kernel);
    DiagnosticEnvironment {
        os_name: if kernel.build >= 22_000 {
            "Windows 11"
        } else {
            "Windows 10"
        }
        .to_owned(),
        os_version: release,
        arch: process_architecture().to_owned(),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct KernelVersion {
    major: u32,
    minor: u32,
    build: u32,
}

fn kernel_version() -> KernelVersion {
    let mut version = OSVERSIONINFOW {
        dwOSVersionInfoSize: std::mem::size_of::<OSVERSIONINFOW>() as u32,
        ..OSVERSIONINFOW::default()
    };
    let status = unsafe { RtlGetVersion(&mut version) };
    if status.is_err() {
        return KernelVersion::default();
    }
    KernelVersion {
        major: version.dwMajorVersion,
        minor: version.dwMinorVersion,
        build: version.dwBuildNumber,
    }
}

fn windows_release(kernel: &KernelVersion) -> String {
    format_release(
        registry_string(WINDOWS_DISPLAY_VERSION),
        registry_string(WINDOWS_CURRENT_BUILD)
            .or_else(|| (kernel.build != 0).then(|| kernel.build.to_string())),
        registry_dword(WINDOWS_UPDATE_BUILD_REVISION),
        kernel,
    )
}

fn format_release(
    display_version: Option<String>,
    build: Option<String>,
    revision: Option<u32>,
    kernel: &KernelVersion,
) -> String {
    match (display_version, build) {
        (Some(display), Some(build)) => match revision {
            Some(revision) => format!("{display} (build {build}.{revision})"),
            None => format!("{display} (build {build})"),
        },
        (None, Some(build)) if kernel.major != 0 => {
            format!(
                "{}.{}.{} (build {build})",
                kernel.major, kernel.minor, kernel.build
            )
        }
        _ if kernel.major != 0 => format!("{}.{}.{}", kernel.major, kernel.minor, kernel.build),
        _ => "unknown".to_owned(),
    }
}

fn registry_string(value_name: &str) -> Option<String> {
    let key = wide_null(WINDOWS_CURRENT_VERSION_KEY);
    let value = wide_null(value_name);
    let mut buffer = [0_u16; 256];
    let mut byte_count = std::mem::size_of_val(&buffer) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(key.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut byte_count),
        )
    };
    if status.0 != 0 {
        return None;
    }
    let length = usize::try_from(byte_count)
        .ok()?
        .checked_div(std::mem::size_of::<u16>())?;
    String::from_utf16(&buffer[..length.min(buffer.len())])
        .ok()
        .map(|value| value.trim_end_matches('\0').to_owned())
        .filter(|value| !value.is_empty())
}

fn registry_dword(value_name: &str) -> Option<u32> {
    let key = wide_null(WINDOWS_CURRENT_VERSION_KEY);
    let value = wide_null(value_name);
    let mut data = 0_u32;
    let mut byte_count = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(key.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut data).cast()),
            Some(&mut byte_count),
        )
    };
    (status.0 == 0 && byte_count == std::mem::size_of::<u32>() as u32).then_some(data)
}

fn wide_null(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}

const fn process_architecture() -> &'static str {
    #[cfg(target_arch = "x86_64")]
    {
        "x64"
    }
    #[cfg(target_arch = "aarch64")]
    {
        "arm64"
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    {
        "unknown"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostic_environment_uses_privacy_safe_platform_values() {
        let environment = diagnostic_environment();
        assert!(matches!(
            environment.os_name.as_str(),
            "Windows 10" | "Windows 11"
        ));
        assert!(!environment.os_version.is_empty());
        assert!(matches!(
            environment.arch.as_str(),
            "x64" | "arm64" | "unknown"
        ));
    }

    #[test]
    fn formats_release_build_and_revision() {
        let kernel = KernelVersion {
            major: 10,
            minor: 0,
            build: 26_200,
        };
        assert_eq!(
            format_release(
                Some("25H2".into()),
                Some("26200".into()),
                Some(8894),
                &kernel,
            ),
            "25H2 (build 26200.8894)"
        );
    }
}
