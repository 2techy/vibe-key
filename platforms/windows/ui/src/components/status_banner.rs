//! Semantic status banner shared by operation-oriented pages.

use reactor::{InfoBar, View};

/// Visual severity independent of any feature domain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StatusKind {
    Information,
    Success,
    Warning,
    Error,
}

/// Localized content rendered by a semantic status banner.
pub(crate) struct StatusBannerProps {
    pub(crate) title: String,
    pub(crate) message: String,
    pub(crate) kind: StatusKind,
    pub(crate) closable: bool,
}

/// Renders an accessible native InfoBar with consistent close behavior.
pub(crate) fn status_banner(props: StatusBannerProps) -> View {
    let severity = match props.kind {
        StatusKind::Information => reactor::InfoBarSeverity::Informational,
        StatusKind::Success => reactor::InfoBarSeverity::Success,
        StatusKind::Warning => reactor::InfoBarSeverity::Warning,
        StatusKind::Error => reactor::InfoBarSeverity::Error,
    };
    InfoBar::new()
        .title(props.title)
        .message(props.message)
        .severity(severity)
        .is_open(true)
        .is_closable(props.closable)
        .into()
}
