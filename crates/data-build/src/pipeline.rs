//! The whole build from raw game files to the site data, stage by stage.
//!
//! [`build_dataset`] is pure data (no file access); [`write_site_data`] then
//! writes the files: the icon atlas ([`atlas::build`]) and the blobs plus
//! `manifest.json` ([`blob::write`]).

use crate::raw::RawGame;
use crate::warnings::Warning;
use crate::{atlas, blob, link, maps, quests, search, skill_grants, waygraph};
use dhayavar_model::{ActorIdx, Dataset, Manifest, ManifestFile, MapDetails, TextBlob, WayData};
use std::io;
use std::ops::{Deref, DerefMut};
use std::path::Path;

/// What the build produces: the core dataset and the two lazily loaded parts,
/// each written to its own blob.
///
/// Derefs to the core [`Dataset`], so stages and tests read `built.items`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Built {
    pub core: Dataset,
    /// Objects of every map, parallel to `core.maps`.
    pub map_details: MapDetails,
    /// Quest log text, parallel to `core.quests` and their stages.
    pub text: TextBlob,
    /// Walkable grids and the route graph, parallel to `core.maps`.
    pub way: WayData,
}

impl Deref for Built {
    type Target = Dataset;
    fn deref(&self) -> &Dataset {
        &self.core
    }
}

impl DerefMut for Built {
    fn deref_mut(&mut self) -> &mut Dataset {
        &mut self.core
    }
}

impl Built {
    /// [`MapDetails::spawn_area_monsters`] on this build's maps.
    pub fn spawn_area_monsters(&self, map_id: &str, area_name: &str) -> Vec<ActorIdx> {
        self.map_details.spawn_area_monsters(&self.core.maps, map_id, area_name)
    }
}

/// Builds the dataset from a loaded game. Each stage borrows the raw game.
///
/// Stages: [`link::link`], then [`maps::link_maps`] (needs linked actors,
/// droplists and conversations), then [`quests::build_graphs`] (needs the
/// spawn zones of the maps stage), then the search index ([`search::build`]).
/// Icons are filled later by [`write_site_data`] (they need the image files).
pub fn build_dataset(raw: RawGame) -> (Built, Vec<Warning>) {
    let (mut ds, mut warnings) = link::link(&raw);
    maps::link_maps(&raw, &mut ds, &mut warnings);
    warnings.extend(quests::build_graphs(&raw, &mut ds));
    ds.core.search = search::build(&ds.core);
    ds.way = waygraph::build(&raw, &ds, &mut warnings);
    ds.core.skill_grants = skill_grants::build(&raw, &ds.core, &ds.map_details);
    (ds, warnings)
}

/// Writes the site data for a built dataset into `out`: packs the icons
/// referenced by the dataset into the atlas (from the game's `drawable`
/// sheets under `game_dir`), records the cells in `Dataset::icons`, then
/// writes the blobs and `manifest.json`, which also lists the atlas (as
/// [`blob::ATLAS_NAME`]) so [`blob::check_budget`] counts it. Missing icons
/// are warnings; only failing to write `out` is an error.
pub fn write_site_data(built: &mut Built, game_dir: &Path, out: &Path) -> io::Result<(Manifest, Vec<Warning>)> {
    let icons = atlas::referenced_icons(&built.core);
    let (map, warnings) = atlas::build(game_dir, out, &icons)?;
    map.fill(&mut built.core);
    let mut manifest = blob::write(built, out)?;
    if !map.file.is_empty() {
        manifest.files.push(ManifestFile {
            name: blob::ATLAS_NAME.to_string(),
            name_hashed: map.file.clone(),
            bytes_gz: map.bytes,
            bytes_raw: map.bytes,
        });
        blob::write_manifest(out, &manifest)?;
    }
    Ok((manifest, warnings))
}
