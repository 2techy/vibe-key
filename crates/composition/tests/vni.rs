use vibekey_composition::{
    Engine, EngineConfig, EngineInput, InputMethod, OutputAction, TonePlacement,
};

fn vni_config(tone_placement: TonePlacement) -> EngineConfig {
    EngineConfig {
        input_method: InputMethod::Vni,
        tone_placement,
    }
}

fn type_keys_with_config(input: &str, config: EngineConfig) -> String {
    let mut engine = Engine::new(config).expect("VNI must be supported");
    let mut output = String::new();
    for ch in input.chars() {
        let action = engine.process(EngineInput::Character(ch));
        match action {
            OutputAction::PassThrough => output.push(ch),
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
    output
}

fn type_vni(input: &str) -> String {
    type_keys_with_config(input, vni_config(TonePlacement::Traditional))
}

#[test]
fn cases_supports_standard_vni_key_map_and_composes_representative_words_and_delayed_modifiers() {
    supports_standard_vni_key_map();
    composes_representative_words_and_delayed_modifiers();
}

fn supports_standard_vni_key_map() {
    for (input, expected) in [
        ("a1", "á"),
        ("a2", "à"),
        ("a3", "ả"),
        ("a4", "ã"),
        ("a5", "ạ"),
        ("a6", "â"),
        ("e6", "ê"),
        ("o6", "ô"),
        ("o7", "ơ"),
        ("u7", "ư"),
        ("a8", "ă"),
        ("a6868", "ă"),
        ("o6767", "ơ"),
        ("d9", "đ"),
        ("A1", "Á"),
        ("D9", "Đ"),
    ] {
        assert_eq!(type_vni(input), expected, "{input}");
    }
}

fn composes_representative_words_and_delayed_modifiers() {
    for (input, expected) in [
        ("to6i", "tôi"),
        ("d9e61n", "đến"),
        ("ngu7o7i2", "người"),
        ("d9u7o7c5", "được"),
        ("duoc759", "được"),
        ("tru7o7ng2", "trường"),
        ("vie65t", "việt"),
        ("nguye64n", "nguyễn"),
        ("dung91", "đúng"),
        ("lam2", "làm"),
    ] {
        assert_eq!(type_vni(input), expected, "{input}");
    }
}

#[test]
fn cases_supports_restore_switching_and_removing_tones_and_shares_tone_placement_and_state_contracts()
 {
    supports_restore_switching_and_removing_tones();
    shares_tone_placement_and_state_contracts();
}

fn supports_restore_switching_and_removing_tones() {
    for (input, expected) in [
        ("a11", "a1"),
        ("chao2122", "chao2"),
        ("hu1t1", "hut1"),
        ("hu1t2", "hút2"),
        ("hu1t5", "hụt"),
        ("hut2", "hut2"),
        ("o77", "o7"),
        ("o67", "ơ"),
        ("o76", "ô"),
        ("uo7", "uơ"),
        ("uo67", "ươ"),
        ("uo76", "uô"),
        ("a610", "â"),
        ("a620", "â"),
        ("a630", "â"),
        ("a640", "â"),
        ("a650", "â"),
        ("a810", "ă"),
        ("o710", "ơ"),
        ("d9a10", "đa"),
        ("A610", "Â"),
        ("a60", "â0"),
        ("d9a0", "đa0"),
        ("d9u7o7c50", "đươc"),
    ] {
        assert_eq!(type_vni(input), expected, "{input}");
    }

    let mut engine = Engine::new(vni_config(TonePlacement::Traditional)).unwrap();
    for ch in "a610".chars() {
        engine.process(EngineInput::Character(ch));
    }
    assert_eq!(
        engine.process(EngineInput::RestoreRaw),
        OutputAction::Restore {
            delete_count: 1,
            text: "a610".to_owned(),
        }
    );
}

fn shares_tone_placement_and_state_contracts() {
    assert_eq!(
        type_keys_with_config("hoa2", vni_config(TonePlacement::Traditional)),
        "hòa"
    );
    assert_eq!(
        type_keys_with_config("hoa2", vni_config(TonePlacement::Modern)),
        "hoà"
    );

    let mut engine = Engine::new(vni_config(TonePlacement::Traditional)).unwrap();
    engine.process(EngineInput::Character('a'));
    assert_eq!(
        engine.process(EngineInput::Character('1')),
        OutputAction::Replace {
            delete_count: 1,
            text: "á".to_owned(),
        }
    );
    assert_eq!(
        engine.process(EngineInput::Reset),
        OutputAction::ClearBuffer
    );
    assert_eq!(engine.composing_text(), "");

    engine.process(EngineInput::Character('a'));
    engine.process(EngineInput::Character('1'));
    assert_eq!(
        engine.process(EngineInput::Backspace),
        OutputAction::PassThrough
    );
    engine.process(EngineInput::Character('a'));
    assert_eq!(
        engine.process(EngineInput::Character('2')),
        OutputAction::Replace {
            delete_count: 1,
            text: "à".to_owned(),
        }
    );
}

#[test]
fn invalid_continuation_restores_raw_vni_keys_and_ends_composition() {
    for (prefix, continuation, delete_count, replacement) in [
        ("a1", 'b', 1, "a1b"),
        ("A6", 'b', 1, "A6b"),
        ("ma61", 'b', 1, "a61b"),
        ("hu2", 't', 1, "u2t"),
        ("d9a", 'b', 2, "d9ab"),
    ] {
        let mut engine = Engine::new(vni_config(TonePlacement::Traditional)).unwrap();
        for ch in prefix.chars() {
            engine.process(EngineInput::Character(ch));
        }
        assert_eq!(
            engine.process(EngineInput::Character(continuation)),
            OutputAction::Restore {
                delete_count,
                text: replacement.to_owned(),
            },
            "{prefix}{continuation}"
        );
        assert_eq!(engine.composing_text(), "", "{prefix}{continuation}");
        assert_eq!(
            engine.process(EngineInput::RestoreRaw),
            OutputAction::ClearBuffer
        );
    }
}

#[test]
fn literal_digits_and_arbitrary_input_are_safe() {
    assert_eq!(type_vni("abc123"), "abc123");
    let input = format!("{}{}", "n".repeat(80), "🙂中é1234567890");
    let output = type_vni(&input);
    assert!(output.is_char_boundary(output.len()));
}
