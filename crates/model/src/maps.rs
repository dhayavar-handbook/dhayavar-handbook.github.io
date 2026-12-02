//! Maps, segments of the world map, and map groups.

use crate::ids::{ActorIdx, DroplistIdx, MapIdx};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MapMeta {
    pub id: String,
    /// Display name (the game has none; derived from the id).
    pub name: String,
    /// Size in tiles.
    pub width: u32,
    pub height: u32,
    /// Monsters and NPCs that spawn on this map (via spawn zones), in actor order.
    pub actors: Vec<ActorIdx>,
    /// Maps reachable through exits on this map (deduplicated, in exit order).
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
    /// Position of the segment on the world map.
    pub x: i32,
    pub y: i32,
    pub maps: Vec<MapIdx>,
    /// Position of each map, parallel to `maps`.
    pub positions: Vec<(i32, i32)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GroupKind {
    /// The big world segment (`world1`).
    Overworld,
    /// Several levels shown as tabs.
    Family,
    /// One standalone area.
    Area,
    /// Segments that no rule lists.
    Other,
}

/// One tab of a group: a segment with its tab label.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupLevel {
    pub label: String,
    /// Index into `Dataset::segments`.
    pub segment: u32,
}

/// An entry of the "Separate maps" panel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MapGroup {
    pub name: String,
    pub kind: GroupKind,
    /// Level tabs in order; a flat area has a single level.
    pub levels: Vec<GroupLevel>,
}

/// A rectangle in map pixels (tiles are usually 32x32 pixels).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// A zone where monsters spawn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpawnZone {
    pub rect: MapRect,
    /// Object name; `spawnAll` rewards in conversations refer to it.
    pub name: String,
    /// Lowercased spawn group: the `spawngroup` property, else the object name.
    pub spawn_group: String,
    /// Monsters spawned at once (1 when unspecified).
    pub quantity: u32,
    /// Actors this zone can spawn: those whose id or `spawnGroup` equals `spawn_group`.
    pub actors: Vec<ActorIdx>,
}

/// A sign; `name` is the conversation phrase it shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sign {
    pub rect: MapRect,
    pub name: String,
    /// Text of the phrase, empty if the phrase is missing.
    pub message: String,
}

/// A loot container; its object name is the droplist id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Container {
    pub rect: MapRect,
    pub name: String,
    pub droplist: Option<DroplistIdx>,
}

/// A script trigger area (`when` is `enter`, `always`, ...).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Script {
    pub rect: MapRect,
    pub name: String,
    pub when: String,
}

/// An exit to another map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MapExit {
    pub rect: MapRect,
    pub name: String,
    /// Target map id as written in the file (empty: the exit stays on this map).
    pub to_map: String,
    /// Name of the exit object on the target map where the player arrives.
    pub place: String,
    /// `to_map` resolved, if that map exists.
    pub target: Option<MapIdx>,
}

/// One pre-rendered map image, as listed in `maps/maps.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapImage {
    /// File name in the maps directory, content-hashed: `<map id>.<hash>.<ext>`.
    pub file: String,
    /// Small preview (at most 160 pixels wide): `<map id>.<hash>.thumb.<ext>`.
    pub thumb: String,
    /// Size of `file` in pixels (one tile is usually 32x32 pixels).
    pub width: u32,
    pub height: u32,
}

/// `maps/maps.json`: the rendered image of every map, by map id. Read by the
/// map pages and the prerenderer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapImages {
    /// Commit of the game repository the images were rendered from, when known.
    #[serde(default)]
    pub game_commit: Option<String>,
    pub maps: std::collections::BTreeMap<String, MapImage>,
}

/// Objects of one map for the local map page, parallel to `Dataset::maps`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MapDetail {
    pub width: u32,
    pub height: u32,
    pub spawns: Vec<SpawnZone>,
    pub signs: Vec<Sign>,
    pub containers: Vec<Container>,
    pub scripts: Vec<Script>,
    pub exits: Vec<MapExit>,
}

/// Objects of every map (the lazily loaded `maps` blob), parallel to
/// `Dataset::maps`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MapDetails {
    pub details: Vec<MapDetail>,
}

impl MapDetails {
    /// Objects of the map at `idx`, if any.
    pub fn get(&self, idx: MapIdx) -> Option<&MapDetail> {
        self.details.get(idx.index())
    }

    /// Monsters a `spawnAll` conversation reward brings in: the actors of every
    /// spawn zone named `area_name` on the map `map_id` (`maps` is
    /// `Dataset::maps`; zone names are compared exactly). Empty if the map or
    /// zone is unknown or no actor belongs to the zone's spawn group. Sorted,
    /// without duplicates.
    pub fn spawn_area_monsters(&self, maps: &[MapMeta], map_id: &str, area_name: &str) -> Vec<ActorIdx> {
        let Some(i) = maps.iter().position(|m| m.id == map_id) else { return Vec::new() };
        let Some(detail) = self.details.get(i) else { return Vec::new() };
        let mut out: Vec<ActorIdx> =
            detail.spawns.iter().filter(|z| z.name == area_name).flat_map(|z| z.actors.iter().copied()).collect();
        out.sort();
        out.dedup();
        out
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        crate::blob::encode(crate::blob::BlobKind::Maps, self)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<MapDetails, crate::blob::BlobError> {
        crate::blob::decode(crate::blob::BlobKind::Maps, bytes)
    }
}
