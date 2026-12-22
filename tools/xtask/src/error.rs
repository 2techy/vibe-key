use std::{io, path::PathBuf, process::ExitStatus};

pub(crate) type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub(crate) enum Error {
    #[error("failed to run {program}: {source}")]
    Spawn {
        program: String,
        #[source]
        source: io::Error,
    },
    #[error("command failed ({status}): {command}")]
    Command { command: String, status: ExitStatus },
    #[error("command produced non-UTF-8 output: {command}")]
    NonUtf8 { command: String },
    #[error("development environment is incomplete:\n{problems}")]
    Doctor { problems: String },
    #[error("architecture boundary violation: {message}")]
    Architecture { message: String },
    #[error("failed to read or write {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("invalid JSON in {path}: {source}")]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("release invariant violated: {0}")]
    Release(String),
    #[error("cannot prune Cargo target: {0}")]
    Prune(String),
}
