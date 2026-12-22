use super::CompositionOutcome;
use crate::{
    buffer::{Buffer, MAX_BUFFER_LEN},
    config::TonePlacement,
    processor::{CompositionTrace, MethodProcessor, RawInputEdit, RawInputRange, ReplayData},
};

pub(crate) struct CompositionSession {
    raw_inputs: Vec<char>,
    buffer: Buffer,
    trace: CompositionTrace,
    literal_only_indices: Vec<usize>,
}

impl CompositionSession {
    pub(crate) fn new() -> Self {
        Self {
            raw_inputs: Vec::with_capacity(MAX_BUFFER_LEN),
            buffer: Buffer::new(),
            trace: CompositionTrace::new(),
            literal_only_indices: Vec::new(),
        }
    }

    pub(crate) fn raw_inputs(&self) -> &[char] {
        &self.raw_inputs
    }

    pub(crate) fn trace(&self) -> &CompositionTrace {
        &self.trace
    }

    pub(crate) fn buffer(&self) -> &Buffer {
        &self.buffer
    }

    pub(crate) fn push(&mut self, ch: char) -> bool {
        if self.raw_inputs.len() == MAX_BUFFER_LEN {
            return false;
        }
        self.raw_inputs.push(ch);
        true
    }

    pub(crate) fn pop(&mut self) -> Option<char> {
        let ch = self.raw_inputs.pop();
        let len = self.raw_inputs.len();
        self.literal_only_indices.retain(|&idx| idx < len);
        ch
    }

    pub(crate) fn clear(&mut self) {
        self.raw_inputs.clear();
        self.buffer.clear();
        self.trace.steps.clear();
        self.literal_only_indices.clear();
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.raw_inputs.is_empty()
    }

    pub(crate) fn rebuild<P: MethodProcessor>(
        &mut self,
        processor: &mut P,
        placement: TonePlacement,
    ) -> CompositionOutcome {
        processor.compose_into(
            ReplayData {
                raw_inputs: &self.raw_inputs,
                buffer: &mut self.buffer,
                trace: &mut self.trace,
                literal_only_indices: &mut self.literal_only_indices,
            },
            placement,
        )
    }

    pub(crate) fn apply_raw_edit(&mut self, edit: RawInputEdit) {
        match edit {
            RawInputEdit::Pop => {
                self.pop();
            }
            RawInputEdit::RemoveRange(range) => self.remove_raw_range(range),
            RawInputEdit::RemoveIndices(indices) => self.remove_raw_indices(indices),
        }
    }

    fn remove_raw_range(&mut self, range: RawInputRange) {
        if range.start > range.end || range.end > self.raw_inputs.len() {
            return;
        }

        self.raw_inputs.drain(range.start..range.end);
        let removed_len = range.end - range.start;
        for index in &mut self.literal_only_indices {
            if *index >= range.end {
                *index -= removed_len;
            }
        }
        let raw_len = self.raw_inputs.len();
        self.literal_only_indices.retain(|&index| index < raw_len);
    }

    fn remove_raw_indices(&mut self, mut indices: Vec<usize>) {
        indices.sort_unstable();
        indices.dedup();
        if indices
            .last()
            .is_some_and(|&index| index >= self.raw_inputs.len())
        {
            return;
        }

        for &index in indices.iter().rev() {
            self.raw_inputs.remove(index);
        }
        self.literal_only_indices
            .retain(|index| indices.binary_search(index).is_err());
        for index in &mut self.literal_only_indices {
            *index -= indices.partition_point(|removed| *removed < *index);
        }
    }
}
