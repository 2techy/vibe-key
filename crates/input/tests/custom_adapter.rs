//! Public delivery contract for a caller-defined adapter.

use vibekey_composition::InputMethod;
use vibekey_expansion::{ExpansionRule, ExpansionTable};
use vibekey_input::{
    BoundaryKind, ContextInvalidation, Input, InputAdapter, InputConfig, InputEffect, InputEvent,
    InputOutcome, InputPipeline,
};
use vibekey_settings::LanguageMode;

#[derive(Default)]
struct RecordingAdapter {
    steps: Vec<(InputEvent, InputEffect, bool, String)>,
    reject: Option<InputEvent>,
}

impl InputAdapter for RecordingAdapter {
    type Output = usize;

    fn apply(&mut self, mut outcome: InputOutcome<'_>) -> Self::Output {
        if Some(outcome.event) == self.reject {
            outcome.request_invalidation(ContextInvalidation::PartialOutput);
        }
        let composing = outcome.is_composing();
        let token = outcome.visible_token().to_owned();
        self.steps
            .push((outcome.event, outcome.effect, composing, token));
        self.steps.len()
    }
}

fn expansion_config() -> InputConfig {
    InputConfig {
        expansion_enabled: true,
        expansion_table: ExpansionTable::new([ExpansionRule::new("a1", "literal digit").unwrap()])
            .unwrap(),
        ..InputConfig::default()
    }
}

#[test]
fn adapter_can_invalidate_a_rejected_edit_before_the_next_input() {
    let a = Input::Character('a');
    let s = Input::Character('s');
    let adapter = RecordingAdapter {
        reject: Some(InputEvent::Input(s)),
        ..RecordingAdapter::default()
    };
    let mut pipeline = InputPipeline::with_adapter(expansion_config(), adapter).unwrap();

    assert_eq!(pipeline.process(a), 1);
    assert_eq!(pipeline.process(s), 2);
    assert_eq!(
        pipeline.adapter().steps[1],
        (
            InputEvent::Input(s),
            InputEffect::ReplaceSuffix {
                delete_utf16: 1,
                insert: "á".into(),
            },
            true,
            "á".into(),
        )
    );
    assert!(pipeline.composing_text().is_empty());
    assert!(pipeline.visible_token().is_empty());
    assert_eq!(pipeline.process(a), 3);
    assert_eq!(pipeline.composing_text(), "a");
}

#[test]
fn adapter_receives_one_completed_outcome_per_operation() {
    use InputEffect::{PassThrough, ReplaceSuffix, ResetPlatformComposition};
    use InputEvent::{Literal, RestoreRaw};

    let mut config = expansion_config();
    config.engine.input_method = InputMethod::Vni;
    let mut pipeline = InputPipeline::with_adapter(config, RecordingAdapter::default()).unwrap();
    let a = Input::Character('a');
    let one = Input::Character('1');
    let space = Input::Boundary(BoundaryKind::Space);
    let reset = Input::ContextInvalidated(ContextInvalidation::Foreground);

    assert_eq!(pipeline.try_restore_raw(), None);
    assert_eq!(pipeline.process(a), 2);
    assert_eq!(pipeline.observe_literal('1'), 3);
    assert_eq!(pipeline.process(space), 4);
    assert_eq!(pipeline.process(a), 5);
    assert_eq!(pipeline.process(one), 6);
    assert_eq!(pipeline.try_restore_raw(), Some(7));
    assert_eq!(pipeline.process(reset), 8);

    assert_eq!(
        pipeline.adapter().steps,
        [
            (RestoreRaw, PassThrough, false, "".into()),
            (InputEvent::Input(a), PassThrough, true, "a".into()),
            (Literal('1'), PassThrough, false, "a1".into()),
            (
                InputEvent::Input(space),
                ReplaceSuffix {
                    delete_utf16: 2,
                    insert: "literal digit".into(),
                },
                false,
                "".into(),
            ),
            (InputEvent::Input(a), PassThrough, true, "a".into()),
            (
                InputEvent::Input(one),
                ReplaceSuffix {
                    delete_utf16: 1,
                    insert: "á".into(),
                },
                true,
                "á".into(),
            ),
            (
                RestoreRaw,
                ReplaceSuffix {
                    delete_utf16: 1,
                    insert: "a1".into(),
                },
                false,
                "a1".into(),
            ),
            (
                InputEvent::Input(reset),
                ResetPlatformComposition,
                false,
                "".into()
            ),
        ]
    );
}

#[test]
fn adapter_observes_each_lifecycle_reset_after_typing_state_is_cleared() {
    use InputEffect::{PassThrough, ResetPlatformComposition};
    use InputEvent::{Cancel, Commit, Reconfigure};

    let mut pipeline = InputPipeline::<RecordingAdapter>::new(expansion_config()).unwrap();
    let a = Input::Character('a');
    let mode_change = InputEvent::Input(Input::ContextInvalidated(ContextInvalidation::InputMode));

    assert_eq!(pipeline.process(a), 1);
    assert_eq!(pipeline.commit(), 2);
    assert_eq!(pipeline.process(a), 3);
    assert_eq!(pipeline.cancel(), 4);
    assert_eq!(pipeline.process(a), 5);
    assert_eq!(pipeline.reconfigure(expansion_config()).unwrap(), 6);
    assert_eq!(pipeline.process(a), 7);
    assert_eq!(pipeline.set_language_mode(LanguageMode::English), 8);
    assert_eq!(pipeline.process(a), 9);

    assert_eq!(
        pipeline.adapter().steps,
        [
            (InputEvent::Input(a), PassThrough, true, "a".into()),
            (Commit, ResetPlatformComposition, false, "".into()),
            (InputEvent::Input(a), PassThrough, true, "a".into()),
            (Cancel, ResetPlatformComposition, false, "".into()),
            (InputEvent::Input(a), PassThrough, true, "a".into()),
            (Reconfigure, ResetPlatformComposition, false, "".into()),
            (InputEvent::Input(a), PassThrough, true, "a".into()),
            (mode_change, ResetPlatformComposition, false, "".into()),
            (InputEvent::Input(a), PassThrough, false, "a".into()),
        ]
    );
}
