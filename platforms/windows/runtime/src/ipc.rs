//! Windows transport for platform-neutral IPC envelopes.

use std::{
    env, fs,
    fs::OpenOptions,
    io::Write,
    path::PathBuf,
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering},
    },
};

use vibekey_ipc::{
    IpcError, ProtocolEnvelope, RequestId, RuntimeSnapshot, decode_envelope, encode_envelope,
};
use windows::Win32::{
    Foundation::LPARAM, Foundation::WPARAM, UI::WindowsAndMessaging::FindWindowW,
    UI::WindowsAndMessaging::PostMessageW, UI::WindowsAndMessaging::RegisterWindowMessageW,
};
use windows::core::w;

const APP_DIR_NAME: &str = "VibeKey";
const RUNTIME_SNAPSHOT_FILE: &str = "runtime-snapshot.v1.json";
static RUNTIME_RELOAD_MESSAGE: OnceLock<u32> = OnceLock::new();
static SETTINGS_SNAPSHOT_CHANGED_MESSAGE: OnceLock<u32> = OnceLock::new();
static COMPATIBILITY_SNAPSHOT_CHANGED_MESSAGE: OnceLock<u32> = OnceLock::new();
static SHORTCUT_RECORDING_START_MESSAGE: OnceLock<u32> = OnceLock::new();
static SHORTCUT_RECORDING_CANCEL_MESSAGE: OnceLock<u32> = OnceLock::new();
static SHORTCUT_RECORDING_COMPLETE_MESSAGE: OnceLock<u32> = OnceLock::new();
static TEMP_FILE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub fn runtime_reload_settings_message() -> u32 {
    *RUNTIME_RELOAD_MESSAGE
        .get_or_init(|| unsafe { RegisterWindowMessageW(w!("VibeKey.Runtime.ReloadSettings.v1")) })
}

pub fn settings_snapshot_changed_message() -> u32 {
    *SETTINGS_SNAPSHOT_CHANGED_MESSAGE.get_or_init(|| unsafe {
        RegisterWindowMessageW(w!("VibeKey.Settings.SnapshotChanged.v1"))
    })
}

/// Returns the registered message used to announce compatibility snapshot changes.
pub fn compatibility_snapshot_changed_message() -> u32 {
    *COMPATIBILITY_SNAPSHOT_CHANGED_MESSAGE.get_or_init(|| unsafe {
        RegisterWindowMessageW(w!("VibeKey.Compatibility.SnapshotChanged.v1"))
    })
}

/// Returns the registered message that starts hook-owned shortcut recording.
pub fn shortcut_recording_start_message() -> u32 {
    *SHORTCUT_RECORDING_START_MESSAGE
        .get_or_init(|| unsafe { RegisterWindowMessageW(w!("VibeKey.Shortcut.RecordingStart.v1")) })
}

/// Returns the registered message that cancels hook-owned shortcut recording.
pub fn shortcut_recording_cancel_message() -> u32 {
    *SHORTCUT_RECORDING_CANCEL_MESSAGE.get_or_init(|| unsafe {
        RegisterWindowMessageW(w!("VibeKey.Shortcut.RecordingCancel.v1"))
    })
}

/// Returns the registered message carrying a completed or cancelled result.
pub fn shortcut_recording_complete_message() -> u32 {
    *SHORTCUT_RECORDING_COMPLETE_MESSAGE.get_or_init(|| unsafe {
        RegisterWindowMessageW(w!("VibeKey.Shortcut.RecordingComplete.v1"))
    })
}

pub(crate) fn post_shortcut_recording_result(result: crate::ShortcutRecordingResult) {
    let hwnd = unsafe { FindWindowW(None, w!("VibeKey")) };
    let Ok(hwnd) = hwnd else {
        return;
    };
    let (modifiers, virtual_key) = crate::pack_shortcut_recording_result(result);
    let _ = unsafe {
        PostMessageW(
            Some(hwnd),
            shortcut_recording_complete_message(),
            WPARAM(modifiers),
            LPARAM(virtual_key),
        )
    };
}

pub(crate) fn write_runtime_snapshot(snapshot: &RuntimeSnapshot) -> Result<(), IpcError> {
    let envelope = ProtocolEnvelope::new(RequestId(snapshot.revision.0), snapshot);
    let bytes = encode_envelope(&envelope)?;
    atomic_write_snapshot(&bytes).map_err(|_| IpcError::Serialize)
}

pub fn read_runtime_snapshot() -> Result<RuntimeSnapshot, IpcError> {
    let bytes = fs::read(runtime_snapshot_path()).map_err(|_| IpcError::Deserialize)?;
    decode_envelope::<RuntimeSnapshot>(&bytes).map(|envelope| envelope.payload)
}

pub fn runtime_snapshot_path() -> PathBuf {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir)
        .join(APP_DIR_NAME)
        .join(RUNTIME_SNAPSHOT_FILE)
}

fn atomic_write_snapshot(bytes: &[u8]) -> std::io::Result<()> {
    let path = runtime_snapshot_path();
    let parent = path
        .parent()
        .ok_or_else(|| std::io::Error::other("missing parent"))?;
    fs::create_dir_all(parent)?;
    let sequence = TEMP_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let temporary = parent.join(format!(
        ".{RUNTIME_SNAPSHOT_FILE}.{}.{}.tmp",
        std::process::id(),
        sequence
    ));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&temporary, &path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registered_message_ids_are_stable_and_nonzero() {
        let reload = runtime_reload_settings_message();
        let changed = settings_snapshot_changed_message();
        assert_ne!(reload, 0);
        assert_ne!(changed, 0);
        assert_ne!(reload, changed);
        let compatibility = compatibility_snapshot_changed_message();
        assert_ne!(compatibility, 0);
        assert_ne!(compatibility, reload);
        assert_ne!(compatibility, changed);
        assert_eq!(reload, runtime_reload_settings_message());
        assert_eq!(changed, settings_snapshot_changed_message());
        let recording = [
            shortcut_recording_start_message(),
            shortcut_recording_cancel_message(),
            shortcut_recording_complete_message(),
        ];
        assert!(recording.into_iter().all(|message| message != 0));
        assert_ne!(recording[0], recording[1]);
        assert_ne!(recording[0], recording[2]);
        assert_ne!(recording[1], recording[2]);
    }
}
