//! Maps, segments of the world map, and map groups.

use crate::ids::{ActorIdx, MapIdx};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MapMeta {
    pub id: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub actors: Vec<ActorIdx>,
    /// Maps reachable through exits on this map.
    pub exits: Vec<MapIdx>,
    /// Index into `Dataset::segments`, if the map is placed on the world map.
    pub segment: Option<u32>,
}

/// A segment of the world map (`worldmap.xml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Segment {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub maps: Vec<MapIdx>,
}

/// A family of related maps shown together in the "Separate maps" panel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MapGroup {
    pub name: String,
    /// Level tabs in order; a flat area has a single level.
    pub levels: Vec<MapIdx>,
}
