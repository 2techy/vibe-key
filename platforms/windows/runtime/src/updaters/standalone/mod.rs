use std::{path::PathBuf, sync::Mutex};

use vibekey_updater::{
    CheckOutcome, DownloadBackend, UpdateBackend, UpdateClient, VerifiedArtifact,
    embedded_public_key, verify_artifact_file,
};
pub use vibekey_updater::{UpdateError, UpdateInfo};

use super::check::{self, CheckReport, CheckStatus, CheckTrigger, UpdateState};

mod state;
mod target;

pub use state::cleanup_update_cache;
use target::TargetArchitecture;

const PRODUCTION_UPDATE_URL: &str = "https://github.com/2techy/vibe-key/releases/latest/download";

fn current_version() -> &'static str {
    crate::application_version().unwrap_or("0.0.0")
}

fn client() -> Result<UpdateClient, UpdateError> {
    let public_key = embedded_public_key().ok_or(UpdateError::MissingPublicKey)?;
    let architecture = TargetArchitecture::current()?;
    Ok(
        UpdateClient::new(PRODUCTION_UPDATE_URL, public_key).for_platform(
            state::update_cache_dir()?,
            architecture.preferred_targets(),
            "installer.exe",
        ),
    )
}

static VERIFIED_UPDATE: Mutex<Option<UpdateInfo>> = Mutex::new(None);

pub fn open_updates() {
    let Ok(path) = std::env::current_exe() else {
        return;
    };
    if let Err(error) = std::process::Command::new(path)
        .args(["--settings", "--page=about", "--check-update"])
        .spawn()
    {
        eprintln!("Failed to open updater: {error}");
    }
}

fn provider() -> CheckStatus {
    let client = match client() {
        Ok(client) => client,
        Err(error) => {
            return CheckStatus::Error {
                message: error.to_string(),
            };
        }
    };
    match UpdateBackend::check(&client, current_version()) {
        Ok(CheckOutcome::UpToDate) => {
            cache_update(None);
            CheckStatus::UpToDate
        }
        Ok(CheckOutcome::Available {
            version,
            candidate: update,
        }) => {
            cache_update(Some(update));
            CheckStatus::Available { version }
        }
        Ok(CheckOutcome::Unavailable) => CheckStatus::Unavailable,
        Err(error) => {
            cache_update(None);
            CheckStatus::Error {
                message: error.to_string(),
            }
        }
    }
}

fn cache_update(update: Option<UpdateInfo>) {
    if let Ok(mut cached) = VERIFIED_UPDATE.lock() {
        *cached = update;
    }
}

pub fn verified_update() -> Option<UpdateInfo> {
    VERIFIED_UPDATE
        .lock()
        .ok()
        .and_then(|cached| cached.clone())
}

/// Downloads and verifies a standalone installer before returning it.
pub fn download_update(
    update: &UpdateInfo,
    mut progress: impl FnMut(u8),
) -> Result<VerifiedArtifact<(UpdateInfo, PathBuf)>, UpdateError> {
    DownloadBackend::download(&client()?, update, &mut progress)
}

/// Re-verifies a downloaded installer immediately before execution.
pub fn verify_installer_file(
    path: &std::path::Path,
    target: &vibekey_updater::TargetManifest,
) -> Result<(), UpdateError> {
    verify_artifact_file(path, target)
}

pub fn auto_check<C>(enabled: bool, complete: C)
where
    C: FnOnce(CheckReport) + Send + 'static,
{
    check::run(
        "standalone-update-state.json",
        CheckTrigger::Automatic,
        enabled,
        current_version().to_string(),
        provider,
        complete,
    );
}

pub fn check_updates<C>(trigger: CheckTrigger, complete: C)
where
    C: FnOnce(CheckReport) + Send + 'static,
{
    check::run(
        "standalone-update-state.json",
        trigger,
        true,
        current_version().to_string(),
        provider,
        complete,
    );
}

pub fn cached_state() -> UpdateState {
    let mut state = UpdateState::load("standalone-update-state.json");
    state.sync_version(current_version());
    state
}

#[cfg(test)]
mod tests {
    use vibekey_updater::{TargetManifest, UpdateManifest};

    use super::*;

    #[test]
    fn verified_update_cache_round_trips() {
        let target = TargetManifest {
            id: "windows-x64".into(),
            url: "https://github.com/2techy/vibe-key/releases/download/v1.6.0/setup.exe".into(),
            size: 42,
            sha256: "a".repeat(64),
        };
        let update = UpdateInfo {
            manifest: UpdateManifest {
                schema: 2,
                version: "1.6.0".into(),
                tag: "v1.6.0".into(),
                published_at: "2026-08-01T00:00:00Z".into(),
                targets: vec![target.clone()],
            },
            target,
            artifact_url: "https://github.com/2techy/vibe-key/releases/download/v1.6.0/setup.exe"
                .into(),
        };

        cache_update(Some(update.clone()));
        assert_eq!(verified_update(), Some(update));
        cache_update(None);
    }
}
