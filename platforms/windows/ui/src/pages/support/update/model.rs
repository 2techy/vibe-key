//! Pure localized view model for update status and details.

use vibekey_localization::{LanguageConfig, LanguageKey};

use crate::components::status_banner::{StatusBannerProps, StatusKind};
#[cfg(feature = "standalone-distribution")]
use crate::state::UpdateOperation;
use crate::state::{UpdateAvailability, UpdateDelivery, UpdateViewState};

pub(super) fn last_checked(language: LanguageConfig, timestamp: Option<u64>) -> String {
    timestamp
        .and_then(crate::effects::format_local_timestamp)
        .map(|time| language.format(LanguageKey::SupportLastChecked, &[("time", &time)]))
        .unwrap_or_else(|| {
            language
                .text(LanguageKey::SupportLastCheckedNever)
                .to_owned()
        })
}

pub(super) fn update_description(
    language: LanguageConfig,
    state: &UpdateViewState,
    delivery: UpdateDelivery,
) -> String {
    let snapshot = &state.snapshot;
    match (&snapshot.availability, &snapshot.operation) {
        #[cfg(feature = "standalone-distribution")]
        (_, UpdateOperation::Downloading { progress }) => language.format(
            LanguageKey::AboutVersionDownloading,
            &[("percent", &progress.to_string())],
        ),
        #[cfg(feature = "standalone-distribution")]
        (_, UpdateOperation::ReadyToInstall) => {
            language.text(LanguageKey::AboutVersionReady).to_owned()
        }
        #[cfg(feature = "standalone-distribution")]
        (_, UpdateOperation::WaitingForRuntime) => language
            .text(LanguageKey::AboutVersionWaitingForRuntimeExit)
            .to_owned(),
        #[cfg(feature = "standalone-distribution")]
        (_, UpdateOperation::ConfirmForceExit) => language
            .text(LanguageKey::AboutVersionConfirmForceExit)
            .to_owned(),
        #[cfg(feature = "standalone-distribution")]
        (_, UpdateOperation::LaunchingInstaller) => language
            .text(LanguageKey::AboutVersionLaunchingInstaller)
            .to_owned(),
        (UpdateAvailability::Checking, _) => language.format(
            LanguageKey::AboutVersionChecking,
            &[("version", current_version())],
        ),
        (UpdateAvailability::Available { version }, _) => {
            available_description(language, delivery, version)
        }
        (UpdateAvailability::UpToDate, _) => language.format(
            LanguageKey::AboutVersionLatest,
            &[("version", current_version())],
        ),
        (UpdateAvailability::Error, _) => snapshot
            .error
            .clone()
            .unwrap_or_else(|| language.text(LanguageKey::AboutVersionError).to_owned()),
        (UpdateAvailability::Unknown | UpdateAvailability::Unavailable, _) => language.format(
            LanguageKey::AboutVersionCurrent,
            &[("version", current_version())],
        ),
    }
}

fn available_description(
    language: LanguageConfig,
    delivery: UpdateDelivery,
    version: &str,
) -> String {
    match delivery {
        #[cfg(feature = "standalone-distribution")]
        UpdateDelivery::Installer => language.format(
            LanguageKey::AboutVersionAvailable,
            &[("available", version), ("current", current_version())],
        ),
        #[cfg(feature = "msix-distribution")]
        UpdateDelivery::MicrosoftStore => language.format(
            LanguageKey::AboutVersionStoreAvailable,
            &[("available", version), ("current", current_version())],
        ),
    }
}

pub(super) fn update_banner(
    language: LanguageConfig,
    state: &UpdateViewState,
) -> Option<StatusBannerProps> {
    if !state.status_visible {
        return None;
    }
    let message = update_description(language, state, UpdateDelivery::current());
    #[cfg(feature = "standalone-distribution")]
    if let Some((title, kind)) = operation_banner(state.snapshot.operation.clone()) {
        return Some(banner(language, title, message, kind));
    }
    let (title, kind) = availability_banner(&state.snapshot.availability)?;
    Some(banner(language, title, message, kind))
}

