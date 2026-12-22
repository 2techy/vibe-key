//! Distribution-aware update card composition.

mod actions;
mod model;

use crate::widgets::{grid, hstack, vstack};
use reactor::{Symbol, View};
use vibekey_localization::LanguageKey;

use crate::components::row::row;
use crate::components::section::{section_content, section_rows};
use crate::components::status_banner::status_banner;
use crate::styles::metrics;

use super::super::PageContext;

pub(super) fn update_section(props: &PageContext) -> View {
    let language = props.language;
    let header = row(
        Some(Symbol::Sync.into()),
        format!("VibeKey v{}", model::current_version()),
        model::last_checked(language, props.update_state.last_successful_check_unix),
        hstack((
            actions::release_notes_action(language),
            grid((actions::update_action(language, props),))
                .min_width(metrics::SUPPORT_ACTION_MIN_WIDTH),
        ))
        .spacing(metrics::INLINE_ACTION_GAP)
        .into(),
    );
    let card = section_rows((header,));
    let content = match model::update_banner(language, &props.update_state) {
        Some(banner) => vstack((card, status_banner(banner)))
            .spacing(metrics::INLINE_ACTION_GAP)
            .into(),
        None => card,
    };
    section_content(language.text(LanguageKey::SupportUpdatesGroup), content)
}
