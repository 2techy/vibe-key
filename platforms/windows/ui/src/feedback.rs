//! Feedback dialog presentation and mailto action construction.

use crate::hooks::SetState;
use crate::widgets::{button, hstack, text_block, vstack};
use reactor::{ContentDialog, HorizontalAlignment, Symbol, TooltipExt as _, View};
use vibekey_localization::{LanguageConfig, LanguageKey};

use crate::styles::{brushes, metrics};

const FEEDBACK_EMAIL: &str = "contact@2techy.dev";

pub(crate) fn dialog(
    language: LanguageConfig,
    is_open: bool,
    set_dialog_open: SetState<bool>,
) -> View {
    let categories = hstack((
        category_button(
            Symbol::Favorite,
            language.text(LanguageKey::FeedbackFeature),
            "Feature%20request",
        ),
        category_button(
            Symbol::Repair,
            language.text(LanguageKey::FeedbackBug),
            "Bug%20report",
        ),
        category_button(
            Symbol::Help,
            language.text(LanguageKey::FeedbackHelp),
            "Question",
        ),
        category_button(
            Symbol::Comment,
            language.text(LanguageKey::FeedbackOther),
            "Feedback",
        ),
    ))
    .spacing(metrics::FEEDBACK_CATEGORY_GAP);

    let email_url = format!("mailto:{FEEDBACK_EMAIL}");
    let email = button(FEEDBACK_EMAIL)
        .on_click(move || crate::effects::open_url(&email_url))
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .min_height(metrics::FEEDBACK_EMAIL_BUTTON_HEIGHT)
        .automation_name(language.text(LanguageKey::FeedbackEmailAutomation));

    let close_dialog = set_dialog_open.clone();
    crate::widgets::dialog(
        ContentDialog::new()
            .title(language.text(LanguageKey::NavFeedback))
            .content(
                vstack((
                    categories,
                    email,
                    text_block(language.text(LanguageKey::FeedbackDescription))
                        .foreground(brushes::SECONDARY_TEXT)
                        .text_wrapping(reactor::TextWrapping::Wrap),
                ))
                .spacing(metrics::FEEDBACK_CONTENT_GAP)
                .width(metrics::FEEDBACK_DIALOG_WIDTH),
            )
            .close_button_text(language.text(LanguageKey::CommonClose))
            .is_open(is_open)
            .on_closed(move |_| close_dialog.call(false)),
    )
}

fn category_button(icon: Symbol, label: &'static str, subject: &'static str) -> View {
    let url = format!("mailto:{FEEDBACK_EMAIL}?subject=VibeKey%20{subject}");
    crate::widgets::icon_button("", icon)
        .on_click(move || crate::effects::open_url(&url))
        .width(metrics::FEEDBACK_CATEGORY_SIZE)
        .height(metrics::FEEDBACK_CATEGORY_SIZE)
        .automation_name(label)
        .tooltip(label)
}
