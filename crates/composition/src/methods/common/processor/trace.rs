//! Derivation of replay effects and raw-input edits.
//!
//! Functions here are pure: they inspect canonical buffers and replay steps
//! without changing composition state.

use crate::{
    buffer::Buffer,
    processor::{CompositionTrace, RawInputEdit, RawInputRange, ReplayEffect},
    unicode::Tone,
};

use super::super::command::MethodCommand;

/// Returns the raw-input edit that deletes the last visible logical letter.
pub(super) fn backspace_edit(
    raw_inputs: &[char],
    trace: &CompositionTrace,
    buffer: &Buffer,
) -> RawInputEdit {
    if raw_inputs.is_empty() || buffer.is_empty() {
        return RawInputEdit::Pop;
    }
    let last_logical_index = buffer.len() - 1;

    let Some(owner) = emitted_letter_owner(trace, last_logical_index) else {
        return RawInputEdit::Pop;
    };
    let start = owner.raw_index;
    let end = removal_end(raw_inputs.len(), trace, start, last_logical_index);

    match owner.restored_input {
        RestoredInput::Modifier(modifier_raw_index) => {
            let mut indices = (start..end).collect::<Vec<_>>();
            indices.push(modifier_raw_index);
            RawInputEdit::RemoveIndices(indices)
        }
        RestoredInput::ToneSequence => {
            let mut indices = (start..end).collect::<Vec<_>>();
            indices.extend(trace.steps.iter().filter_map(|step| {
                (step.raw_index < start && matches!(step.effect, ReplayEffect::ApplyTone { .. }))
                    .then_some(step.raw_index)
            }));
            RawInputEdit::RemoveIndices(indices)
        }
        RestoredInput::None if start + 1 == raw_inputs.len() => RawInputEdit::Pop,
        RestoredInput::None => RawInputEdit::RemoveRange(RawInputRange { start, end }),
    }
}

/// Classifies the visible effect produced by a committed transform.
pub(super) fn resolved_effect(
    after: &Buffer,
    before: &Buffer,
    command: MethodCommand,
    tone_target: Option<usize>,
) -> ReplayEffect {
    if command == MethodCommand::RemoveTone {
        return ReplayEffect::RemoveTone;
    }
    if let Some(logical_index) =
        tone_target.filter(|_| after.tone() != Tone::None && after.tone() != before.tone())
    {
        return ReplayEffect::ApplyTone { logical_index };
    }
    if let Some(logical_index) = changed_shape_position(after, before) {
        return ReplayEffect::ModifyLetter { logical_index };
    }
    if after.len() > before.len() {
        return ReplayEffect::EmitLetter {
            logical_index: after.len() - 1,
        };
    }
    ReplayEffect::Literal
}

struct LetterOwner {
    raw_index: usize,
    restored_input: RestoredInput,
}

enum RestoredInput {
    None,
    Modifier(usize),
    ToneSequence,
}

fn emitted_letter_owner(trace: &CompositionTrace, logical_index: usize) -> Option<LetterOwner> {
    trace.steps.iter().find_map(|step| match step.effect {
        ReplayEffect::EmitLetter {
            logical_index: emitted,
        } if emitted == logical_index => Some(LetterOwner {
            raw_index: step.raw_index,
            restored_input: RestoredInput::None,
        }),
        ReplayEffect::RestoreModifier {
            logical_index: emitted,
            modifier_raw_index,
        } if emitted == logical_index => Some(LetterOwner {
            raw_index: step.raw_index,
            restored_input: RestoredInput::Modifier(modifier_raw_index),
        }),
        ReplayEffect::RestoreTone {
            logical_index: emitted,
        } if emitted == logical_index => Some(LetterOwner {
            raw_index: step.raw_index,
            restored_input: RestoredInput::ToneSequence,
        }),
        _ => None,
    })
}

fn removal_end(
    raw_input_len: usize,
    trace: &CompositionTrace,
    start: usize,
    last_logical_index: usize,
) -> usize {
    trace
        .steps
        .iter()
        .find(|step| {
            step.raw_index > start
                && matches!(
                    step.effect,
                    ReplayEffect::ApplyTone { logical_index } if logical_index < last_logical_index
                )
        })
        .map(|step| step.raw_index)
        .unwrap_or(raw_input_len)
}

fn changed_shape_position(after: &Buffer, before: &Buffer) -> Option<usize> {
    before
        .letters()
        .iter()
        .zip(after.letters())
        .position(|(before, after)| before.shape != after.shape || before.stroked != after.stroked)
}
