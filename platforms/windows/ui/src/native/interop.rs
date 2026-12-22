//! Win32 effects for window messages, startup, transfer, URLs, and updates.

use std::{
    cell::RefCell,
    fs,
    path::{Path, PathBuf},
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};
#[cfg(feature = "standalone-distribution")]
use std::{process::Command, time::Duration};

use crate::hooks::{SetState, Updater};
use vibekey_diagnostics::{
    DiagnosticDomain, DiagnosticEvent, DiagnosticOperation, DiagnosticState,
};
use vibekey_settings::{
    TextExpansionConflictPolicy, TextExpansionEntry, TextExpansionImportFormat,
    TextExpansionImportPreview, export_text_expansions_yaml, parse_text_expansion_import,
    prepare_text_expansion_import,
};
#[cfg(test)]
use vibekey_updater::UpdateSnapshot;
use vibekey_updater::{OperationToken, UpdateCoordinator, UpdateTrigger};
#[cfg(feature = "standalone-distribution")]
use vibekey_updater::{UpdateInstaller, UpdateOperation, VerifiedArtifact};
#[cfg(feature = "standalone-distribution")]
use vibekey_windows_runtime::constants::{RUNTIME_MUTEX_NAME, RUNTIME_WINDOW_CLASS};
use vibekey_windows_runtime::{StartupChangeResult, StartupState};
#[cfg(feature = "standalone-distribution")]
use vibekey_windows_runtime::{UpdateInfo, verify_installer_file};
use windows::Win32::{
    Foundation::HWND,
    Foundation::LPARAM,
    Foundation::WPARAM,
    UI::Controls::Dialogs::GetOpenFileNameW,
    UI::Controls::Dialogs::GetSaveFileNameW,
    UI::Controls::Dialogs::OFN_EXPLORER,
    UI::Controls::Dialogs::OFN_FILEMUSTEXIST,
    UI::Controls::Dialogs::OFN_HIDEREADONLY,
    UI::Controls::Dialogs::OFN_NOCHANGEDIR,
    UI::Controls::Dialogs::OFN_OVERWRITEPROMPT,
    UI::Controls::Dialogs::OFN_PATHMUSTEXIST,
    UI::Controls::Dialogs::OPENFILENAMEW,
    UI::Shell::ShellExecuteW,
    UI::WindowsAndMessaging::{FindWindowW, PostMessageW, SW_SHOWNORMAL},
};
use windows::core::{PCWSTR, PWSTR, w};

use super::settings_sync::{Request, submit};
#[allow(unused_imports)]
#[cfg(feature = "standalone-distribution")]
use crate::native::update::RuntimeShutdownError;
use crate::pages::AppPage;
use crate::settings_edit::{SettingsUpdate, SettingsView};
use crate::state::{TextExpansionTransferState, UpdateViewState};

mod window;

pub(crate) use window::polish_main_window;

const SETTINGS_APPLY_SNAPSHOT: u32 = 0x8000 + 3;
const SETTINGS_UPDATE_STATE: u32 = 0x8000 + 4;
#[cfg(feature = "standalone-distribution")]
const RUNTIME_QUIT_FOR_UPDATE: u32 = 0x8000 + 5;
const SETTINGS_START_UPDATE_CHECK: u32 = 0x8000 + 6;

