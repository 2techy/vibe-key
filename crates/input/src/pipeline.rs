use vibekey_composition::EngineError;
use vibekey_settings::LanguageMode;

use crate::adapter::InputAdapter;
use crate::typing_state::TypingState;
use crate::{ContextInvalidation, Input, InputConfig, InputEffect};

/// The logical operation that produced an adapter outcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputEvent {
    Input(Input),
    /// An input character that must bypass composition.
    Literal(char),
    RestoreRaw,
    Reconfigure,
    Commit,
    Cancel,
}

/// One operation's edit intent and a view of typing state after processing.
pub struct InputOutcome<'a> {
    pub event: InputEvent,
    pub effect: InputEffect,
    state: &'a TypingState,
    invalidation: &'a mut Option<ContextInvalidation>,
}

impl InputOutcome<'_> {
    /// Whether active composition contains visible letters.
    pub fn is_composing(&self) -> bool {
        self.state.is_composing()
    }

    /// The bounded visible token tracked by expansion.
    pub fn visible_token(&self) -> &str {
        self.state.visible_token()
    }

    /// Whether composition or expansion may still edit the active text.
    pub fn retains_text(&self) -> bool {
        let config = self.state.config();
        self.is_composing()
            || (config.expansion_enabled
                && !config.expansion_table.is_empty()
                && !self.visible_token().is_empty())
    }

    /// Clear the typing context after a synchronous delivery failure.
    ///
    /// The adapter must release any output state it owns before returning.
    /// The pipeline clears its typing state without calling the adapter again.
    pub fn request_invalidation(&mut self, reason: ContextInvalidation) {
        *self.invalidation = Some(reason);
    }
}

/// Owns one typing state and delivers each operation once to its adapter.
pub struct InputPipeline<A: InputAdapter> {
    state: TypingState,
    adapter: A,
}

impl<A: InputAdapter + Default> InputPipeline<A> {
    pub fn new(config: InputConfig) -> Result<Self, EngineError> {
        Self::with_adapter(config, A::default())
    }
}

impl<A: InputAdapter> InputPipeline<A> {
    pub fn with_adapter(config: InputConfig, adapter: A) -> Result<Self, EngineError> {
        Ok(Self {
            state: TypingState::new(config)?,
            adapter,
        })
    }

    pub fn adapter(&self) -> &A {
        &self.adapter
    }

    /// Accesses adapter-specific context such as the current delivery target.
    ///
    /// If a change makes the active text context uncertain, invalidate the
    /// pipeline before accepting more input.
    pub fn adapter_mut(&mut self) -> &mut A {
        &mut self.adapter
    }

    pub fn config(&self) -> &InputConfig {
        self.state.config()
    }

    pub fn language_mode(&self) -> LanguageMode {
        self.state.language_mode()
    }

    pub fn composing_text(&self) -> String {
        self.state.composing_text()
    }

    pub fn visible_token(&self) -> &str {
        self.state.visible_token()
    }

    /// Replaces the complete active configuration and clears transient state.
    pub fn reconfigure(&mut self, config: InputConfig) -> Result<A::Output, EngineError> {
        self.state.apply_config(config)?;
        Ok(self.reset(InputEvent::Reconfigure))
    }

    /// Updates the logical input mode and clears transient state.
    pub fn set_language_mode(&mut self, language_mode: LanguageMode) -> A::Output {
        self.state.set_language_mode(language_mode);
        self.invalidate(ContextInvalidation::InputMode)
    }

    /// Processes one logical input after native translation and filtering.
    pub fn process(&mut self, input: Input) -> A::Output {
        let effect = self.state.process(input);
        self.apply(InputEvent::Input(input), effect)
    }

    /// Observes a character that must remain literal on the current platform.
    ///
    /// Windows uses this for numpad digits so VNI accepts only eligible
    /// main-row digits while expansion still observes the visible character.
    pub fn observe_literal(&mut self, character: char) -> A::Output {
        let effect = self.state.observe_literal(character);
        self.apply(InputEvent::Literal(character), effect)
    }

    /// Restores the raw keys retained by the active Vietnamese composition.
    ///
    /// The adapter observes the operation even if there is no edit. In this
    /// case its output is discarded and the caller may handle the shortcut
    /// normally.
    pub fn try_restore_raw(&mut self) -> Option<A::Output> {
        let effect = self.state.restore_raw();
        let edited = !matches!(effect, InputEffect::PassThrough);
        let output = self.apply(InputEvent::RestoreRaw, effect);
        edited.then_some(output)
    }

    pub fn invalidate(&mut self, reason: ContextInvalidation) -> A::Output {
        self.process(Input::ContextInvalidated(reason))
    }

    /// Finalizes the current text and clears transient typing state.
    pub fn commit(&mut self) -> A::Output {
        self.reset(InputEvent::Commit)
    }

    /// Cancels the current mark, if the adapter owns one, and clears typing state.
    pub fn cancel(&mut self) -> A::Output {
        self.reset(InputEvent::Cancel)
    }

    fn reset(&mut self, event: InputEvent) -> A::Output {
        let effect = self.state.reset();
        self.apply(event, effect)
    }

    fn apply(&mut self, event: InputEvent, effect: InputEffect) -> A::Output {
        let mut invalidation = None;
        let output = self.adapter.apply(InputOutcome {
            event,
            effect,
            state: &self.state,
            invalidation: &mut invalidation,
        });
        if invalidation.is_some() {
            self.state.reset();
        }
        output
    }
}
