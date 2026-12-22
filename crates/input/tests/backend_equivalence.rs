//! Contract tests for a suffix-edit host and a marked-text host.

use vibekey_composition::InputMethod::{SimpleTelex, Telex, Vni};
use vibekey_expansion::{ExpansionRule, ExpansionTable};
use vibekey_input::{
    BoundaryKind, ContextInvalidation, Input, InputConfig, InputEffect, InputPipeline,
};
use vibekey_settings::LanguageMode;

#[path = "support/direct.rs"]
mod direct;
#[path = "support/managed.rs"]
mod managed;

use direct::DirectAdapter;
use managed::{CompositionEffect, ManagedAdapter, ManagedOutput};

fn config() -> InputConfig {
    InputConfig {
        expansion_enabled: true,
        expansion_table: ExpansionTable::new(
            [
                ("as", "shortcut"),
                ("dc", "được🙂"),
                ("dc_as", "continued"),
                ("/as", "seeded"),
                ("@as", "address"),
                ("a1", "literal digit"),
            ]
            .map(|(trigger, value)| ExpansionRule::new(trigger, value).unwrap()),
        )
        .unwrap(),
        smart_restore: true,
        auto_capitalize: true,
        ..InputConfig::default()
    }
}

fn input(key: char) -> Input {
    match key {
        '\x08' => Input::Backspace,
        ' ' => Input::Boundary(BoundaryKind::Space),
        '\t' => Input::Boundary(BoundaryKind::Tab),
        '\n' => Input::Boundary(BoundaryKind::Enter),
        key if key.is_ascii_punctuation() => Input::Boundary(BoundaryKind::Punctuation(key)),
        key => Input::Character(key),
    }
}

fn forward_key(text: &mut String, key: char) {
    if key == '\x08' {
        text.pop();
    } else {
        text.push(key);
    }
}

fn apply_direct(text: &mut String, effect: InputEffect, physical_key: Option<char>) {
    let forward = matches!(effect, InputEffect::PassThrough)
        || physical_key.is_some_and(|key| matches!(input(key), Input::Boundary(_)));
    match effect {
        InputEffect::ReplaceSuffix {
            delete_utf16,
            insert,
        } => {
            let mut units: Vec<_> = text.encode_utf16().collect();
            let remaining = units.len().checked_sub(delete_utf16).unwrap();
            units.truncate(remaining);
            units.extend(insert.encode_utf16());
            *text = String::from_utf16(&units).unwrap();
        }
        InputEffect::CommitText(insert) => text.push_str(&insert),
        InputEffect::PassThrough | InputEffect::ResetPlatformComposition => {}
    }
    if let Some(key) = physical_key.filter(|_| forward) {
        forward_key(text, key);
    }
}

#[derive(Default)]
struct MarkedHost {
    committed: String,
    mark: Option<String>,
}

impl MarkedHost {
    fn apply(&mut self, output: ManagedOutput, physical_key: Option<char>) {
        for effect in output.effects {
            match effect {
                CompositionEffect::Start(text) => assert!(self.mark.replace(text).is_none()),
                CompositionEffect::Update(text) => *self.mark.as_mut().unwrap() = text,
                CompositionEffect::Commit(text) => {
                    assert!(self.mark.take().is_some());
                    self.committed.push_str(&text);
                }
                CompositionEffect::Cancel => assert!(self.mark.take().is_some()),
                CompositionEffect::Abandon => self.lose_mark(),
            }
        }
        if let Some(key) = physical_key.filter(|_| output.pass_through) {
            assert!(
                self.mark.is_none(),
                "forwarding {key:?} inside an active mark"
            );
            forward_key(&mut self.committed, key);
        }
    }

    fn visible(&self) -> String {
        format!("{}{}", self.committed, self.mark.as_deref().unwrap_or(""))
    }

    fn lose_mark(&mut self) {
        if let Some(text) = self.mark.take() {
            self.committed.push_str(&text);
        }
    }
}

