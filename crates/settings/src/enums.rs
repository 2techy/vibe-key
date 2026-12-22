use serde::{Deserialize, Serialize};

/// Language mode currently used for keyboard input.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LanguageMode {
    /// Vietnamese input processing is enabled.
    #[default]
    Vietnamese,
    /// Input is passed through as English text.
    English,
}

/// Character encoding used for generated text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Encoding {
    /// Standard Unicode text.
    #[default]
    Unicode,
}

/// Vietnamese input convention used by the composition engine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TypingMethod {
    /// Standard Telex, including standalone `w` → `ư`.
    #[default]
    Telex,
    /// Telex that keeps a standalone `w` literal.
    SimpleTelex,
    /// Number-key-based VNI.
    VNI,
}

/// Policy used to position tone marks in Vietnamese syllables.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TonePlacement {
    /// Traditional tone placement.
    #[default]
    Traditional,
    /// Modern tone placement.
    Modern,
}

/// Theme preference for the Settings application.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    /// Follow the operating-system theme.
    #[default]
    System,
    /// Always use the light theme.
    Light,
    /// Always use the dark theme.
    Dark,
}

/// Language preference for application UI text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppLanguage {
    /// Follow the operating-system language.
    #[default]
    System,
    /// Display English UI text.
    English,
    /// Display Vietnamese UI text.
    Vietnamese,
}

/// Accent color used by application controls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccentColor {
    /// Blue accent.
    #[default]
    Blue,
    /// Purple accent.
    Purple,
    /// Green accent.
    Green,
    /// Orange accent.
    Orange,
    /// Red accent.
    Red,
}

/// Visual style used for the notification-area icon.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrayIconStyle {
    /// Fluent-style icon.
    #[default]
    Fluent,
    /// Classic VibeKey icon.
    Classic,
}
