use std::{env, path::PathBuf};

use windows::Win32::Foundation::E_ACCESSDENIED;
use windows::Win32::{
    Foundation::WIN32_ERROR, System::Registry::HKEY, System::Registry::HKEY_CURRENT_USER,
    System::Registry::KEY_QUERY_VALUE, System::Registry::KEY_SET_VALUE, System::Registry::REG_SZ,
    System::Registry::RegCloseKey, System::Registry::RegDeleteValueW,
    System::Registry::RegOpenKeyExW, System::Registry::RegQueryValueExW,
    System::Registry::RegSetValueExW,
};
use windows::core::{Error, HRESULT, PCWSTR};

use super::command::{parse_run_command, startup_command_for_path, wide_null};
use super::path::{
    expected_executable, is_allowed_install_executable, normalize_path,
    paths_equal_ordinal_ignore_case, same_executable_identity,
};
use super::{STARTUP_OPERATION, StartupChangeResult, StartupState};

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "VibeKey";
const INSTALL_REQUIRED_MESSAGE: &str = "Startup registration requires the installed VibeKey executable under %LOCALAPPDATA%\\Programs\\VibeKey";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RunClassification {
    Missing,
    OwnedCanonical,
    OwnedNonCanonical,
    Foreign,
}

pub fn startup_state() -> windows::core::Result<StartupState> {
    let _operation = STARTUP_OPERATION
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    Ok(match classify_run_value()? {
        RunClassification::Missing | RunClassification::Foreign => StartupState::Disabled,
        RunClassification::OwnedCanonical | RunClassification::OwnedNonCanonical => {
            StartupState::Enabled
        }
    })
}

pub fn request_startup_change(
    enabled: bool,
    overwrite_foreign: bool,
) -> windows::core::Result<StartupChangeResult> {
    let _operation = STARTUP_OPERATION
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let classification = classify_run_value()?;
    if enabled {
        enable_startup(classification, overwrite_foreign)
    } else {
        disable_startup(classification)
    }
}

fn enable_startup(
    classification: RunClassification,
    overwrite_foreign: bool,
) -> windows::core::Result<StartupChangeResult> {
    require_installed_executable()?;
    match classification {
        RunClassification::OwnedCanonical | RunClassification::OwnedNonCanonical => {
            Ok(StartupChangeResult::Applied(StartupState::Enabled))
        }
        RunClassification::Foreign if !overwrite_foreign => Ok(StartupChangeResult::NeedsRepair),
        RunClassification::Missing | RunClassification::Foreign => {
            let command = canonical_startup_command()?;
            write_run_value(&command)?;
            Ok(StartupChangeResult::Applied(StartupState::Enabled))
        }
    }
}

fn disable_startup(
    classification: RunClassification,
) -> windows::core::Result<StartupChangeResult> {
    match classification {
        RunClassification::Missing => Ok(StartupChangeResult::Applied(StartupState::Disabled)),
        RunClassification::OwnedCanonical | RunClassification::OwnedNonCanonical => {
            delete_run_value()?;
            Ok(StartupChangeResult::Applied(StartupState::Disabled))
        }
        RunClassification::Foreign => Ok(StartupChangeResult::Applied(StartupState::Disabled)),
    }
}

fn classify_run_value() -> windows::core::Result<RunClassification> {
    let Some(command) = read_run_command()? else {
        return Ok(RunClassification::Missing);
    };
    let Some(local_app_data) = env::var_os("LOCALAPPDATA").map(PathBuf::from) else {
        return Ok(RunClassification::Foreign);
    };
    let Some(parsed) = parse_run_command(&command) else {
        return Ok(RunClassification::Foreign);
    };
    if !is_allowed_install_executable(&parsed, &local_app_data) {
        return Ok(RunClassification::Foreign);
    }
    let Ok(current_exe) = env::current_exe() else {
        return Ok(RunClassification::Foreign);
    };
    if !is_allowed_install_executable(&current_exe, &local_app_data) {
        return Ok(RunClassification::Foreign);
    }
    if !same_executable_identity(&parsed, &current_exe) {
        return Ok(RunClassification::Foreign);
    }

    let expected = normalize_path(&expected_executable(&local_app_data))
        .unwrap_or_else(|| expected_executable(&local_app_data));
    let canonical = startup_command_for_path(&expected);
    if command.trim() == canonical {
        Ok(RunClassification::OwnedCanonical)
    } else {
        Ok(RunClassification::OwnedNonCanonical)
    }
}

fn require_installed_executable() -> windows::core::Result<(PathBuf, PathBuf)> {
    let local_app_data = env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or_else(install_required_error)?;
    let current_exe = env::current_exe().map_err(|_| install_required_error())?;
    if !is_allowed_install_executable(&current_exe, &local_app_data) {
        return Err(install_required_error());
    }
    Ok((local_app_data, current_exe))
}

