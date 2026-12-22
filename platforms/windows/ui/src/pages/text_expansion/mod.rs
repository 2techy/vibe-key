//! Text Expansion page state construction and focused subview composition.

mod editor;
mod entries;
mod model;
mod transfer;

use crate::widgets::{border, grid, scroll_viewer, text_block, vstack};
use reactor::{GridLength, HorizontalAlignment, ScrollBarVisibility, VerticalAlignment, View};
use vibekey_localization::LanguageKey;

use self::editor::EditorViewState;
use self::entries::{
    CommandBarProps, DeleteViewState, EmptyStateProps, EntryRowProps, delete_dialog,
    render_command_bar, render_empty_state, render_entry_row,
};
use self::model::EditorState;
use self::transfer::TransferViewState;
use super::PageContext;
use crate::styles::{brushes, metrics};

pub(crate) fn text_expansion_page(props: &PageContext, cx: &mut crate::hooks::RenderCx) -> View {
    let (query, set_query) = cx.use_state(String::new());
    let (editor_state, update_editor) = cx.use_reducer(EditorState::default());
    let (delete_index, set_delete_index) = cx.use_state::<Option<usize>>(None);

    let editor = EditorViewState::new(editor_state, update_editor);
    let delete = DeleteViewState::new(delete_index, set_delete_index);
    let transfer = TransferViewState::new(
        props.text_expansion_transfer_state.clone(),
        props.set_text_expansion_transfer_state.clone(),
    );

    let matching = build_matching_rows(props, &query, &editor, &delete);
    let total_count = props.settings.text_expansions.len();
    let matching_count = matching.len();
    let enabled = props.settings.text_expansion_enabled;

    let header_area = render_header_area(HeaderAreaProps {
        context: props,
        transfer: &transfer,
        command_bar: CommandBarProps {
            query: query.clone(),
            total_count,
            matching_count,
            enabled,
            language: props.language,
            set_query: set_query.clone(),
            editor: editor.clone(),
        },
    });

    let content_list = if matching.is_empty() {
        render_empty_state(EmptyStateProps {
            list_is_empty: total_count == 0,
            enabled,
            language: props.language,
            editor: editor.clone(),
            set_query,
        })
    } else {
        crate::components::section::keyed_section_rows(matching)
    };

    let scrollable_list = render_scrollable_list(content_list);
    let dialogs = render_dialogs(props, editor, delete, transfer);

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

fn build_matching_rows(
    props: &PageContext,
    query: &str,
    editor: &EditorViewState,
    delete: &DeleteViewState,
) -> Vec<(String, View)> {
    let enabled = props.settings.text_expansion_enabled;
    props
        .settings
        .text_expansions
        .iter()
        .enumerate()
        .filter(|(_, entry)| model::entry_matches(entry, query))
        .map(|(index, entry)| {
            (
                entries::entry_key(entry),
                render_entry_row(EntryRowProps {
                    index,
                    entry,
                    enabled,
                    language: props.language,
                    editor: editor.clone(),
                    delete: delete.clone(),
                }),
            )
        })
        .collect()
}

struct HeaderAreaProps<'a> {
    context: &'a PageContext,
    transfer: &'a TransferViewState,
    command_bar: CommandBarProps,
}

fn render_header_area(props: HeaderAreaProps<'_>) -> View {
    let language = props.context.language;
    vstack((
        vstack((
            text_block(language.text(LanguageKey::TextPageTitle))
                .font_size(metrics::PAGE_TITLE_SIZE)
                .font_weight(reactor::FontWeight::SEMI_BOLD),
            text_block(language.text(LanguageKey::TextPageSubtitle))
                .font_size(metrics::PAGE_SUBTITLE_SIZE)
                .foreground(brushes::SECONDARY_TEXT),
        ))
        .spacing(metrics::PAGE_HEADER_TEXT_GAP),
        transfer::status_banner(language, props.transfer),
        transfer::manage_section(props.context),
        render_command_bar(props.command_bar),
    ))
    .spacing(12.0)
    .horizontal_alignment(HorizontalAlignment::Stretch)
    .into()
}

fn render_scrollable_list(content_list: View) -> View {
    scroll_viewer(
        border(content_list)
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

fn render_dialogs(
    props: &PageContext,
    editor: EditorViewState,
    delete: DeleteViewState,
    transfer: TransferViewState,
) -> View {
    vstack((
        editor::dialog(props, editor),
        delete_dialog(props, delete),
        transfer::import_dialog(props.language, transfer),
    ))
    .into()
}
