//! Windows update-check persistence, throttling, and cross-process locking.

use std::{
    env, fs, io,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
pub use vibekey_updater::UpdateTrigger as CheckTrigger;
use vibekey_updater::{CheckOutcome, UpdateCoordinator, UpdateSnapshot};
use windows::Win32::{
    Foundation::CloseHandle, Foundation::HANDLE, Foundation::LPARAM, Foundation::WAIT_ABANDONED,
    Foundation::WAIT_OBJECT_0, Foundation::WPARAM,
};
use windows::Win32::{
    Storage::FileSystem::MOVEFILE_REPLACE_EXISTING, Storage::FileSystem::MOVEFILE_WRITE_THROUGH,
    Storage::FileSystem::MoveFileExW,
};
use windows::Win32::{
    System::Threading::CreateMutexW, System::Threading::ReleaseMutex,
    System::Threading::WaitForSingleObject,
};
use windows::Win32::{UI::WindowsAndMessaging::FindWindowW, UI::WindowsAndMessaging::PostMessageW};
use windows::core::PCWSTR;

use crate::constants::RUNTIME_WINDOW_CLASS;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckStatus {
    UpToDate,
    Available { version: String },
    Unavailable,
    Error { message: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckReport {
    pub state: UpdateState,
    pub status: Option<CheckStatus>,
    /// Revisioned state shared by tray and settings UI observers.
    pub snapshot: UpdateSnapshot,
}

struct CompletedCheck {
    checked_at: u64,
    installed_version: String,
    trigger: CheckTrigger,
    status: CheckStatus,
}

impl CompletedCheck {
    fn new(
        checked_at: u64,
        installed_version: impl Into<String>,
        trigger: CheckTrigger,
        status: CheckStatus,
    ) -> Self {
        Self {
            checked_at,
            installed_version: installed_version.into(),
            trigger,
            status,
        }
    }
}

#[derive(Debug)]
enum StateError {
    LocalAppDataUnavailable,
    Serialize(serde_json::Error),
    Io {
        operation: &'static str,
        source: io::Error,
    },
}

impl std::fmt::Display for StateError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::LocalAppDataUnavailable => {
                formatter.write_str("LOCALAPPDATA directory unavailable")
            }
            Self::Serialize(error) => {
                write!(formatter, "failed to serialize update state: {error}")
            }
            Self::Io { operation, source } => {
                write!(formatter, "failed to {operation} update state: {source}")
            }
        }
    }
}

impl std::error::Error for StateError {}

const STATE_SCHEMA: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateState {
    pub schema: u32,
    pub installed_version: Option<String>,
    pub last_attempt_unix: u64,
    pub last_successful_check_unix: u64,
    pub available_version: Option<String>,
    pub notified_version: Option<String>,
    pub unavailable: bool,
    /// Last published platform-neutral observer state.
    #[serde(default)]
    pub snapshot: UpdateSnapshot,
}

impl Default for UpdateState {
    fn default() -> Self {
        Self {
            schema: STATE_SCHEMA,
            installed_version: None,
            last_attempt_unix: 0,
            last_successful_check_unix: 0,
            available_version: None,
            notified_version: None,
            unavailable: false,
            snapshot: UpdateSnapshot::default(),
        }
    }
}

impl UpdateState {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn load(file: &str) -> Self {
        let Some(path) = state_path(file) else {
            return Self::new();
        };
        Self::load_from_path(&path)
    }

    fn load_from_path(path: &Path) -> Self {
        let Ok(content) = fs::read_to_string(path) else {
            return Self::new();
        };
        match serde_json::from_str::<Self>(&content) {
            Ok(state) if state.schema == STATE_SCHEMA => state,
            _ => Self::new(),
        }
    }

    fn save(&self, file: &str) -> Result<(), StateError> {
        let Some(path) = state_path(file) else {
            return Err(StateError::LocalAppDataUnavailable);
        };
        self.save_to_path(&path)
    }

    fn save_to_path(&self, path: &Path) -> Result<(), StateError> {
        atomic_write_json(path, self)
    }

