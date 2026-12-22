//! Add profile chooser dialog.

use crate::hooks::Updater;
use crate::widgets::{text_block, vstack};
use reactor::{ContentDialog, HorizontalAlignment, Symbol, View};
use vibekey_localization::{LanguageConfig, LanguageKey};
use vibekey_settings::AppProfile;

use super::super::discovery::{browse_executable, running_executables};
use super::editor::{EditorState, profile_from_path};
use super::picker::PickerState;
use crate::styles::brushes;

pub(crate) struct AddChooserProps {
    pub(crate) is_open: bool,
    pub(crate) existing_profiles: Vec<AppProfile>,
    pub(crate) language: LanguageConfig,
    pub(crate) set_open: crate::hooks::SetState<bool>,
    pub(crate) update_picker: Updater<PickerState>,
    pub(crate) update_editor: Updater<EditorState>,
}

pub(crate) fn add_chooser_dialog(props: AddChooserProps) -> View {
    if !props.is_open {
        return crate::widgets::empty();
    }

    let is_open = props.is_open;
    let language = props.language;
    let set_open = props.set_open.clone();
    let from_running_btn = running_apps_option(&props);
    let browse_btn = browse_option(&props);

    crate::widgets::dialog(
        ContentDialog::new()
            .title(language.text(LanguageKey::ProfileAddChooserTitle))
            .content(
                vstack((
                    text_block(language.text(LanguageKey::ProfileAddChooserDescription))
                        .foreground(brushes::SECONDARY_TEXT),
                    vstack((from_running_btn, browse_btn)).spacing(10.0),
                ))
                .spacing(16.0)
                .width(440.0),
            )
            .close_button_text(language.text(LanguageKey::CommonCancel))
            .is_open(is_open)
            .on_closed(move |_| {
                set_open.call(false);
            }),
    )
}

fn running_apps_option(props: &AddChooserProps) -> View {
    let close = props.set_open.clone();
    let update_picker = props.update_picker.clone();
    let existing = props.existing_profiles.clone();

    crate::widgets::icon_button(
        props.language.text(LanguageKey::ProfileAddChooserRunning),
        Symbol::AllApps,
    )
    .style(reactor::ButtonStyle::Subtle)
    .horizontal_alignment(HorizontalAlignment::Left)
    .height(44.0)
    .on_click(move || {
        close.call(false);
        let apps = running_executables()
            .into_iter()
            .filter(|app| {
                !existing
                    .iter()
                    .any(|profile| profile.executable.eq_ignore_ascii_case(&app.executable))
            })
            .collect();
        update_picker.call(move |_| PickerState {
            open: true,
            apps,
            selected: Vec::new(),
            filter: String::new(),
        });
    })
    .into()
}

fn browse_option(props: &AddChooserProps) -> View {
    let close = props.set_open.clone();
    let update_editor = props.update_editor.clone();

    crate::widgets::icon_button(
        props.language.text(LanguageKey::ProfileAddChooserBrowse),
        Symbol::OpenFile,
    )
    .style(reactor::ButtonStyle::Subtle)
    .horizontal_alignment(HorizontalAlignment::Left)
    .height(44.0)
    .on_click(move || {
        close.call(false);
        if let Some((executable, path)) = browse_executable() {
            update_editor.call(move |_| EditorState {
                open: true,
                index: None,
                draft: profile_from_path(executable, path),
            });
        }
    })
    .into()
}
