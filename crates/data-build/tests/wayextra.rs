use base64::Engine;
use dhayavar_data_build::load::load_raw;
use dhayavar_data_build::pipeline::{build_dataset, Built};
use dhayavar_data_build::raw::{RawGame, RawMapFile, RawPhrase, RawReward};
use dhayavar_data_build::warnings::Warning;
use dhayavar_data_build::waygraph;
use dhayavar_model::{EdgeKind, WayData};
use flate2::{write::ZlibEncoder, Compression};
use std::collections::{HashSet, VecDeque};
use std::io::Write;
use std::path::Path;

fn layer(name: &str, rows: &[&str]) -> String {
    let (w, h) = (rows[0].len(), rows.len());
    let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
    for c in rows.concat().chars() {
        z.write_all(&u32::from(c == '#').to_le_bytes()).unwrap();
    }
    let data = base64::engine::general_purpose::STANDARD.encode(z.finish().unwrap());
    format!(r#"<layer name="{name}" width="{w}" height="{h}"><data encoding="base64" compression="zlib">{data}</data></layer>"#)
}

/// A map with the given tile layers (name, rows) and objects.
fn map_xml(layers: &[(&str, &[&str])], objects: &str) -> String {
    let (w, h) = (layers[0].1[0].len(), layers[0].1.len());
    let layers: String = layers.iter().map(|(n, r)| layer(n, r)).collect();
    format!(r#"<map width="{w}" height="{h}" tilewidth="32" tileheight="32">{layers}<objectgroup name="Mapevents">{objects}</objectgroup></map>"#)
}

fn tile_object(name: &str, kind: &str, (x, y, w, h): (i32, i32, i32, i32), props: &[(&str, &str)]) -> String {
    let props: String = props.iter().map(|(k, v)| format!(r#"<property name="{k}" value="{v}"/>"#)).collect();
    format!(r#"<object name="{name}" type="{kind}" x="{}" y="{}" width="{}" height="{}"><properties>{props}</properties></object>"#, x * 32, y * 32, w * 32, h * 32)
}

fn exit(name: &str, rect: (i32, i32, i32, i32), map: &str, place: &str) -> String {
    tile_object(name, "mapchange", rect, &[("map", map), ("place", place)])
}

fn phrase(id: &str, moves_to: Option<(&str, &str)>) -> RawPhrase {
    let rewards = moves_to
        .map(|(map, place)| RawReward { reward_type: "mapchange".into(), reward_id: Some(place.into()), map_name: Some(map.into()), value: None })
        .into_iter()
        .collect();
    RawPhrase { id: id.into(), rewards, ..RawPhrase::default() }
}

fn game(maps: Vec<(&str, String)>, phrases: Vec<RawPhrase>) -> RawGame {
    RawGame {
        worldmap_xml: "<worldmap/>".into(),
        maps: maps.into_iter().map(|(id, xml)| RawMapFile { id: id.into(), xml }).collect(),
        phrases,
        ..RawGame::default()
    }
}

fn way(raw: RawGame) -> (WayData, Vec<Warning>, Built) {
    let (built, mut warnings) = build_dataset(raw.clone());
    let data = waygraph::build(&raw, &built, &mut warnings);
    (data, warnings, built)
}

fn map_id<'a>(data: &WayData, built: &'a Built, node: u32) -> &'a str {
    &built.maps[data.nodes[node as usize].map.index()].id
}

/// Map `a` has a script area `go` on tile 1 starting a phrase that moves the player to `b/arrive` (tile 3).
fn teleport_game() -> RawGame {
    let a = tile_object("go", "script", (1, 0, 1, 1), &[("when", "enter")]) + &exit("east", (4, 0, 1, 1), "b", "pb");
    let b = exit("arrive", (3, 0, 1, 1), "a", "east") + &exit("pb", (0, 0, 1, 1), "a", "east");
    game(
        vec![("a", map_xml(&[("Walkable", &["....."])], &a)), ("b", map_xml(&[("Walkable", &["....."])], &b))],
        vec![
            phrase("go", None),
            phrase("go_2", Some(("b", "arrive"))),
            phrase("npc_talk", Some(("b", "arrive"))),
            phrase("dbg_teleport_x", Some(("b", "arrive"))),
        ],
    )
}

fn with_reply(mut raw: RawGame, from: &str, to: &str) -> RawGame {
    let p = raw.phrases.iter_mut().find(|p| p.id == from).unwrap();
    p.replies.push(dhayavar_data_build::raw::RawReply { text: Some("ok".into()), next_phrase_id: Some(to.into()), requires: vec![] });
    raw
}

#[test]
fn a_phrase_started_by_a_script_area_gets_a_blockable_teleport_edge() {
    let (data, warnings, built) = way(with_reply(teleport_game(), "go", "go_2"));
    let tele: Vec<_> = data.edges.iter().filter(|e| matches!(e.kind, EdgeKind::Teleport { .. })).collect();
    assert_eq!(tele.len(), 1, "{tele:?}");
    let e = tele[0];
    assert!(e.blockable && e.cost == 0);
    assert_eq!((map_id(&data, &built, e.from), data.nodes[e.from as usize].tile), ("a", (1, 0)));
    assert_eq!((map_id(&data, &built, e.to), data.nodes[e.to as usize].tile), ("b", (3, 0)));
    let EdgeKind::Teleport { how } = &e.kind else { unreachable!() };
    assert!(how.contains("go") && how.contains("go_2"), "{how}");
    // The teleport source is walkable from the east exit of `a`'s arrival side: walks reach it.
    assert!(data.edges.iter().any(|w| w.kind == EdgeKind::Walk && w.to == e.from), "no walk edge reaches the script tile");
    // An NPC phrase is reported, a debug one is not.
    assert!(warnings.contains(&Warning::TeleportNotReachable { phrase: "npc_talk".into() }), "{warnings:?}");
    assert!(!warnings.iter().any(|w| matches!(w, Warning::TeleportNotReachable { phrase } if phrase.starts_with("dbg_"))));
}

#[test]
fn a_teleport_to_a_missing_place_is_dropped_with_a_warning() {
    let mut raw = teleport_game();
    raw.phrases[1] = phrase("go_2", Some(("b", "nowhere")));
    let (data, warnings, _) = way(with_reply(raw, "go", "go_2"));
    assert!(!data.edges.iter().any(|e| matches!(e.kind, EdgeKind::Teleport { .. })));
    assert!(warnings.iter().any(|w| matches!(w, Warning::UnresolvedRef { from_kind: "phrase", to_kind: "place", .. })), "{warnings:?}");
}

/// Map `m`: `A` at the left, a wall column, `B` at the right. A swap opens the wall (or does not).
fn door_game(swap_requires: &[(&str, &str)]) -> RawGame {
    let mut props = vec![("Walkable", "Open")];
    props.extend_from_slice(swap_requires);
    let objects = exit("A", (0, 0, 1, 1), "o", "pa") + &exit("B", (4, 0, 1, 1), "o", "pb") + &tile_object("open_door", "replace", (2, 0, 1, 1), &props);
    let o = exit("pa", (0, 0, 1, 1), "m", "A") + &exit("pb", (1, 0, 1, 1), "m", "B");
    game(
        vec![("m", map_xml(&[("Walkable", &["..#.."]), ("Open", &["....."])], &objects)), ("o", map_xml(&[("Walkable", &["..."])], &o))],
        vec![],
    )
}

fn walk_kind(data: &WayData, built: &Built, from_name: &str, to_name: &str) -> Option<(EdgeKind, bool)> {
    data.edges
        .iter()
        .find(|e| data.nodes[e.from as usize].name == from_name && data.nodes[e.to as usize].name == to_name && map_id(data, built, e.from) == "m")
        .map(|e| (e.kind.clone(), e.blockable))
}

#[test]
fn teleport_and_door_edges_are_blockable_walks_are_not() {
    let (data, _, built) = way(door_game(&[]));
    // `pa` (arrival at tile 0) to `B`: only a walk through the opened wall.
    let (kind, blockable) = walk_kind(&data, &built, "A", "B").expect("door route exists");
    assert_eq!(kind, EdgeKind::DoorSwap { condition: "open_door".into() });
    assert!(blockable);
    // A plain walk next to it is not blockable.
    assert!(data.edges.iter().filter(|e| e.kind == EdgeKind::Walk).all(|e| !e.blockable));
    // A swap that needs an item is not applied: no route, no door edge.
    let (data, _, built) = way(door_game(&[("requireType", "inventoryKeep"), ("requireId", "key")]));
    assert!(walk_kind(&data, &built, "A", "B").is_none());
    assert!(!data.edges.iter().any(|e| matches!(e.kind, EdgeKind::DoorSwap { .. })));
}

/// `out1` and `out2` are joined only through the mine maps `bwmfill1` and `bwmfill2`.
fn mine_game() -> RawGame {
    let out1 = exit("in", (0, 0, 1, 1), "bwmfill1", "west");
    let out2 = exit("out", (0, 0, 1, 1), "bwmfill2", "east");
    let f1 = exit("west", (0, 0, 1, 1), "out1", "in") + &exit("next", (5, 0, 1, 1), "bwmfill2", "prev");
    let f2 = exit("prev", (0, 0, 1, 1), "bwmfill1", "next") + &exit("east", (5, 0, 1, 1), "out2", "out");
    let row = &["......"];
    game(
        vec![
            ("out1", map_xml(&[("Walkable", row)], &out1)),
            ("bwmfill1", map_xml(&[("Walkable", row)], &f1)),
            ("bwmfill2", map_xml(&[("Walkable", row)], &f2)),
            ("out2", map_xml(&[("Walkable", row)], &out2)),
        ],
        vec![],
    )
}

fn mine_edges_only_hop(data: &WayData, built: &Built) {
    let in_mine = |n: u32| map_id(data, built, n).starts_with("bwmfill") || map_id(data, built, n) == "ratdom_bwm1";
    let stray: Vec<_> = data.edges.iter().filter(|e| in_mine(e.from) || in_mine(e.to)).collect();
    assert!(stray.is_empty(), "edges touch the mine but are not hops: {stray:?}");
}

#[test]
fn mine_is_a_single_hop() {
    let (data, _, built) = way(mine_game());
    mine_edges_only_hop(&data, &built);
    let hops: Vec<_> = data.edges.iter().filter(|e| e.kind == EdgeKind::MineHop).collect();
    // One hop each way, and no other way between the two outside maps.
    let ends: Vec<(&str, &str)> = hops.iter().map(|e| (map_id(&data, &built, e.from), map_id(&data, &built, e.to))).collect();
    assert_eq!(ends, [("out1", "out2"), ("out2", "out1")]);
    // The cost is the walk across the mine: 5 steps in bwmfill1, then 5 in bwmfill2.
    assert!(hops.iter().all(|e| e.cost == 10 && !e.blockable));
    let ids: Vec<u32> = data.edges.iter().map(|e| e.id).collect();
    assert_eq!(ids, (0..data.edges.len() as u32).collect::<Vec<_>>());
}

fn real_graph() -> (WayData, Vec<Warning>, Built) {
    let dir = std::env::var("DHAYAVAR_GAME_DIR").expect("set DHAYAVAR_GAME_DIR");
    let raw = load_raw(Path::new(&dir)).expect("real data loads");
    way(raw)
}

#[test]
#[ignore = "needs DHAYAVAR_GAME_DIR pointing at a real game checkout"]
fn brightport_trapdoor_has_an_edge() {
    // The game has no Blackwater teleport left in its non-debug conversations;
    // this brightport trapdoor is a script-area teleport in the same data.
    let (data, _, built) = real_graph();
    let e = data
        .edges
        .iter()
        .find(|e| matches!(&e.kind, EdgeKind::Teleport { how } if how.contains("brightport_trapdoor1")))
        .expect("trapdoor teleport");
    assert!(e.blockable);
    assert_eq!(map_id(&data, &built, e.from), "brightport_school4");
    assert_eq!((map_id(&data, &built, e.to), data.nodes[e.to as usize].tile), ("brightport_school11", (2, 1)));
}

#[test]
#[ignore = "needs DHAYAVAR_GAME_DIR pointing at a real game checkout"]
fn ratdom_route_exists_without_a_hand_written_list() {
    let (data, _, built) = real_graph();
    let find = |name: &str| {
        data.nodes.iter().position(|n| built.maps[n.map.index()].id == "ratdom_maze_434b" && n.name == name).unwrap() as u32
    };
    let (west, down1) = (find("west"), find("down1"));
    let reaches = |allow_doors: bool| {
        let mut seen = HashSet::from([west]);
        let mut queue = VecDeque::from([west]);
        while let Some(n) = queue.pop_front() {
            for e in data.edges.iter().filter(|e| e.from == n) {
                if !allow_doors && matches!(e.kind, EdgeKind::DoorSwap { .. }) {
                    continue;
                }
                if seen.insert(e.to) {
                    queue.push_back(e.to);
                }
            }
        }
        seen.contains(&down1)
    };
    assert!(reaches(true), "no route from ratdom_maze_434b/west to down1");
    assert!(!reaches(false), "the route should need a door swap");
    let door = data.edges.iter().find(|e| matches!(&e.kind, EdgeKind::DoorSwap { condition } if condition == "ratdom_nondisplay:70"));
    assert!(door.is_some_and(|e| e.blockable));
}

#[test]
#[ignore = "needs DHAYAVAR_GAME_DIR pointing at a real game checkout"]
fn real_mine_is_only_reached_through_hops() {
    let (data, _, built) = real_graph();
    let in_mine = |n: u32| {
        let id = map_id(&data, &built, n);
        id.starts_with("bwmfill") || id == "ratdom_bwm1"
    };
    assert!(data.edges.iter().all(|e| !(in_mine(e.from) || in_mine(e.to))));
    assert!(data.edges.iter().any(|e| e.kind == EdgeKind::MineHop));
}
