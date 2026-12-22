//! Import/export controls, status banners, and import-preview confirmation.

use crate::hooks::SetState;
use crate::widgets::hstack;
use reactor::{ContentDialog, ContentDialogResult, InfoBar, Symbol, View};
use vibekey_localization::{LanguageConfig, LanguageKey};
use vibekey_settings::{TextExpansionConflictPolicy, TextExpansionImportPreview};

use crate::components::row::{RowContent, RowDensity, ToggleRowProps, row, toggle_row};
use crate::components::section::section;
use crate::state::TextExpansionTransferState;
use crate::styles::metrics;

use super::model;
use crate::pages::PageContext;

/// Shared transfer result and setter observed by transfer subviews.
#[derive(Clone)]
pub(super) struct TransferViewState {
    state: TextExpansionTransferState,
    set_state: SetState<TextExpansionTransferState>,
}

impl TransferViewState {
    pub(super) fn new(
        state: TextExpansionTransferState,
        set_state: SetState<TextExpansionTransferState>,
    ) -> Self {
        Self { state, set_state }
    }
}

pub(super) fn status_banner(language: LanguageConfig, view: &TransferViewState) -> View {
    let Some((title, message, kind)) = banner_copy(&view.state) else {
        return crate::widgets::empty();
    };
    let banner = InfoBar::new()
        .is_open(true)
        .title(language.text(title))
        .message(language.text(message));
    let banner = match kind {
        BannerKind::Success => banner.severity(reactor::InfoBarSeverity::Success),
        BannerKind::Error => banner.severity(reactor::InfoBarSeverity::Error),
    };
    let close = view.set_state.clone();
    banner
        .on_closed(move || close.call(TextExpansionTransferState::Idle))
        .into()
}

pub(super) fn manage_section(props: &PageContext) -> View {
    section(
        props.language.text(LanguageKey::TextManageGroup),
        [enabled_row(props), transfer_row(props)],
    )
}

pub(super) fn import_dialog(language: LanguageConfig, view: TransferViewState) -> View {
    let preview = match &view.state {
        TextExpansionTransferState::ImportReady(preview) => Some(preview.clone()),
        _ => None,
    };
    let message = preview
        .as_ref()
        .map(|preview| import_preview_message(language, preview))
        .unwrap_or_default();
    let close = view.set_state;

    crate::widgets::dialog(
        ContentDialog::new()
            .title(language.text(LanguageKey::TextImportPreviewTitle))
            .content(message)
            .primary_button_text(language.text(LanguageKey::TextImportOverwrite))
            .secondary_button_text(language.text(LanguageKey::TextImportSkip))
            .close_button_text(language.text(LanguageKey::CommonCancel))
            .is_open(preview.is_some())
            .on_closed(move |result| {
                close.call(TextExpansionTransferState::Idle);
                if let (Some(policy), Some(preview)) = (conflict_policy(result), preview.clone()) {
                    crate::effects::commit_text_expansion_import(preview, policy);
                }
            }),
    )
}

fn enabled_row(props: &PageContext) -> View {
    let language = props.language;
    let update = props.update_settings.clone();
    toggle_row(ToggleRowProps {
        content: RowContent::new(
            Some(crate::styles::FluentIcon::QuickNote.into()),
            language.text(LanguageKey::TextEnabledTitle),
            language.text(LanguageKey::TextEnabledDescription),
        ),
        automation_name: language.text(LanguageKey::TextEnabledAutomation).to_owned(),
        is_on: props.settings.text_expansion_enabled,
        on_label: language.text(LanguageKey::CommonOn).to_owned(),
        off_label: language.text(LanguageKey::CommonOff).to_owned(),
        density: RowDensity::Normal,
        on_toggled: reactor::Callback::new(move |enabled| {
            update.call(move |settings| model::update_enabled(settings, enabled));
        }),
    })
}

fn transfer_row(props: &PageContext) -> View {
    let language = props.language;
    let enabled = props.settings.text_expansion_enabled;
    let import_entries = props.settings.text_expansions.clone();
    let export_entries = props.settings.text_expansions.clone();
    row(
        Some(Symbol::Download.into()),
        language.text(LanguageKey::TextTransferTitle),
        language.text(LanguageKey::TextTransferDescription),
        hstack((
            crate::widgets::icon_button(language.text(LanguageKey::CommonImport), Symbol::Download)
                .is_enabled(enabled)
                .on_click(move || {
                    crate::effects::start_text_expansion_import(import_entries.clone());
                }),
            crate::widgets::icon_button(language.text(LanguageKey::CommonExport), Symbol::Save)
                .is_enabled(enabled)
                .on_click(move || {
                    crate::effects::start_text_expansion_export(export_entries.clone());
                }),
        ))
        .spacing(metrics::INLINE_ACTION_GAP)
        .into(),
    )
}

#[derive(Clone, Copy)]
enum BannerKind {
    Success,
    Error,
}

fn banner_copy(
    state: &TextExpansionTransferState,
) -> Option<(LanguageKey, LanguageKey, BannerKind)> {
    match state {
        TextExpansionTransferState::Imported => Some((
            LanguageKey::TextImportSuccessTitle,
            LanguageKey::TextImportSuccessMessage,
            BannerKind::Success,
        )),
        TextExpansionTransferState::Exported => Some((
            LanguageKey::TextExportSuccessTitle,
            LanguageKey::TextExportSuccessMessage,
            BannerKind::Success,
        )),
        TextExpansionTransferState::Error => Some((
            LanguageKey::TextTransferErrorTitle,
            LanguageKey::TextTransferErrorMessage,
            BannerKind::Error,
        )),
        TextExpansionTransferState::Idle | TextExpansionTransferState::ImportReady(_) => None,
    }
}

fn conflict_policy(result: ContentDialogResult) -> Option<TextExpansionConflictPolicy> {
    match result {
        ContentDialogResult::Primary => Some(TextExpansionConflictPolicy::Overwrite),
        ContentDialogResult::Secondary => Some(TextExpansionConflictPolicy::Skip),
        _ => None,
    }
}

fn import_preview_message(
    language: LanguageConfig,
    preview: &TextExpansionImportPreview,
) -> String {
    let new_count = preview.new_count.to_string();
    let conflicts = preview.conflict_count.to_string();
    let invalid = preview.invalid_count.to_string();
    language.format(
        LanguageKey::TextImportPreviewMessage,
        &[
            ("new", &new_count),
            ("conflicts", &conflicts),
            ("invalid", &invalid),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialog_results_map_to_the_expected_conflict_policy() {
        assert_eq!(
            conflict_policy(ContentDialogResult::Primary),
            Some(TextExpansionConflictPolicy::Overwrite)
        );
        assert_eq!(
            conflict_policy(ContentDialogResult::Secondary),
            Some(TextExpansionConflictPolicy::Skip)
        );
        assert_eq!(conflict_policy(ContentDialogResult::None), None);
    }
}
