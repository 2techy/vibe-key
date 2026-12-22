use std::{error::Error, fmt};

use crate::{
    composer::InputComposer,
    config::{EngineConfig, InputMethod},
    input::EngineInput,
    output::OutputAction,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineError {
    UnsupportedInputMethod(InputMethod),
}

impl fmt::Display for EngineError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedInputMethod(method) => {
                write!(formatter, "unsupported input method: {method:?}")
            }
        }
    }
}

impl Error for EngineError {}

pub struct Engine {
    config: EngineConfig,
    composer: InputComposer,
}

impl Engine {
    pub fn new(config: EngineConfig) -> Result<Self, EngineError> {
        ensure_supported(config.input_method)?;
        Ok(Self {
            config,
            composer: composer_for(config.input_method),
        })
    }

    pub fn process(&mut self, input: EngineInput) -> OutputAction {
        self.composer.process(input, self.config.tone_placement)
    }

    pub fn set_config(&mut self, config: EngineConfig) -> Result<(), EngineError> {
        ensure_supported(config.input_method)?;
        self.config = config;
        self.composer = composer_for(config.input_method);
        Ok(())
    }

    pub const fn config(&self) -> EngineConfig {
        self.config
    }

    /// Returns whether the active composition has visible letters, without rendering it.
    pub fn is_composing(&self) -> bool {
        self.composer.is_composing()
    }

    pub fn composing_text(&self) -> String {
        self.composer.text()
    }
}

impl Default for Engine {
    fn default() -> Self {
        Self::new(EngineConfig::default()).expect("default engine config must be supported")
    }
}

fn ensure_supported(method: InputMethod) -> Result<(), EngineError> {
    match method {
        InputMethod::Telex | InputMethod::SimpleTelex | InputMethod::Vni => Ok(()),
    }
}

fn composer_for(method: InputMethod) -> InputComposer {
    match method {
        InputMethod::Telex => InputComposer::telex(true),
        InputMethod::SimpleTelex => InputComposer::telex(false),
        InputMethod::Vni => InputComposer::vni(),
    }
}
