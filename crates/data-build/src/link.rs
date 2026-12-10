//! Joins the raw records into the linked `dhayavar-model` dataset.
//!
//! This is the build-time replacement for the old site's `Main.linkTemp()`:
//! records are deduplicated, references are resolved to typed indices, and
//! backlinks are filled (who drops an item, who sells it, what applies or
//! cures a condition). Unresolvable references become [`Warning`]s and are
//! skipped; linking never panics on bad data.
//!
//! Joins that need conversations (quests an NPC is involved in, items given
//! via quests, conditions applied by dialogue) are added by the quests stage;
//! joins that need map data (`Actor::locations`) by the maps stage. Prices and
//! experience come from `dhayavar_game_logic` (the old site's formulas).

use crate::pipeline::Built;
use crate::raw::*;
use crate::warnings::Warning;
use dhayavar_game_logic::cost::{item_cost, with_modifier, BUY_MARKUP, SELL_MODIFIER};
use dhayavar_game_logic::exp::monster_exp;
use dhayavar_model::*;
use std::collections::{HashMap, HashSet};

/// Item id the old site's `isMerchant` ignores: a droplist with only gold is not a shop.
const GOLD: &str = "gold";

/// Links a loaded game into a dataset.
///
/// Duplicate ids: the last record in load order wins and earlier copies are
/// dropped (as in the old site). The loader's per-id [`Warning::DuplicateId`]s
/// are kept, except phrase duplicates, which collapse into one
/// [`Warning::DuplicatePhrases`].
///
/// Quest log text goes to [`Built::text`]; the map details stay empty until
/// the maps stage.
pub fn link(raw: &RawGame) -> (Built, Vec<Warning>) {
    let mut warnings = collapse_phrase_duplicates(raw.warnings.clone());

    let categories = last_wins(&raw.item_categories);
    let conditions = last_wins(&raw.actor_conditions);
    let items = last_wins(&raw.items);
    let monsters = last_wins(&raw.monsters);
    let droplists = last_wins(&raw.droplists);
    let quests = last_wins(&raw.quests);

    let mut cx = Linker {
        categories: categories.iter().map(|c| c.id.as_str()).collect(),
        conditions: index_of(&conditions, CondIdx),
        items: index_of(&items, ItemIdx),
        droplists: index_of(&droplists, DroplistIdx),
        warnings: &mut warnings,
    };

    let mut ds = Dataset {
        categories: categories.iter().map(category).collect(),
        conditions: conditions.iter().map(|c| cx.condition(c)).collect(),
        items: items.iter().map(|i| cx.item(i)).collect(),
        droplists: droplists.iter().map(|d| cx.droplist(d)).collect(),
        actors: monsters.iter().map(|m| cx.actor(m)).collect(),
        quests: quests.iter().map(quest).collect(),
        ..Dataset::default()
    };
    apply_formulas(&mut ds);
    link_drops_and_shops(&mut ds);
    link_conditions(&mut ds);
    let text = TextBlob {
        quest_stages: quests
            .iter()
            .map(|q| q.stages.iter().map(|s| s.log_text.clone().unwrap_or_default()).collect())
            .collect(),
    };
    (Built { core: ds, map_details: MapDetails::default(), text, way: Default::default() }, warnings)
}

fn collapse_phrase_duplicates(warnings: Vec<Warning>) -> Vec<Warning> {
    let (phrases, mut rest): (Vec<_>, Vec<_>) =
        warnings.into_iter().partition(|w| matches!(w, Warning::DuplicateId { kind: "phrase", .. }));
    if !phrases.is_empty() {
        rest.push(Warning::DuplicatePhrases { count: phrases.len() });
    }
    rest
}

/// Keeps, for each id, only the last record in load order (at its position).
fn last_wins<T: Sourced + Clone>(records: &[T]) -> Vec<T> {
    let last: HashMap<&str, usize> = records.iter().enumerate().map(|(i, r)| (r.id(), i)).collect();
    records.iter().enumerate().filter(|(i, r)| last[r.id()] == *i).map(|(_, r)| r.clone()).collect()
}

