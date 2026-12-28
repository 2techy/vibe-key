use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use vibekey_expansion::{ExpansionRule, RuleError};

use crate::TextExpansionEntry;

const NATIVE_FORMAT: &str = "vibekey-text-expansions";
const NATIVE_VERSION: u32 = 1;
const MAX_IMPORT_BYTES: usize = 1024 * 1024;
const MAX_IMPORT_ENTRIES: usize = 10_000;

/// Supported input formats for importing text expansion rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextExpansionImportFormat {
    /// VibeKey's versioned YAML interchange format.
    NativeYaml,
    /// Colon-delimited format used by compatible legacy tools.
    LegacyText,
}

/// Policy used when an imported shortcut already exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextExpansionConflictPolicy {
    /// Keep the existing rule and skip the imported rule.
    Skip,
    /// Replace the existing rule with the imported rule.
    Overwrite,
}

/// Validation failures for an individual text expansion rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum TextExpansionValidationError {
    /// The shortcut is empty after trimming.
    #[error("shortcut is empty")]
    EmptyShortcut,
    /// The shortcut exceeds the engine limit.
    #[error("shortcut is too long")]
    ShortcutTooLong,
    /// The shortcut contains a character unsupported by the engine.
    #[error("shortcut contains unsupported characters")]
    UnsupportedShortcutCharacter,
    /// The replacement is empty after trimming.
    #[error("replacement is empty")]
    EmptyValue,
    /// The replacement exceeds the engine limit.
    #[error("replacement is too long")]
    ValueTooLong,
    /// The replacement contains more than one line.
    #[error("replacement must be one line")]
    MultilineValue,
    /// The normalized shortcut duplicates another rule.
    #[error("shortcut already exists")]
    DuplicateShortcut,
}

/// Errors produced while importing or exporting text expansion files.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum TextExpansionFileError {
    /// The input exceeds the supported byte limit.
    #[error("text expansion file is too large")]
    FileTooLarge,
    /// The input is not valid UTF-8.
    #[error("text expansion file is not valid UTF-8")]
    InvalidUtf8,
    /// The input does not match the selected format.
    #[error("text expansion file has an invalid format")]
    InvalidFormat,
    /// The native format version is not supported.
    #[error("text expansion file uses an unsupported version")]
    UnsupportedVersion,
    /// The input contains more entries than the supported limit.
    #[error("text expansion file has too many entries")]
    TooManyEntries,
    /// The native YAML document could not be serialized.
    #[error("failed to serialize text expansions")]
    Serialize,
}

/// Validated import data and its conflict summary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextExpansionImportPreview {
    /// Valid rules available for import, in source order.
    pub entries: Vec<TextExpansionEntry>,
    /// Number of rules whose shortcuts are not currently configured.
    pub new_count: usize,
    /// Number of rules whose shortcuts conflict with existing rules.
    pub conflict_count: usize,
    /// Number of source rows rejected during parsing or validation.
    pub invalid_count: usize,
}

#[derive(Serialize, Deserialize)]
struct NativeFile {
    format: String,
    version: u32,
    entries: Vec<TextExpansionEntry>,
}

/// Normalizes and validates a shortcut and replacement value.
///
/// # Errors
///
/// Returns a [`TextExpansionValidationError`] when the rule violates engine constraints.
pub fn validate_text_expansion(
    shortcut: &str,
    value: &str,
) -> Result<TextExpansionEntry, TextExpansionValidationError> {
    let shortcut = shortcut.trim();
    let value = value.trim();
    let rule = ExpansionRule::new(shortcut, value).map_err(map_rule_error)?;
    Ok(TextExpansionEntry {
        shortcut: rule.trigger,
        value: rule.replacement,
    })
}

/// Serializes text expansion rules using VibeKey's versioned YAML format.
///
/// # Errors
///
/// Returns [`TextExpansionFileError::Serialize`] when serialization fails.
pub fn export_text_expansions_yaml(
    entries: &[TextExpansionEntry],
) -> Result<String, TextExpansionFileError> {
    serde_yaml::to_string(&NativeFile {
        format: NATIVE_FORMAT.to_owned(),
        version: NATIVE_VERSION,
        entries: entries.to_vec(),
    })
    .map_err(|_| TextExpansionFileError::Serialize)
}

