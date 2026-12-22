use vibekey_composition::{Engine, EngineError, EngineInput, InputMethod, OutputAction};
use vibekey_expansion::{BoundaryResult, ExpansionSession};
use vibekey_settings::LanguageMode;

use crate::auto_capitalize::AutoCapitalizeState;
use crate::smart_restore::{SmartRestoreState, is_literal_marker};
use crate::{BoundaryKind, Input, InputConfig, InputEffect};

/// Platform-neutral typing state owned by the input pipeline.
pub(crate) struct TypingState {
    config: InputConfig,
    engine: Engine,
    expansion: ExpansionSession,
    auto_capitalize: AutoCapitalizeState,
    smart_restore: SmartRestoreState,
}

impl TypingState {
    pub(crate) fn new(config: InputConfig) -> Result<Self, EngineError> {
        let engine = Engine::new(config.engine)?;
        Ok(Self {
            config,
            engine,
            expansion: ExpansionSession::default(),
            auto_capitalize: AutoCapitalizeState::default(),
            smart_restore: SmartRestoreState::default(),
        })
    }

    pub(crate) fn config(&self) -> &InputConfig {
        &self.config
    }

    pub(crate) fn language_mode(&self) -> LanguageMode {
        self.config.language_mode
    }

    pub(crate) fn composing_text(&self) -> String {
        self.engine.composing_text()
    }

    pub(crate) fn is_composing(&self) -> bool {
        self.engine.is_composing()
    }

    pub(crate) fn visible_token(&self) -> &str {
        self.expansion.visible_token()
    }

    /// Updates the engine and active configuration before the pipeline resets.
    pub(crate) fn apply_config(&mut self, config: InputConfig) -> Result<(), EngineError> {
        self.engine.set_config(config.engine)?;
        self.config = config;
        Ok(())
    }

    pub(crate) fn set_language_mode(&mut self, language_mode: LanguageMode) {
        self.config.language_mode = language_mode;
    }

    pub(crate) fn process(&mut self, input: Input) -> InputEffect {
        match input {
            Input::Character(character) => self.process_character(character),
            Input::Backspace => self.process_backspace(),
            Input::Boundary(boundary) => self.process_boundary(boundary),
            Input::ContextInvalidated(_) => self.reset(),
        }
    }

    pub(crate) fn observe_literal(&mut self, character: char) -> InputEffect {
        self.smart_restore.observe_literal();
        if self.is_vietnamese() {
            self.engine.process(EngineInput::Reset);
        }
        self.auto_capitalize.observe_literal();
        if self.config.expansion_enabled {
            self.expansion.observe_character(character);
        }
        InputEffect::PassThrough
    }

    fn process_character(&mut self, character: char) -> InputEffect {
        if self.accepts_composition_character(character) {
            self.compose_character(character)
        } else {
            self.observe_literal(character)
        }
    }

    fn compose_character(&mut self, character: char) -> InputEffect {
        if self.config.smart_restore
            && self
                .smart_restore
                .starts_camel_case(character, self.config.engine.input_method)
        {
            return self.restore_before_character(character);
        }

        let effective_character = if self.config.auto_capitalize {
            self.auto_capitalize.transform_character(character)
        } else {
            character
        };
        let action = self
            .engine
            .process(EngineInput::Character(effective_character));
        if matches!(action, OutputAction::ClearBuffer) {
            self.auto_capitalize.reset();
        }
        self.observe_engine_character(effective_character, &action);
        effect_from_character(action, character, effective_character)
    }

    fn restore_before_character(&mut self, character: char) -> InputEffect {
        self.smart_restore.start_literal();
        self.auto_capitalize.reset();
        let mut action = self.engine.process(EngineInput::RestoreRaw);
        if let OutputAction::Restore { text, .. } | OutputAction::Replace { text, .. } = &mut action
        {
            text.push(character);
        }
        self.observe_engine_character(character, &action);
        effect_from_engine(action)
    }

