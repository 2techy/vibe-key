use std::{
    env, fs, io,
    path::PathBuf,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use vibekey_settings::{
    AppLanguage, AppProfile, AppSettings, FileSettingsRepository, HotkeyConfig, LanguageMode,
    SettingsError, SettingsRepository, SettingsRevision, SettingsSnapshot, SettingsWarning,
    ShortcutAction, ShortcutBinding, TextExpansionEntry, ThemeMode, TonePlacement, TypingMethod,
};

#[test]
fn cases_product_defaults_are_stable_and_settings_deserialize_with_backward_compatible_defaults() {
    product_defaults_are_stable();
    settings_deserialize_with_backward_compatible_defaults();
}

fn product_defaults_are_stable() {
    let settings = AppSettings::default();

    assert_eq!(settings.input.language_mode, LanguageMode::Vietnamese);
    assert_eq!(settings.appearance.app_language, AppLanguage::System);
    assert_eq!(settings.input.typing_method, TypingMethod::Telex);
    assert_eq!(settings.input.tone_placement, TonePlacement::Traditional);
    assert!(!settings.input.auto_capitalize);
    assert!(!settings.diagnostics.enabled);
    assert!(!settings.text_expansion_enabled);
    assert!(!settings.general.start_with_windows);
    assert!(settings.general.show_settings_on_startup);
    assert_eq!(settings.text_expansions.len(), 4);
    assert!(settings.app_profiles.is_empty());
    assert_eq!(
        settings.hotkeys,
        HotkeyConfig {
            master_switch: ShortcutBinding::Disabled,
            switch_language: shortcut("Ctrl+Shift"),
            open_settings: shortcut("Ctrl+Alt+V"),
            restore_raw: shortcut("Escape"),
            quick_disable: shortcut("Ctrl+Alt+D"),
        }
    );
}

fn settings_deserialize_with_backward_compatible_defaults() {
    let json = r#"{
        "appearance": { "theme": "Dark" },
        "input": {
            "language_mode": "English",
            "encoding": "Unicode",
            "typing_method": "VNI"
        },
        "text_expansions": [
            { "shortcut": "brb", "value": "be right back" }
        ]
    }"#;

    let settings: AppSettings = serde_json::from_str(json).expect("settings should deserialize");

    assert_eq!(settings.appearance.theme, ThemeMode::Dark);
    assert_eq!(settings.appearance.app_language, AppLanguage::System);
    assert_eq!(settings.input.language_mode, LanguageMode::English);
    assert_eq!(settings.input.typing_method, TypingMethod::VNI);
    assert_eq!(settings.input.tone_placement, TonePlacement::Traditional);
    assert!(!settings.input.auto_capitalize);
    assert!(!settings.diagnostics.enabled);
    assert!(!settings.text_expansion_enabled);
    assert!(settings.general.show_settings_on_startup);
    assert_eq!(settings.hotkeys, Default::default());
    assert_eq!(
        settings.text_expansions,
        vec![TextExpansionEntry {
            shortcut: "brb".to_owned(),
            value: "be right back".to_owned(),
        }]
    );
}

#[test]
fn shortcut_settings_round_trip_and_reject_invalid_or_conflicting_bindings() {
    shortcut_settings_round_trip();
    invalid_or_conflicting_shortcuts_are_rejected();
}

#[test]
fn restore_raw_defaults_only_when_missing_and_preserves_explicit_bindings() {
    for (case, yaml, expected) in [
        ("no hotkeys", "{}", "Escape"),
        ("missing binding", "hotkeys: {}", "Escape"),
        (
            "explicitly disabled",
            "hotkeys:\n  restore_raw: Disabled",
            "Disabled",
        ),
        (
            "custom binding",
            "hotkeys:\n  restore_raw: Ctrl+Alt+R",
            "Ctrl+Alt+R",
        ),
    ] {
        let settings: AppSettings = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(settings.hotkeys.restore_raw, shortcut(expected), "{case}");
        settings.validate().unwrap();
    }
}

#[test]
fn smart_restore_yaml_defaults_off_and_round_trips_an_opt_in() {
    for (yaml, expected) in [
        ("input: {}", false),
        ("input:\n  auto_capitalize: true", false),
        ("input:\n  smart_restore: true", true),
    ] {
        let settings: AppSettings = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(settings.input.smart_restore, expected);
        let serialized = serde_yaml::to_string(&settings).unwrap();
        let restored: AppSettings = serde_yaml::from_str(&serialized).unwrap();
        assert_eq!(restored, settings);
    }
}

