//! Pure editor state, validation, filtering, and settings reducers.

use vibekey_localization::{LanguageConfig, LanguageKey};
use vibekey_settings::{
    AppSettings, TextExpansionEntry, TextExpansionValidationError,
    validate_text_expansion as validate_shared_text_expansion,
};

/// Whether an editor session creates a new entry or replaces an existing one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EditorMode {
    Add,
    Edit(usize),
}

/// User-entered shortcut and replacement text before validation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct EditorDraft {
    pub(super) shortcut: String,
    pub(super) value: String,
}

/// Complete page-local editor session; `None` mode represents a closed dialog.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct EditorState {
    pub(super) mode: Option<EditorMode>,
    pub(super) draft: EditorDraft,
}

impl EditorState {
    pub(super) fn add() -> Self {
        Self {
            mode: Some(EditorMode::Add),
            draft: EditorDraft::default(),
        }
    }

    pub(super) fn edit(index: usize, entry: &TextExpansionEntry) -> Self {
        Self {
            mode: Some(EditorMode::Edit(index)),
            draft: EditorDraft {
                shortcut: entry.shortcut.clone(),
                value: entry.value.clone(),
            },
        }
    }

    pub(super) fn with_shortcut(mut self, shortcut: String) -> Self {
        self.draft.shortcut = shortcut;
        self
    }

    pub(super) fn with_value(mut self, value: String) -> Self {
        self.draft.value = value;
        self
    }
}

pub(super) fn validation_message(
    error: TextExpansionValidationError,
    language: LanguageConfig,
) -> &'static str {
    let key = match error {
        TextExpansionValidationError::EmptyShortcut => LanguageKey::ValidationEmptyShortcut,
        TextExpansionValidationError::ShortcutTooLong => LanguageKey::ValidationShortcutTooLong,
        TextExpansionValidationError::UnsupportedShortcutCharacter => {
            LanguageKey::ValidationShortcutUnsupported
        }
        TextExpansionValidationError::EmptyValue => LanguageKey::ValidationEmptyValue,
        TextExpansionValidationError::ValueTooLong => LanguageKey::ValidationValueTooLong,
        TextExpansionValidationError::MultilineValue => LanguageKey::ValidationValueMultiline,
        TextExpansionValidationError::DuplicateShortcut => LanguageKey::ValidationDuplicateShortcut,
    };
    language.text(key)
}

pub(super) fn update_enabled(mut settings: AppSettings, enabled: bool) -> AppSettings {
    settings.text_expansion_enabled = enabled;
    settings
}

pub(super) fn save_entry(
    mut settings: AppSettings,
    mode: EditorMode,
    draft: EditorDraft,
) -> AppSettings {
    let entry = TextExpansionEntry {
        shortcut: draft.shortcut,
        value: draft.value,
    };
    match mode {
        EditorMode::Add => settings.text_expansions.push(entry),
        EditorMode::Edit(index) => {
            if let Some(current) = settings.text_expansions.get_mut(index) {
                *current = entry;
            }
        }
    }
    settings
}

pub(super) fn validate_entry(
    settings: &AppSettings,
    mode: EditorMode,
    draft: &EditorDraft,
) -> Result<EditorDraft, TextExpansionValidationError> {
    let validated = validate_shared_text_expansion(&draft.shortcut, &draft.value)?;
    let editing_index = match mode {
        EditorMode::Add => None,
        EditorMode::Edit(index) => Some(index),
    };
    let duplicate = settings
        .text_expansions
        .iter()
        .enumerate()
        .any(|(index, entry)| {
            Some(index) != editing_index && entry.shortcut.eq_ignore_ascii_case(&validated.shortcut)
        });
    if duplicate {
        return Err(TextExpansionValidationError::DuplicateShortcut);
    }

    Ok(EditorDraft {
        shortcut: validated.shortcut,
        value: validated.value,
    })
}

pub(super) fn entry_matches(entry: &TextExpansionEntry, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty()
        || entry.shortcut.to_lowercase().contains(&query)
        || entry.value.to_lowercase().contains(&query)
}

pub(super) fn delete_entry(mut settings: AppSettings, index: usize) -> AppSettings {
    if index < settings.text_expansions.len() {
        settings.text_expansions.remove(index);
    }
    settings
}