    fn accepts_composition_character(&self, character: char) -> bool {
        if self.smart_restore.is_literal() || !self.is_vietnamese() {
            return false;
        }
        character.is_ascii_alphabetic()
            || (character.is_ascii_digit() && self.config.engine.input_method == InputMethod::Vni)
    }

    fn process_backspace(&mut self) -> InputEffect {
        let literal = self.smart_restore.is_literal();
        self.smart_restore.observe_backspace();
        if literal || !self.is_vietnamese() {
            self.observe_expansion_backspace();
            return InputEffect::PassThrough;
        }

        let action = self.engine.process(EngineInput::Backspace);
        if self.config.auto_capitalize {
            self.auto_capitalize
                .observe_backspace(!self.engine.is_composing());
        }
        self.observe_engine_backspace(&action);
        effect_from_engine(action)
    }

    pub(crate) fn restore_raw(&mut self) -> InputEffect {
        if !self.is_vietnamese() {
            self.reset();
            return InputEffect::PassThrough;
        }

        let action = self.engine.process(EngineInput::RestoreRaw);
        self.auto_capitalize.reset();
        if !self.smart_restore.is_literal() {
            self.smart_restore = SmartRestoreState::default();
        }
        match &action {
            OutputAction::Restore { delete_count, text }
            | OutputAction::Replace { delete_count, text } => {
                if self.config.expansion_enabled {
                    self.expansion.observe_edit(*delete_count, text);
                } else {
                    self.expansion.reset();
                }
            }
            OutputAction::PassThrough | OutputAction::ClearBuffer => self.expansion.reset(),
        }
        effect_from_engine(action)
    }

    fn process_boundary(&mut self, boundary: BoundaryKind) -> InputEffect {
        let boundary_result = if !self.config.expansion_enabled {
            BoundaryResult::NoMatch
        } else {
            self.expansion
                .boundary(&self.config.expansion_table, boundary)
        };
        if self.config.auto_capitalize && self.is_vietnamese() {
            self.auto_capitalize.observe_boundary(boundary);
        }
        match boundary_result {
            BoundaryResult::Expand(expansion) => {
                self.engine.process(EngineInput::Reset);
                self.smart_restore = SmartRestoreState::default();
                if !self.expansion.visible_token().is_empty() && self.starts_literal_at(boundary) {
                    self.smart_restore.start_literal();
                }
                InputEffect::ReplaceSuffix {
                    delete_utf16: expansion.delete_count,
                    insert: expansion.replacement,
                }
            }
            BoundaryResult::ContinueToken => self.finish_composition(boundary, true),
            BoundaryResult::NoMatch => self.finish_composition(boundary, false),
        }
    }

    fn finish_composition(
        &mut self,
        boundary: BoundaryKind,
        expansion_continues: bool,
    ) -> InputEffect {
        if self.starts_literal_at(boundary) {
            self.smart_restore.start_literal();
            if !expansion_continues {
                // Expansion has already finished the preceding token and may
                // have seeded the punctuation. The edit applies to the old token.
                return effect_from_engine(self.engine.process(EngineInput::RestoreRaw));
            }
        } else {
            self.smart_restore.observe_boundary(boundary);
        }
        self.engine.process(EngineInput::Reset);
        InputEffect::PassThrough
    }

    fn starts_literal_at(&self, boundary: BoundaryKind) -> bool {
        self.config.smart_restore
            && self.is_vietnamese()
            && !self.smart_restore.is_literal()
            && is_literal_marker(boundary)
    }

    fn observe_engine_character(&mut self, character: char, action: &OutputAction) {
        if !self.config.expansion_enabled {
            return;
        }
        match action {
            OutputAction::Replace { delete_count, text }
            | OutputAction::Restore { delete_count, text } => {
                self.expansion.observe_edit(*delete_count, text);
            }
            OutputAction::PassThrough | OutputAction::ClearBuffer => {
                self.expansion.observe_character(character);
            }
        }
    }

