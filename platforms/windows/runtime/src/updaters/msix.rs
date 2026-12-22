use std::{
    env, fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use vibekey_updater::{CheckOutcome, UpdateBackend};
use windows::Services::Store::{StoreContext, StorePackageUpdate};
use windows::Win32::{
    System::Com::COINIT_APARTMENTTHREADED, System::Com::CoInitializeEx, System::Com::CoUninitialize,
};
use windows::Win32::{
    System::Registry::HKEY, System::Registry::HKEY_CURRENT_USER, System::Registry::KEY_QUERY_VALUE,
    System::Registry::KEY_SET_VALUE, System::Registry::REG_SZ, System::Registry::RegCloseKey,
    System::Registry::RegDeleteValueW, System::Registry::RegOpenKeyExW,
    System::Registry::RegQueryValueExW,
};
use windows::Win32::{UI::Shell::IInitializeWithWindow, UI::Shell::ShellExecuteW};
use windows::Win32::{
    UI::WindowsAndMessaging::FindWindowW, UI::WindowsAndMessaging::SW_SHOWNORMAL,
};
use windows::core::{Interface, PCWSTR, w};
use windows_collections::IVectorView;

use super::check::{self, CheckReport, CheckStatus, CheckTrigger, UpdateState};

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "VibeKey";
const MIGRATION_SCHEMA: u32 = 1;
const REMOVE_LEGACY_RUN_ENTRY_V1: &str = "remove-legacy-run-entry-v1";
const CLEAR_LEGACY_UPDATE_CACHE_V1: &str = "clear-legacy-update-cache-v1";

fn package_version() -> Option<String> {
    let package = windows::ApplicationModel::Package::Current().ok()?;
    let id = package.Id().ok()?;
    let v = id.Version().ok()?;
    Some(format!(
        "{}.{}.{}.{}",
        v.Major, v.Minor, v.Build, v.Revision
    ))
}

struct StoreUpdateBackend;

impl UpdateBackend for StoreUpdateBackend {
    type Candidate = ();
    type Error = String;

    fn check(&self, _current_version: &str) -> Result<CheckOutcome<Self::Candidate>, Self::Error> {
        match query_store() {
            CheckStatus::UpToDate => Ok(CheckOutcome::UpToDate),
            CheckStatus::Available { version } => Ok(CheckOutcome::Available {
                version,
                candidate: (),
            }),
            CheckStatus::Unavailable => Ok(CheckOutcome::Unavailable),
            CheckStatus::Error { message } => Err(message),
        }
    }
}

fn provider() -> CheckStatus {
    match StoreUpdateBackend.check("") {
        Ok(CheckOutcome::UpToDate) => CheckStatus::UpToDate,
        Ok(CheckOutcome::Available { version, .. }) => CheckStatus::Available { version },
        Ok(CheckOutcome::Unavailable) => CheckStatus::Unavailable,
        Err(message) => CheckStatus::Error { message },
    }
}

fn query_store() -> CheckStatus {
    let _apartment = match unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok() {
        Ok(()) => ComApartment,
        Err(error) => {
            return CheckStatus::Error {
                message: format!("Could not initialize COM for Store update check: {error}"),
            };
        }
    };

    if package_version().is_none() {
        return CheckStatus::Unavailable;
    }

    let Ok(context) = StoreContext::GetDefault() else {
        return CheckStatus::Error {
            message: "StoreContext default unavailable".into(),
        };
    };

    attach_hwnd_to_context(&context);

    let Ok(async_op) = context.GetAppAndOptionalStorePackageUpdatesAsync() else {
        return CheckStatus::Error {
            message: "GetAppAndOptionalStorePackageUpdatesAsync failed".into(),
        };
    };

    let Ok(updates) = async_op.join() else {
        return CheckStatus::Error {
            message: "Store async operation failed or canceled".into(),
        };
    };

    match available_version(&updates) {
        Some(version) => CheckStatus::Available { version },
        None => CheckStatus::UpToDate,
    }
}

struct ComApartment;

impl Drop for ComApartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

fn attach_hwnd_to_context(context: &StoreContext) {
    use crate::constants::RUNTIME_WINDOW_CLASS;
    let hwnd = unsafe { FindWindowW(RUNTIME_WINDOW_CLASS, None) };
    if let Ok(hwnd) = hwnd
        && let Ok(init) = context.cast::<IInitializeWithWindow>()
    {
        let _ = unsafe { init.Initialize(hwnd) };
    }
}

fn available_version(updates: &IVectorView<StorePackageUpdate>) -> Option<String> {
    let cur_name = windows::ApplicationModel::Package::Current()
        .and_then(|p| p.Id())
        .and_then(|id| id.Name())
        .map(|n| n.to_string_lossy())
        .ok();

    let count = updates.Size().ok()?;
    (0..count).find_map(|i| {
        let update = updates.GetAt(i).ok()?;
        update_version(&update, cur_name.as_deref())
    })
}

fn update_version(update: &StorePackageUpdate, cur_name: Option<&str>) -> Option<String> {
    let id = update.Package().ok()?.Id().ok()?;
    if let (Some(expected), Ok(actual)) = (cur_name, id.Name())
        && expected != actual.to_string_lossy()
    {
        return None;
    }
    let v = id.Version().ok()?;
    Some(format!(
        "{}.{}.{}.{}",
        v.Major, v.Minor, v.Build, v.Revision
    ))
}

pub fn auto_check<C>(enabled: bool, complete: C)
where
    C: FnOnce(CheckReport) + Send + 'static,
{
    let version = package_version().unwrap_or_default();
    check::run(
        "store-update-state.json",
        CheckTrigger::Automatic,
        enabled,
        version,
        provider,
        complete,
    );
}

pub fn check_updates<C>(trigger: CheckTrigger, complete: C)
where
    C: FnOnce(CheckReport) + Send + 'static,
{
    let version = package_version().unwrap_or_default();
    check::run(
        "store-update-state.json",
        trigger,
        true,
        version,
        provider,
        complete,
    );
}

pub fn cached_state() -> UpdateState {
    let version = package_version().unwrap_or_default();
    let mut state = UpdateState::load("store-update-state.json");
    state.sync_version(&version);
    state
}

pub fn open_updates() {
    let uri = vibekey_settings::STORE_PRODUCT_URI
        .encode_utf16()
        .chain([0])
        .collect::<Vec<_>>();
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(uri.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize <= 32 {
        eprintln!("Failed to open Microsoft Store page");
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct MigrationState {
    schema: u32,
    completed: Vec<String>,
}

impl MigrationState {
    fn new() -> Self {
        Self {
            schema: MIGRATION_SCHEMA,
            completed: Vec::new(),
        }
    }

    fn is_completed(&self, id: &str) -> bool {
        self.completed.iter().any(|entry| entry == id)
    }

    fn mark_completed(&mut self, id: &str) {
        if !self.is_completed(id) {
            self.completed.push(id.to_owned());
        }
    }
}

pub fn run_msix_migration() {
    if env::var_os("VIBEKEY_SKIP_MSIX_MIGRATION").is_some_and(|val| val == "1") {
        return;
    }
    let (Some(local), Some(app)) = (
        env::var_os("LOCALAPPDATA").map(PathBuf::from),
        env::var_os("APPDATA").map(PathBuf::from),
    ) else {
        return;
    };

    let mut state = load_migration_state(&app);
    let mut dirty = false;

    if !state.is_completed(REMOVE_LEGACY_RUN_ENTRY_V1)
        && let Ok(true) = ensure_legacy_run_entry_removed(&local)
    {
        state.mark_completed(REMOVE_LEGACY_RUN_ENTRY_V1);
        dirty = true;
    }

    if !state.is_completed(CLEAR_LEGACY_UPDATE_CACHE_V1)
        && let Ok(true) = ensure_legacy_update_cache_removed(&local)
    {
        state.mark_completed(CLEAR_LEGACY_UPDATE_CACHE_V1);
        dirty = true;
    }

    if dirty {
        let _ = save_migration_state(&app, &state);
    }
}

pub fn legacy_install_detected() -> bool {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .is_some_and(|root| {
            root.join("Programs")
                .join("VibeKey")
                .join("unins000.exe")
                .is_file()
        })
}

fn migration_state_path(app_data: &Path) -> PathBuf {
    app_data.join("VibeKey").join("msix-migration.json")
}

fn load_migration_state(app_data: &Path) -> MigrationState {
    let path = migration_state_path(app_data);
    let Ok(content) = fs::read_to_string(&path) else {
        return MigrationState::new();
    };
    match serde_json::from_str::<MigrationState>(&content) {
        Ok(state) if state.schema == MIGRATION_SCHEMA => state,
        _ => MigrationState::new(),
    }
}

fn save_migration_state(app_data: &Path, state: &MigrationState) -> Result<(), String> {
    let path = migration_state_path(app_data);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(state).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())
}

fn ensure_legacy_run_entry_removed(local_app_data: &Path) -> Result<bool, String> {
    match remove_legacy_startup_value(local_app_data) {
        Ok(LegacyRunCleanup::TargetReached) => Ok(true),
        Ok(LegacyRunCleanup::Incomplete) => Ok(false),
        Err(e) => Err(e.to_string()),
    }
}

fn ensure_legacy_update_cache_removed(local_app_data: &Path) -> Result<bool, String> {
    let cache = local_app_data.join("VibeKey").join("updates");
    if !cache.starts_with(local_app_data) || !cache.exists() {
        return Ok(true);
    }
    fs::remove_dir_all(&cache).map_err(|e| e.to_string())?;
    Ok(!cache.exists())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
enum LegacyRunCleanup {
    TargetReached,
    Incomplete,
}

fn remove_legacy_startup_value(local_app_data: &Path) -> windows::core::Result<LegacyRunCleanup> {
    let mut key = HKEY::default();
    let run_key = wide_null(RUN_KEY);
    let open_res = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(run_key.as_ptr()),
            None,
            KEY_QUERY_VALUE | KEY_SET_VALUE,
            &mut key,
        )
    };
    if open_res.0 != 0 {
        return Ok(LegacyRunCleanup::TargetReached);
    }
    let _guard = RegistryKey(key);
    let val_name = wide_null(VALUE_NAME);

    let mut val_type = Default::default();
    let mut bytes_len = 0_u32;
    let query = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(val_name.as_ptr()),
            None,
            Some(&mut val_type),
            None,
            Some(&mut bytes_len),
        )
    };
    if query.0 != 0 || val_type != REG_SZ || bytes_len == 0 {
        return Ok(LegacyRunCleanup::TargetReached);
    }

    let mut bytes = vec![0_u8; bytes_len as usize];
    unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(val_name.as_ptr()),
            None,
            Some(&mut val_type),
            Some(bytes.as_mut_ptr()),
            Some(&mut bytes_len),
        )
    }
    .ok()?;

    let units = bytes[..bytes_len as usize]
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .take_while(|u| *u != 0)
        .collect::<Vec<_>>();
    let cmd = String::from_utf16_lossy(&units);
    if !legacy_cmd_matches(cmd.trim(), local_app_data) {
        return Ok(LegacyRunCleanup::TargetReached);
    }

    unsafe { RegDeleteValueW(key, PCWSTR(val_name.as_ptr())) }.ok()?;
    Ok(LegacyRunCleanup::TargetReached)
}

