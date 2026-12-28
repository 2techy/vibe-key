use std::time::{SystemTime, UNIX_EPOCH};

use super::*;

fn test_dir(name: &str) -> PathBuf {
    env::temp_dir().join(format!(
        "vibekey-settings-{name}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should follow epoch")
            .as_nanos()
    ))
}

#[test]
fn cases_settings_path_uses_appdata_vibekey_directory_and_app_settings_round_trip_as_versioned_yaml()
 {
    settings_path_uses_appdata_vibekey_directory();
    app_settings_round_trip_as_versioned_yaml();
}

#[test]
fn released_yaml_fixture_preserves_settings_values_and_rule_order() {
    let directory = test_dir("released-yaml-fixture");
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join(SETTINGS_FILE_NAME);
    // Fixed schema-1 document in the released settings format. Keep this as
    // source text rather than generating it with the active YAML serializer.
    fs::write(
        &path,
        r"schema_version: 1
revision: 23
general:
  start_with_windows: true
text_expansion_enabled: true
text_expansions:
  - shortcut: dc
    value: được ✓ — café
  - shortcut: sig
    value: |-
      true: # Dấu câu!
",
    )
    .unwrap();

    let repository = FileSettingsRepository::new(&path);
    let loaded = repository.load().unwrap();
    assert_eq!(loaded.revision, SettingsRevision(23));
    assert!(loaded.settings.general.start_with_windows);
    assert!(loaded.settings.text_expansion_enabled);
    assert_eq!(
        loaded
            .settings
            .text_expansions
            .iter()
            .map(|entry| (entry.shortcut.as_str(), entry.value.as_str()))
            .collect::<Vec<_>>(),
        [("dc", "được ✓ — café"), ("sig", "true: # Dấu câu!")]
    );

    let saved = repository
        .save(&loaded.settings, Some(loaded.revision))
        .unwrap();
    assert_eq!(saved.revision, SettingsRevision(24));
    assert_eq!(repository.load().unwrap().settings, loaded.settings);
    fs::remove_dir_all(directory).unwrap();
}

fn settings_path_uses_appdata_vibekey_directory() {
    assert_eq!(
        settings_path_from_appdata(PathBuf::from("C:\\Users\\test\\AppData\\Roaming")),
        PathBuf::from("C:\\Users\\test\\AppData\\Roaming")
            .join("VibeKey")
            .join("settings.yaml")
    );
}

