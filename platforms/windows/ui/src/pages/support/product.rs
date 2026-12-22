//! Compact product and legacy-install information.

use reactor::{Symbol, View};
use vibekey_localization::LanguageKey;

use crate::components::row::row;
use crate::components::section::section;

use super::super::PageContext;

pub(super) fn product_section(props: &PageContext) -> View {
    let language = props.language;
    let rows = vec![row(
        Some(crate::styles::FluentIcon::Info.into()),
        "VibeKey",
        language.text(LanguageKey::SupportProductTitle),
        crate::widgets::icon_button(language.text(LanguageKey::AboutOpenGithub), Symbol::World)
            .style(reactor::ButtonStyle::TextLink)
            .on_click(|| crate::effects::open_url("https://hub.2techy.dev"))
            .into(),
    )];
    #[cfg(feature = "msix-distribution")]
    let rows = if props.legacy_install_detected {
        let mut rows = rows;
        rows.push(row(
            Some(Symbol::Important.into()),
            language.text(LanguageKey::AboutLegacyTitle),
            language.text(LanguageKey::AboutLegacyDescription),
            crate::widgets::icon_button(
                language.text(LanguageKey::AboutLegacyOpenApps),
                Symbol::OpenLocal,
            )
            .on_click(|| crate::effects::open_url("ms-settings:appsfeatures"))
            .into(),
        ));
        rows
    } else {
        rows
    };
    section(language.text(LanguageKey::SupportProductGroup), rows)
}
