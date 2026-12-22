//! Stateful replay of method-neutral composition commands.
//!
//! `ReplayContext` owns one replay attempt. It commits only resolved candidates
//! and requests at most one retry when a provisional transform must be treated
//! as literal input.

use crate::{
    buffer::{Buffer, Letter},
    composition::CompositionOutcome,
    config::TonePlacement,
    phonology,
    processor::{CompositionTrace, ReplayEffect, ReplayStep},
    unicode::{Shape, Tone},
};

use super::{
    super::{
        command::MethodCommand,
        policy::MethodRules,
        resolver,
        transform::{self, PendingHorn},
    },
    horn, trace,
};

/// Immutable policy and retry inputs for one replay attempt.
pub(super) struct ReplayConfig<'a, R: MethodRules> {
    pub(super) placement: TonePlacement,
    pub(super) rules: R,
    pub(super) literal_only_indices: &'a [usize],
    pub(super) allow_rollback: bool,
}

/// Snapshot restored when the same modifier is pressed again.
struct TransformCheckpoint {
    command: MethodCommand,
    trigger: char,
    raw_index: usize,
    before_buffer: Buffer,
    before_pending_horn: Option<PendingHorn>,
}

/// Normalized command and raw-input identity for one replay step.
#[derive(Clone, Copy)]
struct RawCommand {
    ch: char,
    trigger: char,
    command: MethodCommand,
    raw_index: usize,
}

/// Provisional transform that may be reinterpreted as literal input.
struct RollbackCandidate {
    raw_index: usize,
}

/// Checkpoints whose lifetimes end under different replay conditions.
#[derive(Default)]
struct CheckpointState {
    repeatable: Option<TransformCheckpoint>,
    rollback: Option<RollbackCandidate>,
}

/// Provisional horn state shared across adjacent replay steps.
#[derive(Default)]
struct HornState {
    pending: Option<PendingHorn>,
    pair: Option<usize>,
}

/// Mutable result and transform state for one replay attempt.
pub(super) struct ReplayState {
    outcome: CompositionOutcome,
    checkpoints: CheckpointState,
    horn: HornState,
    rollback_at: Option<usize>,
}

impl ReplayState {
    pub(super) fn new() -> Self {
        Self {
            outcome: CompositionOutcome::Literal,
            checkpoints: CheckpointState::default(),
            horn: HornState::default(),
            rollback_at: None,
        }
    }

    fn clear_transform_history(&mut self) {
        self.checkpoints = CheckpointState::default();
        self.horn.pair = None;
    }

    fn clear_repeatable(&mut self) {
        self.checkpoints.repeatable = None;
        self.horn.pair = None;
    }
}

/// Result of validating a literal before committing it to the canonical buffer.
struct LiteralPreview {
    can_commit: bool,
}

/// Applies raw characters transactionally to a canonical composition buffer.
pub(super) struct ReplayContext<'a, R: MethodRules> {
    buffer: &'a mut Buffer,
    trace: &'a mut CompositionTrace,
    config: ReplayConfig<'a, R>,
    state: &'a mut ReplayState,
}

impl<'a, R: MethodRules> ReplayContext<'a, R> {
    /// Borrows the canonical state and trace for a replay attempt.
    pub(super) fn new(
        buffer: &'a mut Buffer,
        trace: &'a mut CompositionTrace,
        state: &'a mut ReplayState,
        config: ReplayConfig<'a, R>,
    ) -> Self {
        Self {
            buffer,
            trace,
            config,
            state,
        }
    }

    /// Returns the raw index that requires a literal-only replay, if any.
    pub(super) fn rollback_at(&self) -> Option<usize> {
        self.state.rollback_at
    }