/// Wait for the runtime process to release its mutex.
/// Returns true if mutex disappears within timeout, false otherwise.
#[cfg(feature = "standalone-distribution")]
fn wait_for_runtime_exit(timeout: Duration) -> bool {
    use std::time::Instant;
    use windows::Win32::{
        Foundation::CloseHandle, Foundation::ERROR_ALREADY_EXISTS, Foundation::GetLastError,
        System::Threading::CreateMutexW,
    };

    let mutex_name = format!("{}\0", RUNTIME_MUTEX_NAME)
        .encode_utf16()
        .collect::<Vec<_>>();
    let start = Instant::now();

    loop {
        let handle = unsafe { CreateMutexW(None, false, PCWSTR(mutex_name.as_ptr())) };
        if let Ok(handle) = handle {
            let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
            let _ = unsafe { CloseHandle(handle) };
            if !already_exists {
                return true;
            }
        }
        if start.elapsed() >= timeout {
            return false;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

/// Find and verify the runtime process to ensure it's safe to terminate.
#[cfg(feature = "standalone-distribution")]
fn find_and_verify_runtime_process()
-> Result<::windows::Win32::Foundation::HANDLE, RuntimeShutdownError> {
    use windows::Win32::{
        Foundation::CloseHandle, Foundation::MAX_PATH, System::Threading::GetCurrentProcessId,
        System::Threading::OpenProcess, System::Threading::PROCESS_QUERY_LIMITED_INFORMATION,
        System::Threading::PROCESS_TERMINATE, System::Threading::QueryFullProcessImageNameW,
        UI::WindowsAndMessaging::GetWindowThreadProcessId,
    };

    let hwnd = unsafe { FindWindowW(RUNTIME_WINDOW_CLASS, None) };

    let Ok(hwnd) = hwnd else {
        return Err(RuntimeShutdownError::RuntimeWindowNotFound);
    };

    let mut process_id = 0_u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut process_id));
    }
    if process_id == 0 {
        return Err(RuntimeShutdownError::ProcessIdUnavailable);
    }

    if process_id == unsafe { GetCurrentProcessId() } {
        return Err(RuntimeShutdownError::UnexpectedExecutable);
    }

    let handle = unsafe {
        OpenProcess(
            PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
            false,
            process_id,
        )
    };
    let Ok(handle) = handle else {
        return Err(RuntimeShutdownError::OpenProcessFailed);
    };

    let mut len = MAX_PATH;
    let mut buf = vec![0_u16; len as usize];
    let res = unsafe {
        QueryFullProcessImageNameW(
            handle,
            Default::default(),
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
    };

    if res.is_err() {
        let _ = unsafe { CloseHandle(handle) };
        return Err(RuntimeShutdownError::ProcessPathUnavailable);
    }

    let path_str = String::from_utf16_lossy(&buf[..len as usize]).to_lowercase();
    let is_expected_exe =
        path_str.ends_with("vibekey-windows.exe") || path_str.ends_with("vibekey.exe");

    if !is_expected_exe {
        let _ = unsafe { CloseHandle(handle) };
        return Err(RuntimeShutdownError::UnexpectedExecutable);
    }

    Ok(handle)
}

/// Force-terminate the runtime process if graceful shutdown failed.
#[cfg(feature = "standalone-distribution")]
fn force_terminate_verified_runtime() -> Result<(), RuntimeShutdownError> {
    use windows::Win32::{Foundation::CloseHandle, System::Threading::TerminateProcess};

    let handle = find_and_verify_runtime_process()?;
    let terminate_res = unsafe { TerminateProcess(handle, 1) };
    let _ = unsafe { CloseHandle(handle) };

    if terminate_res.is_err() {
        return Err(RuntimeShutdownError::TerminateFailed);
    }

    if !wait_for_runtime_exit(Duration::from_secs(5)) {
        return Err(RuntimeShutdownError::ExitTimeout);
    }
    Ok(())
}
const SETTINGS_STARTUP_STATE: u32 = 0x8000 + 7;
const SETTINGS_TEXT_EXPANSION_TRANSFER: u32 = 0x8000 + 8;
const SETTINGS_STARTUP_REPAIR: u32 = 0x8000 + 9;

static UPDATE_COORDINATOR: OnceLock<Mutex<UpdateCoordinator>> = OnceLock::new();
static LAST_SUCCESSFUL_CHECK: OnceLock<Mutex<u64>> = OnceLock::new();
static UPDATE_STATUS_VISIBLE: AtomicBool = AtomicBool::new(false);
static PENDING_SETTINGS_UPDATE: Mutex<Option<SettingsUpdate>> = Mutex::new(None);
static PENDING_UPDATE_STATE: Mutex<Option<UpdateViewState>> = Mutex::new(None);
static PENDING_STARTUP_STATE: Mutex<Option<StartupState>> = Mutex::new(None);
static PENDING_STARTUP_REPAIR: Mutex<Option<bool>> = Mutex::new(None);
static PENDING_TEXT_EXPANSION_TRANSFER: Mutex<Option<TextExpansionTransferState>> =
    Mutex::new(None);

thread_local! {
    static SETTINGS_UPDATER: RefCell<Option<Updater<SettingsView>>> = const { RefCell::new(None) };
    static UPDATE_STATE_UPDATER: RefCell<Option<SetState<UpdateViewState>>> = const { RefCell::new(None) };
    static PAGE_NAVIGATOR: RefCell<Option<SetState<AppPage>>> = const { RefCell::new(None) };
    static STARTUP_STATE_UPDATER: RefCell<Option<SetState<StartupState>>> = const { RefCell::new(None) };
    static STARTUP_REPAIR_UPDATER: RefCell<Option<SetState<bool>>> = const { RefCell::new(None) };
    static TEXT_EXPANSION_TRANSFER_UPDATER: RefCell<Option<SetState<TextExpansionTransferState>>> = const { RefCell::new(None) };
}

pub(crate) fn register_settings_updater(updater: Updater<SettingsView>) {
    SETTINGS_UPDATER.with(|slot| *slot.borrow_mut() = Some(updater));
}

#[allow(dead_code)]
pub(crate) fn register_update_state_updater(updater: SetState<UpdateViewState>) {
    UPDATE_STATE_UPDATER.with(|slot| *slot.borrow_mut() = Some(updater));
}

pub(crate) fn register_page_navigator(navigator: SetState<AppPage>) {
    PAGE_NAVIGATOR.with(|slot| *slot.borrow_mut() = Some(navigator));
}

pub(crate) fn register_startup_state_updater(updater: SetState<StartupState>) {
    STARTUP_STATE_UPDATER.with(|slot| *slot.borrow_mut() = Some(updater));
}

pub(crate) fn register_startup_repair_updater(updater: SetState<bool>) {
    STARTUP_REPAIR_UPDATER.with(|slot| *slot.borrow_mut() = Some(updater));
}

pub(crate) fn register_text_expansion_transfer_updater(
    updater: SetState<TextExpansionTransferState>,
) {
    TEXT_EXPANSION_TRANSFER_UPDATER.with(|slot| *slot.borrow_mut() = Some(updater));
}

pub(crate) fn start_text_expansion_import(existing: Vec<TextExpansionEntry>) {
    let Some(path) = choose_text_expansion_file(false) else {
        return;
    };
    thread::spawn(move || {
        let format = if path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("txt"))
        {
            TextExpansionImportFormat::LegacyText
        } else {
            TextExpansionImportFormat::NativeYaml
        };
        let state = fs::read(path)
            .ok()
            .and_then(|bytes| parse_text_expansion_import(&bytes, format).ok())
            .map(|parsed| {
                TextExpansionTransferState::ImportReady(prepare_text_expansion_import(
                    &existing, parsed,
                ))
            })
            .unwrap_or(TextExpansionTransferState::Error);
        if state == TextExpansionTransferState::Error {
            record_text_expansion_transfer_failure();
        }
        publish_text_expansion_transfer(state);
    });
}

