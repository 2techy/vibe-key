use crate::{
    buffer::{Buffer, Letter},
    config::TonePlacement,
    phonology,
    unicode::{Shape, Tone},
};

use super::{command::MethodCommand, policy::StandaloneShapePolicy};

/// Identifies `uơ` whose `u` may still be promoted to `ư`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PendingHorn {
    pub(crate) u_index: usize,
    pub(crate) o_index: usize,
}

impl PendingHorn {
    pub(crate) fn is_applicable_to(&self, buffer: &Buffer) -> bool {
        self.u_index < buffer.len()
            && self.o_index < buffer.len()
            && buffer.letters()[self.u_index].base == 'u'
            && buffer.letters()[self.o_index].base == 'o'
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Candidate {
    pub(crate) buffer: Buffer,
    /// Present only while this candidate renders the provisional `uơ`.
    pub(crate) pending_horn: Option<PendingHorn>,
}

pub(crate) fn candidates(
    buffer: &Buffer,
    pending_horn: Option<PendingHorn>,
    command: MethodCommand,
    uppercase: bool,
    placement: TonePlacement,
    standalone_policy: StandaloneShapePolicy,
) -> Vec<Candidate> {
    match command {
        MethodCommand::Circumflex(ch) => circumflex_candidates(buffer, ch),
        MethodCommand::Stroke => stroke_candidates(buffer),
        MethodCommand::HornOrBreve => {
            horn_and_breve_candidates(buffer, uppercase, standalone_policy)
        }
        MethodCommand::CircumflexAny => circumflex_any_candidates(buffer),
        MethodCommand::HornCluster => horn_cluster_candidates(buffer),
        MethodCommand::Breve => breve_candidates(buffer),
        MethodCommand::Tone(tone) => tone_candidates(buffer, pending_horn, tone, placement),
        MethodCommand::RemoveTone => remove_tone_candidate(buffer, pending_horn),
        MethodCommand::Literal(_) => Vec::new(),
    }
}

fn circumflex_any_candidates(buffer: &Buffer) -> Vec<Candidate> {
    let mut candidates = Vec::with_capacity(4);
    for (index, letter) in buffer.letters().iter().enumerate().rev() {
        if matches!(letter.base, 'a' | 'e' | 'o') && letter.shape != Shape::Circumflex {
            let mut candidate = buffer.clone();
            candidate.set_shape(index, Shape::Circumflex);
            if letter.base == 'o'
                && index > 0
                && candidate.letters()[index - 1].base == 'u'
                && candidate.letters()[index - 1].shape == Shape::Horn
            {
                candidate.set_shape(index - 1, Shape::Plain);
            }
            candidates.push(Candidate {
                buffer: candidate,
                pending_horn: None,
            });
        }
    }
    candidates
}

fn horn_cluster_candidates(buffer: &Buffer) -> Vec<Candidate> {
    let mut candidates = Vec::with_capacity(8);

    for index in (0..buffer.len().saturating_sub(1)).rev() {
        let pair = &buffer.letters()[index..index + 2];
        if pair[0].base == 'u'
            && pair[1].base == 'o'
            && (pair[0].shape != Shape::Plain || pair[1].shape != Shape::Plain)
            && (pair[0].shape != Shape::Horn || pair[1].shape != Shape::Horn)
        {
            // A horn-cluster command converts an already shaped `uo` to `ươ`.
            // Plain `uo` stays on the pending `uơ` → `ươ` promotion path below.
            let mut candidate = buffer.clone();
            candidate.set_shape(index, Shape::Horn);
            candidate.set_shape(index + 1, Shape::Horn);
            candidates.push(Candidate {
                buffer: candidate,
                pending_horn: None,
            });
        }
    }

    candidates.extend(uo_pair_candidates(buffer));
    for (index, letter) in buffer.letters().iter().enumerate().rev() {
        if matches!(letter.base, 'o' | 'u') && letter.shape != Shape::Horn {
            let mut candidate = buffer.clone();
            candidate.set_shape(index, Shape::Horn);
            candidates.push(Candidate {
                buffer: candidate,
                pending_horn: None,
            });
        }
    }
    candidates
}

fn breve_candidates(buffer: &Buffer) -> Vec<Candidate> {
    let mut candidates = Vec::with_capacity(2);
    for (index, letter) in buffer.letters().iter().enumerate().rev() {
        if letter.base == 'a' && letter.shape != Shape::Breve {
            let mut candidate = buffer.clone();
            candidate.set_shape(index, Shape::Breve);
            candidates.push(Candidate {
                buffer: candidate,
                pending_horn: None,
            });
        }
    }
    candidates
}

fn circumflex_candidates(buffer: &Buffer, trigger: char) -> Vec<Candidate> {
    let mut candidates = Vec::with_capacity(3);
    for (index, letter) in buffer.letters().iter().enumerate().rev() {
        if letter.base == trigger && letter.shape != Shape::Circumflex {
            let mut candidate = buffer.clone();
            candidate.set_shape(index, Shape::Circumflex);
            candidates.push(Candidate {
                buffer: candidate,
                pending_horn: None,
            });
        }
    }
    candidates
}

fn stroke_candidates(buffer: &Buffer) -> Vec<Candidate> {
    let mut candidates = Vec::with_capacity(2);
    let first_vowel = buffer
        .letters()
        .iter()
        .position(|letter| letter.is_vowel())
        .unwrap_or(buffer.len());
    for (index, letter) in buffer.letters()[..first_vowel].iter().enumerate() {
        if letter.base == 'd' && !letter.stroked {
            let mut candidate = buffer.clone();
            candidate.set_stroked(index, true);
            candidates.push(Candidate {
                buffer: candidate,
                pending_horn: None,
            });
        }
    }
    candidates
}

fn horn_and_breve_candidates(
    buffer: &Buffer,
    uppercase: bool,
    policy: StandaloneShapePolicy,
) -> Vec<Candidate> {
    let mut out = Vec::with_capacity(8);
    out.extend(uwo_trigram_candidates(buffer));
    out.extend(uu_pair_candidates(buffer));
    out.extend(uo_pair_candidates(buffer));
    out.extend(single_horn_breve_candidates(buffer));
    if policy == StandaloneShapePolicy::ConvertToUWithHorn {
        out.extend(standalone_horn_candidate(buffer, uppercase));
    }
    out
}

fn is_plain(letter: &Letter, base: char) -> bool {
    letter.base == base && letter.shape == Shape::Plain
}

fn uwo_trigram_candidates(buffer: &Buffer) -> Vec<Candidate> {
    let mut candidates = Vec::new();
    for index in (0..buffer.len().saturating_sub(2)).rev() {
        let letters = &buffer.letters()[index..index + 3];
        if is_plain(&letters[0], 'u') && is_plain(&letters[1], 'w') && is_plain(&letters[2], 'o') {
            let mut candidate = buffer.clone();
            let _ = candidate.remove(index + 1);
            candidate.set_shape(index, Shape::Horn);
            candidate.set_shape(index + 1, Shape::Horn);
            candidates.push(Candidate {
                buffer: candidate,
                pending_horn: None,
            });
        }
    }
    candidates
}

fn uu_pair_candidates(buffer: &Buffer) -> Vec<Candidate> {
    let mut candidates = Vec::new();
    for index in (0..buffer.len().saturating_sub(1)).rev() {
        let pair = &buffer.letters()[index..index + 2];
        if is_plain(&pair[0], 'u') && is_plain(&pair[1], 'u') {
            let mut candidate = buffer.clone();
            candidate.set_shape(index, Shape::Horn);
            candidates.push(Candidate {
                buffer: candidate,
                pending_horn: None,
            });
        }
    }
    candidates
}

fn uo_pair_candidates(buffer: &Buffer) -> Vec<Candidate> {
    let mut candidates = Vec::new();
    for index in (0..buffer.len().saturating_sub(1)).rev() {
        let pair = &buffer.letters()[index..index + 2];
        if is_plain(&pair[0], 'u') && is_plain(&pair[1], 'o') {
            if index + 2 < buffer.len() {
                let mut candidate = buffer.clone();
                candidate.set_shape(index, Shape::Horn);
                candidate.set_shape(index + 1, Shape::Horn);
                candidates.push(Candidate {
                    buffer: candidate,
                    pending_horn: None,
                });
            }

            let mut candidate = buffer.clone();
            candidate.set_shape(index + 1, Shape::Horn);
            candidates.push(Candidate {
                buffer: candidate,
                pending_horn: Some(PendingHorn {
                    u_index: index,
                    o_index: index + 1,
                }),
            });
        }
    }
    candidates
}

fn single_horn_breve_candidates(buffer: &Buffer) -> Vec<Candidate> {
    let mut candidates = Vec::new();
    let mut index = buffer.len();
    while index > 0 {
        index -= 1;
        let letter = buffer.letters()[index];
        let can_shape = match letter.base {
            'a' => matches!(letter.shape, Shape::Plain | Shape::Circumflex),
            'o' => matches!(letter.shape, Shape::Plain | Shape::Circumflex),
            'u' => letter.shape == Shape::Plain,
            _ => false,
        };
        if !can_shape {
            continue;
        }
        let mut candidate = buffer.clone();
        candidate.set_shape(
            index,
            if letter.base == 'a' {
                Shape::Breve
            } else {
                Shape::Horn
            },
        );
        candidates.push(Candidate {
            buffer: candidate,
            pending_horn: None,
        });
    }
    candidates
}

fn standalone_horn_candidate(buffer: &Buffer, uppercase: bool) -> Vec<Candidate> {
    let mut candidate = buffer.clone();
    let mut letter = Letter::from_ascii(if uppercase { 'U' } else { 'u' })
        .expect("ASCII u must produce a letter");
    letter.shape = Shape::Horn;
    if candidate.push(letter) {
        vec![Candidate {
            buffer: candidate,
            pending_horn: None,
        }]
    } else {
        Vec::new()
    }
}

fn tone_candidates(
    buffer: &Buffer,
    pending_horn: Option<PendingHorn>,
    tone: Tone,
    placement: TonePlacement,
) -> Vec<Candidate> {
    let Some(analysis) = phonology::analyze(buffer)
        .filter(|analysis| analysis.validation() == phonology::Validation::Valid)
        .filter(|analysis| analysis.allows_tone(tone))
    else {
        return Vec::new();
    };
    let position = analysis.tone_position(placement);
    if position.is_none() {
        return Vec::new();
    }
    let mut candidate = buffer.clone();
    candidate.set_tone(tone, position);
    vec![Candidate {
        buffer: candidate,
        pending_horn,
    }]
}

fn remove_tone_candidate(buffer: &Buffer, pending_horn: Option<PendingHorn>) -> Vec<Candidate> {
    let mut candidate = buffer.clone();
    let changed = candidate.tone() != Tone::None;
    candidate.set_tone(Tone::None, None);
    changed
        .then_some(Candidate {
            buffer: candidate,
            pending_horn,
        })
        .into_iter()
        .collect()
}
