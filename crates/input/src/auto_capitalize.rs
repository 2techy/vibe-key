use crate::BoundaryKind;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Idle,
    SawSentenceEnd,
    Pending,
    Applied,
}

impl Phase {
    fn after_boundary(self, boundary: BoundaryKind) -> Self {
        match boundary {
            BoundaryKind::Enter => Self::Pending,
            BoundaryKind::Space if self == Self::SawSentenceEnd => Self::Pending,
            BoundaryKind::Space | BoundaryKind::Tab if self == Self::Pending => Self::Pending,
            BoundaryKind::Punctuation(ch) if is_sentence_end(ch) => Self::SawSentenceEnd,
            BoundaryKind::Punctuation(ch) if is_neutral_delimiter(ch) => self,
            _ => Self::Idle,
        }
    }
}

// Remember only boundary states, never typed characters. Backspace beyond
// this short history conservatively drops the capitalization context.
#[derive(Default)]
pub(crate) struct AutoCapitalizeState {
    phase: Phase,
    history: [Phase; 16],
    depth: usize,
}

impl AutoCapitalizeState {
    pub(crate) fn transform_character(&mut self, character: char) -> char {
        match self.phase {
            Phase::Pending if character.is_ascii_alphabetic() => {
                self.phase = Phase::Applied;
                character.to_ascii_uppercase()
            }
            Phase::Pending | Phase::SawSentenceEnd => {
                self.reset();
                character
            }
            Phase::Applied | Phase::Idle => character,
        }
    }

    pub(crate) fn observe_literal(&mut self) {
        self.reset();
    }

    pub(crate) fn observe_backspace(&mut self, composition_is_empty: bool) {
        if !composition_is_empty {
            return;
        }
        if self.phase == Phase::Applied {
            self.phase = Phase::Pending;
        } else if self.depth > 0 {
            self.depth -= 1;
            self.phase = self.history[self.depth];
        } else {
            self.reset();
        }
    }

    pub(crate) fn observe_boundary(&mut self, boundary: BoundaryKind) {
        if self.phase == Phase::Applied {
            self.reset();
        }
        let next = self.phase.after_boundary(boundary);
        if next == Phase::Idle {
            self.reset();
            return;
        }
        if self.depth == self.history.len() {
            self.history.copy_within(1.., 0);
            self.depth -= 1;
        }
        self.history[self.depth] = self.phase;
        self.depth += 1;
        self.phase = next;
    }

    pub(crate) fn reset(&mut self) {
        self.depth = 0;
        self.phase = Phase::Idle;
    }
}

fn is_sentence_end(character: char) -> bool {
    matches!(character, '.' | '!' | '?')
}

fn is_neutral_delimiter(character: char) -> bool {
    matches!(character, '\'' | '"' | '(' | ')' | '[' | ']' | '{' | '}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deleting_past_retained_boundaries_discards_pending_capitalization() {
        let mut state = AutoCapitalizeState::default();
        state.observe_boundary(BoundaryKind::Enter);
        for _ in 0..32 {
            state.observe_boundary(BoundaryKind::Space);
        }
        for _ in 0..32 {
            state.observe_backspace(true);
        }
        assert_eq!(state.transform_character('b'), 'b');
    }

    #[test]
    fn cases_punctuation_requires_space_before_capitalizing_and_enter_and_neutral_delimiters_preserve_pending_capitalization()
     {
        punctuation_requires_space_before_capitalizing();
        enter_and_neutral_delimiters_preserve_pending_capitalization();
    }

    fn punctuation_requires_space_before_capitalizing() {
        let mut state = AutoCapitalizeState::default();
        state.observe_boundary(BoundaryKind::Punctuation('.'));
        assert_eq!(state.transform_character('b'), 'b');

        state.observe_boundary(BoundaryKind::Punctuation('.'));
        state.observe_boundary(BoundaryKind::Space);
        assert_eq!(state.transform_character('b'), 'B');
    }

    fn enter_and_neutral_delimiters_preserve_pending_capitalization() {
        let mut state = AutoCapitalizeState::default();
        state.observe_boundary(BoundaryKind::Enter);
        state.observe_boundary(BoundaryKind::Tab);
        state.observe_boundary(BoundaryKind::Punctuation('('));
        assert_eq!(state.transform_character('d'), 'D');
    }

    #[test]
    fn cases_deleting_the_applied_word_rearms_capitalization_and_number_and_non_sentence_punctuation_cancel_pending_state()
     {
        deleting_the_applied_word_rearms_capitalization();
        number_and_non_sentence_punctuation_cancel_pending_state();
    }

    fn deleting_the_applied_word_rearms_capitalization() {
        let mut state = AutoCapitalizeState::default();
        state.observe_boundary(BoundaryKind::Enter);
        assert_eq!(state.transform_character('b'), 'B');
        assert_eq!(state.transform_character('a'), 'a');
        state.observe_backspace(false);
        state.observe_backspace(true);
        assert_eq!(state.transform_character('c'), 'C');
    }

    fn number_and_non_sentence_punctuation_cancel_pending_state() {
        let mut state = AutoCapitalizeState::default();
        state.observe_boundary(BoundaryKind::Enter);
        assert_eq!(state.transform_character('5'), '5');
        assert_eq!(state.transform_character('b'), 'b');

        state.observe_boundary(BoundaryKind::Enter);
        state.observe_boundary(BoundaryKind::Punctuation(','));
        assert_eq!(state.transform_character('b'), 'b');
    }
}
