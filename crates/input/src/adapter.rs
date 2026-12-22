use crate::pipeline::InputOutcome;

/// Converts a shared typing outcome to the host's output contract.
pub trait InputAdapter {
    type Output;

    fn apply(&mut self, outcome: InputOutcome<'_>) -> Self::Output;
}
