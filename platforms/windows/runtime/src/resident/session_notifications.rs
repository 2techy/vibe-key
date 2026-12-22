//! Interactive-session notification registration and message classification.

use windows::Win32::{
    Foundation::HWND, System::RemoteDesktop::NOTIFY_FOR_THIS_SESSION,
    System::RemoteDesktop::WTSRegisterSessionNotification,
    System::RemoteDesktop::WTSUnRegisterSessionNotification,
    UI::WindowsAndMessaging::WM_WTSSESSION_CHANGE, UI::WindowsAndMessaging::WTS_SESSION_LOCK,
    UI::WindowsAndMessaging::WTS_SESSION_UNLOCK,
};

use crate::RuntimeError;

/// Session transition relevant to resident input state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SessionTransition {
    Lock,
    Unlock,
}

/// Maps native window messages without coupling the window procedure to recovery policy.
pub(super) const fn transition_for_message(
    message: u32,
    notification: usize,
) -> Option<SessionTransition> {
    if message != WM_WTSSESSION_CHANGE {
        return None;
    }
    match notification as u32 {
        WTS_SESSION_LOCK => Some(SessionTransition::Lock),
        WTS_SESSION_UNLOCK => Some(SessionTransition::Unlock),
        _ => None,
    }
}

/// Registration tied to the lifetime of the runtime's hidden tray window.
pub(super) struct SessionNotifications {
    hwnd: HWND,
}

impl SessionNotifications {
    pub(super) fn register(hwnd: HWND) -> Result<Self, RuntimeError> {
        // SAFETY: `hwnd` is a live top-level window owned by the runtime thread.
        if unsafe { WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) }.is_err() {
            return Err(RuntimeError::HookInstall("session notification"));
        }
        Ok(Self { hwnd })
    }
}

impl Drop for SessionNotifications {
    fn drop(&mut self) {
        // SAFETY: registration and unregistration use the same live window and thread.
        let _ = unsafe { WTSUnRegisterSessionNotification(self.hwnd) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_only_lock_and_unlock_session_notifications() {
        assert_eq!(
            transition_for_message(WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK as usize),
            Some(SessionTransition::Lock)
        );
        assert_eq!(
            transition_for_message(WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK as usize),
            Some(SessionTransition::Unlock)
        );
        assert_eq!(transition_for_message(0, WTS_SESSION_UNLOCK as usize), None);
        assert_eq!(transition_for_message(WM_WTSSESSION_CHANGE, 1), None);
    }
}
