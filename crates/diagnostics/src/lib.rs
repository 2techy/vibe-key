//! Privacy-safe local diagnostics recording and report packaging.
//!
//! Callers can only submit typed operational events. User input, composed text,
//! clipboard data, window titles, and executable paths are absent from the
//! public event contract by design.
#![warn(missing_docs)]

mod error;
mod event;
mod recorder;
#[cfg(feature = "report")]
mod report;
mod retention;

pub use error::DiagnosticsError;
pub use event::{
    CompatibilityContext, ContextResetReason, DIAGNOSTIC_SCHEMA_VERSION, DiagnosticDomain,
    DiagnosticEnvironment, DiagnosticEvent, DiagnosticInputMethod, DiagnosticInputMode,
    DiagnosticOperation, DiagnosticOutputProfile, DiagnosticReason, DiagnosticRecord,
    DiagnosticState, DiagnosticTarget, ProcessArchitecture, ProcessRole, ReportManifest,
};
pub use recorder::DiagnosticsRecorder;
#[cfg(feature = "report")]
pub use report::create_report;
pub use retention::{MAX_TOTAL_BYTES, RETENTION, clear, directory_size, prune};
