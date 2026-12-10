//! The combat engine fed from the real dataset gives the old site's numbers
//! (needs `DHAYAVAR_GAME_DIR`). The cases are the engine vectors of
//! `crates/game-logic/tests/vectors/combat.json`.

use dhayavar_data_build::load::load_raw;
use dhayavar_data_build::pipeline::build_dataset;
use dhayavar_game_logic::combat::adapter::{compute_summary, Library};
use dhayavar_game_logic::combat::model::{Build, Horde};
use serde::Deserialize;
use std::path::Path;

#[derive(Deserialize)]
struct Case {
    build: Build,
    monster: String,
    horde: Option<HordeSize>,
    x: serde_json::Value,
}

#[derive(Deserialize)]
struct HordeSize {
    size: f64,
}

#[derive(Deserialize)]
struct Vectors {
    cases: Vec<Case>,
}

fn close(got: f64, want: &serde_json::Value) -> bool {
    match want {
        serde_json::Value::Null => got.is_infinite(),
        serde_json::Value::String(_) => got.is_finite(), // "NaN": the old engine failed (see the generator)
        w => {
            let w = w.as_f64().unwrap();
            (got - w).abs() <= 1e-9 * w.abs().max(1.0)
        }
    }
}

#[test]
#[ignore = "needs DHAYAVAR_GAME_DIR pointing at a real game checkout"]
fn dataset_fed_engine_matches_the_old_engine() {
    let dir = std::env::var("DHAYAVAR_GAME_DIR").expect("set DHAYAVAR_GAME_DIR");
    let (built, _) = build_dataset(load_raw(Path::new(&dir)).expect("real data loads"));
    let ds = &built.core;
    let lib = Library::from_dataset(ds);
    let v: Vectors = serde_json::from_str(include_str!("../../game-logic/tests/vectors/combat.json")).unwrap();
    let mut bad = Vec::new();
    for (n, c) in v.cases.iter().enumerate() {
        let actor = ds.actors.iter().find(|a| a.id == c.monster).unwrap_or_else(|| panic!("no actor {}", c.monster));
        let horde = c.horde.as_ref().map(|h| Horde { size: h.size });
        let s = compute_summary(&lib, ds, &c.build, actor, horde.as_ref());
        let fields = [
            ("difficulty", s.difficulty),
            ("damagePerTurn", s.damage_per_turn),
            ("hpLossPerTurn", s.hp_loss_per_turn),
            ("hpGainPerTurn", s.hp_gain_per_turn),
            ("hpLossPerKill", s.hp_loss_per_kill),
            ("hpGainPerKill", s.hp_gain_per_kill),
        ];
        for (name, got) in fields {
            if !close(got, &c.x[name]) {
                bad.push(format!("case {n} ({}) {name}: got {got}, expected {}", c.monster, c.x[name]));
            }
        }
    }
    assert!(bad.is_empty(), "{} mismatches, first: {:#?}", bad.len(), &bad[..bad.len().min(8)]);
}
