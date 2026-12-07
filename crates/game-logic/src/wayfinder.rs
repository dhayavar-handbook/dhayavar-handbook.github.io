//! Shortest route over the way graph.
//!
//! The start and end tiles are linked to the graph by flood-filling their
//! maps: the start gets a virtual arc to every node it can walk to, every node
//! it can walk from gets a virtual arc to the end, and a direct arc joins them
//! when both lie in one region. Dijkstra then runs over the node costs only;
//! walking legs are expanded into tile lists afterwards.

use crate::grid::Grid;
use dhayavar_model::{EdgeId, EdgeKind, MapIdx, WayData};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet};

/// A tile on a map.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Place {
    pub map: MapIdx,
    pub tile: (u32, u32),
}

/// One step of a route.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Step {
    Walk { map: MapIdx, tiles: Vec<(u32, u32)> },
    MapChange { edge: EdgeId, from_map: MapIdx, to_map: MapIdx },
    Teleport { edge: EdgeId, map: MapIdx, how: String },
    DoorSwap { edge: EdgeId, map: MapIdx, condition: String },
    MineHop { edge: EdgeId },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RouteError {
    StartNotWalkable,
    EndNotWalkable,
    NoPath,
}

#[derive(Clone, Copy)]
enum Arc {
    Edge(usize),
    FromStart,
    ToEnd,
    Direct,
}

/// The cheapest route from `start` to `end` that uses no edge in `blocked`.
pub fn find_route(data: &WayData, start: Place, end: Place, blocked: &HashSet<EdgeId>) -> Result<Vec<Step>, RouteError> {
    let walkable = |p: Place| data.grids.get(p.map.index()).is_some_and(|g| g.is_walkable(p.tile.0, p.tile.1));
    if !walkable(start) {
        return Err(RouteError::StartNotWalkable);
    }
    if !walkable(end) {
        return Err(RouteError::EndNotWalkable);
    }
    let n = data.nodes.len();
    let (s, t) = (n, n + 1);
    // Outgoing arcs per vertex: (to, cost, arc).
    let mut out: Vec<Vec<(usize, u32, Arc)>> = vec![Vec::new(); n + 2];
    for (i, e) in data.edges.iter().enumerate() {
        if !blocked.contains(&e.id) {
            out[e.from as usize].push((e.to as usize, e.cost, Arc::Edge(i)));
        }
    }
    let width = |m: MapIdx| data.grids[m.index()].width;
    let from_start = Grid::new(&data.grids[start.map.index()]).distances_from(start.tile);
    let to_end = Grid::new(&data.grids[end.map.index()]).distances_from(end.tile);
    let at = |d: &[Option<u32>], m: MapIdx, tile: (u32, u32)| d.get((tile.1 * width(m) + tile.0) as usize).copied().flatten();
    if start.map == end.map {
        if let Some(d) = at(&from_start, start.map, end.tile) {
            out[s].push((t, d, Arc::Direct));
        }
    }
    for (i, node) in data.nodes.iter().enumerate() {
        if node.map == start.map {
            if let Some(d) = at(&from_start, node.map, node.tile) {
                out[s].push((i, d, Arc::FromStart));
            }
        }
        if node.map == end.map {
            if let Some(d) = at(&to_end, node.map, node.tile) {
                out[i].push((t, d, Arc::ToEnd));
            }
        }
    }

    let mut dist = vec![u64::MAX; n + 2];
    let mut prev: Vec<Option<(usize, Arc)>> = vec![None; n + 2];
    let mut heap = BinaryHeap::new();
    dist[s] = 0;
    heap.push(Reverse((0u64, s)));
    while let Some(Reverse((d, u))) = heap.pop() {
        if d > dist[u] {
            continue;
        }
        if u == t {
            break;
        }
        for &(v, c, arc) in &out[u] {
            let nd = d + u64::from(c);
            if nd < dist[v] {
                dist[v] = nd;
                prev[v] = Some((u, arc));
                heap.push(Reverse((nd, v)));
            }
        }
    }
    if dist[t] == u64::MAX {
        return Err(RouteError::NoPath);
    }

    let mut arcs = Vec::new();
    let mut cur = t;
    while let Some((p, arc)) = prev[cur] {
        arcs.push((p, cur, arc));
        cur = p;
    }
    arcs.reverse();

    let tile_of = |v: usize, own: Place| if v == s { own } else if v == t { end } else { Place { map: data.nodes[v].map, tile: data.nodes[v].tile } };
    let mut steps = Vec::new();
    let walk = |steps: &mut Vec<Step>, a: Place, b: Place| {
        if let Some(tiles) = Grid::new(&data.grids[a.map.index()]).path(a.tile, b.tile) {
            steps.push(Step::Walk { map: a.map, tiles });
        }
    };
    for (u, v, arc) in arcs {
        match arc {
            Arc::Direct | Arc::FromStart | Arc::ToEnd => {
                let (a, b) = (tile_of(u, start), tile_of(v, start));
                // A leg of one tile is no walk, unless it is the whole route.
                if a != b || (u == s && v == t) {
                    walk(&mut steps, a, b);
                }
            }
            Arc::Edge(i) => {
                let e = &data.edges[i];
                let (from, to) = (&data.nodes[e.from as usize], &data.nodes[e.to as usize]);
                match &e.kind {
                    EdgeKind::Walk => walk(&mut steps, Place { map: from.map, tile: from.tile }, Place { map: to.map, tile: to.tile }),
                    EdgeKind::MapChange => steps.push(Step::MapChange { edge: e.id, from_map: from.map, to_map: to.map }),
                    EdgeKind::Teleport { how } => steps.push(Step::Teleport { edge: e.id, map: from.map, how: how.clone() }),
                    EdgeKind::DoorSwap { condition } => steps.push(Step::DoorSwap { edge: e.id, map: from.map, condition: condition.clone() }),
                    EdgeKind::MineHop => steps.push(Step::MineHop { edge: e.id }),
                }
            }
        }
    }
    Ok(steps)
}
