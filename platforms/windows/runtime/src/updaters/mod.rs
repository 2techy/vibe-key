mod check;
#[cfg(feature = "msix-distribution")]
mod msix;
#[cfg(feature = "standalone-distribution")]
mod standalone;

pub use check::{CheckReport, CheckStatus, CheckTrigger, UpdateState};
#[cfg(feature = "msix-distribution")]
pub(crate) use msix::{auto_check, open_updates};
#[cfg(feature = "msix-distribution")]
pub use msix::{cached_state, check_updates, legacy_install_detected, run_msix_migration};
#[cfg(feature = "standalone-distribution")]
pub use standalone::{
    UpdateError, UpdateInfo, cached_state, check_updates, cleanup_update_cache, download_update,
    verified_update, verify_installer_file,
};
#[cfg(feature = "standalone-distribution")]
pub(crate) use standalone::{auto_check, open_updates};