    /// Applies one raw character and records its canonical replay effect.
    pub(super) fn process_raw_char(&mut self, ch: char, raw_index: usize) {
        let trigger = ch.to_ascii_lowercase();

        if self.restore_repeated_modifier(ch, trigger, raw_index) {
            return;
        }
        if self.complete_horn_pair(ch, trigger, raw_index) {
            return;
        }

        let command = self.config.rules.command(trigger);
        if self.restore_redundant_command(ch, command, raw_index) {
            return;
        }
        if self.config.literal_only_indices.contains(&raw_index) {
            self.handle_literal(ch, raw_index);
            return;
        }

        self.apply_command(RawCommand {
            ch,
            trigger,
            command,
            raw_index,
        });
    }

    fn apply_command(&mut self, input: RawCommand) {
        let RawCommand {
            ch,
            command,
            raw_index,
            ..
        } = input;
        let candidates = transform::candidates(
            self.buffer,
            self.state.horn.pending,
            command,
            ch.is_ascii_uppercase(),
            self.config.placement,
            self.config.rules.standalone_policy(),
        );

        let Some(resolved) = resolver::resolve_candidate(candidates) else {
            if command == MethodCommand::RemoveTone {
                // An inapplicable tone-removal trigger is literal, but it must
                // not roll back an already committed letter shape or stroke.
                self.commit_invalid_literal(ch, raw_index);
            } else {
                self.handle_literal(ch, raw_index);
            }
            return;
        };

        self.commit_resolved(resolved, input);
    }

    fn restore_repeated_modifier(&mut self, ch: char, trigger: char, raw_index: usize) -> bool {
        let Some(checkpoint) = self
            .state
            .checkpoints
            .repeatable
            .take_if(|checkpoint| checkpoint.trigger == trigger)
        else {
            return false;
        };
        self.state.clear_transform_history();

        if checkpoint.command.is_tone() {
            self.restore_redundant_tone(ch);
            self.push_restored_tone_step(ch, raw_index);
            return true;
        }

        *self.buffer = checkpoint.before_buffer;
        self.state.horn.pending = checkpoint.before_pending_horn;

        if let Some(letter) = Letter::from_ascii(ch) {
            self.buffer.push(letter);
        }
        self.resolve_pending_horn();
        self.relocate_tone_if_valid();
        self.state.outcome = CompositionOutcome::Restored;
        self.push_restored_modifier_step(ch, raw_index, checkpoint.raw_index);
        true
    }

    fn complete_horn_pair(&mut self, ch: char, trigger: char, raw_index: usize) -> bool {
        let pending_pair = self.state.horn.pair.take();
        let Some(completion) = horn::complete_pair(self.buffer, pending_pair, ch, trigger) else {
            return false;
        };

        *self.buffer = completion.buffer;
        self.state.horn.pending = None;
        self.state.checkpoints = CheckpointState::default();
        self.relocate_tone_if_valid();
        self.state.outcome = CompositionOutcome::Transformed;
        self.push_step(
            raw_index,
            ReplayEffect::ModifyLetter {
                logical_index: completion.logical_index,
            },
        );
        true
    }

    fn restore_redundant_command(
        &mut self,
        ch: char,
        command: MethodCommand,
        raw_index: usize,
    ) -> bool {
        if !self.is_redundant_command(command) {
            return false;
        }

        self.state.clear_repeatable();
        if command.is_tone() {
            self.restore_redundant_tone(ch);
            self.push_restored_tone_step(ch, raw_index);
        } else {
            self.push_step(raw_index, ReplayEffect::Literal);
        }
        true
    }

    fn push_restored_tone_step(&mut self, ch: char, raw_index: usize) {
        let effect = if Letter::from_ascii(ch).is_some() && !self.buffer.is_empty() {
            ReplayEffect::RestoreTone {
                logical_index: self.buffer.len() - 1,
            }
        } else {
            ReplayEffect::Literal
        };
        self.push_step(raw_index, effect);
    }

    fn push_restored_modifier_step(
        &mut self,
        ch: char,
        raw_index: usize,
        modifier_raw_index: usize,
    ) {
        let effect = if Letter::from_ascii(ch).is_some() && !self.buffer.is_empty() {
            ReplayEffect::RestoreModifier {
                logical_index: self.buffer.len() - 1,
                modifier_raw_index,
            }
        } else {
            ReplayEffect::Literal
        };
        self.push_step(raw_index, effect);
    }

