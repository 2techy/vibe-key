use crate::{
    config::TonePlacement,
    input::EngineInput,
    methods::{telex::TelexComposer, vni::VniComposer},
    output::OutputAction,
};

pub(crate) enum InputComposer {
    Telex(TelexComposer),
    Vni(VniComposer),
}

impl InputComposer {
    pub(crate) fn telex(allow_standalone_w: bool) -> Self {
        Self::Telex(TelexComposer::new(allow_standalone_w))
    }

    pub(crate) fn vni() -> Self {
        Self::Vni(VniComposer::new())
    }

    pub(crate) fn process(
        &mut self,
        input: EngineInput,
        tone_placement: TonePlacement,
    ) -> OutputAction {
        match self {
            Self::Telex(composer) => match input {
                EngineInput::Character(ch) => composer.process_character(ch, tone_placement),
                EngineInput::Backspace => composer.backspace(tone_placement),
                EngineInput::RestoreRaw => composer.restore_raw(),
                EngineInput::Reset => {
                    composer.clear();
                    OutputAction::ClearBuffer
                }
            },
            Self::Vni(composer) => match input {
                EngineInput::Character(ch) => composer.process_character(ch, tone_placement),
                EngineInput::Backspace => composer.backspace(tone_placement),
                EngineInput::RestoreRaw => composer.restore_raw(),
                EngineInput::Reset => {
                    composer.clear();
                    OutputAction::ClearBuffer
                }
            },
        }
    }

    pub(crate) fn is_composing(&self) -> bool {
        match self {
            Self::Telex(composer) => composer.is_composing(),
            Self::Vni(composer) => composer.is_composing(),
        }
    }

    pub(crate) fn text(&self) -> String {
        match self {
            Self::Telex(composer) => composer.text(),
            Self::Vni(composer) => composer.text(),
        }
    }
}
