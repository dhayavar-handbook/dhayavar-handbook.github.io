//! The build codec and rules against the real game data (need `DHAYAVAR_GAME_DIR`).

use dhayavar_data_build::load::load_raw;
use dhayavar_data_build::pipeline::build_dataset;
use dhayavar_game_logic::build_rules::{free_levels, reconcile, claimed_levels};
use dhayavar_game_logic::codec::*;
use std::path::Path;

#[test]
#[ignore = "needs DHAYAVAR_GAME_DIR pointing at a real game checkout"]
fn real_dataset_grants_and_ids() {
    let dir = std::env::var("DHAYAVAR_GAME_DIR").expect("set DHAYAVAR_GAME_DIR");
    let (built, _) = build_dataset(load_raw(Path::new(&dir)).expect("real data loads"));
    let ds = &built.core;
    let count = |skill: &str| ds.skill_grants.iter().filter(|g| g.skill == skill).count();
    for g in &ds.skill_grants {
        let who: Vec<_> = g.givers.iter().map(|a| ds.actors[a.0 as usize].name.as_str()).collect();
        let at: Vec<_> = g.places.iter().map(|m| ds.maps[m.index()].id.as_str()).collect();
        eprintln!("{:<45} {:<28} {:?} places={:?} choice={:?}", g.id, g.skill, who, at, g.choice);
    }
    let ids: std::collections::HashSet<_> = ds.skill_grants.iter().map(|g| &g.id).collect();
    assert_eq!(ids.len(), ds.skill_grants.len(), "grant ids are unique");
    assert_eq!(count("weaponProficiencyDagger"), 1, "the two routes to one skill are one reward");
    assert_eq!(count("armorProficiencyHeavy"), 1);
    assert_eq!(count("weaponDmg"), 0);
    // one dagger reward frees one level; a second dagger level still costs a skill point (none at level 1)
    let mut b = BuildSpec { level: 1, ..BuildSpec::default() };
    b.skill_levels.insert("weaponProficiencyDagger".into(), 2);
    let mut unclaimed = b.clone();
    assert_eq!(reconcile(&mut unclaimed, &ds.skill_grants).len(), 1, "unclaimed: reset");
    b.quest_skills = ds.skill_grants.iter().filter(|g| g.skill == "weaponProficiencyDagger").map(|g| g.id.clone()).collect();
    assert_eq!(claimed_levels(&b, &ds.skill_grants)["weaponProficiencyDagger"], 1);
    assert_eq!(reconcile(&mut b, &ds.skill_grants).len(), 1, "claimed: the second level is not free");
    let _ = free_levels;

    // a build made of real ids survives the Dataset-backed decode, an unknown one is reported
    let item = ds.items.iter().find(|i| i.is_weapon).expect("a weapon").id.clone();
    let monster = ds.actors.iter().find(|a| a.max_hp > 0).expect("a monster").id.clone();
    let mut p = Payload::default();
    p.build.level = 12;
    p.build.equipment.insert("weapon".into(), item.clone());
    p.opponent_id = Some(monster.clone());
    let r = decode_build(&encode_query(&p), ds).unwrap();
    assert!(r.dropped.is_empty(), "{:?}", r.dropped);
    assert_eq!(r.payload, p);

    p.build.equipment.insert("head".into(), "no_such_item".into());
    let r = decode_build(&encode_build(&p), ds).unwrap();
    assert_eq!(r.dropped.len(), 1);
    assert_eq!(r.dropped[0].id, "no_such_item");
}
