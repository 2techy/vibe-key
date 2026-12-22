//! Native Reactor window bootstrap for the presentation shell.

use reactor::{App, WindowPolicy};

use crate::{hooks::SettingsWindow, shell, state::SettingsWindowState, styles::metrics};

/// Creates the fixed Settings window and mounts the shell once.
pub(crate) fn run_main_window(state: SettingsWindowState) -> windows::core::Result<()> {
    let policy = WindowPolicy::new()
        .title(shell::WINDOW_TITLE)
        .client_size(metrics::APP_WINDOW_WIDTH, metrics::APP_WINDOW_HEIGHT);
    App::run_component_with_policy::<SettingsWindow>(
        (state.settings, state.legacy_install_detected),
        policy,
    )
}
