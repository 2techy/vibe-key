//! Platform-neutral update coordination and delivery contracts.
//!
//! Network, package-manager, process, and UI integrations implement these
//! contracts outside this crate. [`UpdateCoordinator`] is the single authority
//! for the revisioned state observed by those adapters.

use std::fmt::Display;

use serde::{Deserialize, Serialize};

#[cfg(feature = "http")]
mod client;
#[cfg(feature = "http")]
mod error;
mod manifest;

#[cfg(feature = "http")]
pub use client::{DownloadProgress, UpdateClient, verify_artifact_file};
#[cfg(feature = "http")]
pub use error::UpdateError;
pub use manifest::{ManifestError, TargetManifest, UpdateInfo, UpdateManifest};

#[cfg(feature = "http")]
const MANIFEST_ASSET_NAME: &str = "update.json";
#[cfg(feature = "http")]
const SIGNATURE_ASSET_NAME: &str = "update.json.minisig";
const MAX_ARTIFACT_SIZE: u64 = 250 * 1024 * 1024;

/// Returns the embedded public key used by HTTP update backends.
#[cfg(feature = "http")]
pub fn embedded_public_key() -> Option<&'static str> {
    option_env!("VIBEKEY_UPDATE_PUBLIC_KEY").filter(|key| !key.trim().is_empty())
}

/// Why an update check was requested.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateTrigger {
    /// A background check that must not surface transient failures to the user.
    Automatic,
    /// An explicit user action whose failure should be visible.
    Manual,
}

/// User-visible availability of an update.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum UpdateAvailability {
    /// No check result is available yet.
    #[default]
    Unknown,
    /// A check is currently active.
    Checking,
    /// The installed version is current.
    UpToDate,
    /// A newer version is available.
    Available { version: String },
    /// The active distribution channel cannot provide update checks.
    Unavailable,
    /// A manually requested operation failed.
    Error,
}

/// User-visible progress of the active update operation.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum UpdateOperation {
    /// No install operation is active.
    #[default]
    Idle,
    /// A verified update candidate is being downloaded.
    Downloading { progress: u8 },
    /// The verified artifact is ready to install.
    ReadyToInstall,
    /// Installation is waiting for the resident runtime to exit.
    WaitingForRuntime,
    /// The runtime did not exit and needs explicit force-exit consent.
    ConfirmForceExit,
    /// The platform installer is starting.
    LaunchingInstaller,
}

/// Immutable state published to tray and settings UI observers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateSnapshot {
    /// Monotonically increasing revision within the owning coordinator.
    pub revision: u64,
    /// Current update availability.
    pub availability: UpdateAvailability,
    /// Current install operation.
    pub operation: UpdateOperation,
    /// Diagnostic detail for a visible manual failure.
    pub error: Option<String>,
}

impl UpdateSnapshot {
    /// Creates a cached snapshot for a known available version.
    pub fn available(version: impl Into<String>) -> Self {
        Self {
            availability: UpdateAvailability::Available {
                version: version.into(),
            },
            ..Self::default()
        }
    }

    /// Returns whether the tray should advertise an available update.
    pub fn update_available(&self) -> bool {
        matches!(self.availability, UpdateAvailability::Available { .. })
    }
}

/// Result produced by a distribution-specific update check backend.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckOutcome<C> {
    /// The installed version is current.
    UpToDate,
    /// A candidate is available and has passed backend metadata verification.
    Available { version: String, candidate: C },
    /// The distribution channel cannot check from this environment.
    Unavailable,
}

/// Backend capable of discovering update candidates.
pub trait UpdateBackend {
    /// Backend-specific candidate retained for a later download.
    type Candidate;
    /// Backend error type.
    type Error: Display;

    /// Checks for an update relative to `current_version`.
    fn check(&self, current_version: &str) -> Result<CheckOutcome<Self::Candidate>, Self::Error>;
}

/// Artifact whose integrity and authenticity were accepted by its backend.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedArtifact<T>(T);

impl<T> VerifiedArtifact<T> {
    /// Verifies an artifact at the backend trust boundary before wrapping it.
    pub fn try_from_backend<E>(
        inner: T,
        verify: impl FnOnce(&T) -> Result<(), E>,
    ) -> Result<Self, E> {
        verify(&inner)?;
        Ok(Self(inner))
    }

    /// Borrows the backend-specific artifact.
    pub fn as_inner(&self) -> &T {
        &self.0
    }

    /// Returns the backend-specific artifact.
    pub fn into_inner(self) -> T {
        self.0
    }
}

/// Backend extension capable of producing a fully verified artifact.
pub trait DownloadBackend: UpdateBackend {
    /// Backend-specific verified artifact payload.
    type Artifact;

    /// Downloads and verifies a candidate before exposing it.
    fn download(
        &self,
        candidate: &Self::Candidate,
        progress: &mut dyn FnMut(u8),
    ) -> Result<VerifiedArtifact<Self::Artifact>, Self::Error>;
}

/// Platform adapter capable of installing a verified artifact.
pub trait UpdateInstaller<A> {
    /// Platform-specific install error.
    type Error: Display;

