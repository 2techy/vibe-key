//! Ordered settings I/O and coalesced runtime snapshot publication.

use std::{
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, Sender, TryRecvError},
    },
    thread::{self, JoinHandle},
};

use vibekey_diagnostics::{
    DiagnosticDomain, DiagnosticEvent, DiagnosticOperation, DiagnosticReason, DiagnosticState,
    DiagnosticsRecorder, ProcessRole,
};
use vibekey_ipc::RuntimeSnapshot;
use vibekey_settings::{
    FileSettingsRepository, LanguageMode, SettingsError, SettingsRepository, SettingsRevision,
    SettingsSnapshot,
};
use windows::{
    Win32::{
        Foundation::{LPARAM, WPARAM},
        UI::WindowsAndMessaging::{FindWindowW, PostMessageW, PostThreadMessageW, WM_APP},
    },
    core::w,
};

use crate::{
    RuntimeConfig, RuntimeError,
    ipc::{
        compatibility_snapshot_changed_message, settings_snapshot_changed_message,
        write_runtime_snapshot,
    },
};

pub(super) const RUNTIME_SETTINGS_READY: u32 = WM_APP + 18;
const MAX_SAVE_ATTEMPTS: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SettingsRequest {
    Toggle,
    Reload(SettingsRevision),
}

pub(super) struct PreparedSettings {
    pub(super) snapshot: SettingsSnapshot,
    pub(super) config: RuntimeConfig,
    pub(super) recorder: DiagnosticsRecorder,
}

#[derive(Debug)]
pub(super) enum SettingsWorkError {
    Persistence(DiagnosticOperation, SettingsError),
    InvalidConfiguration(RuntimeError),
    WorkerUnavailable(DiagnosticOperation),
}

impl SettingsWorkError {
    pub(super) fn record(self, recorder: &DiagnosticsRecorder) {
        let (operation, reason) = match self {
            Self::Persistence(operation, error) => {
                eprintln!("VibeKey settings {operation:?} failed: {error}");
                (operation, DiagnosticReason::Persistence)
            }
            Self::InvalidConfiguration(error) => {
                eprintln!("Invalid VibeKey runtime settings: {error}");
                (
                    DiagnosticOperation::Apply,
                    DiagnosticReason::InvalidConfiguration,
                )
            }
            Self::WorkerUnavailable(operation) => (operation, DiagnosticReason::Persistence),
        };
        recorder.record(
            DiagnosticEvent::new(
                DiagnosticDomain::Settings,
                operation,
                DiagnosticState::Failed,
            )
            .with_reason(reason),
        );
    }
}

pub(super) struct SettingsCompletion {
    pub(super) request: SettingsRequest,
    pub(super) settings: Option<PreparedSettings>,
}

enum Work {
    Settings(SettingsRequest),
    Publish,
    RetireRecorder(DiagnosticsRecorder),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SnapshotNotifications {
    settings: bool,
    compatibility: bool,
}

impl SnapshotNotifications {
    pub(super) const SETTINGS: Self = Self {
        settings: true,
        compatibility: false,
    };
    pub(super) const COMPATIBILITY: Self = Self {
        settings: false,
        compatibility: true,
    };
    pub(super) const BOTH: Self = Self {
        settings: true,
        compatibility: true,
    };

    fn merge(&mut self, other: Self) {
        self.settings |= other.settings;
        self.compatibility |= other.compatibility;
    }

    fn send(self) {
        let Ok(hwnd) = (unsafe { FindWindowW(None, w!("VibeKey")) }) else {
            return;
        };
        if self.settings {
            let _ = unsafe {
                PostMessageW(
                    Some(hwnd),
                    settings_snapshot_changed_message(),
                    WPARAM(0),
                    LPARAM(0),
                )
            };
        }
        if self.compatibility {
            let _ = unsafe {
                PostMessageW(
                    Some(hwnd),
                    compatibility_snapshot_changed_message(),
                    WPARAM(0),
                    LPARAM(0),
                )
            };
        }
    }
}

struct Publication {
    snapshot: RuntimeSnapshot,
    notifications: SnapshotNotifications,
}

type PendingPublication = Arc<Mutex<Option<Publication>>>;

pub(super) struct SettingsWorker {
    requests: Option<Sender<Work>>,
    completions: Receiver<SettingsCompletion>,
    publication: PendingPublication,
    thread: Option<JoinHandle<()>>,
    retired_recorders: Vec<DiagnosticsRecorder>,
}

impl SettingsWorker {
    pub(super) fn spawn(thread_id: u32, recorder: DiagnosticsRecorder) -> std::io::Result<Self> {
        let (requests, work) = mpsc::channel();
        let (send_completion, completions) = mpsc::channel();
        let publication = PendingPublication::default();
        let worker_publication = Arc::clone(&publication);
        let thread = thread::Builder::new()
            .name("vibekey-runtime-settings".to_owned())
            .spawn(move || {
                run_worker(work, worker_publication, recorder, |completion| {
                    post_completion(&send_completion, thread_id, completion);
                });
            })?;
        Ok(Self {
            requests: Some(requests),
            completions,
            publication,
            thread: Some(thread),
            retired_recorders: Vec::new(),
        })
    }

