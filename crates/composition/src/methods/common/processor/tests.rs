use crate::{
    buffer::{Buffer, Letter},
    composition::CompositionOutcome,
    config::TonePlacement,
    processor::{CompositionTrace, MethodProcessor, ReplayData},
    unicode::Tone,
};

use super::{
    super::{
        command::MethodCommand,
        policy::{MethodRules, StandaloneShapePolicy},
    },
    CompositionProcessor,
};

#[derive(Clone, Copy)]
struct TestRules {
    standalone_shape: StandaloneShapePolicy,
}

impl MethodRules for TestRules {
    fn accepts(self, ch: char) -> bool {
        ch.is_ascii_alphabetic()
    }

    fn command(self, trigger: char) -> MethodCommand {
        match trigger {
            'a' | 'e' | 'o' => MethodCommand::Circumflex(trigger),
            'd' => MethodCommand::Stroke,
            'w' => MethodCommand::HornOrBreve,
            's' => MethodCommand::Tone(Tone::Acute),
            'f' => MethodCommand::Tone(Tone::Grave),
            'r' => MethodCommand::Tone(Tone::Hook),
            'x' => MethodCommand::Tone(Tone::Tilde),
            'j' => MethodCommand::Tone(Tone::Dot),
            'z' => MethodCommand::RemoveTone,
            _ => MethodCommand::Literal(trigger),
        }
    }

    fn standalone_policy(self) -> StandaloneShapePolicy {
        self.standalone_shape
    }

    fn is_modifier_boundary(self, _ch: char) -> bool {
        false
    }

    fn allows_incomplete_horn_pair(self) -> bool {
        false
    }

    fn should_promote_horn(self, initial: &[Letter]) -> bool {
        let matches = |expected: &[char]| {
            initial.len() == expected.len()
                && initial
                    .iter()
                    .zip(expected)
                    .all(|(letter, expected)| letter.base == *expected)
        };
        !matches(&['h'])
            && !matches(&['k', 'h'])
            && !matches(&['t', 'h'])
            && initial.first().is_none_or(|letter| letter.base != 'q')
    }
}

struct ReplayCase {
    name: &'static str,
    keys: &'static str,
    policy: StandaloneShapePolicy,
    expected: &'static str,
    outcome: CompositionOutcome,
}