    pub(crate) fn sync_version(&mut self, version: &str) -> bool {
        if self.installed_version.as_deref() != Some(version) {
            self.installed_version = Some(version.to_string());
            self.available_version = None;
            self.notified_version = None;
            self.unavailable = false;
            self.snapshot.availability = vibekey_updater::UpdateAvailability::Unknown;
            self.snapshot.operation = vibekey_updater::UpdateOperation::Idle;
            self.snapshot.error = None;
            self.snapshot.revision = self.snapshot.revision.wrapping_add(1);
            true
        } else {
            false
        }
    }

    fn is_due(&self, trigger: CheckTrigger, now: u64, enabled: bool) -> bool {
        if trigger == CheckTrigger::Manual {
            return true;
        }
        if !enabled {
            return false;
        }
        if self.last_successful_check_unix > 0
            && now.saturating_sub(self.last_successful_check_unix) < 86400
        {
            return false;
        }
        if self.last_attempt_unix > self.last_successful_check_unix
            && now.saturating_sub(self.last_attempt_unix) < 1800
        {
            return false;
        }
        true
    }

    fn record_attempt(&mut self, now: u64, version: &str) {
        self.last_attempt_unix = now;
        self.installed_version = Some(version.to_string());
    }

    fn record(&mut self, completed: &CompletedCheck) -> bool {
        self.record_attempt(completed.checked_at, &completed.installed_version);
        self.publish_status(completed.trigger, &completed.status);
        match &completed.status {
            CheckStatus::UpToDate => {
                self.last_successful_check_unix = completed.checked_at;
                self.available_version = None;
                self.notified_version = None;
                self.unavailable = false;
                false
            }
            CheckStatus::Available { version } => {
                self.last_successful_check_unix = completed.checked_at;
                self.available_version = Some(version.clone());
                self.unavailable = false;
                if self.notified_version.as_ref() != Some(version) {
                    self.notified_version = Some(version.clone());
                    true
                } else {
                    false
                }
            }
            CheckStatus::Unavailable => {
                self.available_version = None;
                self.notified_version = None;
                self.unavailable = true;
                false
            }
            CheckStatus::Error { .. } => false,
        }
    }

    fn publish_status(&mut self, trigger: CheckTrigger, status: &CheckStatus) {
        let mut coordinator = UpdateCoordinator::from_snapshot(self.snapshot.clone());
        let Ok(token) = coordinator.begin_check(trigger) else {
            return;
        };
        match status {
            CheckStatus::UpToDate => {
                coordinator.finish_check(token, CheckOutcome::<()>::UpToDate);
            }
            CheckStatus::Available { version } => {
                coordinator.finish_check(
                    token,
                    CheckOutcome::Available {
                        version: version.clone(),
                        candidate: (),
                    },
                );
            }
            CheckStatus::Unavailable => {
                coordinator.finish_check(token, CheckOutcome::<()>::Unavailable);
            }
            CheckStatus::Error { message } => {
                coordinator.fail_check(token, trigger, message.clone());
            }
        }
        self.snapshot = coordinator.snapshot();
    }
}

fn state_path(file: &str) -> Option<PathBuf> {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|p| p.join("VibeKey").join(file))
}

