#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CompositionOutcome {
    Literal,
    Transformed,
    Restored,
    RestoreRaw,
}
