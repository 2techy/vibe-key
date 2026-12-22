use crate::unicode::Tone;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MethodCommand {
    /// Apply a circumflex to the matching ASCII lowercase base.
    Circumflex(char),
    /// Apply a stroke to `d`.
    Stroke,
    /// Apply a horn or breve, optionally producing a standalone `ư`.
    HornOrBreve,
    /// Apply or replace a Vietnamese tone.
    Tone(Tone),
    /// Remove the Vietnamese tone from the composing word.
    RemoveTone,
    /// Apply a circumflex to the best eligible vowel.
    CircumflexAny,
    /// Apply horns to the best eligible vowel cluster.
    HornCluster,
    /// Apply a breve to the best eligible `a`.
    Breve,
    Literal(char),
}

impl MethodCommand {
    pub(crate) const fn is_tone(self) -> bool {
        matches!(self, MethodCommand::Tone(_))
    }

    pub(crate) fn is_modifier(&self) -> bool {
        matches!(
            self,
            MethodCommand::Circumflex(_)
                | MethodCommand::Stroke
                | MethodCommand::HornOrBreve
                | MethodCommand::CircumflexAny
                | MethodCommand::HornCluster
                | MethodCommand::Breve
                | MethodCommand::Tone(_)
        )
    }

    pub(crate) const fn can_apply_to_invalid_buffer(self) -> bool {
        matches!(self, MethodCommand::RemoveTone)
    }
}
