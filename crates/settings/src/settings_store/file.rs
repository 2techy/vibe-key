use std::{
    env, fs,
    fs::{OpenOptions, TryLockError},
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::Duration,
};

use serde::{Deserialize, Serialize};

use crate::{AppSettings, SettingsError};

use super::{
    SETTINGS_SCHEMA_VERSION, SettingsRepository, SettingsRevision, SettingsSnapshot,
    SettingsWarning, ensure_expected_revision,
};

const APP_DIR_NAME: &str = "VibeKey";
const SETTINGS_FILE_NAME: &str = "settings.yaml";
const LOCK_RETRY_COUNT: usize = 40;
const LOCK_RETRY_DELAY: Duration = Duration::from_millis(10);
static TEMP_FILE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// File-backed settings repository with migration, locking, and atomic writes.
#[derive(Clone, Debug)]
pub struct FileSettingsRepository {
    path: PathBuf,
}

impl FileSettingsRepository {
    /// Creates a repository backed by the supplied settings file path.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Creates a repository at the platform's default VibeKey settings path.
    pub fn product_default() -> Self {
        Self::new(settings_path())
    }

    /// Returns the settings file managed by this repository.
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn read_document(&self) -> Result<SettingsDocument, SettingsError> {
        let content = fs::read_to_string(&self.path).map_err(|_| SettingsError::LoadFailed)?;
        serde_yaml::from_str(&content).map_err(|_| SettingsError::InvalidFormat)
    }

    fn write_document(&self, document: &SettingsDocument) -> Result<(), SettingsError> {
        let yaml = serde_yaml::to_string(document).map_err(|_| SettingsError::SaveFailed)?;
        atomic_write(&self.path, yaml.as_bytes())
    }

    fn backup(&self, suffix: &str) -> Result<(), SettingsError> {
        fs::copy(&self.path, backup_path(&self.path, suffix))
            .map(|_| ())
            .map_err(|_| SettingsError::SaveFailed)
    }

    fn recover_invalid_document(&self) -> Result<(), SettingsError> {
        self.backup("invalid.bak")?;
        self.write_document(&SettingsDocument::new(
            SettingsRevision(1),
            AppSettings::default(),
        ))
    }

    fn create_defaults(&self) -> Result<SettingsSnapshot, SettingsError> {
        let document = SettingsDocument::new(SettingsRevision(1), AppSettings::default());
        self.write_document(&document)?;
        Ok(document.snapshot(vec![SettingsWarning::DefaultsCreated]))
    }

    fn read_or_recover(&self) -> Result<SettingsDocument, SettingsError> {
        match self.read_document() {
            Ok(document) => Ok(document),
            Err(SettingsError::InvalidFormat) => {
                self.recover_invalid_document()?;
                Err(SettingsError::InvalidFormat)
            }
            Err(error) => Err(error),
        }
    }

    fn validate_schema(document: &SettingsDocument) -> Result<(), SettingsError> {
        if document.schema_version > SETTINGS_SCHEMA_VERSION {
            Err(SettingsError::UnsupportedSchemaVersion(
                document.schema_version,
            ))
        } else {
            Ok(())
        }
    }

    fn migrate(
        &self,
        document: &mut SettingsDocument,
    ) -> Result<Vec<SettingsWarning>, SettingsError> {
        let mut warnings = Vec::new();
        if document.schema_version < SETTINGS_SCHEMA_VERSION {
            let from = document.schema_version;
            self.backup(&format!("v{from}.bak"))?;
            document.schema_version = SETTINGS_SCHEMA_VERSION;
            warnings.push(SettingsWarning::SchemaMigrated {
                from,
                to: SETTINGS_SCHEMA_VERSION,
            });
        }
        if document.revision == SettingsRevision(0) {
            document.revision = SettingsRevision(1);
            warnings.push(SettingsWarning::RevisionRepaired);
        }
        Ok(warnings)
    }

    fn validate_or_recover(&self, document: &SettingsDocument) -> Result<(), SettingsError> {
        if document.settings.validate().is_ok() {
            return Ok(());
        }
        self.recover_invalid_document()?;
        Err(SettingsError::InvalidValue)
    }

    fn current_revision(&self) -> Result<SettingsRevision, SettingsError> {
        if !self.path.exists() {
            return Ok(SettingsRevision(0));
        }
        let document = self.read_document()?;
        Self::validate_schema(&document)?;
        Ok(document.revision)
    }
}

impl Default for FileSettingsRepository {
    fn default() -> Self {
        Self::product_default()
    }
}

