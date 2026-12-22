//! Typed, platform-neutral keyboard shortcut settings.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use thiserror::Error;

/// Product operations that may be assigned a keyboard shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShortcutAction {
    /// Enables or disables all input processing.
    MasterSwitch,
    /// Switches between Vietnamese and English input modes.
    SwitchLanguage,
    /// Opens or focuses the Settings application.
    OpenSettings,
    /// Restores the raw keys retained by the active composition.
    RestoreRaw,
    /// Temporarily bypasses input processing.
    QuickDisable,
}

impl ShortcutAction {
    /// Stable product order used by validation and settings presentation.
    pub const ALL: [Self; 5] = [
        Self::MasterSwitch,
        Self::SwitchLanguage,
        Self::OpenSettings,
        Self::RestoreRaw,
        Self::QuickDisable,
    ];
}

/// Modifier keys that form the prefix of a shortcut chord.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ShortcutModifiers {
    /// Control is required.
    pub control: bool,
    /// Alt is required.
    pub alt: bool,
    /// Shift is required.
    pub shift: bool,
    /// The Windows key is required.
    pub windows: bool,
}

impl ShortcutModifiers {
    /// Returns whether no modifier is required.
    pub const fn is_empty(self) -> bool {
        !self.control && !self.alt && !self.shift && !self.windows
    }

    fn names(self) -> impl Iterator<Item = &'static str> {
        [
            (self.control, "Ctrl"),
            (self.alt, "Alt"),
            (self.shift, "Shift"),
            (self.windows, "Win"),
        ]
        .into_iter()
        .filter_map(|(enabled, name)| enabled.then_some(name))
    }
}

/// A supported non-modifier key in a shortcut chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShortcutKey {
    /// An ASCII letter or decimal digit, normalized to uppercase.
    Character(char),
    /// The Space key.
    Space,
    /// The Escape key.
    Escape,
    /// A function key from F1 through F12.
    Function(u8),
}

/// A disabled shortcut or one validated keyboard chord.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ShortcutBinding {
    /// No keyboard shortcut is registered for the action.
    #[default]
    Disabled,
    /// A validated chord containing modifiers, an optional main key, or both.
    Chord {
        /// Exact modifier set required by the chord.
        modifiers: ShortcutModifiers,
        /// Optional main key; `None` represents a modifier-only chord.
        key: Option<ShortcutKey>,
    },
}

impl ShortcutBinding {
    /// Parses one human-readable persisted shortcut.
    ///
    /// # Errors
    ///
    /// Returns a typed error for empty, duplicate, unsupported, or ambiguous tokens.
    pub fn parse(value: &str) -> Result<Self, ShortcutParseError> {
        value.parse()
    }

    /// Returns whether this binding disables the associated action.
    pub const fn is_disabled(self) -> bool {
        matches!(self, Self::Disabled)
    }
}

/// Why a persisted shortcut string could not be parsed.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ShortcutParseError {
    /// The shortcut contains no tokens.
    #[error("shortcut is empty")]
    Empty,
    /// A modifier or main key appears more than once.
    #[error("shortcut contains a duplicate token")]
    DuplicateToken,
    /// The shortcut contains more than one non-modifier key.
    #[error("shortcut contains multiple main keys")]
    MultipleKeys,
    /// A token is outside the supported key set.
    #[error("shortcut contains an unsupported token: {0}")]
    UnsupportedToken(String),
}

/// One pair of product actions assigned the same active chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShortcutConflict {
    /// First action in stable product order.
    pub first: ShortcutAction,
    /// Later action assigned the same chord.
    pub second: ShortcutAction,
    /// Conflicting normalized chord.
    pub binding: ShortcutBinding,
}

impl FromStr for ShortcutBinding {
    type Err = ShortcutParseError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let value = value.trim();
        if value.is_empty() {
            return Err(ShortcutParseError::Empty);
        }
        if value.eq_ignore_ascii_case("Disabled") {
            return Ok(Self::Disabled);
        }

        let mut modifiers = ShortcutModifiers::default();
        let mut key = None;
        for token in value.split('+').map(str::trim) {
            add_token(token, &mut modifiers, &mut key)?;
        }

        if modifiers.is_empty() && key.is_none() {
            return Err(ShortcutParseError::Empty);
        }
        Ok(Self::Chord { modifiers, key })
    }
}

fn add_token(
    token: &str,
    modifiers: &mut ShortcutModifiers,
    key: &mut Option<ShortcutKey>,
) -> Result<(), ShortcutParseError> {
    match token.to_ascii_lowercase().as_str() {
        "" => Err(ShortcutParseError::Empty),
        "ctrl" | "control" => set_once(&mut modifiers.control),
        "alt" => set_once(&mut modifiers.alt),
        "shift" => set_once(&mut modifiers.shift),
        "win" | "windows" => set_once(&mut modifiers.windows),
        _ => set_main_key(key, parse_key(token)?),
    }
}

