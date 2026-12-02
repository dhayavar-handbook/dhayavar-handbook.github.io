use dhayavar_data_build::load::{fetch_game, load_raw, LoadError};
use dhayavar_data_build::warnings::Warning;
use std::fs;
use std::path::{Path, PathBuf};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/game")
}

#[test]
fn loads_every_file_listed_in_loadresources() {
    let raw = load_raw(&fixture()).expect("fixture loads");
    assert_eq!(raw.item_categories.len(), 3);
    assert_eq!(raw.items.len(), 3);
    assert_eq!(raw.actor_conditions.len(), 3);
    assert_eq!(raw.droplists.len(), 2);
    assert_eq!(raw.phrases.len(), 4);
    assert_eq!(raw.quests.len(), 2);
    // 3 from the first monster file + 2 (+1 duplicate) from the second.
    assert_eq!(raw.monsters.len(), 6);
    assert_eq!(raw.maps.len(), 2);
    let ids: Vec<&str> = raw.maps.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["laerothmanor2", "laerothsmith0"]);
    assert!(raw.maps[0].xml.contains("<map"));
    assert!(raw.worldmap_xml.contains("<segment id=\"undertell_floor1\""));
    assert!(raw.warnings.is_empty() || raw.warnings.iter().all(|w| matches!(w, Warning::DuplicateId { .. })));
}

#[test]
fn parses_representative_fields() {
    let raw = load_raw(&fixture()).unwrap();
    let rapier = raw.items.iter().find(|i| i.id == "rapier_lifesteal").unwrap();
    assert_eq!(rapier.category, "rapier");
    assert!(rapier.has_manual_price == Some(1));
    let eq = rapier.equip_effect.as_ref().unwrap();
    assert_eq!(eq.increase_max_hp, Some(5.0));
    assert_eq!(eq.increase_attack_damage.unwrap().max, 6.0);
    let barbed = raw.items.iter().find(|i| i.id == "dagger_barbed").unwrap();
    let applied = &barbed.hit_effect.as_ref().unwrap().conditions_target[0];
    assert_eq!(applied.condition, "bleeding_wound");
    assert_eq!(applied.chance.as_deref(), Some("50"));
    let monster = raw.monsters.iter().find(|m| m.id == "young_larval_burrower").unwrap();
    assert_eq!(monster.max_hp, Some(30.0));
    assert_eq!(monster.droplist_id.as_deref(), Some("larva_1"));
    let reply = &raw.phrases.iter().find(|p| p.id == "agthor").unwrap().replies[0];
    assert_eq!(reply.requires[0].require_type, "questProgress");
    assert_eq!(reply.requires[0].value, Some(80));
}

#[test]
fn duplicate_monster_id_yields_warning_not_error() {
    let raw = load_raw(&fixture()).expect("duplicates are not an error");
    let dups: Vec<_> = raw
        .warnings
        .iter()
        .filter(|w| matches!(w, Warning::DuplicateId { kind: "monster", .. }))
        .collect();
    assert_eq!(dups.len(), 1, "warnings: {:?}", raw.warnings);
    let Warning::DuplicateId { id, files, .. } = dups[0] else { panic!("not a duplicate warning") };
    assert_eq!(files, &["raw/monsterlist_v0610_monsters1.json", "raw/monsterlist_brimhaven.json"]);
    assert_eq!(id, "young_larval_burrower");
    let copies: Vec<&str> = raw.monsters.iter().filter(|m| m.id == *id).map(|m| m.source.as_str()).collect();
    assert_eq!(copies, ["raw/monsterlist_v0610_monsters1.json", "raw/monsterlist_brimhaven.json"], "both kept, in load order, with provenance");
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dest = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &dest);
        } else {
            fs::copy(e.path(), dest).unwrap();
        }
    }
}

