//! Item prices, ported from the old site's `CostCalculator.jsx` and the
//! merchant markup arithmetic of `Main.jsx` / `LinksTable.jsx`.
//!
//! The old code is JavaScript: a term built from a missing stat is `NaN`, and
//! `Math.trunc(a || 0)` turns that into 0. The model stores a missing stat as
//! 0, and every term is 0 at 0 (so the results agree), except the weapon
//! attack-cost term, which is infinite for an explicit 0; no game item has
//! that, and it is treated as missing here.

use dhayavar_model::{Effect, Item};

/// Merchant markup the player pays above the base price (old "Price" column).
pub const BUY_MARKUP: f64 = 0.15;
/// Discount when selling to a merchant (old "Buy" column).
pub const SELL_MODIFIER: f64 = -0.15;

/// The game's price of an item before merchant modifiers (the old site's
/// `item.baseMarketCost`).
///
/// A manual-price item returns its file price (0 if the file has none; the old
/// site shows `NaN` there). Otherwise the price is computed from the effects,
/// at least 1.
pub fn item_cost(item: &Item) -> u32 {
    if item.has_manual_price {
        return item.base_price;
    }
    let fx = &item.effects;
    let total = equip_cost(fx.equip.as_ref(), item.is_weapon)
        + use_cost(fx.use_.as_ref())
        + points_cost(fx.hit.as_ref(), 2770.0, 3100.0)
        + points_cost(fx.kill.as_ref(), 923.0, 1033.0);
    // `as` saturates and maps NaN to 0.
    total.max(1.0) as u32
}

/// `cost + trunc(cost * modifier)`: how merchants adjust a price. With
/// [`BUY_MARKUP`] it is what the player pays, with [`SELL_MODIFIER`] what the
/// player gets. The truncation is toward zero, after the multiplication.
pub fn with_modifier(cost: u32, modifier: f64) -> u32 {
    let base = f64::from(cost);
    (base + (base * modifier).trunc()).max(0.0) as u32
}

/// `Math.trunc(x || 0)`: truncate, `NaN` and zero become 0.
fn t(x: f64) -> f64 {
    let x = x.trunc();
    if x.is_nan() {
        0.0
    } else {
        x
    }
}

fn equip_cost(effect: Option<&Effect>, is_weapon: bool) -> f64 {
    let Some(e) = effect else { return 0.0 };
    let s = &e.stats;
    let f = |v: i32| f64::from(v);
    let (block, attack_chance, attack_cost) = (f(s.block_chance), f(s.attack_chance), f(s.attack_cost));
    let (dmg_min, dmg_max) = (f(s.damage_min), f(s.damage_max));
    let crit = f(s.critical_chance);
    let crit_mult = crate::widen(s.critical_multiplier);
    let (max_hp, max_ap) = (f(s.max_hp), f(s.max_ap));
    let (move_cost, use_item, reequip) = (f(s.move_cost), f(s.use_cost), f(s.reequip_cost));

    let cost_bc = 3.0 * block.max(0.0).powf(2.5) + 28.0 * block;
    let cost_ac = 0.4 * attack_chance.max(0.0).powf(2.5) - 6.0 * attack_chance.min(0.0).abs().powf(2.7);
    let cost_ap = if is_weapon {
        if attack_cost == 0.0 {
            0.0
        } else {
            0.2 * (10.0 / attack_cost).powi(8) - 25.0 * attack_cost
        }
    } else {
        -3125.0 * attack_cost
    };
    let cost_dr = 1325.0 * f(s.damage_resistance);
    let cost_dmg_min = if is_weapon {
        10.0 * dmg_min.max(0.0).powf(2.5)
    } else {
        10.0 * dmg_min.max(0.0).powi(3) + dmg_min * 80.0
    };
    let cost_dmg_max = if is_weapon {
        2.0 * dmg_max.max(0.0).powf(2.1)
    } else {
        2.0 * dmg_max.max(0.0).powi(3) + dmg_max * 20.0
    };
    let cost_cs = 2.2 * crit.powi(3);
    let cost_cm = 50.0 * crit_mult.max(0.0).powi(2);
    let cost_max_hp = 30.0 * max_hp.max(0.0).powf(1.2) + 70.0 * max_hp;
    let cost_max_ap = 50.0 * max_ap.max(0.0).powi(3) + 750.0 * max_ap;
    let cost_move = 510.0 * (-move_cost).max(0.0).powf(2.5) - 350.0 * move_cost;
    let cost_use_item = 915.0 * (-use_item).max(0.0).powi(3) - 430.0 * use_item;
    let cost_reequip = 450.0 * (-reequip).max(0.0).powi(2) - 250.0 * reequip;

    [
        cost_bc, cost_ac, cost_ap, cost_dr, cost_dmg_min, cost_dmg_max, cost_cs, cost_cm, cost_max_hp, cost_max_ap,
        cost_move, cost_use_item, cost_reequip,
    ]
    .into_iter()
    .map(t)
    .sum()
}