fn index_of<T: Sourced, I>(records: &[T], make: impl Fn(u32) -> I) -> HashMap<&str, I> {
    records.iter().enumerate().map(|(i, r)| (r.id(), make(i as u32))).collect()
}

/// Rounds a raw number to an integer stat (missing = 0).
fn int(x: Option<f64>) -> i32 {
    x.unwrap_or(0.0).round() as i32
}

/// Rounds a raw number to a non-negative integer stat (missing = 0).
fn uint(x: Option<f64>) -> u32 {
    x.unwrap_or(0.0).round().max(0.0) as u32
}

/// Parses a chance as written in the game files: a percentage (`"25"`) or a
/// ratio (`"1/10"` = 10%). A missing chance is 100%.
fn parse_chance(chance: Option<&str>) -> Option<f32> {
    let Some(s) = chance.map(str::trim) else { return Some(100.0) };
    let pct = match s.split_once('/') {
        Some((a, b)) => {
            let (a, b): (f64, f64) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
            if b == 0.0 {
                return None;
            }
            a / b * 100.0
        }
        None => s.parse::<f64>().ok()?,
    };
    pct.is_finite().then_some(pct as f32)
}

fn category(c: &RawItemCategory) -> ItemCategory {
    ItemCategory {
        id: c.id.clone(),
        name: c.name.clone(),
        inventory_slot: c.inventory_slot.clone(),
        size: c.size.clone().unwrap_or_default(),
        action_type: c.action_type.clone().unwrap_or_default(),
    }
}

/// A quest belongs in the web quest list when the game shows it in its quest
/// log and it has a real name. A name equal to the id means nobody named it:
/// `base_nondisplay` is flagged `showInLog` but is the developer debug marker.
fn quest(q: &RawQuest) -> Quest {
    let name = q.name.clone().unwrap_or_default();
    Quest {
        id: q.id.clone(),
        show_in_log: q.show_in_log == Some(1) && name != q.id,
        name,
        stages: q
            .stages
            .iter()
            .map(|s| QuestStage {
                progress: s.progress.unwrap_or(0).max(0) as u32,
                xp: s.reward_experience.unwrap_or(0).max(0) as u32,
                finishes: s.finishes_quest == Some(1),
            })
            .collect(),
        // Filled by the quests stage.
        graph: QuestGraph::default(),
        starts_with: None,
    }
}

/// Id-to-index maps of the deduplicated records, plus the warning sink.
struct Linker<'a> {
    categories: HashSet<&'a str>,
    conditions: HashMap<&'a str, CondIdx>,
    items: HashMap<&'a str, ItemIdx>,
    droplists: HashMap<&'a str, DroplistIdx>,
    warnings: &'a mut Vec<Warning>,
}

/// Which record a reference or value came from, for warnings.
#[derive(Clone, Copy)]
struct Origin<'r> {
    kind: &'static str,
    id: &'r str,
}

