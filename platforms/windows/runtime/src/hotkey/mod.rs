mod chord;
mod conflict;
mod manager;
mod matcher;

pub(crate) use chord::HotkeyChord;
pub use conflict::{SystemShortcutAvailability, SystemShortcutProbeError, probe_system_shortcut};
pub(crate) use manager::{ExecutionPolicy, HotkeyAction, HotkeyManager, HotkeyObservation};
