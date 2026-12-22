//! Per-application input profile settings page.

mod dialogs;
mod discovery;
mod icons;

use crate::hooks::Updater;
use crate::widgets::{border, grid, hstack, scroll_viewer, text_block, text_box, vstack};
use reactor::{
    GridLength, HorizontalAlignment, ScrollBarVisibility, Symbol, VerticalAlignment, View,
};
use vibekey_localization::{LanguageConfig, LanguageKey};
use vibekey_settings::{AppProfile, LanguageMode};

use self::dialogs::{
    AddChooserProps, EditorState, PickerDialogProps, PickerState, add_chooser_dialog,
    delete_dialog, editor_dialog, picker_dialog,
};
use crate::components::row::row;
use crate::components::section::keyed_section_rows;
use crate::pages::PageContext;
use crate::styles::{brushes, metrics};

pub(crate) fn profiles_page(props: &PageContext, cx: &mut crate::hooks::RenderCx) -> View {
    let (query, set_query) = cx.use_state(String::new());
    let (editor, update_editor) = cx.use_reducer(EditorState::default());
    let (picker, update_picker) = cx.use_reducer(PickerState::default());
    let (delete_index, set_delete_index) = cx.use_state::<Option<usize>>(None);
    let (add_chooser_open, set_add_chooser_open) = cx.use_state(false);

    let language = props.language;
    let filtered_profiles = build_filtered_rows(FilterRowsProps {
        profiles: &props.settings.app_profiles,
        query: &query,
        language,
        update_editor: update_editor.clone(),
        set_delete_index: set_delete_index.clone(),
    });

    let header_area = render_header_area(CommandBarProps {
        language,
        query,
        count: props.settings.app_profiles.len(),
        set_query,
        set_chooser_open: set_add_chooser_open.clone(),
    });

    let scrollable_list = render_scrollable_list(
        props.settings.app_profiles.is_empty(),
        filtered_profiles,
        language,
    );

    let dialogs = render_dialogs(ProfilesDialogsProps {
        context: props,
        add_chooser_open,
        set_add_chooser_open,
        editor,
        update_editor,
        picker,
        update_picker,
        delete_index,
        set_delete_index,
    });

    border(
        grid((
            grid((header_area,)).grid_row(0),
            grid((scrollable_list,)).grid_row(1),
            grid((dialogs,)).grid_row(0),
        ))
        .rows([GridLength::Auto, GridLength::Star(1.0)])
        .row_spacing(12.0)
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .vertical_alignment(VerticalAlignment::Stretch),
    )
    .padding(reactor::Thickness {
        left: metrics::PAGE_GUTTER_LEFT,
        top: metrics::PAGE_GUTTER_TOP,
        right: metrics::PAGE_GUTTER_RIGHT,
        bottom: 0.0,
    })
    .horizontal_alignment(HorizontalAlignment::Stretch)
    .vertical_alignment(VerticalAlignment::Stretch)
    .into()
}

struct FilterRowsProps<'a> {
    profiles: &'a [AppProfile],
    query: &'a str,
    language: LanguageConfig,
    update_editor: Updater<EditorState>,
    set_delete_index: crate::hooks::SetState<Option<usize>>,
}

fn build_filtered_rows(props: FilterRowsProps<'_>) -> Vec<(String, View)> {
    let q = props.query.trim().to_ascii_lowercase();
    let language = props.language;
    let update_editor = props.update_editor;
    let set_delete_index = props.set_delete_index;

    props
        .profiles
        .iter()
        .enumerate()
        .filter(|(_, profile)| q.is_empty() || profile.executable.to_ascii_lowercase().contains(&q))
        .map(|(index, profile)| {
            (
                profile.executable.clone(),
                profile_entry_row(ProfileEntryRowProps {
                    index,
                    profile,
                    language,
                    update_editor: update_editor.clone(),
                    set_delete_index: set_delete_index.clone(),
                }),
            )
        })
        .collect()
}

struct CommandBarProps {
    language: LanguageConfig,
    query: String,
    count: usize,
    set_query: crate::hooks::SetState<String>,
    set_chooser_open: crate::hooks::SetState<bool>,
}

