//! Native delivery of edits produced by the shared input pipeline.

use vibekey_input::{ContextInvalidation, Input, InputAdapter, InputEvent, InputOutcome};

use super::injection::{InjectionPlan, InjectionResult, InputSink, OutputProfile, execute_plan};

pub(super) struct HookAdapter<S> {
    pub(super) output_profile: OutputProfile,
    pub(super) sink: S,
    plan: InjectionPlan,
}

pub(super) struct HookDelivery {
    pub(super) result: InjectionResult,
    pub(super) suppress: bool,
}

impl<S> HookAdapter<S> {
    pub(super) fn new(output_profile: OutputProfile, sink: S) -> Self {
        Self {
            output_profile,
            sink,
            plan: InjectionPlan::default(),
        }
    }
}

impl<S: InputSink> InputAdapter for HookAdapter<S> {
    type Output = Option<HookDelivery>;

    fn apply(&mut self, mut outcome: InputOutcome<'_>) -> Self::Output {
        if !self.plan.rebuild(&outcome.effect, self.output_profile) {
            return None;
        }

        let result = execute_plan(&mut self.sink, &self.plan);
        if result != InjectionResult::Succeeded {
            outcome.request_invalidation(ContextInvalidation::PartialOutput);
        }

        // Boundary edits change preceding text. The physical separator still
        // reaches the target after the synthetic edit, even on delivery failure.
        let suppress = matches!(
            outcome.event,
            InputEvent::Input(Input::Character(_) | Input::Backspace)
                | InputEvent::Literal(_)
                | InputEvent::RestoreRaw
        );
        Some(HookDelivery { result, suppress })
    }
}
