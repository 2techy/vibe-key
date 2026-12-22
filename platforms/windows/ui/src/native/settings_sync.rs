//! Revision-aware settings persistence and resident-runtime notification.

use std::{
    io,
    process::Command,
    sync::{Mutex, mpsc},
    thread,
    time::Duration,
};

use vibekey_diagnostics::{
    DiagnosticDomain, DiagnosticEvent, DiagnosticOperation, DiagnosticReason, DiagnosticState,
};
use vibekey_settings::{
    AppSettings, FileSettingsRepository, SettingsError, SettingsRepository, SettingsRevision,
    SettingsSnapshot, TextExpansionConflictPolicy, TextExpansionImportPreview,
    apply_text_expansion_import,
};
use vibekey_windows_runtime::constants::RUNTIME_WINDOW_CLASS;
use vibekey_windows_runtime::{
    StartupState, read_runtime_snapshot, runtime_reload_settings_message,
    settings_snapshot_changed_message,
};
use windows::Win32::{
    Foundation::LPARAM, Foundation::WPARAM, UI::WindowsAndMessaging::FindWindowW,
    UI::WindowsAndMessaging::PostMessageW,
};

use crate::settings_edit::{SettingsEdit, SettingsUpdate};
use crate::state::TextExpansionTransferState;

const SAVE_ATTEMPTS: usize = 4;
static REQUESTS: Mutex<Option<mpsc::Sender<Request>>> = Mutex::new(None);

pub(super) enum Request {
    Edit(u64, SettingsEdit),
    RuntimeChanged,
    Import(TextExpansionImportPreview, TextExpansionConflictPolicy),
    StartupApplied(StartupState),
}

pub(super) struct SettingsWorker(thread::JoinHandle<()>);

impl SettingsWorker {
    pub(super) fn start(snapshot: SettingsSnapshot) -> io::Result<Self> {
        let (sender, receiver) = mpsc::channel();
        let mut requests = REQUESTS
            .lock()
            .map_err(|_| io::Error::other("settings queue unavailable"))?;
        if requests.is_some() {
            return Err(io::Error::other("settings worker already running"));
        }
        let worker = thread::Builder::new()
            .name("settings-io".into())
            .spawn(move || {
                let mut sync = SettingsSync {
                    repository: FileSettingsRepository::default(),
                    snapshot,
                    processed_through: 0,
                };
                while let Ok(request) = receiver.recv() {
                    sync.handle(request);
                }
            })?;
        *requests = Some(sender);
        Ok(Self(worker))
    }

    pub(super) fn finish(self) {
        REQUESTS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        // The window is closed. Drain accepted edits before the process exits.
        if self.0.join().is_err() {
            eprintln!("VibeKey settings worker stopped unexpectedly");
            record_settings_failure(
                DiagnosticOperation::Synchronize,
                DiagnosticReason::Persistence,
            );
        }
    }
}

pub(super) fn submit(request: Request) -> bool {
    let sent = REQUESTS.lock().is_ok_and(|requests| {
        requests
            .as_ref()
            .is_some_and(|sender| sender.send(request).is_ok())
    });
    if !sent {
        eprintln!("VibeKey settings worker is unavailable");
        record_settings_failure(
            DiagnosticOperation::Synchronize,
            DiagnosticReason::Persistence,
        );
    }
    sent
}

pub(crate) fn queue_settings_edit(id: u64, edit: SettingsEdit) -> bool {
    submit(Request::Edit(id, edit))
}

struct SettingsSync<R> {
    repository: R,
    snapshot: SettingsSnapshot,
    processed_through: u64,
}

