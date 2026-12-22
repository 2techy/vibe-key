use vibekey_input::{InputAdapter, InputEffect, InputOutcome};

/// Returns the portable edit intent without translating it for a host.
#[derive(Default)]
pub struct DirectAdapter;

impl InputAdapter for DirectAdapter {
    type Output = InputEffect;

    fn apply(&mut self, outcome: InputOutcome<'_>) -> Self::Output {
        outcome.effect
    }
}
