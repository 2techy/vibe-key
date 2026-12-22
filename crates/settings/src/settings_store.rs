mod file;
mod memory;

use serde::{Deserialize, Serialize};

use crate::{AppSettings, SettingsError};

pub use file::{FileSettingsRepository, settings_path};
pub use memory::InMemorySettingsRepository;

/// Schema version written to new settings documents.
pub const SETTINGS_SCHEMA_VERSION: u16 = 1;

/// Monotonically increasing version of the persisted settings document.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct SettingsRevision(pub u64);

/// Non-fatal recovery or migration performed while loading settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SettingsWarning {
    /// No settings document existed, so product defaults were created.
    DefaultsCreated,
    /// A settings document was migrated between schema versions.
    SchemaMigrated {
        /// Schema version found on disk.
        from: u16,
        /// Schema version written after migration.
        to: u16,
    },
    /// Invalid revision metadata was replaced with a valid revision.
    RevisionRepaired,
}

/// Validated settings together with persistence metadata.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingsSnapshot {
    /// Revision used for optimistic concurrency checks.
    pub revision: SettingsRevision,
    /// Validated user settings.
    pub settings: AppSettings,
    /// Non-fatal events that occurred while loading the snapshot.
    pub warnings: Vec<SettingsWarning>,
}

impl SettingsSnapshot {
    /// Creates an in-memory snapshot containing product defaults.
    pub fn defaults() -> Self {
        Self {
            revision: SettingsRevision::default(),
            settings: AppSettings::default(),
            warnings: vec![SettingsWarning::DefaultsCreated],
        }
    }
}

impl Default for SettingsSnapshot {
    fn default() -> Self {
        Self::defaults()
    }
}

/// Storage abstraction for loading and atomically replacing settings snapshots.
pub trait SettingsRepository {
    /// Loads and validates the current snapshot.
    ///
    /// # Errors
    ///
    /// Returns a [`SettingsError`] when the document cannot be read, migrated,
    /// recovered, or validated.
    fn load(&self) -> Result<SettingsSnapshot, SettingsError>;

    /// Validates and saves settings as the next revision.
    ///
    /// `expected_revision` enables optimistic concurrency control. Passing
    /// `None` performs an unconditional compatibility write.
    ///
    /// # Errors
    ///
    /// Returns a [`SettingsError`] when validation, revision checking, locking,
    /// or the atomic write fails.
    fn save(
        &self,
        settings: &AppSettings,
        expected_revision: Option<SettingsRevision>,
    ) -> Result<SettingsSnapshot, SettingsError>;
}

/// Loads the product settings snapshot from its default file repository.
///
/// # Errors
///
/// Returns a [`SettingsError`] when the repository cannot produce a valid snapshot.
pub fn load_settings_snapshot() -> Result<SettingsSnapshot, SettingsError> {
    FileSettingsRepository::default().load()
}

/// Loads the product settings snapshot or returns in-memory defaults on failure.
pub fn load_or_default_settings_snapshot() -> SettingsSnapshot {
    load_settings_snapshot().unwrap_or_else(|_| SettingsSnapshot::defaults())
}

/// Saves product settings to the default repository.
///
/// # Errors
///
/// Returns a [`SettingsError`] when validation, conflict detection, or persistence fails.
pub fn save_settings_snapshot(
    settings: &AppSettings,
    expected_revision: Option<SettingsRevision>,
) -> Result<SettingsSnapshot, SettingsError> {
    FileSettingsRepository::default().save(settings, expected_revision)
}

/// Loads only the settings values from the default repository.
///
/// # Errors
///
/// Returns a [`SettingsError`] when the repository cannot produce valid settings.
pub fn load_app_settings() -> Result<AppSettings, SettingsError> {
    load_settings_snapshot().map(|snapshot| snapshot.settings)
}

/// Loads settings values or returns product defaults on failure.
pub fn load_or_default_app_settings() -> AppSettings {
    load_or_default_settings_snapshot().settings
}

/// Saves settings without optimistic concurrency checking.
///
/// Prefer [`save_settings_snapshot`] when the caller has an expected revision.
///
/// # Errors
///
/// Returns a [`SettingsError`] when validation or persistence fails.
pub fn save_app_settings(settings: &AppSettings) -> Result<(), SettingsError> {
    save_settings_snapshot(settings, None).map(|_| ())
}

pub(super) fn ensure_expected_revision(
    expected: Option<SettingsRevision>,
    actual: SettingsRevision,
) -> Result<(), SettingsError> {
    match expected {
        Some(expected) if expected != actual => Err(SettingsError::RevisionConflict {
            expected: expected.0,
            actual: actual.0,
        }),
        _ => Ok(()),
    }
}
