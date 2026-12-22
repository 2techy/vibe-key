//! Shared composition replay facade.
//!
//! The facade retries replay when a provisional transform must become literal.
//! State transitions, horn handling, and trace derivation live in focused
//! submodules while the `common::processor` path remains stable for callers.

use crate::{
    buffer::Buffer,
    composition::CompositionOutcome,
    config::TonePlacement,
    processor::{CompositionTrace, MethodProcessor, RawInputEdit, ReplayData},
};

use super::policy::MethodRules;
use replay::{ReplayConfig, ReplayContext, ReplayState};

mod horn;
mod replay;
mod trace;

enum ReplayMode {
    First { start: usize },
    Retry,
}

/// Composes with one input method's shared rules, retaining the last replay state.
pub(crate) struct CompositionProcessor<R: MethodRules> {
    rules: R,
    resume_from: Option<(usize, TonePlacement)>,
    state: ReplayState,
}

impl<R: MethodRules> CompositionProcessor<R> {
    /// Creates a processor whose replay behavior is defined by `rules`.
    pub(crate) fn new(rules: R) -> Self {
        Self {
            rules,
            resume_from: None,
            state: ReplayState::new(),
        }
    }

    /// Discards the checkpoint before editing or clearing the retained raw prefix.
    pub(crate) fn invalidate(&mut self) {
        self.resume_from = None;
    }

    pub(crate) fn clear(&mut self) {
        self.invalidate();
        self.state = ReplayState::new();
    }

    /// Maps deletion of the last visible letter back to retained raw input.
    pub(crate) fn backspace_edit(
        &self,
        raw_inputs: &[char],
        trace: &CompositionTrace,
        buffer: &Buffer,
    ) -> RawInputEdit {
        trace::backspace_edit(raw_inputs, trace, buffer)
    }

    fn attempt(
        &mut self,
        data: &mut ReplayData<'_>,
        placement: TonePlacement,
        mode: ReplayMode,
    ) -> Result<(CompositionOutcome, bool), usize> {
        let (start, allow_rollback) = match mode {
            ReplayMode::First { start } => (start, true),
            ReplayMode::Retry => (0, false),
        };
        if start == 0 {
            data.buffer.clear();
            data.trace.steps.clear();
            self.state = ReplayState::new();
        }
        let config = ReplayConfig {
            placement,
            rules: self.rules,
            literal_only_indices: data.literal_only_indices,
            allow_rollback,
        };
        let mut replay = ReplayContext::new(data.buffer, data.trace, &mut self.state, config);
        for (raw_index, &ch) in data.raw_inputs.iter().enumerate().skip(start) {
            replay.process_raw_char(ch, raw_index);
            if let Some(rollback_index) = replay.rollback_at() {
                return self.rollback(data, rollback_index, ch);
            }
        }
        Ok(replay.finish())
    }

    fn rollback(
        &self,
        data: &mut ReplayData<'_>,
        index: usize,
        ch: char,
    ) -> Result<(CompositionOutcome, bool), usize> {
        if self.rules.is_modifier_boundary(data.raw_inputs[index])
            && !self.rules.is_modifier_boundary(ch)
        {
            // A boundary modifier cannot survive as a canonical letter.
            data.trace.steps.clear();
            Ok((CompositionOutcome::RestoreRaw, true))
        } else {
            Err(index)
        }
    }
}

impl<R: MethodRules> MethodProcessor for CompositionProcessor<R> {
    fn compose_into(
        &mut self,
        mut data: ReplayData<'_>,
        tone_placement: TonePlacement,
    ) -> CompositionOutcome {
        // The owner invalidates the checkpoint before changing the raw prefix.
        let len = data.raw_inputs.len();
        let start = self
            .resume_from
            .take()
            .filter(|&(cached_len, placement)| cached_len + 1 == len && placement == tone_placement)
            .map_or(0, |(len, _)| len);
        let (outcome, can_resume) =
            match self.attempt(&mut data, tone_placement, ReplayMode::First { start }) {
                Ok((outcome, finalized)) => (outcome, !finalized),
                Err(index) => {
                    data.literal_only_indices.push(index);
                    let outcome = self
                        .attempt(&mut data, tone_placement, ReplayMode::Retry)
                        .map_or(CompositionOutcome::RestoreRaw, |(outcome, _)| outcome);
                    (outcome, false)
                }
            };
        if can_resume {
            self.resume_from = Some((len, tone_placement));
        }
        outcome
    }
}

#[cfg(test)]
mod tests;
