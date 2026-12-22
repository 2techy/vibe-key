//! Running application picker dialog.

use crate::hooks::{SettingsUpdater, Updater};
use crate::widgets::{border, check_box, hstack, scroll_viewer, text_block, text_box, vstack};
use reactor::{
    CheckBox, ContentDialog, ContentDialogResult, HorizontalAlignment, ScrollBarVisibility, View,
};
use vibekey_localization::{LanguageConfig, LanguageKey};
use vibekey_settings::AppProfile;

use super::super::discovery::RunningApp;
use super::super::empty_state;
use super::super::icons;
use crate::pages::PageContext;
use crate::styles::{brushes, metrics};

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PickerState {
    pub(crate) open: bool,
    pub(crate) apps: Vec<RunningApp>,
    pub(crate) selected: Vec<String>,
    pub(crate) filter: String,
}

pub(crate) struct PickerDialogProps<'a> {
    pub(crate) context: &'a PageContext,
    pub(crate) language: LanguageConfig,
    pub(crate) state: PickerState,
    pub(crate) update: Updater<PickerState>,
}

pub(crate) fn picker_dialog(props: PickerDialogProps<'_>) -> View {
    if !props.state.open {
        return crate::widgets::empty();
    }

    let filter_query = props.state.filter.trim().to_ascii_lowercase();
    let matching_apps = filter_apps(&props.state.apps, &filter_query);
    let rows = render_picker_rows(
        &matching_apps,
        &props.state.selected,
        props.update.clone(),
        props.language,
    );

    let filter_input =
        render_filter_input(&props.state.filter, props.update.clone(), props.language);
    let selected_counter = render_selected_counter(props.state.selected.len(), props.language);

    let selected = props.state.selected.clone();
    let apps = props.state.apps.clone();
    let save = props.context.update_settings.clone();
    let close = props.update.clone();

    crate::widgets::dialog(
        ContentDialog::new()
            .title(props.language.text(LanguageKey::ProfilePickerTitle))
            .content(
                vstack((
                    text_block(props.language.text(LanguageKey::ProfilePickerDescription)),
                    filter_input,
                    selected_counter,
                    scroll_viewer(vstack(rows).spacing(8.0))
                        .height(340.0)
                        .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                        .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto),
                ))
                .spacing(12.0)
                .width(520.0),
            )
            .primary_button_text(props.language.text(LanguageKey::ProfilePickerAdd))
            .close_button_text(props.language.text(LanguageKey::CommonCancel))
            .is_primary_button_enabled(!selected.is_empty())
            .is_open(props.state.open)
            .on_closed(move |result| {
                if result == ContentDialogResult::Primary {
                    save_selected_profiles(&save, &selected, &apps);
                }
                close.call(|mut state| {
                    state.open = false;
                    state
                });
            }),
    )
}

fn filter_apps<'a>(apps: &'a [RunningApp], query: &str) -> Vec<&'a RunningApp> {
    apps.iter()
        .filter(|app| query.is_empty() || app.executable.to_ascii_lowercase().contains(query))
        .collect()
}

fn save_selected_profiles(save: &SettingsUpdater, selected: &[String], apps: &[RunningApp]) {
    let new_profiles: Vec<_> = selected
        .iter()
        .filter_map(|executable| apps.iter().find(|app| &app.executable == executable))
        .map(|app| super::editor::profile_from_path(app.executable.clone(), app.path.clone()))
        .collect();
    save.call(move |mut settings| {
        append_new_profiles(&mut settings.app_profiles, &new_profiles);
        settings
    });
}

fn append_new_profiles(profiles: &mut Vec<AppProfile>, new_profiles: &[AppProfile]) {
    let mut executables: std::collections::HashSet<_> = profiles
        .iter()
        .map(|profile| profile.executable.to_ascii_lowercase())
        .collect();
    profiles.extend(
        new_profiles
            .iter()
            .filter(|profile| executables.insert(profile.executable.to_ascii_lowercase()))
            .cloned(),
    );
}

fn render_filter_input(
    filter: &str,
    update: Updater<PickerState>,
    language: LanguageConfig,
) -> View {
    text_box(filter.to_owned())
        .placeholder_text(language.text(LanguageKey::ProfilePickerSearch))
        .on_text_changed(move |value: std::rc::Rc<str>| {
            update.call(move |mut state| {
                state.filter = value.to_string();
                state
            });
        })
        .into()
}

fn render_selected_counter(count: usize, language: LanguageConfig) -> View {
    text_block(format!(
        "{}: {count}",
        language.text(LanguageKey::ProfilePickerSelected),
    ))
    .font_size(metrics::SETTING_ROW_DESCRIPTION_SIZE)
    .foreground(brushes::SECONDARY_TEXT)
    .into()
}

fn render_picker_rows(
    matching_apps: &[&RunningApp],
    selected: &[String],
    update: Updater<PickerState>,
    language: LanguageConfig,
) -> Vec<View> {
    if matching_apps.is_empty() {
        return vec![empty_state(
            language.text(LanguageKey::ProfilePickerEmpty),
            language.text(LanguageKey::ProfilePickerDescription),
            language.text(LanguageKey::ProfileEmptyAutomation),
        )];
    }

    matching_apps
        .iter()
        .map(|app| {
            let is_checked = selected.contains(&app.executable);
            render_picker_row(app, is_checked, update.clone())
        })
        .collect()
}

fn render_picker_row(app: &RunningApp, checked: bool, update: Updater<PickerState>) -> View {
    let app_name = app.executable.clone();
    let checkbox: CheckBox = check_box(checked)
        .content(app.executable.clone())
        .horizontal_alignment(HorizontalAlignment::Left)
        .on_is_checked_changed(move |is_checked: Option<bool>| {
            let app_name = app_name.clone();
            update.call(move |mut state| {
                if is_checked == Some(true) {
                    if !state.selected.contains(&app_name) {
                        state.selected.push(app_name);
                    }
                } else {
                    state.selected.retain(|item| item != &app_name);
                }
                state
            });
        });

    let icon = render_picker_icon(&app.path, &app.executable);

    border(hstack((icon, checkbox)).spacing(12.0))
        .padding(8.0)
        .corner_radius(metrics::CARD_RADIUS)
        .border_brush(brushes::CARD_STROKE)
        .border_thickness(reactor::Thickness::uniform(
            metrics::SURFACE_BORDER_THICKNESS,
        ))
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .into()
}

fn render_picker_icon(path: &str, executable: &str) -> View {
    icons::app_icon_uri(Some(path), executable)
        .and_then(|uri| reactor::Image::new().source(uri).ok())
        .map(|image| image.width(28.0).height(28.0).into())
        .unwrap_or_else(|| {
            text_block(crate::styles::FluentIcon::AllApps.glyph())
                .font_family("Segoe Fluent Icons, Segoe MDL2 Assets")
                .font_size(metrics::SETTING_ROW_ICON_SIZE)
                .foreground(brushes::SECONDARY_TEXT)
                .width(28.0)
                .into()
        })
}
