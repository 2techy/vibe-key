//! Search toolbar, expansion entry rows, empty states, and deletion flow.

use crate::hooks::SetState;
use crate::widgets::{border, button, grid, hstack, text_block, text_box, vstack};
use reactor::{
    ContentDialog, ContentDialogResult, GridLength, HorizontalAlignment, Symbol, VerticalAlignment,
    View,
};
use vibekey_localization::{LanguageConfig, LanguageKey};
use vibekey_settings::TextExpansionEntry;

use crate::styles::{FluentIcon, brushes, metrics};

use super::editor::EditorViewState;
use super::model;
use crate::pages::PageContext;

/// Delete-dialog selection; `None` keeps the dialog closed.
#[derive(Clone)]
pub(super) struct DeleteViewState {
    pub(super) index: Option<usize>,
    pub(super) set_index: SetState<Option<usize>>,
}

impl DeleteViewState {
    pub(super) fn new(index: Option<usize>, set_index: SetState<Option<usize>>) -> Self {
        Self { index, set_index }
    }
}

pub(super) struct CommandBarProps {
    pub(super) query: String,
    pub(super) total_count: usize,
    pub(super) matching_count: usize,
    pub(super) enabled: bool,
    pub(super) language: LanguageConfig,
    pub(super) set_query: SetState<String>,
    pub(super) editor: EditorViewState,
}

pub(super) fn render_command_bar(props: CommandBarProps) -> View {
    let language = props.language;
    let editor = props.editor;
    let enabled = props.enabled;
    let query_is_empty = props.query.trim().is_empty();

    let search_box = text_box(props.query)
        .placeholder_text(language.text(LanguageKey::TextSearchPlaceholder))
        .on_text_changed({
            let set = props.set_query.clone();
            move |query: std::rc::Rc<str>| set.call(query.to_string())
        })
        .is_enabled(enabled)
        .width(260.0)
        .automation_name(language.text(LanguageKey::TextSearchAutomation));

    let count_text = if query_is_empty {
        format!(
            "{} ({})",
            language.text(LanguageKey::TextListGroup),
            props.total_count
        )
    } else {
        format!(
            "{}: {}/{}",
            language.text(LanguageKey::TextListGroup),
            props.matching_count,
            props.total_count
        )
    };

    let count_label = text_block(count_text)
        .font_size(13.0)
        .foreground(brushes::SECONDARY_TEXT)
        .vertical_alignment(VerticalAlignment::Center);

    let add_button = crate::widgets::icon_button(language.text(LanguageKey::TextAdd), Symbol::Add)
        .style(reactor::ButtonStyle::Accent)
        .is_enabled(enabled)
        .height(metrics::STANDARD_CONTROL_HEIGHT)
        .on_click(move || editor.open_add());

    let left_group = hstack((search_box, count_label))
        .spacing(12.0)
        .vertical_alignment(VerticalAlignment::Center);

    grid((
        grid((left_group,)).grid_column(0),
        grid((add_button,))
            .grid_column(1)
            .horizontal_alignment(HorizontalAlignment::Right),
    ))
    .columns([GridLength::Star(1.0), GridLength::Auto])
    .horizontal_alignment(HorizontalAlignment::Stretch)
    .vertical_alignment(VerticalAlignment::Center)
    .into()
}

pub(super) struct EntryRowProps<'a> {
    pub(super) index: usize,
    pub(super) entry: &'a TextExpansionEntry,
    pub(super) enabled: bool,
    pub(super) language: LanguageConfig,
    pub(super) editor: EditorViewState,
    pub(super) delete: DeleteViewState,
}

pub(super) fn render_entry_row(props: EntryRowProps<'_>) -> View {
    let icon = entry_icon();
    let content = entry_content(props.entry);
    let actions = entry_actions(&props);

    border(
        grid((
            grid((icon,)).grid_column(0),
            grid((content,)).grid_column(1),
            grid((actions,)).grid_column(2),
        ))
        .columns([
            GridLength::Pixel(metrics::SETTING_ROW_ICON_SLOT_WIDTH),
            GridLength::Star(1.0),
            GridLength::Auto,
        ])
        .column_spacing(metrics::SETTING_ROW_COLUMN_GAP)
        .horizontal_alignment(HorizontalAlignment::Stretch),
    )
    .min_height(metrics::SETTING_ROW_MIN_HEIGHT)
    .padding(reactor::Thickness {
        left: metrics::SETTING_ROW_PADDING_HORIZONTAL,
        top: metrics::SETTING_ROW_PADDING,
        right: metrics::SETTING_ROW_PADDING_HORIZONTAL,
        bottom: metrics::SETTING_ROW_PADDING,
    })
    .horizontal_alignment(HorizontalAlignment::Stretch)
    .into()
}

