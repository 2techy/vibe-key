//! Public composition acceptance tests grouped into one integration binary.

#[path = "esc_restore.rs"]
mod esc_restore;
#[path = "golden_corpus.rs"]
mod golden_corpus;
#[path = "composition_properties.rs"]
mod properties;
#[path = "telex.rs"]
mod telex;
#[path = "vni.rs"]
mod vni;