pub(super) fn entry_index(settings: &AppSettings, shortcut: &str) -> Option<usize> {
    settings
        .text_expansions
        .iter()
        .position(|entry| entry.shortcut.eq_ignore_ascii_case(shortcut))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cases_entries_can_be_added_edited_and_deleted_and_enable_reducer_preserves_entries_and_other_settings()
     {
        entries_can_be_added_edited_and_deleted();
        enable_reducer_preserves_entries_and_other_settings();
    }

    fn entries_can_be_added_edited_and_deleted() {
        let initial = AppSettings::default();
        let original_len = initial.text_expansions.len();
        let added = save_entry(
            initial,
            EditorMode::Add,
            EditorDraft {
                shortcut: "vk".to_owned(),
                value: "VibeKey".to_owned(),
            },
        );
        assert_eq!(added.text_expansions.len(), original_len + 1);

        let added_index = added.text_expansions.len() - 1;
        let edited = save_entry(
            added,
            EditorMode::Edit(added_index),
            EditorDraft {
                shortcut: "vkey".to_owned(),
                value: "VibeKey app".to_owned(),
            },
        );
        assert_eq!(edited.text_expansions[added_index].shortcut, "vkey");

        let deleted = delete_entry(edited, added_index);
        assert_eq!(deleted.text_expansions.len(), original_len);
    }

    fn enable_reducer_preserves_entries_and_other_settings() {
        let initial = AppSettings::default();
        let updated = update_enabled(initial.clone(), true);
        assert!(updated.text_expansion_enabled);
        assert_eq!(updated.text_expansions, initial.text_expansions);
        assert_eq!(updated.input, initial.input);
    }

    #[test]
    fn cases_out_of_range_operations_are_no_ops_and_validation_trims_and_rejects_invalid_values() {
        out_of_range_operations_are_no_ops();
        validation_trims_and_rejects_invalid_values();
    }

    fn out_of_range_operations_are_no_ops() {
        let initial = AppSettings::default();
        let edited = save_entry(
            initial.clone(),
            EditorMode::Edit(usize::MAX),
            EditorDraft {
                shortcut: "missing".to_owned(),
                value: "missing".to_owned(),
            },
        );
        assert_eq!(edited, initial);
        assert_eq!(delete_entry(initial.clone(), usize::MAX), initial);
    }

    fn validation_trims_and_rejects_invalid_values() {
        let settings = AppSettings::default();
        let draft = |shortcut: &str, value: &str| EditorDraft {
            shortcut: shortcut.to_owned(),
            value: value.to_owned(),
        };
        assert_eq!(
            validate_entry(&settings, EditorMode::Add, &draft(" vk ", " VibeKey ")),
            Ok(draft("vk", "VibeKey"))
        );
        assert_eq!(
            validate_entry(&settings, EditorMode::Add, &draft("", "value")),
            Err(TextExpansionValidationError::EmptyShortcut)
        );
        assert_eq!(
            validate_entry(&settings, EditorMode::Add, &draft("key", "")),
            Err(TextExpansionValidationError::EmptyValue)
        );
        assert_eq!(
            validate_entry(&settings, EditorMode::Add, &draft("two words", "value")),
            Err(TextExpansionValidationError::UnsupportedShortcutCharacter)
        );
        assert!(validate_entry(&settings, EditorMode::Edit(0), &draft("DC", "được rồi")).is_ok());
    }

    #[test]
    fn cases_duplicate_shortcut_is_rejected_case_insensitively_and_search_matches_shortcut_and_value_case_insensitively()
     {
        duplicate_shortcut_is_rejected_case_insensitively();
        search_matches_shortcut_and_value_case_insensitively();
    }

    fn duplicate_shortcut_is_rejected_case_insensitively() {
        let settings = AppSettings::default();
        let draft = EditorDraft {
            shortcut: "DC".to_owned(),
            value: "duplicate".to_owned(),
        };

        assert_eq!(
            validate_entry(&settings, EditorMode::Add, &draft),
            Err(TextExpansionValidationError::DuplicateShortcut)
        );
    }

    fn search_matches_shortcut_and_value_case_insensitively() {
        let entry = TextExpansionEntry {
            shortcut: "VK".to_owned(),
            value: "VibeKey tiếng Việt".to_owned(),
        };
        assert!(entry_matches(&entry, "vk"));
        assert!(entry_matches(&entry, "TIẾNG"));
        assert!(!entry_matches(&entry, "missing"));
    }

    #[test]
    fn editor_sessions_start_clean() {
        let entry = TextExpansionEntry {
            shortcut: "vk".to_owned(),
            value: "VibeKey".to_owned(),
        };
        assert_eq!(EditorState::add().draft, EditorDraft::default());
        assert_eq!(EditorState::edit(2, &entry).mode, Some(EditorMode::Edit(2)));
    }
}
