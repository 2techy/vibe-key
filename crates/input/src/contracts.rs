pub use vibekey_expansion::BoundaryKind;

/// One logical input accepted by the typing pipeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Character(char),
    Backspace,
    Boundary(BoundaryKind),
    ContextInvalidated(ContextInvalidation),
}

/// Why text immediately before the caret can no longer be trusted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContextInvalidation {
    Navigation,
    Mouse,
    Foreground,
    Session,
    Configuration,
    InputMode,
    PartialOutput,
    Shutdown,
}

/// Output intent returned to a platform adapter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputEffect {
    PassThrough,
    ReplaceSuffix { delete_utf16: usize, insert: String },
    CommitText(String),
    ResetPlatformComposition,
}
