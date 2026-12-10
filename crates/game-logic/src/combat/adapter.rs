//! The site's [`Dataset`] as the combat engine's own records.
//!
//! The engine keeps the old site's JSON shapes (where a missing number is
//! absent, not zero); the dataset stores plain integers. The conversion
//! below restores what the engine tells apart:
//!
//! - a range, a critical multiplier or a non-weapon damage modifier of zero
//!   is "absent" (the game never sets one to zero);
//! - a monster's missing `maxAP` is stored as 0; the engine takes 10, as the
//!   game does (no monster sets it to 0 itself);
//! - a monster is immune to critical hits by class (ghost, construct, demon),
//!   as in the game's `MonsterType.isImmuneToCriticalHits`. The old site never
//!   fed the engine that flag (the game files have no such field), so on those
//!   monsters the engine's numbers now differ from the old site's when the
//!   player has any critical chance;
//! - condition entries keep the magnitude the dataset holds. `data-build`
//!   already applies the game's defaults: 1 for conditions gear grants while
//!   worn, -99 (remove; with a duration or while worn, immunity) elsewhere.

use super::combat_math::{compute_combat_summary, CombatSummary};
use super::model::{self as m, Build, Horde};
use crate::widen;
use dhayavar_model::{Actor, CondApply, Dataset, Effect};
use std::collections::HashMap;

/// Every item and condition of a dataset, by id, in the engine's shape.
/// Built once per dataset; cheap to share between fights.
pub struct Library {
    pub items_by_id: HashMap<String, m::Item>,
    pub conditions_by_id: HashMap<String, m::Condition>,
}

impl Library {
    pub fn from_dataset(ds: &Dataset) -> Library {
        Library {
            items_by_id: ds.items.iter().map(|i| (i.id.clone(), item(ds, i))).collect(),
            conditions_by_id: ds.conditions.iter().map(|c| (c.id.clone(), condition(c))).collect(),
        }
    }
}

fn range(min: i32, max: i32) -> Option<m::Range> {
    (min != 0 || max != 0).then(|| m::Range { min: f64::from(min), max: f64::from(max) })
}

fn nonzero(x: f64) -> Option<f64> {
    (x != 0.0).then_some(x)
}

fn entries(ds: &Dataset, list: &[CondApply]) -> Vec<m::ConditionEntry> {
    list.iter()
        .filter_map(|c| {
            let condition = ds.conditions.get(c.condition.index())?;
            Some(m::ConditionEntry {
                condition: condition.id.clone(),
                magnitude: Some(f64::from(c.magnitude)),
                duration: f64::from(c.duration),
                chance: widen(c.chance),
            })
        })
        .collect()
}

fn equip_effect(ds: &Dataset, e: &Effect) -> m::EquipEffect {
    let s = &e.stats;
    m::EquipEffect {
        increase_max_hp: f64::from(s.max_hp),
        increase_max_ap: f64::from(s.max_ap),
        increase_move_cost: f64::from(s.move_cost),
        increase_attack_cost: f64::from(s.attack_cost),
        increase_use_item_cost: f64::from(s.use_cost),
        increase_reequip_cost: f64::from(s.reequip_cost),
        increase_attack_chance: f64::from(s.attack_chance),
        increase_critical_skill: f64::from(s.critical_chance),
        increase_attack_damage: range(s.damage_min, s.damage_max),
        increase_block_chance: f64::from(s.block_chance),
        increase_damage_resistance: f64::from(s.damage_resistance),
        added_conditions: entries(ds, &e.conditions_source),
        set_critical_multiplier: nonzero(widen(s.critical_multiplier)),
        set_non_weapon_damage_modifier: nonzero(f64::from(s.non_weapon_damage_modifier)),
    }
}

fn proc_effect(ds: &Dataset, e: &Effect) -> m::ProcEffect {
    m::ProcEffect {
        increase_current_ap: range(e.ap_min, e.ap_max),
        increase_current_hp: range(e.hp_min, e.hp_max),
        increase_attacker_current_ap: range(e.attacker_ap_min, e.attacker_ap_max),
        increase_attacker_current_hp: range(e.attacker_hp_min, e.attacker_hp_max),
        conditions_source: entries(ds, &e.conditions_source),
        conditions_target: entries(ds, &e.conditions_target),
    }
}

