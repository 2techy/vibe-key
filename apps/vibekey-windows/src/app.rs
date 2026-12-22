//! Composition root for selecting and starting one Windows process role.

use std::process::ExitCode;

use crate::command::{AppCommand, AppMode};

pub(crate) fn run<I, S>(args: I) -> ExitCode
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let metadata = vibekey_windows_runtime::ApplicationMetadata::new(env!("CARGO_PKG_VERSION"));
    if !vibekey_windows_runtime::initialize_application(metadata) {
        return ExitCode::FAILURE;
    }
    let command = AppCommand::parse(args);
    crate::distribution::initialize(command.mode, command.updated);

    match command.mode {
        AppMode::Normal => crate::launcher::run(command.check_update),
        AppMode::Runtime => crate::resident::run(),
        AppMode::Settings => crate::settings_window::run(command.check_update),
    }
}
