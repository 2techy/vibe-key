use vibekey_composition::InputMethod;

use crate::BoundaryKind;

#[derive(Clone, Copy, Default)]
pub(crate) enum SmartRestoreState {
    #[default]
    Idle,
    AfterLowercase,
    // Number of characters from the first marker through the caret, inclusive.
    Literal(usize),
}

impl SmartRestoreState {
    pub(crate) fn is_literal(self) -> bool {
        matches!(self, Self::Literal(_))
    }

    pub(crate) fn start_literal(&mut self) {
        *self = Self::Literal(1);
    }

    pub(crate) fn starts_camel_case(&mut self, character: char, method: InputMethod) -> bool {
        let starts = matches!(self, Self::AfterLowercase)
            && character.is_ascii_uppercase()
            // An uppercase Telex command may still be modifying a Vietnamese word.
            && (method == InputMethod::Vni || !"AEODWSFRXJZ".contains(character));
        *self = if character.is_ascii_lowercase() {
            Self::AfterLowercase
        } else {
            Self::Idle
        };
        starts
    }

    pub(crate) fn observe_literal(&mut self) {
        *self = match *self {
            Self::Literal(depth) => Self::Literal(depth.saturating_add(1)),
            _ => Self::Idle,
        };
    }

    pub(crate) fn observe_backspace(&mut self) {
        *self = match *self {
            Self::Literal(depth @ 2..) => Self::Literal(depth - 1),
            _ => Self::Idle,
        };
    }

    pub(crate) fn observe_boundary(&mut self, boundary: BoundaryKind) {
        match boundary {
            BoundaryKind::Punctuation(_) => self.observe_literal(),
            _ => *self = Self::Idle,
        }
    }
}

pub(crate) fn is_literal_marker(boundary: BoundaryKind) -> bool {
    matches!(boundary, BoundaryKind::Punctuation('@' | '_' | '/' | '\\'))
}