const REPLAY_CASES: &[ReplayCase] = &[
    ReplayCase {
        name: "uow horn order",
        keys: "uow",
        policy: StandaloneShapePolicy::ConvertToUWithHorn,
        expected: "ươ",
        outcome: CompositionOutcome::Transformed,
    },
    ReplayCase {
        name: "uwo horn order",
        keys: "uwo",
        policy: StandaloneShapePolicy::ConvertToUWithHorn,
        expected: "ươ",
        outcome: CompositionOutcome::Transformed,
    },
    ReplayCase {
        name: "word with uow",
        keys: "dduowcj",
        policy: StandaloneShapePolicy::ConvertToUWithHorn,
        expected: "được",
        outcome: CompositionOutcome::Transformed,
    },
    ReplayCase {
        name: "word with uwo",
        keys: "dduwocj",
        policy: StandaloneShapePolicy::ConvertToUWithHorn,
        expected: "được",
        outcome: CompositionOutcome::Transformed,
    },
    ReplayCase {
        name: "tone after uow",
        keys: "truowngf",
        policy: StandaloneShapePolicy::ConvertToUWithHorn,
        expected: "trường",
        outcome: CompositionOutcome::Transformed,
    },
    ReplayCase {
        name: "tone after uwo",
        keys: "truwongf",
        policy: StandaloneShapePolicy::ConvertToUWithHorn,
        expected: "trường",
        outcome: CompositionOutcome::Transformed,
    },
    ReplayCase {
        name: "shape transform",
        keys: "aa",
        policy: StandaloneShapePolicy::ConvertToUWithHorn,
        expected: "â",
        outcome: CompositionOutcome::Transformed,
    },
    ReplayCase {
        name: "repeated shape restore",
        keys: "aaa",
        policy: StandaloneShapePolicy::ConvertToUWithHorn,
        expected: "aa",
        outcome: CompositionOutcome::Restored,
    },
    ReplayCase {
        name: "shape after restore",
        keys: "aaaa",
        policy: StandaloneShapePolicy::ConvertToUWithHorn,
        expected: "aaa",
        outcome: CompositionOutcome::Literal,
    },
    ReplayCase {
        name: "tone transform",
        keys: "as",
        policy: StandaloneShapePolicy::ConvertToUWithHorn,
        expected: "á",
        outcome: CompositionOutcome::Transformed,
    },
    ReplayCase {
        name: "remove tone preserves shape",
        keys: "aasz",
        policy: StandaloneShapePolicy::ConvertToUWithHorn,
        expected: "â",
        outcome: CompositionOutcome::Transformed,
    },
    ReplayCase {
        name: "inapplicable remove tone preserves shape and trigger",
        keys: "aaz",
        policy: StandaloneShapePolicy::ConvertToUWithHorn,
        expected: "âz",
        outcome: CompositionOutcome::Literal,
    },
    ReplayCase {
        name: "repeated tone restore",
        keys: "ass",
        policy: StandaloneShapePolicy::ConvertToUWithHorn,
        expected: "as",
        outcome: CompositionOutcome::Restored,
    },
    ReplayCase {
        name: "tone after restore",
        keys: "asss",
        policy: StandaloneShapePolicy::ConvertToUWithHorn,
        expected: "ass",
        outcome: CompositionOutcome::Literal,
    },
    ReplayCase {
        name: "repeated overridden tone clears tone history",
        keys: "asff",
        policy: StandaloneShapePolicy::ConvertToUWithHorn,
        expected: "af",
        outcome: CompositionOutcome::Restored,
    },
    ReplayCase {
        name: "circumflex replaces breve",
        keys: "aawa",
        policy: StandaloneShapePolicy::ConvertToUWithHorn,
        expected: "â",
        outcome: CompositionOutcome::Transformed,
    },
    ReplayCase {
        name: "circumflex replaces horn",
        keys: "oowo",
        policy: StandaloneShapePolicy::ConvertToUWithHorn,
        expected: "ô",
        outcome: CompositionOutcome::Transformed,
    },
    ReplayCase {
        name: "standard standalone w",
        keys: "w",
        policy: StandaloneShapePolicy::ConvertToUWithHorn,
        expected: "ư",
        outcome: CompositionOutcome::Transformed,
    },
    ReplayCase {
        name: "simple standalone w",
        keys: "w",
        policy: StandaloneShapePolicy::KeepLiteral,
        expected: "w",
        outcome: CompositionOutcome::Literal,
    },
    ReplayCase {
        name: "simple uw",
        keys: "uw",
        policy: StandaloneShapePolicy::KeepLiteral,
        expected: "ư",
        outcome: CompositionOutcome::Transformed,
    },
    ReplayCase {
        name: "simple uow",
        keys: "uow",
        policy: StandaloneShapePolicy::KeepLiteral,
        expected: "ươ",
        outcome: CompositionOutcome::Transformed,
    },
    ReplayCase {
        name: "simple uwo",
        keys: "uwo",
        policy: StandaloneShapePolicy::KeepLiteral,
        expected: "ươ",
        outcome: CompositionOutcome::Transformed,
    },
];

#[test]
fn replay_cases() {
    for case in REPLAY_CASES {
        let actual = compose(
            case.keys,
            TestRules {
                standalone_shape: case.policy,
            },
        );
        assert_eq!(
            actual,
            (case.expected.to_owned(), case.outcome),
            "{}",
            case.name
        );
    }
}

fn compose(keys: &str, rules: TestRules) -> (String, CompositionOutcome) {
    let mut processor = CompositionProcessor::new(rules);
    let mut target = Buffer::new();
    let raw = keys.chars().collect::<Vec<_>>();
    let outcome = processor.compose_into(
        ReplayData {
            raw_inputs: &raw,
            buffer: &mut target,
            trace: &mut CompositionTrace::new(),
            literal_only_indices: &mut Vec::new(),
        },
        TonePlacement::Modern,
    );
    (target.render(), outcome)
}
