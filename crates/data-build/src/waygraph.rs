//! The Wayfinder graph: nodes are tiles where the player steps onto an exit
//! or arrives from one; edges are map changes (cost 0) and walks inside a map.
//!
//! Where the player lands depends on which tile of an exit rectangle they
//! entered (`arrival = place top-left + min(offset, place size - 1)`, see the
//! movement-rules note), so every walkable tile of an exit gets its own node.
//! A node is created only when an edge uses it. Walk edges run from a tile
//! where the player arrives to every exit tile in the same walkable region of
//! that map (the cost is the number of steps); regions come from the same
//! grid rules as `waygrid`, so a pair that is not connected inside its map
//! gets no edge.

use crate::pipeline::Built;
use crate::raw::RawGame;
use crate::tmx::TmxMap;
use crate::warnings::Warning;
use crate::{maps, wayextra, waygrid};
use dhayavar_game_logic::grid::Grid;
use dhayavar_model::{EdgeKind, MapIdx, MapRect, NodeId, WalkBitmap, WayData, WayEdge, WayNode};
use std::collections::{HashMap, HashSet};

/// Builds the graph for the maps of `built` (which come from `raw`).
/// Problems become warnings and the offending edge is dropped.
pub fn build(raw: &RawGame, built: &Built, warnings: &mut Vec<Warning>) -> WayData {
    let mut scratch = Vec::new();
    let parsed = maps::parse_maps(raw, &mut scratch);
    let removed = waygrid::removed_stages(raw);
    let grids: Vec<WalkBitmap> = parsed.iter().map(|(_, t)| waygrid::walk_bitmap_in(t, true, &removed)).collect();
    let by_id: HashMap<&str, usize> = parsed.iter().enumerate().map(|(i, (id, _))| (id.as_str(), i)).collect();
    debug_assert!(parsed.iter().zip(&built.maps).all(|((id, _), m)| *id == m.id));

    let mut nodes: Vec<WayNode> = Vec::new();
    let mut at: HashMap<(usize, (u32, u32)), NodeId> = HashMap::new();
    let mut edges: Vec<WayEdge> = Vec::new();
    let mut seen: HashSet<(NodeId, NodeId)> = HashSet::new();
    let mut node = |nodes: &mut Vec<WayNode>, map: usize, tile: (u32, u32), name: &str, rect: MapRect| -> NodeId {
        *at.entry((map, tile)).or_insert_with(|| {
            nodes.push(WayNode { map: MapIdx(map as u32), name: name.to_string(), tile, rect, region: 0 });
            nodes.len() as NodeId - 1
        })
    };
    let mut warn = |from: String, to_kind: &'static str, to: String| {
        warnings.push(Warning::UnresolvedRef { from_kind: "exit", from_id: from, to_kind, to_id: to });
    };

    for (i, (id, t)) in parsed.iter().enumerate() {
        for e in &t.exits {
            let j = if e.to_map.is_empty() { Some(i) } else { by_id.get(e.to_map.as_str()).copied() };
            let Some(j) = j else { continue }; // the maps stage already warned about the missing map
            let target = &parsed[j].1;
            let label = format!("{id}/{}", e.name);
            let Some(place) = target.exits.iter().find(|p| p.name == e.place) else {
                warn(label, "place", format!("{}/{}", parsed[j].0, e.place));
                continue;
            };
            let (tw, th) = (t.tile_width.max(1) as i32, t.tile_height.max(1) as i32);
            let (ptw, pth) = (target.tile_width.max(1) as i32, target.tile_height.max(1) as i32);
            let (px, py) = (place.rect.x.div_euclid(ptw), place.rect.y.div_euclid(pth));
            let (pw, ph) = ((place.rect.w / ptw).max(1), (place.rect.h / pth).max(1));
            let (ex, ey) = (e.rect.x.div_euclid(tw), e.rect.y.div_euclid(th));
            let mut dropped = false;
            for (x, y) in waygrid::tiles_of(t, e.rect) {
                if !grids[i].is_walkable(x, y) {
                    continue;
                }
                let (dx, dy) = (x as i32 - ex, y as i32 - ey);
                let arrival = (px + dx.min(pw - 1), py + dy.min(ph - 1));
                let (ax, ay) = (u32::try_from(arrival.0).ok(), u32::try_from(arrival.1).ok());
                let Some((ax, ay)) = ax.zip(ay).filter(|&(ax, ay)| grids[j].is_walkable(ax, ay)) else {
                    dropped = true;
                    continue;
                };
                let from = node(&mut nodes, i, (x, y), &e.name, e.rect);
                let to = node(&mut nodes, j, (ax, ay), &place.name, place.rect);
                if seen.insert((from, to)) {
                    let id = edges.len() as u32;
                    edges.push(WayEdge { id, from, to, cost: 0, kind: EdgeKind::MapChange, blockable: false });
                }
            }
            if dropped {
                warn(label, "walkable arrival tile", format!("{}/{}", parsed[j].0, e.place));
            }
        }
    }

    wayextra::teleports(raw, built, &parsed, &grids, &mut nodes, &mut edges, warnings);
    add_walks(&parsed, &grids, &mut nodes, &mut edges);
    let mut data = WayData { nodes, edges, grids };
    wayextra::gate(&parsed, &mut data, warnings, &removed);
    data
}

/// Fills `region` of every node and adds the walking edges.
fn add_walks(parsed: &[(String, TmxMap)], grids: &[WalkBitmap], nodes: &mut [WayNode], edges: &mut Vec<WayEdge>) {
    let arrivals: HashSet<NodeId> = edges.iter().map(|e| e.to).collect();
    let departures: HashSet<NodeId> = edges.iter().map(|e| e.from).collect();
    let mut per_map: HashMap<usize, Vec<NodeId>> = HashMap::new();
    for (n, node) in nodes.iter().enumerate() {
        per_map.entry(node.map.index()).or_default().push(n as NodeId);
    }
    let mut maps: Vec<_> = per_map.into_iter().collect();
    maps.sort_unstable();
    for (m, ids) in maps {
        let grid = Grid::new(&grids[m]);
        let regions = grid.regions();
        let width = grids[m].width;
        let index = |n: &WayNode| (n.tile.1 * width + n.tile.0) as usize;
        for &n in &ids {
            nodes[n as usize].region = regions[index(&nodes[n as usize])];
        }
        debug_assert!(parsed[m].1.width == width);
        for &u in ids.iter().filter(|u| arrivals.contains(u)) {
            let dist = grid.distances_from(nodes[u as usize].tile);
            for &v in ids.iter().filter(|v| departures.contains(v) && **v != u) {
                if let Some(cost) = dist[index(&nodes[v as usize])] {
                    let id = edges.len() as u32;
                    edges.push(WayEdge { id, from: u, to: v, cost, kind: EdgeKind::Walk, blockable: false });
                }
            }
        }
    }
}
