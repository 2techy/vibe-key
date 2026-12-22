//! Static Vietnamese syllable rules and allocation-free lookup helpers.

use crate::buffer::Letter;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ToneTarget {
    First,
    Middle,
    Last,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FinalPolicy {
    Standard,
    OpenOnly,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct NucleusRule {
    pub(crate) text: &'static str,
    pub(crate) tone_target: ToneTarget,
    pub(crate) traditional_override: Option<ToneTarget>,
    pub(crate) final_policy: FinalPolicy,
}

const fn rule(
    text: &'static str,
    tone_target: ToneTarget,
    final_policy: FinalPolicy,
) -> NucleusRule {
    NucleusRule {
        text,
        tone_target,
        traditional_override: None,
        final_policy,
    }
}

const fn placement_rule(
    text: &'static str,
    modern: ToneTarget,
    traditional: ToneTarget,
    final_policy: FinalPolicy,
) -> NucleusRule {
    NucleusRule {
        text,
        tone_target: modern,
        traditional_override: Some(traditional),
        final_policy,
    }
}

const STANDARD: FinalPolicy = FinalPolicy::Standard;
const OPEN: FinalPolicy = FinalPolicy::OpenOnly;

pub(crate) static NUCLEUS_RULES: &[NucleusRule] = &[
    rule("a", ToneTarget::First, STANDARD),
    rule("ă", ToneTarget::First, STANDARD),
    rule("â", ToneTarget::First, STANDARD),
    rule("e", ToneTarget::First, STANDARD),
    rule("ê", ToneTarget::First, STANDARD),
    rule("i", ToneTarget::First, STANDARD),
    rule("o", ToneTarget::First, STANDARD),
    rule("ô", ToneTarget::First, STANDARD),
    rule("ơ", ToneTarget::First, STANDARD),
    rule("u", ToneTarget::First, STANDARD),
    rule("ư", ToneTarget::First, STANDARD),
    rule("y", ToneTarget::First, STANDARD),
    rule("ai", ToneTarget::First, OPEN),
    rule("ao", ToneTarget::First, OPEN),
    rule("au", ToneTarget::First, OPEN),
    rule("ay", ToneTarget::First, OPEN),
    rule("âu", ToneTarget::First, OPEN),
    rule("ây", ToneTarget::First, OPEN),
    rule("eo", ToneTarget::First, OPEN),
    rule("êu", ToneTarget::First, OPEN),
    rule("ia", ToneTarget::First, OPEN),
    rule("iê", ToneTarget::Last, STANDARD),
    rule("iu", ToneTarget::First, OPEN),
    placement_rule("oa", ToneTarget::Last, ToneTarget::First, STANDARD),
    rule("oă", ToneTarget::Last, STANDARD),
    placement_rule("oe", ToneTarget::Last, ToneTarget::First, STANDARD),
    rule("oi", ToneTarget::First, OPEN),
    rule("ôi", ToneTarget::First, OPEN),
    rule("ơi", ToneTarget::First, OPEN),
    rule("ua", ToneTarget::First, STANDARD),
    rule("uâ", ToneTarget::Last, STANDARD),
    rule("uê", ToneTarget::Last, STANDARD),
    rule("ui", ToneTarget::First, OPEN),
    rule("uo", ToneTarget::Last, STANDARD),
    rule("uô", ToneTarget::Last, STANDARD),
    rule("uơ", ToneTarget::Last, OPEN),
    rule("ưa", ToneTarget::First, OPEN),
    rule("ưi", ToneTarget::First, OPEN),
    rule("ươ", ToneTarget::Last, STANDARD),
    rule("ưu", ToneTarget::First, OPEN),
    placement_rule("uy", ToneTarget::Last, ToneTarget::First, STANDARD),
    rule("yê", ToneTarget::Last, STANDARD),
    rule("iêu", ToneTarget::Middle, OPEN),
    rule("yêu", ToneTarget::Middle, OPEN),
    rule("oai", ToneTarget::Middle, OPEN),
    rule("oao", ToneTarget::Middle, OPEN),
    rule("oay", ToneTarget::Middle, OPEN),
    rule("oeo", ToneTarget::Middle, OPEN),
    rule("uây", ToneTarget::Middle, OPEN),
    rule("uôi", ToneTarget::Middle, OPEN),
    rule("uya", ToneTarget::Middle, OPEN),
    rule("ươi", ToneTarget::Middle, OPEN),
    rule("ươu", ToneTarget::Middle, OPEN),
    rule("uyê", ToneTarget::Last, STANDARD),
    rule("uyu", ToneTarget::Middle, OPEN),
    rule("uêu", ToneTarget::Middle, OPEN),
];

fn base_vowel(ch: char) -> char {
    match ch {
        'ă' | 'â' => 'a',
        'ê' => 'e',
        'ô' | 'ơ' => 'o',
        'ư' => 'u',
        _ => ch,
    }
}

fn shaped_rule_matches_plain_nucleus(rule_text: &str, nucleus: &str) -> bool {
    rule_text.chars().map(base_vowel).eq(nucleus.chars())
}

pub(crate) fn find_nucleus_rule(text: &str) -> Option<&'static NucleusRule> {
    NUCLEUS_RULES.iter().find(|rule| rule.text == text)
}

/// Finds the complete rule for a nucleus whose vowel shape is still pending.
///
/// Exact lookup must run first so plain nuclei such as `ua`, `oa`, and `uo`
/// retain their own tone and final policies.
pub(crate) fn find_pending_shape_rule(
    nucleus: &str,
    final_text: &str,
) -> Option<&'static NucleusRule> {
    NUCLEUS_RULES.iter().find(|rule| {
        rule.text != nucleus
            && shaped_rule_matches_plain_nucleus(rule.text, nucleus)
            && (valid_final(final_text, rule.final_policy)
                || valid_final_prefix(final_text, rule.final_policy))
    })
}