/// Parses and validates text expansion data in the selected format.
///
/// # Errors
///
/// Returns a [`TextExpansionFileError`] when the input is oversized, malformed,
/// unsupported, or contains too many entries.
pub fn parse_text_expansion_import(
    bytes: &[u8],
    format: TextExpansionImportFormat,
) -> Result<TextExpansionImportPreview, TextExpansionFileError> {
    if bytes.len() > MAX_IMPORT_BYTES {
        return Err(TextExpansionFileError::FileTooLarge);
    }
    let source = std::str::from_utf8(bytes).map_err(|_| TextExpansionFileError::InvalidUtf8)?;
    let (entries, parse_invalid) = match format {
        TextExpansionImportFormat::NativeYaml => {
            let file: NativeFile =
                serde_yaml::from_str(source).map_err(|_| TextExpansionFileError::InvalidFormat)?;
            if file.format != NATIVE_FORMAT {
                return Err(TextExpansionFileError::InvalidFormat);
            }
            if file.version != NATIVE_VERSION {
                return Err(TextExpansionFileError::UnsupportedVersion);
            }
            (file.entries, 0)
        }
        TextExpansionImportFormat::LegacyText => parse_legacy(source),
    };
    if entries.len() > MAX_IMPORT_ENTRIES {
        return Err(TextExpansionFileError::TooManyEntries);
    }

    let mut valid = Vec::with_capacity(entries.len());
    let mut normalized = HashSet::new();
    let mut invalid_count = parse_invalid;
    for entry in entries {
        match validate_text_expansion(&entry.shortcut, &entry.value) {
            Ok(entry) if normalized.insert(entry.shortcut.to_ascii_lowercase()) => {
                valid.push(entry)
            }
            Ok(_) | Err(_) => invalid_count += 1,
        }
    }
    Ok(TextExpansionImportPreview {
        entries: valid,
        new_count: 0,
        conflict_count: 0,
        invalid_count,
    })
}

/// Calculates new and conflicting rule counts against the current settings.
pub fn prepare_text_expansion_import(
    existing: &[TextExpansionEntry],
    mut parsed: TextExpansionImportPreview,
) -> TextExpansionImportPreview {
    let existing = existing
        .iter()
        .map(|entry| entry.shortcut.to_ascii_lowercase())
        .collect::<HashSet<_>>();
    parsed.conflict_count = parsed
        .entries
        .iter()
        .filter(|entry| existing.contains(&entry.shortcut.to_ascii_lowercase()))
        .count();
    parsed.new_count = parsed.entries.len() - parsed.conflict_count;
    parsed
}

/// Applies a validated import preview using the selected conflict policy.
pub fn apply_text_expansion_import(
    existing: &[TextExpansionEntry],
    preview: &TextExpansionImportPreview,
    policy: TextExpansionConflictPolicy,
) -> Vec<TextExpansionEntry> {
    let mut output = existing.to_vec();
    let mut indexes = output
        .iter()
        .enumerate()
        .map(|(index, entry)| (entry.shortcut.to_ascii_lowercase(), index))
        .collect::<HashMap<_, _>>();
    for entry in &preview.entries {
        let normalized = entry.shortcut.to_ascii_lowercase();
        if let Some(index) = indexes.get(&normalized).copied() {
            if policy == TextExpansionConflictPolicy::Overwrite {
                output[index] = entry.clone();
            }
        } else {
            indexes.insert(normalized, output.len());
            output.push(entry.clone());
        }
    }
    output
}

fn parse_legacy(source: &str) -> (Vec<TextExpansionEntry>, usize) {
    let mut entries = Vec::new();
    let mut invalid = 0;
    for line in source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        if line.starts_with(';') {
            continue;
        }
        let parsed = if line.starts_with(':') {
            let leading = line.bytes().take_while(|byte| *byte == b':').count();
            if leading >= 2 {
                Some((":".repeat(leading - 1), line[leading..].to_owned()))
            } else {
                None
            }
        } else {
            line.split_once(':')
                .map(|(shortcut, value)| (shortcut.to_owned(), value.to_owned()))
        };
        if let Some((shortcut, value)) = parsed {
            entries.push(TextExpansionEntry { shortcut, value });
        } else {
            invalid += 1;
        }
    }
    (entries, invalid)
}

