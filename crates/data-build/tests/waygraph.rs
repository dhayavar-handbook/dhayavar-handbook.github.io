use base64::Engine;
use dhayavar_data_build::load::load_raw;
use dhayavar_data_build::pipeline::build_dataset;
use dhayavar_data_build::raw::{RawGame, RawMapFile};
use dhayavar_data_build::warnings::Warning;
use dhayavar_data_build::waygraph;
use dhayavar_model::{EdgeKind, WayData};
use flate2::{write::ZlibEncoder, Compression};
use std::io::Write;
use std::path::Path;

/// A map whose `Walkable` layer is given as rows of `#` (blocked) and `.`, plus `objects`.
fn map_xml(rows: &[&str], objects: &str) -> String {
    let (w, h) = (rows[0].len(), rows.len());
    let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
    for c in rows.concat().chars() {
        z.write_all(&u32::from(c == '#').to_le_bytes()).unwrap();
    }
    let data = base64::engine::general_purpose::STANDARD.encode(z.finish().unwrap());
    format!(
        r#"<map width="{w}" height="{h}" tilewidth="32" tileheight="32"><layer name="Walkable" width="{w}" height="{h}"><data encoding="base64" compression="zlib">{data}</data></layer><objectgroup name="Mapevents">{objects}</objectgroup></map>"#
    )
}

/// An exit (or arrival place) at tile `x`,`y` of `w`x`h` tiles leading to `map`/`place`.
fn exit(name: &str, (x, y, w, h): (i32, i32, i32, i32), map: &str, place: &str) -> String {
    format!(
        r#"<object name="{name}" type="mapchange" x="{}" y="{}" width="{}" height="{}"><properties><property name="map" value="{map}"/><property name="place" value="{place}"/></properties></object>"#,
        x * 32,
        y * 32,
        w * 32,
        h * 32
    )
}

fn game(maps: Vec<(&str, String)>) -> RawGame {
    RawGame { worldmap_xml: "<worldmap/>".into(), maps: maps.into_iter().map(|(id, xml)| RawMapFile { id: id.into(), xml }).collect(), ..RawGame::default() }
}

fn way(raw: RawGame) -> (WayData, Vec<Warning>, dhayavar_data_build::pipeline::Built) {
    let (built, mut warnings) = build_dataset(raw.clone());
    let data = waygraph::build(&raw, &built, &mut warnings);
    (data, warnings, built)
}

/// Node of map `map_id` named `name` standing on tile x.
fn node(data: &WayData, built: &dhayavar_data_build::pipeline::Built, map_id: &str, name: &str, x: u32) -> u32 {
    data.nodes
        .iter()
        .position(|n| built.maps[n.map.index()].id == map_id && n.name == name && n.tile.0 == x)
        .unwrap_or_else(|| panic!("no node {map_id}/{name} at x{x}")) as u32
}

fn has_walk(data: &WayData, a: u32, b: u32) -> Option<u32> {
    data.edges.iter().find(|e| e.kind == EdgeKind::Walk && e.from == a && e.to == b).map(|e| e.cost)
}

/// Map `a`: `..#..` is two rooms with exits A, B in the left one and C, D in the right one;
/// map `b` is a corridor holding the places the exits lead to, each leading back.
fn two_rooms() -> RawGame {
    let a = [("A", 0), ("B", 1), ("C", 3), ("D", 4)];
    let a_objects: String = a.iter().map(|&(n, x)| exit(n, (x, 0, 1, 1), "b", &format!("p{n}"))).collect();
    let b_objects: String = a.iter().map(|&(n, x)| exit(&format!("p{n}"), (x, 0, 1, 1), "a", n)).collect();
    game(vec![("a", map_xml(&["..#.."], &a_objects)), ("b", map_xml(&["....."], &b_objects))])
}

#[test]
fn unconnected_exits_get_no_walk_edge() {
    let (data, warnings, built) = way(two_rooms());
    assert!(!warnings.iter().any(|w| matches!(w, Warning::UnresolvedRef { from_kind: "exit", .. })), "{warnings:?}");
    let n = |name, x| node(&data, &built, "a", name, x);
    let (a, b, c, d) = (n("A", 0), n("B", 1), n("C", 3), n("D", 4));
    assert_eq!(has_walk(&data, a, b), Some(1));
    assert_eq!(has_walk(&data, b, a), Some(1));
    assert_eq!(has_walk(&data, c, d), Some(1));
    assert_eq!(has_walk(&data, a, c), None);
    assert_eq!(has_walk(&data, d, b), None);
    assert_eq!(data.nodes[a as usize].region, data.nodes[b as usize].region);
    assert_ne!(data.nodes[a as usize].region, data.nodes[c as usize].region);
}

