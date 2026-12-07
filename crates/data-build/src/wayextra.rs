//! Wayfinder edges that are not plain walking or exits: teleports, door
//! swaps and the pitch-black mine.
//!
//! # Teleports
//!
//! A conversation phrase with a `mapchange` reward moves the player to
//! `mapName` / `rewardID` (a `mapchange` object of that map). The edge exists
//! when something on a map starts that phrase: a script area or sign named
//! after a phrase from which the reward is reachable through replies (reply
//! requirements are ignored; the player blocks an edge that does not work).
//! Every walkable tile of the script area or sign gets a node, and each gets a
//! `Teleport` edge to the arrival tile. The arrival is the top-left tile of the
//! destination place (the offset the conversation path adds was not checked in
//! the game code; it is assumed to be 0,0). Phrases that no script area or sign
//! reaches (NPC talks, debug teleports `dbg_*`) get no edge; the NPC ones are
//! reported as `TeleportNotReachable` warnings.
//!
//! # Door swaps
//!
//! A walk edge that only exists because a solved `replace` swap changed the
//! `Walkable` layer (no walk exists on the map without the swaps) becomes a
//! `DoorSwap` edge naming the swaps on its path.
//!
//! # The pitch-black mine
//!
//! The mine is the maps `bwmfill*` and `ratdom_bwm1`: their layout is not
//! shown to the player and the Wayfinder cannot say how to cross it. The
//! script `rnd_bwm7` (on `blackwater_mountain1`) only randomises the quest
//! stage `stn_nondisplay`, which switches swaps in `blackwater_mountain7` and a
//! few maps around Mount Galmore, not the mine's own topology. Every edge into,
//! out of or inside those maps is replaced by `MineHop` edges, one from each
//! tile that enters the mine to each tile it can come out on, costing the
//! median walking distance across the mine (measured with the solved grids).

use crate::conversation::Conversations;
use crate::pipeline::Built;
use crate::raw::RawGame;
use crate::tmx::TmxMap;
use crate::warnings::Warning;
use crate::waygrid;
use dhayavar_game_logic::grid::Grid;
use dhayavar_model::{EdgeKind, MapIdx, MapRect, NodeId, WalkBitmap, WayData, WayEdge, WayNode};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

/// Whether a map belongs to the pitch-black mine.
pub fn is_mine(map_id: &str) -> bool {
    map_id.starts_with("bwmfill") || map_id == "ratdom_bwm1"
}

/// Adds the teleport nodes and edges (before the walking edges are made, so
/// the new nodes get walks too).
pub(crate) fn teleports(
    raw: &RawGame,
    built: &Built,
    parsed: &[(String, TmxMap)],
    grids: &[WalkBitmap],
    nodes: &mut Vec<WayNode>,
    edges: &mut Vec<WayEdge>,
    warnings: &mut Vec<Warning>,
) {
    let mut scratch = Vec::new();
    let cx = Conversations::new(raw, &built.core, &mut scratch);
    let by_id: HashMap<&str, usize> = parsed.iter().enumerate().map(|(i, (id, _))| (id.as_str(), i)).collect();
    let mut at: HashMap<(usize, (u32, u32)), NodeId> =
        nodes.iter().enumerate().map(|(n, w)| ((w.map.index(), w.tile), n as NodeId)).collect();
    let mut seen: HashSet<(NodeId, NodeId)> = HashSet::new();
    let mut started: HashSet<usize> = HashSet::new();

    for (i, (map_id, t)) in parsed.iter().enumerate() {
        let triggers = t.scripts.iter().map(|s| (&s.name, s.rect, "script area")).chain(t.signs.iter().map(|s| (&s.name, s.rect, "sign")));
        for (name, rect, what) in triggers {
            let Some(&root) = cx.index.get(name.as_str()) else { continue };
            for p in reachable(&cx, root) {
                for r in cx.phrases[p].rewards.iter().filter(|r| r.reward_type == "mapchange") {
                    started.insert(p);
                    let (Some(dest), Some(place)) = (r.map_name.as_deref(), r.reward_id.as_deref()) else { continue };
                    let how = format!("{what} {name} on {map_id}, phrase {}", cx.phrases[p].id);
                    let Some(&j) = by_id.get(dest) else {
                        warn_ref(warnings, &cx.phrases[p].id, "map", dest);
                        continue;
                    };
                    let target = &parsed[j].1;
                    let Some(place_obj) = target.exits.iter().find(|e| e.name == place) else {
                        warn_ref(warnings, &cx.phrases[p].id, "place", &format!("{dest}/{place}"));
                        continue;
                    };
                    let (tw, th) = (target.tile_width.max(1) as i32, target.tile_height.max(1) as i32);
                    let arrival = (place_obj.rect.x.div_euclid(tw), place_obj.rect.y.div_euclid(th));
                    let arrival = match (u32::try_from(arrival.0), u32::try_from(arrival.1)) {
                        (Ok(x), Ok(y)) if grids[j].is_walkable(x, y) => (x, y),
                        _ => {
                            warn_ref(warnings, &cx.phrases[p].id, "walkable arrival tile", &format!("{dest}/{place}"));
                            continue;
                        }
                    };
                    let to = node(nodes, &mut at, j, arrival, place, place_obj.rect);
                    for tile in waygrid::tiles_of(t, rect).filter(|&(x, y)| grids[i].is_walkable(x, y)) {
                        let from = node(nodes, &mut at, i, tile, name, rect);
                        if seen.insert((from, to)) {
                            let id = edges.len() as u32;
                            edges.push(WayEdge { id, from, to, cost: 0, kind: EdgeKind::Teleport { how: how.clone() }, blockable: true });
                        }
                    }
                }
            }
        }
    }
    for (p, phrase) in cx.phrases.iter().enumerate() {
        let moves = phrase.rewards.iter().any(|r| r.reward_type == "mapchange");
        if moves && !started.contains(&p) && !phrase.id.starts_with("dbg_") {
            warnings.push(Warning::TeleportNotReachable { phrase: phrase.id.clone() });
        }
    }
}

