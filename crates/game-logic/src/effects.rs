//! Effects written as plain sentences, grouped by trigger.
//!
//! Items and monsters carry the same effect blocks; the wording depends on
//! who reads them. An item's owner is "you" and its opponent "the enemy"; a
//! monster is "it" and its opponent is "you".

use dhayavar_model::{
    ActorEffects, CondApply, CondIdx, Dataset, Effect, EffectSet, MAGNITUDE_REMOVE_ALL,
};

/// Whose effects are being described.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Perspective {
    /// An item the player owns: "you" is the owner.
    Item,
    /// A monster: "it" is the owner, "you" the opponent. It has no
    /// "when it kills you" group.
    Monster,
}

/// The sentences of one trigger ("When you hit": "gives the enemy Bleeding x1").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectGroup {
    pub trigger: String,
    pub lines: Vec<String>,
    /// Parallel to `lines`: the condition a sentence names, so a page can
    /// link its name. `None` for sentences about stats, HP and AP.
    pub conditions: Vec<Option<CondIdx>>,
}


/// Who "you", "it" and "the enemy" are in a sentence: how each side of an
/// effect is named as the object of a verb and as a subject.
#[derive(Clone, Copy)]
struct Names {
    /// The owner of the effect as an object ("gives you", "gives itself").
    owner_obj: &'static str,
    owner_subj: &'static str,
    /// The opponent.
    opp_obj: &'static str,
    opp_subj: &'static str,
}

const ITEM_NAMES: Names = Names {
    owner_obj: "you",
    owner_subj: "you",
    opp_obj: "the enemy",
    opp_subj: "the enemy",
};
const MONSTER_NAMES: Names = Names {
    owner_obj: "itself",
    owner_subj: "it",
    opp_obj: "you",
    opp_subj: "you",
};
/// A monster's death effect: the game hands it to the killer.
const DEATH_NAMES: Names = Names {
    owner_obj: "you",
    owner_subj: "you",
    opp_obj: "it",
    opp_subj: "it",
};

/// Describes the effects of an item (or of anything with an [`EffectSet`]),
/// one group per trigger that has something to say, in the order equip, use,
/// hit, hit received, kill. With [`Perspective::Monster`] only the two
/// combat triggers are read ("When it hits you", "When you hit it").
pub fn describe(set: &EffectSet, dataset: &Dataset, perspective: Perspective) -> Vec<EffectGroup> {
    let (names, triggers): (Names, Vec<(&str, &Option<Effect>)>) = match perspective {
        Perspective::Item => (
            ITEM_NAMES,
            vec![
                ("While equipped", &set.equip),
                ("When used", &set.use_),
                ("When you hit", &set.hit),
                ("When you are hit", &set.hit_received),
                ("When you kill", &set.kill),
            ],
        ),
        Perspective::Monster => (
            MONSTER_NAMES,
            vec![("When it hits you", &set.hit), ("When you hit it", &set.hit_received)],
        ),
    };
    triggers
        .into_iter()
        .filter_map(|(trigger, effect)| group(trigger, effect.as_ref()?, dataset, names))
        .collect()
}

/// Describes a monster's effects: [`describe`] for its two combat triggers,
/// then "When it dies".
pub fn describe_actor(effects: &ActorEffects, dataset: &Dataset) -> Vec<EffectGroup> {
    let set = EffectSet {
        hit: effects.hit.clone(),
        hit_received: effects.hit_received.clone(),
        ..EffectSet::default()
    };
    let mut groups = describe(&set, dataset, Perspective::Monster);
    if let Some(death) = &effects.death {
        groups.extend(group("When it dies", death, dataset, DEATH_NAMES));
    }
    groups
}

fn group(trigger: &str, effect: &Effect, dataset: &Dataset, names: Names) -> Option<EffectGroup> {
    let (lines, conditions) = lines_of(effect, dataset, names);
    (!lines.is_empty()).then(|| EffectGroup { trigger: trigger.to_string(), lines, conditions })
}

