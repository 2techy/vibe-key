use std::sync::Mutex;

#[cfg(feature = "standalone-distribution")]
mod command;
#[cfg(feature = "msix-distribution")]
mod msix;
#[cfg(feature = "standalone-distribution")]
mod path;
#[cfg(feature = "standalone-distribution")]
mod standalone;

#[cfg(feature = "msix-distribution")]
pub use msix::*;
#[cfg(feature = "standalone-distribution")]
pub use standalone::*;

// Serialize registration changes so quick successive UI/runtime updates cannot
// race and leave Windows in a state older than the last completed operation.
pub(super) static STARTUP_OPERATION: Mutex<()> = Mutex::new(());

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartupState {
    Enabled,
    Disabled,
    DisabledByUser,
    DisabledByPolicy,
    Unknown,
}

impl StartupState {
    pub const fn is_enabled(self) -> bool {
        matches!(self, Self::Enabled)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartupChangeResult {
    Applied(StartupState),
    NeedsRepair,
}
