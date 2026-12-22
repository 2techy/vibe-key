use super::command::MethodCommand;
use crate::buffer::Letter;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StandaloneShapePolicy {
    ConvertToUWithHorn,
    KeepLiteral,
}

pub(crate) trait MethodRules: Copy {
    /// Returns whether the logical character belongs to this method's session.
    fn accepts(self, ch: char) -> bool;
    /// Maps a normalized lowercase trigger to a semantic command.
    fn command(self, trigger: char) -> MethodCommand;
    /// Controls whether a shape command can synthesize a standalone `ư`.
    fn standalone_policy(self) -> StandaloneShapePolicy;
    /// Marks literal modifier input that must terminate composition.
    fn is_modifier_boundary(self, ch: char) -> bool;
    /// Allows `ưo` to survive until a later command completes `ươ`.
    fn allows_incomplete_horn_pair(self) -> bool;
    /// Decides whether a pending `uơ` → `ươ` promotion runs at replay completion.
    fn should_promote_horn(self, initial: &[Letter]) -> bool;
}