impl Linker<'_> {
    fn unresolved(&mut self, from: Origin, to_kind: &'static str, to_id: &str) {
        self.warnings.push(Warning::UnresolvedRef {
            from_kind: from.kind,
            from_id: from.id.to_string(),
            to_kind,
            to_id: to_id.to_string(),
        });
    }

    fn chance(&mut self, from: Origin, chance: Option<&str>) -> f32 {
        parse_chance(chance).unwrap_or_else(|| {
            self.warnings.push(Warning::InvalidChance {
                from_kind: from.kind,
                from_id: from.id.to_string(),
                chance: chance.unwrap_or_default().to_string(),
            });
            0.0
        })
    }

    /// `default_magnitude` is what the game reads when a condition entry has none:
    /// 1 for the conditions gear grants while worn (`addedConditions`), "remove all"
    /// for every other list (`ItemTraitsParser`).
    fn cond_applies(&mut self, from: Origin, list: &[RawCondApply], default_magnitude: i32) -> Vec<CondApply> {
        list.iter()
            .filter_map(|c| {
                let Some(&condition) = self.conditions.get(c.condition.as_str()) else {
                    self.unresolved(from, "actor_condition", &c.condition);
                    return None;
                };
                Some(CondApply {
                    condition,
                    magnitude: c.magnitude.map_or(default_magnitude, |m| m.round() as i32),
                    duration: uint(c.duration),
                    chance: self.chance(from, c.chance.as_deref()),
                })
            })
            .collect()
    }

    fn effect(&mut self, from: Origin, e: &RawEffect) -> Effect {
        let range = |r: Option<RawRange>| r.map_or((0, 0), |r| (r.min.round() as i32, r.max.round() as i32));
        let (damage_min, damage_max) = range(e.increase_attack_damage);
        let (hp_min, hp_max) = range(e.increase_current_hp);
        let (ap_min, ap_max) = range(e.increase_current_ap);
        let (attacker_hp_min, attacker_hp_max) = range(e.increase_attacker_current_hp);
        let (attacker_ap_min, attacker_ap_max) = range(e.increase_attacker_current_ap);
        // `addedConditions` (equip effects) go to the wearer, like `conditionsSource`.
        let mut conditions_source = self.cond_applies(from, &e.added_conditions, 1);
        conditions_source.extend(self.cond_applies(from, &e.conditions_source, MAGNITUDE_REMOVE_ALL));
        Effect {
            stats: StatChanges {
                max_hp: int(e.increase_max_hp),
                max_ap: int(e.increase_max_ap),
                attack_chance: int(e.increase_attack_chance),
                attack_cost: int(e.increase_attack_cost),
                damage_min,
                damage_max,
                block_chance: int(e.increase_block_chance),
                damage_resistance: int(e.increase_damage_resistance),
                critical_chance: int(e.increase_critical_skill),
                critical_multiplier: e.set_critical_multiplier.unwrap_or(0.0) as f32,
                non_weapon_damage_modifier: int(e.set_non_weapon_damage_modifier),
                move_cost: int(e.increase_move_cost),
                use_cost: int(e.increase_use_item_cost),
                reequip_cost: int(e.increase_reequip_cost),
            },
            hp_min,
            hp_max,
            ap_min,
            ap_max,
            attacker_hp_min,
            attacker_hp_max,
            attacker_ap_min,
            attacker_ap_max,
            conditions_source,
            conditions_target: self.cond_applies(from, &e.conditions_target, MAGNITUDE_REMOVE_ALL),
        }
    }

    fn opt_effect(&mut self, from: Origin, e: &Option<RawEffect>) -> Option<Effect> {
        e.as_ref().map(|e| self.effect(from, e))
    }

    fn condition(&mut self, c: &RawActorCondition) -> Condition {
        let from = Origin { kind: "actor_condition", id: &c.id };
        let mut effect = |e: &Option<RawEffect>| self.opt_effect(from, e).unwrap_or_default();
        Condition {
            id: c.id.clone(),
            name: c.name.clone(),
            icon: c.icon_id.clone(),
            description: c.description.clone().unwrap_or_default(),
            category: c.category.clone().unwrap_or_default(),
            stackable: c.is_stacking == Some(1),
            positive: c.is_positive == Some(1),
            effect: effect(&c.ability_effect),
            round_effect: effect(&c.round_effect),
            full_round_effect: effect(&c.full_round_effect),
            // Filled by `link_conditions`.
            applied_by: Vec::new(),
            cured_by: Vec::new(),
        }
    }

    fn item(&mut self, i: &RawItem) -> Item {
        let from = Origin { kind: "item", id: &i.id };
        if !self.categories.contains(i.category.as_str()) {
            self.unresolved(from, "item_category", &i.category);
        }
        // `missEffect` / `missReceivedEffect` are not shown (as on the old site).
        let effects = EffectSet {
            equip: self.opt_effect(from, &i.equip_effect),
            hit: self.opt_effect(from, &i.hit_effect),
            hit_received: self.opt_effect(from, &i.hit_received_effect),
            kill: self.opt_effect(from, &i.kill_effect),
            use_: self.opt_effect(from, &i.use_effect),
        };
        Item {
            id: i.id.clone(),
            name: i.name.clone(),
            icon: i.icon_id.clone(),
            description: i.description.clone().unwrap_or_default(),
            category: i.category.clone(),
            // The file's `baseMarketCost`; `apply_formulas` recomputes it for
            // items without a manual price.
            base_price: i.base_market_cost.unwrap_or(0).max(0) as u32,
            // Set by `apply_formulas` (needs the category).
            is_weapon: false,
            display_type: i.displaytype.clone().unwrap_or_else(|| "ordinary".into()),
            has_manual_price: i.has_manual_price == Some(1),
            effects,
            // Backlinks, filled by `link_drops_and_shops` and the quests stage.
            dropped_by: Vec::new(),
            sold_by: Vec::new(),
            given_by_quests: Vec::new(),
        }
    }

    fn droplist(&mut self, d: &RawDroplist) -> Droplist {
        let from = Origin { kind: "droplist", id: &d.id };
        let entries = d
            .items
            .iter()
            .filter_map(|e| {
                let Some(&item) = self.items.get(e.item_id.as_str()) else {
                    self.unresolved(from, "item", &e.item_id);
                    return None;
                };
                let q = e.quantity.unwrap_or(RawRange { min: 1.0, max: 1.0 });
                Some(DropEntry {
                    item,
                    chance: self.chance(from, e.chance.as_deref()),
                    qty_min: uint(Some(q.min)),
                    qty_max: uint(Some(q.max)),
                })
            })
            .collect();
        Droplist { id: d.id.clone(), entries }
    }

    fn actor(&mut self, m: &RawMonster) -> Actor {
        let from = Origin { kind: "monster", id: &m.id };
        let droplist = match m.droplist_id.as_deref().filter(|d| !d.is_empty()) {
            None => None,
            Some(id) => {
                let found = self.droplists.get(id).copied();
                if found.is_none() {
                    self.unresolved(from, "droplist", id);
                }
                found
            }
        };
        let damage = m.attack_damage.unwrap_or_default();
        Actor {
            id: m.id.clone(),
            name: m.name.clone(),
            icon: m.icon_id.clone(),
            max_hp: uint(m.max_hp),
            max_ap: uint(m.max_ap),
            attack_chance: uint(m.attack_chance),
            attack_cost: uint(m.attack_cost),
            damage_min: uint(Some(damage.min)),
            damage_max: uint(Some(damage.max)),
            block_chance: uint(m.block_chance),
            damage_resistance: uint(m.damage_resistance),
            critical_chance: uint(m.critical_skill),
            critical_multiplier: m.critical_multiplier.unwrap_or(0.0) as f32,
            move_cost: uint(m.move_cost),
            // Filled by `apply_formulas` (`game_logic::exp`).
            exp: 0,
            unique: m.unique == Some(1),
            faction: m.faction.clone().unwrap_or_default(),
            monster_class: m.monster_class.clone().unwrap_or_default(),
            effects: ActorEffects {
                hit: self.opt_effect(from, &m.hit_effect),
                hit_received: self.opt_effect(from, &m.hit_received_effect),
                death: self.opt_effect(from, &m.death_effect),
            },
            droplist,
            // Filled by `link_drops_and_shops`.
            shop: Vec::new(),
            // Filled by the maps stage from spawn groups (needs parsed TMX).
            locations: Vec::new(),
            // Filled by the quests stage (conversation walk).
            quests: Vec::new(),
            can_turn_hostile: Vec::new(),
            friendly: false,
        }
    }
}

