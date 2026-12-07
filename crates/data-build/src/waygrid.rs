//! The walkable grid of one map for the Wayfinder.
//!
//! Rules (from `docs/superpowers/notes/wayfinder-movement-rules.md`):
//!
//! * A tile of the `Walkable` layer with a tile id above 0 is not walkable;
//!   a map without that layer is walkable everywhere.
//! * The world is assumed solved. A `replace` object is applied when its
//!   requirement holds in that world: a `questProgress` requirement holds
//!   unless negated, every other kind (item, skill, `random`, ...) does not,
//!   and a swap without any requirement is always applied. An object that
//!   names no requirement property but is called `<quest>:<stage>` counts as
//!   a quest requirement. Swaps apply in file order, a later one overwriting
//!   an earlier one; only their `Walkable` change matters here.
//! * A `key` area blocks entry to its tiles when its requirement is not
//!   fulfilled in the solved world (same rule). Entry is refused whichever
//!   neighbour the player comes from, so every move between a tile of the
//!   area and a neighbouring walkable tile becomes a `blocked_moves` pair.
//!   A negated quest requirement ("not stage N") is fulfilled when the game
//!   removes stage N somewhere (`removeQuestProgress`): the event that set it
//!   has ended in the solved world. Stages never removed stay held, which is
//!   how the map makers build invisible walls.
//!   This holds for key areas in groups a script switches on or off too: the
//!   grid treats them as always on, which can miss a shorter walkable route
//!   but never invents an unwalkable one.

use crate::raw::{RawGame, RawRequirement};
use crate::tmx::{KeyArea, Replace, TmxMap};
use dhayavar_model::{MapRect, WalkBitmap};
use std::collections::{BTreeSet, HashSet};

const NEIGHBOURS: [(i32, i32); 8] = [(0, -1), (1, 0), (0, 1), (-1, 0), (1, -1), (1, 1), (-1, 1), (-1, -1)];

/// Builds the walkable bitmap of a parsed map, swaps and key areas applied.
pub fn walk_bitmap(map: &TmxMap) -> WalkBitmap {
    walk_bitmap_with(map, true)
}

/// Like [`walk_bitmap`], with the solved swaps left out when `swaps` is false
/// (the map as it is before any door opens).
pub fn walk_bitmap_with(map: &TmxMap, swaps: bool) -> WalkBitmap {
    walk_bitmap_in(map, swaps, &RemovedStages::new())
}

/// `(quest, stage)` pairs some conversation takes away again with a
/// `removeQuestProgress` reward.
pub type RemovedStages = HashSet<(String, i64)>;

/// Every stage the game removes somewhere. In the solved world such a stage is
/// not held: whatever it switched on (a "bad dream" that seals the town)
/// has ended.
pub fn removed_stages(raw: &RawGame) -> RemovedStages {
    raw.phrases
        .iter()
        .flat_map(|p| &p.rewards)
        .filter(|r| r.reward_type == "removeQuestProgress")
        .filter_map(|r| Some((r.reward_id.clone()?, r.value?)))
        .collect()
}

/// [`walk_bitmap_with`], knowing which quest stages the game removes again.
pub fn walk_bitmap_in(map: &TmxMap, swaps: bool, removed: &RemovedStages) -> WalkBitmap {
    let (w, h) = (map.width, map.height);
    let find = |name: &str| map.layers.iter().find(|l| l.name.eq_ignore_ascii_case(name));
    let mut cells: Option<Vec<u32>> = find("walkable").map(|l| l.data.clone());
    if let Some(cells) = cells.as_mut() {
        for r in walk_swaps(map).filter(|_| swaps) {
            for (_, source) in r.layer_changes.iter().filter(|(base, _)| base.eq_ignore_ascii_case("walkable")) {
                let Some(source) = find(source) else { continue };
                for (x, y) in tiles_of(map, r.rect) {
                    let i = (y * w + x) as usize;
                    if let (Some(dst), Some(&src)) = (cells.get_mut(i), source.data.get(i)) {
                        *dst = src;
                    }
                }
            }
        }
    }
    let walkable = |i: usize| cells.as_ref().is_none_or(|c| c.get(i).is_some_and(|&g| g == 0));
    let mut bits = vec![0u8; (w as usize * h as usize).div_ceil(8)];
    for i in 0..w as usize * h as usize {
        if walkable(i) {
            bits[i / 8] |= 1 << (i % 8);
        }
    }
    let mut out = WalkBitmap { width: w, height: h, bits, blocked_moves: Vec::new() };
    out.blocked_moves = blocked_moves(map, &out, removed);
    out
}

