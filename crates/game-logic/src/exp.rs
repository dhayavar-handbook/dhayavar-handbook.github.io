//! Monster experience, ported from the old site's `ExpCalculator.jsx`.
//!
//! The old code yields `NaN` for records without `maxHP` or `attackCost`
//! (every NPC, and a few unfinished monsters); here that is 0. A record
//! without `maxAP` gets the game's default of 10 (the model stores a missing
//! `maxAP` as 0; no monster in the game data sets an explicit 0).

use dhayavar_model::Actor;

const EXP_FACTOR_DAMAGE_RESISTANCE: f64 = 9.0;
const EXP_FACTOR_SCALING: f64 = 0.7;
const DEFAULT_MAX_AP: u32 = 10;
/// Flat bonus for monsters whose hit applies conditions to the target.
const ATTACK_CONDITION_BONUS: u32 = 50;

/// Experience a monster gives, as shown on the old site.
pub fn monster_exp(actor: &Actor) -> u32 {
    if actor.max_hp == 0 || actor.attack_cost == 0 {
        return 0;
    }
    let max_ap = if actor.max_ap == 0 { DEFAULT_MAX_AP } else { actor.max_ap };
    let attacks_per_turn = f64::from(max_ap / actor.attack_cost);
    let average_damage = (f64::from(actor.damage_min) + f64::from(actor.damage_max)) / 2.0;
    let crit = 1.0 + div100(actor.critical_chance) * crate::widen(actor.critical_multiplier);
    let attack_hp = attacks_per_turn * div100(actor.attack_chance) * average_damage * crit;
    let defense_hp = f64::from(actor.max_hp) * (1.0 + div100(actor.block_chance))
        + EXP_FACTOR_DAMAGE_RESISTANCE * f64::from(actor.damage_resistance);
    let applies_conditions = actor.effects.hit.as_ref().is_some_and(|h| !h.conditions_target.is_empty());
    let bonus = if applies_conditions { ATTACK_CONDITION_BONUS } else { 0 };
    ((attack_hp * 3.0 + defense_hp) * EXP_FACTOR_SCALING).ceil() as u32 + bonus
}

fn div100(v: u32) -> f64 {
    f64::from(v) / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use dhayavar_model::{ActorEffects, CondApply, CondIdx, Effect};

    fn rat() -> Actor {
        Actor {
            id: "rat".into(),
            name: String::new(),
            icon: None,
            max_hp: 10,
            max_ap: 10,
            attack_chance: 50,
            attack_cost: 10,
            damage_min: 1,
            damage_max: 3,
            block_chance: 0,
            damage_resistance: 0,
            critical_chance: 0,
            critical_multiplier: 0.0,
            move_cost: 10,
            exp: 0,
            unique: false,
            faction: String::new(),
            monster_class: String::new(),
            effects: ActorEffects::default(),
            droplist: None,
            shop: vec![],
            locations: vec![],
            quests: vec![],
            can_turn_hostile: vec![],
            friendly: false,
        }
    }

    #[test]
    fn plain_monster_rounds_up() {
        // attack: 1 * 0.5 * 2 = 1; (1 * 3 + 10) * 0.7 = 9.1 -> 10
        assert_eq!(monster_exp(&rat()), 10);
    }

    #[test]
    fn hit_conditions_add_a_flat_bonus() {
        let mut a = rat();
        let cond = CondApply { condition: CondIdx(0), magnitude: 1, duration: 3, chance: 100.0 };
        a.effects.hit = Some(Effect { conditions_target: vec![cond.clone()], ..Effect::default() });
        assert_eq!(monster_exp(&a), 60);
        // Conditions on the monster itself do not count.
        a.effects.hit = Some(Effect { conditions_source: vec![cond], ..Effect::default() });
        assert_eq!(monster_exp(&a), 10);
    }

    #[test]
    fn missing_max_ap_defaults_to_ten_and_attacks_fit_whole() {
        let mut a = rat();
        a.max_ap = 0;
        assert_eq!(monster_exp(&a), 10);
        // 10 AP at cost 4 is two attacks (floor): (2 * 1 * 3 + 10) * 0.7 = 11.2 -> 12
        a.attack_cost = 4;
        a.attack_chance = 50;
        assert_eq!(monster_exp(&a), 12);
    }

    #[test]
    fn records_the_old_site_scores_as_nan_give_zero() {
        let mut npc = rat();
        npc.max_hp = 0;
        assert_eq!(monster_exp(&npc), 0);
        let mut no_attack = rat();
        no_attack.attack_cost = 0;
        assert_eq!(monster_exp(&no_attack), 0);
    }
}
