use vibekey_settings::ShortcutModifiers;
use windows::Win32::{
    UI::Input::KeyboardAndMouse::GetAsyncKeyState, UI::Input::KeyboardAndMouse::GetKeyState,
    UI::Input::KeyboardAndMouse::VK_CAPITAL, UI::Input::KeyboardAndMouse::VK_CONTROL,
    UI::Input::KeyboardAndMouse::VK_LCONTROL, UI::Input::KeyboardAndMouse::VK_LMENU,
    UI::Input::KeyboardAndMouse::VK_LSHIFT, UI::Input::KeyboardAndMouse::VK_LWIN,
    UI::Input::KeyboardAndMouse::VK_MENU, UI::Input::KeyboardAndMouse::VK_RCONTROL,
    UI::Input::KeyboardAndMouse::VK_RMENU, UI::Input::KeyboardAndMouse::VK_RSHIFT,
    UI::Input::KeyboardAndMouse::VK_RWIN, UI::Input::KeyboardAndMouse::VK_SHIFT,
};

/// Direction of a physical Windows key transition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeyTransition {
    Down,
    Up,
}

/// Immutable event shared by hotkey matching and normal-typing classification.
///
/// The runtime creates this only after VibeKey's own injected input has been
/// filtered out. User input forwarded by remote-control tools remains eligible.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct KeyEvent {
    pub(crate) vk_code: u32,
    pub(crate) transition: KeyTransition,
}

impl KeyEvent {
    pub(crate) const fn new(vk_code: u32, transition: KeyTransition) -> Self {
        Self {
            vk_code,
            transition,
        }
    }
}

/// Compact modifier state with independent generic, left, and right key bits.
///
/// Side-specific bits ensure releasing one Shift/Ctrl/Alt key cannot clear the
/// state of its counterpart while both are held.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ModifierFlags(u16);

impl ModifierFlags {
    pub(crate) const SHIFT: Self = Self(1 << 0);
    pub(crate) const LSHIFT: Self = Self(1 << 1);
    pub(crate) const RSHIFT: Self = Self(1 << 2);
    pub(crate) const CONTROL: Self = Self(1 << 3);
    pub(crate) const LCONTROL: Self = Self(1 << 4);
    pub(crate) const RCONTROL: Self = Self(1 << 5);
    pub(crate) const ALT: Self = Self(1 << 6);
    pub(crate) const LALT: Self = Self(1 << 7);
    pub(crate) const RALT: Self = Self(1 << 8);
    pub(crate) const LWIN: Self = Self(1 << 9);
    pub(crate) const RWIN: Self = Self(1 << 10);

    pub(crate) const SHIFT_MASK: Self = Self(Self::SHIFT.0 | Self::LSHIFT.0 | Self::RSHIFT.0);
    pub(crate) const CONTROL_MASK: Self =
        Self(Self::CONTROL.0 | Self::LCONTROL.0 | Self::RCONTROL.0);
    pub(crate) const ALT_MASK: Self = Self(Self::ALT.0 | Self::LALT.0 | Self::RALT.0);
    pub(crate) const WINDOWS_MASK: Self = Self(Self::LWIN.0 | Self::RWIN.0);
    pub(crate) const COMMAND_MASK: Self =
        Self(Self::CONTROL_MASK.0 | Self::ALT_MASK.0 | Self::WINDOWS_MASK.0);

    pub(crate) const fn empty() -> Self {
        Self(0)
    }

    pub(crate) const fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    pub(crate) fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    pub(crate) fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }
}

/// Semantic modifier queries shared by keyboard translation and hotkey matching.
pub(crate) trait ModifierState {
    fn modifiers(&self) -> ModifierFlags;

    fn control_down(&self) -> bool {
        self.modifiers().intersects(ModifierFlags::CONTROL_MASK)
    }

    fn alt_down(&self) -> bool {
        self.modifiers().intersects(ModifierFlags::ALT_MASK)
    }

    fn shift_down(&self) -> bool {
        self.modifiers().intersects(ModifierFlags::SHIFT_MASK)
    }

    fn windows_down(&self) -> bool {
        self.modifiers().intersects(ModifierFlags::WINDOWS_MASK)
    }

    fn matches_exact(&self, required: ShortcutModifiers) -> bool {
        self.control_down() == required.control
            && self.alt_down() == required.alt
            && self.shift_down() == required.shift
            && self.windows_down() == required.windows
    }

    fn matches_prefix(&self, required: ShortcutModifiers) -> bool {
        (!self.control_down() || required.control)
            && (!self.alt_down() || required.alt)
            && (!self.shift_down() || required.shift)
            && (!self.windows_down() || required.windows)
    }
}

impl ModifierState for ModifierFlags {
    fn modifiers(&self) -> ModifierFlags {
        *self
    }
}