fn install_required_error() -> windows::core::Error {
    windows::core::Error::new(E_ACCESSDENIED, INSTALL_REQUIRED_MESSAGE)
}

fn canonical_startup_command() -> windows::core::Result<String> {
    let (local_app_data, current_exe) = require_installed_executable()?;
    let path = normalize_path(&current_exe).ok_or_else(install_required_error)?;
    if path.to_string_lossy().starts_with(r"\\?\") {
        return Err(install_required_error());
    }
    let expected = normalize_path(&expected_executable(&local_app_data))
        .unwrap_or_else(|| expected_executable(&local_app_data));
    let write_path = if paths_equal_ordinal_ignore_case(&path, &expected) {
        expected
    } else {
        path
    };
    Ok(startup_command_for_path(&write_path))
}

fn read_run_command() -> windows::core::Result<Option<String>> {
    let mut key = HKEY::default();
    let run_key = wide_null(RUN_KEY);
    // SAFETY: `run_key` is NUL-terminated and `key` remains valid until RAII close.
    lstatus_result(unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(run_key.as_ptr()),
            None,
            KEY_QUERY_VALUE,
            &mut key,
        )
    })?;
    let _guard = RegistryKey(key);

    let value_name = wide_null(VALUE_NAME);
    let mut value_type = Default::default();
    let mut byte_count = 0_u32;
    // SAFETY: size/type probe only; no output buffer.
    let query = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(value_name.as_ptr()),
            None,
            Some(&mut value_type),
            None,
            Some(&mut byte_count),
        )
    };
    if query.0 != 0 || value_type != REG_SZ || byte_count == 0 {
        return Ok(None);
    }

    let mut bytes = vec![0_u8; byte_count as usize];
    // SAFETY: `bytes` sized from the probe; valid for this call.
    lstatus_result(unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(value_name.as_ptr()),
            None,
            Some(&mut value_type),
            Some(bytes.as_mut_ptr()),
            Some(&mut byte_count),
        )
    })?;

    let units = bytes[..byte_count as usize]
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .take_while(|unit| *unit != 0)
        .collect::<Vec<_>>();
    Ok(Some(String::from_utf16_lossy(&units)))
}

fn write_run_value(command: &str) -> windows::core::Result<()> {
    let mut key = HKEY::default();
    let run_key = wide_null(RUN_KEY);
    // SAFETY: open for set; handle closed by guard.
    lstatus_result(unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(run_key.as_ptr()),
            None,
            KEY_QUERY_VALUE | KEY_SET_VALUE,
            &mut key,
        )
    })?;
    let _guard = RegistryKey(key);

    let value_name = wide_null(VALUE_NAME);
    let command = wide_null(command);
    // SAFETY: UTF-16 units as bytes for REG_SZ; buffer lives for the call.
    let bytes = unsafe {
        std::slice::from_raw_parts(
            command.as_ptr().cast::<u8>(),
            command.len() * std::mem::size_of::<u16>(),
        )
    };
    // SAFETY: key and value name valid for RegSetValueExW.
    lstatus_result(unsafe {
        RegSetValueExW(key, PCWSTR(value_name.as_ptr()), None, REG_SZ, Some(bytes))
    })?;
    Ok(())
}

fn delete_run_value() -> windows::core::Result<()> {
    let mut key = HKEY::default();
    let run_key = wide_null(RUN_KEY);
    // SAFETY: open for delete; handle closed by guard.
    lstatus_result(unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(run_key.as_ptr()),
            None,
            KEY_QUERY_VALUE | KEY_SET_VALUE,
            &mut key,
        )
    })?;
    let _guard = RegistryKey(key);
    let value_name = wide_null(VALUE_NAME);
    // SAFETY: key and value name valid for RegDeleteValueW.
    lstatus_result(unsafe { RegDeleteValueW(key, PCWSTR(value_name.as_ptr())) })?;
    Ok(())
}

fn lstatus_result(status: WIN32_ERROR) -> windows::core::Result<()> {
    if status.0 == 0 {
        Ok(())
    } else {
        let code = HRESULT((status.0 as i32 & 0xffff) | 0x8007_0000_u32 as i32);
        Err(Error::from_hresult(code))
    }
}

struct RegistryKey(HKEY);

impl Drop for RegistryKey {
    fn drop(&mut self) {
        // SAFETY: this guard exclusively owns the opened registry handle.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn canonical_command_is_quoted_path_without_args() {
        let command = startup_command_for_path(Path::new(
            r"C:\Users\test\AppData\Local\Programs\VibeKey\vibekey-windows.exe",
        ));
        assert_eq!(
            command,
            r#""C:\Users\test\AppData\Local\Programs\VibeKey\vibekey-windows.exe""#
        );
        assert!(!command.contains("--runtime"));
    }
}