/// Cost of the HP restored by a use effect (`calculateUseCost`).
fn use_cost(effect: Option<&Effect>) -> f64 {
    let Some(e) = effect else { return 0.0 };
    let avg = average(e.hp_min, e.hp_max);
    if avg == 0.0 {
        return 0.0;
    }
    let signum = if avg > 0.0 { 1.0 } else { -1.0 };
    t(0.1 * signum * avg.abs().powi(2) + 3.0 * avg)
}

/// Cost of current HP/AP changes on hit or kill (`calculatePointsCost`).
fn points_cost(effect: Option<&Effect>, hp_base: f64, ap_base: f64) -> f64 {
    let Some(e) = effect else { return 0.0 };
    let hp = average(e.hp_min, e.hp_max);
    let ap = average(e.ap_min, e.ap_max);
    if hp == 0.0 && ap == 0.0 {
        return 0.0;
    }
    t(hp_base * hp.max(0.0).powf(2.5) + 450.0 * hp) + t(ap_base * ap.max(0.0).powf(2.5) + 300.0 * ap)
}

fn average(min: i32, max: i32) -> f64 {
    (f64::from(max) + f64::from(min)) / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use dhayavar_model::{Effect, EffectSet, StatChanges};

    fn item(is_weapon: bool, effects: EffectSet) -> Item {
        Item {
            id: "t".into(),
            name: String::new(),
            icon: None,
            description: String::new(),
            category: String::new(),
            base_price: 0,
            is_weapon,
            display_type: "ordinary".into(),
            has_manual_price: false,
            effects,
            dropped_by: vec![],
            sold_by: vec![],
            given_by_quests: vec![],
        }
    }

    fn equip(stats: StatChanges) -> EffectSet {
        EffectSet { equip: Some(Effect { stats, ..Effect::default() }), ..EffectSet::default() }
    }

    #[test]
    fn with_modifier_truncates_toward_zero_after_multiplying() {
        assert_eq!(with_modifier(100, 0.15), 115);
        assert_eq!(with_modifier(100, -0.15), 85);
        // 7 * 0.15 = 1.05 -> 1; 7 * -0.15 = -1.05 -> -1 (not floor, which would give -2).
        assert_eq!(with_modifier(7, 0.15), 8);
        assert_eq!(with_modifier(7, -0.15), 6);
        // 5 * 0.15 = 0.75 -> 0: small prices are not marked up.
        assert_eq!(with_modifier(5, 0.15), 5);
        assert_eq!(with_modifier(5, -0.15), 5);
        assert_eq!(with_modifier(0, 0.15), 0);
    }

    #[test]
    fn with_modifier_never_goes_below_zero() {
        assert_eq!(with_modifier(10, -2.0), 0);
    }

    #[test]
    fn item_without_effects_costs_at_least_one() {
        assert_eq!(item_cost(&item(false, EffectSet::default())), 1);
    }

    #[test]
    fn manual_price_is_returned_as_is_even_with_effects() {
        let mut i = item(false, equip(StatChanges { damage_resistance: 5, ..StatChanges::default() }));
        i.has_manual_price = true;
        i.base_price = 42;
        assert_eq!(item_cost(&i), 42);
        i.has_manual_price = false;
        assert_eq!(item_cost(&i), 1325 * 5);
    }

    #[test]
    fn weapon_and_armor_price_the_same_stats_differently() {
        let stats = StatChanges { attack_cost: 2, damage_min: 1, damage_max: 2, ..StatChanges::default() };
        // weapon: trunc(0.2 * 5^8 - 50) + trunc(10) + trunc(2 * 2^2.1) = 78125 - 50 + 10 + 8 = 78093
        assert_eq!(item_cost(&item(true, equip(stats.clone()))), 78093);
        // other: -6250 + (10 + 80) + (2 * 8 + 40) is negative, so the minimum price of 1
        assert_eq!(item_cost(&item(false, equip(stats))), 1);
    }

    #[test]
    fn negative_stats_use_the_penalty_branches() {
        // cheaper moves cost money: 510 * 1^2.5 + 350 = 860
        let cheaper = StatChanges { move_cost: -1, ..StatChanges::default() };
        assert_eq!(item_cost(&item(false, equip(cheaper))), 860);
    }

    #[test]
    fn use_effect_prices_hp_with_sign() {
        let heal = EffectSet {
            use_: Some(Effect { hp_min: 10, hp_max: 20, ..Effect::default() }),
            ..EffectSet::default()
        };
        // avg 15: 0.1 * 225 + 45 = 67.5 -> 67
        assert_eq!(item_cost(&item(false, heal)), 67);
    }
}