    /// Starts installation of an artifact already verified by its backend.
    fn install(&self, artifact: VerifiedArtifact<A>) -> Result<(), Self::Error>;
}

#[cfg(feature = "http")]
impl UpdateBackend for UpdateClient {
    type Candidate = UpdateInfo;
    type Error = UpdateError;

    fn check(&self, current_version: &str) -> Result<CheckOutcome<Self::Candidate>, Self::Error> {
        UpdateClient::check(self, current_version)
    }
}

#[cfg(feature = "http")]
impl DownloadBackend for UpdateClient {
    type Artifact = (UpdateInfo, std::path::PathBuf);

    fn download(
        &self,
        candidate: &Self::Candidate,
        progress: &mut dyn FnMut(u8),
    ) -> Result<VerifiedArtifact<Self::Artifact>, Self::Error> {
        let path = UpdateClient::download(self, candidate, |status| {
            let percent = status
                .downloaded
                .saturating_mul(100)
                .checked_div(status.total)
                .unwrap_or(0)
                .min(100) as u8;
            progress(percent);
        })?;
        VerifiedArtifact::try_from_backend((candidate.clone(), path), |(update, path)| {
            verify_artifact_file(path, &update.target)
        })
    }
}

/// Token proving ownership of an active asynchronous operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OperationToken(u64);

/// Error returned when another update operation is already active.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OperationInProgress;

impl Display for OperationInProgress {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("an update operation is already in progress")
    }
}

impl std::error::Error for OperationInProgress {}

/// Owns update operation sequencing and revisioned observer state.
#[derive(Debug, Default)]
pub struct UpdateCoordinator {
    snapshot: UpdateSnapshot,
    next_operation: u64,
    active: Option<OperationToken>,
    availability_before_check: Option<UpdateAvailability>,
}

impl UpdateCoordinator {
    /// Restores a coordinator from a persisted observer snapshot.
    pub fn from_snapshot(mut snapshot: UpdateSnapshot) -> Self {
        snapshot.operation = UpdateOperation::Idle;
        snapshot.error = None;
        Self {
            snapshot,
            ..Self::default()
        }
    }

    /// Returns the latest immutable observer snapshot.
    pub fn snapshot(&self) -> UpdateSnapshot {
        self.snapshot.clone()
    }

    /// Starts a deduplicated update check.
    pub fn begin_check(
        &mut self,
        _trigger: UpdateTrigger,
    ) -> Result<OperationToken, OperationInProgress> {
        let token = self.begin_operation()?;
        self.availability_before_check = Some(self.snapshot.availability.clone());
        self.snapshot.availability = UpdateAvailability::Checking;
        self.snapshot.error = None;
        self.publish();
        Ok(token)
    }

    /// Completes a check and ignores stale operation tokens.
    pub fn finish_check<C>(&mut self, token: OperationToken, outcome: CheckOutcome<C>) -> bool {
        if !self.finish_operation(token) {
            return false;
        }
        self.availability_before_check = None;
        self.snapshot.availability = match outcome {
            CheckOutcome::UpToDate => UpdateAvailability::UpToDate,
            CheckOutcome::Available { version, .. } => UpdateAvailability::Available { version },
            CheckOutcome::Unavailable => UpdateAvailability::Unavailable,
        };
        self.snapshot.error = None;
        self.publish();
        true
    }

    /// Records a failed check using the trigger-specific visibility policy.
    pub fn fail_check(
        &mut self,
        token: OperationToken,
        trigger: UpdateTrigger,
        error: impl Into<String>,
    ) -> bool {
        if !self.finish_operation(token) {
            return false;
        }
        let previous = self
            .availability_before_check
            .take()
            .unwrap_or(UpdateAvailability::Unknown);
        if trigger == UpdateTrigger::Manual {
            self.set_error(error);
        } else {
            self.snapshot.availability = previous;
            self.snapshot.error = None;
            self.publish();
        }
        true
    }

    /// Starts downloading the currently available version.
    pub fn begin_download(
        &mut self,
        version: impl Into<String>,
    ) -> Result<OperationToken, OperationInProgress> {
        let token = self.begin_operation()?;
        self.snapshot.availability = UpdateAvailability::Available {
            version: version.into(),
        };
        self.snapshot.operation = UpdateOperation::Downloading { progress: 0 };
        self.snapshot.error = None;
        self.publish();
        Ok(token)
    }

    /// Publishes download progress for the active operation.
    pub fn report_download(&mut self, token: OperationToken, progress: u8) -> bool {
        if self.active != Some(token) {
            return false;
        }
        self.snapshot.operation = UpdateOperation::Downloading {
            progress: progress.min(100),
        };
        self.publish();
        true
    }

    /// Makes a fully verified download available to the installer adapter.
    pub fn finish_download(&mut self, token: OperationToken) -> bool {
        if !self.finish_operation(token) {
            return false;
        }
        self.snapshot.operation = UpdateOperation::ReadyToInstall;
        self.publish();
        true
    }

    /// Fails the active manual operation and makes the error visible.
    pub fn fail_operation(&mut self, token: OperationToken, error: impl Into<String>) -> bool {
        if !self.finish_operation(token) {
            return false;
        }
        self.set_error(error);
        true
    }