#[test]
fn malformed_json_names_the_file() {
    let tmp = tempfile::tempdir().unwrap();
    copy_dir(&fixture(), tmp.path());
    let bad = tmp.path().join("AndorsTrail/res/raw/itemlist_v069.json");
    fs::write(&bad, "[ { \"id\": \"x\", ").unwrap();
    let err = load_raw(tmp.path()).unwrap_err();
    assert!(matches!(err, LoadError::Json { .. }), "{err:?}");
    let msg = err.to_string();
    assert!(msg.contains("itemlist_v069.json"), "message was {msg}");
}

#[test]
fn missing_listed_file_names_the_file() {
    let tmp = tempfile::tempdir().unwrap();
    copy_dir(&fixture(), tmp.path());
    fs::remove_file(tmp.path().join("AndorsTrail/res/xml/laerothsmith0.tmx")).unwrap();
    let err = load_raw(tmp.path()).unwrap_err();
    assert!(err.to_string().contains("laerothsmith0.tmx"), "{err}");
}

#[test]
fn accepts_res_dir_without_android_project_prefix() {
    let tmp = tempfile::tempdir().unwrap();
    copy_dir(&fixture().join("AndorsTrail/res"), &tmp.path().join("res"));
    assert_eq!(load_raw(tmp.path()).unwrap().items.len(), 3);
}

#[test]
fn missing_game_dir_is_an_error() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(matches!(load_raw(tmp.path()), Err(LoadError::NoResDir { .. })));
}

/// Hits the network; run explicitly with `cargo test -p dhayavar-data-build -- --ignored`.
#[test]
#[ignore = "downloads the game repository from GitHub"]
fn fetch_game_extracts_res_subtrees() {
    let tmp = tempfile::tempdir().unwrap();
    fetch_game(tmp.path(), None).expect("download and extract");
    assert!(tmp.path().join("AndorsTrail/res/values/loadresources.xml").is_file());
    assert!(tmp.path().join("AndorsTrail/res/raw").is_dir());
    assert!(tmp.path().join("AndorsTrail/res/drawable").is_dir());
}

/// Loads a real checkout given by `DHAYAVAR_GAME_DIR` and prints counts.
#[test]
#[ignore = "needs DHAYAVAR_GAME_DIR pointing at a real game checkout"]
fn loads_real_game_data() {
    let dir = std::env::var("DHAYAVAR_GAME_DIR").expect("set DHAYAVAR_GAME_DIR");
    let raw = load_raw(Path::new(&dir)).expect("real data loads");
    println!(
        "categories={} items={} conditions={} monsters={} droplists={} phrases={} quests={} maps={} warnings={}",
        raw.item_categories.len(),
        raw.items.len(),
        raw.actor_conditions.len(),
        raw.monsters.len(),
        raw.droplists.len(),
        raw.phrases.len(),
        raw.quests.len(),
        raw.maps.len(),
        raw.warnings.len()
    );
    for w in &raw.warnings {
        println!("warning: {w}");
    }
    assert!(!raw.items.is_empty() && !raw.monsters.is_empty() && !raw.maps.is_empty());
}

#[test]
fn commit_hashes_are_validated() {
    use dhayavar_data_build::load::parse_commit;
    let sha = "0123456789abcdef0123456789abcdef01234567";
    assert_eq!(parse_commit(&format!("{sha}\n")).as_deref(), Some(sha));
    assert_eq!(parse_commit("0123"), None);
    assert_eq!(parse_commit(&sha.to_uppercase()), None);
    assert_eq!(parse_commit("{\"message\":\"Not Found\"}"), None);
}

/// Hits the network.
#[test]
#[ignore = "asks the GitHub API"]
fn resolve_commit_returns_the_head_of_master() {
    let sha = dhayavar_data_build::load::resolve_commit(None).expect("resolves");
    assert_eq!(sha.len(), 40);
    assert!(dhayavar_data_build::load::resolve_commit(Some("no such branch")).is_err());
}
