use windows::ApplicationModel::{StartupTask, StartupTaskState};
use windows::core::HSTRING;

use super::{STARTUP_OPERATION, StartupChangeResult, StartupState};

const STARTUP_TASK_ID: &str = "VibeKeyStartup";

pub fn startup_state() -> windows::core::Result<StartupState> {
    let _operation = STARTUP_OPERATION
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let task = StartupTask::GetAsync(&HSTRING::from(STARTUP_TASK_ID))?.join()?;
    Ok(map_store_state(task.State()?))
}

pub fn request_startup_change(
    enabled: bool,
    _overwrite_foreign: bool,
) -> windows::core::Result<StartupChangeResult> {
    let _operation = STARTUP_OPERATION
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let task = StartupTask::GetAsync(&HSTRING::from(STARTUP_TASK_ID))?.join()?;
    let state = if enabled {
        map_store_state(task.RequestEnableAsync()?.join()?)
    } else {
        task.Disable()?;
        map_store_state(task.State()?)
    };
    Ok(StartupChangeResult::Applied(state))
}

const fn map_store_state(state: StartupTaskState) -> StartupState {
    match state {
        StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy => StartupState::Enabled,
        StartupTaskState::DisabledByUser => StartupState::DisabledByUser,
        StartupTaskState::DisabledByPolicy => StartupState::DisabledByPolicy,
        _ => StartupState::Disabled,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_startup_states_map_to_ui_states() {
        assert_eq!(
            map_store_state(StartupTaskState::Enabled),
            StartupState::Enabled
        );
        assert_eq!(
            map_store_state(StartupTaskState::EnabledByPolicy),
            StartupState::Enabled
        );
        assert_eq!(
            map_store_state(StartupTaskState::DisabledByUser),
            StartupState::DisabledByUser
        );
        assert_eq!(
            map_store_state(StartupTaskState::DisabledByPolicy),
            StartupState::DisabledByPolicy
        );
    }
}
