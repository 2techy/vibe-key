//! Diagnostic consent, local-data operations, report packaging, and feedback.

use crate::hooks::SetState;
use crate::widgets::{hstack, text_block, vstack};
use reactor::{Callback, Symbol, ToggleSwitch, View};
use vibekey_ipc::{CompatibilityHealth, CompatibilityInjectionState};
use vibekey_localization::LanguageKey;

use crate::components::detail_card::{DetailCardProps, detail_card};
use crate::components::row::{row, toggle_action};
use crate::components::section::{section_content, section_rows};
use crate::components::status_banner::{StatusBannerProps, StatusKind, status_banner};
use crate::state::DiagnosticsActionState;
use crate::styles::{brushes, metrics};

use super::super::PageContext;

pub(super) fn diagnostics_section(
    props: &PageContext,
    cx: &mut crate::hooks::RenderCx,
    set_feedback_open: SetState<bool>,
) -> View {
    let language = props.language;
    let (expanded, set_expanded) = cx.use_state(false);
    let card = diagnostic_card(props, expanded, set_expanded);
    let report = report_row(props);
    let feedback = feedback_row(props, set_feedback_open);
    let operations = operation_banner(props)
        .map(status_banner)
        .unwrap_or(crate::widgets::empty());
    let compatibility = compatibility_warning(props);
    section_content(
        language.text(LanguageKey::SupportDiagnosticsGroup),
        vstack((
            compatibility,
            card,
            operations,
            section_rows((report, feedback)),
        ))
        .spacing(metrics::INLINE_ACTION_GAP),
    )
}

fn compatibility_warning(props: &PageContext) -> View {
    compatibility_warning_props(props)
        .map(status_banner)
        .unwrap_or(crate::widgets::empty())
}

fn compatibility_warning_props(props: &PageContext) -> Option<StatusBannerProps> {
    let state = &props.compatibility_state;
    let severity = compatibility_warning_severity(state)?;
    let (title, message, kind) = match severity {
        CompatibilityWarning::Degraded => (
            LanguageKey::SupportCompatibilityDegradedTitle,
            LanguageKey::SupportCompatibilityDegradedMessage,
            StatusKind::Warning,
        ),
        CompatibilityWarning::Failed => (
            LanguageKey::SupportCompatibilityFailedTitle,
            LanguageKey::SupportCompatibilityFailedMessage,
            StatusKind::Error,
        ),
    };
    Some(StatusBannerProps {
        title: props.language.text(title).to_owned(),
        message: props.language.text(message).to_owned(),
        kind,
        closable: false,
    })
}