fn lines_of(effect: &Effect, dataset: &Dataset, names: Names) -> (Vec<String>, Vec<Option<CondIdx>>) {
    let mut lines = stat_lines(&effect.stats);
    lines.extend(points_line(effect.hp_min, effect.hp_max, "HP"));
    lines.extend(points_line(effect.ap_min, effect.ap_max, "AP"));
    if effect.attacker_hp_min != 0 || effect.attacker_hp_max != 0 {
        let (lo, hi) = (effect.attacker_hp_min, effect.attacker_hp_max);
        let amount = range(lo.unsigned_abs().min(hi.unsigned_abs()), lo.unsigned_abs().max(hi.unsigned_abs()));
        lines.push(if lo <= 0 && hi <= 0 {
            format!("Hurts {} for {amount} HP", names.opp_obj)
        } else if lo >= 0 && hi >= 0 {
            format!("Heals {} by {amount} HP", names.opp_obj)
        } else {
            format!("Changes the HP of {} by {lo} to {hi}", names.opp_obj)
        });
    }
    let mut conditions = vec![None; lines.len()];
    for apply in &effect.conditions_source {
        lines.push(condition_line(apply, dataset, names.owner_obj, names.owner_subj));
        conditions.push(dataset.conditions.get(apply.condition.index()).map(|_| apply.condition));
    }
    for apply in &effect.conditions_target {
        lines.push(condition_line(apply, dataset, names.opp_obj, names.opp_subj));
        conditions.push(dataset.conditions.get(apply.condition.index()).map(|_| apply.condition));
    }
    (lines, conditions)
}

/// `lo-hi`, or `n` when they are equal.
fn range(lo: u32, hi: u32) -> String {
    if lo == hi {
        lo.to_string()
    } else {
        format!("{lo}-{hi}")
    }
}

/// A change of HP or AP between `min` and `max` (both signed).
fn points_line(min: i32, max: i32, unit: &str) -> Option<String> {
    if min == 0 && max == 0 {
        return None;
    }
    let (lo, hi) = (min.min(max), min.max(max));
    let amount = |a: i32, b: i32| range(a.unsigned_abs().min(b.unsigned_abs()), a.unsigned_abs().max(b.unsigned_abs()));
    Some(if lo >= 0 {
        format!("Restores {} {unit}", amount(lo, hi))
    } else if hi <= 0 {
        // Spending AP is a cost; losing HP is a loss.
        let verb = if unit == "AP" { "Costs" } else { "Loses" };
        format!("{verb} {} {unit}", amount(lo, hi))
    } else {
        format!("Changes {unit} by {lo} to {hi}")
    })
}

/// A percentage or a plain number with its sign: `+5`, `-2`, `+10%`.
fn signed(n: i32, percent: bool) -> String {
    format!("{n:+}{}", if percent { "%" } else { "" })
}

fn stat_lines(s: &dhayavar_model::StatChanges) -> Vec<String> {
    let ints: [(i32, &str, bool); 13] = [
        (s.max_hp, "max HP", false),
        (s.max_ap, "max AP", false),
        (s.attack_chance, "attack chance", true),
        (s.attack_cost, "attack cost", false),
        (s.damage_min, "min damage", false),
        (s.damage_max, "max damage", false),
        (s.block_chance, "block chance", true),
        (s.damage_resistance, "damage resistance", false),
        (s.critical_chance, "critical chance", true),
        (s.non_weapon_damage_modifier, "non-weapon damage", true),
        (s.move_cost, "move cost", false),
        (s.use_cost, "use cost", false),
        (s.reequip_cost, "reequip cost", false),
    ];
    let mut lines: Vec<String> = ints
        .iter()
        .filter(|(n, _, _)| *n != 0)
        .map(|(n, label, percent)| format!("{} {label}", signed(*n, *percent)))
        .collect();
    if s.critical_multiplier != 0.0 {
        // `f32` Display gives the shortest decimal ("0.5", not "0.50000001").
        lines.push(format!("{:+} critical multiplier", s.critical_multiplier));
    }
    lines
}

