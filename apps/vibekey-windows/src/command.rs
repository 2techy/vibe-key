//! Command-line selection for the executable's launcher, runtime, and Settings roles.

/// Process role selected for this invocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AppMode {
    Normal,
    Runtime,
    Settings,
}

/// Parsed process role and one-shot launch signals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AppCommand {
    pub(crate) mode: AppMode,
    pub(crate) updated: bool,
    pub(crate) check_update: bool,
}

impl AppCommand {
    pub(crate) fn parse<I, S>(args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut runtime = false;
        let mut settings = false;
        let mut updated = false;
        let mut check_update = false;

        for arg in args {
            match arg.as_ref() {
                "--runtime" => runtime = true,
                "--settings" => settings = true,
                "--updated" => updated = true,
                "--check-update" => check_update = true,
                _ => {}
            }
        }

        let mode = if runtime {
            AppMode::Runtime
        } else if settings {
            AppMode::Settings
        } else {
            AppMode::Normal
        };

        Self {
            mode,
            updated,
            check_update,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cases_command_defaults_to_normal_and_command_detects_each_process_role() {
        command_defaults_to_normal();
        command_detects_each_process_role();
    }

    fn command_defaults_to_normal() {
        assert_eq!(
            AppCommand::parse([] as [&str; 0]),
            AppCommand {
                mode: AppMode::Normal,
                updated: false,
                check_update: false,
            }
        );
    }

    fn command_detects_each_process_role() {
        assert_eq!(AppCommand::parse(["--runtime"]).mode, AppMode::Runtime);
        assert_eq!(AppCommand::parse(["--settings"]).mode, AppMode::Settings);
    }

    #[test]
    fn cases_runtime_takes_precedence_over_settings_and_command_preserves_one_shot_signals() {
        runtime_takes_precedence_over_settings();
        command_preserves_one_shot_signals();
    }

    fn runtime_takes_precedence_over_settings() {
        assert_eq!(
            AppCommand::parse(["--settings", "--runtime"]).mode,
            AppMode::Runtime
        );
    }

    fn command_preserves_one_shot_signals() {
        let command = AppCommand::parse(["--settings", "--updated", "--check-update"]);

        assert_eq!(command.mode, AppMode::Settings);
        assert!(command.updated);
        assert!(command.check_update);
    }

    #[test]
    fn command_ignores_unknown_arguments() {
        assert_eq!(AppCommand::parse(["--unknown"]).mode, AppMode::Normal);
    }
}