fn shortcut_settings_round_trip() {
    let yaml = r#"
hotkeys:
  master_switch: Alt+F12
  switch_language: control + shift
  open_settings: Win+Space
  restore_raw: Escape
  quick_disable: Disabled
"#;
    let settings: AppSettings = serde_yaml::from_str(yaml).unwrap();
    assert_eq!(
        settings.hotkeys,
        HotkeyConfig {
            master_switch: shortcut("Alt+F12"),
            switch_language: shortcut("Ctrl+Shift"),
            open_settings: shortcut("Win+Space"),
            restore_raw: shortcut("Escape"),
            quick_disable: ShortcutBinding::Disabled,
        }
    );
    settings.validate().unwrap();

    let serialized = serde_yaml::to_string(&settings).unwrap();
    assert!(serialized.contains("switch_language: Ctrl+Shift"));
}

fn invalid_or_conflicting_shortcuts_are_rejected() {
    assert!(serde_yaml::from_str::<AppSettings>("hotkeys:\n  switch_language: Ctrl+F13").is_err());

    let mut conflicting = AppSettings::default();
    conflicting.hotkeys.open_settings = conflicting.hotkeys.switch_language;
    let conflicts = conflicting.hotkeys.validate().unwrap_err();
    assert_eq!(
        conflicts
            .iter()
            .map(|conflict| (conflict.first, conflict.second))
            .collect::<Vec<_>>(),
        [(ShortcutAction::SwitchLanguage, ShortcutAction::OpenSettings)]
    );
    assert!(conflicting.validate().is_err());
}

fn shortcut(value: &str) -> ShortcutBinding {
    ShortcutBinding::parse(value).unwrap()
}

#[test]
fn app_profiles_round_trip_match_basenames_and_reject_invalid_entries() {
    let mut settings = AppSettings::default();
    settings.app_profiles.push(AppProfile {
        executable: "  Code.exe  ".to_owned(),
        executable_path: Some("C:\\Program Files\\Microsoft VS Code\\Code.exe".to_owned()),
        language_mode: Some(LanguageMode::English),
        expansion_enabled: Some(false),
        auto_capitalize: None,
    });
    let yaml = serde_yaml::to_string(&settings).unwrap();
    let restored: AppSettings = serde_yaml::from_str(&yaml).unwrap();
    assert_eq!(restored, settings);
    assert!(restored.validate().is_ok());

    for (executable, matches) in [
        ("code.EXE", true),
        ("\tcode.EXE ", true),
        ("code.exe.helper", false),
        (r"C:\Program Files\Microsoft VS Code\Code.exe", false),
    ] {
        assert_eq!(
            restored.find_profile(executable),
            matches.then_some(&restored.app_profiles[0]),
            "{executable:?}",
        );
    }

    for executable in ["", "  ", "C:\\Apps\\Code.exe", "apps/Code.exe"] {
        let mut invalid = AppSettings::default();
        invalid.app_profiles.push(AppProfile {
            executable: executable.to_owned(),
            executable_path: None,
            language_mode: None,
            expansion_enabled: None,
            auto_capitalize: None,
        });
        assert!(invalid.validate().is_err(), "{executable:?}");
    }

    let mut duplicate = settings.clone();
    duplicate.app_profiles.push(AppProfile {
        executable: "code.EXE".to_owned(),
        executable_path: None,
        language_mode: None,
        expansion_enabled: None,
        auto_capitalize: None,
    });
    assert!(duplicate.validate().is_err());
}

#[test]
fn cases_settings_round_trip_non_default_values_and_every_app_language_round_trips() {
    settings_round_trip_non_default_values();
    every_app_language_round_trips();
}

fn settings_round_trip_non_default_values() {
    let mut settings = AppSettings::default();
    settings.input.typing_method = TypingMethod::SimpleTelex;
    settings.input.tone_placement = TonePlacement::Modern;
    settings.input.auto_capitalize = true;
    settings.diagnostics.enabled = true;
    settings.appearance.app_language = AppLanguage::Vietnamese;

    let json = serde_json::to_string(&settings).expect("settings should serialize");
    let restored: AppSettings = serde_json::from_str(&json).expect("settings should deserialize");

    assert!(json.contains("\"typing_method\":\"SimpleTelex\""));
    assert!(json.contains("\"auto_capitalize\":true"));
    assert!(json.contains("\"diagnostics\":{\"enabled\":true}"));
    assert_eq!(restored, settings);
}

fn every_app_language_round_trips() {
    for language in [
        AppLanguage::System,
        AppLanguage::English,
        AppLanguage::Vietnamese,
    ] {
        let mut settings = AppSettings::default();
        settings.appearance.app_language = language;
        let yaml = serde_yaml::to_string(&settings).expect("settings should serialize");
        let restored: AppSettings =
            serde_yaml::from_str(&yaml).expect("settings should deserialize");
        assert_eq!(restored.appearance.app_language, language);
    }
}