    pub(super) fn request(&self, request: SettingsRequest) -> Result<(), SettingsWorkError> {
        self.send(Work::Settings(request)).map_err(|_| {
            SettingsWorkError::WorkerUnavailable(match request {
                SettingsRequest::Toggle => DiagnosticOperation::Save,
                SettingsRequest::Reload(_) => DiagnosticOperation::Reload,
            })
        })
    }

    pub(super) fn try_completion(&self) -> Result<SettingsCompletion, TryRecvError> {
        self.completions.try_recv()
    }

    pub(super) fn retire_recorder(&mut self, recorder: DiagnosticsRecorder) {
        // The last recorder handle can wait for disk on drop. Even if the
        // worker has stopped, defer that drop until the hooks are removed.
        if let Err(Work::RetireRecorder(recorder)) = self.send(Work::RetireRecorder(recorder)) {
            self.retired_recorders.push(recorder);
        }
    }

    pub(super) fn publish(
        &self,
        snapshot: RuntimeSnapshot,
        mut notifications: SnapshotNotifications,
    ) -> Result<(), SettingsWorkError> {
        let mut pending = self
            .publication
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let wake = pending.is_none();
        if let Some(previous) = pending.as_ref() {
            notifications.merge(previous.notifications);
        }
        *pending = Some(Publication {
            snapshot,
            notifications,
        });
        if wake && self.send(Work::Publish).is_err() {
            *pending = None;
            return Err(SettingsWorkError::WorkerUnavailable(
                DiagnosticOperation::Synchronize,
            ));
        }
        Ok(())
    }

    fn send(&self, work: Work) -> Result<(), Work> {
        match self.requests.as_ref() {
            Some(sender) => sender.send(work).map_err(|error| error.0),
            None => Err(work),
        }
    }
}

impl Drop for SettingsWorker {
    fn drop(&mut self) {
        // Closing the queue lets accepted toggles finish before the runtime
        // relinquishes its single-instance lock.
        self.requests.take();
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            eprintln!("VibeKey settings worker stopped unexpectedly");
        }
    }
}

fn run_worker(
    work: Receiver<Work>,
    publication: PendingPublication,
    mut recorder: DiagnosticsRecorder,
    complete: impl Fn(SettingsCompletion),
) {
    let repository = FileSettingsRepository::default();
    for work in work {
        match work {
            Work::Settings(request) => {
                let settings = prepare_completion(&repository, request, &mut recorder);
                complete(SettingsCompletion { request, settings });
            }
            Work::Publish => publish(&publication, &recorder),
            Work::RetireRecorder(recorder) => drop(recorder),
        }
    }
}

fn prepare_completion(
    repository: &impl SettingsRepository,
    request: SettingsRequest,
    recorder: &mut DiagnosticsRecorder,
) -> Option<PreparedSettings> {
    let (snapshot, config) = match prepare_settings(repository, request) {
        Ok(Some(settings)) => settings,
        Ok(None) => return None,
        Err(error) => {
            error.record(recorder);
            return None;
        }
    };
    if config.diagnostics_enabled != recorder.is_enabled() {
        *recorder = crate::diagnostics_recorder(config.diagnostics_enabled, ProcessRole::Runtime);
    }
    Some(PreparedSettings {
        snapshot,
        config,
        recorder: recorder.clone(),
    })
}

fn post_completion(
    completions: &Sender<SettingsCompletion>,
    thread_id: u32,
    completion: SettingsCompletion,
) {
    if completions.send(completion).is_ok() {
        // The queue is initialized before the worker starts. If it fills up,
        // the loop also drains completions after any message.
        let _ =
            unsafe { PostThreadMessageW(thread_id, RUNTIME_SETTINGS_READY, WPARAM(0), LPARAM(0)) };
    }
}

