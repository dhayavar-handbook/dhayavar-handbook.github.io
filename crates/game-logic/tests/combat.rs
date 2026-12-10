//! The combat engine against the old site's `computeCombatSummary`.
//! Vectors: `tests/vectors/combat.json`, from `docs/research/gen-combat-vectors.mjs`.

use dhayavar_game_logic::combat::combat_math::compute_combat_summary;
use dhayavar_game_logic::combat::model::{Build, Condition, Horde, Item, Monster};
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize)]
struct Expected {
    difficulty: serde_json::Value,
    #[serde(rename = "difficultyLabel")]
    difficulty_label: String,
    #[serde(rename = "damagePerTurn")]
    damage_per_turn: serde_json::Value,
    #[serde(rename = "hpLossPerTurn")]
    hp_loss_per_turn: serde_json::Value,
    #[serde(rename = "hpGainPerTurn")]
    hp_gain_per_turn: serde_json::Value,
    #[serde(rename = "hpLossPerKill")]
    hp_loss_per_kill: serde_json::Value,
    #[serde(rename = "hpGainPerKill")]
    hp_gain_per_kill: serde_json::Value,
}

#[derive(Deserialize)]
struct Case {
    build: Build,
    monster: String,
    horde: Option<HordeSize>,
    x: Expected,
}

#[derive(Deserialize)]
struct HordeSize {
    size: f64,
}

#[derive(Deserialize)]
struct Vectors {
    items: HashMap<String, Item>,
    conditions: HashMap<String, Condition>,
    monsters: HashMap<String, Monster>,
    cases: Vec<Case>,
}

/// Equal to 1e-9 relative. In the file an infinite value is `null`; `"NaN"` is a
/// value the old JavaScript failed to compute (see the generator), where the
/// port is only required to give a finite number.
fn same(what: &str, case: usize, got: f64, want: &serde_json::Value) {
    match want {
        serde_json::Value::Null => assert!(got.is_infinite(), "case {case} {what}: expected infinity, got {got}"),
        serde_json::Value::String(s) if s == "NaN" => assert!(got.is_finite(), "case {case} {what}: expected a finite number, got {got}"),
        w => {
            let w = w.as_f64().unwrap();
            assert!((got - w).abs() <= 1e-9 * w.abs().max(1.0), "case {case} {what}: got {got}, expected {w}");
        }
    }
}

#[test]
fn summary_matches_the_old_engine_on_every_case() {
    let v: Vectors = serde_json::from_str(include_str!("vectors/combat.json")).unwrap();
    assert!(v.cases.len() >= 100);
    for (n, c) in v.cases.iter().enumerate() {
        let horde = c.horde.as_ref().map(|h| Horde { size: h.size });
        let s = compute_combat_summary(&c.build, &v.monsters[&c.monster], &v.items, &v.conditions, horde.as_ref(), None);
        assert_eq!(s.difficulty_label, c.x.difficulty_label, "case {n} label");
        same("difficulty", n, s.difficulty, &c.x.difficulty);
        same("damage/turn", n, s.damage_per_turn, &c.x.damage_per_turn);
        same("hp loss/turn", n, s.hp_loss_per_turn, &c.x.hp_loss_per_turn);
        same("hp gain/turn", n, s.hp_gain_per_turn, &c.x.hp_gain_per_turn);
        same("hp loss/kill", n, s.hp_loss_per_kill, &c.x.hp_loss_per_kill);
        same("hp gain/kill", n, s.hp_gain_per_kill, &c.x.hp_gain_per_kill);
    }
}

mod level_up_points {
    use dhayavar_game_logic::combat::level_model::apply_level_up_choices;
    use dhayavar_game_logic::combat::model::LevelUpChoices;

    fn choices(health: f64) -> LevelUpChoices {
        LevelUpChoices { health, ..Default::default() }
    }

    #[test]
    fn under_spent_level_up_choices_add_nothing() {
        // Level 5 gives 4 points; one spent on health, three left unspent.
        let under = apply_level_up_choices(5, &choices(1.0), &[]);
        assert_eq!(under.max_hp, 30.0);
        let none = apply_level_up_choices(5, &choices(0.0), &[]);
        assert_eq!(none.max_hp, 25.0);
        assert_eq!(under.attack_chance, none.attack_chance);
    }

    #[test]
    #[should_panic(expected = "levelUpChoices")]
    fn over_spent_level_up_choices_panic() {
        apply_level_up_choices(2, &choices(2.0), &[]);
    }
}
