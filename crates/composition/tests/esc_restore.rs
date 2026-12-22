//! Acceptance tests for explicit raw-input restoration across input methods.

use vibekey_composition::{Engine, EngineConfig, EngineInput, InputMethod, OutputAction};

fn apply_action(output: &mut String, input: EngineInput, action: OutputAction) {
    match action {
        OutputAction::PassThrough => match input {
            EngineInput::Character(character) => output.push(character),
            EngineInput::Backspace => {
                output.pop();
            }
            EngineInput::RestoreRaw | EngineInput::Reset => {}
        },
        OutputAction::Replace { delete_count, text }
        | OutputAction::Restore { delete_count, text } => {
            for _ in 0..delete_count {
                output.pop();
            }
            output.push_str(&text);
        }
        OutputAction::ClearBuffer => {}
    }
}

fn type_into(engine: &mut Engine, output: &mut String, keys: &str) {
    for character in keys.chars() {
        let input = EngineInput::Character(character);
        apply_action(output, input, engine.process(input));
    }
}

fn assert_restore(config: EngineConfig, keys: &str, visible: &str, raw: &str) {
    let mut engine = Engine::new(config).unwrap();
    let mut output = String::new();
    type_into(&mut engine, &mut output, keys);
    assert_eq!(output, visible);

    let action = engine.process(EngineInput::RestoreRaw);
    assert!(matches!(action, OutputAction::Restore { .. }));
    apply_action(&mut output, EngineInput::RestoreRaw, action);

    assert_eq!(output, raw);
    assert_eq!(engine.composing_text(), "");
    assert_eq!(
        engine.process(EngineInput::Character('a')),
        OutputAction::PassThrough
    );
    assert_eq!(engine.composing_text(), "a");
}

#[test]
fn cases_restores_telex_and_simple_telex_raw_input_and_restores_vni_raw_input() {
    restores_telex_and_simple_telex_raw_input();
    restores_vni_raw_input();
}

fn restores_telex_and_simple_telex_raw_input() {
    for (config, keys, visible, raw) in [
        (EngineConfig::default(), "of", "ò", "of"),
        (EngineConfig::default(), "vieejt", "việt", "vieejt"),
        (EngineConfig::default(), "dd", "đ", "dd"),
        (
            EngineConfig {
                input_method: InputMethod::SimpleTelex,
                ..EngineConfig::default()
            },
            "VIEEJT",
            "VIỆT",
            "VIEEJT",
        ),
    ] {
        assert_restore(config, keys, visible, raw);
    }
}

fn restores_vni_raw_input() {
    let config = EngineConfig {
        input_method: InputMethod::Vni,
        ..EngineConfig::default()
    };
    for (keys, visible, raw) in [("a1", "á", "a1"), ("vie65t", "việt", "vie65t")] {
        assert_restore(config, keys, visible, raw);
    }
}

#[test]
fn cases_no_visible_change_only_clears_context_and_restore_uses_raw_state_remaining_after_backspace()
 {
    no_visible_change_only_clears_context();
    restore_uses_raw_state_remaining_after_backspace();
}

fn no_visible_change_only_clears_context() {
    let mut engine = Engine::default();
    assert_eq!(
        engine.process(EngineInput::RestoreRaw),
        OutputAction::ClearBuffer
    );
    type_into(&mut engine, &mut String::new(), "abc");
    assert_eq!(
        engine.process(EngineInput::RestoreRaw),
        OutputAction::ClearBuffer
    );
    assert_eq!(engine.composing_text(), "");
}

fn restore_uses_raw_state_remaining_after_backspace() {
    let mut engine = Engine::default();
    let mut output = String::new();
    type_into(&mut engine, &mut output, "vieejt");
    let action = engine.process(EngineInput::Backspace);
    apply_action(&mut output, EngineInput::Backspace, action);

    let action = engine.process(EngineInput::RestoreRaw);
    apply_action(&mut output, EngineInput::RestoreRaw, action);
    assert_eq!(output, "vieej");
    assert_eq!(engine.composing_text(), "");
}