fn entry_icon() -> View {
    text_block(FluentIcon::QuickNote.glyph())
        .font_family("Segoe Fluent Icons, Segoe MDL2 Assets")
        .font_size(metrics::SETTING_ROW_ICON_SIZE)
        .foreground(brushes::SECONDARY_TEXT)
        .width(metrics::SETTING_ROW_ICON_WIDTH)
        .horizontal_alignment(HorizontalAlignment::Center)
        .vertical_alignment(VerticalAlignment::Center)
        .into()
}

fn entry_content(entry: &TextExpansionEntry) -> View {
    let badge = border(
        text_block(entry.shortcut.clone())
            .font_family("Cascadia Code, Consolas, monospace")
            .font_size(13.0)
            .font_weight(reactor::FontWeight::SEMI_BOLD),
    )
    .background(brushes::CARD_BACKGROUND)
    .corner_radius(4.0)
    .padding(reactor::Thickness {
        left: 8.0,
        top: 2.0,
        right: 8.0,
        bottom: 2.0,
    })
    .border_brush(brushes::CARD_STROKE)
    .border_thickness(reactor::Thickness::uniform(1.0));

    let arrow = text_block("→")
        .font_size(14.0)
        .foreground(brushes::SECONDARY_TEXT)
        .vertical_alignment(VerticalAlignment::Center);

    let target_value = text_block(entry.value.clone())
        .font_size(14.0)
        .vertical_alignment(VerticalAlignment::Center);

    hstack((badge, arrow, target_value))
        .spacing(8.0)
        .vertical_alignment(VerticalAlignment::Center)
        .into()
}

fn entry_actions(props: &EntryRowProps<'_>) -> View {
    let index = props.index;
    let language = props.language;
    let edit_btn = {
        let entry = props.entry.clone();
        let editor = props.editor.clone();
        crate::widgets::icon_button(language.text(LanguageKey::CommonEdit), Symbol::Edit)
            .style(reactor::ButtonStyle::Subtle)
            .is_enabled(props.enabled)
            .height(metrics::STANDARD_CONTROL_HEIGHT)
            .on_click(move || editor.open_edit(index, &entry))
    };

    let delete_btn = {
        let delete = props.delete.clone();
        crate::widgets::icon_button(language.text(LanguageKey::CommonDelete), Symbol::Delete)
            .style(reactor::ButtonStyle::Subtle)
            .is_enabled(props.enabled)
            .height(metrics::STANDARD_CONTROL_HEIGHT)
            .on_click(move || delete.set_index.call(Some(index)))
    };

    hstack((edit_btn, delete_btn))
        .spacing(metrics::INLINE_ACTION_GAP)
        .horizontal_alignment(HorizontalAlignment::Right)
        .vertical_alignment(VerticalAlignment::Center)
        .into()
}

pub(super) fn entry_key(entry: &TextExpansionEntry) -> String {
    entry.shortcut.clone()
}

pub(super) struct EmptyStateProps {
    pub(super) list_is_empty: bool,
    pub(super) enabled: bool,
    pub(super) language: LanguageConfig,
    pub(super) editor: EditorViewState,
    pub(super) set_query: SetState<String>,
}

pub(super) fn render_empty_state(props: EmptyStateProps) -> View {
    let language = props.language;
    if props.list_is_empty {
        let editor = props.editor;
        let action = crate::widgets::icon_button(language.text(LanguageKey::TextAdd), Symbol::Add)
            .style(reactor::ButtonStyle::Accent)
            .is_enabled(props.enabled)
            .on_click(move || editor.open_add())
            .into();

        empty_card(EmptyCardProps {
            icon: FluentIcon::QuickNote,
            title: language.text(LanguageKey::TextEmptyTitle),
            description: language.text(LanguageKey::TextEmptyDescription),
            automation: language.text(LanguageKey::TextEmptyAutomation),
            action,
        })
    } else {
        let set_query = props.set_query;
        let action = button(language.text(LanguageKey::CommonCancel))
            .style(reactor::ButtonStyle::Subtle)
            .on_click(move || set_query.call(String::new()))
            .into();

        empty_card(EmptyCardProps {
            icon: FluentIcon::Search,
            title: language.text(LanguageKey::TextNoResultsTitle),
            description: language.text(LanguageKey::TextNoResultsDescription),
            automation: language.text(LanguageKey::TextNoResultsAutomation),
            action,
        })
    }
}