pub(crate) fn start_text_expansion_export(entries: Vec<TextExpansionEntry>) {
    let Some(path) = choose_text_expansion_file(true) else {
        return;
    };
    thread::spawn(move || {
        let state = export_text_expansions_yaml(&entries)
            .ok()
            .and_then(|yaml| fs::write(path, yaml).ok())
            .map(|()| TextExpansionTransferState::Exported)
            .unwrap_or(TextExpansionTransferState::Error);
        if state == TextExpansionTransferState::Error {
            record_text_expansion_transfer_failure();
        }
        publish_text_expansion_transfer(state);
    });
}

fn record_text_expansion_transfer_failure() {
    super::diagnostics::record(DiagnosticEvent::new(
        DiagnosticDomain::TextExpansion,
        DiagnosticOperation::Transfer,
        DiagnosticState::Failed,
    ));
}

pub(crate) fn commit_text_expansion_import(
    preview: TextExpansionImportPreview,
    policy: TextExpansionConflictPolicy,
) {
    if !submit(Request::Import(preview, policy)) {
        publish_text_expansion_transfer(TextExpansionTransferState::Error);
    }
}

fn choose_text_expansion_file(save: bool) -> Option<PathBuf> {
    let mut file = [0_u16; 32_768];
    if save {
        let default_name = "vibekey-text-expansions.yaml\0"
            .encode_utf16()
            .collect::<Vec<_>>();
        file[..default_name.len()].copy_from_slice(&default_name);
    }
    let filter_text = if save {
        "VibeKey YAML (*.yaml;*.yml)\0*.yaml;*.yml\0\0"
    } else {
        "VibeKey YAML (*.yaml;*.yml)\0*.yaml;*.yml\0Legacy text (*.txt)\0*.txt\0All files (*.*)\0*.*\0\0"
    };
    let filter = filter_text.encode_utf16().collect::<Vec<_>>();
    let default_extension = "yaml\0".encode_utf16().collect::<Vec<_>>();
    let mut dialog = OPENFILENAMEW {
        lStructSize: u32::try_from(std::mem::size_of::<OPENFILENAMEW>()).ok()?,
        hwndOwner: main_window_handle().unwrap_or_default(),
        lpstrFilter: PCWSTR(filter.as_ptr()),
        nFilterIndex: 1,
        lpstrFile: PWSTR(file.as_mut_ptr()),
        nMaxFile: u32::try_from(file.len()).ok()?,
        lpstrDefExt: PCWSTR(default_extension.as_ptr()),
        Flags: OFN_EXPLORER | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY,
        ..OPENFILENAMEW::default()
    };
    if save {
        dialog.Flags |= OFN_OVERWRITEPROMPT;
    } else {
        dialog.Flags |= OFN_FILEMUSTEXIST;
    }
    let selected = if save {
        unsafe { GetSaveFileNameW(&mut dialog) }
    } else {
        unsafe { GetOpenFileNameW(&mut dialog) }
    };
    if !selected.as_bool() {
        return None;
    }
    let length = file
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(file.len());
    Some(Path::new(&String::from_utf16_lossy(&file[..length])).to_path_buf())
}