/// `25` for 25.0, `12.5` for 12.5.
fn percent(chance: f32) -> String {
    let s = format!("{chance:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn rounds(n: u32) -> String {
    if n == 1 { "1 round".to_string() } else { format!("{n} rounds") }
}

fn condition_line(apply: &CondApply, dataset: &Dataset, obj: &str, subj: &str) -> String {
    let name = dataset
        .conditions
        .get(apply.condition.index())
        .map(|c| c.name.as_str())
        .unwrap_or("an unknown condition");
    let removal = apply.magnitude == MAGNITUDE_REMOVE_ALL || apply.magnitude == 0;
    let text = if removal && apply.duration > 0 {
        format!("makes {subj} immune to {name} for {}", rounds(apply.duration))
    } else if removal {
        format!("clears {name} from {obj}")
    } else {
        let mut t = format!("gives {obj} {name} x{}", apply.magnitude);
        if apply.duration > 0 {
            t.push_str(&format!(" for {}", rounds(apply.duration)));
        }
        t
    };
    if apply.chance > 0.0 && apply.chance < 100.0 {
        format!("{}% chance: {text}", percent(apply.chance))
    } else {
        let mut chars = text.chars();
        let first = chars.next().map(|c| c.to_ascii_uppercase()).into_iter();
        first.chain(chars).collect()
    }
}


/// What an actor condition does while it lasts: its stat changes, then what
/// happens each round and each full round, as plain lines.
pub fn describe_condition(condition: &dhayavar_model::Condition) -> Vec<String> {
    let mut lines = stat_lines(&condition.effect.stats);
    lines.extend(points_line(condition.effect.hp_min, condition.effect.hp_max, "HP"));
    lines.extend(points_line(condition.effect.ap_min, condition.effect.ap_max, "AP"));
    for (prefix, effect) in [("Each round", &condition.round_effect), ("Each full round", &condition.full_round_effect)] {
        let mut each = stat_lines(&effect.stats);
        each.extend(points_line(effect.hp_min, effect.hp_max, "HP"));
        each.extend(points_line(effect.ap_min, effect.ap_max, "AP"));
        for line in each {
            let mut chars = line.chars();
            let lower: String = chars.next().map(|c| c.to_ascii_lowercase()).into_iter().chain(chars).collect();
            lines.push(format!("{prefix}: {lower}"));
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use dhayavar_model::{CondIdx, Condition, StatChanges};

    fn cond(id: &str, name: &str) -> Condition {
        Condition {
            id: id.into(),
            name: name.into(),
            icon: None,
            description: String::new(),
            category: String::new(),
            stackable: true,
            positive: false,
            effect: Effect::default(),
            round_effect: Effect::default(),
            full_round_effect: Effect::default(),
            applied_by: vec![],
            cured_by: vec![],
        }
    }

    fn dataset() -> Dataset {
        Dataset {
            conditions: vec![cond("bleed", "Bleeding"), cond("poison", "Poison")],
            ..Dataset::default()
        }
    }

    fn apply(c: u32, magnitude: i32, duration: u32, chance: f32) -> CondApply {
        CondApply { condition: CondIdx(c), magnitude, duration, chance }
    }

    #[test]
    fn describe_formats_chance_target_condition_magnitude_duration() {
        let ds = dataset();
        let set = EffectSet {
            hit: Some(Effect {
                conditions_target: vec![apply(0, 1, 5, 25.0)],
                conditions_source: vec![apply(1, 2, 0, 100.0)],
                ..Effect::default()
            }),
            ..EffectSet::default()
        };
        let groups = describe(&set, &ds, Perspective::Item);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].trigger, "When you hit");
        assert_eq!(
            groups[0].lines,
            vec![
                "Gives you Poison x2".to_string(),
                "25% chance: gives the enemy Bleeding x1 for 5 rounds".to_string(),
            ]
        );
        // The same data read as a monster's: "it" owns the source list.
        let set = EffectSet { hit: set.hit.clone(), ..EffectSet::default() };
        let g = describe(&set, &ds, Perspective::Monster);
        assert_eq!(g[0].trigger, "When it hits you");
        assert_eq!(
            g[0].lines,
            vec![
                "Gives itself Poison x2".to_string(),
                "25% chance: gives you Bleeding x1 for 5 rounds".to_string(),
            ]
        );
    }

    #[test]
    fn monster_perspective_has_no_kill_group() {
        let ds = dataset();
        let fx = Effect { conditions_source: vec![apply(0, 1, 0, 100.0)], ..Effect::default() };
        let set = EffectSet { kill: Some(fx.clone()), hit_received: Some(fx), ..EffectSet::default() };
        let monster = describe(&set, &ds, Perspective::Monster);
        assert_eq!(monster.len(), 1);
        assert_eq!(monster[0].trigger, "When you hit it");
        let item = describe(&set, &ds, Perspective::Item);
        assert!(item.iter().any(|g| g.trigger == "When you kill"));
    }

    #[test]
    fn clearing_effect_reads_as_clears() {
        let ds = dataset();
        let set = EffectSet {
            use_: Some(Effect {
                conditions_source: vec![
                    apply(0, MAGNITUDE_REMOVE_ALL, 0, 100.0),
                    apply(1, MAGNITUDE_REMOVE_ALL, 20, 100.0),
                ],
                ..Effect::default()
            }),
            ..EffectSet::default()
        };
        let g = describe(&set, &ds, Perspective::Item);
        assert_eq!(g[0].trigger, "When used");
        assert_eq!(
            g[0].lines,
            vec![
                "Clears Bleeding from you".to_string(),
                "Makes you immune to Poison for 20 rounds".to_string(),
            ]
        );
    }

    #[test]
    fn stat_and_point_changes_are_sentences_and_empty_effects_vanish() {
        let ds = dataset();
        let set = EffectSet {
            equip: Some(Effect {
                stats: StatChanges { max_hp: 5, attack_cost: -2, ..StatChanges::default() },
                ..Effect::default()
            }),
            use_: Some(Effect { hp_min: 5, hp_max: 10, ap_min: -3, ap_max: -3, ..Effect::default() }),
            hit: Some(Effect::default()),
            ..EffectSet::default()
        };
        let g = describe(&set, &ds, Perspective::Item);
        assert_eq!(g.len(), 2, "an empty effect has no group: {g:?}");
        assert_eq!(g[0].trigger, "While equipped");
        assert_eq!(g[0].lines, vec!["+5 max HP".to_string(), "-2 attack cost".to_string()]);
        assert_eq!(g[1].trigger, "When used");
        assert_eq!(g[1].lines, vec!["Restores 5-10 HP".to_string(), "Costs 3 AP".to_string()]);
    }

    #[test]
    fn monster_death_effect_is_its_own_group() {
        let ds = dataset();
        let fx = ActorEffects {
            death: Some(Effect { conditions_source: vec![apply(0, 1, 3, 100.0)], ..Effect::default() }),
            ..ActorEffects::default()
        };
        let g = describe_actor(&fx, &ds);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].trigger, "When it dies");
        assert_eq!(g[0].lines, vec!["Gives you Bleeding x1 for 3 rounds".to_string()]);
        assert_eq!(g[0].conditions, vec![Some(CondIdx(0))], "the sentence names a condition the page can link");
    }

    #[test]
    fn an_unknown_condition_index_does_not_panic() {
        let ds = dataset();
        let set = EffectSet {
            hit: Some(Effect { conditions_target: vec![apply(99, 1, 0, 100.0)], ..Effect::default() }),
            ..EffectSet::default()
        };
        let g = describe(&set, &ds, Perspective::Item);
        assert_eq!(g[0].lines, vec!["Gives the enemy an unknown condition x1".to_string()]);
        assert_eq!(g[0].conditions, vec![None]);
    }
}

