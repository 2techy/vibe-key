//! Public Telex acceptance tests for composition, editing, and session behavior.

use vibekey_composition::{
    Engine, EngineConfig, EngineInput, InputMethod, OutputAction, TonePlacement,
};

// ---------------------------------------------------------------------------
// Test helpers
// ---------------------------------------------------------------------------

fn type_keys_with_config(keys: &str, config: EngineConfig) -> String {
    let mut engine = Engine::new(config).unwrap();
    let mut output = String::new();
    for ch in keys.chars() {
        let input = EngineInput::Character(ch);
        apply_action(&mut output, input, engine.process(input));
    }
    output
}

fn type_keys(keys: &str) -> String {
    type_keys_with_config(keys, EngineConfig::default())
}

fn apply_action(output: &mut String, input: EngineInput, action: OutputAction) {
    match action {
        OutputAction::PassThrough => match input {
            EngineInput::Character(ch) => output.push(ch),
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

fn assert_telex(input: &str, expected: &str) {
    assert_eq!(type_keys(input), expected, "input: {input}");
}

fn assert_telex_cases(cases: &[(&str, &str)]) {
    for &(input, expected) in cases {
        assert_telex(input, expected);
    }
}

fn assert_bs(input: &str, expected: &str) {
    assert_bs_with_config(input, expected, EngineConfig::default());
}

fn assert_bs_with_config(input: &str, expected: &str, config: EngineConfig) {
    let mut engine = Engine::new(config).unwrap();
    let mut output = String::new();
    for ch in input.chars() {
        let inp = EngineInput::Character(ch);
        apply_action(&mut output, inp, engine.process(inp));
    }
    let action = engine.process(EngineInput::Backspace);
    apply_action(&mut output, EngineInput::Backspace, action);
    assert_eq!(output, expected, "backspace on: {input}");
}

fn assert_simple_telex(input: &str, expected: &str) {
    let config = EngineConfig {
        input_method: InputMethod::SimpleTelex,
        ..EngineConfig::default()
    };
    assert_eq!(
        type_keys_with_config(input, config),
        expected,
        "simple telex: {input}"
    );
}

fn permutations(chars: &[char]) -> Vec<String> {
    fn visit(prefix: &mut Vec<char>, remaining: &mut Vec<char>, output: &mut Vec<String>) {
        if remaining.is_empty() {
            output.push(prefix.iter().collect());
            return;
        }
        for i in 0..remaining.len() {
            let ch = remaining.remove(i);
            prefix.push(ch);
            visit(prefix, remaining, output);
            prefix.pop();
            remaining.insert(i, ch);
        }
    }
    let mut out = Vec::new();
    visit(&mut vec![], &mut chars.to_vec(), &mut out);
    out.sort();
    out.dedup();
    out
}

// ---------------------------------------------------------------------------
// Core transforms — shapes, tones, case
// ---------------------------------------------------------------------------

#[test]
fn cases_composes_basic_telex_shapes_and_composes_tone_marks_and_case() {
    composes_basic_telex_shapes();
    composes_tone_marks_and_case();
}

fn composes_basic_telex_shapes() {
    assert_telex_cases(&[
        ("aa", "â"),
        ("aw", "ă"),
        ("ee", "ê"),
        ("oo", "ô"),
        ("ow", "ơ"),
        ("uw", "ư"),
        ("dd", "đ"),
        ("w", "ư"),
        ("nhw", "như"),
        ("aawa", "â"),
        ("oowo", "ô"),
    ]);

    assert_bs("aawa", "");
    assert_bs("oowo", "");
}

fn composes_tone_marks_and_case() {
    assert_telex_cases(&[
        ("as", "á"),
        ("af", "à"),
        ("ar", "ả"),
        ("ax", "ã"),
        ("aj", "ạ"),
        ("asf", "à"), // tone override: s → f
        ("AAS", "Ấ"),
        ("DD", "Đ"),
        ("dD", "đ"),
    ]);
}

#[test]
fn cases_checked_finals_roll_back_invalid_tones_and_restore_delayed_repeated_tones() {
    checked_finals_roll_back_invalid_tones();
    restores_delayed_repeated_tones();
    checked_final_literal_tones_keep_editing_history();
}

fn checked_finals_roll_back_invalid_tones() {
    assert_telex_cases(&[
        ("husf", "hù"),
        ("hustf", "hustf"),
        ("hustr", "hustr"),
        ("hustx", "hustx"),
        ("chastf", "chastf"),
        ("hustj", "hụt"),
        ("hutf", "hutf"),
        ("huft", "huft"),
    ]);
}

fn restores_delayed_repeated_tones() {
    assert_telex("huss", "hus");
    assert_telex("husts", "huts");
    assert_telex("asff", "af");
    assert_telex("chafosff", "chaof");
    assert_bs("asff", "a");
    assert_bs("chafosff", "chao");

    let mut engine = Engine::default();
    for ch in "hust".chars() {
        engine.process(EngineInput::Character(ch));
    }
    assert_eq!(
        engine.process(EngineInput::Character('s')),
        OutputAction::Restore {
            delete_count: 2,
            text: "uts".to_owned(),
        }
    );

    let mut engine = Engine::default();
    for ch in "chafosf".chars() {
        engine.process(EngineInput::Character(ch));
    }
    assert_eq!(
        engine.process(EngineInput::Character('f')),
        OutputAction::Restore {
            delete_count: 2,
            text: "aof".to_owned(),
        }
    );
}

fn checked_final_literal_tones_keep_editing_history() {
    assert_bs("hustf", "hust");
    assert_bs("chastf", "chast");
    assert_telex("hustfz", "hustfz");
}

#[test]
fn cases_z_removes_only_tones_and_repeated_modifiers_restore_literal_ascii() {
    z_removes_only_tones();
    repeated_modifiers_restore_literal_ascii();
}

fn z_removes_only_tones() {
    assert_telex_cases(&[
        ("aasz", "â"),
        ("aafz", "â"),
        ("aarz", "â"),
        ("aaxz", "â"),
        ("aajz", "â"),
        ("awsz", "ă"),
        ("owsz", "ơ"),
        ("ddasz", "đa"),
        ("AASZ", "Â"),
        ("aaz", "âz"),
        ("ddaz", "đaz"),
    ]);
    assert_simple_telex("aasz", "â");
    assert_simple_telex("aaz", "âz");
    assert_bs("aasz", "");

    let mut engine = Engine::default();
    for ch in "aasz".chars() {
        engine.process(EngineInput::Character(ch));
    }
    assert_eq!(
        engine.process(EngineInput::RestoreRaw),
        OutputAction::Restore {
            delete_count: 1,
            text: "aasz".to_owned(),
        }
    );
}

fn repeated_modifiers_restore_literal_ascii() {
    assert_telex_cases(&[
        ("aaa", "aa"),
        ("ass", "as"),
        ("ddd", "dd"),
        ("ww", "w"),
        ("themee", "theme"),
    ]);
}

#[test]
fn cases_repeated_stroke_emits_restore_intent_and_simple_telex_requires_a_preceding_vowel_for_w_shapes()
 {
    repeated_stroke_emits_restore_intent();
    simple_telex_requires_a_preceding_vowel_for_w_shapes();
}

fn repeated_stroke_emits_restore_intent() {
    let mut engine = Engine::default();
    assert_eq!(
        engine.process(EngineInput::Character('d')),
        OutputAction::PassThrough
    );
    assert_eq!(
        engine.process(EngineInput::Character('d')),
        OutputAction::Replace {
            delete_count: 1,
            text: "đ".to_owned(),
        }
    );
    // Repeating a modifier is explicit restore intent, not an ordinary replacement.
    assert_eq!(
        engine.process(EngineInput::Character('d')),
        OutputAction::Restore {
            delete_count: 1,
            text: "dd".to_owned(),
        }
    );
}

// ---------------------------------------------------------------------------
// Policy — Telex vs SimpleTelex
// ---------------------------------------------------------------------------

fn simple_telex_requires_a_preceding_vowel_for_w_shapes() {
    for (input, expected) in [
        ("w", "w"),
        ("W", "W"),
        ("nhw", "nhw"),
        ("aw", "ă"),
        ("ow", "ơ"),
        ("uw", "ư"),
        ("tuw", "tư"),
        ("dduocwj", "được"),
    ] {
        assert_simple_telex(input, expected);
    }
}

// ---------------------------------------------------------------------------
// Tone placement — Modern vs Traditional
// ---------------------------------------------------------------------------

#[test]
fn cases_supports_both_tone_placement_styles_and_equivalent_telex_orders_produce_the_same_word() {
    supports_both_tone_placement_styles();
    equivalent_telex_orders_produce_the_same_word();
}

fn supports_both_tone_placement_styles() {
    let traditional = EngineConfig {
        tone_placement: TonePlacement::Traditional,
        ..EngineConfig::default()
    };
    let modern = EngineConfig {
        tone_placement: TonePlacement::Modern,
        ..EngineConfig::default()
    };

    let trad_cases = [("hoaf", "hòa"), ("thuys", "thúy"), ("hoafn", "hoàn")];
    for (inp, exp) in trad_cases {
        assert_eq!(type_keys_with_config(inp, traditional), exp);
    }

    let modern_cases = [("hoaf", "hoà"), ("thuys", "thuý")];
    for (inp, exp) in modern_cases {
        assert_eq!(type_keys_with_config(inp, modern), exp);
    }
}

// ---------------------------------------------------------------------------
// Modifier ordering — permutations and uow/uwo
// ---------------------------------------------------------------------------

fn equivalent_telex_orders_produce_the_same_word() {
    for (expected, orders) in [
        ("chà", &["chaf"][..]),
        ("thêm", &["theem", "theme"][..]),
        ("được", &["dduocwj", "dduowcj", "dduwowcj"][..]),
        ("trường", &["truongwf", "truowngf", "truwowngf"][..]),
    ] {
        for order in orders {
            assert_telex(order, expected);
        }
    }
}

#[test]
fn cases_modifier_permutations_after_a_raw_syllable_are_equivalent_and_incomplete_horn_order_restores_literal_input()
 {
    modifier_permutations_after_a_raw_syllable_are_equivalent();
    incomplete_horn_order_restores_literal_input();
}

fn modifier_permutations_after_a_raw_syllable_are_equivalent() {
    for (base, modifiers, expected) in [
        ("them", &['e'][..], "thêm"),
        ("duoc", &['d', 'w', 'j'], "được"),
        ("truong", &['w', 'f'], "trường"),
        ("khuyu", &['r'], "khuỷu"),
    ] {
        for suffix in permutations(modifiers) {
            let input = format!("{base}{suffix}");
            assert_telex(&input, expected);
        }
    }
}

fn incomplete_horn_order_restores_literal_input() {
    assert_telex("uwo", "ươ");
}

#[test]
fn cases_composes_stroked_d_with_pending_ie_shape_and_preserves_stroked_d_through_pending_ie_states()
 {
    composes_stroked_d_with_pending_ie_shape();
    preserves_stroked_d_through_pending_ie_states();
}

fn composes_stroked_d_with_pending_ie_shape() {
    assert_telex_cases(&[
        ("ddieenj", "điện"),
        ("ddieemr", "điểm"),
        ("ddieefn", "điền"),
        ("ddieeus", "điếu"),
        ("ddieeuf", "điều"),
        ("ddienej", "điện"),
        ("ddiemer", "điểm"),
    ]);
    assert_simple_telex("ddieenj", "điện");
}

fn preserves_stroked_d_through_pending_ie_states() {
    let mut engine = Engine::default();
    let mut output = String::new();
    let states = [
        ('d', "d", None),
        ('d', "đ", None),
        ('i', "đi", None),
        ('e', "đie", Some(OutputAction::PassThrough)),
        (
            'e',
            "điê",
            Some(OutputAction::Replace {
                delete_count: 1,
                text: "ê".to_owned(),
            }),
        ),
        ('n', "điên", None),
        ('j', "điện", None),
    ];

    for (ch, expected_text, expected_action) in states {
        let input = EngineInput::Character(ch);
        let action = engine.process(input);
        if let Some(expected) = expected_action {
            assert_eq!(action, expected, "action after key: {ch}");
        }
        apply_action(&mut output, input, action);
        assert_eq!(output, expected_text, "after key: {ch}");
        assert_eq!(engine.composing_text(), expected_text, "after key: {ch}");
    }
}

#[test]
fn cases_pending_shapes_do_not_disable_stroke_rollback_and_vowel_transform_still_supports_delayed_rollback()
 {
    pending_shapes_do_not_disable_stroke_rollback();
    vowel_transform_still_supports_delayed_rollback();
}

fn pending_shapes_do_not_disable_stroke_rollback() {
    // Unrelated invalid continuations must still restore the raw stroke key.
    assert_telex_cases(&[
        ("ddq", "ddq"),
        ("ddk", "ddk"),
        ("ddieq", "ddieq"),
        ("DDQ", "DDQ"),
    ]);
}

fn vowel_transform_still_supports_delayed_rollback() {
    assert_telex("themeg", "themeg");
}

// ---------------------------------------------------------------------------
// Word-level composition — representative Vietnamese vocabulary
// ---------------------------------------------------------------------------

#[test]
fn cases_composes_representative_vietnamese_text_and_composes_complete_standard_vietnamese_nuclei()
{
    composes_representative_vietnamese_text();
    composes_complete_standard_vietnamese_nuclei();
}

fn composes_representative_vietnamese_text() {
    assert_telex_cases(&[
        ("Tieengs Vieetj", "Tiếng Việt"),
        ("dduocwj", "được"),
        ("truongwf", "trường"),
        ("nghieeng", "nghiêng"),
        ("quoocs", "quốc"),
        ("Nguyeenx", "Nguyễn"),
        ("chuyeenj", "chuyện"),
        ("giuongwf", "giường"),
    ]);
}

fn composes_complete_standard_vietnamese_nuclei() {
    assert_telex_cases(&[
        ("gif", "gì"),
        ("ginf", "gìn"),
        ("gias", "giá"),
        ("gieengs", "giếng"),
        ("giuwax", "giữa"),
        ("quaf", "quà"),
        ("quys", "quý"),
        ("quoocs", "quốc"),
        ("yeesn", "yến"),
        ("khuya", "khuya"),
        ("khuyur", "khuỷu"),
        ("ngoeof", "ngoèo"),
        ("ngueeuf", "nguều"),
        ("ngoaof", "ngoào"),
        ("luuw", "lưu"),
        ("huuw", "hưu"),
        ("muaw", "mưa"),
    ]);
}

#[test]
fn cases_pending_horn_differs_from_confirmed_pair_and_validation_preserves_non_vietnamese_words() {
    pending_horn_differs_from_confirmed_pair();
    validation_preserves_non_vietnamese_words();
}

fn pending_horn_differs_from_confirmed_pair() {
    assert_telex_cases(&[
        ("huow", "huơ"),
        ("khuow", "khuơ"),
        ("thuowr", "thuở"),
        ("dduowcj", "được"),
        ("truowngf", "trường"),
        ("ruowuj", "rượu"),
    ]);
}

fn validation_preserves_non_vietnamese_words() {
    for word in ["Claus", "process", "user", "text", "sort", "win", "push"] {
        assert_telex(word, word);
    }
}

// ---------------------------------------------------------------------------
// Backspace lifecycle
// ---------------------------------------------------------------------------

#[test]
fn cases_backspace_updates_buffer_and_relocates_tone_when_needed_and_confirmed_horns_do_not_demote_after_backspace()
 {
    backspace_updates_buffer_and_relocates_tone_when_needed();
    backspace_removes_visible_letters_without_reviving_modifiers();
    confirmed_horns_do_not_demote_after_backspace();
}

fn backspace_updates_buffer_and_relocates_tone_when_needed() {
    let mut engine = Engine::default();
    let mut output = String::new();
    for ch in "hoafn".chars() {
        let inp = EngineInput::Character(ch);
        apply_action(&mut output, inp, engine.process(inp));
    }
    assert_eq!(output, "hoàn");

    let action = engine.process(EngineInput::Backspace);
    assert!(matches!(action, OutputAction::Replace { .. }));
    apply_action(&mut output, EngineInput::Backspace, action);
    assert_eq!(output, "hòa");
    assert_eq!(engine.composing_text(), "hòa");
}

fn backspace_removes_visible_letters_without_reviving_modifiers() {
    for (input, expected) in [
        ("cof", "c"),
        ("coff", "co"),
        ("ass", "a"),
        ("aaa", "a"),
        ("ddd", "d"),
        ("husts", "hut"),
    ] {
        assert_bs(input, expected);
    }

    assert_bs_with_config(
        "coff",
        "co",
        EngineConfig {
            input_method: InputMethod::SimpleTelex,
            ..EngineConfig::default()
        },
    );
}

fn confirmed_horns_do_not_demote_after_backspace() {
    let mut engine = Engine::default();
    let mut output = String::new();
    for ch in "dduowcj".chars() {
        let inp = EngineInput::Character(ch);
        apply_action(&mut output, inp, engine.process(inp));
    }
    assert_eq!(output, "được");

    apply_action(
        &mut output,
        EngineInput::Backspace,
        engine.process(EngineInput::Backspace),
    );
    assert_eq!(output, "đượ");
    assert_eq!(engine.composing_text(), "đượ");
}

#[test]
fn cases_pending_horn_resets_and_restores_safely_and_raw_history_regression_checks() {
    pending_horn_resets_and_restores_safely();
    raw_history_regression_checks();
}

fn pending_horn_resets_and_restores_safely() {
    assert_telex("huoww", "huow");
    assert_telex("huowz", "huơz");

    let mut engine = Engine::default();
    let mut output = String::new();
    for ch in "huow".chars() {
        let inp = EngineInput::Character(ch);
        apply_action(&mut output, inp, engine.process(inp));
    }
    assert_eq!(output, "huơ");
    apply_action(
        &mut output,
        EngineInput::Backspace,
        engine.process(EngineInput::Backspace),
    );
    assert_eq!(output, "hu");
    assert_eq!(engine.composing_text(), "hu");

    assert_eq!(
        engine.process(EngineInput::Character(' ')),
        OutputAction::PassThrough
    );
    assert_eq!(engine.composing_text(), "");
}

fn raw_history_regression_checks() {
    for (input, expected) in [
        ("process", "proces"),
        ("user", "use"),
        ("sort", "sor"),
        ("theem", "thê"),
        ("az", "a"),
    ] {
        assert_bs(input, expected);
    }

    assert_telex("theem", "thêm");
    assert_telex("uow", "ươ");
    assert_bs("uow", "u");
    assert_telex("uwo", "ươ");
    assert_bs("uwo", "ư");
    assert_telex("chuawa", "chưaa");
    assert_telex("hoafn", "hoàn");
    assert_bs("hoafn", "hòa");

    assert_simple_telex("w", "w");
    assert_simple_telex("uw", "ư");
    assert_simple_telex("uwo", "ươ");
}

#[test]
fn cases_backspace_removes_incomplete_and_completed_ie_letters_from_raw_history_and_punctuation_and_reset_clear_composing_context()
 {
    backspace_removes_incomplete_and_completed_ie_letters_from_raw_history();
    punctuation_and_reset_clear_composing_context();
}

fn backspace_removes_incomplete_and_completed_ie_letters_from_raw_history() {
    assert_bs("ddie", "đi");
    assert_bs("ddiee", "đi");
}

// ---------------------------------------------------------------------------
// Session lifecycle — reset, config change, punctuation
// ---------------------------------------------------------------------------

fn punctuation_and_reset_clear_composing_context() {
    let mut engine = Engine::default();
    for ch in "tieengs".chars() {
        engine.process(EngineInput::Character(ch));
    }
    assert_eq!(engine.composing_text(), "tiếng");

    assert_eq!(
        engine.process(EngineInput::Character(' ')),
        OutputAction::PassThrough
    );
    assert_eq!(engine.composing_text(), "");

    assert_eq!(
        engine.process(EngineInput::Reset),
        OutputAction::ClearBuffer
    );
    assert_eq!(
        engine.process(EngineInput::Reset),
        OutputAction::ClearBuffer
    );
}

#[test]
fn cases_changing_config_clears_composing_context_and_vni_is_supported_without_changing_the_public_constructor()
 {
    changing_config_clears_composing_context();
    vni_is_supported_without_changing_the_public_constructor();
}

fn changing_config_clears_composing_context() {
    let mut engine = Engine::default();
    engine.process(EngineInput::Character('a'));
    engine
        .set_config(EngineConfig {
            tone_placement: TonePlacement::Modern,
            ..EngineConfig::default()
        })
        .unwrap();

    assert_eq!(engine.composing_text(), "");
    assert_eq!(engine.config().tone_placement, TonePlacement::Modern);
}

fn vni_is_supported_without_changing_the_public_constructor() {
    let result = Engine::new(EngineConfig {
        input_method: InputMethod::Vni,
        ..EngineConfig::default()
    });
    assert!(result.is_ok());
}

// ---------------------------------------------------------------------------
// OutputAction contract
// ---------------------------------------------------------------------------

#[test]
fn cases_output_actions_describe_the_minimum_changed_suffix_and_every_replacement_deletes_only_visible_composition()
 {
    output_actions_describe_the_minimum_changed_suffix();
    every_replacement_deletes_only_visible_composition();
}

fn output_actions_describe_the_minimum_changed_suffix() {
    let mut engine = Engine::default();
    assert_eq!(
        engine.process(EngineInput::Character('a')),
        OutputAction::PassThrough
    );
    assert_eq!(
        engine.process(EngineInput::Character('a')),
        OutputAction::Replace {
            delete_count: 1,
            text: "â".to_owned(),
        }
    );
    assert_eq!(
        engine.process(EngineInput::Character('a')),
        OutputAction::Restore {
            delete_count: 1,
            text: "aa".to_owned(),
        }
    );
}

fn every_replacement_deletes_only_visible_composition() {
    let mut engine = Engine::default();
    let mut output = String::new();
    for ch in "Tieengs Vieetj, dduowcj truowngf.".chars() {
        let inp = EngineInput::Character(ch);
        let action = engine.process(inp);
        match &action {
            OutputAction::Replace { delete_count, .. }
            | OutputAction::Restore { delete_count, .. } => {
                assert!(*delete_count <= output.chars().count());
            }
            OutputAction::PassThrough | OutputAction::ClearBuffer => {}
        }
        apply_action(&mut output, inp, action);
    }
}

// ---------------------------------------------------------------------------
// Safety invariants
// ---------------------------------------------------------------------------

#[test]
fn cases_buffer_overflow_and_arbitrary_input_do_not_panic_and_processing_is_deterministic() {
    buffer_overflow_and_arbitrary_input_do_not_panic();
    processing_is_deterministic();
}

fn buffer_overflow_and_arbitrary_input_do_not_panic() {
    let input = format!("{}{}", "n".repeat(80), "🙂中é");
    let output = type_keys(&input);
    assert!(output.is_char_boundary(output.len()));
}

fn processing_is_deterministic() {
    let input = "Tieengs Vieetj, dduocwj truongwf.";
    assert_eq!(type_keys(input), type_keys(input));
}
