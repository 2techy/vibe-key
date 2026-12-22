//! Support center composition for updates, diagnostics, feedback, and product details.

pub(crate) mod diagnostics;
mod product;
mod update;

#[cfg(feature = "standalone-distribution")]
use crate::widgets::{text_block, vstack};
use reactor::View;
#[cfg(feature = "standalone-distribution")]
use reactor::{ContentDialog, ContentDialogResult};
use vibekey_localization::LanguageKey;

use crate::components::page::{PageLayoutProps, page_layout};
#[cfg(feature = "standalone-distribution")]
use crate::styles::metrics;

use super::PageContext;

pub(crate) fn support_page(props: &PageContext, cx: &mut crate::hooks::RenderCx) -> View {
    let language = props.language;
    let (feedback_open, set_feedback_open) = cx.use_state(false);
    let content = (
        update::update_section(props),
        diagnostics::diagnostics_section(props, cx, set_feedback_open.clone()),
        product::product_section(props),
        crate::feedback::dialog(language, feedback_open, set_feedback_open),
        force_exit_dialog(props),
    );

    page_layout(
        PageLayoutProps {
            key: "app-page-support",
            title: language.text(LanguageKey::NavSupport),
            subtitle: language.text(LanguageKey::SupportSubtitle),
        },
        content,
    )
}

#[cfg(feature = "standalone-distribution")]
fn force_exit_dialog(props: &PageContext) -> View {
    let language = props.language;
    let is_open = matches!(
        props.update_state.snapshot.operation,
        crate::state::UpdateOperation::ConfirmForceExit
    );
    crate::widgets::dialog(
        ContentDialog::new()
            .title(language.text(LanguageKey::AboutVersionConfirmForceExitTitle))
            .content(
                vstack((
                    text_block(language.text(LanguageKey::AboutVersionConfirmForceExitMsg1)),
                    text_block(language.text(LanguageKey::AboutVersionConfirmForceExitMsg2)),
                ))
                .spacing(metrics::FEEDBACK_CONTENT_GAP)
                .width(metrics::FEEDBACK_DIALOG_WIDTH),
            )
            .primary_button_text(language.text(LanguageKey::AboutVersionForceExitInstall))
            .close_button_text(language.text(LanguageKey::CommonCancel))
            .is_open(is_open)
            .on_closed(move |result| {
                if result == ContentDialogResult::Primary {
                    crate::effects::force_exit_and_install();
                } else {
                    crate::effects::cancel_force_exit();
                }
            }),
    )
}

#[cfg(feature = "msix-distribution")]
fn force_exit_dialog(_props: &PageContext) -> View {
    crate::widgets::empty()
}
