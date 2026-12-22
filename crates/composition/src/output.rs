#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OutputAction {
    /// Let the platform deliver the current key normally.
    PassThrough,
    /// Consume the current key and replace the changed suffix before the caret.
    Replace {
        /// The number of logical characters to delete before the caret.
        delete_count: usize,
        text: String,
    },
    /// Restore literal input, either from a repeated modifier or an explicit
    /// raw-input restoration request.
    Restore {
        /// The number of logical characters to delete before the caret.
        delete_count: usize,
        text: String,
    },
    /// The composing context was explicitly cleared without emitting text.
    ClearBuffer,
}