fn map_rule_error(error: RuleError) -> TextExpansionValidationError {
    match error {
        RuleError::EmptyTrigger => TextExpansionValidationError::EmptyShortcut,
        RuleError::TriggerTooLong => TextExpansionValidationError::ShortcutTooLong,
        RuleError::UnsupportedTriggerCharacter => {
            TextExpansionValidationError::UnsupportedShortcutCharacter
        }
        RuleError::EmptyReplacement => TextExpansionValidationError::EmptyValue,
        RuleError::ReplacementTooLong => TextExpansionValidationError::ValueTooLong,
        RuleError::MultilineReplacement => TextExpansionValidationError::MultilineValue,
        RuleError::DuplicateTrigger => TextExpansionValidationError::DuplicateShortcut,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cases_native_yaml_round_trips_with_versioned_envelope_and_legacy_import_supports_headers_colons_and_invalid_rows()
     {
        native_yaml_round_trips_with_versioned_envelope();
        legacy_import_supports_headers_colons_and_invalid_rows();
    }

    fn native_yaml_round_trips_with_versioned_envelope() {
        let entries = vec![TextExpansionEntry {
            shortcut: "#hcm".to_owned(),
            value: "Thành phố Hồ Chí Minh".to_owned(),
        }];
        let yaml = export_text_expansions_yaml(&entries).unwrap();
        assert!(yaml.contains("format: vibekey-text-expansions"));
        let parsed =
            parse_text_expansion_import(yaml.as_bytes(), TextExpansionImportFormat::NativeYaml)
                .unwrap();
        assert_eq!(parsed.entries, entries);
    }

    #[test]
    fn released_native_yaml_fixture_reads_quoted_punctuation_and_vietnamese_scalars() {
        let source = r#"format: vibekey-text-expansions
version: 1
entries:
  - shortcut: dc
    value: "được: # đúng!"
  - shortcut: sig
    value: 'Xin chào, "bạn" — nhé?'
"#;
        let parsed =
            parse_text_expansion_import(source.as_bytes(), TextExpansionImportFormat::NativeYaml)
                .unwrap();

        assert_eq!(parsed.invalid_count, 0);
        assert_eq!(
            parsed.entries,
            vec![
                TextExpansionEntry {
                    shortcut: "dc".to_owned(),
                    value: "được: # đúng!".to_owned(),
                },
                TextExpansionEntry {
                    shortcut: "sig".to_owned(),
                    value: "Xin chào, \"bạn\" — nhé?".to_owned(),
                },
            ]
        );
    }

    fn legacy_import_supports_headers_colons_and_invalid_rows() {
        let source = ";Compatible macro data file version=1\n::colon\nf1:Formula One\ninvalid\n";
        let parsed =
            parse_text_expansion_import(source.as_bytes(), TextExpansionImportFormat::LegacyText)
                .unwrap();
        assert_eq!(parsed.entries[0].shortcut, ":");
        assert_eq!(parsed.entries[0].value, "colon");
        assert_eq!(parsed.entries[1].shortcut, "f1");
        assert_eq!(parsed.invalid_count, 1);
    }

    #[test]
    fn cases_preview_and_merge_preserve_order_and_conflict_policy_and_native_import_rejects_unsupported_versions_and_oversized_files()
     {
        preview_and_merge_preserve_order_and_conflict_policy();
        native_import_rejects_unsupported_versions_and_oversized_files();
    }

    fn preview_and_merge_preserve_order_and_conflict_policy() {
        let existing = vec![TextExpansionEntry {
            shortcut: "dc".to_owned(),
            value: "được".to_owned(),
        }];
        let parsed = TextExpansionImportPreview {
            entries: vec![
                TextExpansionEntry {
                    shortcut: "DC".to_owned(),
                    value: "được rồi".to_owned(),
                },
                TextExpansionEntry {
                    shortcut: "f1".to_owned(),
                    value: "Formula One".to_owned(),
                },
            ],
            new_count: 0,
            conflict_count: 0,
            invalid_count: 0,
        };
        let preview = prepare_text_expansion_import(&existing, parsed);
        assert_eq!((preview.new_count, preview.conflict_count), (1, 1));
        let merged = apply_text_expansion_import(
            &existing,
            &preview,
            TextExpansionConflictPolicy::Overwrite,
        );
        assert_eq!(merged[0].value, "được rồi");
        assert_eq!(merged[1].shortcut, "f1");
    }

    fn native_import_rejects_unsupported_versions_and_oversized_files() {
        let unsupported = "format: vibekey-text-expansions\nversion: 2\nentries: []\n";
        assert_eq!(
            parse_text_expansion_import(
                unsupported.as_bytes(),
                TextExpansionImportFormat::NativeYaml,
            ),
            Err(TextExpansionFileError::UnsupportedVersion)
        );
        let oversized = vec![b'x'; MAX_IMPORT_BYTES + 1];
        assert_eq!(
            parse_text_expansion_import(&oversized, TextExpansionImportFormat::LegacyText),
            Err(TextExpansionFileError::FileTooLarge)
        );
    }
}
