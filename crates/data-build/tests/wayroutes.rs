//! Route search on the real game data (needs `DHAYAVAR_GAME_DIR`).

use dhayavar_data_build::load::load_raw;
use dhayavar_data_build::pipeline::{build_dataset, Built};
use dhayavar_game_logic::grid::Grid;
use dhayavar_game_logic::wayfinder::{find_route, Place, Step};
use dhayavar_model::{EdgeKind, WayData};
use std::collections::HashSet;
use std::path::Path;

fn real() -> (WayData, Built) {
    let dir = std::env::var("DHAYAVAR_GAME_DIR").expect("set DHAYAVAR_GAME_DIR");
    let (built, _) = build_dataset(load_raw(Path::new(&dir)).expect("real data loads"));
    (built.way.clone(), built)
}

#[test]
#[ignore = "needs DHAYAVAR_GAME_DIR pointing at a real game checkout"]
fn random_pairs_in_one_map_match_flood_fill() {
    let (data, _) = real();
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    let mut next = |m: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % m
    };
    let mut checked = 0;
    while checked < 20 {
        let m = next(data.grids.len());
        let g = &data.grids[m];
        let tiles: Vec<(u32, u32)> =
            (0..g.height).flat_map(|y| (0..g.width).map(move |x| (x, y))).filter(|&(x, y)| g.is_walkable(x, y)).collect();
        if tiles.len() < 2 {
            continue;
        }
        let (a, b) = (tiles[next(tiles.len())], tiles[next(tiles.len())]);
        let want = Grid::new(g).distances_from(a)[(b.1 * g.width + b.0) as usize];
        let map = dhayavar_model::MapIdx(m as u32);
        let got = find_route(&data, Place { map, tile: a }, Place { map, tile: b }, &HashSet::new());
        match (want, got) {
            (Some(d), Ok(steps)) => {
                // The graph may beat walking only through a cost-free link; a walk alone must not be longer.
                if let [Step::Walk { tiles, .. }] = steps.as_slice() {
                    assert_eq!(tiles.len() as u32 - 1, d, "map {m} {a:?} -> {b:?}");
                }
            }
            (None, _) => {}
            (Some(_), Err(e)) => panic!("map {m} {a:?} -> {b:?}: {e:?}"),
        }
        checked += 1;
    }
}

#[test]
#[ignore = "needs DHAYAVAR_GAME_DIR pointing at a real game checkout"]
fn known_teleport_route_uses_the_teleport() {
    // No Blackwater teleport survives in the game's conversations; the brightport trapdoor is the known one.
    let (data, _) = real();
    let e = data
        .edges
        .iter()
        .find(|e| matches!(&e.kind, EdgeKind::Teleport { how } if how.contains("brightport_trapdoor1")))
        .expect("trapdoor teleport");
    let (from, to) = (&data.nodes[e.from as usize], &data.nodes[e.to as usize]);
    let steps = find_route(&data, Place { map: from.map, tile: from.tile }, Place { map: to.map, tile: to.tile }, &HashSet::new()).unwrap();
    assert!(steps.iter().any(|s| matches!(s, Step::Teleport { edge, .. } if *edge == e.id)), "{steps:?}");
    let blocked = find_route(&data, Place { map: from.map, tile: from.tile }, Place { map: to.map, tile: to.tile }, &HashSet::from([e.id]));
    assert!(!blocked.is_ok_and(|s| s.iter().any(|s| matches!(s, Step::Teleport { edge, .. } if *edge == e.id))));
}

#[test]
#[ignore = "needs DHAYAVAR_GAME_DIR pointing at a real game checkout"]
fn mine_appears_as_one_step() {
    let (data, _) = real();
    let e = data.edges.iter().find(|e| e.kind == EdgeKind::MineHop).expect("a mine hop");
    let (from, to) = (&data.nodes[e.from as usize], &data.nodes[e.to as usize]);
    let steps = find_route(&data, Place { map: from.map, tile: from.tile }, Place { map: to.map, tile: to.tile }, &HashSet::new()).unwrap();
    assert_eq!(steps, [Step::MineHop { edge: e.id }]);
}

#[test]
#[ignore = "needs DHAYAVAR_GAME_DIR pointing at a real game checkout"]
fn crossglen_to_blackwater_mountain_has_a_route() {
    // The Ratdom "bad dream" key areas seal Crossglen's exits only while the dream runs;
    // the game removes that stage afterwards, so the solved world must leave the village.
    let (data, built) = real();
    let place = |id: &str, tile| Place { map: dhayavar_model::MapIdx(built.core.maps.iter().position(|m| m.id == id).unwrap() as u32), tile };
    let route = find_route(&data, place("crossglen", (5, 6)), place("blackwater_mountain5", (9, 12)), &HashSet::new());
    assert!(route.is_ok(), "{route:?}");
}