impl<R: SettingsRepository> SettingsSync<R> {
    fn handle(&mut self, request: Request) {
        match request {
            Request::Edit(id, edit) => {
                self.save(edit.as_ref(), try_notify_runtime);
                self.processed_through = id;
                self.publish();
            }
            Request::RuntimeChanged => self.refresh_runtime_settings(),
            Request::Import(preview, policy) => {
                let saved = self.save(
                    |mut settings| {
                        settings.text_expansions = apply_text_expansion_import(
                            &settings.text_expansions,
                            &preview,
                            policy,
                        );
                        settings
                    },
                    try_notify_runtime,
                );
                let state = if saved {
                    self.publish();
                    TextExpansionTransferState::Imported
                } else {
                    TextExpansionTransferState::Error
                };
                super::interop::publish_text_expansion_transfer(state);
            }
            Request::StartupApplied(state) => {
                let saved = self.save(
                    |mut settings| {
                        settings.general.start_with_windows = state.is_enabled();
                        settings
                    },
                    try_notify_runtime,
                );
                if saved {
                    self.publish();
                }
                super::interop::publish_startup_state(state);
            }
        }
    }

    fn refresh_runtime_settings(&mut self) {
        let Some(snapshot) =
            load_runtime_applied_settings(&self.repository, self.snapshot.revision)
        else {
            return;
        };
        let current = (self.snapshot.revision, &self.snapshot.settings);
        if current == (snapshot.revision, &snapshot.settings) {
            return;
        }
        super::diagnostics::update_consent(snapshot.settings.diagnostics.enabled);
        self.snapshot = snapshot;
        self.publish();
    }

    fn save(
        &mut self,
        edit: impl Fn(AppSettings) -> AppSettings,
        notify: impl FnOnce() -> bool,
    ) -> bool {
        match save_edit(&self.repository, &self.snapshot, edit) {
            Ok(SaveOutcome::Written(snapshot)) => {
                super::diagnostics::update_consent(snapshot.settings.diagnostics.enabled);
                self.snapshot = snapshot;
                let _ = notify();
                true
            }
            Ok(SaveOutcome::AlreadyCurrent(snapshot)) => {
                super::diagnostics::update_consent(snapshot.settings.diagnostics.enabled);
                self.snapshot = snapshot;
                true
            }
            Err(error) => {
                eprintln!("Failed to save VibeKey settings: {error}");
                record_settings_failure(DiagnosticOperation::Save, DiagnosticReason::Persistence);
                false
            }
        }
    }

    fn publish(&self) {
        super::interop::publish_settings_update(SettingsUpdate {
            snapshot: self.snapshot.clone(),
            processed_through: self.processed_through,
        });
    }
}

enum SaveOutcome {
    Written(SettingsSnapshot),
    AlreadyCurrent(SettingsSnapshot),
}

fn save_edit(
    repository: &impl SettingsRepository,
    confirmed: &SettingsSnapshot,
    edit: impl Fn(AppSettings) -> AppSettings,
) -> Result<SaveOutcome, SettingsError> {
    let mut base = confirmed.clone();
    let mut refreshed = false;
    let mut remaining = SAVE_ATTEMPTS;
    loop {
        let edited = edit(base.settings.clone());
        if edited == base.settings {
            if refreshed {
                return Ok(SaveOutcome::AlreadyCurrent(base));
            }
            // A cached no-op still needs a fresh read before it can skip the compare-and-save.
            base = load_current(repository, base.revision)?;
            refreshed = true;
            continue;
        }
        match repository.save(&edited, Some(base.revision)) {
            Err(SettingsError::RevisionConflict { .. }) if remaining > 1 => {
                // Repeat just the user action against the concurrent writer's document.
                base = load_current(repository, base.revision)?;
                refreshed = true;
                remaining -= 1;
            }
            result => return result.map(SaveOutcome::Written),
        }
    }
}

fn load_current(
    repository: &impl SettingsRepository,
    expected: SettingsRevision,
) -> Result<SettingsSnapshot, SettingsError> {
    let latest = repository.load()?;
    if latest.revision < expected {
        return Err(SettingsError::RevisionConflict {
            expected: expected.0,
            actual: latest.revision.0,
        });
    }
    Ok(latest)
}