    fn observe_engine_backspace(&mut self, action: &OutputAction) {
        if !self.config.expansion_enabled {
            return;
        }
        match action {
            OutputAction::Replace { delete_count, text }
            | OutputAction::Restore { delete_count, text } => {
                self.expansion.observe_edit(*delete_count, text);
            }
            OutputAction::PassThrough | OutputAction::ClearBuffer => {
                self.expansion.observe_backspace();
            }
        }
    }

    fn observe_expansion_backspace(&mut self) {
        if self.config.expansion_enabled {
            self.expansion.observe_backspace();
        }
    }

    pub(crate) fn reset(&mut self) -> InputEffect {
        self.engine.process(EngineInput::Reset);
        self.expansion.reset();
        self.auto_capitalize.reset();
        self.smart_restore = SmartRestoreState::default();
        InputEffect::ResetPlatformComposition
    }

    fn is_vietnamese(&self) -> bool {
        self.config.language_mode == LanguageMode::Vietnamese
    }
}

fn effect_from_engine(action: OutputAction) -> InputEffect {
    match action {
        OutputAction::Replace { delete_count, text }
        | OutputAction::Restore { delete_count, text } => InputEffect::ReplaceSuffix {
            // Engine composition uses precomposed Vietnamese characters, so
            // every deleted scalar occupies one UTF-16 code unit.
            delete_utf16: delete_count,
            insert: text,
        },
        OutputAction::PassThrough | OutputAction::ClearBuffer => InputEffect::PassThrough,
    }
}