/// Physical keyboard state owned by the Windows input adapter.
///
/// This type tracks only facts reported by key events. It does not decide
/// whether an event is normal typing or a configured hotkey.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct KeyboardState {
    modifiers: ModifierFlags,
    caps_lock: bool,
    // Prevents Caps Lock auto-repeat from toggling the logical state repeatedly.
    caps_key_down: bool,
}

impl KeyboardState {
    pub(crate) const fn new(caps_lock: bool) -> Self {
        Self {
            modifiers: ModifierFlags::empty(),
            caps_lock,
            caps_key_down: false,
        }
    }

    /// Samples Windows state only when the hook may have missed an event.
    /// In the keyboard callback this precedes the current event's async state
    /// update, so the caller must still observe the current transition.
    pub(crate) fn snapshot() -> Self {
        let caps_lock = unsafe { GetKeyState(i32::from(VK_CAPITAL.0)) } & 1 != 0;
        let mut state = Self::new(caps_lock);
        for key in [
            VK_LSHIFT,
            VK_RSHIFT,
            VK_LCONTROL,
            VK_RCONTROL,
            VK_LMENU,
            VK_RMENU,
            VK_LWIN,
            VK_RWIN,
        ] {
            if unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0 {
                state.observe(KeyEvent::new(u32::from(key.0), KeyTransition::Down));
            }
        }
        state.caps_key_down = unsafe { GetAsyncKeyState(i32::from(VK_CAPITAL.0)) } < 0;
        state
    }

    /// Applies a user-input event exactly once before any event consumer runs.
    ///
    /// Hotkey matching and typing classification must both read the resulting
    /// state; neither consumer is allowed to mutate it independently.
    pub(crate) fn observe(&mut self, event: KeyEvent) {
        if let Some(modifier) = modifier_bit(event.vk_code) {
            match event.transition {
                KeyTransition::Down => self.modifiers.insert(modifier),
                KeyTransition::Up => self.modifiers.remove(modifier),
            }
            return;
        }

        if event.vk_code == u32::from(VK_CAPITAL.0) {
            match event.transition {
                KeyTransition::Down if !self.caps_key_down => {
                    self.caps_key_down = true;
                    self.caps_lock = !self.caps_lock;
                }
                KeyTransition::Up => self.caps_key_down = false,
                KeyTransition::Down => {}
            }
        }
    }

    pub(super) const fn caps_lock(&self) -> bool {
        self.caps_lock
    }

    pub(super) fn has_command_modifier(&self) -> bool {
        self.modifiers.intersects(ModifierFlags::COMMAND_MASK)
    }
}

impl ModifierState for KeyboardState {
    fn modifiers(&self) -> ModifierFlags {
        self.modifiers
    }
}

/// Maps generic and side-specific Windows virtual keys to their state bit.
fn modifier_bit(vk: u32) -> Option<ModifierFlags> {
    match windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY(u16::try_from(vk).ok()?) {
        VK_SHIFT => Some(ModifierFlags::SHIFT),
        VK_LSHIFT => Some(ModifierFlags::LSHIFT),
        VK_RSHIFT => Some(ModifierFlags::RSHIFT),
        VK_CONTROL => Some(ModifierFlags::CONTROL),
        VK_LCONTROL => Some(ModifierFlags::LCONTROL),
        VK_RCONTROL => Some(ModifierFlags::RCONTROL),
        VK_MENU => Some(ModifierFlags::ALT),
        VK_LMENU => Some(ModifierFlags::LALT),
        VK_RMENU => Some(ModifierFlags::RALT),
        VK_LWIN => Some(ModifierFlags::LWIN),
        VK_RWIN => Some(ModifierFlags::RWIN),
        _ => None,
    }
}

pub(crate) fn is_modifier_key(vk: u32) -> bool {
    modifier_bit(vk).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cases_observes_left_and_right_modifiers_independently_and_caps_lock_toggles_once_per_press()
    {
        observes_left_and_right_modifiers_independently();
        caps_lock_toggles_once_per_press();
    }

    fn observes_left_and_right_modifiers_independently() {
        let mut state = KeyboardState::new(false);
        state.observe(KeyEvent::new(u32::from(VK_LSHIFT.0), KeyTransition::Down));
        state.observe(KeyEvent::new(u32::from(VK_RSHIFT.0), KeyTransition::Down));
        state.observe(KeyEvent::new(u32::from(VK_LSHIFT.0), KeyTransition::Up));

        assert!(state.shift_down());

        state.observe(KeyEvent::new(u32::from(VK_RSHIFT.0), KeyTransition::Up));
        assert!(!state.shift_down());
    }

    fn caps_lock_toggles_once_per_press() {
        let mut state = KeyboardState::new(false);
        let down = KeyEvent::new(u32::from(VK_CAPITAL.0), KeyTransition::Down);
        let up = KeyEvent::new(u32::from(VK_CAPITAL.0), KeyTransition::Up);

        state.observe(down);
        state.observe(down);
        assert!(state.caps_lock());

        state.observe(up);
        state.observe(down);
        assert!(!state.caps_lock());
    }
}
