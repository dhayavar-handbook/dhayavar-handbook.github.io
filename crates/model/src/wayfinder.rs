//! Wayfinder data: per-map walkable grids plus a graph of exits and links.
//! Written by the build into the `way` blob, read by the Wayfinder page.

use crate::ids::MapIdx;
use crate::maps::MapRect;
use serde::{Deserialize, Serialize};

pub type NodeId = u32;
pub type EdgeId = u32;

/// Walkable tiles of one map, one bit per tile, row by row (bit 0 of byte 0 first).
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct WalkBitmap {
    pub width: u32,
    pub height: u32,
    pub bits: Vec<u8>,
    /// Tile index pairs `(a, b)`, `a < b`, that cannot be crossed (tile index = `y * width + x`).
    pub blocked_moves: Vec<(u32, u32)>,
}

impl WalkBitmap {
    /// Whether the tile is walkable; out-of-range tiles are not.
    pub fn is_walkable(&self, x: u32, y: u32) -> bool {
        if x >= self.width || y >= self.height {
            return false;
        }
        let i = y as u64 * self.width as u64 + x as u64;
        self.bits.get((i / 8) as usize).is_some_and(|b| b >> (i % 8) & 1 == 1)
    }
}

/// An exit or arrival spot on a map.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct WayNode {
    pub map: MapIdx,
    pub name: String,
    /// Arrival tile.
    pub tile: (u32, u32),
    /// Trigger area.
    pub rect: MapRect,
    pub region: u32,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub enum EdgeKind {
    Walk,
    MapChange,
    Teleport { how: String },
    DoorSwap { condition: String },
    MineHop,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct WayEdge {
    pub id: EdgeId,
    pub from: NodeId,
    pub to: NodeId,
    pub cost: u32,
    pub kind: EdgeKind,
    pub blockable: bool,
}

/// The whole `way` blob.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct WayData {
    pub nodes: Vec<WayNode>,
    pub edges: Vec<WayEdge>,
    /// Parallel to `Dataset::maps`.
    pub grids: Vec<WalkBitmap>,
}

impl WayData {
    pub fn to_bytes(&self) -> Vec<u8> {
        crate::blob::encode(crate::blob::BlobKind::Way, self)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<WayData, crate::blob::BlobError> {
        crate::blob::decode(crate::blob::BlobKind::Way, bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blob::BlobError;

    fn sample() -> WayData {
        WayData {
            nodes: vec![WayNode {
                map: MapIdx(0),
                name: "south".into(),
                tile: (1, 2),
                rect: MapRect { x: 32, y: 64, w: 32, h: 32 },
                region: 0,
            }],
            edges: vec![WayEdge { id: 0, from: 0, to: 0, cost: 0, kind: EdgeKind::Teleport { how: "scroll".into() }, blockable: true }],
            grids: vec![WalkBitmap { width: 3, height: 2, bits: vec![0b0010_1101], blocked_moves: vec![(0, 4)] }],
        }
    }

    #[test]
    fn way_data_round_trips() {
        let d = sample();
        assert_eq!(WayData::from_bytes(&d.to_bytes()), Ok(d));
    }

    #[test]
    fn wrong_kind_or_truncated_blob_is_an_error() {
        let bytes = sample().to_bytes();
        let mut wrong = bytes.clone();
        wrong[6] = 1;
        assert!(matches!(WayData::from_bytes(&wrong), Err(BlobError::WrongKind { .. })));
        assert!(WayData::from_bytes(&bytes[..bytes.len() - 3]).is_err());
        assert!(WayData::from_bytes(&bytes[..2]).is_err());
    }

    #[test]
    fn bitmap_reports_walkable_and_out_of_range_tiles() {
        let g = &sample().grids[0]; // 3x2, bits 0,2,3,5 set
        assert!(g.is_walkable(0, 0));
        assert!(!g.is_walkable(1, 0));
        assert!(g.is_walkable(2, 0));
        assert!(g.is_walkable(0, 1));
        assert!(!g.is_walkable(1, 1));
        assert!(g.is_walkable(2, 1));
        assert!(!g.is_walkable(3, 0));
        assert!(!g.is_walkable(0, 2));
        assert!(!g.is_walkable(u32::MAX, u32::MAX));
        let short = WalkBitmap { width: 100, height: 100, bits: vec![], blocked_moves: vec![] };
        assert!(!short.is_walkable(5, 5));
    }
}