pub(crate) fn initial_base(letter: &Letter) -> char {
    if letter.base == 'd' && letter.stroked {
        'đ'
    } else {
        letter.base
    }
}

pub(crate) fn valid_initial(initial: &str) -> bool {
    matches!(
        initial,
        "" | "b"
            | "c"
            | "ch"
            | "d"
            | "đ"
            | "g"
            | "gh"
            | "gi"
            | "h"
            | "k"
            | "kh"
            | "l"
            | "m"
            | "n"
            | "ng"
            | "ngh"
            | "nh"
            | "p"
            | "ph"
            | "qu"
            | "r"
            | "s"
            | "t"
            | "th"
            | "tr"
            | "v"
            | "x"
    )
}

pub(crate) fn valid_initial_prefix(initial: &str) -> bool {
    !initial.is_empty() && (initial == "q" || valid_initial(initial))
}

pub(crate) fn valid_spelling(initial: &str, nucleus: &str) -> bool {
    let Some(first) = nucleus.chars().next() else {
        return false;
    };
    match initial {
        "c" => !matches!(first, 'e' | 'ê' | 'i' | 'y'),
        "k" => matches!(first, 'e' | 'ê' | 'i' | 'y'),
        "g" => !matches!(first, 'e' | 'ê'),
        "gh" => matches!(first, 'e' | 'ê' | 'i'),
        "ng" => !matches!(first, 'e' | 'ê' | 'i'),
        "ngh" => matches!(first, 'e' | 'ê' | 'i'),
        _ => true,
    }
}

pub(crate) fn valid_final(final_text: &str, policy: FinalPolicy) -> bool {
    if final_text.is_empty() {
        return true;
    }
    policy == FinalPolicy::Standard
        && matches!(final_text, "c" | "ch" | "m" | "n" | "ng" | "nh" | "p" | "t")
}

pub(crate) fn valid_final_prefix(final_text: &str, policy: FinalPolicy) -> bool {
    policy == FinalPolicy::Standard && matches!(final_text, "c" | "n")
}
