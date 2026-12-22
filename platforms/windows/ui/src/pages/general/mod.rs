//! General dashboard composition and application lifecycle controls.

mod dashboard;
mod lifecycle;

use reactor::View;
use vibekey_localization::LanguageKey;
use vibekey_settings::ShortcutAction;

use crate::components::page::{PageLayoutProps, page_layout};
use crate::components::section::section;

use super::{PageContext, input, shortcuts};

pub(crate) fn general_page(props: &PageContext, _cx: &mut crate::hooks::RenderCx) -> View {
    let language = props.language;
    page_layout(
        PageLayoutProps {
            key: "app-page-general",
            title: language.text(LanguageKey::NavGeneral),
            subtitle: language.text(LanguageKey::GeneralSubtitle),
        },
        (
            section(
                language.text(LanguageKey::GeneralQuickGroup),
                (input::language_mode_row(props, language),),
            ),
            section(
                language.text(LanguageKey::GeneralShortcutsGroup),
                (shortcuts::shortcut_row_for(
                    props,
                    language,
                    ShortcutAction::OpenSettings,
                ),),
            ),
            dashboard::settings_links(props),
            lifecycle::application_settings(props),
        ),
    )
}