pub(crate) fn ensure_runtime_started() {
    if unsafe { FindWindowW(RUNTIME_WINDOW_CLASS, None) }.is_ok() {
        return;
    }
    let Ok(path) = std::env::current_exe() else {
        return;
    };
    if let Err(error) = Command::new(path).arg("--runtime").spawn() {
        eprintln!("Failed to start VibeKey runtime: {error}");
        super::diagnostics::record(
            DiagnosticEvent::new(
                DiagnosticDomain::Runtime,
                DiagnosticOperation::Coordinate,
                DiagnosticState::Failed,
            )
            .with_reason(DiagnosticReason::InterprocessCommunication),
        );
    }
}

pub(crate) fn notify_runtime_with_retry() {
    thread::spawn(|| {
        let notified = retry_until_ready(40, try_notify_runtime, || {
            thread::sleep(Duration::from_millis(50));
        });
        if !notified {
            eprintln!("VibeKey runtime did not become ready for settings reload");
            super::diagnostics::record(
                DiagnosticEvent::new(
                    DiagnosticDomain::Runtime,
                    DiagnosticOperation::Coordinate,
                    DiagnosticState::Failed,
                )
                .with_reason(DiagnosticReason::InterprocessCommunication),
            );
        }
    });
}

pub(crate) fn changed_message() -> u32 {
    settings_snapshot_changed_message()
}

fn load_runtime_applied_settings(
    repository: &impl SettingsRepository,
    confirmed: SettingsRevision,
) -> Option<SettingsSnapshot> {
    let runtime = match read_runtime_snapshot() {
        Ok(runtime) => runtime,
        Err(_) => {
            record_settings_failure(
                DiagnosticOperation::Synchronize,
                DiagnosticReason::InterprocessCommunication,
            );
            return None;
        }
    };
    let snapshot = match repository.load() {
        Ok(snapshot) => snapshot,
        Err(_) => {
            record_settings_failure(DiagnosticOperation::Load, DiagnosticReason::Persistence);
            return None;
        }
    };
    match check_runtime_revision(confirmed, snapshot.revision, runtime.revision) {
        Ok(()) => Some(snapshot),
        Err(reason) => {
            record_settings_failure(DiagnosticOperation::Synchronize, reason);
            None
        }
    }
}

fn check_runtime_revision(
    confirmed: SettingsRevision,
    disk: SettingsRevision,
    runtime: SettingsRevision,
) -> Result<(), DiagnosticReason> {
    if runtime < disk || runtime < confirmed {
        Err(DiagnosticReason::StaleRevision)
    } else if runtime > disk {
        Err(DiagnosticReason::RevisionTracking)
    } else {
        Ok(())
    }
}

fn record_settings_failure(operation: DiagnosticOperation, reason: DiagnosticReason) {
    super::diagnostics::record(
        DiagnosticEvent::new(
            DiagnosticDomain::Settings,
            operation,
            DiagnosticState::Failed,
        )
        .with_reason(reason),
    );
}

fn try_notify_runtime() -> bool {
    let hwnd = unsafe { FindWindowW(RUNTIME_WINDOW_CLASS, None) };
    let Ok(hwnd) = hwnd else {
        return false;
    };
    unsafe {
        PostMessageW(
            Some(hwnd),
            runtime_reload_settings_message(),
            WPARAM(0),
            LPARAM(0),
        )
    }
    .is_ok()
}

