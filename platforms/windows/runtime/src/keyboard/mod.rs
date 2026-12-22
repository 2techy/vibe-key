mod state;
mod translation;

pub(crate) use state::{KeyEvent, KeyTransition, KeyboardState, ModifierState, is_modifier_key};
pub(crate) use translation::TypingAction;

#[cfg(test)]
pub(crate) use state::ModifierFlags;