fn effect_from_character(
    action: OutputAction,
    physical_character: char,
    effective_character: char,
) -> InputEffect {
    match action {
        OutputAction::PassThrough | OutputAction::ClearBuffer
            if physical_character != effective_character =>
        {
            InputEffect::CommitText(effective_character.to_string())
        }
        action => effect_from_engine(action),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::direct::DirectAdapter;
    use crate::{ContextInvalidation, InputPipeline};
    use vibekey_composition::{EngineConfig, InputMethod, TonePlacement};
    use vibekey_expansion::{ExpansionRule, ExpansionTable};

    fn config() -> InputConfig {
        InputConfig {
            expansion_enabled: true,
            expansion_table: ExpansionTable::new([
                ExpansionRule::new("dc", "được").unwrap(),
                ExpansionRule::new("as", "shortcut").unwrap(),
                ExpansionRule::new("f1", "Formula One").unwrap(),
            ])
            .unwrap(),
            ..InputConfig::default()
        }
    }

    fn session() -> InputPipeline<DirectAdapter> {
        InputPipeline::<DirectAdapter>::new(config()).unwrap()
    }

    fn auto_capitalize_session() -> InputPipeline<DirectAdapter> {
        InputPipeline::<DirectAdapter>::new(InputConfig {
            auto_capitalize: true,
            ..InputConfig::default()
        })
        .unwrap()
    }

    fn replace(effect: InputEffect) -> (usize, String) {
        match effect {
            InputEffect::ReplaceSuffix {
                delete_utf16,
                insert,
            } => (delete_utf16, insert),
            other => panic!("expected replacement, got {other:?}"),
        }
    }

    #[test]
    fn cases_valid_and_partial_composition_emit_platform_neutral_effects_and_repeated_modifier_restores_literal_text()
     {
        valid_and_partial_composition_emit_platform_neutral_effects();
        repeated_modifier_restores_literal_text();
        backspace_after_repeated_modifier_keeps_expansion_in_sync();
    }

    fn valid_and_partial_composition_emit_platform_neutral_effects() {
        let mut runtime = session();
        assert_eq!(
            runtime.process(Input::Character('a')),
            InputEffect::PassThrough
        );
        assert_eq!(
            replace(runtime.process(Input::Character('a'))),
            (1, "â".into())
        );
        assert_eq!(runtime.composing_text(), "â");
    }

    fn repeated_modifier_restores_literal_text() {
        let mut runtime = session();
        runtime.process(Input::Character('a'));
        assert_eq!(
            replace(runtime.process(Input::Character('s'))),
            (1, "á".into())
        );
        assert_eq!(
            replace(runtime.process(Input::Character('s'))),
            (1, "as".into())
        );
        assert_eq!(runtime.composing_text(), "as");
    }

    fn backspace_after_repeated_modifier_keeps_expansion_in_sync() {
        for (keys, expected) in [("cof", "c"), ("coff", "co")] {
            let mut runtime = session();
            for character in keys.chars() {
                runtime.process(Input::Character(character));
            }

            assert_eq!(runtime.process(Input::Backspace), InputEffect::PassThrough);
            assert_eq!(runtime.composing_text(), expected, "keys: {keys}");
            assert_eq!(runtime.visible_token(), expected, "keys: {keys}");
        }
    }

    #[test]
    fn cases_restore_raw_restores_active_input_in_vietnamese_mode_and_updates_expansion_before_the_next_boundary()
     {
        restore_raw_restores_active_input_in_vietnamese_mode();
        restore_raw_updates_expansion_before_the_next_boundary();
    }

    fn restore_raw_restores_active_input_in_vietnamese_mode() {
        let mut runtime = InputPipeline::<DirectAdapter>::new(config()).unwrap();
        for character in "vieejt".chars() {
            runtime.process(Input::Character(character));
        }
        assert_eq!(runtime.composing_text(), "việt");

        assert_eq!(
            replace(runtime.try_restore_raw().unwrap()),
            (2, "eejt".into())
        );
        assert_eq!(runtime.composing_text(), "");
        assert_eq!(runtime.visible_token(), "vieejt");
    }

    fn restore_raw_updates_expansion_before_the_next_boundary() {
        let mut runtime = InputPipeline::<DirectAdapter>::new(config()).unwrap();
        runtime.process(Input::Character('a'));
        runtime.process(Input::Character('s'));

        assert_eq!(
            replace(runtime.try_restore_raw().unwrap()),
            (1, "as".into())
        );
        assert_eq!(runtime.visible_token(), "as");
        assert_eq!(
            replace(runtime.process(Input::Boundary(BoundaryKind::Space))),
            (2, "shortcut".into())
        );
    }

    #[test]
    fn cases_restore_raw_resets_in_english_mode_and_returns_none_without_a_restorable_composition()
    {
        restore_raw_resets_in_english_mode();
        restore_raw_without_a_restorable_composition_returns_none();
    }

    fn restore_raw_resets_in_english_mode() {
        let mut runtime = InputPipeline::<DirectAdapter>::new(InputConfig {
            language_mode: LanguageMode::English,
            ..config()
        })
        .unwrap();
        runtime.process(Input::Character('a'));
        runtime.process(Input::Character('s'));

        assert_eq!(runtime.try_restore_raw(), None);
        assert_eq!(runtime.composing_text(), "");
        assert_eq!(runtime.visible_token(), "");
    }

    fn restore_raw_without_a_restorable_composition_returns_none() {
        let mut runtime = InputPipeline::<DirectAdapter>::new(config()).unwrap();
        assert_eq!(runtime.try_restore_raw(), None);

        runtime.process(Input::Character('a'));
        runtime.process(Input::Boundary(BoundaryKind::Space));
        assert_eq!(runtime.try_restore_raw(), None);
    }

    #[test]
    fn cases_raw_restore_keeps_the_effective_auto_capitalized_character_and_boundaries_end_the_restore_window()
     {
        raw_restore_keeps_the_effective_auto_capitalized_character();
        boundaries_end_the_restore_window();
    }

    fn raw_restore_keeps_the_effective_auto_capitalized_character() {
        let mut runtime = InputPipeline::<DirectAdapter>::new(InputConfig {
            auto_capitalize: true,
            ..InputConfig::default()
        })
        .unwrap();
        runtime.process(Input::Boundary(BoundaryKind::Enter));
        runtime.process(Input::Character('d'));
        runtime.process(Input::Character('d'));

        assert_eq!(
            replace(runtime.try_restore_raw().unwrap()),
            (1, "Dd".into())
        );
        assert_eq!(runtime.composing_text(), "");
        assert_eq!(
            runtime.process(Input::Character('b')),
            InputEffect::PassThrough
        );
    }

    fn boundaries_end_the_restore_window() {
        for boundary in [
            BoundaryKind::Space,
            BoundaryKind::Enter,
            BoundaryKind::Punctuation('.'),
        ] {
            let mut runtime = InputPipeline::<DirectAdapter>::new(config()).unwrap();
            runtime.process(Input::Character('a'));
            runtime.process(Input::Character('s'));
            runtime.process(Input::Boundary(boundary));

            assert_eq!(runtime.try_restore_raw(), None);
        }
    }

    #[test]
    fn cases_invalid_input_remains_visible_and_resets_composition_safely_and_composition_precedes_expansion_at_word_boundary()
     {
        invalid_input_remains_visible_and_resets_composition_safely();
        composition_precedes_expansion_at_word_boundary();
    }

    fn invalid_input_remains_visible_and_resets_composition_safely() {
        let mut runtime = session();
        runtime.process(Input::Character('a'));
        assert_eq!(runtime.observe_literal('1'), InputEffect::PassThrough);
        assert_eq!(runtime.composing_text(), "");
        assert_eq!(runtime.visible_token(), "a1");
    }

    fn composition_precedes_expansion_at_word_boundary() {
        let mut runtime = session();
        runtime.process(Input::Character('d'));
        runtime.process(Input::Character('c'));
        assert_eq!(
            replace(runtime.process(Input::Boundary(BoundaryKind::Space))),
            (2, "được".into())
        );

        let mut composed = session();
        composed.process(Input::Character('a'));
        composed.process(Input::Character('s'));
        assert_eq!(
            composed.process(Input::Boundary(BoundaryKind::Space)),
            InputEffect::PassThrough
        );
    }

    #[test]
    fn cases_vni_digits_require_the_platform_to_mark_them_as_logical_input_and_sentence_punctuation_and_space_commit_an_uppercase_character()
     {
        vni_digits_require_the_platform_to_mark_them_as_logical_input();
        sentence_punctuation_and_space_commit_an_uppercase_character();
    }

    fn vni_digits_require_the_platform_to_mark_them_as_logical_input() {
        let mut settings = config();
        settings.engine = EngineConfig {
            input_method: InputMethod::Vni,
            tone_placement: TonePlacement::Traditional,
        };
        let mut runtime = InputPipeline::<DirectAdapter>::new(settings).unwrap();

        runtime.process(Input::Character('a'));
        assert_eq!(
            replace(runtime.process(Input::Character('1'))),
            (1, "á".into())
        );

        runtime.process(Input::ContextInvalidated(ContextInvalidation::Navigation));
        runtime.process(Input::Character('a'));
        assert_eq!(runtime.observe_literal('1'), InputEffect::PassThrough);
        assert_eq!(runtime.composing_text(), "");
    }

    fn sentence_punctuation_and_space_commit_an_uppercase_character() {
        let mut runtime = auto_capitalize_session();
        runtime.process(Input::Character('o'));
        runtime.process(Input::Character('k'));
        runtime.process(Input::Boundary(BoundaryKind::Punctuation('.')));
        runtime.process(Input::Boundary(BoundaryKind::Space));

        assert_eq!(
            runtime.process(Input::Character('b')),
            InputEffect::CommitText("B".into())
        );
        assert_eq!(runtime.composing_text(), "B");
    }

    #[test]
    fn cases_auto_capitalized_character_continues_through_vietnamese_composition_and_punctuation_without_space_and_numbers_do_not_capitalize()
     {
        auto_capitalized_character_continues_through_vietnamese_composition();
        punctuation_without_space_and_numbers_do_not_capitalize();
    }

    fn auto_capitalized_character_continues_through_vietnamese_composition() {
        let mut runtime = auto_capitalize_session();
        runtime.process(Input::Boundary(BoundaryKind::Enter));
        assert_eq!(
            runtime.process(Input::Character('d')),
            InputEffect::CommitText("D".into())
        );
        for character in "duwowcj".chars() {
            runtime.process(Input::Character(character));
        }
        assert_eq!(runtime.composing_text(), "Được");
    }

    fn punctuation_without_space_and_numbers_do_not_capitalize() {
        let mut runtime = auto_capitalize_session();
        runtime.process(Input::Boundary(BoundaryKind::Punctuation('.')));
        assert_eq!(
            runtime.process(Input::Character('b')),
            InputEffect::PassThrough
        );

        runtime.process(Input::Boundary(BoundaryKind::Enter));
        assert_eq!(runtime.observe_literal('5'), InputEffect::PassThrough);
        assert_eq!(
            runtime.process(Input::Character('b')),
            InputEffect::PassThrough
        );
    }

    #[test]
    fn cases_deleting_the_capitalized_word_rearms_the_feature_and_english_mode_and_context_invalidation_disable_pending_capitalization()
     {
        deleting_the_capitalized_word_rearms_the_feature();
        english_mode_and_context_invalidation_disable_pending_capitalization();
    }

    fn deleting_the_capitalized_word_rearms_the_feature() {
        let mut runtime = auto_capitalize_session();
        runtime.process(Input::Boundary(BoundaryKind::Enter));
        runtime.process(Input::Character('b'));
        runtime.process(Input::Character('a'));
        runtime.process(Input::Character('n'));
        runtime.process(Input::Backspace);
        runtime.process(Input::Backspace);
        runtime.process(Input::Backspace);

        assert_eq!(
            runtime.process(Input::Character('d')),
            InputEffect::CommitText("D".into())
        );
    }

    fn english_mode_and_context_invalidation_disable_pending_capitalization() {
        let mut english_config = InputConfig {
            language_mode: LanguageMode::English,
            auto_capitalize: true,
            ..InputConfig::default()
        };
        let mut runtime = InputPipeline::<DirectAdapter>::new(english_config.clone()).unwrap();
        runtime.process(Input::Boundary(BoundaryKind::Enter));
        assert_eq!(
            runtime.process(Input::Character('b')),
            InputEffect::PassThrough
        );

        english_config.language_mode = LanguageMode::Vietnamese;
        runtime.reconfigure(english_config).unwrap();
        runtime.process(Input::Boundary(BoundaryKind::Enter));
        runtime.process(Input::ContextInvalidated(ContextInvalidation::Navigation));
        assert_eq!(
            runtime.process(Input::Character('b')),
            InputEffect::PassThrough
        );
    }

    #[test]
    fn cases_every_context_invalidation_resets_both_sessions_and_configuration_and_input_mode_changes_reset_transient_state()
     {
        every_context_invalidation_resets_both_sessions();
        configuration_and_input_mode_changes_reset_transient_state();
    }

    fn every_context_invalidation_resets_both_sessions() {
        for reason in [
            ContextInvalidation::Navigation,
            ContextInvalidation::Mouse,
            ContextInvalidation::Foreground,
            ContextInvalidation::Session,
            ContextInvalidation::Configuration,
            ContextInvalidation::InputMode,
            ContextInvalidation::PartialOutput,
            ContextInvalidation::Shutdown,
        ] {
            let mut runtime = InputPipeline::<DirectAdapter>::new(config()).unwrap();
            runtime.process(Input::Character('a'));
            runtime.process(Input::Character('s'));
            let effect = runtime.process(Input::ContextInvalidated(reason));
            assert_eq!(effect, InputEffect::ResetPlatformComposition);
            assert_eq!(runtime.composing_text(), "", "{reason:?}");
            assert_eq!(runtime.visible_token(), "", "{reason:?}");
            assert_eq!(runtime.try_restore_raw(), None);
        }
    }

    fn configuration_and_input_mode_changes_reset_transient_state() {
        let mut runtime = session();
        runtime.process(Input::Character('a'));
        runtime.reconfigure(config()).unwrap();
        assert_eq!(runtime.composing_text(), "");
        assert_eq!(runtime.visible_token(), "");

        runtime.process(Input::Character('a'));
        assert_eq!(
            runtime.set_language_mode(LanguageMode::English),
            InputEffect::ResetPlatformComposition
        );
        assert_eq!(runtime.composing_text(), "");
    }
}