#[test]
fn every_map_change_edge_target_exists() {
    let (data, _, built) = way(two_rooms());
    let maps = data.grids.len();
    assert_eq!(maps, built.maps.len());
    let changes: Vec<_> = data.edges.iter().filter(|e| e.kind == EdgeKind::MapChange).collect();
    assert_eq!(changes.len(), 8);
    for e in changes {
        assert_eq!(e.cost, 0);
        let (from, to) = (&data.nodes[e.from as usize], &data.nodes[e.to as usize]);
        assert!(to.map.index() < maps);
        assert!(data.grids[to.map.index()].is_walkable(to.tile.0, to.tile.1));
        assert_ne!(from.map, to.map);
    }
    let ids: Vec<u32> = data.edges.iter().map(|e| e.id).collect();
    assert_eq!(ids, (0..data.edges.len() as u32).collect::<Vec<_>>());
}

#[test]
fn missing_place_is_dropped_with_a_warning() {
    let a = exit("A", (0, 0, 1, 1), "b", "nowhere");
    let (data, warnings, _) = way(game(vec![("a", map_xml(&["..."], &a)), ("b", map_xml(&["..."], ""))]));
    assert!(data.edges.is_empty() && data.nodes.is_empty());
    assert!(
        warnings.iter().any(|w| matches!(w, Warning::UnresolvedRef { from_kind: "exit", to_kind: "place", from_id, .. } if from_id == "a/A")),
        "{warnings:?}"
    );
}

#[test]
fn a_big_exit_lands_each_tile_on_the_matching_tile_of_the_place_and_clamps_past_its_size() {
    // Exit of 3 tiles leads to a 2-tile place: offsets 0, 1, then the last tile again.
    let a = exit("wide", (0, 0, 3, 1), "b", "pb");
    let b = exit("pb", (1, 0, 2, 1), "a", "wide");
    let (data, warnings, built) = way(game(vec![("a", map_xml(&["..."], &a)), ("b", map_xml(&["....."], &b))]));
    assert!(!warnings.iter().any(|w| matches!(w, Warning::UnresolvedRef { from_kind: "exit", .. })), "{warnings:?}");
    let mut arrivals: Vec<(u32, u32)> = data
        .edges
        .iter()
        .filter(|e| e.kind == EdgeKind::MapChange && built.maps[data.nodes[e.from as usize].map.index()].id == "a")
        .map(|e| (data.nodes[e.from as usize].tile.0, data.nodes[e.to as usize].tile.0))
        .collect();
    arrivals.sort();
    assert_eq!(arrivals, [(0, 1), (1, 2), (2, 2)]);
}

#[test]
fn an_arrival_on_an_unwalkable_tile_drops_the_edge_with_a_warning() {
    let a = exit("A", (0, 0, 1, 1), "b", "pb");
    let b = exit("pb", (1, 0, 1, 1), "a", "A");
    let (data, warnings, _) = way(game(vec![("a", map_xml(&["..."], &a)), ("b", map_xml(&[".#."], &b))]));
    assert!(data.edges.is_empty());
    assert!(warnings.iter().any(|w| matches!(w, Warning::UnresolvedRef { to_kind: "walkable arrival tile", .. })), "{warnings:?}");
}

fn real_game() -> RawGame {
    let dir = std::env::var("DHAYAVAR_GAME_DIR").expect("set DHAYAVAR_GAME_DIR");
    load_raw(Path::new(&dir)).expect("real data loads")
}

#[test]
#[ignore = "needs DHAYAVAR_GAME_DIR pointing at a real game checkout"]
fn real_graph_holds_its_invariants() {
    let raw = real_game();
    let (built, mut warnings) = build_dataset(raw.clone());
    let started = std::time::Instant::now();
    let data = waygraph::build(&raw, &built, &mut warnings);
    println!("way build {:?}: {} nodes, {} edges, blob {} bytes", started.elapsed(), data.nodes.len(), data.edges.len(), data.to_bytes().len());
    assert_eq!(data.grids.len(), built.maps.len());
    for e in &data.edges {
        let (from, to) = (&data.nodes[e.from as usize], &data.nodes[e.to as usize]);
        assert!(data.grids[from.map.index()].is_walkable(from.tile.0, from.tile.1));
        assert!(data.grids[to.map.index()].is_walkable(to.tile.0, to.tile.1));
        match e.kind {
            EdgeKind::Walk => assert!(from.map == to.map && from.region == to.region, "walk edge {e:?} leaves its region"),
            EdgeKind::MapChange => assert_eq!(e.cost, 0),
            _ => {}
        }
    }
    let unresolved = warnings.iter().filter(|w| matches!(w, Warning::UnresolvedRef { from_kind: "exit", .. })).count();
    println!("dropped exits: {unresolved}");
}
