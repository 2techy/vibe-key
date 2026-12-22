//! Add/edit dialog bound to one reducer-backed editor session.

use crate::hooks::Updater;
use crate::widgets::{border, hstack, text_block, text_box, vstack};
use reactor::{ContentDialog, ContentDialogResult, HorizontalAlignment, View};
use vibekey_localization::LanguageKey;
use vibekey_settings::TextExpansionEntry;

use crate::styles::{brushes, metrics};

use super::model::{self, EditorDraft, EditorMode, EditorState};
use crate::pages::PageContext;

/// Current editor state plus the reducer used by entry rows and dialog fields.
#[derive(Clone)]
pub(super) struct EditorViewState {
    state: EditorState,
    update: Updater<EditorState>,
}

impl EditorViewState {
    pub(super) fn new(state: EditorState, update: Updater<EditorState>) -> Self {
        Self { state, update }
    }

    pub(super) fn open_add(&self) {
        self.update.call(|_| EditorState::add());
    }

    pub(super) fn open_edit(&self, index: usize, entry: &TextExpansionEntry) {
        let next = EditorState::edit(index, entry);
        self.update.call(move |_| next);
    }
}

pub(super) fn dialog(props: &PageContext, view: EditorViewState) -> View {
    let language = props.language;
    let mode = view.state.mode.unwrap_or(EditorMode::Add);
    let draft = view.state.draft.clone();
    let title = match mode {
        EditorMode::Add => language.text(LanguageKey::TextEditorNew),
        EditorMode::Edit(_) => language.text(LanguageKey::TextEditorEdit),
    };
    let shortcut_input = text_box(draft.shortcut.clone())
        .header(language.text(LanguageKey::TextEditorShortcut))
        .placeholder_text(language.text(LanguageKey::TextEditorShortcutPlaceholder))
        .on_text_changed({
            let update = view.update.clone();
            move |shortcut: std::rc::Rc<str>| {
                update.call(move |state| state.with_shortcut(shortcut.to_string()))
            }
        });
    let value_input = text_box(draft.value.clone())
        .header(language.text(LanguageKey::TextEditorValue))
        .placeholder_text(language.text(LanguageKey::TextEditorValuePlaceholder))
        .on_text_changed({
            let update = view.update.clone();
            move |value: std::rc::Rc<str>| {
                update.call(move |state| state.with_value(value.to_string()))
            }
        });
    let validation = model::validate_entry(&props.settings, mode, &draft);
    let error = validation_error(
        validation.as_ref().err().copied(),
        !draft.shortcut.trim().is_empty() && !draft.value.trim().is_empty(),
        language,
    );
    crate::widgets::dialog(
        ContentDialog::new()
            .title(title)
            .content(
                vstack((
                    text_block(language.text(LanguageKey::TextEditorDescription))
                        .foreground(brushes::SECONDARY_TEXT)
                        .text_wrapping(reactor::TextWrapping::Wrap),
                    editor_preview_card(&draft),
                    shortcut_input,
                    value_input,
                    error,
                ))
                .spacing(metrics::TEXT_EXPANSION_EDITOR_GAP)
                .width(metrics::TEXT_EXPANSION_DIALOG_WIDTH),
            )
            .primary_button_text(language.text(LanguageKey::CommonSave))
            .close_button_text(language.text(LanguageKey::CommonCancel))
            .is_primary_button_enabled(validation.is_ok())
            .is_open(view.state.mode.is_some())
            .on_closed(close_handler(props, mode, validation.ok(), view.update)),
    )
}

fn close_handler(
    props: &PageContext,
    mode: EditorMode,
    validated: Option<EditorDraft>,
    close: Updater<EditorState>,
) -> impl Fn(ContentDialogResult) + use<> {
    let editing_shortcut = match mode {
        EditorMode::Add => None,
        EditorMode::Edit(index) => props
            .settings
            .text_expansions
            .get(index)
            .map(|entry| entry.shortcut.clone()),
    };
    let update = props.update_settings.clone();
    move |result| {
        if result == ContentDialogResult::Primary
            && let Some(draft) = validated.clone()
        {
            let editing_shortcut = editing_shortcut.clone();
            update.call(move |settings| {
                let target = match mode {
                    EditorMode::Add => Some(EditorMode::Add),
                    EditorMode::Edit(_) => editing_shortcut
                        .as_deref()
                        .and_then(|shortcut| model::entry_index(&settings, shortcut))
                        .map(EditorMode::Edit),
                };
                match target {
                    Some(target) => model::save_entry(settings, target, draft.clone()),
                    None => settings,
                }
            });
        }
        close.call(|_| EditorState::default());
    }
}

fn editor_preview_card(draft: &EditorDraft) -> View {
    let shortcut_display = if draft.shortcut.trim().is_empty() {
        "..."
    } else {
        draft.shortcut.as_str()
    };
    let value_display = if draft.value.trim().is_empty() {
        "..."
    } else {
        draft.value.as_str()
    };

    let badge = border(
        text_block(shortcut_display)
            .font_family("Cascadia Code, Consolas, monospace")
            .font_size(12.0)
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
        .foreground(brushes::SECONDARY_TEXT);

    let target_text = text_block(value_display)
        .font_size(13.0)
        .text_wrapping(reactor::TextWrapping::Wrap);

    border(
        hstack((badge, arrow, target_text))
            .spacing(10.0)
            .horizontal_alignment(HorizontalAlignment::Stretch),
    )
    .background(brushes::CARD_BACKGROUND)
    .border_brush(brushes::CARD_STROKE)
    .border_thickness(reactor::Thickness::uniform(
        metrics::SURFACE_BORDER_THICKNESS,
    ))
    .corner_radius(metrics::CARD_RADIUS)
    .padding(metrics::SETTING_ROW_PADDING)
    .horizontal_alignment(HorizontalAlignment::Stretch)
    .into()
}

fn validation_error(
    error: Option<vibekey_settings::TextExpansionValidationError>,
    visible: bool,
    language: vibekey_localization::LanguageConfig,
) -> View {
    error
        .filter(|_| visible)
        .map(|error| {
            text_block(model::validation_message(error, language))
                .foreground(brushes::SECONDARY_TEXT)
                .text_wrapping(reactor::TextWrapping::Wrap)
                .automation_name(language.text(LanguageKey::TextEditorErrorAutomation))
                .into()
        })
        .unwrap_or(crate::widgets::empty())
}