fn warn_ref(warnings: &mut Vec<Warning>, phrase: &str, to_kind: &'static str, to: &str) {
    warnings.push(Warning::UnresolvedRef { from_kind: "phrase", from_id: phrase.to_string(), to_kind, to_id: to.to_string() });
}

fn node(
    nodes: &mut Vec<WayNode>,
    at: &mut HashMap<(usize, (u32, u32)), NodeId>,
    map: usize,
    tile: (u32, u32),
    name: &str,
    rect: MapRect,
) -> NodeId {
    *at.entry((map, tile)).or_insert_with(|| {
        nodes.push(WayNode { map: MapIdx(map as u32), name: name.to_string(), tile, rect, region: 0 });
        nodes.len() as NodeId - 1
    })
}

/// Phrases reachable from `root` through replies (including `root`).
fn reachable(cx: &Conversations, root: usize) -> Vec<usize> {
    let mut seen = HashSet::from([root]);
    let mut stack = vec![root];
    let mut out = Vec::new();
    while let Some(p) = stack.pop() {
        out.push(p);
        for r in cx.live_replies(p) {
            if let Some(n) = cx.next(r).filter(|n| seen.insert(*n)) {
                stack.push(n);
            }
        }
    }
    out
}

/// Turns walk edges that need a door swap into `DoorSwap` edges, then
/// replaces the mine by hops. Runs after the walking edges exist.
pub(crate) fn gate(parsed: &[(String, TmxMap)], data: &mut WayData, warnings: &mut Vec<Warning>, removed: &waygrid::RemovedStages) {
    mark_doors(parsed, data, removed);
    hop_over_mine(parsed, data, warnings);
}

fn mark_doors(parsed: &[(String, TmxMap)], data: &mut WayData, removed: &waygrid::RemovedStages) {
    let mut base_dist: HashMap<NodeId, Vec<Option<u32>>> = HashMap::new();
    for e in 0..data.edges.len() {
        if data.edges[e].kind != EdgeKind::Walk {
            continue;
        }
        let (from, to) = (&data.nodes[data.edges[e].from as usize], &data.nodes[data.edges[e].to as usize]);
        let m = from.map.index();
        let t = &parsed[m].1;
        if waygrid::walk_swaps(t).next().is_none() {
            continue;
        }
        let (from_id, from_tile, to_tile) = (data.edges[e].from, from.tile, to.tile);
        let base = base_dist.entry(from_id).or_insert_with(|| {
            let bitmap = waygrid::walk_bitmap_in(t, false, removed);
            Grid::new(&bitmap).distances_from(from_tile)
        });
        if base[(to_tile.1 * t.width + to_tile.0) as usize].is_some() {
            continue;
        }
        let path = Grid::new(&data.grids[m]).path(from_tile, to_tile).unwrap_or_default();
        let on_path: HashSet<(u32, u32)> = path.into_iter().collect();
        let mut names: Vec<&str> = waygrid::walk_swaps(t)
            .filter(|r| waygrid::tiles_of(t, r.rect).any(|tile| on_path.contains(&tile)))
            .map(|r| r.name.as_str())
            .collect();
        if names.is_empty() {
            names = waygrid::walk_swaps(t).map(|r| r.name.as_str()).collect();
        }
        names.dedup();
        data.edges[e].kind = EdgeKind::DoorSwap { condition: names.join(", ") };
        data.edges[e].blockable = true;
    }
}

