//! Distribution-neutral signed update manifest schema.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::MAX_ARTIFACT_SIZE;

/// Validation error for the signed, distribution-neutral manifest contract.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum ManifestError {
    /// The manifest schema is not supported by this application version.
    #[error("unsupported update manifest schema: {0}")]
    UnsupportedSchema(u32),
    /// The release version is not valid semantic versioning.
    #[error("invalid semantic version: {0}")]
    InvalidVersion(String),
    /// A required manifest invariant was violated.
    #[error("update manifest is invalid: {0}")]
    Invalid(String),
    /// An artifact exceeds the common signed-manifest size policy.
    #[error("update artifact is larger than the allowed limit")]
    ArtifactTooLarge,
}

/// Metadata for one platform-specific artifact in a signed update manifest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetManifest {
    /// Stable target identifier such as `windows-x64` or `macos-aarch64`.
    pub id: String,
    /// Fully qualified HTTPS artifact URL.
    pub url: String,
    /// Expected artifact length in bytes.
    pub size: u64,
    /// Lowercase hexadecimal SHA-256 digest.
    pub sha256: String,
}

impl TargetManifest {
    /// Validates target identity, transport URL, size, and digest encoding.
    pub fn validate(&self) -> Result<(), ManifestError> {
        if !is_safe_target_id(&self.id) {
            return Err(ManifestError::Invalid(format!(
                "invalid or unsafe target id: {}",
                self.id
            )));
        }
        validate_https_url(&self.url)?;
        if self.size == 0 || self.size > MAX_ARTIFACT_SIZE {
            return Err(ManifestError::ArtifactTooLarge);
        }
        if !is_lowercase_hex_digest(&self.sha256) {
            return Err(ManifestError::Invalid(
                "sha256 must be 64 lowercase hexadecimal characters".to_owned(),
            ));
        }
        Ok(())
    }
}

/// Signed update manifest containing artifacts for supported platforms.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateManifest {
    /// Manifest schema version.
    pub schema: u32,
    /// Product semantic version.
    pub version: String,
    /// Public release tag.
    pub tag: String,
    /// Publication timestamp.
    pub published_at: String,
    /// Platform-specific artifacts available for this release.
    pub targets: Vec<TargetManifest>,
}

/// A manifest update candidate selected for a platform adapter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateInfo {
    /// Verified signed manifest containing the selected target.
    pub manifest: UpdateManifest,
    /// Target selected using platform-provided preference order.
    pub target: TargetManifest,
    /// Artifact URL copied from the selected target.
    pub artifact_url: String,
}

impl UpdateManifest {
    /// Validates the signed release metadata and every target artifact.
    pub fn validate(&self) -> Result<(), ManifestError> {
        if self.schema != 2 {
            return Err(ManifestError::UnsupportedSchema(self.schema));
        }
        semver::Version::parse(&self.version)
            .map_err(|_| ManifestError::InvalidVersion(self.version.clone()))?;
        self.validate_release_metadata()?;
        let mut seen_ids = HashSet::new();
        for target in &self.targets {
            target.validate()?;
            if !seen_ids.insert(&target.id) {
                return Err(ManifestError::Invalid(format!(
                    "duplicate target id in manifest: {}",
                    target.id
                )));
            }
        }
        Ok(())
    }

    /// Selects the first target matching the platform adapter's preferences.
    pub fn select_target(&self, preferences: &[&str]) -> Option<&TargetManifest> {
        preferences
            .iter()
            .find_map(|preference| self.targets.iter().find(|target| target.id == *preference))
    }

    fn validate_release_metadata(&self) -> Result<(), ManifestError> {
        if self.tag != format!("v{}", self.version) {
            return Err(ManifestError::Invalid(
                "tag does not match version".to_owned(),
            ));
        }
        if self.published_at.trim().is_empty() {
            return Err(ManifestError::Invalid(
                "published_at is required".to_owned(),
            ));
        }
        if self.targets.is_empty() || self.targets.len() > 64 {
            return Err(ManifestError::Invalid(
                "targets list count must be between 1 and 64".to_owned(),
            ));
        }
        Ok(())
    }
}

fn is_safe_target_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"-_".contains(&byte))
}

pub(crate) fn validate_https_url(url: &str) -> Result<(), ManifestError> {
    let Some(rest) = url.strip_prefix("https://") else {
        return Err(ManifestError::Invalid(format!(
            "url must be absolute HTTPS: {url}"
        )));
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if host.is_empty() || host.contains('@') {
        return Err(ManifestError::Invalid(
            "url must not contain user credentials or an empty host".to_owned(),
        ));
    }
    if url.contains('#') {
        return Err(ManifestError::Invalid(
            "url must not contain a fragment".to_owned(),
        ));
    }
    Ok(())
}

fn is_lowercase_hex_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cases_target_selection_respects_platform_preference_order_and_manifest_rejects_duplicate_targets()
     {
        target_selection_respects_platform_preference_order();
        manifest_rejects_duplicate_targets();
    }

    fn target_selection_respects_platform_preference_order() {
        let manifest = UpdateManifest {
            schema: 2,
            version: "1.5.0".into(),
            tag: "v1.5.0".into(),
            published_at: "2026-08-01T00:00:00Z".into(),
            targets: vec![
                TargetManifest {
                    id: "windows-x64".into(),
                    url: "https://example.com/windows-x64.exe".into(),
                    size: 1,
                    sha256: "a".repeat(64),
                },
                TargetManifest {
                    id: "macos-aarch64".into(),
                    url: "https://example.com/macos-aarch64.dmg".into(),
                    size: 1,
                    sha256: "b".repeat(64),
                },
            ],
        };

        assert_eq!(
            manifest
                .select_target(&["macos-aarch64", "windows-x64"])
                .map(|target| target.id.as_str()),
            Some("macos-aarch64")
        );
    }

    fn manifest_rejects_duplicate_targets() {
        let target = TargetManifest {
            id: "windows-x64".into(),
            url: "https://example.com/windows-x64.exe".into(),
            size: 1,
            sha256: "a".repeat(64),
        };
        let manifest = UpdateManifest {
            schema: 2,
            version: "1.5.0".into(),
            tag: "v1.5.0".into(),
            published_at: "2026-08-01T00:00:00Z".into(),
            targets: vec![target.clone(), target],
        };

        assert!(matches!(
            manifest.validate(),
            Err(ManifestError::Invalid(_))
        ));
    }
}
