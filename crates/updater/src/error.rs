use thiserror::Error;

use crate::ManifestError;

#[derive(Debug, Error)]
pub enum UpdateError {
    #[error("update signing public key is not configured")]
    MissingPublicKey,
    #[error("public update repository is not configured")]
    MissingReleaseEndpoint,
    #[error("HTTP {status} from {url}")]
    Http { status: u16, url: String },
    #[error("request to {url} failed: {message}")]
    Network { url: String, message: String },
    #[error("update metadata exceeds the allowed size")]
    MetadataTooLarge,
    #[error("update manifest signature is invalid")]
    InvalidSignature,
    #[error("update manifest is invalid: {0}")]
    InvalidManifest(String),
    #[error("unsupported update manifest schema: {0}")]
    UnsupportedSchema(u32),
    #[error("unsupported target architecture: {0}")]
    UnsupportedArchitecture(String),
    #[error("invalid semantic version: {0}")]
    InvalidVersion(String),
    #[error("installer is larger than the allowed limit")]
    InstallerTooLarge,
    #[error("installer size does not match the manifest")]
    SizeMismatch,
    #[error("installer checksum does not match the manifest")]
    ChecksumMismatch,
    #[error("no compatible installer target was found in manifest")]
    NoCompatibleTarget,
    #[error("update cache is unavailable")]
    CacheUnavailable,
    #[error("failed to read or write update data")]
    Io(#[from] std::io::Error),
}

impl UpdateError {
    pub(crate) fn from_manifest(error: ManifestError) -> Self {
        match error {
            ManifestError::UnsupportedSchema(schema) => Self::UnsupportedSchema(schema),
            ManifestError::InvalidVersion(version) => Self::InvalidVersion(version),
            ManifestError::Invalid(message) => Self::InvalidManifest(message),
            ManifestError::ArtifactTooLarge => Self::InstallerTooLarge,
        }
    }
}