    /// Starts a deduplicated install operation for a ready artifact.
    pub fn begin_install(&mut self) -> Result<OperationToken, OperationInProgress> {
        let token = self.begin_operation()?;
        self.snapshot.operation = UpdateOperation::WaitingForRuntime;
        self.snapshot.error = None;
        self.publish();
        Ok(token)
    }

    /// Transitions the active platform installer operation.
    pub fn set_install_operation(
        &mut self,
        token: OperationToken,
        operation: UpdateOperation,
    ) -> bool {
        if self.active != Some(token) {
            return false;
        }
        debug_assert!(matches!(
            operation,
            UpdateOperation::WaitingForRuntime
                | UpdateOperation::ConfirmForceExit
                | UpdateOperation::LaunchingInstaller
        ));
        self.snapshot.operation = operation;
        self.snapshot.error = None;
        self.publish();
        true
    }

    /// Cancels an active install while retaining its verified artifact.
    pub fn cancel_install(&mut self, token: OperationToken) -> bool {
        if !self.finish_operation(token) {
            return false;
        }
        self.snapshot.operation = UpdateOperation::ReadyToInstall;
        self.publish();
        true
    }

    /// Reconciles an asynchronous platform report with the active operation.
    pub fn adopt_snapshot(&mut self, token: OperationToken, mut snapshot: UpdateSnapshot) -> bool {
        if !self.finish_operation(token) {
            return false;
        }
        snapshot.revision = snapshot
            .revision
            .max(self.snapshot.revision)
            .wrapping_add(1);
        snapshot.operation = UpdateOperation::Idle;
        self.snapshot = snapshot;
        self.availability_before_check = None;
        true
    }

    fn begin_operation(&mut self) -> Result<OperationToken, OperationInProgress> {
        if self.active.is_some() {
            return Err(OperationInProgress);
        }
        self.next_operation = self.next_operation.wrapping_add(1).max(1);
        let token = OperationToken(self.next_operation);
        self.active = Some(token);
        Ok(token)
    }

    fn finish_operation(&mut self, token: OperationToken) -> bool {
        if self.active != Some(token) {
            return false;
        }
        self.active = None;
        true
    }

    fn set_error(&mut self, error: impl Into<String>) {
        self.snapshot.availability = UpdateAvailability::Error;
        self.snapshot.operation = UpdateOperation::Idle;
        self.snapshot.error = Some(error.into());
        self.publish();
    }

    fn publish(&mut self) {
        self.snapshot.revision = self.snapshot.revision.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cases_check_is_deduplicated_and_stale_completion_is_ignored_and_automatic_errors_restore_previous_status()
     {
        check_is_deduplicated_and_stale_completion_is_ignored();
        automatic_errors_restore_previous_status();
    }

    fn check_is_deduplicated_and_stale_completion_is_ignored() {
        let mut coordinator = UpdateCoordinator::default();
        let token = coordinator.begin_check(UpdateTrigger::Manual).unwrap();
        assert_eq!(
            coordinator.begin_check(UpdateTrigger::Manual),
            Err(OperationInProgress)
        );
        assert!(coordinator.finish_check(
            token,
            CheckOutcome::Available {
                version: "1.6.0".into(),
                candidate: (),
            }
        ));
        assert!(!coordinator.finish_check(token, CheckOutcome::<()>::UpToDate));
        assert!(coordinator.snapshot().update_available());
    }

    fn automatic_errors_restore_previous_status() {
        let mut coordinator = UpdateCoordinator::from_snapshot(UpdateSnapshot::available("1.6.0"));
        let token = coordinator.begin_check(UpdateTrigger::Automatic).unwrap();
        coordinator.fail_check(token, UpdateTrigger::Automatic, "offline");
        assert_eq!(
            coordinator.snapshot().availability,
            UpdateAvailability::Available {
                version: "1.6.0".into()
            }
        );
        assert_eq!(coordinator.snapshot().error, None);
    }

    #[test]
    fn cases_manual_errors_are_visible_and_only_active_download_can_publish_progress() {
        manual_errors_are_visible();
        only_active_download_can_publish_progress();
    }

    fn manual_errors_are_visible() {
        let mut coordinator = UpdateCoordinator::default();
        let token = coordinator.begin_check(UpdateTrigger::Manual).unwrap();
        coordinator.fail_check(token, UpdateTrigger::Manual, "offline");
        assert_eq!(
            coordinator.snapshot().availability,
            UpdateAvailability::Error
        );
        assert_eq!(coordinator.snapshot().error.as_deref(), Some("offline"));
    }

    fn only_active_download_can_publish_progress() {
        let mut coordinator = UpdateCoordinator::default();
        let token = coordinator.begin_download("1.6.0").unwrap();
        assert!(coordinator.report_download(token, 120));
        assert_eq!(
            coordinator.snapshot().operation,
            UpdateOperation::Downloading { progress: 100 }
        );
        assert!(coordinator.finish_download(token));
        assert!(!coordinator.report_download(token, 50));
    }
}