#[test]
fn file_repository_public_workflows_cover_round_trip_migration_and_atomic_failure() {
    let directory = env::temp_dir().join(format!(
        "vibekey-settings-integration-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let path = directory.join("settings.yaml");
    let repository = FileSettingsRepository::new(&path);

    let saved = repository.save(&AppSettings::default(), None).unwrap();
    assert_eq!(saved.revision, SettingsRevision(1));
    assert_eq!(repository.load().unwrap(), saved);

    fs::write(
        &path,
        serde_yaml::to_string(&AppSettings::default()).unwrap(),
    )
    .unwrap();
    let migrated = repository.load().unwrap();
    assert_eq!(
        migrated.warnings,
        vec![
            SettingsWarning::SchemaMigrated { from: 0, to: 1 },
            SettingsWarning::RevisionRepaired,
        ]
    );

    let blocker = directory.join("not-a-directory");
    fs::write(&blocker, "keep-me").unwrap();
    let blocked_repository = FileSettingsRepository::new(blocker.join("settings.yaml"));
    assert_eq!(
        blocked_repository.save(&AppSettings::default(), None),
        Err(SettingsError::SaveFailed)
    );
    assert_eq!(fs::read_to_string(blocker).unwrap(), "keep-me");

    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn file_repository_recovers_after_the_locking_process_is_killed() {
    const CHILD_DIRECTORY: &str = "VIBEKEY_SETTINGS_LOCK_TEST_DIRECTORY";
    const LOCK_NAME: &str = ".settings.yaml.os-lock";
    const READY_NAME: &str = "lock-acquired";

    if let Some(directory) = env::var_os(CHILD_DIRECTORY) {
        let directory = PathBuf::from(directory);
        let lock = fs::OpenOptions::new()
            .write(true)
            .open(directory.join(LOCK_NAME))
            .unwrap();
        lock.try_lock().unwrap();
        fs::write(directory.join(READY_NAME), []).unwrap();
        // Keep the lock until the parent kills this process or closes the pipe.
        io::copy(&mut io::stdin().lock(), &mut io::sink()).unwrap();
        return;
    }

    let directory = env::temp_dir().join(format!(
        "vibekey-settings-lock-test-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
    ));
    fs::create_dir_all(&directory).unwrap();
    let legacy_lock = directory.join(".settings.yaml.lock");
    fs::write(&legacy_lock, "orphaned marker").unwrap();

    let repository = FileSettingsRepository::new(directory.join("settings.yaml"));
    let saved = repository.save(&AppSettings::default(), None).unwrap();
    let mut child = Command::new(env::current_exe().unwrap())
        .args([
            "--exact",
            "file_repository_recovers_after_the_locking_process_is_killed",
        ])
        .env(CHILD_DIRECTORY, &directory)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();

    let deadline = Instant::now() + Duration::from_secs(5);
    while !directory.join(READY_NAME).exists() {
        assert!(
            child.try_wait().unwrap().is_none(),
            "lock holder exited early"
        );
        assert!(Instant::now() < deadline, "lock holder failed to start");
        thread::sleep(Duration::from_millis(10));
    }

    assert_repository_busy_until_lock_holder_is_killed(&repository, &saved, child);
    assert_repository_recovers(&repository, &saved);

    assert!(directory.join(LOCK_NAME).is_file());
    assert_eq!(fs::read_to_string(legacy_lock).unwrap(), "orphaned marker");
    fs::remove_dir_all(directory).unwrap();
}

fn assert_repository_busy_until_lock_holder_is_killed(
    repository: &FileSettingsRepository,
    saved: &SettingsSnapshot,
    mut child: Child,
) {
    let blocked_load = repository.load();
    let blocked_save = repository.save(&saved.settings, Some(saved.revision));
    child.kill().unwrap();
    assert!(!child.wait().unwrap().success());

    assert_eq!(blocked_load, Err(SettingsError::RepositoryBusy));
    assert_eq!(blocked_save, Err(SettingsError::RepositoryBusy));
}

fn assert_repository_recovers(repository: &FileSettingsRepository, saved: &SettingsSnapshot) {
    assert_eq!(&repository.load().unwrap(), saved);
    let next = repository
        .save(&saved.settings, Some(saved.revision))
        .unwrap();
    assert_eq!(next.revision, SettingsRevision(2));
    assert_eq!(repository.load().unwrap(), next);
}
