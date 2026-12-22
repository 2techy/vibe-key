//! Delete profile confirmation dialog.

use reactor::{ContentDialog, ContentDialogResult, View};
use vibekey_localization::{LanguageConfig, LanguageKey};

use crate::pages::PageContext;

pub(crate) fn delete_dialog(
    props: &PageContext,
    language: LanguageConfig,
    delete_index: Option<usize>,
    set_delete_index: crate::hooks::SetState<Option<usize>>,
) -> View {
    let executable = delete_index
        .and_then(|index| props.settings.app_profiles.get(index))
        .map(|profile| profile.executable.clone())
        .unwrap_or_default();
    let update = props.update_settings.clone();
    let close = set_delete_index.clone();

    crate::widgets::dialog(
        ContentDialog::new()
            .title(language.text(LanguageKey::ProfileDeleteTitle))
            .content(language.format(
                LanguageKey::ProfileDeleteDescription,
                &[("executable", &executable)],
            ))
            .primary_button_text(language.text(LanguageKey::CommonDelete))
            .close_button_text(language.text(LanguageKey::CommonCancel))
            .is_open(delete_index.is_some())
            .on_closed(move |result| {
                if result == ContentDialogResult::Primary && delete_index.is_some() {
                    let executable = executable.clone();
                    update.call(move |mut settings| {
                        settings.app_profiles.retain(|profile| {
                            !profile.executable.eq_ignore_ascii_case(&executable)
                        });
                        settings
                    });
                }
                close.call(None);
            }),
    )
}