fn publish(pending: &PendingPublication, recorder: &DiagnosticsRecorder) {
    let publication = pending
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .take();
    let Some(publication) = publication else {
        return;
    };
    if let Err(error) = write_runtime_snapshot(&publication.snapshot) {
        eprintln!("Failed to publish VibeKey runtime snapshot: {error}");
        recorder.record(
            DiagnosticEvent::new(
                DiagnosticDomain::Settings,
                DiagnosticOperation::Synchronize,
                DiagnosticState::Failed,
            )
            .with_reason(DiagnosticReason::InterprocessCommunication),
        );
        return;
    }
    publication.notifications.send();
}

fn prepare_settings(
    repository: &impl SettingsRepository,
    request: SettingsRequest,
) -> Result<Option<(SettingsSnapshot, RuntimeConfig)>, SettingsWorkError> {
    match request {
        SettingsRequest::Toggle => toggle_settings(repository).map(Some),
        SettingsRequest::Reload(active_revision) => {
            let snapshot = repository.load().map_err(|error| {
                SettingsWorkError::Persistence(DiagnosticOperation::Reload, error)
            })?;
            if snapshot.revision <= active_revision {
                return Ok(None);
            }
            let config = map_config(&snapshot)?;
            Ok(Some((snapshot, config)))
        }
    }
}

fn toggle_settings(
    repository: &impl SettingsRepository,
) -> Result<(SettingsSnapshot, RuntimeConfig), SettingsWorkError> {
    let mut attempt = 1;
    loop {
        let mut snapshot = repository
            .load()
            .map_err(|error| SettingsWorkError::Persistence(DiagnosticOperation::Load, error))?;
        snapshot.settings.input.language_mode =
            opposite_mode(snapshot.settings.input.language_mode);
        let config = map_config(&snapshot)?;
        match repository.save(&snapshot.settings, Some(snapshot.revision)) {
            Ok(saved) => return Ok((saved, config)),
            Err(SettingsError::RevisionConflict { .. }) if attempt < MAX_SAVE_ATTEMPTS => {
                attempt += 1;
            }
            Err(error) => {
                return Err(SettingsWorkError::Persistence(
                    DiagnosticOperation::Save,
                    error,
                ));
            }
        }
    }
}

fn map_config(settings: &SettingsSnapshot) -> Result<RuntimeConfig, SettingsWorkError> {
    RuntimeConfig::try_from(&settings.settings).map_err(SettingsWorkError::InvalidConfiguration)
}

pub(super) const fn opposite_mode(mode: LanguageMode) -> LanguageMode {
    match mode {
        LanguageMode::Vietnamese => LanguageMode::English,
        LanguageMode::English => LanguageMode::Vietnamese,
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use vibekey_composition::InputMethod;
    use vibekey_settings::{AppSettings, InMemorySettingsRepository, TypingMethod};

    use super::*;

    struct InterleavedEdit {
        repository: InMemorySettingsRepository,
        ui_edit_pending: Cell<bool>,
    }

    impl SettingsRepository for InterleavedEdit {
        fn load(&self) -> Result<SettingsSnapshot, SettingsError> {
            self.repository.load()
        }

        fn save(
            &self,
            settings: &AppSettings,
            expected_revision: Option<SettingsRevision>,
        ) -> Result<SettingsSnapshot, SettingsError> {
            if self.ui_edit_pending.replace(false) {
                let mut latest = self.repository.load()?;
                latest.settings.input.typing_method = TypingMethod::VNI;
                self.repository
                    .save(&latest.settings, Some(latest.revision))?;
            }
            self.repository.save(settings, expected_revision)
        }
    }

    #[test]
    fn rapid_toggle_jobs_merge_a_revision_conflict_and_return_the_full_configuration() {
        let repository = InterleavedEdit {
            repository: InMemorySettingsRepository::default(),
            ui_edit_pending: Cell::new(true),
        };
        let initial = repository.load().unwrap();
        let (first, first_config) = prepare_settings(&repository, SettingsRequest::Toggle)
            .unwrap()
            .unwrap();
        assert_eq!(first.revision, SettingsRevision(initial.revision.0 + 2));
        assert_eq!(
            first_config.language_mode,
            opposite_mode(initial.settings.input.language_mode)
        );
        assert_eq!(first_config.engine_config.input_method, InputMethod::Vni);
        assert_eq!(first.settings.input.typing_method, TypingMethod::VNI);
        assert!(
            prepare_settings(&repository, SettingsRequest::Reload(first.revision))
                .unwrap()
                .is_none()
        );

        let (second, second_config) = prepare_settings(&repository, SettingsRequest::Toggle)
            .unwrap()
            .unwrap();
        assert_eq!(second.revision, SettingsRevision(first.revision.0 + 1));
        assert_eq!(
            second_config.language_mode,
            initial.settings.input.language_mode
        );
        assert_eq!(second_config.engine_config.input_method, InputMethod::Vni);
    }
}
