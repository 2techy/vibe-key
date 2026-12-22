//! Presentation effects emitted by pages and the Settings shell.

pub(crate) use crate::native::diagnostics::{
    clear_diagnostic_data, generate_diagnostic_report, open_diagnostics_folder,
    refresh_compatibility, register_compatibility_updater, register_diagnostics_action_updater,
};
#[cfg(feature = "standalone-distribution")]
pub(crate) use crate::native::interop::{
    cancel_force_exit, force_exit_and_install, run_update_action,
};
pub(crate) use crate::native::interop::{
    cancel_startup_repair, check_updates, commit_text_expansion_import, confirm_startup_repair,
    open_url, polish_main_window, refresh_startup_state, register_page_navigator,
    register_settings_updater, register_startup_repair_updater, register_startup_state_updater,
    register_text_expansion_transfer_updater, register_update_state_updater,
    request_existing_update_check, request_startup_change, start_text_expansion_export,
    start_text_expansion_import, update_view_state,
};
pub(crate) use crate::native::settings_sync::queue_settings_edit;
pub(crate) use crate::native::shortcut_recorder::{
    cancel as cancel_shortcut_recording, probe_system_shortcut,
    register_result_updater as register_shortcut_result_updater, start as start_shortcut_recording,
};
pub(crate) use crate::native::system::format_local_timestamp;
