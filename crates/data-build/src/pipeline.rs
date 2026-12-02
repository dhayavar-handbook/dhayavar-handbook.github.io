//! The whole build from raw game files to the dataset, stage by stage.

use crate::link;
use crate::raw::RawGame;
use crate::warnings::Warning;
use dhayavar_model::Dataset;

/// Builds the dataset from a loaded game. Later stages (quests, maps,
/// formulas, search) are added here in order.
pub fn build_dataset(raw: RawGame) -> (Dataset, Vec<Warning>) {
    link::link(raw)
}
