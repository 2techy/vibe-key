#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(all(feature = "msix-distribution", feature = "standalone-distribution"))]
compile_error!("msix-distribution and standalone-distribution cannot be enabled together");

#[cfg(not(any(feature = "msix-distribution", feature = "standalone-distribution")))]
compile_error!("one distribution feature must be enabled");

mod app;
mod command;
mod distribution;
mod launcher;
mod resident;
mod settings_window;

fn main() -> std::process::ExitCode {
    app::run(std::env::args().skip(1))
}
