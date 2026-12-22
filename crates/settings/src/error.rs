use thiserror::Error;

/// Errors produced while validating or persisting application settings.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum SettingsError {
    /// The settings document could not be read.
    #[error("failed to load settings")]
    LoadFailed,
    /// The settings document could not be written atomically.
    #[error("failed to save settings")]
    SaveFailed,
    /// The serialized document is malformed.
    #[error("invalid settings format")]
    InvalidFormat,
    /// At least one setting fails product validation.
    #[error("settings contain an invalid value")]
    InvalidValue,
    /// The document schema is newer than this application supports.
    #[error("settings use unsupported schema version {0}")]
    UnsupportedSchemaVersion(u16),
    /// The document changed after the caller loaded it.
    #[error("settings revision conflict: expected {expected}, found {actual}")]
    RevisionConflict {
        /// Revision the caller intended to replace.
        expected: u64,
        /// Revision currently stored by the repository.
        actual: u64,
    },
    /// The revision counter cannot be incremented further.
    #[error("settings revision overflow")]
    RevisionOverflow,
    /// Another process currently owns the settings write lock.
    #[error("settings repository is busy")]
    RepositoryBusy,
}