fn app_settings_round_trip_as_versioned_yaml() {
    let directory = test_dir("round-trip");
    let repository = FileSettingsRepository::new(directory.join(SETTINGS_FILE_NAME));
    let saved = repository.save(&AppSettings::default(), None).unwrap();
    let loaded = repository.load().unwrap();
    assert_eq!(loaded, saved);
    let yaml = fs::read_to_string(repository.path()).unwrap();
    assert!(yaml.contains("schema_version: 1"));
    assert!(yaml.contains("revision: 1"));
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn cases_legacy_yaml_is_migrated_once_and_backed_up_and_invalid_yaml_is_backed_up_and_never_returned()
 {
    legacy_yaml_is_migrated_once_and_backed_up();
    invalid_yaml_is_backed_up_and_never_returned();
}

fn legacy_yaml_is_migrated_once_and_backed_up() {
    let directory = test_dir("migration");
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join(SETTINGS_FILE_NAME);
    fs::write(
        &path,
        serde_yaml::to_string(&AppSettings::default()).unwrap(),
    )
    .unwrap();
    let repository = FileSettingsRepository::new(&path);
    let snapshot = repository.load().unwrap();
    assert_eq!(snapshot.revision, SettingsRevision(1));
    assert_eq!(
        snapshot.warnings,
        vec![
            SettingsWarning::SchemaMigrated { from: 0, to: 1 },
            SettingsWarning::RevisionRepaired,
        ]
    );
    assert!(backup_path(&path, "v0.bak").exists());
    assert!(repository.load().unwrap().warnings.is_empty());
    fs::remove_dir_all(directory).unwrap();
}

fn invalid_yaml_is_backed_up_and_never_returned() {
    let directory = test_dir("invalid-yaml");
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join(SETTINGS_FILE_NAME);
    fs::write(&path, "input: [not-valid").unwrap();
    let repository = FileSettingsRepository::new(&path);
    assert_eq!(repository.load(), Err(SettingsError::InvalidFormat));
    assert!(backup_path(&path, "invalid.bak").exists());
    assert_eq!(repository.load().unwrap().settings, AppSettings::default());
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn cases_invalid_values_are_rejected_without_replacing_the_active_document_and_invalid_persisted_values_are_backed_up_and_recovered()
 {
    invalid_values_are_rejected_without_replacing_the_active_document();
    invalid_persisted_values_are_backed_up_and_recovered();
}

fn invalid_values_are_rejected_without_replacing_the_active_document() {
    let directory = test_dir("invalid-value");
    let repository = FileSettingsRepository::new(directory.join(SETTINGS_FILE_NAME));
    let saved = repository.save(&AppSettings::default(), None).unwrap();
    let mut invalid = saved.settings.clone();
    invalid.text_expansions[0].shortcut = "".into();
    assert_eq!(
        repository.save(&invalid, Some(saved.revision)),
        Err(SettingsError::InvalidValue)
    );
    assert_eq!(repository.load().unwrap(), saved);
    fs::remove_dir_all(directory).unwrap();
}

fn invalid_persisted_values_are_backed_up_and_recovered() {
    let directory = test_dir("invalid-persisted-value");
    let path = directory.join(SETTINGS_FILE_NAME);
    let repository = FileSettingsRepository::new(&path);
    let mut settings = AppSettings::default();
    settings.text_expansions[0].value = "".into();
    repository
        .write_document(&SettingsDocument::new(SettingsRevision(9), settings))
        .unwrap();
    assert_eq!(repository.load(), Err(SettingsError::InvalidValue));
    assert!(backup_path(&path, "invalid.bak").exists());
    let recovered = repository.load().unwrap();
    assert_eq!(recovered.revision, SettingsRevision(1));
    assert_eq!(recovered.settings, AppSettings::default());
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn cases_future_schema_is_rejected_without_rewriting_the_document_and_atomic_save_failure_leaves_existing_target_untouched()
 {
    future_schema_is_rejected_without_rewriting_the_document();
    atomic_save_failure_leaves_existing_target_untouched();
}

fn future_schema_is_rejected_without_rewriting_the_document() {
    let directory = test_dir("future-schema");
    let path = directory.join(SETTINGS_FILE_NAME);
    let repository = FileSettingsRepository::new(&path);
    let mut document = SettingsDocument::new(SettingsRevision(4), AppSettings::default());
    document.schema_version = SETTINGS_SCHEMA_VERSION + 1;
    repository.write_document(&document).unwrap();
    let original = fs::read(&path).unwrap();
    assert_eq!(
        repository.load(),
        Err(SettingsError::UnsupportedSchemaVersion(
            SETTINGS_SCHEMA_VERSION + 1
        ))
    );
    assert_eq!(fs::read(&path).unwrap(), original);
    fs::remove_dir_all(directory).unwrap();
}

fn atomic_save_failure_leaves_existing_target_untouched() {
    let directory = test_dir("save-failure");
    fs::create_dir_all(&directory).unwrap();
    let blocker = directory.join("not-a-directory");
    fs::write(&blocker, "keep-me").unwrap();
    let repository = FileSettingsRepository::new(blocker.join(SETTINGS_FILE_NAME));
    assert_eq!(
        repository.save(&AppSettings::default(), None),
        Err(SettingsError::SaveFailed)
    );
    assert_eq!(fs::read_to_string(blocker).unwrap(), "keep-me");
    fs::remove_dir_all(directory).unwrap();
}
