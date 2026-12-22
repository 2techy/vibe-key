#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineInput {
    Character(char),
    Backspace,
    /// Replace the active visible composition with its original key sequence.
    RestoreRaw,
    Reset,
}
