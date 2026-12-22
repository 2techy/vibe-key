use crate::{buffer::Buffer, composition::CompositionOutcome, config::TonePlacement};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReplayEffect {
    EmitLetter {
        logical_index: usize,
    },
    ModifyLetter {
        logical_index: usize,
    },
    ApplyTone {
        logical_index: usize,
    },
    RestoreModifier {
        logical_index: usize,
        modifier_raw_index: usize,
    },
    RestoreTone {
        logical_index: usize,
    },
    RemoveTone,
    Literal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ReplayStep {
    pub(crate) raw_index: usize,
    pub(crate) effect: ReplayEffect,
}

#[derive(Clone, Debug)]
pub(crate) struct CompositionTrace {
    pub(crate) steps: Vec<ReplayStep>,
}

impl CompositionTrace {
    pub(crate) fn new() -> Self {
        Self { steps: Vec::new() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RawInputRange {
    pub(crate) start: usize,
    pub(crate) end: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RawInputEdit {
    Pop,
    RemoveRange(RawInputRange),
    RemoveIndices(Vec<usize>),
}

pub(crate) struct ReplayData<'a> {
    pub(crate) raw_inputs: &'a [char],
    pub(crate) buffer: &'a mut Buffer,
    pub(crate) trace: &'a mut CompositionTrace,
    pub(crate) literal_only_indices: &'a mut Vec<usize>,
}

pub(crate) trait MethodProcessor {
    fn compose_into(
        &mut self,
        data: ReplayData<'_>,
        tone_placement: TonePlacement,
    ) -> CompositionOutcome;
}
