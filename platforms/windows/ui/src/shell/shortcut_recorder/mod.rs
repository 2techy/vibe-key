//! Shell-owned shortcut recording lifecycle and draft validation.
//!
//! Pages open this controller through a callback. Capture stays in the resident
//! runtime; only Save submits a settings reducer update.

mod dialog;

use crate::hooks::{RenderCx, SetState, SettingsUpdater};
use reactor::{Callback, View};
use vibekey_localization::LanguageConfig;
use vibekey_settings::{AppSettings, ShortcutAction, ShortcutBinding};
use vibekey_windows_runtime::{ShortcutRecordingResult, SystemShortcutAvailability};

use crate::pages::AppPage;
use crate::state::{ShortcutRecorderStatus, ShortcutRecorderViewState};

/// One render's recorder snapshot and its stable shell state setters.
pub(super) struct ShortcutRecorder {
    state: Option<ShortcutRecorderViewState>,
    controls: RecorderControls,
}

/// Updates the draft without persisting, or closes and cancels capture together.
#[derive(Clone)]
struct RecorderControls {
    set_state: SetState<Option<ShortcutRecorderViewState>>,
    set_result: SetState<Option<ShortcutRecordingResult>>,
}

impl RecorderControls {
    fn edit(&self, state: ShortcutRecorderViewState) {
        self.set_result.call(None);
        self.set_state.call(Some(state));
    }

    fn close(&self) {
        crate::effects::cancel_shortcut_recording();
        self.set_result.call(None);
        self.set_state.call(None);
    }
}

impl ShortcutRecorder {
    pub(super) fn mount(cx: &mut RenderCx, page: AppPage, settings: &AppSettings) -> Self {
        let (state, set_state) = cx.use_state(None::<ShortcutRecorderViewState>);
        let (result, set_result) = cx.use_state(None::<ShortcutRecordingResult>);
        crate::effects::register_shortcut_result_updater(set_result.clone());
        let recorder = Self {
            state,
            controls: RecorderControls {
                set_state,
                set_result,
            },
        };
        recorder.apply_result(cx, result, settings.clone());
        recorder.cancel_on_navigation(cx, page);
        recorder
    }

    pub(super) fn opener(&self, page: AppPage, settings: AppSettings) -> Callback<ShortcutAction> {
        let controls = self.controls.clone();
        Callback::new(move |action| {
            let status = if crate::effects::start_shortcut_recording() {
                ShortcutRecorderStatus::Recording
            } else {
                ShortcutRecorderStatus::RuntimeUnavailable
            };
            controls.edit(ShortcutRecorderViewState {
                action,
                origin_page: page,
                draft: settings.hotkeys.binding(action),
                status,
            });
        })
    }

    pub(super) fn dialog(
        self,
        settings: AppSettings,
        update_settings: SettingsUpdater,
        language: LanguageConfig,
    ) -> View {
        dialog::render(self, settings, update_settings, language)
    }

    fn apply_result(
        &self,
        cx: &mut RenderCx,
        result: Option<ShortcutRecordingResult>,
        settings: AppSettings,
    ) {
        let state = self.state;
        let controls = self.controls.clone();
        cx.use_effect(result, move || {
            let Some(result) = result else { return };
            controls.set_result.call(None);
            if let Some(state) = state {
                controls
                    .set_state
                    .call(recording_result_state(state, result, &settings));
            }
        });
    }

    fn cancel_on_navigation(&self, cx: &mut RenderCx, page: AppPage) {
        let state = self.state;
        let controls = self.controls.clone();
        cx.use_effect((page, state), move || {
            if state.is_some_and(|state| state.origin_page != page) {
                controls.close();
            }
        });
    }
}

fn recording_result_state(
    mut recorder: ShortcutRecorderViewState,
    result: ShortcutRecordingResult,
    settings: &AppSettings,
) -> Option<ShortcutRecorderViewState> {
    match result {
        ShortcutRecordingResult::Cancelled => None,
        ShortcutRecordingResult::Completed(binding) => {
            recorder.draft = binding;
            recorder.status = shortcut_draft_status(settings, recorder.action, binding);
            Some(recorder)
        }
    }
}