fn retry_until_ready(
    attempts: usize,
    mut notify: impl FnMut() -> bool,
    mut wait: impl FnMut(),
) -> bool {
    for _ in 0..attempts {
        if notify() {
            return true;
        }
        wait();
    }
    false
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use vibekey_settings::{
        InMemorySettingsRepository, LanguageMode, TextExpansionEntry, ThemeMode,
    };

    use super::*;

    #[test]
    fn cases_runtime_start_retry_tolerates_initial_absence_and_revision_confirmation_accepts_duplicate_acknowledgement()
     {
        runtime_start_retry_tolerates_initial_absence();
        revision_confirmation_accepts_duplicate_acknowledgement();
    }

    fn runtime_start_retry_tolerates_initial_absence() {
        let attempts = Cell::new(0);
        let waits = Cell::new(0);
        let notified = retry_until_ready(
            5,
            || {
                attempts.set(attempts.get() + 1);
                attempts.get() == 3
            },
            || waits.set(waits.get() + 1),
        );
        assert!(notified);
        assert_eq!(attempts.get(), 3);
        assert_eq!(waits.get(), 2);
    }

    fn revision_confirmation_accepts_duplicate_acknowledgement() {
        let revision = SettingsRevision(7);
        assert_eq!(check_runtime_revision(revision, revision, revision), Ok(()));
    }

    #[test]
    fn revision_confirmation_accepts_newer_and_rejects_stale() {
        let confirmed = SettingsRevision(7);
        for (disk, runtime, expected) in [
            (8, 8, Ok(())),
            (6, 6, Err(DiagnosticReason::StaleRevision)),
            (9, 8, Err(DiagnosticReason::StaleRevision)),
            (8, 9, Err(DiagnosticReason::RevisionTracking)),
        ] {
            assert_eq!(
                check_runtime_revision(
                    confirmed,
                    SettingsRevision(disk),
                    SettingsRevision(runtime)
                ),
                expected
            );
        }
    }

    #[test]
    fn save_rebases_after_conflict_and_only_notifies_on_a_write() {
        let repository = InMemorySettingsRepository::default();
        let confirmed = repository.load().unwrap();
        let mut runtime_settings = confirmed.settings.clone();
        runtime_settings.input.language_mode = LanguageMode::English;
        let runtime_snapshot = repository
            .save(&runtime_settings, Some(confirmed.revision))
            .unwrap();
        let mut sync = SettingsSync {
            repository,
            snapshot: confirmed,
            processed_through: 0,
        };
        let notifications = Cell::new(0);
        let notify = || {
            notifications.set(notifications.get() + 1);
            true
        };

        assert!(sync.save(
            |mut settings| {
                settings.input.language_mode = LanguageMode::English;
                settings
            },
            notify
        ));
        assert_eq!(sync.snapshot, runtime_snapshot);
        assert_eq!(notifications.get(), 0);

        runtime_settings.input.smart_restore = true;
        let concurrent = sync
            .repository
            .save(&runtime_settings, Some(runtime_snapshot.revision))
            .unwrap();
        assert!(sync.save(
            |mut settings| {
                settings.appearance.theme = ThemeMode::Dark;
                settings
            },
            notify
        ));
        let persisted = sync.repository.load().unwrap();
        assert_eq!(persisted.settings.input, concurrent.settings.input);
        assert_eq!(persisted.settings.appearance.theme, ThemeMode::Dark);
        assert_eq!(notifications.get(), 1);

        assert!(!sync.save(
            |mut settings| {
                settings.text_expansions.push(TextExpansionEntry {
                    shortcut: String::new(),
                    value: String::new(),
                });
                settings
            },
            notify
        ));
        assert_eq!(sync.repository.load().unwrap(), persisted);
        assert_eq!(notifications.get(), 1);
    }

    #[test]
    fn no_op_against_cached_settings_is_rechecked_against_disk() {
        let repository = InMemorySettingsRepository::default();
        let confirmed = repository.load().unwrap();
        let mut concurrent = confirmed.settings.clone();
        concurrent.general.start_with_windows = true;
        concurrent.input.language_mode = LanguageMode::English;
        let newest = repository
            .save(&concurrent, Some(confirmed.revision))
            .unwrap();

        let result = save_edit(&repository, &confirmed, |mut settings| {
            settings.general.start_with_windows = false;
            settings
        })
        .unwrap();
        let SaveOutcome::Written(snapshot) = result else {
            panic!("the disk settings required an update");
        };
        assert!(snapshot.revision > newest.revision);
        assert!(!snapshot.settings.general.start_with_windows);
        assert_eq!(snapshot.settings.input.language_mode, LanguageMode::English);
    }
}