#[test]
fn failed_punctuation_delivery_never_replays_a_commit_or_a_seed() {
    for (applied, visible) in [(0, "dc"), (1, "được🙂")] {
        let mut session = InputPipeline::<ManagedAdapter>::new(config()).unwrap();
        let mut host = MarkedHost::default();
        for key in ['d', 'c'] {
            host.apply(session.process(input(key)), Some(key));
        }
        // The host may reject the commit or accept it and fail to open the next mark.
        let mut output = session.process(input('/'));
        assert_eq!(
            output.effects,
            [
                CompositionEffect::Commit("được🙂".into()),
                CompositionEffect::Start("/".into()),
            ]
        );
        output.effects.truncate(applied);
        host.apply(output, None);
        let failure = Input::ContextInvalidated(ContextInvalidation::PartialOutput);
        host.apply(session.process(failure), None);
        assert_eq!(host.committed, visible);
        for key in ['a', 's', ' '] {
            host.apply(session.process(input(key)), Some(key));
        }
        assert_eq!(host.committed, format!("{visible}á "));
    }
}

#[test]
fn backends_display_the_same_telex_text_after_each_event() {
    for (name, keys, expected) in [
        ("Telex", "vieejt ", "việt "),
        ("pending compose at commit", "as", "á"),
        ("visible token", "as ", "á "),
        ("restore expansion", "as\x1b ", "shortcut "),
        ("punctuation continuation", "dc_as\t", "continued\t"),
        ("punctuation seed", "dc/as\t", "được🙂seeded\t"),
        ("smart restore marker", "caf@as\n", "cafaddress\n"),
        ("smart restore camel case", "asValue ", "asValue "),
        ("smart restore marker deletion", "af@\x08as ", "afá "),
        ("capitalization", ". as ", ". Á "),
        ("capitalization after deletion", "\na\x08as ", "\nÁ "),
        ("composition backspace", "as\x08as ", "á "),
    ] {
        compare_backends(config(), name, keys, expected);
    }
}

#[test]
fn backends_agree_in_other_typing_modes() {
    use LanguageMode::{English, Vietnamese};
    for (name, method, language_mode, keys, expected) in [
        ("Simple Telex", SimpleTelex, Vietnamese, "chafo\t", "chào\t"),
        ("VNI", Vni, Vietnamese, "a1\n", "á\n"),
        (
            "English expansion",
            Telex,
            English,
            "\nas dc ",
            "\nshortcut được🙂 ",
        ),
        (
            "English punctuation",
            Telex,
            English,
            "dc_as\t",
            "continued\t",
        ),
    ] {
        let mut config = config();
        config.engine.input_method = method;
        config.language_mode = language_mode;
        compare_backends(config, name, keys, expected);
    }
}

#[test]
fn backends_agree_when_expansion_is_disabled() {
    use LanguageMode::{English, Vietnamese};
    for (name, language_mode, keys, expected) in [
        ("Telex", Vietnamese, "as as", "á á"),
        ("raw restore", Vietnamese, "as\x1b ", "as "),
        ("no-op raw restore", Vietnamese, "a\x1bs ", "as "),
        ("committed backspace", Vietnamese, "as \x08\x08", ""),
        ("English pass-through", English, "as\x1b\x08", "a"),
    ] {
        compare_backends(
            InputConfig {
                language_mode,
                ..InputConfig::default()
            },
            name,
            keys,
            expected,
        );
    }
}

fn compare_backends(config: InputConfig, name: &str, keys: &str, expected: &str) {
    let mut direct = InputPipeline::<DirectAdapter>::new(config.clone()).unwrap();
    let mut managed = InputPipeline::<ManagedAdapter>::new(config).unwrap();
    let prefix = "host🙂: ";
    let mut text = prefix.to_owned();
    let mut host = MarkedHost {
        committed: prefix.to_owned(),
        ..MarkedHost::default()
    };

    for (index, key) in keys.chars().enumerate() {
        if key == '\x1b' {
            match (direct.try_restore_raw(), managed.try_restore_raw()) {
                (Some(effect), Some(output)) => {
                    apply_direct(&mut text, effect, None);
                    assert!(!output.pass_through, "{name}");
                    host.apply(output, None);
                }
                (None, None) => {}
                (direct, managed) => panic!("{name}: restore differs: {direct:?}, {managed:?}"),
            }
        } else {
            apply_direct(&mut text, direct.process(input(key)), Some(key));
            host.apply(managed.process(input(key)), Some(key));
        }
        assert_eq!(host.visible(), text, "{name}, event {index} ({key:?})");
        assert!(host.committed.starts_with(prefix), "{name}, event {index}");
    }
    host.apply(managed.commit(), None);
    assert_eq!(host.mark, None, "{name}");
    assert_eq!(host.committed, format!("{prefix}{expected}"), "{name}");
    assert_eq!(host.committed, text, "{name}");
}

