use std::{
    ffi::{OsStr, OsString},
    path::Path,
    process::{Command, Output},
};

use crate::error::{Error, Result};

pub(crate) struct CommandSpec {
    program: OsString,
    args: Vec<OsString>,
}

impl CommandSpec {
    pub(crate) fn cargo(subcommand: &str) -> Self {
        Self::new("cargo").arg(subcommand)
    }

    pub(crate) fn new(program: impl Into<OsString>) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
        }
    }

    pub(crate) fn args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.args
            .extend(args.into_iter().map(|arg| arg.as_ref().to_owned()));
        self
    }

    pub(crate) fn arg(self, arg: impl AsRef<OsStr>) -> Self {
        self.args([arg])
    }

    pub(crate) fn run(&self, root: &Path) -> Result<()> {
        let status = self.command(root).status().map_err(|source| Error::Spawn {
            program: self.program.to_string_lossy().into_owned(),
            source,
        })?;
        if status.success() {
            Ok(())
        } else {
            Err(Error::Command {
                command: self.display(),
                status,
            })
        }
    }

    pub(crate) fn output(&self, root: &Path) -> Result<String> {
        let output = self.command(root).output().map_err(|source| Error::Spawn {
            program: self.program.to_string_lossy().into_owned(),
            source,
        })?;
        self.parse_output(output)
    }

    fn command(&self, root: &Path) -> Command {
        let mut command = Command::new(&self.program);
        command.current_dir(root).args(&self.args);
        command
    }

    fn parse_output(&self, output: Output) -> Result<String> {
        if !output.status.success() {
            return Err(Error::Command {
                command: self.display(),
                status: output.status,
            });
        }
        String::from_utf8(output.stdout).map_err(|_| Error::NonUtf8 {
            command: self.display(),
        })
    }

    pub(crate) fn display(&self) -> String {
        std::iter::once(&self.program)
            .chain(&self.args)
            .map(|value| value.to_string_lossy())
            .collect::<Vec<_>>()
            .join(" ")
    }
}
