//! Typed Segoe Fluent Icons with dual font fallback.
//!
//! Provides a type-safe enum `FluentIcon` that converts directly into WinUI `Icon`
//! via `impl From<FluentIcon> for Icon` (just like `Symbol`).

use reactor::Icon;

pub(crate) const ICON_FONT_FAMILY: &str = "Segoe Fluent Icons, Segoe MDL2 Assets";

/// Type-safe fluent icon definitions supporting Windows 10 & 11 fallback.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FluentIcon {
    Settings,
    Keyboard,
    AllApps,
    Shortcuts,
    QuickNote,
    Personalize,
    ColorPalette,
    Support,
    Info,
    Help,
    Startup,
    OpenWindow,
    Pin,
    EyeView,
    Diagnostic,
    DocumentLog,
    Folder,
    Refresh,
    Reset,
    Feedback,
    World,
    Edit,
    Delete,
    Add,
    Search,
    Save,
}

impl FluentIcon {
    /// Returns the raw Unicode glyph character string.
    pub(crate) const fn glyph(self) -> &'static str {
        match self {
            Self::Settings => "\u{E713}",
            Self::Keyboard | Self::Shortcuts => "\u{E765}",
            Self::AllApps => "\u{E71D}",
            Self::QuickNote => "\u{E8D3}",
            Self::Personalize => "\u{E771}",
            Self::ColorPalette => "\u{E790}",
            Self::Support | Self::Info => "\u{E946}",
            Self::Help => "\u{E897}",
            Self::Startup => "\u{E7E8}",
            Self::OpenWindow => "\u{E78B}",
            Self::Pin => "\u{E718}",
            Self::EyeView => "\u{E7B3}",
            Self::Diagnostic => "\u{E9D9}",
            Self::DocumentLog => "\u{E8A5}",
            Self::Folder => "\u{E8B7}",
            Self::Refresh => "\u{E72C}",
            Self::Reset => "\u{E777}",
            Self::Feedback => "\u{E939}",
            Self::World => "\u{E774}",
            Self::Edit => "\u{E70F}",
            Self::Delete => "\u{E74D}",
            Self::Add => "\u{E710}",
            Self::Search => "\u{E721}",
            Self::Save => "\u{E74E}",
        }
    }

    /// Converts this fluent icon into a WinUI `Icon` using the system icon font.
    pub(crate) fn as_icon(self) -> Icon {
        Icon::font(self.glyph())
    }
}

impl From<FluentIcon> for Icon {
    fn from(icon: FluentIcon) -> Self {
        icon.as_icon()
    }
}