fn item(ds: &Dataset, i: &dhayavar_model::Item) -> m::Item {
    let fx = &i.effects;
    m::Item {
        id: i.id.clone(),
        category: i.category.clone(),
        equip_effect: fx.equip.as_ref().map(|e| equip_effect(ds, e)).unwrap_or_default(),
        damage_potential: None,
        category_link: ds.categories.iter().find(|c| c.id == i.category).map(|c| m::CategoryLink {
            id: c.id.clone(),
            inventory_slot: c.inventory_slot.clone().unwrap_or_default(),
            size: c.size.clone(),
        }),
        hit_effect: fx.hit.as_ref().map(|e| proc_effect(ds, e)),
        hit_received_effect: fx.hit_received.as_ref().map(|e| proc_effect(ds, e)),
        kill_effect: fx.kill.as_ref().map(|e| proc_effect(ds, e)),
    }
}

fn condition(c: &dhayavar_model::Condition) -> m::Condition {
    // The ability effect never carries conditions, so no dataset is needed.
    let empty = Dataset::default();
    let ability = equip_effect(&empty, &c.effect);
    let round = &c.round_effect;
    m::Condition {
        id: c.id.clone(),
        round_effect: range(round.hp_min, round.hp_max).map(|r| m::RoundEffect { increase_current_hp: Some(r) }),
        is_stacking: c.stackable,
        ability_effect: Some(ability),
    }
}

/// A monster as the engine reads it.
pub fn monster_from_actor(ds: &Dataset, a: &Actor) -> m::Monster {
    m::Monster {
        id: a.id.clone(),
        attack_cost: f64::from(a.attack_cost),
        attack_chance: f64::from(a.attack_chance),
        critical_skill: f64::from(a.critical_chance),
        critical_multiplier: widen(a.critical_multiplier),
        attack_damage: range(a.damage_min as i32, a.damage_max as i32),
        block_chance: f64::from(a.block_chance),
        damage_resistance: f64::from(a.damage_resistance),
        max_hp: f64::from(a.max_hp),
        // The dataset stores a missing `maxAP` as 0; the engine (like the game) takes 10.
        max_ap: (a.max_ap != 0).then(|| f64::from(a.max_ap)),
        // The game derives this from the class (`MonsterType.isImmuneToCriticalHits`).
        is_immune_to_critical_hits: matches!(a.monster_class.as_str(), "ghost" | "construct" | "demon"),
        hit_effect: a.effects.hit.as_ref().map(|e| proc_effect(ds, e)),
        hit_received_effect: a.effects.hit_received.as_ref().map(|e| proc_effect(ds, e)),
        active_conditions: Vec::new(),
    }
}

