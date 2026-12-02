//! The whole build from raw game files to the dataset, stage by stage.

use crate::raw::RawGame;
use crate::warnings::Warning;
use crate::{link, maps};
use dhayavar_model::Dataset;

/// Builds the dataset from a loaded game. Each stage borrows the raw game;
/// later stages (quests, formulas, search) are added here in order.
///
/// Stages: [`link::link`], then [`maps::link_maps`] (needs linked actors,
/// droplists and conversations).
pub fn build_dataset(raw: RawGame) -> (Dataset, Vec<Warning>) {
    let (mut ds, mut warnings) = link::link(&raw);
    maps::link_maps(&raw, &mut ds, &mut warnings);
    (ds, warnings)
}