fn legacy_cmd_matches(cmd: &str, local_app_data: &Path) -> bool {
    let (exe, rest) = if let Some(q) = cmd.strip_prefix('"') {
        match q.split_once('"') {
            Some((p, r)) => (p, r.trim()),
            None => return false,
        }
    } else {
        match cmd.split_once(char::is_whitespace) {
            Some((p, r)) => (p, r.trim()),
            None => (cmd, ""),
        }
    };
    if !rest.is_empty() {
        return false;
    }
    let expected = local_app_data
        .join("Programs")
        .join("VibeKey")
        .join("vibekey-windows.exe");
    Path::new(exe)
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("vibekey-windows.exe"))
        && exe.eq_ignore_ascii_case(&expected.to_string_lossy())
}

fn wide_null(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}

struct RegistryKey(HKEY);

impl Drop for RegistryKey {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cases_migration_only_matches_known_legacy_exe_and_migration_state_round_trip() {
        migration_only_matches_known_legacy_exe();
        migration_state_round_trip();
    }

    fn migration_only_matches_known_legacy_exe() {
        let root = Path::new("C:\\Users\\test\\AppData\\Local");
        assert!(legacy_cmd_matches(
            "\"C:\\Users\\test\\AppData\\Local\\Programs\\VibeKey\\vibekey-windows.exe\"",
            root
        ));
        assert!(!legacy_cmd_matches(
            "\"C:\\Users\\test\\AppData\\Local\\Programs\\Other\\vibekey-windows.exe\"",
            root
        ));
    }

    fn migration_state_round_trip() {
        let mut state = MigrationState::new();
        state.mark_completed(REMOVE_LEGACY_RUN_ENTRY_V1);
        let json = serde_json::to_string(&state).unwrap();
        let parsed: MigrationState = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, state);
    }
}