pub(super) fn publish_text_expansion_transfer(state: TextExpansionTransferState) {
    if let Ok(mut pending) = PENDING_TEXT_EXPANSION_TRANSFER.lock() {
        *pending = Some(state);
    }
    if let Some(hwnd) = main_window_handle() {
        let _ = unsafe {
            PostMessageW(
                Some(hwnd),
                SETTINGS_TEXT_EXPANSION_TRANSFER,
                WPARAM(0),
                LPARAM(0),
            )
        };
    }
}

pub(crate) fn refresh_startup_state() {
    thread::spawn(|| match vibekey_windows_runtime::startup_state() {
        Ok(state) => publish_startup_state(state),
        Err(error) => {
            eprintln!("Failed to query startup registration: {error}");
            super::diagnostics::record(DiagnosticEvent::new(
                DiagnosticDomain::Startup,
                DiagnosticOperation::Register,
                DiagnosticState::Failed,
            ));
            publish_startup_state(StartupState::Unknown);
        }
    });
}

pub(crate) fn request_startup_change(enabled: bool) {
    request_startup_change_with_overwrite(enabled, false);
}

pub(crate) fn confirm_startup_repair() {
    publish_startup_repair(false);
    request_startup_change_with_overwrite(true, true);
}

pub(crate) fn cancel_startup_repair() {
    publish_startup_repair(false);
    refresh_startup_state();
}

fn request_startup_change_with_overwrite(enabled: bool, overwrite_foreign: bool) {
    // Store startup registration may prompt for consent. Keep it off the persistence queue.
    thread::spawn(move || {
        match vibekey_windows_runtime::request_startup_change(enabled, overwrite_foreign) {
            Ok(StartupChangeResult::Applied(state)) => {
                if !submit(Request::StartupApplied(state)) {
                    publish_startup_state(state);
                }
            }
            Ok(StartupChangeResult::NeedsRepair) => {
                refresh_startup_state();
                publish_startup_repair(true);
            }
            Err(error) => {
                eprintln!("Failed to update startup registration: {error}");
                super::diagnostics::record(DiagnosticEvent::new(
                    DiagnosticDomain::Startup,
                    DiagnosticOperation::Register,
                    DiagnosticState::Failed,
                ));
                refresh_startup_state();
            }
        }
    });
}

pub(crate) fn request_existing_update_check() {
    if let Some(hwnd) = main_window_handle() {
        let _ = unsafe {
            PostMessageW(
                Some(hwnd),
                SETTINGS_START_UPDATE_CHECK,
                WPARAM(0),
                LPARAM(0),
            )
        };
    }
}

fn coordinator() -> &'static Mutex<UpdateCoordinator> {
    UPDATE_COORDINATOR.get_or_init(|| {
        let snapshot = vibekey_windows_runtime::cached_state().snapshot;
        Mutex::new(UpdateCoordinator::from_snapshot(snapshot))
    })
}

fn last_successful_check() -> &'static Mutex<u64> {
    LAST_SUCCESSFUL_CHECK.get_or_init(|| {
        Mutex::new(vibekey_windows_runtime::cached_state().last_successful_check_unix)
    })
}

pub(crate) fn update_view_state() -> UpdateViewState {
    let snapshot = coordinator()
        .lock()
        .map(|state| state.snapshot())
        .unwrap_or_default();
    let timestamp = last_successful_check().lock().map_or(0, |value| *value);
    UpdateViewState {
        snapshot,
        last_successful_check_unix: (timestamp > 0).then_some(timestamp),
        status_visible: UPDATE_STATUS_VISIBLE.load(Ordering::Relaxed),
    }
}

