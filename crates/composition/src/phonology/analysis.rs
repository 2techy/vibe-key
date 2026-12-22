//! Syllable analysis, validation, and tone-target resolution for the composing buffer.

use crate::{
    buffer::{Buffer, Letter},
    config::TonePlacement,
    unicode::{Tone, vowel_without_tone},
};

use super::rules::{
    NUCLEUS_RULES, NucleusRule, ToneTarget, find_nucleus_rule, find_pending_shape_rule,
    initial_base, valid_final, valid_final_prefix, valid_initial, valid_initial_prefix,
    valid_spelling,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Validation {
    Valid,
    ValidPrefix,
    Invalid,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SyllableAnalysis {
    first_vowel: usize,
    vowel_count: usize,
    rule: Option<&'static NucleusRule>,
    has_final: bool,
    checked_final: bool,
    validation: Validation,
}

impl SyllableAnalysis {
    pub(crate) fn validation(&self) -> Validation {
        self.validation
    }

    pub(crate) fn tone_position(&self, placement: TonePlacement) -> Option<usize> {
        let rule = self.rule?;
        let target = if rule.text == "ua" && self.has_final {
            ToneTarget::Last
        } else if self.has_final && rule.traditional_override.is_some() {
            rule.tone_target
        } else if placement == TonePlacement::Traditional {
            rule.traditional_override.unwrap_or(rule.tone_target)
        } else {
            rule.tone_target
        };

        let offset = match target {
            ToneTarget::First => 0,
            ToneTarget::Middle => self.vowel_count / 2,
            ToneTarget::Last => self.vowel_count - 1,
        };
        Some(self.first_vowel + offset)
    }

    pub(crate) fn allows_tone(&self, tone: Tone) -> bool {
        if self.rule.is_none() {
            return false;
        }
        if self.has_checked_final() {
            matches!(tone, Tone::Acute | Tone::Dot)
        } else {
            true
        }
    }

    pub(crate) fn is_valid_with_tone(&self, tone: Tone) -> bool {
        self.validation != Validation::Invalid && (tone == Tone::None || self.allows_tone(tone))
    }

    pub(crate) fn has_checked_final(&self) -> bool {
        self.checked_final
    }
}

pub(crate) fn analyze(buffer: &Buffer) -> Option<SyllableAnalysis> {
    let letters = buffer.letters();
    let first_vowel = nucleus_start(letters);

    // The longest initial takes three bytes, and the nucleus rules have at
    // most three vowels taking at most two bytes each.
    let mut initial_bytes = [0; 3];
    let initial = encode(
        letters[..first_vowel].iter().map(initial_base),
        &mut initial_bytes,
    )?;
    if first_vowel == letters.len() {
        return (initial.is_empty() || valid_initial_prefix(initial)).then_some(SyllableAnalysis {
            first_vowel,
            vowel_count: 0,
            rule: None,
            has_final: false,
            checked_final: false,
            validation: Validation::ValidPrefix,
        });
    }
    if !valid_initial(initial) {
        return None;
    }

    let vowel_count = letters[first_vowel..]
        .iter()
        .take_while(|letter| letter.is_vowel())
        .count();
    let cursor = first_vowel + vowel_count;

    let mut nucleus_bytes = [0; 6];
    let nucleus = encode(
        letters[first_vowel..cursor]
            .iter()
            .copied()
            .map(vowel_without_tone),
        &mut nucleus_bytes,
    )?;
    if !valid_spelling(initial, nucleus) {
        return None;
    }

    let finals = &letters[cursor..];
    if finals.iter().any(|letter| letter.is_vowel()) {
        return None;
    }
    // Keep the full invalid final too: an exact nucleus still supplies a tone
    // target for an invalid syllable.
    let mut final_bytes = [0; crate::buffer::MAX_BUFFER_LEN];
    let final_text = encode(finals.iter().map(|letter| letter.base), &mut final_bytes)?;
    let (rule, validation) = analyze_nucleus(nucleus, final_text)?;
    Some(SyllableAnalysis {
        first_vowel,
        vowel_count,
        rule,
        has_final: !final_text.is_empty(),
        checked_final: matches!(final_text, "c" | "ch" | "p" | "t"),
        validation,
    })
}

fn nucleus_start(letters: &[Letter]) -> usize {
    match letters {
        [first, second, third, ..]
            if matches!((first.base, second.base), ('q', 'u') | ('g', 'i')) && third.is_vowel() =>
        {
            2
        }
        _ => letters
            .iter()
            .position(|letter| letter.is_vowel())
            .unwrap_or(letters.len()),
    }
}

fn analyze_nucleus(
    nucleus: &str,
    final_text: &str,
) -> Option<(Option<&'static NucleusRule>, Validation)> {
    if let Some(rule) = find_nucleus_rule(nucleus) {
        let validation = if valid_final(final_text, rule.final_policy) {
            Validation::Valid
        } else if valid_final_prefix(final_text, rule.final_policy) {
            Validation::ValidPrefix
        } else {
            Validation::Invalid
        };
        return Some((Some(rule), validation));
    }
    // A pending vowel shape can guide final validation and tone placement.
    if let Some(rule) = find_pending_shape_rule(nucleus, final_text) {
        return Some((Some(rule), Validation::ValidPrefix));
    }
    (final_text.is_empty()
        && NUCLEUS_RULES
            .iter()
            .any(|candidate| candidate.text.starts_with(nucleus)))
    .then_some((None, Validation::ValidPrefix))
}

fn encode(chars: impl IntoIterator<Item = char>, bytes: &mut [u8]) -> Option<&str> {
    let mut len = 0;
    for ch in chars {
        let end = len + ch.len_utf8();
        ch.encode_utf8(bytes.get_mut(len..end)?);
        len = end;
    }
    str::from_utf8(&bytes[..len]).ok()
}

#[cfg(test)]
fn validate(buffer: &Buffer) -> Validation {
    analyze(buffer).map_or(Validation::Invalid, |a| a.validation)
}

#[cfg(test)]
fn tone_allowed(buffer: &Buffer, tone: Tone) -> bool {
    analyze(buffer).is_some_and(|a| a.allows_tone(tone))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buffer::Letter;
    use crate::unicode::Shape;

    fn buffer(text: &str) -> Buffer {
        let mut buffer = Buffer::new();
        for ch in text.chars() {
            buffer.push(Letter::from_ascii(ch).unwrap());
        }
        buffer
    }

    #[test]
    fn cases_distinguishes_valid_prefixes_and_invalid_initials_and_accepts_contextual_gi_and_qu_boundaries()
     {
        distinguishes_valid_prefixes_and_invalid_initials();
        accepts_contextual_gi_and_qu_boundaries();
    }

    fn distinguishes_valid_prefixes_and_invalid_initials() {
        assert_eq!(validate(&buffer("ngh")), Validation::ValidPrefix);
        assert_eq!(validate(&buffer("clau")), Validation::Invalid);
        assert_eq!(validate(&buffer("hoa")), Validation::Valid);
    }

    fn accepts_contextual_gi_and_qu_boundaries() {
        assert_eq!(validate(&buffer("gi")), Validation::Valid);
        assert_eq!(validate(&buffer("gin")), Validation::Valid);
        assert_eq!(validate(&buffer("gia")), Validation::Valid);
        assert_eq!(validate(&buffer("qua")), Validation::Valid);
    }

    #[test]
    fn cases_recognizes_complete_rare_nuclei_and_recognizes_completed_shape_nuclei_as_valid() {
        recognizes_complete_rare_nuclei();
        recognizes_completed_shape_nuclei_as_valid();
    }

    fn recognizes_complete_rare_nuclei() {
        for text in ["ye", "oeo", "uya", "uyu", "ueu", "oao"] {
            let mut value = buffer(text);
            if matches!(text, "ye" | "ueu")
                && let Some(index) = value.letters().iter().position(|letter| letter.base == 'e')
            {
                value.set_shape(index, Shape::Circumflex);
            }
            assert_eq!(validate(&value), Validation::Valid, "nucleus: {text}");
        }
    }

    fn recognizes_completed_shape_nuclei_as_valid() {
        for text in ["die", "dien"] {
            let mut value = buffer(text);
            let e_index = value
                .letters()
                .iter()
                .position(|letter| letter.base == 'e')
                .unwrap();
            value.set_shape(e_index, Shape::Circumflex);
            assert_eq!(
                validate(&value),
                Validation::Valid,
                "completed nucleus: {text}"
            );
        }
    }

    #[test]
    fn cases_recognizes_pending_shape_nuclei_as_valid_prefixes_and_keeps_exact_plain_nuclei_and_rejects_invalid_shape_prefixes()
     {
        recognizes_pending_shape_nuclei_as_valid_prefixes();
        keeps_exact_plain_nuclei_and_rejects_invalid_shape_prefixes();
    }

    fn recognizes_pending_shape_nuclei_as_valid_prefixes() {
        // A compatible final may precede the delayed shape modifier.
        for text in ["die", "dien", "diem", "dieu", "ye", "ue", "uye", "ieu"] {
            assert_eq!(
                validate(&buffer(text)),
                Validation::ValidPrefix,
                "pending-shape nucleus: {text}"
            );
        }
    }

    fn keeps_exact_plain_nuclei_and_rejects_invalid_shape_prefixes() {
        // Exact rules win over shaped rules with the same base vowels.
        for text in ["doa", "dua", "duo"] {
            assert_eq!(
                validate(&buffer(text)),
                Validation::Valid,
                "exact plain nucleus: {text}"
            );
        }
        // Pending shapes do not bypass initial or final validation.
        for text in ["dieq", "cie"] {
            assert_eq!(
                validate(&buffer(text)),
                Validation::Invalid,
                "invalid shape prefix: {text}"
            );
        }
    }

    #[test]
    fn checked_finals_only_allow_acute_and_dot_tones() {
        for final_text in ["c", "ch", "p", "t"] {
            let value = buffer(&format!("a{final_text}"));
            for tone in [Tone::Acute, Tone::Dot] {
                assert!(
                    tone_allowed(&value, tone),
                    "final: {final_text}, tone: {tone:?}"
                );
            }
            for tone in [Tone::Grave, Tone::Hook, Tone::Tilde] {
                assert!(
                    !tone_allowed(&value, tone),
                    "final: {final_text}, tone: {tone:?}"
                );
            }
        }
    }

    #[test]
    fn rejects_vowels_after_a_final_consonant() {
        assert_eq!(validate(&buffer("user")), Validation::Invalid);
    }
}
