//! On-demand WinUI Settings application and its native Windows adapters.

#[cfg(all(feature = "msix-distribution", feature = "standalone-distribution"))]
compile_error!("msix-distribution and standalone-distribution cannot be enabled together");

#[cfg(not(any(feature = "msix-distribution", feature = "standalone-distribution")))]
compile_error!("one distribution feature must be enabled");

mod app;
#[cfg(target_os = "windows")]
mod effects;
#[cfg(target_os = "windows")]
mod settings_edit;
#[cfg(target_os = "windows")]
mod state;

#[cfg(target_os = "windows")]
mod assets;
#[cfg(target_os = "windows")]
mod components;
#[cfg(target_os = "windows")]
mod feedback;
#[cfg(target_os = "windows")]
mod native;
#[cfg(target_os = "windows")]
mod pages;
#[cfg(target_os = "windows")]
mod shell;
#[cfg(target_os = "windows")]
mod styles;
#[cfg(not(target_os = "windows"))]
mod unsupported;

pub use app::{request_existing_update_check, run_app};
#[cfg(target_os = "windows")]
mod hooks;
#[cfg(target_os = "windows")]
mod widgets;