fn render_header_area(props: CommandBarProps) -> View {
    let language = props.language;
    vstack((
        vstack((
            text_block(language.text(LanguageKey::ProfilesTitle))
                .font_size(metrics::PAGE_TITLE_SIZE)
                .font_weight(reactor::FontWeight::SEMI_BOLD),
            text_block(language.text(LanguageKey::ProfilesSubtitle))
                .font_size(metrics::PAGE_SUBTITLE_SIZE)
                .foreground(brushes::SECONDARY_TEXT),
        ))
        .spacing(metrics::PAGE_HEADER_TEXT_GAP),
        text_block(language.text(LanguageKey::ProfilesGroup))
            .font_size(metrics::SETTING_GROUP_TITLE_SIZE)
            .font_weight(reactor::FontWeight::SEMI_BOLD),
        render_command_bar(props),
    ))
    .spacing(metrics::PAGE_GROUP_STACK_GAP)
    .into()
}

fn render_command_bar(props: CommandBarProps) -> View {
    let language = props.language;
    let search = text_box(props.query)
        .placeholder_text(language.text(LanguageKey::ProfileSearchPlaceholder))
        .on_text_changed(move |query: std::rc::Rc<str>| props.set_query.call(query.to_string()))
        .width(260.0)
        .automation_name(language.text(LanguageKey::ProfileSearchAutomation));

    let count_text = text_block(format!(
        "{} {}",
        props.count,
        language.text(LanguageKey::NavProfiles).to_lowercase()
    ))
    .font_size(metrics::SETTING_ROW_DESCRIPTION_SIZE)
    .foreground(brushes::SECONDARY_TEXT)
    .vertical_alignment(VerticalAlignment::Center);

    let left_group = hstack((search, count_text))
        .spacing(12.0)
        .vertical_alignment(VerticalAlignment::Center);

    let add_btn = crate::widgets::icon_button(language.text(LanguageKey::ProfileAdd), Symbol::Add)
        .style(reactor::ButtonStyle::Accent)
        .vertical_alignment(VerticalAlignment::Center)
        .on_click(move || props.set_chooser_open.call(true));

    grid((
        left_group.grid_column(0),
        add_btn
            .grid_column(1)
            .horizontal_alignment(HorizontalAlignment::Right),
    ))
    .columns([GridLength::Star(1.0), GridLength::Auto])
    .horizontal_alignment(HorizontalAlignment::Stretch)
    .vertical_alignment(VerticalAlignment::Center)
    .into()
}

fn render_scrollable_list(
    is_empty: bool,
    filtered_profiles: Vec<(String, View)>,
    language: LanguageConfig,
) -> View {
    let list_element = if is_empty {
        empty_state(
            language.text(LanguageKey::ProfileEmpty),
            language.text(LanguageKey::ProfileEmptyDescription),
            language.text(LanguageKey::ProfileEmptyAutomation),
        )
    } else if filtered_profiles.is_empty() {
        empty_state(
            language.text(LanguageKey::ProfileNoResultsTitle),
            language.text(LanguageKey::ProfileNoResultsDescription),
            language.text(LanguageKey::ProfileNoResultsAutomation),
        )
    } else {
        keyed_section_rows(filtered_profiles)
    };

    scroll_viewer(
        border(list_element)
            .padding(reactor::Thickness {
                left: 0.0,
                top: 0.0,
                right: 0.0,
                bottom: metrics::PAGE_GUTTER_BOTTOM,
            })
            .horizontal_alignment(HorizontalAlignment::Stretch),
    )
    .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
    .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
    .vertical_alignment(VerticalAlignment::Stretch)
    .into()
}

struct ProfilesDialogsProps<'a> {
    context: &'a PageContext,
    add_chooser_open: bool,
    set_add_chooser_open: crate::hooks::SetState<bool>,
    editor: EditorState,
    update_editor: Updater<EditorState>,
    picker: PickerState,
    update_picker: Updater<PickerState>,
    delete_index: Option<usize>,
    set_delete_index: crate::hooks::SetState<Option<usize>>,
}

fn render_dialogs(props: ProfilesDialogsProps<'_>) -> View {
    let language = props.context.language;
    let context = props.context;
    vstack((
        add_chooser_dialog(AddChooserProps {
            is_open: props.add_chooser_open,
            existing_profiles: context.settings.app_profiles.clone(),
            language,
            set_open: props.set_add_chooser_open,
            update_picker: props.update_picker.clone(),
            update_editor: props.update_editor.clone(),
        }),
        editor_dialog(context, language, props.editor, props.update_editor),
        picker_dialog(PickerDialogProps {
            context,
            language,
            state: props.picker,
            update: props.update_picker,
        }),
        delete_dialog(
            context,
            language,
            props.delete_index,
            props.set_delete_index,
        ),
    ))
    .into()
}

struct ProfileEntryRowProps<'a> {
    index: usize,
    profile: &'a AppProfile,
    language: LanguageConfig,
    update_editor: Updater<EditorState>,
    set_delete_index: crate::hooks::SetState<Option<usize>>,
}