fn atomic_write_json<T: Serialize>(path: &Path, data: &T) -> Result<(), StateError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|source| StateError::Io {
            operation: "create update state directory",
            source,
        })?;
    }
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let json = serde_json::to_vec_pretty(data).map_err(StateError::Serialize)?;
    fs::write(&tmp, json).map_err(|source| StateError::Io {
        operation: "write temporary update state",
        source,
    })?;

    let tmp_wide = tmp.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    let path_wide = path
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect::<Vec<_>>();
    let replace = unsafe {
        MoveFileExW(
            PCWSTR(tmp_wide.as_ptr()),
            PCWSTR(path_wide.as_ptr()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if replace.is_err() {
        let source = io::Error::last_os_error();
        let _ = fs::remove_file(&tmp);
        return Err(StateError::Io {
            operation: "replace update state",
            source,
        });
    }
    Ok(())
}

pub fn run<F, C>(
    file: &'static str,
    trigger: CheckTrigger,
    enabled: bool,
    version: String,
    provider: F,
    callback: C,
) where
    F: FnOnce() -> CheckStatus + Send + 'static,
    C: FnOnce(CheckReport) + Send + 'static,
{
    let callback = Arc::new(Mutex::new(Some(callback)));
    let worker_callback = callback.clone();
    if let Err(error) = thread::Builder::new()
        .name("vibekey-update-check".into())
        .spawn(move || execute(file, trigger, enabled, version, provider, worker_callback))
    {
        eprintln!("Failed to start update check thread: {error}");
        finish(
            &callback,
            CheckReport {
                state: UpdateState::load(file),
                status: Some(CheckStatus::Error {
                    message: error.to_string(),
                }),
                snapshot: manual_error_snapshot(file, trigger, error.to_string()),
            },
        );
    }
}

fn execute<F, C>(
    file: &'static str,
    trigger: CheckTrigger,
    enabled: bool,
    version: String,
    provider: F,
    callback: Arc<Mutex<Option<C>>>,
) where
    F: FnOnce() -> CheckStatus,
    C: FnOnce(CheckReport),
{
    let Some(mut context) = prepare(file, trigger, enabled, &version) else {
        finish(
            &callback,
            CheckReport {
                state: UpdateState::load(file),
                status: None,
                snapshot: UpdateState::load(file).snapshot,
            },
        );
        return;
    };

    context.state.record_attempt(context.now, &version);
    save(file, &context.state, "persist update attempt");
    let completed = CompletedCheck::new(context.now, version, trigger, provider());
    let report = record(file, completed);
    finish(&callback, report);
}

struct Context {
    _guard: CheckLock,
    now: u64,
    state: UpdateState,
}

fn prepare(file: &str, trigger: CheckTrigger, enabled: bool, version: &str) -> Option<Context> {
    let guard = CheckLock::acquire(file, trigger)?;
    let now = unix_time();
    let mut state = UpdateState::load(file);
    if state.sync_version(version) {
        save(file, &state, "invalidate stale update state");
    }
    state.is_due(trigger, now, enabled).then_some(Context {
        _guard: guard,
        now,
        state,
    })
}

fn record(file: &str, completed: CompletedCheck) -> CheckReport {
    let mut state = UpdateState::load(file);
    let notify = state.record(&completed);
    save(file, &state, "persist update result");
    if notify {
        notify_runtime();
    }
    CheckReport {
        snapshot: state.snapshot.clone(),
        state,
        status: Some(completed.status),
    }
}

fn manual_error_snapshot(file: &str, trigger: CheckTrigger, message: String) -> UpdateSnapshot {
    let state = UpdateState::load(file);
    let mut coordinator = UpdateCoordinator::from_snapshot(state.snapshot);
    let Ok(token) = coordinator.begin_check(trigger) else {
        return coordinator.snapshot();
    };
    coordinator.fail_check(token, trigger, message);
    coordinator.snapshot()
}

fn save(file: &str, state: &UpdateState, operation: &'static str) {
    if let Err(error) = state.save(file) {
        eprintln!("Failed to {operation}: {error}");
    }
}

fn notify_runtime() {
    let hwnd = unsafe { FindWindowW(RUNTIME_WINDOW_CLASS, None) };
    if let Ok(hwnd) = hwnd {
        let _ = unsafe {
            PostMessageW(
                Some(hwnd),
                crate::resident::RUNTIME_UPDATE_AVAILABLE,
                WPARAM(0),
                LPARAM(0),
            )
        };
    }
}

fn finish<C>(callback: &Mutex<Option<C>>, report: CheckReport)
where
    C: FnOnce(CheckReport),
{
    if let Ok(mut pending) = callback.lock()
        && let Some(callback) = pending.take()
    {
        callback(report);
    }
}

fn unix_time() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

struct CheckLock(HANDLE);

impl CheckLock {
    fn acquire(file: &str, trigger: CheckTrigger) -> Option<Self> {
        let channel = file.trim_end_matches("-update-state.json");
        let name = format!("Local\\VibeKey-{channel}-UpdateCheck");
        let wide_name = name.encode_utf16().chain([0]).collect::<Vec<_>>();
        let handle = unsafe { CreateMutexW(None, false, PCWSTR(wide_name.as_ptr())) };
        let Ok(handle) = handle else {
            return None;
        };
        let timeout = match trigger {
            CheckTrigger::Automatic => 0,
            CheckTrigger::Manual => 120_000,
        };
        let wait = unsafe { WaitForSingleObject(handle, timeout) };
        if wait == WAIT_OBJECT_0 || wait == WAIT_ABANDONED {
            Some(Self(handle))
        } else {
            let _ = unsafe { CloseHandle(handle) };
            None
        }
    }
}

impl Drop for CheckLock {
    fn drop(&mut self) {
        let _ = unsafe { ReleaseMutex(self.0) };
        let _ = unsafe { CloseHandle(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cases_state_version_invalidation_resets_cache_and_throttling_rules_apply_to_automatic_triggers()
     {
        state_version_invalidation_resets_cache();
        throttling_rules_apply_to_automatic_triggers();
    }

    fn state_version_invalidation_resets_cache() {
        let mut state = UpdateState::new();
        state.installed_version = Some("1.4.0.0".into());
        state.available_version = Some("1.5.0.0".into());
        state.notified_version = Some("1.5.0.0".into());
        state.unavailable = true;

        state.sync_version("1.4.0.0");
        assert_eq!(state.available_version.as_deref(), Some("1.5.0.0"));

        state.sync_version("1.5.0.0");
        assert_eq!(state.installed_version.as_deref(), Some("1.5.0.0"));
        assert_eq!(state.available_version, None);
        assert_eq!(state.notified_version, None);
        assert!(!state.unavailable);
    }

    fn throttling_rules_apply_to_automatic_triggers() {
        let mut state = UpdateState::new();
        let now = 1_000_000_u64;

        assert!(state.is_due(CheckTrigger::Manual, now, false));
        assert!(state.is_due(CheckTrigger::Automatic, now, true));
        assert!(!state.is_due(CheckTrigger::Automatic, now, false));

        state.record(&CompletedCheck::new(
            now,
            "1.4.0.0",
            CheckTrigger::Automatic,
            CheckStatus::UpToDate,
        ));
        assert!(!state.is_due(CheckTrigger::Automatic, now + 3600, true));
        assert!(state.is_due(CheckTrigger::Automatic, now + 86400, true));

        state.record(&CompletedCheck::new(
            now + 100_000,
            "1.4.0.0",
            CheckTrigger::Automatic,
            CheckStatus::Error {
                message: "net err".into(),
            },
        ));
        assert!(!state.is_due(CheckTrigger::Automatic, now + 100_900, true));
        assert!(state.is_due(CheckTrigger::Automatic, now + 101_800, true));
    }

    #[test]
    fn cases_new_available_version_notifies_once_and_state_save_replaces_an_existing_file() {
        new_available_version_notifies_once();
        state_save_replaces_an_existing_file();
    }

    fn new_available_version_notifies_once() {
        let mut state = UpdateState::new();
        let now = 1_000_000_u64;
        let status = CheckStatus::Available {
            version: "1.5.0.0".into(),
        };

        assert!(state.record(&CompletedCheck::new(
            now,
            "1.4.0.0",
            CheckTrigger::Automatic,
            status.clone(),
        )));
        assert!(!state.record(&CompletedCheck::new(
            now + 90000,
            "1.4.0.0",
            CheckTrigger::Automatic,
            status,
        )));
    }

    fn state_save_replaces_an_existing_file() {
        let directory = std::env::temp_dir().join(format!(
            "vibekey-update-state-test-{}-{}",
            std::process::id(),
            line!()
        ));
        let path = directory.join("state.json");

        let mut first = UpdateState::new();
        first.available_version = Some("1.5.0".into());
        first.save_to_path(&path).unwrap();

        let mut second = UpdateState::new();
        second.available_version = Some("1.6.0".into());
        second.save_to_path(&path).unwrap();

        assert_eq!(
            UpdateState::load_from_path(&path)
                .available_version
                .as_deref(),
            Some("1.6.0")
        );

        let _ = fs::remove_file(path);
        let _ = fs::remove_dir(directory);
    }

    #[test]
    fn update_check_lock_rejects_a_parallel_automatic_check() {
        let file = format!("test-{}-{}-update-state.json", std::process::id(), line!());
        let first = CheckLock::acquire(&file, CheckTrigger::Automatic).unwrap();
        let competing_file = file.clone();
        let competing = thread::spawn(move || {
            CheckLock::acquire(&competing_file, CheckTrigger::Automatic).is_none()
        });
        assert!(competing.join().unwrap());
        drop(first);
        assert!(CheckLock::acquire(&file, CheckTrigger::Automatic).is_some());
    }
}
