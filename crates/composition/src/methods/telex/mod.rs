//! Telex method boundary.

use crate::{buffer::Letter, config::TonePlacement, output::OutputAction, unicode::Tone};

use super::common::{
    MethodComposer,
    command::MethodCommand,
    policy::{MethodRules, StandaloneShapePolicy},
};

pub(crate) struct TelexComposer {
    inner: MethodComposer<TelexRules>,
}

#[derive(Clone, Copy)]
pub(super) struct TelexRules {
    pub(super) allow_standalone_w: bool,
}

impl MethodRules for TelexRules {
    fn accepts(self, ch: char) -> bool {
        ch.is_ascii_alphabetic()
    }

    fn command(self, trigger: char) -> MethodCommand {
        match trigger {
            'a' | 'e' | 'o' => MethodCommand::Circumflex(trigger),
            'd' => MethodCommand::Stroke,
            'w' => MethodCommand::HornOrBreve,
            's' => MethodCommand::Tone(Tone::Acute),
            'f' => MethodCommand::Tone(Tone::Grave),
            'r' => MethodCommand::Tone(Tone::Hook),
            'x' => MethodCommand::Tone(Tone::Tilde),
            'j' => MethodCommand::Tone(Tone::Dot),
            'z' => MethodCommand::RemoveTone,
            _ => MethodCommand::Literal(trigger),
        }
    }

    fn standalone_policy(self) -> StandaloneShapePolicy {
        if self.allow_standalone_w {
            StandaloneShapePolicy::ConvertToUWithHorn
        } else {
            StandaloneShapePolicy::KeepLiteral
        }
    }

    fn is_modifier_boundary(self, _ch: char) -> bool {
        false
    }

    fn allows_incomplete_horn_pair(self) -> bool {
        false
    }

    fn should_promote_horn(self, initial: &[Letter]) -> bool {
        let matches = |expected: &[char]| {
            initial.len() == expected.len()
                && initial
                    .iter()
                    .zip(expected)
                    .all(|(letter, expected)| letter.base == *expected)
        };
        !matches(&['h'])
            && !matches(&['k', 'h'])
            && !matches(&['t', 'h'])
            && initial.first().is_none_or(|letter| letter.base != 'q')
    }
}

impl TelexComposer {
    pub(crate) fn new(allow_standalone_w: bool) -> Self {
        Self {
            inner: MethodComposer::new(TelexRules { allow_standalone_w }),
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