fn mutate_update<R>(change: impl FnOnce(&mut UpdateCoordinator) -> R) -> Option<R> {
    let (result, snapshot) = {
        let mut coordinator = coordinator().lock().ok()?;
        let result = change(&mut coordinator);
        (result, coordinator.snapshot())
    };
    publish_update_state(UpdateViewState {
        snapshot,
        last_successful_check_unix: last_successful_check()
            .lock()
            .ok()
            .and_then(|value| (*value > 0).then_some(*value)),
        status_visible: UPDATE_STATUS_VISIBLE.load(Ordering::Relaxed),
    });
    Some(result)
}

fn begin_check(trigger: UpdateTrigger) -> Option<OperationToken> {
    UPDATE_STATUS_VISIBLE.store(true, Ordering::Relaxed);
    let token = mutate_update(|coordinator| coordinator.begin_check(trigger))?.ok()?;
    super::diagnostics::record(DiagnosticEvent::new(
        DiagnosticDomain::Update,
        DiagnosticOperation::Check,
        DiagnosticState::Started,
    ));
    Some(token)
}

fn adopt_check(token: OperationToken, report: vibekey_windows_runtime::CheckReport) {
    record_update_outcome(report.status.as_ref());
    if let Ok(mut timestamp) = last_successful_check().lock() {
        *timestamp = report.state.last_successful_check_unix;
    }
    let _ = mutate_update(|coordinator| coordinator.adopt_snapshot(token, report.snapshot));
}

fn record_update_outcome(status: Option<&vibekey_windows_runtime::CheckStatus>) {
    let event = match status {
        Some(vibekey_windows_runtime::CheckStatus::UpToDate) => DiagnosticEvent::new(
            DiagnosticDomain::Update,
            DiagnosticOperation::Check,
            DiagnosticState::UpToDate,
        ),
        Some(vibekey_windows_runtime::CheckStatus::Available { .. }) => DiagnosticEvent::new(
            DiagnosticDomain::Update,
            DiagnosticOperation::Check,
            DiagnosticState::Available,
        ),
        Some(vibekey_windows_runtime::CheckStatus::Error { .. }) => DiagnosticEvent::new(
            DiagnosticDomain::Update,
            DiagnosticOperation::Check,
            DiagnosticState::Failed,
        ),
        Some(vibekey_windows_runtime::CheckStatus::Unavailable) | None => return,
    };
    super::diagnostics::record(event);
}

pub(crate) fn check_updates() {
    let trigger = UpdateTrigger::Manual;
    let Some(token) = begin_check(trigger) else {
        return;
    };
    vibekey_windows_runtime::check_updates(trigger, move |report| adopt_check(token, report));
}

#[cfg(feature = "standalone-distribution")]
static READY_INSTALLER: Mutex<Option<VerifiedArtifact<(UpdateInfo, PathBuf)>>> = Mutex::new(None);
#[cfg(feature = "standalone-distribution")]
static ACTIVE_INSTALL: Mutex<Option<OperationToken>> = Mutex::new(None);

#[cfg(feature = "standalone-distribution")]
pub(crate) fn run_update_action() {
    let ready = READY_INSTALLER
        .lock()
        .ok()
        .and_then(|cached| cached.clone());
    if let Some(artifact) = ready {
        if let Err(error) = UpdateInstaller::install(&StandaloneInstaller, artifact) {
            eprintln!("Could not start update installation: {error}");
        }
        return;
    }
    if let Some(update) = vibekey_windows_runtime::verified_update() {
        download_update(update);
        return;
    }

    let trigger = UpdateTrigger::Manual;
    let Some(token) = begin_check(trigger) else {
        return;
    };
    vibekey_windows_runtime::check_updates(trigger, move |report| {
        let available = matches!(
            report.status,
            Some(vibekey_windows_runtime::CheckStatus::Available { .. })
        );
        adopt_check(token, report);
        if available && let Some(update) = vibekey_windows_runtime::verified_update() {
            download_update(update);
        }
    });
}