fn shortcut_draft_status(
    settings: &AppSettings,
    action: ShortcutAction,
    draft: ShortcutBinding,
) -> ShortcutRecorderStatus {
    match crate::pages::shortcuts::apply_recorded_binding(settings, action, draft) {
        Ok(_) => system_shortcut_status(crate::effects::probe_system_shortcut(draft)),
        Err(conflict) => ShortcutRecorderStatus::Conflict {
            other_action: crate::pages::shortcuts::other_action(conflict, action),
        },
    }
}

fn system_shortcut_status(
    result: Result<SystemShortcutAvailability, vibekey_windows_runtime::SystemShortcutProbeError>,
) -> ShortcutRecorderStatus {
    match result {
        Ok(SystemShortcutAvailability::Occupied) => ShortcutRecorderStatus::SystemConflict,
        Ok(SystemShortcutAvailability::Available | SystemShortcutAvailability::Unsupported)
        | Err(_) => ShortcutRecorderStatus::Ready,
    }
}

fn can_save(status: ShortcutRecorderStatus) -> bool {
    matches!(
        status,
        ShortcutRecorderStatus::Ready | ShortcutRecorderStatus::SystemConflict
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_combos_replace_ready_and_conflicting_drafts_until_cancelled() {
        let settings = AppSettings::default();
        for draft in [
            settings.hotkeys.restore_raw,
            vibekey_settings::ShortcutBinding::Disabled,
        ] {
            let mut recorder = ShortcutRecorderViewState {
                action: ShortcutAction::RestoreRaw,
                origin_page: AppPage::Input,
                draft,
                status: ShortcutRecorderStatus::Ready,
            };
            for binding in [
                settings.hotkeys.switch_language,
                vibekey_settings::ShortcutBinding::parse("F9").unwrap(),
            ] {
                recorder = recording_result_state(
                    recorder,
                    ShortcutRecordingResult::Completed(binding),
                    &settings,
                )
                .unwrap();
                assert_eq!(recorder.draft, binding);
                assert_eq!(
                    recorder.status,
                    shortcut_draft_status(&settings, recorder.action, binding)
                );
            }
            assert_eq!(
                recording_result_state(recorder, ShortcutRecordingResult::Cancelled, &settings),
                None
            );
        }
    }

    #[test]
    fn system_conflicts_warn_while_unchecked_and_failed_probes_remain_ready() {
        assert_eq!(
            system_shortcut_status(Ok(SystemShortcutAvailability::Occupied)),
            ShortcutRecorderStatus::SystemConflict
        );
        for result in [
            Ok(SystemShortcutAvailability::Available),
            Ok(SystemShortcutAvailability::Unsupported),
            Err(vibekey_windows_runtime::SystemShortcutProbeError::Register(
                5,
            )),
        ] {
            assert_eq!(
                system_shortcut_status(result),
                ShortcutRecorderStatus::Ready
            );
        }
        assert!(can_save(ShortcutRecorderStatus::SystemConflict));
        assert!(can_save(ShortcutRecorderStatus::Ready));
        assert!(!can_save(ShortcutRecorderStatus::Conflict {
            other_action: ShortcutAction::OpenSettings,
        }));
    }

    #[test]
    fn in_app_conflict_takes_precedence_over_system_probe() {
        let settings = AppSettings::default();
        assert_eq!(
            shortcut_draft_status(
                &settings,
                ShortcutAction::RestoreRaw,
                settings.hotkeys.open_settings,
            ),
            ShortcutRecorderStatus::Conflict {
                other_action: ShortcutAction::OpenSettings,
            }
        );
    }

    #[test]
    fn reset_and_clear_drafts_remain_ready_when_their_bindings_are_not_probeable() {
        let settings = AppSettings::default();
        for draft in [
            settings.hotkeys.restore_raw,
            vibekey_settings::ShortcutBinding::Disabled,
        ] {
            assert_eq!(
                shortcut_draft_status(&settings, ShortcutAction::RestoreRaw, draft),
                ShortcutRecorderStatus::Ready
            );
        }
    }
}
