//! Acceptance tests for the platform-neutral input pipeline.

use vibekey_composition::{EngineConfig, InputMethod, TonePlacement};
use vibekey_expansion::{ExpansionRule, ExpansionTable};
use vibekey_input::{
    BoundaryKind, ContextInvalidation, Input, InputConfig, InputEffect, InputPipeline,
};
use vibekey_settings::{AppProfile, AppSettings, LanguageMode, TextExpansionEntry};

#[path = "support/direct.rs"]
mod direct;

use direct::DirectAdapter;

fn config() -> InputConfig {
    InputConfig {
        expansion_enabled: true,
        expansion_table: ExpansionTable::new([
            ExpansionRule::new("dc", "được").unwrap(),
            ExpansionRule::new("as", "shortcut").unwrap(),
        ])
        .unwrap(),
        ..InputConfig::default()
    }
}

fn replacement(effect: InputEffect) -> (usize, String) {
    match effect {
        InputEffect::ReplaceSuffix {
            delete_utf16,
            insert,
        } => (delete_utf16, insert),
        other => panic!("expected replacement, got {other:?}"),
    }
}

fn type_keys(runtime: &mut InputPipeline<DirectAdapter>, keys: &str) -> InputEffect {
    keys.chars().fold(InputEffect::PassThrough, |_, key| {
        let input = if key.is_ascii_punctuation() {
            Input::Boundary(BoundaryKind::Punctuation(key))
        } else {
            Input::Character(key)
        };
        runtime.process(input)
    })
}

#[test]
fn profile_expansion_and_global_composition_use_independent_sessions() {
    let settings = AppSettings {
        text_expansion_enabled: false,
        text_expansions: vec![TextExpansionEntry {
            shortcut: "as".into(),
            value: "as soon as".into(),
        }],
        ..AppSettings::default()
    };
    let profile = AppProfile {
        executable: "editor.exe".into(),
        executable_path: None,
        language_mode: Some(LanguageMode::English),
        expansion_enabled: Some(true),
        auto_capitalize: None,
    };
    let base = InputConfig::try_from(&settings).unwrap();
    let mut global = InputPipeline::<DirectAdapter>::new(base.with_profile(None)).unwrap();
    let mut editor =
        InputPipeline::<DirectAdapter>::new(base.with_profile(Some(&profile))).unwrap();
    let space = Input::Boundary(BoundaryKind::Space);

    type_keys(&mut global, "a");
    type_keys(&mut editor, "as");
    assert_eq!(replacement(editor.process(space)), (2, "as soon as".into()));
    type_keys(&mut global, "s");
    assert_eq!(global.composing_text(), "á");
    global.try_restore_raw().unwrap();
    assert_eq!(global.process(space), InputEffect::PassThrough);
}

fn smart_session(rules: &[(&str, &str)]) -> InputPipeline<DirectAdapter> {
    InputPipeline::<DirectAdapter>::new(InputConfig {
        smart_restore: true,
        expansion_enabled: !rules.is_empty(),
        expansion_table: ExpansionTable::new(
            rules
                .iter()
                .map(|&(trigger, replacement)| ExpansionRule::new(trigger, replacement).unwrap()),
        )
        .unwrap(),
        ..InputConfig::default()
    })
    .unwrap()
}

#[test]
fn cases_composition_and_expansion_preserve_pipeline_order_and_public_reset_boundaries_clear_transient_state()
 {
    composition_and_expansion_preserve_pipeline_order();
    public_reset_boundaries_clear_transient_state();
}

fn composition_and_expansion_preserve_pipeline_order() {
    let mut runtime = InputPipeline::<DirectAdapter>::new(config()).unwrap();
    runtime.process(Input::Character('d'));
    runtime.process(Input::Character('c'));
    assert_eq!(
        replacement(runtime.process(Input::Boundary(BoundaryKind::Space))),
        (2, "được".into())
    );

    let mut composed = InputPipeline::<DirectAdapter>::new(config()).unwrap();
    composed.process(Input::Character('a'));
    assert_eq!(
        replacement(composed.process(Input::Character('s'))),
        (1, "á".into())
    );
    assert_eq!(
        composed.process(Input::Boundary(BoundaryKind::Space)),
        InputEffect::PassThrough
    );
}

fn public_reset_boundaries_clear_transient_state() {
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
        assert_eq!(
            runtime.process(Input::ContextInvalidated(reason)),
            InputEffect::ResetPlatformComposition,
            "{reason:?}"
        );
        assert_eq!(runtime.composing_text(), "", "{reason:?}");
        assert_eq!(runtime.visible_token(), "", "{reason:?}");
    }
}