#[cfg(feature = "standalone-distribution")]
fn download_update(update: UpdateInfo) {
    let version = update.manifest.version.to_string();
    let Some(token) = mutate_update(|coordinator| coordinator.begin_download(version.clone()))
        .and_then(Result::ok)
    else {
        return;
    };
    super::diagnostics::record(DiagnosticEvent::new(
        DiagnosticDomain::Update,
        DiagnosticOperation::Download,
        DiagnosticState::Started,
    ));
    thread::spawn(move || {
        let mut last_percent = 0_u8;
        let result = vibekey_windows_runtime::download_update(&update, move |percent| {
            if percent != last_percent {
                last_percent = percent;
                let _ = mutate_update(|coordinator| coordinator.report_download(token, percent));
            }
        });
        match result {
            Ok(artifact) => {
                if let Ok(mut ready) = READY_INSTALLER.lock() {
                    *ready = Some(artifact);
                }
                let _ = mutate_update(|coordinator| coordinator.finish_download(token));
                super::diagnostics::record(DiagnosticEvent::new(
                    DiagnosticDomain::Update,
                    DiagnosticOperation::Download,
                    DiagnosticState::ReadyToInstall,
                ));
            }
            Err(error) => {
                fail_update_operation(token, error.to_string(), DiagnosticOperation::Download)
            }
        }
    });
}

#[cfg(feature = "standalone-distribution")]
fn fail_update_operation(
    token: OperationToken,
    error: impl Into<String>,
    operation: DiagnosticOperation,
) {
    let message = error.into();
    eprintln!("Update operation failed: {message}");
    super::diagnostics::record(DiagnosticEvent::new(
        DiagnosticDomain::Update,
        operation,
        DiagnosticState::Failed,
    ));
    let _ = mutate_update(|coordinator| coordinator.fail_operation(token, message));
}

#[cfg(feature = "standalone-distribution")]
fn launch_installer(
    token: OperationToken,
    installer: PathBuf,
    expected: &vibekey_updater::TargetManifest,
) -> Result<(), String> {
    verify_installer_file(&installer, expected).map_err(|e| e.to_string())?;

    let _ = mutate_update(|coordinator| {
        coordinator.set_install_operation(token, UpdateOperation::LaunchingInstaller)
    });
    Command::new(installer)
        .args(["/NORESTART", "/CLOSEAPPLICATIONS", "/RESTARTVIBEKEY"])
        .spawn()
        .map_err(|e| e.to_string())?;

    if let Some(hwnd) = main_window_handle() {
        let _ = unsafe {
            PostMessageW(
                Some(hwnd),
                windows::Win32::UI::WindowsAndMessaging::WM_CLOSE,
                WPARAM(0),
                LPARAM(0),
            )
        };
    }
    Ok(())
}

#[cfg(feature = "standalone-distribution")]
struct StandaloneInstaller;

#[cfg(feature = "standalone-distribution")]
impl UpdateInstaller<(UpdateInfo, PathBuf)> for StandaloneInstaller {
    type Error = String;

    fn install(
        &self,
        artifact: VerifiedArtifact<(UpdateInfo, PathBuf)>,
    ) -> Result<(), Self::Error> {
        begin_install_workflow(artifact)
    }
}

#[cfg(feature = "standalone-distribution")]
fn begin_install_workflow(artifact: VerifiedArtifact<(UpdateInfo, PathBuf)>) -> Result<(), String> {
    let (update, installer) = artifact.into_inner();
    let token = mutate_update(UpdateCoordinator::begin_install)
        .ok_or_else(|| "update coordinator unavailable".to_owned())?
        .map_err(|error| error.to_string())?;
    if let Ok(mut active) = ACTIVE_INSTALL.lock() {
        *active = Some(token);
    }
    if let Err(error) = verify_installer_file(&installer, &update.target) {
        fail_update_operation(
            token,
            error.to_string(),
            DiagnosticOperation::LaunchInstaller,
        );
        return Err(error.to_string());
    }

    thread::spawn(move || {
        let runtime = unsafe { FindWindowW(RUNTIME_WINDOW_CLASS, None) };
        if let Ok(runtime) = runtime {
            let _ = unsafe {
                PostMessageW(Some(runtime), RUNTIME_QUIT_FOR_UPDATE, WPARAM(0), LPARAM(0))
            };
        }

        if wait_for_runtime_exit(Duration::from_secs(8)) {
            if let Err(error) = launch_installer(token, installer, &update.target) {
                fail_update_operation(token, error, DiagnosticOperation::LaunchInstaller);
            }
        } else {
            let _ = mutate_update(|coordinator| {
                coordinator.set_install_operation(token, UpdateOperation::ConfirmForceExit)
            });
        }
    });
    Ok(())
}

