use vibekey_input::{
    BoundaryKind, ContextInvalidation, Input, InputAdapter, InputEffect, InputEvent, InputOutcome,
};

/// An edit to the marked text owned by a managed composition adapter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompositionEffect {
    /// Open a new mark at the active insertion point with this text.
    Start(String),
    /// Replace the contents of the current mark.
    Update(String),
    /// Replace the contents of the current mark with final text and close it.
    Commit(String),
    /// Remove the current mark's text and close it while its range is valid.
    Cancel,
    /// Release ownership of any current mark without changing document text.
    /// If the adapter has no mark to release, this effect is a no-op.
    Abandon,
}

/// The ordered result of one managed composition operation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ManagedOutput {
    /// Apply these effects to the same text context in order.
    pub effects: Vec<CompositionEffect>,
    /// If this operation has an original event, forward it once after applying
    /// the effects. Explicit lifecycle operations have no event to forward.
    pub pass_through: bool,
}

/// Delivers typing outcomes as edits to a managed mark.
#[derive(Default)]
pub struct ManagedAdapter {
    mark: String,
    commit_before_input: bool,
}

impl InputAdapter for ManagedAdapter {
    type Output = ManagedOutput;

    fn apply(&mut self, outcome: InputOutcome<'_>) -> Self::Output {
        match outcome.event {
            InputEvent::Commit => self.commit(),
            InputEvent::Cancel => self.cancel(),
            InputEvent::Reconfigure => self.abandon(false),
            InputEvent::Input(Input::ContextInvalidated(_)) => self.abandon(true),
            InputEvent::RestoreRaw if outcome.effect == InputEffect::PassThrough => {
                // A restore with no edit has no deliverable output. A stale
                // mark stays visible until ordinary input or context loss.
                self.commit_before_input = !self.mark.is_empty() && !outcome.retains_text();
                ManagedOutput::default()
            }
            _ => self.map_effect(outcome),
        }
    }
}

impl ManagedAdapter {
    fn commit(&mut self) -> ManagedOutput {
        self.commit_before_input = false;
        let mut output = ManagedOutput::default();
        self.emit_mark(!self.mark.is_empty(), false, &mut output);
        output
    }

    fn cancel(&mut self) -> ManagedOutput {
        self.commit_before_input = false;
        let effects = if std::mem::take(&mut self.mark).is_empty() {
            Vec::new()
        } else {
            vec![CompositionEffect::Cancel]
        };
        ManagedOutput {
            effects,
            pass_through: false,
        }
    }

    fn map_effect(&mut self, mut outcome: InputOutcome<'_>) -> ManagedOutput {
        let mut output = ManagedOutput::default();
        if std::mem::take(&mut self.commit_before_input) {
            self.emit_mark(true, false, &mut output);
        }
        let had_mark = !self.mark.is_empty();
        let Some(handled) = self.apply_edit(&mut outcome, had_mark) else {
            return self.abandon(true);
        };
        if !self.finish_boundary(&outcome, had_mark, &mut output) {
            self.emit_mark(had_mark, outcome.retains_text(), &mut output);
            output.pass_through = !handled;
        }
        output
    }

    /// Reports whether the mark handled the input, or must be abandoned.
    fn apply_edit(&mut self, outcome: &mut InputOutcome<'_>, had_mark: bool) -> Option<bool> {
        match &outcome.effect {
            InputEffect::PassThrough => match outcome.event {
                InputEvent::Input(Input::Character(character)) | InputEvent::Literal(character)
                    if outcome.retains_text() =>
                {
                    self.mark.push(character);
                    Some(true)
                }
                InputEvent::Input(Input::Backspace) if had_mark => {
                    self.mark.pop();
                    Some(true)
                }
                _ => Some(false),
            },
            InputEffect::ReplaceSuffix {
                delete_utf16,
                insert,
            } => {
                let Some(start) = utf16_suffix_start(&self.mark, *delete_utf16) else {
                    outcome.request_invalidation(ContextInvalidation::PartialOutput);
                    return None;
                };
                self.mark.truncate(start);
                self.mark.push_str(insert);
                Some(true)
            }
            InputEffect::CommitText(text) => {
                self.mark.push_str(text);
                Some(true)
            }
            InputEffect::ResetPlatformComposition => None,
        }
    }

    /// Processes boundary input and reports whether it finished delivery.
    fn finish_boundary(
        &mut self,
        outcome: &InputOutcome<'_>,
        had_mark: bool,
        output: &mut ManagedOutput,
    ) -> bool {
        let InputEvent::Input(Input::Boundary(boundary)) = outcome.event else {
            return false;
        };
        let visible_token = outcome.visible_token();
        if let BoundaryKind::Punctuation(character) = boundary
            && !visible_token.is_empty()
        {
            // A one-character token means the punctuation starts a new mark.
            let continues_mark = visible_token.len() != character.len_utf8();
            if !continues_mark {
                self.emit_mark(had_mark, false, output);
            }
            self.mark.push(character);
            self.emit_mark(had_mark && continues_mark, true, output);
            return true;
        }
        self.emit_mark(had_mark, false, output);
        output.pass_through = true;
        true
    }

    fn emit_mark(&mut self, had_mark: bool, retain: bool, output: &mut ManagedOutput) {
        let effect = match (self.mark.is_empty(), had_mark, retain) {
            (true, false, _) => return,
            (true, true, _) => CompositionEffect::Cancel,
            (false, false, true) => CompositionEffect::Start(self.mark.clone()),
            (false, true, true) => CompositionEffect::Update(self.mark.clone()),
            (false, had_mark, false) => {
                let text = std::mem::take(&mut self.mark);
                if !had_mark {
                    output.effects.push(CompositionEffect::Start(text.clone()));
                }
                CompositionEffect::Commit(text)
            }
        };
        output.effects.push(effect);
    }

    fn abandon(&mut self, pass_through: bool) -> ManagedOutput {
        self.mark.clear();
        self.commit_before_input = false;
        ManagedOutput {
            effects: vec![CompositionEffect::Abandon],
            pass_through,
        }
    }
}

fn utf16_suffix_start(text: &str, mut units: usize) -> Option<usize> {
    if units == 0 {
        return Some(text.len());
    }
    for (index, character) in text.char_indices().rev() {
        units = units.checked_sub(character.len_utf16())?;
        if units == 0 {
            return Some(index);
        }
    }
    None
}

#[cfg(test)]
#[path = "managed/tests.rs"]
mod tests;