#[test]
fn platform_marks_only_eligible_vni_digits_as_logical_input() {
    let mut settings = config();
    settings.engine = EngineConfig {
        input_method: InputMethod::Vni,
        tone_placement: TonePlacement::Traditional,
    };
    let mut runtime = InputPipeline::<DirectAdapter>::new(settings).unwrap();

    runtime.process(Input::Character('a'));
    assert_eq!(
        replacement(runtime.process(Input::Character('1'))),
        (1, "á".into())
    );

    runtime.process(Input::ContextInvalidated(ContextInvalidation::Navigation));
    runtime.process(Input::Character('a'));
    assert_eq!(runtime.observe_literal('1'), InputEffect::PassThrough);
    assert_eq!(runtime.composing_text(), "");
}

#[test]
fn restored_vni_digits_are_visible_to_expansion_until_the_boundary() {
    let mut settings = config();
    settings.engine.input_method = InputMethod::Vni;
    settings.expansion_table =
        ExpansionTable::new([ExpansionRule::new("a1b", "code").unwrap()]).unwrap();
    let mut runtime = InputPipeline::<DirectAdapter>::new(settings).unwrap();
    for ch in "a1b".chars() {
        runtime.process(Input::Character(ch));
    }
    assert_eq!(runtime.visible_token(), "a1b");
    assert_eq!(
        replacement(runtime.process(Input::Boundary(BoundaryKind::Space))),
        (3, "code".into())
    );
    assert_eq!(runtime.visible_token(), "");
}

#[test]
fn smart_restore_keeps_structural_tokens_literal_with_or_without_active_composition() {
    for (prefix, expected_edit) in [
        ("caf@", Some((1, "af"))),
        ("af_", Some((1, "af"))),
        ("af/", Some((1, "af"))),
        ("af\\", Some((1, "af"))),
        ("https://", None),
        ("C:\\", None),
    ] {
        let mut runtime = smart_session(&[]);
        let effect = type_keys(&mut runtime, prefix);
        if let Some((delete, raw)) = expected_edit {
            assert_eq!(replacement(effect), (delete, raw.into()), "{prefix}");
        } else {
            assert_eq!(effect, InputEffect::PassThrough, "{prefix}");
        }
        assert_eq!(type_keys(&mut runtime, "as.af"), InputEffect::PassThrough);
        assert_eq!(runtime.composing_text(), "", "{prefix}");
        runtime.process(Input::Boundary(BoundaryKind::Space));
        assert_eq!(replacement(type_keys(&mut runtime, "as")), (1, "á".into()));
    }
}

#[test]
fn smart_restore_survives_backspace_until_the_first_marker_is_deleted() {
    let mut runtime = smart_session(&[]);
    type_keys(&mut runtime, "af@a_1");
    for _ in 0..3 {
        assert_eq!(runtime.process(Input::Backspace), InputEffect::PassThrough);
    }
    assert_eq!(type_keys(&mut runtime, "as"), InputEffect::PassThrough);
    runtime.observe_literal('1');
    for _ in 0..4 {
        assert_eq!(runtime.process(Input::Backspace), InputEffect::PassThrough);
    }
    assert_eq!(replacement(type_keys(&mut runtime, "as")), (1, "á".into()));
}

#[test]
fn smart_restore_is_opt_in_and_reset_by_configuration_or_context_changes() {
    let mut runtime = InputPipeline::<DirectAdapter>::new(InputConfig::default()).unwrap();
    assert_eq!(type_keys(&mut runtime, "af@"), InputEffect::PassThrough);
    assert_eq!(replacement(type_keys(&mut runtime, "as")), (1, "á".into()));

    let mut runtime = smart_session(&[]);
    type_keys(&mut runtime, "af@");
    runtime.invalidate(ContextInvalidation::Foreground);
    assert_eq!(replacement(type_keys(&mut runtime, "as")), (1, "á".into()));

    type_keys(&mut runtime, "@");
    runtime.reconfigure(runtime.config().clone()).unwrap();
    assert_eq!(replacement(type_keys(&mut runtime, "as")), (1, "á".into()));
}

#[test]
fn smart_restore_handles_camel_case_and_keeps_ordinary_vietnamese_composition() {
    let mut runtime = smart_session(&[]);
    assert_eq!(
        replacement(type_keys(&mut runtime, "asV")),
        (1, "asV".into())
    );
    assert_eq!(type_keys(&mut runtime, "alue"), InputEffect::PassThrough);
    runtime.process(Input::Boundary(BoundaryKind::Space));
    type_keys(&mut runtime, "hello");
    assert_eq!(runtime.composing_text(), "hello");
    runtime.process(Input::Boundary(BoundaryKind::Space));
    assert_eq!(replacement(type_keys(&mut runtime, "aS")), (1, "á".into()));
    runtime.process(Input::Boundary(BoundaryKind::Space));
    type_keys(&mut runtime, "Chafo");
    assert_eq!(runtime.composing_text(), "Chào");
}

