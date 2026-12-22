//! Pure helpers for the provisional `uơ` to `ươ` lifecycle.
//!
//! This module proposes validated buffers and logical indices. Replay owns the
//! decision to commit those values and update checkpoints or trace state.

use crate::{
    buffer::{Buffer, Letter},
    phonology::{self, Validation},
    unicode::Shape,
};

use super::super::transform::PendingHorn;

/// A validated `ươ` pair completion and the letter modified by the trigger.
pub(super) struct HornCompletion {
    pub(super) buffer: Buffer,
    pub(super) logical_index: usize,
}

/// Completes a pending horned `u` when the next literal is an eligible `o`.
pub(super) fn complete_pair(
    buffer: &Buffer,
    pending_pair: Option<usize>,
    ch: char,
    trigger: char,
) -> Option<HornCompletion> {
    let logical_u_index = pending_pair?;
    if trigger != 'o' || !is_horned_u(buffer, logical_u_index) {
        return None;
    }

    let o_letter = Letter::from_ascii(ch)?;
    let mut candidate = buffer.clone();
    if !candidate.push(o_letter) {
        return None;
    }

    let logical_index = candidate.len() - 1;
    candidate.set_shape(logical_index, Shape::Horn);
    let is_valid = phonology::analyze(&candidate)
        .is_some_and(|analysis| analysis.validation() != Validation::Invalid);

    is_valid.then_some(HornCompletion {
        buffer: candidate,
        logical_index,
    })
}

/// Promotes a pending `uơ` only when promotion rescues an invalid buffer.
pub(super) fn promote_invalid(buffer: &Buffer, pending: Option<PendingHorn>) -> Option<Buffer> {
    let pending = pending?;
    if !pending.is_applicable_to(buffer) {
        return None;
    }

    let mut promoted = buffer.clone();
    promoted.set_shape(pending.u_index, Shape::Horn);
    let current = validation(buffer);
    let promoted_validation = validation(&promoted);

    (current == Validation::Invalid && promoted_validation != Validation::Invalid)
        .then_some(promoted)
}

/// Applies method-approved promotion when replay reaches the end of input.
pub(super) fn finish_promotion(
    buffer: &mut Buffer,
    pending: Option<PendingHorn>,
    should_promote: bool,
) -> bool {
    let Some(pending) = pending.filter(|_| should_promote) else {
        return false;
    };

    buffer.set_shape(pending.u_index, Shape::Horn);
    true
}

/// Finds the `u` newly changed or appended with a horn by a transform.
pub(super) fn horned_u_index(before: &Buffer, after: &Buffer) -> Option<usize> {
    changed_horned_u_index(before, after).or_else(|| appended_horned_u_index(before, after))
}

fn is_horned_u(buffer: &Buffer, index: usize) -> bool {
    buffer
        .letters()
        .get(index)
        .is_some_and(|letter| letter.base == 'u' && letter.shape == Shape::Horn)
}

fn validation(buffer: &Buffer) -> Validation {
    phonology::analyze(buffer).map_or(Validation::Invalid, |analysis| analysis.validation())
}

fn changed_horned_u_index(before: &Buffer, after: &Buffer) -> Option<usize> {
    before
        .letters()
        .iter()
        .zip(after.letters())
        .position(|(before, after)| {
            before.base == 'u'
                && before.shape == Shape::Plain
                && after.base == 'u'
                && after.shape == Shape::Horn
        })
}

fn appended_horned_u_index(before: &Buffer, after: &Buffer) -> Option<usize> {
    (after.len() > before.len())
        .then(|| after.len() - 1)
        .filter(|&index| is_horned_u(after, index))
}