/// Fills what the old site computed with its formulas: each item's game price
/// (`baseMarketCost`) and each actor's experience. Runs before shops are
/// built, which price from `base_price`.
fn apply_formulas(ds: &mut Dataset) {
    let weapon_categories: HashSet<&str> = ds
        .categories
        .iter()
        .filter(|c| c.inventory_slot.as_deref() == Some("weapon"))
        .map(|c| c.id.as_str())
        .collect();
    let weapon: Vec<bool> = ds.items.iter().map(|i| weapon_categories.contains(i.category.as_str())).collect();
    for (item, is_weapon) in ds.items.iter_mut().zip(weapon) {
        item.is_weapon = is_weapon;
        item.base_price = item_cost(item);
    }
    for actor in &mut ds.actors {
        actor.exp = monster_exp(actor);
    }
}

/// The old site's `isMerchant`: a droplist with anything other than just gold.
fn is_merchant(ds: &Dataset, droplist: &Droplist) -> bool {
    match droplist.entries.as_slice() {
        [] => false,
        [only] => ds.items[only.item.index()].id != GOLD,
        _ => true,
    }
}

/// NPC merchants get a shop (and the items a `sold_by` link); every other
/// actor with a droplist drops its items (`dropped_by`).
fn link_drops_and_shops(ds: &mut Dataset) {
    for a in 0..ds.actors.len() {
        let Some(dl) = ds.actors[a].droplist else { continue };
        let actor = ActorIdx(a as u32);
        let droplist = &ds.droplists[dl.index()];
        let shop = ds.actors[a].kind() == ActorKind::Npc && is_merchant(ds, droplist);
        let entries = droplist.entries.clone();
        for e in entries {
            let item = &mut ds.items[e.item.index()];
            if shop {
                item.sold_by.push(actor);
                ds.actors[a].shop.push(ShopEntry {
                    item: e.item,
                    // What the player pays (base price + 15%) and gets (base - 15%),
                    // as the old site showed them.
                    price: with_modifier(item.base_price, BUY_MARKUP),
                    sell: with_modifier(item.base_price, SELL_MODIFIER),
                });
            } else {
                item.dropped_by.push(DropRef {
                    actor,
                    droplist: dl,
                    chance: e.chance,
                    qty_min: e.qty_min,
                    qty_max: e.qty_max,
                });
            }
        }
    }
}