fn compatibility_warning_severity(
    state: &crate::state::CompatibilityViewState,
) -> Option<CompatibilityWarning> {
    if !state.checked {
        return None;
    }
    match (
        state.runtime_available,
        state.snapshot.health,
        state.snapshot.last_injection,
    ) {
        (false, _, _)
        | (_, CompatibilityHealth::Failed, _)
        | (_, _, CompatibilityInjectionState::Failed) => Some(CompatibilityWarning::Failed),
        (_, CompatibilityHealth::Degraded, _) | (_, _, CompatibilityInjectionState::Partial) => {
            Some(CompatibilityWarning::Degraded)
        }
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CompatibilityWarning {
    Degraded,
    Failed,
}

fn diagnostic_card(props: &PageContext, expanded: bool, set_expanded: SetState<bool>) -> View {
    let language = props.language;
    let enabled = props.settings.diagnostics.enabled;
    let update = props.update_settings.clone();
    let toggle = ToggleSwitch::new()
        .is_on(enabled)
        .on_toggled(move |value| {
            update.call(move |settings| {
                let mut next = settings.clone();
                next.diagnostics.enabled = value;
                next
            })
        })
        .automation_name(language.text(LanguageKey::SupportDiagnosticsAutomation));
    detail_card(DetailCardProps {
        key: "support-diagnostics-card",
        automation_name: language.text(LanguageKey::SupportDiagnosticsTitle),
        header: row(
            Some(crate::styles::FluentIcon::Diagnostic.into()),
            language.text(LanguageKey::SupportDiagnosticsTitle),
            language.text(LanguageKey::SupportDiagnosticsDescription),
            crate::widgets::empty(),
        ),
        header_toggle: Some(toggle_action(
            enabled,
            language.text(LanguageKey::CommonOn),
            language.text(LanguageKey::CommonOff),
            toggle,
        )),
        stretch_details: false,
        details: reactor::Border::new()
            .content(
                vstack((
                    text_block(language.text(LanguageKey::SupportDiagnosticsDetails)),
                    text_block(language.text(LanguageKey::SupportDiagnosticsRetention))
                        .foreground(brushes::SECONDARY_TEXT),
                    hstack((
                        crate::widgets::icon_button(
                            language.text(LanguageKey::SupportDiagnosticsOpenFolder),
                            Symbol::Folder,
                        )
                        .on_click(crate::effects::open_diagnostics_folder),
                        crate::widgets::icon_button(
                            language.text(LanguageKey::SupportDiagnosticsClear),
                            Symbol::Delete,
                        )
                        .on_click(crate::effects::clear_diagnostic_data),
                    ))
                    .spacing(metrics::INLINE_ACTION_GAP),
                ))
                .spacing(metrics::INLINE_ACTION_GAP),
            )
            .padding(metrics::SETTING_ROW_PADDING)
            .into(),
        expanded,
        on_expanding: Callback::new(move |value| set_expanded.call(value)),
    })
}

fn report_row(props: &PageContext) -> View {
    let language = props.language;
    row(
        Some(Symbol::Repair.into()),
        language.text(LanguageKey::SupportReportTitle),
        language.text(LanguageKey::SupportReportDescription),
        crate::widgets::icon_button(
            language.text(LanguageKey::SupportReportGenerate),
            Symbol::Save,
        )
        .min_width(metrics::SUPPORT_ACTION_MIN_WIDTH)
        .on_click(crate::effects::generate_diagnostic_report)
        .into(),
    )
}

fn feedback_row(props: &PageContext, set_feedback_open: SetState<bool>) -> View {
    let language = props.language;
    row(
        Some(crate::styles::FluentIcon::Feedback.into()),
        language.text(LanguageKey::NavFeedback),
        language.text(LanguageKey::FeedbackAboutDescription),
        crate::widgets::icon_button(language.text(LanguageKey::NavFeedback), Symbol::Message)
            .min_width(metrics::SUPPORT_ACTION_MIN_WIDTH)
            .on_click(move || set_feedback_open.call(true))
            .into(),
    )
}

fn operation_banner(props: &PageContext) -> Option<StatusBannerProps> {
    let language = props.language;
    let (title, message, kind) = match props.diagnostics_action_state {
        DiagnosticsActionState::Idle => return None,
        DiagnosticsActionState::ReportCreated => (
            LanguageKey::SupportReportCreatedTitle,
            LanguageKey::SupportReportCreatedMessage,
            StatusKind::Success,
        ),
        DiagnosticsActionState::ReportCreatedEmpty => (
            LanguageKey::SupportReportEmptyTitle,
            LanguageKey::SupportReportEmptyMessage,
            StatusKind::Warning,
        ),
        DiagnosticsActionState::DataCleared => (
            LanguageKey::SupportDataClearedTitle,
            LanguageKey::SupportDataClearedMessage,
            StatusKind::Success,
        ),
        DiagnosticsActionState::Error => (
            LanguageKey::SupportOperationErrorTitle,
            LanguageKey::SupportOperationErrorMessage,
            StatusKind::Error,
        ),
    };
    Some(StatusBannerProps {
        title: language.text(title).to_owned(),
        message: language.text(message).to_owned(),
        kind,
        closable: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::CompatibilityViewState;

    #[test]
    fn cases_compatibility_warning_stays_hidden_before_check_and_when_ready_and_compatibility_warning_surfaces_only_actionable_health()
     {
        compatibility_warning_stays_hidden_before_check_and_when_ready();
        compatibility_warning_surfaces_only_actionable_health();
    }

    fn compatibility_warning_stays_hidden_before_check_and_when_ready() {
        let mut state = CompatibilityViewState::default();
        assert_eq!(compatibility_warning_severity(&state), None);

        state.checked = true;
        state.runtime_available = true;
        state.snapshot.health = CompatibilityHealth::Ready;
        assert_eq!(compatibility_warning_severity(&state), None);
    }

    fn compatibility_warning_surfaces_only_actionable_health() {
        let mut state = CompatibilityViewState {
            checked: true,
            runtime_available: true,
            ..CompatibilityViewState::default()
        };
        state.snapshot.last_injection = CompatibilityInjectionState::Partial;
        assert_eq!(
            compatibility_warning_severity(&state),
            Some(CompatibilityWarning::Degraded)
        );

        state.runtime_available = false;
        assert_eq!(
            compatibility_warning_severity(&state),
            Some(CompatibilityWarning::Failed)
        );
    }
}
