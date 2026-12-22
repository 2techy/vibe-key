//! Typed failures from local diagnostic operations.

use thiserror::Error;

/// Errors returned by diagnostic storage and report operations.
#[derive(Debug, Error)]
pub enum DiagnosticsError {
    /// A local filesystem operation failed.
    #[error("diagnostic filesystem operation failed")]
    Io(#[from] std::io::Error),
    /// A report entry could not be serialized.
    #[error("diagnostic serialization failed")]
    Json(#[from] serde_json::Error),
    /// A UTC timestamp could not be formatted.
    #[error("diagnostic timestamp formatting failed")]
    Time(#[from] time::error::Format),
    #[cfg(feature = "report")]
    /// The ZIP archive could not be created.
    #[error("diagnostic archive creation failed")]
    Zip(#[from] zip::result::ZipError),
}
