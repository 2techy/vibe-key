//! Platform-neutral orchestration for composition and text expansion.
//!
//! Platform adapters translate native input into [`Input`]. The shared
//! [`InputPipeline`] processes it and delivers each result once to an
//! [`InputAdapter`] supplied by the host.

mod adapter;
mod auto_capitalize;
mod config;
mod contracts;
mod pipeline;
mod smart_restore;
mod typing_state;

pub use adapter::InputAdapter;
pub use config::InputConfig;
pub use contracts::{BoundaryKind, ContextInvalidation, Input, InputEffect};
pub use pipeline::{InputEvent, InputOutcome, InputPipeline};

#[cfg(test)]
extern crate self as vibekey_input;

#[cfg(test)]
#[path = "../tests/support/direct.rs"]
mod direct;
