//! Native runtime-shutdown failures used by standalone update installation.

#[cfg(feature = "standalone-distribution")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RuntimeShutdownError {
    RuntimeWindowNotFound,
    ProcessIdUnavailable,
    ProcessPathUnavailable,
    UnexpectedExecutable,
    OpenProcessFailed,
    TerminateFailed,
    ExitTimeout,
}