/// The expected outcome of `build` fighting `actor`, alone or as a horde.
pub fn compute_summary(lib: &Library, ds: &Dataset, build: &Build, actor: &Actor, horde: Option<&Horde>) -> CombatSummary {
    let monster = monster_from_actor(ds, actor);
    compute_combat_summary(build, &monster, &lib.items_by_id, &lib.conditions_by_id, horde, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dhayavar_model::{Actor, ActorEffects, Condition, CondIdx, Effect, EffectSet, StatChanges, MAGNITUDE_REMOVE_ALL};

    fn actor() -> Actor {
        Actor {
            id: "rat".into(), name: "Rat".into(), icon: None, max_hp: 10, max_ap: 0, attack_chance: 50, attack_cost: 5,
            damage_min: 1, damage_max: 2, block_chance: 0, damage_resistance: 0, critical_chance: 0, critical_multiplier: 0.0,
            move_cost: 10, exp: 1, unique: false, faction: String::new(), monster_class: String::new(),
            effects: ActorEffects::default(), droplist: None, shop: vec![], locations: vec![], quests: vec![],
            can_turn_hostile: vec![], friendly: false,
        }
    }

    #[test]
    fn ghosts_constructs_and_demons_are_immune_to_critical_hits() {
        let ds = Dataset::default();
        for (class, immune) in [("ghost", true), ("construct", true), ("demon", true), ("undead", false), ("", false)] {
            let mut a = actor();
            a.monster_class = class.into();
            assert_eq!(monster_from_actor(&ds, &a).is_immune_to_critical_hits, immune, "{class}");
        }
    }

    #[test]
    fn attacker_ap_and_hp_effects_reach_the_engine() {
        let ds = Dataset::default();
        let p = proc_effect(&ds, &Effect { attacker_ap_min: -3, attacker_ap_max: -2, attacker_hp_min: -5, attacker_hp_max: -4, ..Default::default() });
        assert_eq!(p.increase_attacker_current_ap.map(|r| (r.min, r.max)), Some((-3.0, -2.0)));
        assert_eq!(p.increase_attacker_current_hp.map(|r| (r.min, r.max)), Some((-5.0, -4.0)));
    }

    #[test]
    fn a_missing_max_ap_is_ten_and_a_set_one_is_kept() {
        let ds = Dataset::default();
        assert_eq!(monster_from_actor(&ds, &actor()).max_ap, None);
        let mut a = actor();
        a.max_ap = 12;
        assert_eq!(monster_from_actor(&ds, &a).max_ap, Some(12.0));
    }

    #[test]
    fn zero_ranges_and_multipliers_are_absent() {
        let ds = Dataset::default();
        let e = equip_effect(&ds, &Effect::default());
        assert!(e.increase_attack_damage.is_none() && e.set_critical_multiplier.is_none() && e.set_non_weapon_damage_modifier.is_none());
        let e = equip_effect(&ds, &Effect { stats: StatChanges { damage_min: 1, damage_max: 3, critical_multiplier: 2.5, ..Default::default() }, ..Default::default() });
        assert_eq!(e.increase_attack_damage.map(|r| (r.min, r.max)), Some((1.0, 3.0)));
        assert_eq!(e.set_critical_multiplier, Some(2.5));
    }

    #[test]
    fn condition_entries_keep_their_magnitude_and_unknown_conditions_are_dropped() {
        let mut ds = Dataset::default();
        ds.conditions.push(Condition { id: "poison".into(), ..test_condition() });
        let list = [
            CondApply { condition: CondIdx(0), magnitude: 2, duration: 3, chance: 40.0 },
            CondApply { condition: CondIdx(0), magnitude: MAGNITUDE_REMOVE_ALL, duration: 0, chance: 100.0 },
            CondApply { condition: CondIdx(9), magnitude: 1, duration: 0, chance: 100.0 },
        ];
        let got = entries(&ds, &list);
        assert_eq!(got.len(), 2);
        assert_eq!((got[0].condition.as_str(), got[0].magnitude, got[0].duration, got[0].chance), ("poison", Some(2.0), 3.0, 40.0));
        assert_eq!(got[1].magnitude, Some(-99.0));
    }

    #[test]
    fn items_carry_their_category_slot_and_proc_effects() {
        let mut ds = Dataset::default();
        ds.categories.push(dhayavar_model::ItemCategory { id: "sword".into(), name: "Sword".into(), inventory_slot: Some("weapon".into()), size: "std".into(), action_type: String::new() });
        let fx = EffectSet { hit: Some(Effect { hp_min: 1, hp_max: 2, ..Default::default() }), ..Default::default() };
        let i = dhayavar_model::Item {
            id: "s".into(), name: "S".into(), icon: None, description: String::new(), category: "sword".into(), base_price: 0,
            is_weapon: true, display_type: String::new(), has_manual_price: false, effects: fx, dropped_by: vec![], sold_by: vec![], given_by_quests: vec![],
        };
        let lib = {
            ds.items.push(i);
            Library::from_dataset(&ds)
        };
        let it = &lib.items_by_id["s"];
        assert_eq!(it.category_link.as_ref().map(|c| c.inventory_slot.as_str()), Some("weapon"));
        assert_eq!(it.hit_effect.as_ref().and_then(|h| h.increase_current_hp.as_ref()).map(|r| (r.min, r.max)), Some((1.0, 2.0)));
        assert!(it.kill_effect.is_none());
    }

    fn test_condition() -> Condition {
        Condition {
            id: String::new(), name: String::new(), icon: None, description: String::new(), category: String::new(),
            stackable: false, positive: false, effect: Effect::default(), round_effect: Effect::default(),
            full_round_effect: Effect::default(), applied_by: vec![], cured_by: vec![],
        }
    }
}