    fn restore_redundant_tone(&mut self, ch: char) {
        self.state.checkpoints.rollback = None;
        self.buffer.set_tone(Tone::None, None);
        if let Some(letter) = Letter::from_ascii(ch) {
            self.buffer.push(letter);
        }
        self.resolve_pending_horn();
        self.relocate_tone_if_valid();
        self.state.outcome = CompositionOutcome::Restored;
    }

    fn is_redundant_command(&self, command: MethodCommand) -> bool {
        match command {
            MethodCommand::Tone(tone) => self.buffer.tone() == tone,
            MethodCommand::Circumflex(base) => self
                .buffer
                .letters()
                .iter()
                .any(|letter| letter.base == base && letter.shape == Shape::Circumflex),
            MethodCommand::Stroke => self
                .buffer
                .letters()
                .iter()
                .any(|letter| letter.base == 'd' && letter.stroked),
            MethodCommand::HornOrBreve => self.buffer.letters().iter().any(|letter| {
                matches!(letter.base, 'o' | 'u') && letter.shape == Shape::Horn
                    || letter.base == 'a' && letter.shape == Shape::Breve
            }),
            MethodCommand::CircumflexAny | MethodCommand::HornCluster | MethodCommand::Breve => {
                false
            }
            _ => false,
        }
    }

    fn commit_resolved(&mut self, resolved: resolver::ResolvedCandidate, input: RawCommand) {
        let RawCommand {
            command,
            trigger,
            raw_index,
            ..
        } = input;
        let candidate = resolved.candidate;
        let analysis = resolved.analysis;
        let tone_target =
            analysis.and_then(|analysis| analysis.tone_position(self.config.placement));
        let effect = trace::resolved_effect(&candidate.buffer, self.buffer, command, tone_target);

        // Move the previous state into the checkpoint only for accepted candidates.
        let before_buffer = std::mem::replace(self.buffer, candidate.buffer);
        let before_pending_horn = self.state.horn.pending;
        self.state.horn.pending = candidate.pending_horn;
        if analysis.is_some_and(|analysis| analysis.validation() == phonology::Validation::Valid) {
            self.buffer.relocate_tone(tone_target);
        }

        if !command.can_apply_to_invalid_buffer()
            && !analysis.is_some_and(|analysis| analysis.is_valid_with_tone(self.buffer.tone()))
        {
            self.state.rollback_at = self.config.allow_rollback.then_some(raw_index);
            return;
        }

        self.state.outcome = CompositionOutcome::Transformed;
        self.push_step(raw_index, effect);
        self.state.horn.pair = (command == MethodCommand::HornOrBreve)
            .then(|| horn::horned_u_index(&before_buffer, self.buffer))
            .flatten();
        let checkpoint = TransformCheckpoint {
            command,
            trigger,
            raw_index,
            before_buffer,
            before_pending_horn,
        };
        self.update_checkpoint(command, raw_index, checkpoint);
    }

    fn update_checkpoint(
        &mut self,
        command: MethodCommand,
        raw_index: usize,
        checkpoint: TransformCheckpoint,
    ) {
        if !command.is_modifier() {
            self.state.checkpoints = CheckpointState::default();
            return;
        }

        self.state.checkpoints.repeatable = Some(checkpoint);
        self.state.checkpoints.rollback = Some(RollbackCandidate { raw_index });
    }

    fn handle_literal(&mut self, ch: char, raw_index: usize) {
        // Both literal paths commit the letter. Only an existing rollback
        // checkpoint makes a preview necessary to decide which history to keep.
        if self.state.checkpoints.rollback.is_none() || self.preview_literal(ch).can_commit {
            self.commit_valid_literal(ch, raw_index);
        } else if let Some(rollback_at) = self.literal_rollback_index() {
            self.state.rollback_at = Some(rollback_at);
        } else {
            self.commit_invalid_literal(ch, raw_index);
        }
    }