struct EmptyCardProps<'a> {
    icon: FluentIcon,
    title: &'a str,
    description: &'a str,
    automation: &'a str,
    action: View,
}

fn empty_card(props: EmptyCardProps<'_>) -> View {
    border(
        vstack((
            text_block(props.icon.glyph())
                .font_family("Segoe Fluent Icons, Segoe MDL2 Assets")
                .font_size(36.0)
                .foreground(brushes::SECONDARY_TEXT)
                .horizontal_alignment(HorizontalAlignment::Center),
            text_block(props.title)
                .font_size(15.0)
                .font_weight(reactor::FontWeight::SEMI_BOLD)
                .horizontal_alignment(HorizontalAlignment::Center),
            text_block(props.description)
                .foreground(brushes::SECONDARY_TEXT)
                .horizontal_alignment(HorizontalAlignment::Center),
            props.action,
        ))
        .spacing(12.0)
        .horizontal_alignment(HorizontalAlignment::Center),
    )
    .padding(metrics::EMPTY_STATE_PADDING)
    .corner_radius(metrics::CARD_RADIUS)
    .border_brush(brushes::CARD_STROKE)
    .border_thickness(reactor::Thickness::uniform(
        metrics::SURFACE_BORDER_THICKNESS,
    ))
    .background(brushes::CARD_BACKGROUND)
    .horizontal_alignment(HorizontalAlignment::Stretch)
    .automation_name(props.automation)
    .into()
}

pub(super) fn delete_dialog(props: &PageContext, view: DeleteViewState) -> View {
    let language = props.language;
    let shortcut = view
        .index
        .and_then(|index| props.settings.text_expansions.get(index))
        .map(|entry| entry.shortcut.clone())
        .unwrap_or_default();
    let update = props.update_settings.clone();
    let close = view.set_index;

    crate::widgets::dialog(
        ContentDialog::new()
            .title(language.text(LanguageKey::TextDeleteTitle))
            .content(language.format(
                LanguageKey::TextDeleteDescription,
                &[("shortcut", &shortcut)],
            ))
            .primary_button_text(language.text(LanguageKey::CommonDelete))
            .close_button_text(language.text(LanguageKey::CommonCancel))
            .is_open(view.index.is_some())
            .on_closed(move |result| {
                if result == ContentDialogResult::Primary && view.index.is_some() {
                    let shortcut = shortcut.clone();
                    update.call(
                        move |settings| match model::entry_index(&settings, &shortcut) {
                            Some(index) => model::delete_entry(settings, index),
                            None => settings,
                        },
                    );
                }
                close.call(None);
            }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(shortcut: &str) -> TextExpansionEntry {
        TextExpansionEntry {
            shortcut: shortcut.to_owned(),
            value: format!("value for {shortcut}"),
        }
    }

    fn matching_keys(entries: &[TextExpansionEntry], query: &str) -> Vec<String> {
        entries
            .iter()
            .filter(|entry| model::entry_matches(entry, query))
            .map(entry_key)
            .collect()
    }

    #[test]
    fn cases_filtering_preserves_entry_identity_and_deleting_an_earlier_entry_preserves_following_identity()
     {
        filtering_preserves_entry_identity();
        deleting_an_earlier_entry_preserves_following_identity();
    }

    fn filtering_preserves_entry_identity() {
        let entries = [entry("alpha"), entry("beta")];
        let all = matching_keys(&entries, "");

        assert_eq!(matching_keys(&entries, "beta"), vec![all[1].clone()]);
    }

    fn deleting_an_earlier_entry_preserves_following_identity() {
        let mut entries = vec![entry("alpha"), entry("beta")];
        let retained_key = entry_key(&entries[1]);

        entries.remove(0);

        assert_eq!(entry_key(&entries[0]), retained_key);
    }

    #[test]
    fn editing_a_shortcut_changes_entry_identity() {
        let mut entry = entry("before");
        let previous_key = entry_key(&entry);

        entry.shortcut = "after".to_owned();

        assert_ne!(entry_key(&entry), previous_key);
    }
}