#[test]
fn backends_keep_ineligible_vni_digits_literal() {
    let mut config = config();
    config.engine.input_method = Vni;
    let mut direct = InputPipeline::<DirectAdapter>::new(config.clone()).unwrap();
    let mut managed = InputPipeline::<ManagedAdapter>::new(config).unwrap();
    let mut text = String::new();
    let mut host = MarkedHost::default();

    apply_direct(&mut text, direct.process(input('a')), Some('a'));
    host.apply(managed.process(input('a')), Some('a'));
    apply_direct(&mut text, direct.observe_literal('1'), Some('1'));
    host.apply(managed.observe_literal('1'), Some('1'));
    assert_eq!(host.visible(), text);
    assert_eq!(text, "a1");
    apply_direct(&mut text, direct.process(input(' ')), Some(' '));
    host.apply(managed.process(input(' ')), Some(' '));
    assert_eq!(host.committed, text);
    assert_eq!(text, "literal digit ");
}

#[test]
fn managed_sessions_keep_marks_local_and_distinguish_endings() {
    let mut left = InputPipeline::<ManagedAdapter>::new(config()).unwrap();
    let mut right = InputPipeline::<ManagedAdapter>::new(config()).unwrap();
    let mut left_host = MarkedHost {
        committed: "left🙂 ".into(),
        ..MarkedHost::default()
    };
    let mut right_host = MarkedHost {
        committed: "right🙂 ".into(),
        ..MarkedHost::default()
    };

    let start = left.process(input('a'));
    assert_eq!(start.effects, [CompositionEffect::Start("a".into())]);
    left_host.apply(start, Some('a'));
    right_host.apply(right.process(input('a')), Some('a'));
    let update = left.process(input('s'));
    assert_eq!(update.effects, [CompositionEffect::Update("á".into())]);
    left_host.apply(update, Some('s'));
    assert_eq!(left_host.committed, "left🙂 ");
    assert_eq!(right_host.visible(), "right🙂 a");

    let commit = left.process(input(' '));
    assert_eq!(commit.effects, [CompositionEffect::Commit("á".into())]);
    assert!(commit.pass_through);
    left_host.apply(commit, Some(' '));
    assert_eq!(left_host.committed, "left🙂 á ");

    let cancel = right.cancel();
    assert_eq!(cancel.effects, [CompositionEffect::Cancel]);
    right_host.apply(cancel, None);
    assert_eq!(right_host.visible(), "right🙂 ");

    // The host ended the mark before reporting that the old context was lost.
    left_host.apply(left.process(input('a')), Some('a'));
    left_host.lose_mark();
    let abandon = left.process(Input::ContextInvalidated(ContextInvalidation::Foreground));
    assert_eq!(abandon.effects, [CompositionEffect::Abandon]);
    left_host.apply(abandon, None);
    assert_eq!(left_host.committed, "left🙂 á a");
    assert!(left.try_restore_raw().is_none());

    left_host.apply(left.process(input('s')), Some('s'));
    left_host.apply(left.process(input(' ')), Some(' '));
    assert_eq!(left_host.committed, "left🙂 á as ");
    right_host.apply(right.process(input('s')), Some('s'));
    right_host.apply(right.commit(), None);
    assert_eq!(right_host.committed, "right🙂 s");
}

#[test]
fn managed_mode_and_config_changes_release_the_old_mark_and_token() {
    let mut session = InputPipeline::<ManagedAdapter>::new(config()).unwrap();
    let mut host = MarkedHost::default();

    host.apply(session.process(input('a')), Some('a'));
    assert_eq!(host.mark.as_deref(), Some("a"));
    let output = session.set_language_mode(LanguageMode::English);
    assert_eq!(output.effects, [CompositionEffect::Abandon]);
    host.apply(output, None);
    assert_eq!(host.mark, None);
    for key in ['s', ' '] {
        host.apply(session.process(input(key)), Some(key));
    }
    assert_eq!(host.committed, "as ");

    for key in ['d', 'c'] {
        host.apply(session.process(input(key)), Some(key));
    }
    assert_eq!(host.mark.as_deref(), Some("dc"));
    let mut config = config();
    config.engine.input_method = Vni;
    let output = session.reconfigure(config).unwrap();
    assert_eq!(output.effects, [CompositionEffect::Abandon]);
    host.apply(output, None);
    assert_eq!(host.mark, None);

    for key in [' ', 'a', '1', ' '] {
        host.apply(session.process(input(key)), Some(key));
    }
    assert_eq!(host.mark, None);
    assert_eq!(host.committed, "as dc á ");
}
