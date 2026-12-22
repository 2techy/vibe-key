use std::path::{Path, PathBuf};

use windows::Win32::UI::Shell::CommandLineToArgvW;
use windows::Win32::{Foundation::HLOCAL, Foundation::LocalFree};
use windows::core::{PCWSTR, PWSTR};

pub(crate) const EXPECTED_EXE_NAME: &str = "vibekey-windows.exe";

pub(crate) fn startup_command_for_path(path: &Path) -> String {
    format!("\"{}\"", path.display())
}

pub(crate) fn parse_run_command(command: &str) -> Option<PathBuf> {
    let wide = wide_null(command.trim());
    let mut argc = 0_i32;
    // SAFETY: `wide` is NUL-terminated and lives for the duration of the call.
    // `CommandLineToArgvW` returns a LocalAlloc'd argv block that we free below.
    let argv = unsafe { CommandLineToArgvW(PCWSTR(wide.as_ptr()), &mut argc) };
    if argv.is_null() || argc <= 0 {
        return None;
    }
    struct ArgvGuard(*mut PWSTR);
    impl Drop for ArgvGuard {
        fn drop(&mut self) {
            // SAFETY: owns the pointer returned by CommandLineToArgvW.
            unsafe {
                let _ = LocalFree(Some(HLOCAL(self.0.cast())));
            }
        }
    }
    let _guard = ArgvGuard(argv);
    if argc != 1 {
        return None;
    }
    // SAFETY: argc == 1 and argv points to a valid LocalAlloc'd PWSTR array.
    let first = unsafe { *argv };
    if first.is_null() {
        return None;
    }
    // SAFETY: first is a NUL-terminated wide string from CommandLineToArgvW.
    let path = unsafe { first.to_string().ok()? };
    if path.is_empty() {
        return None;
    }
    Some(PathBuf::from(path))
}

pub(crate) fn wide_null(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cases_startup_command_quotes_app_path_and_parse_run_command_accepts_quoted_path_only() {
        startup_command_quotes_app_path();
        parse_run_command_accepts_quoted_path_only();
    }

    fn startup_command_quotes_app_path() {
        let command = startup_command_for_path(Path::new(
            "C:\\Users\\test\\AppData\\Local\\Programs\\VibeKey\\vibekey-windows.exe",
        ));
        assert_eq!(
            command,
            "\"C:\\Users\\test\\AppData\\Local\\Programs\\VibeKey\\vibekey-windows.exe\""
        );
    }

    fn parse_run_command_accepts_quoted_path_only() {
        let path = parse_run_command(
            "\"C:\\Users\\test\\AppData\\Local\\Programs\\VibeKey\\vibekey-windows.exe\"",
        )
        .expect("quoted path should parse");
        assert_eq!(
            path,
            PathBuf::from(
                "C:\\Users\\test\\AppData\\Local\\Programs\\VibeKey\\vibekey-windows.exe"
            )
        );
    }

    #[test]
    fn cases_parse_run_command_rejects_extra_args_and_parse_run_command_accepts_unquoted_path_without_spaces()
     {
        parse_run_command_rejects_extra_args();
        parse_run_command_accepts_unquoted_path_without_spaces();
    }

    fn parse_run_command_rejects_extra_args() {
        assert!(parse_run_command(
            "\"C:\\Users\\test\\AppData\\Local\\Programs\\VibeKey\\vibekey-windows.exe\" --runtime"
        )
        .is_none());
        assert!(parse_run_command(
            "\"C:\\Users\\test\\AppData\\Local\\Programs\\VibeKey\\vibekey-windows.exe\" --settings"
        )
        .is_none());
    }

    fn parse_run_command_accepts_unquoted_path_without_spaces() {
        let path = parse_run_command(
            "C:\\Users\\test\\AppData\\Local\\Programs\\VibeKey\\vibekey-windows.exe",
        )
        .expect("unquoted path should parse");
        assert_eq!(
            path,
            PathBuf::from(
                "C:\\Users\\test\\AppData\\Local\\Programs\\VibeKey\\vibekey-windows.exe"
            )
        );
    }
}