#[cfg(feature = "standalone-distribution")]
pub(crate) fn force_exit_and_install() {
    let pending = READY_INSTALLER.lock().ok().and_then(|guard| guard.clone());
    let token = ACTIVE_INSTALL.lock().ok().and_then(|guard| *guard);
    let (Some(artifact), Some(token)) = (pending, token) else {
        eprintln!("Downloaded installer is unavailable");
        return;
    };
    let (update, installer) = artifact.into_inner();

    let _ = mutate_update(|coordinator| {
        coordinator.set_install_operation(token, UpdateOperation::WaitingForRuntime)
    });
    thread::spawn(move || {
        if let Err(error) = force_terminate_verified_runtime() {
            fail_update_operation(
                token,
                format!("Could not close the runtime: {error:?}"),
                DiagnosticOperation::LaunchInstaller,
            );
            return;
        }
        if let Err(error) = launch_installer(token, installer, &update.target) {
            fail_update_operation(token, error, DiagnosticOperation::LaunchInstaller);
        }
    });
}

#[cfg(feature = "standalone-distribution")]
pub(crate) fn cancel_force_exit() {
    let token = ACTIVE_INSTALL
        .lock()
        .ok()
        .and_then(|mut active| active.take());
    if let Some(token) = token {
        let _ = mutate_update(|coordinator| coordinator.cancel_install(token));
    }
}

pub(super) fn publish_startup_state(state: StartupState) {
    if let Ok(mut pending) = PENDING_STARTUP_STATE.lock() {
        *pending = Some(state);
    }
    if let Some(hwnd) = main_window_handle() {
        let _ = unsafe { PostMessageW(Some(hwnd), SETTINGS_STARTUP_STATE, WPARAM(0), LPARAM(0)) };
    }
}

fn publish_startup_repair(open: bool) {
    if let Ok(mut pending) = PENDING_STARTUP_REPAIR.lock() {
        *pending = Some(open);
    }
    if let Some(hwnd) = main_window_handle() {
        let _ = unsafe { PostMessageW(Some(hwnd), SETTINGS_STARTUP_REPAIR, WPARAM(0), LPARAM(0)) };
    }
}

fn publish_update_state(state: UpdateViewState) {
    if let Ok(mut pending) = PENDING_UPDATE_STATE.lock() {
        *pending = Some(state);
    }
    if let Some(hwnd) = main_window_handle() {
        let _ = unsafe { PostMessageW(Some(hwnd), SETTINGS_UPDATE_STATE, WPARAM(0), LPARAM(0)) };
    }
}

fn main_window_handle() -> Option<HWND> {
    let hwnd = unsafe { FindWindowW(None, w!("VibeKey")) };
    hwnd.ok()
}

pub(crate) fn open_url(url: &str) {
    let wide_url = url.encode_utf16().chain([0]).collect::<Vec<_>>();

    unsafe {
        let result = ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide_url.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        );

        if result.0 as isize <= 32 {
            eprintln!("Failed to open URL: {url}");
        }
    }
}

fn post_initial_messages(hwnd: HWND) {
    if PENDING_SETTINGS_UPDATE
        .lock()
        .is_ok_and(|pending| pending.is_some())
    {
        post_settings_update(hwnd);
    }
    if PENDING_UPDATE_STATE
        .lock()
        .is_ok_and(|pending| pending.is_some())
    {
        let _ = unsafe { PostMessageW(Some(hwnd), SETTINGS_UPDATE_STATE, WPARAM(0), LPARAM(0)) };
    }
    if PENDING_STARTUP_STATE
        .lock()
        .is_ok_and(|pending| pending.is_some())
    {
        let _ = unsafe { PostMessageW(Some(hwnd), SETTINGS_STARTUP_STATE, WPARAM(0), LPARAM(0)) };
    }
    if PENDING_TEXT_EXPANSION_TRANSFER
        .lock()
        .is_ok_and(|pending| pending.is_some())
    {
        let _ = unsafe {
            PostMessageW(
                Some(hwnd),
                SETTINGS_TEXT_EXPANSION_TRANSFER,
                WPARAM(0),
                LPARAM(0),
            )
        };
    }
    let _ = unsafe {
        PostMessageW(
            Some(hwnd),
            super::settings_sync::changed_message(),
            WPARAM(0),
            LPARAM(0),
        )
    };
}

