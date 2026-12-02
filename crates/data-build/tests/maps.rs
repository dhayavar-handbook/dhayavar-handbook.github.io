use dhayavar_data_build::load::load_raw;
use dhayavar_data_build::pipeline::build_dataset;
use dhayavar_data_build::raw::*;
use dhayavar_data_build::warnings::Warning;
use dhayavar_model::*;
use serde_json::json;
use std::path::Path;

fn map_xml(objects: &str) -> String {
    format!(r#"<map width="4" height="3" tilewidth="32" tileheight="32">{objects}</map>"#)
}

fn spawn(name: &str, group: Option<&str>) -> String {
    let prop = group.map(|g| format!(r#"<properties><property name="spawngroup" value="{g}"/></properties>"#));
    format!(
        r#"<objectgroup name="Spawn"><object name="{name}" type="spawn" x="32" y="64" width="64" height="32">{}</object></objectgroup>"#,
        prop.unwrap_or_default()
    )
}

fn exit(name: &str, to: &str, place: &str) -> String {
    format!(
        r#"<objectgroup name="Mapevents"><object name="{name}" type="mapchange" x="0" y="32" width="32" height="32"><properties><property name="map" value="{to}"/><property name="place" value="{place}"/></properties></object></objectgroup>"#
    )
}

fn raw_map(id: &str, objects: &str) -> RawMapFile {
    RawMapFile { id: id.into(), xml: map_xml(objects) }
}

fn game(maps: Vec<RawMapFile>, worldmap: &str) -> RawGame {
    RawGame {
        monsters: serde_json::from_value(json!([
            { "id": "wolf", "name": "Wolf", "maxHP": 20 },
            { "id": "bandit_leader", "name": "Bandit leader", "maxHP": 40, "spawnGroup": "camp" },
            { "id": "bandit_thug", "name": "Bandit thug", "maxHP": 30, "spawnGroup": "camp" },
            { "id": "rat", "name": "Rat", "maxHP": 5, "spawnGroup": "rat" },
            { "id": "hermit", "name": "Hermit" }
        ]))
        .unwrap(),
        droplists: serde_json::from_value(json!([{ "id": "chest_loot", "items": [] }])).unwrap(),
        phrases: serde_json::from_value(json!([{ "id": "sign_hello", "message": "Welcome!" }])).unwrap(),
        maps,
        worldmap_xml: worldmap.into(),
        ..RawGame::default()
    }
}

fn actor_idx(ds: &Dataset, id: &str) -> ActorIdx {
    ActorIdx(ds.actors.iter().position(|a| a.id == id).unwrap() as u32)
}

fn map_idx(ds: &Dataset, id: &str) -> MapIdx {
    MapIdx(ds.maps.iter().position(|m| m.id == id).unwrap() as u32)
}

const WORLD: &str = r#"<worldmap><segment id="world1" x="0" y="0">
    <map id="m1" x="10" y="20"/><map id="m2" x="40" y="20"/></segment></worldmap>"#;

fn spawn_world() -> RawGame {
    game(
        vec![
            raw_map("m1", &spawn("wolf_1", Some("Wolf"))),
            raw_map("m2", &(spawn("camp_north", Some("camp")) + &spawn("rat", None))),
            raw_map("m3", &spawn("wolf_2", Some("wolf"))),
        ],
        WORLD,
    )
}

#[test]
fn spawn_group_join_fills_actor_locations() {
    let (ds, _) = build_dataset(spawn_world());
    let loc = |id: &str| ds.actors[actor_idx(&ds, id).index()].locations.clone();
    let (m1, m2, m3) = (map_idx(&ds, "m1"), map_idx(&ds, "m2"), map_idx(&ds, "m3"));
    // Matched through the actor id (case-insensitively), on two maps.
    assert_eq!(loc("wolf"), [m1, m3]);
    // Matched through `spawnGroup`; one zone serves both bandits.
    assert_eq!(loc("bandit_leader"), [m2]);
    assert_eq!(loc("bandit_thug"), [m2]);
    // Id equal to spawnGroup is not counted twice.
    assert_eq!(loc("rat"), [m2]);
    assert!(loc("hermit").is_empty());
    // And the reverse link on the map.
    let on_m2: Vec<&str> = ds.maps[m2.index()].actors.iter().map(|a| ds.actors[a.index()].id.as_str()).collect();
    assert_eq!(on_m2, ["bandit_leader", "bandit_thug", "rat"]);
    let zone = &ds.map_details.details[m2.index()].spawns[0];
    assert_eq!((zone.name.as_str(), zone.spawn_group.as_str(), zone.quantity), ("camp_north", "camp", 1));
    assert_eq!(zone.rect, MapRect { x: 32, y: 64, w: 64, h: 32 });
}

#[test]
fn spawn_area_lookup_resolves_reward_to_monsters() {
    let (ds, _) = build_dataset(spawn_world());
    let (leader, thug) = (actor_idx(&ds, "bandit_leader"), actor_idx(&ds, "bandit_thug"));
    assert_eq!(ds.spawn_area_monsters("m2", "camp_north"), [leader, thug]);
    // The zone name is the reward id, not the spawn group.
    assert_eq!(ds.spawn_area_monsters("m1", "wolf_1"), [actor_idx(&ds, "wolf")]);
    assert!(ds.spawn_area_monsters("m2", "camp").is_empty(), "group name is not a zone name");
    assert!(ds.spawn_area_monsters("m1", "camp_north").is_empty(), "zone is on another map");
    assert!(ds.spawn_area_monsters("nowhere", "wolf_1").is_empty());
}

#[test]
fn maps_in_no_segment_are_listed_as_unplaced() {
    let (ds, warnings) = build_dataset(spawn_world());
    let (m1, m2, m3) = (map_idx(&ds, "m1"), map_idx(&ds, "m2"), map_idx(&ds, "m3"));
    assert_eq!(ds.unplaced_maps, [m3]);
    assert_eq!(ds.maps[m1.index()].segment, Some(0));
    assert_eq!(ds.maps[m3.index()].segment, None);
    let seg = &ds.segments[0];
    assert_eq!(seg.id, "world1");
    assert_eq!(seg.maps, [m1, m2]);
    assert_eq!(seg.positions, [(10, 20), (40, 20)]);
    // world1 is the overworld group.
    assert_eq!(ds.groups[0].kind, GroupKind::Overworld);
    assert_eq!(ds.groups[0].levels[0].segment, 0);
    assert_eq!(ds.maps[m1.index()].width, 4);
    assert!(!warnings.iter().any(|w| matches!(w, Warning::MapInSeveralSegments { .. })));
}

#[test]
fn exits_signs_and_containers_resolve_and_bad_references_warn() {
    let objects = exit("east", "m2", "west")
        + &exit("ghost", "nowhere", "x")
        + r#"<objectgroup name="Signs"><object name="sign_hello" type="sign" x="0" y="0" width="32" height="32"/>
             <object name="sign_lost" type="sign" x="32" y="0" width="32" height="32"/></objectgroup>
             <objectgroup name="Keys"><object name="chest_loot" type="container" x="0" y="0" width="32" height="32"/>
             <object name="empty_chest" type="container" x="0" y="0" width="32" height="32"/></objectgroup>
             <objectgroup name="Scripts"><object name="s1" type="script" x="0" y="0" width="32" height="32"><properties><property name="when" value="enter"/></properties></object></objectgroup>"#;
    let (ds, warnings) = build_dataset(game(vec![raw_map("m1", &objects), raw_map("m2", "")], WORLD));
    let (m1, m2) = (map_idx(&ds, "m1"), map_idx(&ds, "m2"));
    let d = &ds.map_details.details[m1.index()];
    assert_eq!(d.exits[0].target, Some(m2));
    assert_eq!((d.exits[0].to_map.as_str(), d.exits[0].place.as_str()), ("m2", "west"));
    assert_eq!(d.exits[1].target, None);
    assert_eq!(ds.maps[m1.index()].exits, [m2]);
    assert_eq!(d.signs[0].message, "Welcome!");
    assert_eq!(d.signs[1].message, "");
    assert!(d.containers[0].droplist.is_some());
    assert!(d.containers[1].droplist.is_none());
    assert_eq!(d.scripts[0].when, "enter");
    let unresolved = |kind: &str, to: &str| {
        warnings.iter().any(|w| matches!(w, Warning::UnresolvedRef { to_kind, to_id, .. } if *to_kind == kind && to_id == to))
    };
    assert!(unresolved("map", "nowhere"));
    assert!(unresolved("phrase", "sign_lost"));
    assert!(unresolved("droplist", "empty_chest"));
}

#[test]
fn broken_maps_and_dangling_segment_entries_warn_without_panicking() {
    let maps = vec![raw_map("m1", ""), RawMapFile { id: "broken".into(), xml: "<map".into() }];
    let world = r#"<worldmap><segment id="world1" x="0" y="0"><map id="m1" x="0" y="0"/><map id="ghost" x="1" y="1"/></segment>
        <segment id="other" x="0" y="0"><map id="m1" x="5" y="5"/></segment></worldmap>"#;
    let (ds, warnings) = build_dataset(game(maps, world));
    assert_eq!(ds.maps.len(), 1);
    assert!(warnings.iter().any(|w| matches!(w, Warning::MapParse { map, .. } if map == "broken.tmx")));
    assert!(warnings.iter().any(|w| matches!(w, Warning::UnresolvedRef { to_kind: "map", to_id, .. } if to_id == "ghost")));
    assert!(warnings.iter().any(|w| matches!(w, Warning::MapInSeveralSegments { map, .. } if map == "m1")));
    assert_eq!(ds.maps[0].segment, Some(0), "first placement wins");
    assert!(warnings.iter().any(|w| matches!(w, Warning::UnlistedSegment { id } if id == "other")));
    let (bad_world, w) = build_dataset(game(vec![raw_map("m1", "")], "<worldmap"));
    assert!(bad_world.segments.is_empty() && bad_world.unplaced_maps.len() == 1);
    assert!(w.iter().any(|w| matches!(w, Warning::MapParse { map, .. } if map == "worldmap.xml")));
}

#[test]
fn dataset_with_maps_roundtrips_through_postcard() {
    let (ds, _) = build_dataset(spawn_world());
    assert_eq!(Dataset::from_bytes(&ds.to_bytes()).unwrap(), ds.core);
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/game");
    let (fx, _) = build_dataset(load_raw(&fixture).unwrap());
    assert_eq!(fx.maps.len(), 2);
    assert!(fx.map_details.details[1].exits.iter().any(|e| e.to_map == "laerothisland2"));
}

fn real_game() -> RawGame {
    let dir = std::env::var("DHAYAVAR_GAME_DIR").expect("set DHAYAVAR_GAME_DIR");
    load_raw(Path::new(&dir)).expect("real data loads")
}

#[test]
#[ignore = "needs DHAYAVAR_GAME_DIR pointing at a real game checkout"]
fn worldmap_has_46_segments_and_world1_is_567_maps() {
    let raw = real_game();
    let segments = dhayavar_data_build::worldmap::parse(&raw.worldmap_xml).unwrap();
    assert_eq!(segments.len(), 46);
    let world1 = segments.iter().find(|s| s.id == "world1").unwrap();
    assert_eq!(world1.maps.len(), 567);
    assert_eq!(raw.maps.len(), 1324);
}

/// Runs the whole build on real data and prints what the maps stage found.
#[test]
#[ignore = "needs DHAYAVAR_GAME_DIR pointing at a real game checkout"]
fn maps_stage_on_real_data() {
    let raw = real_game();
    let start = std::time::Instant::now();
    let (ds, warnings) = build_dataset(raw);
    println!("build_dataset took {:?}", start.elapsed());
    println!("maps={} segments={} groups={} unplaced={}", ds.maps.len(), ds.segments.len(), ds.groups.len(), ds.unplaced_maps.len());
    for g in &ds.groups {
        let labels: Vec<&str> = g.levels.iter().map(|l| l.label.as_str()).collect();
        println!("group {:?} {:?}: {} level(s) {:?}", g.name, g.kind, g.levels.len(), labels);
    }
    let mut kinds = std::collections::BTreeMap::<String, usize>::new();
    for w in &warnings {
        let s = match w {
            Warning::UnresolvedRef { from_kind, to_kind, .. } => format!("UnresolvedRef({from_kind}->{to_kind})"),
            _ => format!("{w:?}"),
        };
        *kinds.entry(s.split([' ', '{']).next().unwrap().to_string()).or_default() += 1;
    }
    println!("warnings by kind: {kinds:?}");
    for w in warnings.iter().filter(|w| !matches!(w, Warning::DuplicateId { .. } | Warning::DuplicatePhrases { .. })).take(15) {
        println!("warning: {w}");
    }
    let located = ds.actors.iter().filter(|a| !a.locations.is_empty()).count();
    println!("actors with locations: {located}/{}", ds.actors.len());
    for id in ["wolf", "rat_cave"] {
        if let Some(a) = ds.actors.iter().find(|a| a.id == id) {
            let names: Vec<&str> = a.locations.iter().map(|m| ds.maps[m.index()].id.as_str()).collect();
            println!("{id} locations ({}): {:?}", names.len(), &names[..names.len().min(8)]);
        }
    }
    let exits = ds.map_details.details.iter().flat_map(|d| d.exits.iter()).filter(|e| e.target.is_some()).count();
    println!("resolved exits: {exits}");
    if let Some(e) = ds.map_details.details.iter().flat_map(|d| d.exits.iter()).find(|e| e.target.is_some()) {
        println!("sample exit: {e:?}");
    }
}
