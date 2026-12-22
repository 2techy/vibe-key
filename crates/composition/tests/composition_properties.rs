//! Deterministic generated checks for public edit and lifecycle invariants.

use vibekey_composition::{
    Engine, EngineConfig, EngineInput, InputMethod, OutputAction, TonePlacement,
};

pub(super) const METHODS: [InputMethod; 3] = [
    InputMethod::Telex,
    InputMethod::SimpleTelex,
    InputMethod::Vni,
];
pub(super) const PLACEMENTS: [TonePlacement; 2] =
    [TonePlacement::Traditional, TonePlacement::Modern];

pub(super) fn configs() -> impl Iterator<Item = EngineConfig> {
    METHODS.into_iter().flat_map(|input_method| {
        PLACEMENTS
            .into_iter()
            .map(move |tone_placement| EngineConfig {
                input_method,
                tone_placement,
            })
    })
}

pub(super) fn apply_action(document: &mut Vec<char>, input: EngineInput, action: &OutputAction) {
    match action {
        OutputAction::PassThrough => match input {
            EngineInput::Character(key) => document.push(key),
            EngineInput::Backspace => {
                document.pop();
            }
            EngineInput::RestoreRaw | EngineInput::Reset => {}
        },
        OutputAction::Replace { delete_count, text }
        | OutputAction::Restore { delete_count, text } => {
            assert!(*delete_count <= document.len(), "{input:?}: {action:?}");
            let unchanged = document.len() - delete_count;
            if *delete_count > 0 && !text.is_empty() {
                assert_ne!(
                    document.get(unchanged).copied(),
                    text.chars().next(),
                    "{input:?}: {action:?} rewrites a common prefix"
                );
            }
            document.truncate(unchanged);
            document.extend(text.chars());
        }
        OutputAction::ClearBuffer => {}
    }
}

fn type_keys(engine: &mut Engine, document: &mut Vec<char>, keys: &str) {
    for key in keys.chars() {
        let input = EngineInput::Character(key);
        apply_action(document, input, &engine.process(input));
    }
}

struct Generator(u64);

impl Generator {
    fn next(&mut self) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 32) as usize
    }
}

const BOUNDARIES: [char; 8] = [' ', '.', '\n', '†', '🧪', 'ư', '\u{0301}', '中'];

fn generated_input(random: &mut Generator) -> (EngineInput, bool) {
    const KEYS: &[u8] = b"aabbcddeefgghhiijklnnooopqrrsstuuuvwxyyzz0123456789";
    match random.next() % 32 {
        0..=3 => (EngineInput::Backspace, false),
        4 => (EngineInput::RestoreRaw, true),
        5 => (EngineInput::Reset, true),
        6 => {
            let key = BOUNDARIES[random.next() % BOUNDARIES.len()];
            (EngineInput::Character(key), true)
        }
        _ => {
            let key = char::from(KEYS[random.next() % KEYS.len()]);
            let key = if random.next().is_multiple_of(4) {
                key.to_ascii_uppercase()
            } else {
                key
            };
            (EngineInput::Character(key), false)
        }
    }
}

fn check_visible_suffix(active: &str, document: &[char], context: impl std::fmt::Debug) {
    let count = active.chars().count();
    assert!(count <= 32 && count <= document.len(), "{context:?}");
    assert!(
        document[document.len() - count..]
            .iter()
            .copied()
            .eq(active.chars()),
        "{context:?}: {active:?} is not the visible suffix"
    );
}

fn check_generated_edits(config: EngineConfig, seed: u64) {
    let mut random = Generator(seed * 0x9e37_79b9);
    let mut engine = Engine::new(config).unwrap();
    let mut fresh_at_boundary = Engine::new(config).unwrap();
    let mut document = Vec::new();

    for step in 0..256 {
        let (input, boundary) = generated_input(&mut random);
        let context = (config, seed, step, input);
        let active_len = engine.composing_text().chars().count();
        let action = engine.process(input);
        assert_eq!(action, fresh_at_boundary.process(input), "{context:?}");
        if let OutputAction::Replace { delete_count, .. }
        | OutputAction::Restore { delete_count, .. } = action
        {
            assert!(delete_count <= active_len, "{context:?}: {action:?}");
        }
        apply_action(&mut document, input, &action);

        let active = engine.composing_text();
        assert_eq!(active, fresh_at_boundary.composing_text(), "{context:?}");
        assert_eq!(engine.is_composing(), !active.is_empty(), "{context:?}");
        check_visible_suffix(&active, &document, context);

        if boundary {
            assert!(active.is_empty(), "{context:?}");
            fresh_at_boundary = Engine::new(config).unwrap();
        }
    }
}

#[test]
fn generated_edits_preserve_the_document_and_are_deterministic_after_resets() {
    for config in configs() {
        for seed in 1..=32 {
            check_generated_edits(config, seed);
        }
    }
}

#[test]
fn overflow_preserves_prior_visible_text_and_starts_a_fresh_word() {
    for input_method in METHODS {
        let config = EngineConfig {
            input_method,
            ..EngineConfig::default()
        };
        let mut engine = Engine::new(config).unwrap();
        let mut document = vec!['🧪', 'ệ', '│'];
        let prefix_len = document.len();

        for _ in 0..3 {
            type_keys(&mut engine, &mut document, &"n".repeat(32));
            assert_eq!(engine.composing_text(), "n".repeat(32));
            type_keys(&mut engine, &mut document, "n");
            assert!(!engine.is_composing());
        }
        assert!(
            document[prefix_len..]
                .iter()
                .copied()
                .eq("n".repeat(99).chars())
        );

        let probe = if input_method == InputMethod::Vni {
            "a1"
        } else {
            "as"
        };
        type_keys(&mut engine, &mut document, probe);
        assert_eq!(engine.composing_text(), "á");
        assert_eq!(document.pop(), Some('á'));
        assert!(
            document
                .into_iter()
                .eq(format!("🧪ệ│{}", "n".repeat(99)).chars())
        );
    }
}

#[test]
fn equivalent_modifier_orders_and_word_boundaries_across_methods() {
    for (telex_orders, vni_orders, expected) in [
        (["quaasn", "quaans"], ["qua61n", "quan61"], "quấn"),
        (["quafo", "quaof"], ["qua2o", "quao2"], "quào"),
        (["gieset", "gieets"], ["gie16t", "giet61"], "giết"),
        (["ddoofng", "dongdfo"], ["d9o26ng", "dong926"], "đồng"),
    ] {
        for input_method in METHODS {
            let mut engine = Engine::new(EngineConfig {
                input_method,
                ..EngineConfig::default()
            })
            .unwrap();
            let orders = if input_method == InputMethod::Vni {
                vni_orders
            } else {
                telex_orders
            };
            let mut document = Vec::new();
            type_keys(&mut engine, &mut document, orders[0]);
            type_keys(&mut engine, &mut document, " ");
            type_keys(&mut engine, &mut document, orders[1]);
            assert!(
                document
                    .iter()
                    .copied()
                    .eq(format!("{expected} {expected}").chars()),
                "{input_method:?} {orders:?} yielded {:?}",
                document.iter().collect::<String>()
            );
        }
    }
}
