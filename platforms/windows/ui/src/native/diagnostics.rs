//! Native dialogs, filesystem effects, and UI publication for diagnostics.

use std::{
    cell::RefCell,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex},
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::hooks::SetState;
use vibekey_diagnostics::{
    DIAGNOSTIC_SCHEMA_VERSION, DiagnosticDomain, DiagnosticEvent, DiagnosticOperation,
    DiagnosticState, DiagnosticsRecorder, ProcessRole, ReportManifest,
};
use windows::Win32::{
    Foundation::HWND, Foundation::LPARAM, Foundation::WPARAM,
    UI::Controls::Dialogs::GetSaveFileNameW, UI::Controls::Dialogs::OFN_EXPLORER,
    UI::Controls::Dialogs::OFN_HIDEREADONLY, UI::Controls::Dialogs::OFN_NOCHANGEDIR,
    UI::Controls::Dialogs::OFN_OVERWRITEPROMPT, UI::Controls::Dialogs::OFN_PATHMUSTEXIST,
    UI::Controls::Dialogs::OPENFILENAMEW, UI::Shell::ShellExecuteW,
    UI::WindowsAndMessaging::FindWindowW, UI::WindowsAndMessaging::PostMessageW,
    UI::WindowsAndMessaging::SW_SHOWNORMAL,
};
use windows::core::{PCWSTR, PWSTR, w};

use crate::state::{CompatibilityViewState, DiagnosticsActionState};

pub(super) const DIAGNOSTICS_ACTION_MESSAGE: u32 = 0x8000 + 11;
static PENDING: Mutex<Option<DiagnosticsActionState>> = Mutex::new(None);
static PENDING_COMPATIBILITY: Mutex<Option<CompatibilityViewState>> = Mutex::new(None);
static RECORDER: LazyLock<Mutex<DiagnosticsRecorder>> =
    LazyLock::new(|| Mutex::new(DiagnosticsRecorder::disabled()));

thread_local! {
    static UPDATER: RefCell<Option<SetState<DiagnosticsActionState>>> = const { RefCell::new(None) };
    static COMPATIBILITY_UPDATER: RefCell<Option<SetState<CompatibilityViewState>>> = const { RefCell::new(None) };
}

/// Registers the UI-thread updater that receives compatibility snapshots.
pub(crate) fn register_compatibility_updater(updater: SetState<CompatibilityViewState>) {
    COMPATIBILITY_UPDATER.with(|slot| *slot.borrow_mut() = Some(updater));
}

/// Reads the latest runtime snapshot without probing the foreground application.
pub(crate) fn refresh_compatibility() {
    thread::spawn(|| {
        let state = match vibekey_windows_runtime::find_runtime_window()
            .ok_or(())
            .and_then(|_| vibekey_windows_runtime::read_runtime_snapshot().map_err(|_| ()))
        {
            Ok(runtime) => CompatibilityViewState {
                checked: true,
                runtime_available: true,
                snapshot: runtime.compatibility,
            },
            Err(_) => CompatibilityViewState {
                checked: true,
                ..CompatibilityViewState::default()
            },
        };
        if let Ok(mut pending) = PENDING_COMPATIBILITY.lock() {
            *pending = Some(state);
        }
        notify_main_window();
    });
}

pub(crate) fn register_diagnostics_action_updater(updater: SetState<DiagnosticsActionState>) {
    UPDATER.with(|slot| *slot.borrow_mut() = Some(updater));
}

pub(super) fn initialize(enabled: bool) {
    replace_recorder(enabled);
    record(DiagnosticEvent::new(
        DiagnosticDomain::Process,
        DiagnosticOperation::Start,
        DiagnosticState::Started,
    ));
}

pub(super) fn shutdown() {
    record(DiagnosticEvent::new(
        DiagnosticDomain::Process,
        DiagnosticOperation::Stop,
        DiagnosticState::Succeeded,
    ));
    replace_recorder(false);
}

pub(super) fn update_consent(enabled: bool) {
    let current = RECORDER.lock().is_ok_and(|recorder| recorder.is_enabled());
    if current != enabled {
        replace_recorder(enabled);
    }
}

pub(super) fn record(event: DiagnosticEvent) {
    let recorder = RECORDER
        .lock()
        .map(|recorder| recorder.clone())
        .unwrap_or_default();
    recorder.record(event);
}

fn replace_recorder(enabled: bool) {
    let recorder = vibekey_windows_runtime::diagnostics_recorder(enabled, ProcessRole::Settings);
    if let Ok(mut active) = RECORDER.lock() {
        *active = recorder;
    }
}

pub(crate) fn open_diagnostics_folder() {
    let path = vibekey_windows_runtime::diagnostics_path();
    if std::fs::create_dir_all(&path).is_err() || !open_path(&path) {
        record(DiagnosticEvent::new(
            DiagnosticDomain::Diagnostics,
            DiagnosticOperation::OpenStorage,
            DiagnosticState::Failed,
        ));
    }
}