#[cfg(test)]
mod condition_tests {
    use super::*;
    use dhayavar_model::{Condition, StatChanges};

    fn condition(effect: Effect, round: Effect, full: Effect) -> Condition {
        Condition {
            id: "c".into(),
            name: "C".into(),
            icon: None,
            description: String::new(),
            category: String::new(),
            stackable: false,
            positive: false,
            effect,
            round_effect: round,
            full_round_effect: full,
            applied_by: vec![],
            cured_by: vec![],
        }
    }

    #[test]
    fn condition_effect_sentence_covers_stats_and_each_round_changes() {
        let c = condition(
            Effect { stats: StatChanges { attack_chance: -10, move_cost: 5, ..Default::default() }, ..Default::default() },
            Effect { hp_min: -2, hp_max: -2, ..Default::default() },
            Effect { ap_min: -1, ap_max: -1, ..Default::default() },
        );
        assert_eq!(
            describe_condition(&c),
            vec![
                "-10% attack chance".to_string(),
                "+5 move cost".to_string(),
                "Each round: loses 2 HP".to_string(),
                "Each full round: costs 1 AP".to_string(),
            ]
        );
    }

    #[test]
    fn a_condition_with_no_effect_has_no_lines() {
        assert!(describe_condition(&condition(Effect::default(), Effect::default(), Effect::default())).is_empty());
    }
}
