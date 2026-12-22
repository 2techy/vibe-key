//! Shared replay, transformation, and editing pipeline for Vietnamese methods.
//!
//! Concrete methods own their rules and identity. This module owns only the
//! mechanics that must remain identical across methods.

pub(crate) mod command;
pub(crate) mod composer;
pub(crate) mod policy;
pub(crate) mod processor;
pub(crate) mod resolver;
pub(crate) mod transform;

pub(crate) use composer::MethodComposer;
