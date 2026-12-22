//! Shared constants for Windows runtime coordination.

use windows::core::{PCWSTR, w};

/// Window class name for the runtime tray window.
/// Used to detect if a runtime process is already active.
pub const RUNTIME_WINDOW_CLASS: PCWSTR = w!("VibeKeyRuntimeTrayWindow");

/// Named mutex for single-instance enforcement.
/// Prevents multiple runtime processes from running simultaneously.
pub const RUNTIME_MUTEX_NAME: &str = "Local\\VibeKeyTypingRuntime";

/// Microsoft Store package family name for MSIX distribution.
/// Used to identify MSIX runtime processes vs standalone.
#[cfg(feature = "msix-distribution")]
pub const MSIX_PACKAGE_FAMILY_NAME: &str = "2Techy.VibeKey_a7fp6zbsh6rnj";

/// Microsoft Store application ID for shell activation.
#[cfg(feature = "msix-distribution")]
pub const MSIX_APPLICATION_ID: &str = "VibeKey";