    fn literal_rollback_index(&self) -> Option<usize> {
        self.state
            .checkpoints
            .rollback
            .as_ref()
            .filter(|_| self.config.allow_rollback)
            .map(|candidate| candidate.raw_index)
    }

    fn preview_literal(&self, ch: char) -> LiteralPreview {
        let mut test_buffer = self.buffer.clone();
        if let Some(letter) = Letter::from_ascii(ch) {
            test_buffer.push(letter);
        }
        if let Some(promoted) = horn::promote_invalid(&test_buffer, self.state.horn.pending) {
            test_buffer = promoted;
        }

        let analysis = phonology::analyze(&test_buffer);
        let is_valid = analysis
            .as_ref()
            .is_some_and(|analysis| analysis.is_valid_with_tone(test_buffer.tone()));
        LiteralPreview {
            can_commit: is_valid || self.allows_incomplete_horn_pair(ch),
        }
    }

    fn allows_incomplete_horn_pair(&self, ch: char) -> bool {
        self.config.rules.allows_incomplete_horn_pair()
            && ch.eq_ignore_ascii_case(&'o')
            && self
                .buffer
                .letters()
                .last()
                .is_some_and(|letter| letter.base == 'u' && letter.shape == Shape::Horn)
    }

    fn commit_valid_literal(&mut self, ch: char, raw_index: usize) {
        self.state.clear_repeatable();
        self.commit_literal(ch, raw_index);
    }

    fn commit_invalid_literal(&mut self, ch: char, raw_index: usize) {
        self.state.clear_transform_history();
        self.commit_literal(ch, raw_index);
    }

    fn commit_literal(&mut self, ch: char, raw_index: usize) {
        if let Some(letter) = Letter::from_ascii(ch) {
            self.buffer.push(letter);
            self.push_step(
                raw_index,
                ReplayEffect::EmitLetter {
                    logical_index: self.buffer.len() - 1,
                },
            );
        } else {
            self.push_step(raw_index, ReplayEffect::Literal);
        }
        self.resolve_pending_horn();
        self.relocate_tone_if_valid();
        self.state.outcome = CompositionOutcome::Literal;
    }

    fn resolve_pending_horn(&mut self) {
        let Some(pending) = self.state.horn.pending else {
            return;
        };
        if !pending.is_applicable_to(self.buffer) {
            self.state.horn.pending = None;
            return;
        }
        if let Some(promoted) = horn::promote_invalid(self.buffer, Some(pending)) {
            *self.buffer = promoted;
            self.state.horn.pending = None;
            self.relocate_tone_if_valid();
        }
    }

    fn relocate_tone_if_valid(&mut self) {
        if self.buffer.tone() == Tone::None {
            return;
        }
        if let Some(analysis) = phonology::analyze(self.buffer)
            .filter(|analysis| analysis.validation() == phonology::Validation::Valid)
        {
            let position = analysis.tone_position(self.config.placement);
            self.buffer.relocate_tone(position);
        }
    }

    fn push_step(&mut self, raw_index: usize, effect: ReplayEffect) {
        self.trace.steps.push(ReplayStep { raw_index, effect });
    }

    /// Finalizes pending horn state and returns the completed replay result.
    pub(super) fn finish(mut self) -> (CompositionOutcome, bool) {
        let pending = self.state.horn.pending;
        let should_promote = pending.is_some() && self.should_promote_pending_horn();
        let finalized_horn = horn::finish_promotion(self.buffer, pending, should_promote);
        if finalized_horn {
            self.state.horn.pending = None;
            self.relocate_tone_if_valid();
            self.state.outcome = CompositionOutcome::Transformed;
        }

        (self.state.outcome, finalized_horn)
    }

    fn should_promote_pending_horn(&self) -> bool {
        let first_vowel = self
            .buffer
            .letters()
            .iter()
            .position(|letter| letter.is_vowel())
            .unwrap_or(0);
        self.config
            .rules
            .should_promote_horn(&self.buffer.letters()[..first_vowel])
    }
}
