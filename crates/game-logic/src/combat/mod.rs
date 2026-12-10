//! The combat engine: player and monster stats from a build, and the
//! expected damage, HP and turns of one fight.
//!
//! Ported from the old site's `optimizer-core` crate, which in turn mirrors
//! the old JavaScript `utils/combat`. The numbers must stay identical to the
//! old engine (`tests/combat.rs` checks them against vectors generated from
//! the old JavaScript). The types in [`model`] are the engine's own, in the
//! old JSON shape; [`adapter`] builds them from the site's `Dataset`.

pub mod adapter;
pub mod combat_math;
pub mod level_model;
pub mod model;
pub mod proc_effects;
pub mod skill_data;
pub mod stat_engine;
