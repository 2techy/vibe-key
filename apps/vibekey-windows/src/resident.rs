//! Assembly and process bootstrap for the resident typing runtime.

use std::process::{Command, ExitCode};

use vibekey_settings::load_or_default_settings_snapshot;
use vibekey_windows_runtime::{RuntimeConfig, RuntimeError, TypingRuntime, notify_already_running};
use windows::Win32::{
    UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, UI::HiDpi::SetProcessDpiAwarenessContext,
};

pub(crate) fn run() -> ExitCode {
    configure_dpi_awareness();

    let snapshot = load_or_default_settings_snapshot();
    let config = RuntimeConfig::try_from(&snapshot.settings).unwrap_or_else(|error| {
        eprintln!("VibeKey runtime config fallback: {error}");
        RuntimeConfig::default()
    });

    match TypingRuntime::run(config, snapshot.clone()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(RuntimeError::AlreadyRunning) => {
            notify_already_running(snapshot.settings.appearance.app_language);
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("VibeKey runtime failed: {error}");
            ExitCode::FAILURE
        }
    }
}

pub(crate) fn spawn() {
    let Ok(path) = std::env::current_exe() else {
        return;
    };
    if let Err(error) = Command::new(path).arg("--runtime").spawn() {
        eprintln!("Failed to start VibeKey runtime: {error}");
    }
}

fn configure_dpi_awareness() {
    // The runtime does not initialize WinUI, so it must opt into the same DPI
    // contract before creating any tray or hook-owned native windows.
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}
