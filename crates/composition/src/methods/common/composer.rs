use crate::{
    buffer::MAX_BUFFER_LEN,
    composition::{CompositionOutcome, CompositionSession},
    config::TonePlacement,
    edit,
    output::OutputAction,
};

use super::{policy::MethodRules, processor::CompositionProcessor};

pub(crate) struct MethodComposer<R: MethodRules> {
    session: CompositionSession,
    processor: CompositionProcessor<R>,
    rules: R,
    before_text: String,
    after_text: String,
}

impl<R: MethodRules> MethodComposer<R> {
    pub(crate) fn new(rules: R) -> Self {
        Self {
            session: CompositionSession::new(),
            processor: CompositionProcessor::new(rules),
            rules,
            before_text: String::with_capacity(MAX_BUFFER_LEN * 3),
            after_text: String::with_capacity(MAX_BUFFER_LEN * 3),
        }
    }

    pub(crate) fn clear(&mut self) {
        self.processor.clear();
        self.session.clear();
        self.before_text.clear();
        self.after_text.clear();
    }

    pub(crate) fn is_composing(&self) -> bool {
        !self.session.buffer().is_empty()
    }

    pub(crate) fn text(&self) -> String {
        self.session.buffer().render()
    }

    pub(crate) fn process_character(&mut self, ch: char, placement: TonePlacement) -> OutputAction {
        if !self.rules.accepts(ch) {
            self.clear();
            return OutputAction::PassThrough;
        }

        if !self.session.push(ch) {
            self.clear();
            return OutputAction::PassThrough;
        }

        let outcome = self.session.rebuild(&mut self.processor, placement);
        if outcome == CompositionOutcome::RestoreRaw {
            return self.finish_raw_restore();
        }

        self.session.buffer().render_into(&mut self.after_text);

        let kind = match outcome {
            CompositionOutcome::Restored => edit::EditKind::Restore,
            _ => edit::EditKind::Replace,
        };

        if self.rules.is_modifier_boundary(ch) {
            if outcome == CompositionOutcome::Restored {
                // A method may define a literal modifier as a boundary. Restore
                // its pre-transform text, emit the trigger, then drop context.
                self.after_text.push(ch);
                let action =
                    edit::build_character_action(&self.before_text, &self.after_text, ch, kind);
                self.clear();
                return action;
            }
            if outcome == CompositionOutcome::Literal {
                // An inapplicable boundary modifier belongs to the host
                // application, not the canonical letter buffer.
                self.clear();
                return OutputAction::PassThrough;
            }
        }

        let action = edit::build_character_action(&self.before_text, &self.after_text, ch, kind);
        std::mem::swap(&mut self.before_text, &mut self.after_text);
        action
    }

    pub(crate) fn backspace(&mut self, placement: TonePlacement) -> OutputAction {
        if self.session.is_empty() {
            return OutputAction::PassThrough;
        }

        let raw_edit = self.processor.backspace_edit(
            self.session.raw_inputs(),
            self.session.trace(),
            self.session.buffer(),
        );
        self.processor.invalidate();
        self.session.apply_raw_edit(raw_edit);
        if self.session.rebuild(&mut self.processor, placement) == CompositionOutcome::RestoreRaw {
            return self.finish_raw_restore();
        }
        self.session.buffer().render_into(&mut self.after_text);

        let action = edit::build_backspace_action(&self.before_text, &self.after_text);
        std::mem::swap(&mut self.before_text, &mut self.after_text);
        action
    }

    pub(crate) fn restore_raw(&mut self) -> OutputAction {
        if self.session.is_empty() {
            self.clear();
            return OutputAction::ClearBuffer;
        }

        self.finish_raw_restore()
    }

    fn finish_raw_restore(&mut self) -> OutputAction {
        self.after_text.clear();
        self.after_text
            .extend(self.session.raw_inputs().iter().copied());

        let action = if self.before_text == self.after_text {
            OutputAction::ClearBuffer
        } else {
            edit::minimal_edit(&self.before_text, &self.after_text, edit::EditKind::Restore)
        };
        self.clear();
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        input::EngineInput,
        methods::{telex::TelexRules, vni::VniRules},
    };

    #[test]
    fn incremental_composition_matches_full_replay() {
        for placement in [TonePlacement::Traditional, TonePlacement::Modern] {
            for allow_standalone_w in [true, false] {
                compare_replay(
                    TelexRules { allow_standalone_w },
                    placement,
                    &[
                        "uoww", "uwo", "huowng", "dduwocj", "asff", "huft", "aaz", "gias", "quas",
                    ],
                    b"aeedhiounwrsfjxzqbl",
                );
            }
            compare_replay(
                VniRules,
                placement,
                &[
                    "a1b", "hu2t", "hu1t", "d9u7o7c5", "uo77", "a122", "a10", "gia1", "qua1",
                ],
                b"adehiounqbl0123456789",
            );
        }
    }

    fn compare_replay<R: MethodRules>(
        rules: R,
        placement: TonePlacement,
        examples: &[&str],
        alphabet: &[u8],
    ) {
        let mut incremental = MethodComposer::new(rules);
        let mut full_replay = MethodComposer::new(rules);
        let mut inputs = Vec::new();
        for &keys in examples {
            inputs.extend(keys.chars().map(EngineInput::Character));
            inputs.extend([
                EngineInput::Backspace,
                EngineInput::Character('n'),
                EngineInput::RestoreRaw,
            ]);
        }
        inputs.extend(std::iter::repeat_n(
            EngineInput::Character('b'),
            MAX_BUFFER_LEN + 1,
        ));
        inputs.extend([EngineInput::Backspace, EngineInput::Reset]);
        let mut random = 0x92dd_b1a5_u32;
        for _ in 0..16_384 {
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let index = (random >> 16) as usize % (alphabet.len() + 5);
            let input = match index.checked_sub(alphabet.len()) {
                None => EngineInput::Character(char::from(alphabet[index])),
                Some(0 | 1) => EngineInput::Backspace,
                Some(2) => EngineInput::RestoreRaw,
                Some(3) => EngineInput::Reset,
                _ => EngineInput::Character(' '),
            };
            inputs.push(input);
        }

        for (index, input) in inputs.into_iter().enumerate() {
            full_replay.processor.invalidate();
            let actual = apply(&mut incremental, input, placement);
            let expected = apply(&mut full_replay, input, placement);
            assert_eq!(actual, expected, "step {index}: {input:?}");
            assert_eq!(
                incremental.text(),
                full_replay.text(),
                "step {index}: {input:?}"
            );
            assert_eq!(
                incremental.session.trace().steps,
                full_replay.session.trace().steps,
                "step {index}: {input:?}"
            );
        }
    }

    fn apply<R: MethodRules>(
        composer: &mut MethodComposer<R>,
        input: EngineInput,
        placement: TonePlacement,
    ) -> OutputAction {
        match input {
            EngineInput::Character(ch) => composer.process_character(ch, placement),
            EngineInput::Backspace => composer.backspace(placement),
            EngineInput::RestoreRaw => composer.restore_raw(),
            EngineInput::Reset => {
                composer.clear();
                OutputAction::ClearBuffer
            }
        }
    }
}