fn profile_entry_row(props: ProfileEntryRowProps<'_>) -> View {
    let current = props.profile.clone();
    let index = props.index;
    let update_editor = props.update_editor;
    let set_delete = props.set_delete_index;

    let edit_btn =
        crate::widgets::icon_button(props.language.text(LanguageKey::CommonEdit), Symbol::Edit)
            .style(reactor::ButtonStyle::Subtle)
            .height(metrics::STANDARD_CONTROL_HEIGHT)
            .on_click(move || {
                let current = current.clone();
                update_editor.call(move |_| EditorState {
                    open: true,
                    index: Some(index),
                    draft: current,
                });
            });

    let delete_btn = crate::widgets::icon_button(
        props.language.text(LanguageKey::CommonDelete),
        Symbol::Delete,
    )
    .style(reactor::ButtonStyle::Subtle)
    .height(metrics::STANDARD_CONTROL_HEIGHT)
    .on_click(move || set_delete.call(Some(index)));

    row(
        profile_icon(props.profile),
        props.profile.executable.clone(),
        profile_summary(props.profile, props.language),
        hstack((edit_btn, delete_btn))
            .spacing(metrics::INLINE_ACTION_GAP)
            .into(),
    )
}

fn profile_icon(profile: &AppProfile) -> Option<crate::components::row::RowIcon> {
    icons::app_icon_uri(profile.executable_path.as_deref(), &profile.executable)
        .and_then(|uri| reactor::Image::new().source(uri).ok())
        .map(Into::into)
        .or_else(|| Some(crate::styles::FluentIcon::AllApps.into()))
}

fn profile_summary(profile: &AppProfile, language: LanguageConfig) -> String {
    let mut items = Vec::new();
    if let Some(item) = language_summary(profile.language_mode, language) {
        items.push(item);
    }
    if let Some(item) = expansion_summary(profile.expansion_enabled, language) {
        items.push(item);
    }
    if let Some(item) = capitalize_summary(profile.auto_capitalize, language) {
        items.push(item);
    }
    if items.is_empty() {
        language.text(LanguageKey::ProfileInheritAll).to_owned()
    } else {
        items.join(" · ")
    }
}

fn language_summary(mode: Option<LanguageMode>, language: LanguageConfig) -> Option<String> {
    let mode = mode?;
    let text = match mode {
        LanguageMode::Vietnamese => language.text(LanguageKey::InputModeVietnamese),
        LanguageMode::English => language.text(LanguageKey::InputModeEnglish),
    };
    Some(format!(
        "{}: {text}",
        language.text(LanguageKey::ProfileLanguage)
    ))
}

fn expansion_summary(enabled: Option<bool>, language: LanguageConfig) -> Option<String> {
    let status = boolean_status(enabled?, language);
    Some(format!(
        "{}: {status}",
        language.text(LanguageKey::ProfileExpansion)
    ))
}

fn capitalize_summary(enabled: Option<bool>, language: LanguageConfig) -> Option<String> {
    let status = boolean_status(enabled?, language);
    Some(format!(
        "{}: {status}",
        language.text(LanguageKey::ProfileAutoCapitalize)
    ))
}

fn boolean_status(value: bool, language: LanguageConfig) -> &'static str {
    if value {
        language.text(LanguageKey::CommonOn)
    } else {
        language.text(LanguageKey::CommonOff)
    }
}

pub(crate) fn empty_state(title: &str, description: &str, automation_name: &str) -> View {
    border(
        vstack((
            text_block(title).font_weight(reactor::FontWeight::SEMI_BOLD),
            text_block(description).foreground(brushes::SECONDARY_TEXT),
        ))
        .spacing(metrics::PAGE_HEADER_TEXT_GAP)
        .horizontal_alignment(HorizontalAlignment::Left),
    )
    .padding(reactor::Thickness {
        left: metrics::SETTING_ROW_PADDING_HORIZONTAL,
        top: metrics::SETTING_ROW_PADDING,
        right: metrics::SETTING_ROW_PADDING_HORIZONTAL,
        bottom: metrics::SETTING_ROW_PADDING,
    })
    .corner_radius(metrics::CARD_RADIUS)
    .border_brush(brushes::CARD_STROKE)
    .border_thickness(reactor::Thickness::uniform(
        metrics::SURFACE_BORDER_THICKNESS,
    ))
    .background(brushes::CARD_BACKGROUND)
    .horizontal_alignment(HorizontalAlignment::Stretch)
    .automation_name(automation_name)
    .into()
}
