use std::{error::Error, fmt};

use vibekey_diagnostics::{
    DiagnosticDomain, DiagnosticEvent, DiagnosticOperation, DiagnosticState, DiagnosticTarget,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeError {
    AlreadyRunning,
    HookInstall(&'static str),
    MessageLoop,
    SettingsWorker,
    UnsupportedInputMethod,
    InvalidTextExpansion,
}

impl RuntimeError {
    pub(crate) fn diagnostic_event(self) -> Option<DiagnosticEvent> {
        match self {
            Self::HookInstall(hook) => Some(
                DiagnosticEvent::new(
                    DiagnosticDomain::Hook,
                    DiagnosticOperation::Install,
                    DiagnosticState::Failed,
                )
                .with_target(hook_target(hook)),
            ),
            Self::UnsupportedInputMethod => Some(DiagnosticEvent::new(
                DiagnosticDomain::Runtime,
                DiagnosticOperation::Initialize,
                DiagnosticState::Failed,
            )),
            Self::AlreadyRunning => None,
            _ => Some(DiagnosticEvent::new(
                DiagnosticDomain::Runtime,
                DiagnosticOperation::RunLoop,
                DiagnosticState::Failed,
            )),
        }
    }
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyRunning => {
                formatter.write_str("another VibeKey runtime is already running")
            }
            Self::HookInstall(name) => write!(formatter, "failed to install {name} hook"),
            Self::MessageLoop => formatter.write_str("Windows runtime message loop failed"),
            Self::SettingsWorker => {
                formatter.write_str("failed to start the runtime settings worker")
            }
            Self::UnsupportedInputMethod => {
                formatter.write_str("the selected input method is not supported by the runtime")
            }
            Self::InvalidTextExpansion => {
                formatter.write_str("the text expansion configuration is invalid")
            }
        }
    }
}

impl Error for RuntimeError {}

fn hook_target(value: &str) -> DiagnosticTarget {
    match value {
        "module" => DiagnosticTarget::Module,
        "keyboard" => DiagnosticTarget::Keyboard,
        "mouse" => DiagnosticTarget::Mouse,
        "foreground" => DiagnosticTarget::Foreground,
        "tray" => DiagnosticTarget::Tray,
        "console control" => DiagnosticTarget::ConsoleControl,
        _ => DiagnosticTarget::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cases_runtime_failures_keep_the_most_specific_safe_category_and_unknown_hook_names_do_not_leak_dynamic_values()
     {
        runtime_failures_keep_the_most_specific_safe_category();
        unknown_hook_names_do_not_leak_dynamic_values();
    }

    fn runtime_failures_keep_the_most_specific_safe_category() {
        assert_eq!(
            RuntimeError::HookInstall("keyboard").diagnostic_event(),
            Some(
                DiagnosticEvent::new(
                    DiagnosticDomain::Hook,
                    DiagnosticOperation::Install,
                    DiagnosticState::Failed,
                )
                .with_target(DiagnosticTarget::Keyboard),
            )
        );
        assert_eq!(
            RuntimeError::UnsupportedInputMethod.diagnostic_event(),
            Some(DiagnosticEvent::new(
                DiagnosticDomain::Runtime,
                DiagnosticOperation::Initialize,
                DiagnosticState::Failed,
            ))
        );
        assert_eq!(
            RuntimeError::MessageLoop.diagnostic_event(),
            Some(DiagnosticEvent::new(
                DiagnosticDomain::Runtime,
                DiagnosticOperation::RunLoop,
                DiagnosticState::Failed,
            ))
        );
        assert_eq!(RuntimeError::AlreadyRunning.diagnostic_event(), None);
    }

    fn unknown_hook_names_do_not_leak_dynamic_values() {
        assert_eq!(
            hook_target("third-party hook name"),
            DiagnosticTarget::Other
        );
    }
}