fn set_main_key(
    key: &mut Option<ShortcutKey>,
    parsed: ShortcutKey,
) -> Result<(), ShortcutParseError> {
    if key.replace(parsed).is_some() {
        Err(ShortcutParseError::MultipleKeys)
    } else {
        Ok(())
    }
}

fn set_once(flag: &mut bool) -> Result<(), ShortcutParseError> {
    if std::mem::replace(flag, true) {
        Err(ShortcutParseError::DuplicateToken)
    } else {
        Ok(())
    }
}

fn parse_key(token: &str) -> Result<ShortcutKey, ShortcutParseError> {
    let upper = token.to_ascii_uppercase();
    match upper.as_str() {
        "SPACE" => Ok(ShortcutKey::Space),
        "ESCAPE" | "ESC" => Ok(ShortcutKey::Escape),
        _ => parse_function_key(&upper)
            .or_else(|| parse_character_key(&upper))
            .ok_or_else(|| ShortcutParseError::UnsupportedToken(token.to_owned())),
    }
}

fn parse_function_key(token: &str) -> Option<ShortcutKey> {
    token
        .strip_prefix('F')
        .and_then(|value| value.parse::<u8>().ok())
        .filter(|number| (1..=12).contains(number))
        .map(ShortcutKey::Function)
}

fn parse_character_key(token: &str) -> Option<ShortcutKey> {
    match token.as_bytes() {
        [character] if character.is_ascii_alphanumeric() => {
            Some(ShortcutKey::Character(char::from(*character)))
        }
        _ => None,
    }
}

impl fmt::Display for ShortcutKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Character(character) => write!(formatter, "{character}"),
            Self::Space => formatter.write_str("Space"),
            Self::Escape => formatter.write_str("Escape"),
            Self::Function(number) => write!(formatter, "F{number}"),
        }
    }
}

impl fmt::Display for ShortcutBinding {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self::Chord { modifiers, key } = self else {
            return formatter.write_str("Disabled");
        };

        let mut separator = "";
        for name in modifiers.names() {
            formatter.write_str(separator)?;
            formatter.write_str(name)?;
            separator = "+";
        }
        if let Some(key) = key {
            write!(formatter, "{separator}{key}")?;
        }
        Ok(())
    }
}

impl Serialize for ShortcutBinding {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for ShortcutBinding {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        value.parse().map_err(de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_normalizes_supported_bindings() {
        let cases = [
            ("disabled", "Disabled"),
            ("control + shift", "Ctrl+Shift"),
            ("alt+z", "Alt+Z"),
            ("Escape", "Escape"),
            (" esc ", "Escape"),
            ("space", "Space"),
            ("a", "A"),
            ("0", "0"),
            ("9", "9"),
            ("f", "F"),
            ("f01", "F1"),
            ("F12", "F12"),
            (
                "a + windows + shift + ALT + control",
                "Ctrl+Alt+Shift+Win+A",
            ),
            ("Windows", "Win"),
            ("shift+windows+control+alt", "Ctrl+Alt+Shift+Win"),
            ("Win+Space", "Win+Space"),
            ("ctrl+F12", "Ctrl+F12"),
        ];
        for (input, expected) in cases {
            assert_eq!(
                ShortcutBinding::parse(input).unwrap().to_string(),
                expected,
                "{input}"
            );
        }
    }

    #[test]
    fn rejects_empty_duplicate_ambiguous_and_unsupported_bindings() {
        for (input, expected) in [
            ("", ShortcutParseError::Empty),
            ("  ", ShortcutParseError::Empty),
            ("+Ctrl", ShortcutParseError::Empty),
            ("Ctrl+", ShortcutParseError::Empty),
            ("Ctrl+ +R", ShortcutParseError::Empty),
            ("Ctrl+Control", ShortcutParseError::DuplicateToken),
            ("Win+Windows", ShortcutParseError::DuplicateToken),
            ("Ctrl+A+B", ShortcutParseError::MultipleKeys),
            ("A+A", ShortcutParseError::MultipleKeys),
        ] {
            assert_eq!(ShortcutBinding::parse(input), Err(expected), "{input}");
        }
        for token in ["F0", "F13", "F256", "Tab", "AB", "é", "_", "Disabled"] {
            // Preserve the offending token, including case, and report an
            // unsupported second key before considering MultipleKeys.
            let input = format!("Ctrl+A+{token}");
            assert_eq!(
                ShortcutBinding::parse(&input),
                Err(ShortcutParseError::UnsupportedToken(token.to_owned())),
                "{input}"
            );
        }
    }

    #[test]
    fn serde_round_trips_as_a_canonical_string() {
        let binding = ShortcutBinding::parse("control + alt + v").unwrap();
        assert_eq!(serde_json::to_string(&binding).unwrap(), "\"Ctrl+Alt+V\"");
        assert_eq!(
            serde_json::from_str::<ShortcutBinding>("\"ctrl+alt+v\"").unwrap(),
            binding
        );
    }
}