impl SettingsRepository for FileSettingsRepository {
    fn load(&self) -> Result<SettingsSnapshot, SettingsError> {
        let _lock = SettingsFileLock::acquire(&self.path)?;
        if !self.path.exists() {
            return self.create_defaults();
        }
        let mut document = self.read_or_recover()?;
        Self::validate_schema(&document)?;
        self.validate_or_recover(&document)?;
        let warnings = self.migrate(&mut document)?;
        if !warnings.is_empty() {
            self.write_document(&document)?;
        }
        Ok(document.snapshot(warnings))
    }

    fn save(
        &self,
        settings: &AppSettings,
        expected_revision: Option<SettingsRevision>,
    ) -> Result<SettingsSnapshot, SettingsError> {
        settings.validate()?;
        let _lock = SettingsFileLock::acquire(&self.path)?;
        let actual = self.current_revision()?;
        ensure_expected_revision(expected_revision, actual)?;
        let revision = SettingsRevision(
            actual
                .0
                .checked_add(1)
                .ok_or(SettingsError::RevisionOverflow)?,
        );
        let document = SettingsDocument::new(revision, settings.clone());
        self.write_document(&document)?;
        Ok(document.snapshot(Vec::new()))
    }
}

struct SettingsFileLock {
    _file: fs::File,
}

impl SettingsFileLock {
    fn acquire(settings_path: &Path) -> Result<Self, SettingsError> {
        let parent = settings_path.parent().ok_or(SettingsError::SaveFailed)?;
        fs::create_dir_all(parent).map_err(|_| SettingsError::SaveFailed)?;
        let file_name = settings_path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or(SettingsError::SaveFailed)?;
        // Keep a distinct name from the legacy create_new marker. Old versions
        // may leave that marker behind after a crash.
        let path = parent.join(format!(".{file_name}.os-lock"));
        // Leave this file in place so all processes lock the same file identity.
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)
            .map_err(|_| SettingsError::SaveFailed)?;
        for _ in 0..LOCK_RETRY_COUNT {
            match file.try_lock() {
                Ok(()) => return Ok(Self { _file: file }),
                Err(TryLockError::WouldBlock) => thread::sleep(LOCK_RETRY_DELAY),
                Err(TryLockError::Error(_)) => return Err(SettingsError::SaveFailed),
            }
        }
        Err(SettingsError::RepositoryBusy)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct SettingsDocument {
    schema_version: u16,
    revision: SettingsRevision,
    #[serde(flatten)]
    settings: AppSettings,
}

impl SettingsDocument {
    fn new(revision: SettingsRevision, settings: AppSettings) -> Self {
        Self {
            schema_version: SETTINGS_SCHEMA_VERSION,
            revision,
            settings,
        }
    }

    fn snapshot(&self, warnings: Vec<SettingsWarning>) -> SettingsSnapshot {
        SettingsSnapshot {
            revision: self.revision,
            settings: self.settings.clone(),
            warnings,
        }
    }
}

/// Returns the default path of the VibeKey YAML settings document.
pub fn settings_path() -> PathBuf {
    settings_dir().join(SETTINGS_FILE_NAME)
}

fn settings_dir() -> PathBuf {
    env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir)
        .join(APP_DIR_NAME)
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), SettingsError> {
    let parent = path.parent().ok_or(SettingsError::SaveFailed)?;
    fs::create_dir_all(parent).map_err(|_| SettingsError::SaveFailed)?;
    let sequence = TEMP_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or(SettingsError::SaveFailed)?;
    let temporary = parent.join(format!(
        ".{file_name}.{}.{}.tmp",
        std::process::id(),
        sequence
    ));
    let result = write_and_replace(path, &temporary, bytes);
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn write_and_replace(path: &Path, temporary: &Path, bytes: &[u8]) -> Result<(), SettingsError> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(temporary)
        .map_err(|_| SettingsError::SaveFailed)?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|_| SettingsError::SaveFailed)?;
    fs::rename(temporary, path).map_err(|_| SettingsError::SaveFailed)
}

fn backup_path(path: &Path, suffix: &str) -> PathBuf {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(SETTINGS_FILE_NAME);
    path.with_file_name(format!("{file_name}.{suffix}"))
}

#[cfg(test)]
pub(super) fn settings_path_from_appdata(appdata: impl Into<PathBuf>) -> PathBuf {
    appdata.into().join(APP_DIR_NAME).join(SETTINGS_FILE_NAME)
}

#[cfg(test)]
#[path = "file_tests.rs"]
mod tests;