/// The swaps applied in the solved world that change the `Walkable` layer.
pub fn walk_swaps(map: &TmxMap) -> impl Iterator<Item = &Replace> {
    map.replaces.iter().filter(|r| {
        replace_applies(r) && r.layer_changes.iter().any(|(base, _)| base.eq_ignore_ascii_case("walkable"))
    })
}

/// Tiles `(x, y)` of the map covered by a pixel rectangle.
pub fn tiles_of(map: &TmxMap, r: MapRect) -> impl Iterator<Item = (u32, u32)> + '_ {
    let (tw, th) = (map.tile_width.max(1) as i32, map.tile_height.max(1) as i32);
    let (x0, y0) = (r.x.div_euclid(tw), r.y.div_euclid(th));
    let (x1, y1) = ((r.x + r.w + tw - 1).div_euclid(tw), (r.y + r.h + th - 1).div_euclid(th));
    let (w, h) = (map.width as i32, map.height as i32);
    (y0.max(0)..y1.min(h)).flat_map(move |y| (x0.max(0)..x1.min(w)).map(move |x| (x as u32, y as u32)))
}

fn is_quest(kind: &str) -> bool {
    kind.eq_ignore_ascii_case("questProgress")
}

/// Whether a `replace` object is applied in the solved world.
fn replace_applies(r: &Replace) -> bool {
    let get = |k: &str| r.require.iter().find(|(n, _)| n.eq_ignore_ascii_case(k)).map(|(_, v)| v.as_str());
    if get("requireType").is_none() && get("requireId").is_none() {
        return true; // no requirement, or one named `<quest>:<stage>`
    }
    let negate = get("requireNegation").is_some_and(|v| v.eq_ignore_ascii_case("true"));
    is_quest(get("requireType").unwrap_or("questProgress")) && !negate
}

/// Whether a key area refuses entry in the solved world. A negated quest
/// requirement ("not stage N") holds only if the game removes stage N again.
fn key_blocks(k: &KeyArea, removed: &RemovedStages) -> bool {
    let RawRequirement { require_type, require_id, value, negate } = &k.require;
    if !is_quest(require_type) {
        return true;
    }
    if negate != &Some(true) {
        return false;
    }
    match (require_id, value) {
        (Some(id), Some(v)) => !removed.contains(&(id.clone(), *v)),
        _ => true,
    }
}

fn blocked_moves(map: &TmxMap, grid: &WalkBitmap, removed: &RemovedStages) -> Vec<(u32, u32)> {
    let mut pairs = BTreeSet::new();
    for k in map.keys.iter().filter(|k| key_blocks(k, removed)) {
        for (x, y) in tiles_of(map, k.rect) {
            if !grid.is_walkable(x, y) {
                continue;
            }
            let a = y * map.width + x;
            for (dx, dy) in NEIGHBOURS {
                let (nx, ny) = (x as i64 + dx as i64, y as i64 + dy as i64);
                let (Ok(nx), Ok(ny)) = (u32::try_from(nx), u32::try_from(ny)) else { continue };
                if grid.is_walkable(nx, ny) {
                    let b = ny * map.width + nx;
                    pairs.insert((a.min(b), a.max(b)));
                }
            }
        }
    }
    pairs.into_iter().collect()
}