pub(crate) fn clear_diagnostic_data() {
    thread::spawn(|| {
        let state = match vibekey_diagnostics::clear(&vibekey_windows_runtime::diagnostics_path()) {
            Ok(()) => DiagnosticsActionState::DataCleared,
            Err(_) => {
                record(DiagnosticEvent::new(
                    DiagnosticDomain::Diagnostics,
                    DiagnosticOperation::ClearData,
                    DiagnosticState::Failed,
                ));
                DiagnosticsActionState::Error
            }
        };
        publish(state);
    });
}

pub(crate) fn generate_diagnostic_report() {
    let Some(destination) = choose_report_destination() else {
        return;
    };
    thread::spawn(move || {
        let manifest = ReportManifest {
            app_version: vibekey_windows_runtime::application_version()
                .unwrap_or("unknown")
                .to_owned(),
            os_version: "Windows".to_owned(),
            distribution: distribution().to_owned(),
            created_at_unix: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            diagnostic_schema_version: DIAGNOSTIC_SCHEMA_VERSION,
            privacy: "typed-operational-events-v2-only",
        };
        let state = match vibekey_diagnostics::create_report(
            &vibekey_windows_runtime::diagnostics_path(),
            &destination,
            &manifest,
        ) {
            Ok(0) => DiagnosticsActionState::ReportCreatedEmpty,
            Ok(_) => DiagnosticsActionState::ReportCreated,
            Err(_) => {
                record(DiagnosticEvent::new(
                    DiagnosticDomain::Diagnostics,
                    DiagnosticOperation::GenerateReport,
                    DiagnosticState::Failed,
                ));
                DiagnosticsActionState::Error
            }
        };
        publish(state);
    });
}

pub(super) fn apply_pending() {
    apply_pending_action();
    apply_pending_compatibility();
}

fn apply_pending_action() {
    let state = PENDING.lock().ok().and_then(|mut pending| pending.take());
    let Some(state) = state else { return };
    UPDATER.with(|slot| {
        if let Some(updater) = slot.borrow().as_ref() {
            updater.call(state);
        }
    });
}

fn apply_pending_compatibility() {
    let state = PENDING_COMPATIBILITY
        .lock()
        .ok()
        .and_then(|mut pending| pending.take());
    let Some(state) = state else { return };
    COMPATIBILITY_UPDATER.with(|slot| {
        if let Some(updater) = slot.borrow().as_ref() {
            updater.call(state);
        }
    });
}

fn publish(state: DiagnosticsActionState) {
    if let Ok(mut pending) = PENDING.lock() {
        *pending = Some(state);
    }
    notify_main_window();
}

fn notify_main_window() {
    if let Some(hwnd) = main_window_handle() {
        let _ =
            unsafe { PostMessageW(Some(hwnd), DIAGNOSTICS_ACTION_MESSAGE, WPARAM(0), LPARAM(0)) };
    }
}

fn choose_report_destination() -> Option<PathBuf> {
    let mut file = [0_u16; 32_768];
    let default_name = "vibekey-diagnostic-report.zip\0"
        .encode_utf16()
        .collect::<Vec<_>>();
    file[..default_name.len()].copy_from_slice(&default_name);
    let filter = "ZIP archive (*.zip)\0*.zip\0\0"
        .encode_utf16()
        .collect::<Vec<_>>();
    let extension = "zip\0".encode_utf16().collect::<Vec<_>>();
    let mut dialog = OPENFILENAMEW {
        lStructSize: u32::try_from(std::mem::size_of::<OPENFILENAMEW>()).ok()?,
        hwndOwner: main_window_handle().unwrap_or_default(),
        lpstrFilter: PCWSTR(filter.as_ptr()),
        nFilterIndex: 1,
        lpstrFile: PWSTR(file.as_mut_ptr()),
        nMaxFile: u32::try_from(file.len()).ok()?,
        lpstrDefExt: PCWSTR(extension.as_ptr()),
        Flags: OFN_EXPLORER
            | OFN_PATHMUSTEXIST
            | OFN_NOCHANGEDIR
            | OFN_HIDEREADONLY
            | OFN_OVERWRITEPROMPT,
        ..OPENFILENAMEW::default()
    };
    if !unsafe { GetSaveFileNameW(&mut dialog) }.as_bool() {
        return None;
    }
    let length = file
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(file.len());
    Some(Path::new(&String::from_utf16_lossy(&file[..length])).to_path_buf())
}

fn open_path(path: &Path) -> bool {
    let wide = path
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect::<Vec<_>>();
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    result.0 as isize > 32
}

fn main_window_handle() -> Option<HWND> {
    let hwnd = unsafe { FindWindowW(None, w!("VibeKey")) };
    hwnd.ok()
}

#[cfg(feature = "standalone-distribution")]
const fn distribution() -> &'static str {
    "standalone"
}

#[cfg(feature = "msix-distribution")]
const fn distribution() -> &'static str {
    "msix"
}
