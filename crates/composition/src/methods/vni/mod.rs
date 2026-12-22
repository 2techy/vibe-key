//! VNI method boundary.

use crate::{buffer::Letter, config::TonePlacement, output::OutputAction, unicode::Tone};

use super::common::{
    MethodComposer,
    command::MethodCommand,
    policy::{MethodRules, StandaloneShapePolicy},
};

pub(crate) struct VniComposer {
    inner: MethodComposer<VniRules>,
}

#[derive(Clone, Copy)]
pub(super) struct VniRules;

impl MethodRules for VniRules {
    fn accepts(self, ch: char) -> bool {
        ch.is_ascii_alphabetic() || ch.is_ascii_digit()
    }

    fn command(self, trigger: char) -> MethodCommand {
        match trigger {
            '1' => MethodCommand::Tone(Tone::Acute),
            '2' => MethodCommand::Tone(Tone::Grave),
            '3' => MethodCommand::Tone(Tone::Hook),
            '4' => MethodCommand::Tone(Tone::Tilde),
            '5' => MethodCommand::Tone(Tone::Dot),
            '6' => MethodCommand::CircumflexAny,
            '7' => MethodCommand::HornCluster,
            '8' => MethodCommand::Breve,
            '9' => MethodCommand::Stroke,
            '0' => MethodCommand::RemoveTone,
            _ => MethodCommand::Literal(trigger),
        }
    }

    fn standalone_policy(self) -> StandaloneShapePolicy {
        StandaloneShapePolicy::KeepLiteral
    }

    fn is_modifier_boundary(self, ch: char) -> bool {
        ch.is_ascii_digit()
    }

    fn allows_incomplete_horn_pair(self) -> bool {
        true
    }

    fn should_promote_horn(self, _initial: &[Letter]) -> bool {
        false
    }
}

impl VniComposer {
    pub(crate) fn new() -> Self {
        Self {
            inner: MethodComposer::new(VniRules),
        }
    }

    pub(crate) fn clear(&mut self) {
        self.inner.clear();
    }

    pub(crate) fn is_composing(&self) -> bool {
        self.inner.is_composing()
    }

    pub(crate) fn text(&self) -> String {
        self.inner.text()
    }

    pub(crate) fn process_character(&mut self, ch: char, placement: TonePlacement) -> OutputAction {
        self.inner.process_character(ch, placement)
    }

    pub(crate) fn backspace(&mut self, placement: TonePlacement) -> OutputAction {
        self.inner.backspace(placement)
    }

    pub(crate) fn restore_raw(&mut self) -> OutputAction {
        self.inner.restore_raw()
    }
}
