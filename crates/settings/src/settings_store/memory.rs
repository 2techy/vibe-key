use std::sync::Mutex;

use crate::{AppSettings, SettingsError};

use super::{SettingsRepository, SettingsRevision, SettingsSnapshot, ensure_expected_revision};

/// Thread-safe in-memory settings repository for tests and adapters.
#[derive(Debug)]
pub struct InMemorySettingsRepository {
    snapshot: Mutex<SettingsSnapshot>,
}

impl InMemorySettingsRepository {
    /// Creates a repository containing the supplied settings at revision one.
    ///
    /// # Errors
    ///
    /// Returns [`SettingsError::InvalidValue`] when validation fails.
    pub fn new(settings: AppSettings) -> Result<Self, SettingsError> {
        settings.validate()?;
        Ok(Self {
            snapshot: Mutex::new(SettingsSnapshot {
                revision: SettingsRevision(1),
                settings,
                warnings: Vec::new(),
            }),
        })
    }
}

impl Default for InMemorySettingsRepository {
    fn default() -> Self {
        Self::new(AppSettings::default()).expect("default settings are valid")
    }
}

impl SettingsRepository for InMemorySettingsRepository {
    fn load(&self) -> Result<SettingsSnapshot, SettingsError> {
        self.snapshot
            .lock()
            .map(|snapshot| snapshot.clone())
            .map_err(|_| SettingsError::LoadFailed)
    }

    fn save(
        &self,
        settings: &AppSettings,
        expected_revision: Option<SettingsRevision>,
    ) -> Result<SettingsSnapshot, SettingsError> {
        settings.validate()?;
        let mut snapshot = self
            .snapshot
            .lock()
            .map_err(|_| SettingsError::SaveFailed)?;
        ensure_expected_revision(expected_revision, snapshot.revision)?;
        snapshot.revision = SettingsRevision(
            snapshot
                .revision
                .0
                .checked_add(1)
                .ok_or(SettingsError::RevisionOverflow)?,
        );
        snapshot.settings = settings.clone();
        snapshot.warnings.clear();
        Ok(snapshot.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_revision_is_rejected() {
        let repository = InMemorySettingsRepository::default();
        let current = repository.load().unwrap();
        repository
            .save(&current.settings, Some(current.revision))
            .unwrap();
        assert_eq!(
            repository.save(&current.settings, Some(current.revision)),
            Err(SettingsError::RevisionConflict {
                expected: 1,
                actual: 2,
            })
        );
    }
}
