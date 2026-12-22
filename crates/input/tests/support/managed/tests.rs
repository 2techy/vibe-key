use vibekey_expansion::{ExpansionRule, ExpansionTable, MAX_TRIGGER_LEN};

use super::*;
use vibekey_input::{InputConfig, InputPipeline};

#[test]
fn suffix_deletion_requires_a_utf16_boundary_inside_the_mark() {
    let cases = [
        (0, Some(7)),
        (1, Some(5)),
        (2, None),
        (3, Some(1)),
        (4, Some(0)),
        (5, None),
    ];
    for (units, expected) in cases {
        assert_eq!(utf16_suffix_start("a😀á", units), expected, "{units} units");
    }
}

#[test]
fn unsafe_suffix_effect_abandons_mark_and_clears_runtime_context() {
    let mut session = expansion_session();
    session.process(Input::Character('a'));
    session.adapter_mut().mark = "😀".into();
    let output = session.process(Input::Character('s'));

    assert_eq!(output.effects, [CompositionEffect::Abandon]);
    assert!(output.pass_through);
    assert!(session.adapter().mark.is_empty());
    assert!(session.visible_token().is_empty());
    assert_eq!(
        session.process(Input::Character('b')).effects,
        [CompositionEffect::Start("b".into())]
    );
}

#[test]
fn partial_host_output_abandons_mark_and_drops_undelivered_expansion() {
    let mut session = expansion_session();
    session.process(Input::Character('g'));
    let undelivered = session.process(Input::Character('o'));
    assert_eq!(
        undelivered.effects,
        [CompositionEffect::Update("go".into())]
    );

    assert_eq!(
        session
            .process(Input::ContextInvalidated(
                ContextInvalidation::PartialOutput
            ))
            .effects,
        [CompositionEffect::Abandon]
    );
    let delimiter = session.process(Input::Boundary(BoundaryKind::Space));
    assert!(delimiter.effects.is_empty());
    assert!(delimiter.pass_through);
}

#[test]
fn partial_host_output_releases_mark_after_an_undelivered_commit() {
    let mut session = expansion_session();
    session.process(Input::Character('g'));
    let undelivered = session.commit();
    assert_eq!(undelivered.effects, [CompositionEffect::Commit("g".into())]);

    let recovery = session.process(Input::ContextInvalidated(
        ContextInvalidation::PartialOutput,
    ));
    assert_eq!(recovery.effects, [CompositionEffect::Abandon]);
}

#[test]
fn active_mark_stays_bounded_after_expansion_overflow() {
    let mut session = expansion_session();
    for _ in 0..MAX_TRIGGER_LEN * 4 {
        session.process(Input::Character('b'));
        assert!(session.adapter().mark.len() <= MAX_TRIGGER_LEN * 2);
    }
    assert!(session.visible_token().is_empty());
    let output = session.process(Input::Boundary(BoundaryKind::Space));
    assert!(output.pass_through);
    assert!(session.adapter().mark.is_empty());
}

#[test]
fn no_op_restore_can_release_its_mark_on_next_input_or_context_loss() {
    let mut session = InputPipeline::<ManagedAdapter>::new(InputConfig::default()).unwrap();
    session.process(Input::Character('a'));
    assert!(session.try_restore_raw().is_none());

    assert_eq!(
        session.process(Input::Character('b')).effects,
        [
            CompositionEffect::Commit("a".into()),
            CompositionEffect::Start("b".into()),
        ]
    );
    assert!(session.try_restore_raw().is_none());
    assert_eq!(
        session
            .process(Input::ContextInvalidated(ContextInvalidation::Mouse))
            .effects,
        [CompositionEffect::Abandon]
    );
}

fn expansion_session() -> InputPipeline<ManagedAdapter> {
    InputPipeline::<ManagedAdapter>::new(InputConfig {
        expansion_enabled: true,
        expansion_table: ExpansionTable::new([ExpansionRule::new("go", "Done").unwrap()]).unwrap(),
        ..InputConfig::default()
    })
    .unwrap()
}
