//! The whole build from raw game files to the dataset, stage by stage.

use crate::raw::RawGame;
use crate::warnings::Warning;
use crate::{link, maps, quests};
use dhayavar_model::Dataset;

/// Builds the dataset from a loaded game. Each stage borrows the raw game;
/// later stages (formulas, search) are added here in order.
///
/// Stages: [`link::link`], then [`maps::link_maps`] (needs linked actors,
/// droplists and conversations), then [`quests::build_graphs`] (needs the
/// spawn zones of the maps stage).
pub fn build_dataset(raw: RawGame) -> (Dataset, Vec<Warning>) {
    let (mut ds, mut warnings) = link::link(&raw);
    maps::link_maps(&raw, &mut ds, &mut warnings);
    warnings.extend(quests::build_graphs(&raw, &mut ds));
    (ds, warnings)
}
