use std::{error::Error, fmt};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeError {
    AlreadyRunning,
    HookInstall(&'static str),
    MessageLoop,
    SettingsWorker,
    UnsupportedInputMethod,
    InvalidTextExpansion,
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
