//! Platform-independent Vietnamese input engine.
//!
//! The crate accepts logical character input and returns text-edit intent. It
//! deliberately has no knowledge of keyboard hooks, windows, or persistence.

mod buffer;
mod composer;
mod composition;
mod config;
mod edit;
mod engine;
mod input;
mod methods;
mod output;
mod phonology;
mod processor;
mod unicode;

pub use config::{EngineConfig, InputMethod, TonePlacement};
pub use engine::{Engine, EngineError};
pub use input::EngineInput;
pub use output::OutputAction;
