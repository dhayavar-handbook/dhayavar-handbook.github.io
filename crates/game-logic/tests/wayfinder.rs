use dhayavar_game_logic::wayfinder::{find_route, Place, RouteError, Step};
use dhayavar_model::{EdgeKind, MapIdx, MapRect, WalkBitmap, WayData, WayEdge, WayNode};
use std::collections::HashSet;

/// Rows of `.` (walkable) and `#`.
fn grid(rows: &[&str]) -> WalkBitmap {
    let (width, height) = (rows[0].len() as u32, rows.len() as u32);
    let mut bits = vec![0u8; (width * height).div_ceil(8) as usize];
    for (y, r) in rows.iter().enumerate() {
        for (x, c) in r.chars().enumerate() {
            if c == '.' {
                let i = y * width as usize + x;
                bits[i / 8] |= 1 << (i % 8);
            }
        }
    }
    WalkBitmap { width, height, bits, blocked_moves: vec![] }
}

fn node(map: u32, tile: (u32, u32)) -> WayNode {
    WayNode { map: MapIdx(map), name: String::new(), tile, rect: MapRect { x: 0, y: 0, w: 32, h: 32 }, region: 0 }
}

fn edge(id: u32, from: u32, to: u32, cost: u32, kind: EdgeKind, blockable: bool) -> WayEdge {
    WayEdge { id, from, to, cost, kind, blockable }
}

fn at(map: u32, x: u32, y: u32) -> Place {
    Place { map: MapIdx(map), tile: (x, y) }
}

/// Map 0 is a corridor `.....` whose right end (4,0) leaves to map 1's (0,0);
/// map 1 is `.....` too. Nodes: 0 = exit on map 0 at (4,0), 1 = arrival on map 1 at (0,0).
fn two_maps() -> WayData {
    WayData {
        nodes: vec![node(0, (4, 0)), node(1, (0, 0))],
        edges: vec![edge(0, 0, 1, 0, EdgeKind::MapChange, false)],
        grids: vec![grid(&["....."]), grid(&["....."])],
    }
}

#[test]
fn same_map_same_region_is_one_walk() {
    let r = find_route(&two_maps(), at(0, 0, 0), at(0, 3, 0), &HashSet::new()).unwrap();
    assert_eq!(r, [Step::Walk { map: MapIdx(0), tiles: vec![(0, 0), (1, 0), (2, 0), (3, 0)] }]);
}

#[test]
fn start_equals_end_is_one_tile_walk() {
    let r = find_route(&two_maps(), at(0, 2, 0), at(0, 2, 0), &HashSet::new()).unwrap();
    assert_eq!(r, [Step::Walk { map: MapIdx(0), tiles: vec![(2, 0)] }]);
}

#[test]
fn start_not_walkable_errors() {
    let d = WayData { grids: vec![grid(&[".#."])], ..Default::default() };
    assert_eq!(find_route(&d, at(0, 1, 0), at(0, 0, 0), &HashSet::new()), Err(RouteError::StartNotWalkable));
    assert_eq!(find_route(&d, at(0, 9, 9), at(0, 0, 0), &HashSet::new()), Err(RouteError::StartNotWalkable));
    assert_eq!(find_route(&d, at(5, 0, 0), at(0, 0, 0), &HashSet::new()), Err(RouteError::StartNotWalkable));
}

#[test]
fn end_not_walkable_errors() {
    let d = WayData { grids: vec![grid(&[".#."])], ..Default::default() };
    assert_eq!(find_route(&d, at(0, 0, 0), at(0, 1, 0), &HashSet::new()), Err(RouteError::EndNotWalkable));
}

#[test]
fn walks_map_change_walks_across_maps() {
    let r = find_route(&two_maps(), at(0, 2, 0), at(1, 3, 0), &HashSet::new()).unwrap();
    assert_eq!(
        r,
        [
            Step::Walk { map: MapIdx(0), tiles: vec![(2, 0), (3, 0), (4, 0)] },
            Step::MapChange { edge: 0, from_map: MapIdx(0), to_map: MapIdx(1) },
            Step::Walk { map: MapIdx(1), tiles: vec![(0, 0), (1, 0), (2, 0), (3, 0)] },
        ]
    );
}

/// Map 0 is split in two regions by a wall; a door-swap edge joins node 0 (left) and node 1 (right).
fn split_map(blockable_door: bool) -> WayData {
    WayData {
        nodes: vec![node(0, (1, 0)), node(0, (3, 0))],
        edges: vec![edge(7, 0, 1, 0, EdgeKind::DoorSwap { condition: "lever".into() }, blockable_door)],
        grids: vec![grid(&["..#.."])],
    }
}

#[test]
fn different_regions_same_map_goes_via_exits_or_no_path() {
    let d = split_map(true);
    let r = find_route(&d, at(0, 0, 0), at(0, 4, 0), &HashSet::new()).unwrap();
    assert_eq!(r.len(), 3);
    assert_eq!(r[1], Step::DoorSwap { edge: 7, map: MapIdx(0), condition: "lever".into() });
    let nodoor = WayData { edges: vec![], ..d };
    assert_eq!(find_route(&nodoor, at(0, 0, 0), at(0, 4, 0), &HashSet::new()), Err(RouteError::NoPath));
}

#[test]
fn blocking_the_only_edge_gives_no_path_and_unblocking_restores() {
    let d = split_map(true);
    let (a, b) = (at(0, 0, 0), at(0, 4, 0));
    let first = find_route(&d, a, b, &HashSet::new()).unwrap();
    assert_eq!(find_route(&d, a, b, &HashSet::from([7])), Err(RouteError::NoPath));
    assert_eq!(find_route(&d, a, b, &HashSet::new()).unwrap(), first);
}

#[test]
fn blocked_alternative_is_taken() {
    let mut d = split_map(true);
    d.edges.push(edge(8, 0, 1, 10, EdgeKind::Teleport { how: "scroll".into() }, true));
    let (a, b) = (at(0, 0, 0), at(0, 4, 0));
    assert!(matches!(find_route(&d, a, b, &HashSet::new()).unwrap()[1], Step::DoorSwap { edge: 7, .. }));
    assert!(matches!(find_route(&d, a, b, &HashSet::from([7])).unwrap()[1], Step::Teleport { edge: 8, .. }));
}

#[test]
fn zero_cost_cycle_terminates() {
    let mut d = two_maps();
    d.edges.push(edge(1, 1, 0, 0, EdgeKind::Teleport { how: "back".into() }, true));
    assert!(find_route(&d, at(0, 0, 0), at(1, 4, 0), &HashSet::new()).is_ok());
    assert_eq!(find_route(&d, at(0, 0, 0), at(1, 4, 0), &HashSet::from([0])), Err(RouteError::NoPath));
}

#[test]
fn mine_hop_is_one_step() {
    let mut d = two_maps();
    d.edges = vec![edge(3, 0, 1, 40, EdgeKind::MineHop, true)];
    let r = find_route(&d, at(0, 4, 0), at(1, 0, 0), &HashSet::new()).unwrap();
    assert_eq!(r, [Step::MineHop { edge: 3 }]);
}
