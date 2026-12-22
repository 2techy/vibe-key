//! Independent spelling fixtures for the public composition pipeline.

use std::collections::BTreeSet;

use vibekey_composition::{
    Engine, EngineConfig, EngineInput, InputMethod, OutputAction, TonePlacement,
};

use super::properties::{apply_action, configs};

const WORDS: &str = include_str!("vietnamese_golden.txt");

// Rows contain the unmarked vowel followed by acute, grave, hook, tilde, and
// dot forms. This fixture encoder knows only the key maps, not phonology.
const VOWELS: [&str; 12] = [
    "aáàảãạ",
    "ăắằẳẵặ",
    "âấầẩẫậ",
    "eéèẻẽẹ",
    "êếềểễệ",
    "iíìỉĩị",
    "oóòỏõọ",
    "ôốồổỗộ",
    "ơớờởỡợ",
    "uúùủũụ",
    "ưứừửữự",
    "yýỳỷỹỵ",
];

const TELEX_TONES: [&str; 6] = ["", "s", "f", "r", "x", "j"];
const VNI_TONES: [&str; 6] = ["", "1", "2", "3", "4", "5"];
const SHAPES: [(char, &str, &str); 7] = [
    ('ă', "aw", "a8"),
    ('â', "aa", "a6"),
    ('ê', "ee", "e6"),
    ('ô', "oo", "o6"),
    ('ơ', "ow", "o7"),
    ('ư', "uw", "u7"),
    ('đ', "dd", "d9"),
];

fn split_mark(letter: char) -> (char, usize) {
    for row in VOWELS {
        if let Some(tone) = row.chars().position(|form| form == letter) {
            return (row.chars().next().unwrap(), tone);
        }
    }
    (letter, 0)
}

fn append_keys(keys: &mut String, spelling: &str, uppercase: bool) {
    if uppercase {
        keys.extend(spelling.chars().map(|key| key.to_ascii_uppercase()));
    } else {
        keys.push_str(spelling);
    }
}

fn append_letter(keys: &mut String, base: char, uppercase: bool, method: InputMethod) {
    let mut utf8 = [0; 4];
    let unmodified: &str = base.encode_utf8(&mut utf8);
    let spelling =
        SHAPES
            .iter()
            .find(|shape| shape.0 == base)
            .map_or(unmodified, |&(_, telex, vni)| match method {
                InputMethod::Vni => vni,
                _ => telex,
            });
    append_keys(keys, spelling, uppercase);
}

fn encode_spelling(word: &str, method: InputMethod) -> String {
    let vni = method == InputMethod::Vni;
    let mut spelling = word
        .chars()
        .map(|letter| {
            let (base, tone) = split_mark(letter.to_lowercase().next().unwrap());
            (base, tone, letter.is_uppercase())
        })
        .peekable();
    let mut keys = String::new();
    let mut word_tone = 0;

    while let Some((base, tone, uppercase)) = spelling.next() {
        if tone != 0 {
            assert_eq!(word_tone, 0, "{word} has two tone marks");
            word_tone = tone;
        }
        // One Telex w shapes the pair. VNI can enter the two horns separately.
        let base = match (method, base, spelling.peek()) {
            (InputMethod::Telex | InputMethod::SimpleTelex, 'ư', Some(('ơ', _, _))) => 'u',
            _ => base,
        };
        append_letter(&mut keys, base, uppercase, method);
    }

    let tone_keys = if vni { VNI_TONES } else { TELEX_TONES };
    append_keys(
        &mut keys,
        tone_keys[word_tone],
        word.chars().all(char::is_uppercase),
    );
    keys
}

fn case_variants(word: &str) -> [String; 3] {
    let mut chars = word.chars();
    let mut titlecase = chars.next().unwrap().to_uppercase().collect::<String>();
    titlecase.push_str(chars.as_str());
    [word.to_owned(), titlecase, word.to_uppercase()]
}

fn spellings() -> Vec<(&'static str, &'static str)> {
    let mut seen = BTreeSet::new();
    WORDS
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .flat_map(str::split_whitespace)
        .map(|entry| {
            let (traditional, modern) = entry.split_once('/').unwrap_or((entry, entry));
            assert!(seen.insert(traditional), "duplicate spelling {traditional}");
            (traditional, modern)
        })
        .collect()
}

fn check_spelling(config: EngineConfig, keys: &str, expected: &str) -> Result<(), String> {
    let mut engine = Engine::new(config).unwrap();
    let mut document = Vec::new();
    for key in keys.chars() {
        let input = EngineInput::Character(key);
        apply_action(&mut document, input, &engine.process(input));
    }
    let visible = document.iter().collect::<String>();
    if visible != expected {
        return Err(format!("{config:?} {keys:?}: {visible:?} != {expected:?}"));
    }
    let input = EngineInput::RestoreRaw;
    let action = engine.process(input);
    if keys == expected {
        assert_eq!(action, OutputAction::ClearBuffer);
    } else {
        assert!(matches!(action, OutputAction::Restore { .. }), "{keys}");
    }
    apply_action(&mut document, input, &action);
    assert!(document.iter().copied().eq(keys.chars()), "{keys}");
    assert!(!engine.is_composing(), "{keys}");
    Ok(())
}

#[test]
fn vietnamese_golden_spellings_compose_and_restore_across_methods() {
    let mut sequences = BTreeSet::new();
    let mut failures = Vec::new();
    let mut checks = 0;
    for (traditional, modern) in spellings() {
        let variants = configs().flat_map(|config| {
            let word = match config.tone_placement {
                TonePlacement::Traditional => traditional,
                TonePlacement::Modern => modern,
            };
            case_variants(word).map(|expected| (config, expected))
        });
        for (config, expected) in variants {
            let keys = encode_spelling(&expected, config.input_method);
            failures.extend(check_spelling(config, &keys, &expected).err());
            sequences.insert(keys);
            checks += 1;
        }
    }
    assert!(
        failures.is_empty(),
        "{} failed corpus checks:\n{}",
        failures.len(),
        failures
            .iter()
            .take(80)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
    assert!(checks >= 4_000, "only {checks} composition checks");
    assert!(
        sequences.len() >= 2_000,
        "only {} input sequences",
        sequences.len()
    );
}