fn hop_over_mine(parsed: &[(String, TmxMap)], data: &mut WayData, warnings: &mut Vec<Warning>) {
    let in_mine = |n: NodeId| is_mine(&parsed[data.nodes[n as usize].map.index()].0);
    let entries: Vec<(NodeId, NodeId)> =
        data.edges.iter().filter(|e| e.kind == EdgeKind::MapChange && !in_mine(e.from) && in_mine(e.to)).map(|e| (e.from, e.to)).collect();
    let exits: Vec<(NodeId, NodeId)> =
        data.edges.iter().filter(|e| e.kind == EdgeKind::MapChange && in_mine(e.from) && !in_mine(e.to)).map(|e| (e.from, e.to)).collect();
    if entries.is_empty() || exits.is_empty() {
        return;
    }

    // Distances inside the mine from every tile where the player lands.
    let mut inside: HashMap<NodeId, Vec<(NodeId, u32)>> = HashMap::new();
    for e in data.edges.iter().filter(|e| in_mine(e.from) && in_mine(e.to)) {
        inside.entry(e.from).or_default().push((e.to, e.cost));
    }
    // Only crossings that come out on another outside map count: going back
    // where one came from says nothing about how long the mine is.
    let map_of = |n: NodeId| data.nodes[n as usize].map;
    let mut from_landing: HashMap<NodeId, HashMap<NodeId, u32>> = HashMap::new();
    let mut costs: Vec<u32> = Vec::new();
    for &(x, start) in &entries {
        let dist = from_landing.entry(start).or_insert_with(|| {
            let mut dist: HashMap<NodeId, u32> = HashMap::from([(start, 0)]);
            let mut heap = BinaryHeap::from([Reverse((0u32, start))]);
            while let Some(Reverse((d, n))) = heap.pop() {
                if dist[&n] < d {
                    continue;
                }
                for &(next, c) in inside.get(&n).into_iter().flatten() {
                    if dist.get(&next).is_none_or(|&old| d + c < old) {
                        dist.insert(next, d + c);
                        heap.push(Reverse((d + c, next)));
                    }
                }
            }
            dist
        });
        costs.extend(exits.iter().filter(|&&(_, y)| map_of(y) != map_of(x)).filter_map(|(f, _)| dist.get(f).copied()));
    }
    costs.sort_unstable();
    let typical = costs.get(costs.len() / 2).copied().unwrap_or_else(|| {
        warnings.push(Warning::UnresolvedRef { from_kind: "mine", from_id: "bwmfill".into(), to_kind: "crossing", to_id: "none measured".into() });
        1
    });

    let doomed: Vec<bool> = data.edges.iter().map(|e| in_mine(e.from) || in_mine(e.to)).collect();
    let mut keep = doomed.iter().map(|d| !d);
    data.edges.retain(|_| keep.next().unwrap_or(true));
    let ins: HashSet<NodeId> = entries.iter().map(|&(from, _)| from).collect();
    let outs: HashSet<NodeId> = exits.iter().map(|&(_, to)| to).collect();
    let (mut ins, mut outs): (Vec<_>, Vec<_>) = (ins.into_iter().collect(), outs.into_iter().collect());
    ins.sort_unstable();
    outs.sort_unstable();
    for &a in &ins {
        for &b in outs.iter().filter(|&&b| data.nodes[b as usize].map != data.nodes[a as usize].map) {
            data.edges.push(WayEdge { id: 0, from: a, to: b, cost: typical, kind: EdgeKind::MineHop, blockable: false });
        }
    }
    for (i, e) in data.edges.iter_mut().enumerate() {
        e.id = i as u32;
    }
}