fn availability_banner(availability: &UpdateAvailability) -> Option<(LanguageKey, StatusKind)> {
    match availability {
        UpdateAvailability::UpToDate => {
            Some((LanguageKey::SupportUpToDateTitle, StatusKind::Success))
        }
        UpdateAvailability::Available { .. } => {
            Some((LanguageKey::SupportAvailableTitle, StatusKind::Information))
        }
        UpdateAvailability::Error => Some((LanguageKey::AboutVersionError, StatusKind::Error)),
        UpdateAvailability::Checking => Some((
            LanguageKey::AboutVersionCheckingButton,
            StatusKind::Information,
        )),
        UpdateAvailability::Unavailable => {
            Some((LanguageKey::SupportUnavailableTitle, StatusKind::Warning))
        }
        UpdateAvailability::Unknown => None,
    }
}

#[cfg(feature = "standalone-distribution")]
fn operation_banner(operation: UpdateOperation) -> Option<(LanguageKey, StatusKind)> {
    match operation {
        UpdateOperation::Downloading { .. } => Some((
            LanguageKey::AboutVersionDownloadingButton,
            StatusKind::Information,
        )),
        UpdateOperation::ReadyToInstall => {
            Some((LanguageKey::AboutVersionReady, StatusKind::Success))
        }
        UpdateOperation::WaitingForRuntime | UpdateOperation::ConfirmForceExit => Some((
            LanguageKey::AboutVersionConfirmForceExit,
            StatusKind::Warning,
        )),
        UpdateOperation::LaunchingInstaller => Some((
            LanguageKey::AboutVersionLaunchingInstaller,
            StatusKind::Information,
        )),
        UpdateOperation::Idle => None,
    }
}

fn banner(
    language: LanguageConfig,
    title: LanguageKey,
    message: String,
    kind: StatusKind,
) -> StatusBannerProps {
    StatusBannerProps {
        title: language.text(title).to_owned(),
        message,
        kind,
        closable: false,
    }
}

pub(super) fn current_version() -> &'static str {
    vibekey_windows_runtime::application_version().unwrap_or("unknown")
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibekey_localization::ResolvedLanguage;

    #[test]
    fn cases_availability_maps_to_semantic_banners_and_cached_outcome_is_hidden_until_this_session_checks()
     {
        availability_maps_to_semantic_banners();
        cached_outcome_is_hidden_until_this_session_checks();
    }

    fn availability_maps_to_semantic_banners() {
        let language = LanguageConfig::from_resolved(ResolvedLanguage::English);
        let cases = [
            (UpdateAvailability::UpToDate, Some(StatusKind::Success)),
            (
                UpdateAvailability::Available {
                    version: "2.0.0".to_owned(),
                },
                Some(StatusKind::Information),
            ),
            (UpdateAvailability::Unavailable, Some(StatusKind::Warning)),
            (UpdateAvailability::Error, Some(StatusKind::Error)),
            (UpdateAvailability::Unknown, None),
        ];
        for (availability, expected) in cases {
            let state = UpdateViewState {
                snapshot: vibekey_updater::UpdateSnapshot {
                    availability,
                    ..Default::default()
                },
                status_visible: true,
                ..Default::default()
            };
            assert_eq!(
                update_banner(language, &state).map(|value| value.kind),
                expected
            );
        }
    }

    fn cached_outcome_is_hidden_until_this_session_checks() {
        let language = LanguageConfig::from_resolved(ResolvedLanguage::English);
        let state = UpdateViewState {
            snapshot: vibekey_updater::UpdateSnapshot {
                availability: UpdateAvailability::UpToDate,
                ..Default::default()
            },
            ..Default::default()
        };

        assert!(update_banner(language, &state).is_none());
    }
}