#[test]
fn punctuation_continuations_and_exact_matches_take_priority_over_smart_restore() {
    for trigger in ["dc_as", "@as", "/as"] {
        let mut runtime = smart_session(&[(trigger, "continued")]);
        assert_eq!(type_keys(&mut runtime, trigger), InputEffect::PassThrough);
        assert_eq!(runtime.visible_token(), trigger);
        assert_eq!(
            replacement(runtime.process(Input::Boundary(BoundaryKind::Tab))),
            (trigger.len(), "continued".into())
        );
    }

    let mut runtime = smart_session(&[("btw", "by the way")]);
    assert_eq!(
        replacement(type_keys(&mut runtime, "btw/")),
        (3, "by the way".into())
    );
    assert_eq!(replacement(type_keys(&mut runtime, "as")), (1, "á".into()));

    let mut runtime = smart_session(&[("btw", "by the way"), ("/as", "seeded")]);
    assert_eq!(
        replacement(type_keys(&mut runtime, "btw/")),
        (3, "by the way".into())
    );
    assert_eq!(type_keys(&mut runtime, "as"), InputEffect::PassThrough);
    assert_eq!(
        replacement(runtime.process(Input::Boundary(BoundaryKind::Tab))),
        (3, "seeded".into())
    );
}

#[test]
fn restore_preserves_the_punctuation_seed_and_never_matches_a_restored_suffix() {
    let mut runtime = smart_session(&[("af@", "wrong suffix"), ("@as", "seeded")]);
    assert_eq!(
        replacement(type_keys(&mut runtime, "caf@")),
        (1, "af".into())
    );
    assert_eq!(runtime.visible_token(), "@");
    assert_eq!(type_keys(&mut runtime, "as"), InputEffect::PassThrough);
    assert_eq!(
        replacement(runtime.process(Input::Boundary(BoundaryKind::Enter))),
        (3, "seeded".into())
    );

    let mut runtime = smart_session(&[("af@", "wrong suffix")]);
    assert_eq!(
        replacement(type_keys(&mut runtime, "caf@")),
        (1, "af".into())
    );
    assert_eq!(
        runtime.process(Input::Boundary(BoundaryKind::Space)),
        InputEffect::PassThrough
    );
}

#[test]
fn expansions_use_visible_trigger_length_with_long_unicode_replacements() {
    let value = "đ🙂".repeat(512);
    assert_eq!(value.encode_utf16().count(), 1_536);
    for boundary in [
        BoundaryKind::Punctuation(','),
        BoundaryKind::Tab,
        BoundaryKind::Enter,
    ] {
        let mut runtime = smart_session(&[("dc", &value)]);
        type_keys(&mut runtime, "dc");
        assert_eq!(
            replacement(runtime.process(Input::Boundary(boundary))),
            (2, value.clone()),
            "{boundary:?}"
        );
        assert_eq!(runtime.visible_token(), "");
    }
}

#[test]
fn backspace_undoes_sentence_boundaries_before_capitalizing_the_next_word() {
    use BoundaryKind::{Enter, Punctuation, Space, Tab};
    use Input::{Backspace as Bs, Boundary, Character};
    let dot = Boundary(Punctuation('.'));
    let space = Boundary(Space);
    let enter = Boundary(Enter);
    let quote = Boundary(Punctuation('"'));
    let cases: &[(&str, &[Input], bool)] = &[
        ("deleted space", &[dot, space, Bs], false),
        ("retyped space", &[dot, space, Bs, space], true),
        ("deleted period", &[dot, Bs, space], false),
        ("one space left", &[dot, space, space, Bs], true),
        (
            "deleted word and space",
            &[dot, space, Character('b'), Bs, Bs],
            false,
        ),
        (
            "deleted word and one of two spaces",
            &[dot, space, space, Character('b'), Bs, Bs],
            true,
        ),
        ("deleted quote", &[dot, space, quote, Bs], true),
        ("quote before space", &[dot, quote, Bs, space], true),
        ("deleted enter", &[enter, Bs], false),
        ("deleted tab", &[enter, Boundary(Tab), Bs], true),
    ];
    for &(name, inputs, uppercase) in cases {
        let mut runtime = InputPipeline::<DirectAdapter>::new(InputConfig {
            auto_capitalize: true,
            ..InputConfig::default()
        })
        .unwrap();
        for &input in inputs {
            runtime.process(input);
        }
        let expected = if uppercase {
            InputEffect::CommitText("B".into())
        } else {
            InputEffect::PassThrough
        };
        assert_eq!(runtime.process(Character('b')), expected, "{name}");
    }
}
