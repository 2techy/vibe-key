//! Native recorder dialog presentation; capture lifecycle belongs to its controller.

use crate::hooks::SettingsUpdater;
use crate::widgets::{border, hstack, text_block, vstack};
use reactor::{
    Button, ContentDialog, ContentDialogResult, HorizontalAlignment, InfoBar, Symbol, ThemeBrush,
    Thickness, View,
};
use vibekey_localization::{LanguageConfig, LanguageKey};
use vibekey_settings::{AppSettings, ShortcutAction, ShortcutBinding};

use crate::components::row::{KeycapSize, display_binding, keycap_strip};
use crate::pages::{AppPage, shortcuts};
use crate::state::{ShortcutRecorderStatus, ShortcutRecorderViewState};
use crate::styles::metrics;

use super::{RecorderControls, ShortcutRecorder, can_save, shortcut_draft_status};

struct DialogDraft {
    state: ShortcutRecorderViewState,
    settings: AppSettings,
    language: LanguageConfig,
    controls: RecorderControls,
}

pub(super) fn render(
    recorder: ShortcutRecorder,
    settings: AppSettings,
    update_settings: SettingsUpdater,
    language: LanguageConfig,
) -> View {
    let is_open = recorder.state.is_some();
    // Keep the same native ContentDialog mounted even while closed.
    let draft = DialogDraft {
        state: recorder.state.unwrap_or(ShortcutRecorderViewState {
            action: ShortcutAction::SwitchLanguage,
            origin_page: AppPage::General,
            draft: ShortcutBinding::Disabled,
            status: ShortcutRecorderStatus::Recording,
        }),
        settings,
        language,
        controls: recorder.controls,
    };
    let action = language.text(shortcuts::action_label(draft.state.action));
    let title = language.format(LanguageKey::ShortcutsRecorderTitle, &[("action", action)]);

    crate::widgets::dialog(
        ContentDialog::new()
            .title(title)
            .content(draft.content())
            .primary_button_text(language.text(LanguageKey::CommonSave))
            .is_primary_button_enabled(can_save(draft.state.status))
            .close_button_text(language.text(LanguageKey::CommonCancel))
            .is_open(is_open)
            .on_closed(move |result| {
                draft.finish(result, &update_settings);
            }),
    )
}

impl DialogDraft {
    fn content(&self) -> View {
        vstack((
            text_block(
                self.language
                    .text(LanguageKey::ShortcutsRecorderDescription),
            )
            .text_wrapping(reactor::TextWrapping::Wrap),
            self.preview(),
            self.actions(),
            self.notice(),
        ))
        .spacing(metrics::SHORTCUT_DIALOG_SECTION_GAP)
        .width(metrics::SHORTCUT_DIALOG_CONTENT_WIDTH)
        .into()
    }

    fn preview(&self) -> View {
        border(keycap_strip(
            self.state.draft,
            self.language.text(LanguageKey::CommonDisabled),
            KeycapSize::Dialog,
        ))
        .background(ThemeBrush::SolidBackground)
        .corner_radius(metrics::CARD_RADIUS)
        .height(metrics::SHORTCUT_DIALOG_PREVIEW_HEIGHT)
        .padding(Thickness::uniform(metrics::SETTING_ROW_PADDING))
        .into()
    }

    fn actions(&self) -> View {
        hstack((
            self.draft_button(
                LanguageKey::CommonReset,
                Symbol::Refresh,
                shortcuts::default_binding(self.state.action),
            ),
            self.draft_button(
                LanguageKey::CommonClear,
                Symbol::Cancel,
                ShortcutBinding::Disabled,
            ),
        ))
        .spacing(metrics::SHORTCUT_DIALOG_ACTION_GAP)
        .horizontal_alignment(HorizontalAlignment::Center)
        .into()
    }

    fn draft_button(&self, label: LanguageKey, icon: Symbol, draft: ShortcutBinding) -> Button {
        let state = self.state;
        let settings = self.settings.clone();
        let controls = self.controls.clone();
        crate::widgets::icon_button(self.language.text(label), icon)
            .automation_name(self.language.text(label))
            .style(reactor::ButtonStyle::TextLink)
            .min_width(0.0)
            .height(metrics::SHORTCUT_DIALOG_ACTION_HEIGHT)
            .min_height(0.0)
            .padding(Thickness::uniform(metrics::SHORTCUT_DIALOG_ACTION_PADDING))
            .on_click(move || {
                let status = shortcut_draft_status(&settings, state.action, draft);
                controls.edit(ShortcutRecorderViewState {
                    draft,
                    status,
                    ..state
                });
            })
    }

    fn notice(&self) -> View {
        let message = match self.state.status {
            ShortcutRecorderStatus::Conflict { other_action } => {
                let binding = display_binding(self.state.draft, "");
                let other = self.language.text(shortcuts::action_label(other_action));
                self.language.format(
                    LanguageKey::ShortcutsRecorderConflict,
                    &[("binding", &binding), ("action", other)],
                )
            }
            ShortcutRecorderStatus::SystemConflict => {
                let binding = display_binding(self.state.draft, "");
                self.language.format(
                    LanguageKey::ShortcutsRecorderSystemConflict,
                    &[("binding", &binding)],
                )
            }
            ShortcutRecorderStatus::RuntimeUnavailable => self
                .language
                .text(LanguageKey::ShortcutsRecorderUnavailable)
                .to_owned(),
            ShortcutRecorderStatus::Recording | ShortcutRecorderStatus::Ready => {
                return crate::widgets::empty();
            }
        };
        InfoBar::new()
            .is_open(true)
            .title("")
            .message(message)
            .severity(reactor::InfoBarSeverity::Warning)
            .is_closable(false)
            .into()
    }

    fn finish(&self, result: ContentDialogResult, update_settings: &SettingsUpdater) {
        if result == ContentDialogResult::Primary
            && shortcuts::apply_recorded_binding(
                &self.settings,
                self.state.action,
                self.state.draft,
            )
            .is_ok()
        {
            let action = self.state.action;
            let binding = self.state.draft;
            update_settings.call(move |settings| shortcuts::set_binding(settings, action, binding));
        }
        self.controls.close();
    }
}