fn dispatch_settings_message(message: u32, wparam: WPARAM, lparam: LPARAM) -> bool {
    if super::shortcut_recorder::handle_message(message, wparam, lparam) {
        return true;
    }
    if message == vibekey_windows_runtime::compatibility_snapshot_changed_message() {
        super::diagnostics::refresh_compatibility();
        return true;
    }
    if message == super::settings_sync::changed_message() {
        submit(Request::RuntimeChanged);
        super::diagnostics::refresh_compatibility();
        return true;
    }

    match message {
        SETTINGS_APPLY_SNAPSHOT => apply_settings_update(),
        SETTINGS_UPDATE_STATE => apply_pending_update_state(),
        SETTINGS_START_UPDATE_CHECK => start_update_check(),
        SETTINGS_STARTUP_STATE => apply_pending_startup_state(),
        SETTINGS_STARTUP_REPAIR => apply_pending_startup_repair(),
        SETTINGS_TEXT_EXPANSION_TRANSFER => apply_pending_text_expansion_transfer(),
        super::diagnostics::DIAGNOSTICS_ACTION_MESSAGE => super::diagnostics::apply_pending(),
        _ => return false,
    }
    true
}

pub(super) fn publish_settings_update(update: SettingsUpdate) {
    if let Ok(mut pending) = PENDING_SETTINGS_UPDATE.lock() {
        *pending = Some(update);
    }
    if let Some(hwnd) = main_window_handle() {
        post_settings_update(hwnd);
    }
}

fn post_settings_update(hwnd: HWND) {
    // The message has no payload. The owning dispatcher takes the snapshot from the mailbox.
    let _ = unsafe { PostMessageW(Some(hwnd), SETTINGS_APPLY_SNAPSHOT, WPARAM(0), LPARAM(0)) };
}

fn apply_settings_update() {
    SETTINGS_UPDATER.with(|slot| {
        let updater = slot.borrow().clone();
        if let Some(updater) = updater
            && let Some(update) = PENDING_SETTINGS_UPDATE
                .lock()
                .ok()
                .and_then(|mut pending| pending.take())
        {
            updater.call(move |mut view| {
                view.reconcile(update);
                view
            });
        }
    });
}

fn apply_pending_update_state() {
    let state = PENDING_UPDATE_STATE
        .lock()
        .ok()
        .and_then(|mut pending| pending.take());
    if let Some(state) = state {
        UPDATE_STATE_UPDATER.with(|slot| {
            if let Some(updater) = slot.borrow().as_ref() {
                updater.call(state);
            }
        });
    }
}

fn start_update_check() {
    PAGE_NAVIGATOR.with(|slot| {
        if let Some(navigator) = slot.borrow().as_ref() {
            navigator.call(AppPage::Support);
        }
    });
    check_updates();
}

fn apply_pending_startup_state() {
    let state = PENDING_STARTUP_STATE
        .lock()
        .ok()
        .and_then(|mut pending| pending.take());
    if let Some(state) = state {
        STARTUP_STATE_UPDATER.with(|slot| {
            if let Some(updater) = slot.borrow().as_ref() {
                updater.call(state);
            }
        });
    }
}

fn apply_pending_startup_repair() {
    let open = PENDING_STARTUP_REPAIR
        .lock()
        .ok()
        .and_then(|mut pending| pending.take());
    if let Some(open) = open {
        STARTUP_REPAIR_UPDATER.with(|slot| {
            if let Some(updater) = slot.borrow().as_ref() {
                updater.call(open);
            }
        });
    }
}

fn apply_pending_text_expansion_transfer() {
    let state = PENDING_TEXT_EXPANSION_TRANSFER
        .lock()
        .ok()
        .and_then(|mut pending| pending.take());
    if let Some(state) = state {
        TEXT_EXPANSION_TRANSFER_UPDATER.with(|slot| {
            if let Some(updater) = slot.borrow().as_ref() {
                updater.call(state);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_adopts_the_shared_snapshot() {
        let snapshot = UpdateSnapshot::available("1.6.0");
        let report = vibekey_windows_runtime::CheckReport {
            state: vibekey_windows_runtime::UpdateState::default(),
            status: Some(vibekey_windows_runtime::CheckStatus::Available {
                version: "1.6.0".into(),
            }),
            snapshot: snapshot.clone(),
        };
        let mut coordinator = UpdateCoordinator::default();
        let token = coordinator.begin_check(UpdateTrigger::Manual).unwrap();
        assert!(coordinator.adopt_snapshot(token, report.snapshot));
        assert!(coordinator.snapshot().update_available());
    }
}