/// Fills `Condition::applied_by` / `cured_by` from item and monster effects:
/// items first (in item order), then actors.
fn link_conditions(ds: &mut Dataset) {
    let mut found: Vec<(CondIdx, AppliedBy)> = Vec::new();
    let mut collect = |by: Applier, trigger: Trigger, effect: &Option<Effect>| {
        let Some(e) = effect else { return };
        let lists = [(Aim::Source, &e.conditions_source), (Aim::Target, &e.conditions_target)];
        for (aim, list) in lists {
            for c in list {
                let entry = AppliedBy {
                    by: by.clone(),
                    trigger,
                    aim,
                    chance: c.chance,
                    magnitude: c.magnitude,
                    duration: c.duration,
                };
                found.push((c.condition, entry));
            }
        }
    };
    for (i, item) in ds.items.iter().enumerate() {
        let by = Applier::Item(ItemIdx(i as u32));
        let fx = &item.effects;
        collect(by.clone(), Trigger::Equip, &fx.equip);
        collect(by.clone(), Trigger::Use, &fx.use_);
        collect(by.clone(), Trigger::Hit, &fx.hit);
        collect(by.clone(), Trigger::HitReceived, &fx.hit_received);
        collect(by, Trigger::Kill, &fx.kill);
    }
    for (a, actor) in ds.actors.iter().enumerate() {
        let by = Applier::Actor(ActorIdx(a as u32));
        let fx = &actor.effects;
        collect(by.clone(), Trigger::Hit, &fx.hit);
        collect(by.clone(), Trigger::HitReceived, &fx.hit_received);
        collect(by, Trigger::Death, &fx.death);
    }
    for (cond, entry) in found {
        let c = &mut ds.conditions[cond.index()];
        if entry.is_cure() {
            c.cured_by.push(entry);
        } else {
            c.applied_by.push(entry);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::parse_chance;

    #[test]
    fn chance_reads_percentages_and_ratios() {
        assert_eq!(parse_chance(Some("25")), Some(25.0));
        assert_eq!(parse_chance(Some("1/10")), Some(10.0));
        assert_eq!(parse_chance(Some("1/10000")), Some(0.01));
        assert_eq!(parse_chance(None), Some(100.0));
        assert_eq!(parse_chance(Some("often")), None);
        assert_eq!(parse_chance(Some("1/0")), None);
    }
}
