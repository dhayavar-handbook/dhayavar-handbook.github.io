//! The calculator page's state and rules: a [`Payload`] (the build, opponent
//! and settings the share link holds) plus the operations the Build tab offers.
//!
//! Rules (design: `docs/superpowers/specs/2026-12-10-calculator-build-tab-design.md`):
//! a build never spends more points than it has, but spending fewer is fine;
//! a skill level is free only through a ticked quest grant that the data lists
//! (see `build_rules`). Every operation that can change what fits ends with
//! [`reconcile`](crate::build_rules::reconcile).

use std::collections::HashMap;

use dhayavar_model::actors::ActorKind;
use dhayavar_model::{Dataset, Item, SkillGrant};

use crate::build_rules::{is_proficiency, 
    claimed_levels, fortitude_min_level, level_up_points, level_up_points_spent, reconcile, skill_point_budget, skill_points_spent, Reset,
};
use crate::codec::{decode_build, encode_query, ActiveCondition, CodecError, DroppedRef, Payload, SLOTS};
use crate::combat::adapter::{compute_summary, monster_from_actor, Library};
use crate::combat::combat_math::CombatSummary;
use crate::combat::model::{Build, ConditionEntry, Equipment, Horde, LevelUpChoices};
use crate::combat::skill_data::{skill_constants as sc, skill_ids};
use crate::combat::combat_math::get_turns_to_kill_target;
use crate::combat::stat_engine::{resolve_monster_stats, resolve_player_stats, PlayerStats};
use crate::skill_meta::{skill_meta, unmet_requirement, SkillContext};

/// The highest character level the page accepts.
pub const MAX_LEVEL: u32 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelUpStat {
    Health,
    AttackChance,
    AttackDamage,
    BlockChance,
}

/// Something to tell the user about the build they opened.
#[derive(Debug, Clone, PartialEq)]
pub enum Notice {
    /// `reconcile` removed or moved something to make the build fit its level.
    Reset(Reset),
    /// The link named something the game data no longer has.
    Dropped(DroppedRef),
    /// The link could not be read at all.
    BadLink(CodecError),
}

/// Stats a skill's requirement can read, from the current resolved player stats.
pub struct SkillStats {
    pub max_hp: Option<f64>,
    pub block_chance: Option<f64>,
}

/// One quest reward that raises a skill, as the Skills card lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct GrantChoice {
    pub id: String,
    /// The NPCs whose conversation gives it; empty when only a script or sign does.
    pub giver_names: Vec<String>,
    /// Names of the maps whose script starts it, for a reward no NPC gives.
    pub place_names: Vec<String>,
    pub ticked: bool,
    /// Another reward of the same choice is already ticked: the game lets the player take only one.
    pub blocked: bool,
}

pub struct CalcResults {
    pub summary: CombatSummary,
    pub stats: PlayerStats,
    /// Whole turns the engine counts to kill the opponent; infinite when it cannot.
    pub turns_to_kill: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CalcState {
    pub payload: Payload,
    /// What loading the link changed; the page clears it on the next edit.
    pub notices: Vec<Notice>,
}

impl Default for CalcState {
    fn default() -> Self {
        CalcState::new()
    }
}

impl CalcState {
    pub fn new() -> CalcState {
        CalcState { payload: Payload::default(), notices: Vec::new() }
    }

    /// The state for a page address (`?b=<code>`, or a query without one).
    pub fn from_query(search: &str, ds: &Dataset) -> CalcState {
        // The router gives the query without its `?`; the codec only finds `b=` among other
        // parameters (`fbclid`, `utm_*`) after one.
        let search = if search.starts_with('?') { search.to_string() } else { format!("?{search}") };
        match decode_build(&search, ds) {
            Ok(decoded) => {
                let mut state = CalcState { payload: decoded.payload, notices: decoded.dropped.into_iter().map(Notice::Dropped).collect() };
                state.clamp_to_sane_numbers();
                state.reconcile_into_notices(ds);
                state
            }
            Err(CodecError::Empty) => CalcState::new(),
            Err(e) => CalcState { payload: Payload::default(), notices: vec![Notice::BadLink(e)] },
        }
    }

    /// Replaces the build with the one in `text`: a bare code, `?b=<code>` or a whole link. Things the game
    /// data no longer has are left out and listed in `notices`. On `Err` nothing changes.
    pub fn import(&mut self, text: &str, ds: &Dataset) -> Result<(), CodecError> {
        let decoded = decode_build(text, ds)?;
        self.payload = decoded.payload;
        self.notices = decoded.dropped.into_iter().map(Notice::Dropped).collect();
        self.clamp_to_sane_numbers();
        self.reconcile_into_notices(ds);
        Ok(())
    }

    /// The address query for this state.
    pub fn to_query(&self) -> String {
        encode_query(&self.payload)
    }

    /// A link can carry any number. Bring the ones the rest of the code adds up or loops over down to
    /// `MAX_LEVEL`, so that nothing overflows or allocates without bound; `reconcile` then resets whatever
    /// still does not fit the level, and says so.
    fn clamp_to_sane_numbers(&mut self) {
        let b = &mut self.payload.build;
        b.level = b.level.clamp(1, MAX_LEVEL);
        let c = &mut b.level_up_choices;
        for v in [&mut c.health, &mut c.attack_chance, &mut c.attack_damage, &mut c.block_chance] {
            *v = (*v).min(MAX_LEVEL);
        }
        for level in b.skill_levels.values_mut() {
            *level = (*level).min(MAX_LEVEL);
        }
        b.fortitude_levels.truncate(MAX_LEVEL as usize);
    }

    fn reconcile_into_notices(&mut self, ds: &Dataset) {
        let resets = reconcile(&mut self.payload.build, &ds.skill_grants);
        self.notices.extend(resets.into_iter().map(Notice::Reset));
    }

    pub fn set_level(&mut self, level: u32, ds: &Dataset) {
        self.notices.clear();
        self.payload.build.level = level.clamp(1, MAX_LEVEL);
        self.reconcile_into_notices(ds);
    }

    /// Sets how many level-up points go to `stat`; refused (no change) if the build would spend more than its level gives.
    pub fn set_level_up_choice(&mut self, stat: LevelUpStat, points: u32) {
        let mut next = self.payload.build.level_up_choices.clone();
        match stat {
            LevelUpStat::Health => next.health = points,
            LevelUpStat::AttackChance => next.attack_chance = points,
            LevelUpStat::AttackDamage => next.attack_damage = points,
            LevelUpStat::BlockChance => next.block_chance = points,
        }
        let total = next.health + next.attack_chance + next.attack_damage + next.block_chance;
        if total <= level_up_points(self.payload.build.level) {
            self.notices.clear();
            self.payload.build.level_up_choices = next;
        }
    }

    pub fn level_up_points_left(&self) -> u32 {
        level_up_points(self.payload.build.level).saturating_sub(level_up_points_spent(&self.payload.build))
    }

    pub fn skill_points_left(&self, ds: &Dataset) -> u32 {
        skill_point_budget(self.payload.build.level).saturating_sub(skill_points_spent(&self.payload.build, &ds.skill_grants))
    }

    /// Sets a skill's level. `Err` says why not (cap, unmet requirement, no point left, or below its ticked quest levels) and changes nothing.
    pub fn set_skill_level(&mut self, skill: &str, level: u32, ds: &Dataset, stats: &SkillStats) -> Result<(), String> {
        let meta = skill_meta(skill).ok_or_else(|| format!("{skill} is not a calculator skill"))?;
        let build = &self.payload.build;
        let current = build.skill_levels.get(skill).copied().unwrap_or(0);
        if meta.max_level.is_some_and(|cap| level > cap) {
            return Err(format!("{} goes up to level {}", meta.name, meta.max_level.unwrap_or(0)));
        }
        let claimed = claimed_levels(build, &ds.skill_grants).get(skill).copied().unwrap_or(0);
        if level < claimed {
            return Err(format!("{claimed} of {}'s levels come from quests you ticked", meta.name));
        }
        if is_proficiency(skill) && level > 0 && claimed == 0 {
            return Err(format!("{} can only be learned from a quest reward: tick it below", meta.name));
        }
        if level > current {
            if skill == skill_ids::FORTITUDE {
                if fortitude_min_level(level) > build.level {
                    return Err(format!("Requires character level {}", fortitude_min_level(level)));
                }
            } else {
                let ctx = SkillContext { level: build.level, skill_levels: &build.skill_levels, max_hp: stats.max_hp, block_chance: stats.block_chance };
                if let Some(why) = unmet_requirement(skill, level, &ctx) {
                    return Err(why);
                }
            }
        }
        let mut next = build.clone();
        if level == 0 {
            next.skill_levels.remove(skill);
        } else {
            next.skill_levels.insert(skill.to_string(), level);
        }
        if skill == skill_ids::FORTITUDE {
            next.fortitude_levels.truncate(level as usize);
            while (next.fortitude_levels.len() as u32) < level {
                let n = next.fortitude_levels.len() as u32 + 1;
                let at = fortitude_min_level(n).max(next.fortitude_levels.last().copied().unwrap_or(1));
                next.fortitude_levels.push(at);
            }
        }
        if skill_points_spent(&next, &ds.skill_grants) > skill_point_budget(next.level) {
            return Err("No skill point left".to_string());
        }
        self.notices.clear();
        self.payload.build = next;
        Ok(())
    }

    /// Sets the character level at which fortitude point `index` (0-based) was taken, kept between what the point allows and the character level.
    /// Later points are moved up if they would come before it (`reconcile`).
    pub fn set_fortitude_point_level(&mut self, index: usize, at_level: u32, ds: &Dataset) {
        if index >= self.payload.build.fortitude_levels.len() {
            return;
        }
        let min = fortitude_min_level(index as u32 + 1);
        let max = self.payload.build.level.max(min);
        self.notices.clear();
        self.payload.build.fortitude_levels[index] = at_level.clamp(min, max);
        self.reconcile_into_notices(ds);
        // Moving a point is the user's own edit; only report resets that removed something.
        self.notices.retain(|n| !matches!(n, Notice::Reset(Reset::FortitudeLevels)));
    }

    /// The quest rewards that raise `skill`, in the data's order.
    pub fn grants_for(&self, skill: &str, ds: &Dataset) -> Vec<GrantChoice> {
        ds.skill_grants
            .iter()
            .filter(|g| g.skill == skill)
            .map(|g| GrantChoice {
                id: g.id.clone(),
                giver_names: g.givers.iter().filter_map(|a| ds.actors.get(a.index()).map(|a| a.name.clone())).collect(),
                place_names: g.places.iter().filter_map(|m| ds.maps.get(m.index()).map(|m| m.name.clone())).collect(),
                ticked: self.payload.build.quest_skills.contains(&g.id),
                blocked: self.taken_alternative(g, ds).is_some(),
            })
            .collect()
    }

    /// A ticked reward the game does not let the player take together with `grant`.
    fn taken_alternative<'a>(&self, grant: &SkillGrant, ds: &'a Dataset) -> Option<&'a SkillGrant> {
        ds.skill_grants.iter().find(|o| o.excludes(grant) && self.payload.build.quest_skills.contains(&o.id))
    }

    /// Ticks or unticks a quest reward. A reward whose choice was already made (another reward of the same menu is ticked) is refused. A tick lifts the skill to at least the number of ticked rewards for it (which needs the skill's own level requirement); an untick takes the level back only when no skill point can pay for it.
    pub fn set_grant(&mut self, grant_id: &str, ticked: bool, ds: &Dataset) -> Result<(), String> {
        let grant: &SkillGrant = ds.skill_grants.iter().find(|g| g.id == grant_id).ok_or_else(|| format!("{grant_id} is not a quest reward in the game data"))?;
        let skill = grant.skill.as_str();
        let was = self.payload.build.quest_skills.contains(grant_id);
        if was == ticked {
            return Ok(());
        }
        if ticked && self.taken_alternative(grant, ds).is_some() {
            return Err("The game lets you take only one of these rewards; untick the other first".to_string());
        }
        let mut next = self.payload.build.clone();
        if ticked {
            next.quest_skills.insert(grant_id.to_string());
            let claimed = claimed_levels(&next, &ds.skill_grants).get(skill).copied().unwrap_or(0);
            let current = next.skill_levels.get(skill).copied().unwrap_or(0);
            if claimed > current {
                if skill == skill_ids::FORTITUDE {
                    if fortitude_min_level(claimed) > next.level {
                        return Err(format!("Requires character level {}", fortitude_min_level(claimed)));
                    }
                } else {
                    let ctx = SkillContext { level: next.level, skill_levels: &next.skill_levels, max_hp: None, block_chance: None };
                    if let Some(why) = unmet_requirement(skill, claimed, &ctx) {
                        return Err(why);
                    }
                }
            }
        } else {
            next.quest_skills.remove(grant_id);
            if is_proficiency(skill) && !claimed_levels(&next, &ds.skill_grants).contains_key(skill) {
                // its first level came from this reward, and nothing else can start it
                next.skill_levels.remove(skill);
            } else if skill_points_spent(&next, &ds.skill_grants) > skill_point_budget(next.level) {
                let at = next.skill_levels.get(skill).copied().unwrap_or(0);
                if at <= 1 {
                    next.skill_levels.remove(skill);
                } else {
                    next.skill_levels.insert(skill.to_string(), at - 1);
                }
            }
        }
        self.notices.clear();
        self.payload.build = next;
        self.reconcile_into_notices(ds);
        Ok(())
    }

    /// The conditions the equipped items put on the player by themselves, as (condition id, magnitude): stackable ones add up, the others keep the strongest.
    /// Magnitude below zero is immunity. The engine applies these on top of the active conditions; this is only for showing them.
    pub fn equipment_conditions(&self, ds: &Dataset) -> Vec<(String, f64)> {
        let mut out: Vec<(String, f64)> = Vec::new();
        for slot in SLOTS {
            let Some(item) = self.payload.build.equipment.get(slot).and_then(|id| ds.items.iter().find(|i| i.id == *id)) else { continue };
            let Some(equip) = item.effects.equip.as_ref() else { continue };
            for c in &equip.conditions_source {
                let Some(cond) = ds.conditions.get(c.condition.index()) else { continue };
                let m = f64::from(c.magnitude);
                match out.iter_mut().find(|(id, _)| *id == cond.id) {
                    // an immunity beats any other instance, as in the engine
                    Some((_, have)) if *have == -99.0 || m == -99.0 => *have = -99.0,
                    Some((_, have)) => *have = if cond.stackable { *have + m } else { have.max(m) },
                    None => out.push((cond.id.clone(), m)),
                }
            }
        }
        out
    }

    /// Conditions the build can put on the enemy or on the player when it fights: item hit, hit-received and
    /// kill effects, and the skills that land a condition (concussion, crit1, crit2).
    pub fn inflicted_conditions(&self, ds: &Dataset) -> Vec<InflictedCondition> {
        let mut out = Vec::new();
        for slot in SLOTS {
            let Some(item) = self.payload.build.equipment.get(slot).and_then(|id| ds.items.iter().find(|i| i.id == *id)) else { continue };
            let fx = &item.effects;
            for (when, effect) in [("when you hit", &fx.hit), ("when you are hit", &fx.hit_received), ("when you kill", &fx.kill)] {
                let Some(effect) = effect else { continue };
                for (on_enemy, list) in [(true, &effect.conditions_target), (false, &effect.conditions_source)] {
                    for c in list {
                        let Some(cond) = ds.conditions.get(c.condition.index()) else { continue };
                        out.push(InflictedCondition {
                            condition_id: cond.id.clone(),
                            on_enemy,
                            when: when.to_string(),
                            source: item.name.clone(),
                            magnitude: c.magnitude,
                            duration: c.duration,
                            chance: c.chance,
                        });
                    }
                }
            }
        }
        let skills = &self.payload.build.skill_levels;
        for (skill, name, cond, chance, when) in [
            (skill_ids::CONCUSSION, "Concussion", "concussion", sc::CONCUSSION_CHANCE_PERCENT, "when you hit"),
            (skill_ids::CRIT1, "Critical hit 1", "crit1", sc::CRIT1_CHANCE_PERCENT, "when you land a critical hit"),
            (skill_ids::CRIT2, "Critical hit 2", "crit2", sc::CRIT2_CHANCE_PERCENT, "when you land a critical hit"),
        ] {
            let level = skills.get(skill).copied().unwrap_or(0);
            if level == 0 || !ds.conditions.iter().any(|c| c.id == cond) {
                continue;
            }
            let (magnitude, duration) = if skill == skill_ids::CONCUSSION {
                (sc::CONCUSSION_CONDITION_MAGNITUDE, sc::CONCUSSION_CONDITION_DURATION)
            } else {
                (sc::CRIT_CONDITION_MAGNITUDE, sc::CRIT_CONDITION_DURATION)
            };
            out.push(InflictedCondition {
                condition_id: cond.to_string(),
                on_enemy: true,
                when: when.to_string(),
                source: format!("{name} skill"),
                magnitude: magnitude as i32,
                duration: duration as u32,
                chance: (chance * f64::from(level)) as f32,
            });
        }
        out
    }

    /// Whether `slot` cannot be filled right now: the off hand while a two-handed weapon is in the main hand.
    pub fn slot_blocked(&self, ds: &Dataset, slot: &str) -> bool {
        slot == "shield"
            && self
                .payload
                .build
                .equipment
                .get("weapon")
                .and_then(|id| ds.items.iter().find(|i| i.id == *id))
                .is_some_and(|i| size_of(ds, i) == "large")
    }

    /// Puts `item` in `slot` (or empties it). A two-handed weapon clears the off hand, and the off hand cannot be filled while one is held.
    pub fn equip(&mut self, slot: &str, item: Option<&str>, ds: &Dataset) {
        if !SLOTS.contains(&slot) || (item.is_some() && self.slot_blocked(ds, slot)) {
            return;
        }
        self.notices.clear();
        let equipment = &mut self.payload.build.equipment;
        match item {
            Some(id) => {
                equipment.insert(slot.to_string(), id.to_string());
                if slot == "weapon" && ds.items.iter().find(|i| i.id == id).is_some_and(|i| size_of(ds, i) == "large") {
                    equipment.remove("shield");
                }
            }
            None => {
                equipment.remove(slot);
            }
        }
    }

    /// Whether `item` can go in `slot`: its category's slot, a standard or light weapon as the off hand, either ring slot for rings.
    pub fn slot_accepts(ds: &Dataset, slot: &str, item: &Item) -> bool {
        let Some(cat) = ds.categories.iter().find(|c| c.id == item.category) else { return false };
        let own = cat.inventory_slot.as_deref().unwrap_or("");
        match slot {
            "shield" => own == "shield" || (own == "weapon" && (cat.size == "light" || cat.size == "std")),
            "leftring" | "rightring" => own == "leftring" || own == "rightring",
            _ => own == slot,
        }
    }

    pub fn set_opponent(&mut self, id: Option<&str>) {
        self.notices.clear();
        self.payload.opponent_id = id.map(str::to_string);
    }

    pub fn set_horde(&mut self, enabled: bool, size: u32) {
        self.notices.clear();
        self.payload.horde_config.enabled = enabled;
        self.payload.horde_config.size = size.max(2);
    }

    /// Adds an active condition, or replaces its magnitude if it is already there.
    pub fn add_condition(&mut self, id: &str, magnitude: f64) {
        self.notices.clear();
        let list = &mut self.payload.build.active_conditions;
        match list.iter_mut().find(|c| c.condition_id == id) {
            Some(c) => c.magnitude = magnitude,
            None => list.push(ActiveCondition { condition_id: id.to_string(), magnitude }),
        }
    }

    pub fn remove_condition(&mut self, id: &str) {
        self.notices.clear();
        self.payload.build.active_conditions.retain(|c| c.condition_id != id);
    }

    fn to_build(&self) -> Build {
        let b = &self.payload.build;
        let slot = |name: &str| b.equipment.get(name).cloned();
        Build {
            level: b.level,
            level_up_choices: LevelUpChoices {
                health: f64::from(b.level_up_choices.health),
                attack_chance: f64::from(b.level_up_choices.attack_chance),
                attack_damage: f64::from(b.level_up_choices.attack_damage),
                block_chance: f64::from(b.level_up_choices.block_chance),
            },
            fortitude_levels: b.fortitude_levels.clone(),
            equipment: Equipment {
                weapon: slot("weapon"),
                shield: slot("shield"),
                head: slot("head"),
                body: slot("body"),
                hand: slot("hand"),
                feet: slot("feet"),
                neck: slot("neck"),
                leftring: slot("leftring"),
                rightring: slot("rightring"),
            },
            skill_levels: b.skill_levels.iter().map(|(k, &v)| (k.clone(), f64::from(v))).collect::<HashMap<_, _>>(),
            active_conditions: b
                .active_conditions
                .iter()
                .map(|c| ConditionEntry { condition: c.condition_id.clone(), magnitude: Some(c.magnitude), duration: 0.0, chance: 100.0 })
                .collect(),
        }
    }

    /// The player's resolved stats (no opponent needed), for the stats list and skill requirements.
    pub fn player_stats(&self, lib: &Library) -> PlayerStats {
        resolve_player_stats(&self.to_build(), &lib.items_by_id, &lib.conditions_by_id, None)
    }

    /// The fight against the chosen opponent; `None` without a (known, monster) opponent.
    pub fn results(&self, lib: &Library, ds: &Dataset) -> Option<CalcResults> {
        let id = self.payload.opponent_id.as_deref()?;
        let actor = ds.actors.iter().find(|a| a.id == id && a.kind() == ActorKind::Monster)?;
        let build = self.to_build();
        let horde = (self.payload.horde_config.enabled).then(|| Horde { size: f64::from(self.payload.horde_config.size) });
        let summary = compute_summary(lib, ds, &build, actor, horde.as_ref());
        let stats = resolve_player_stats(&build, &lib.items_by_id, &lib.conditions_by_id, None);
        // The engine counts whole turns (it rounds up) and adjusts them in horde mode. Its number is
        // hp_loss_per_kill / hp_loss_per_turn; when the opponent deals no damage, a plain fight decides.
        let turns_to_kill = if summary.hp_loss_per_kill.is_infinite() {
            f64::INFINITY
        } else if summary.hp_loss_per_turn > 0.0 {
            summary.hp_loss_per_kill / summary.hp_loss_per_turn
        } else {
            let monster = monster_from_actor(ds, actor);
            let target = resolve_monster_stats(&monster, &monster.active_conditions, &lib.conditions_by_id);
            let turns = get_turns_to_kill_target(&stats, &target);
            if turns >= 999.0 { f64::INFINITY } else { turns }
        };
        Some(CalcResults { summary, stats, turns_to_kill })
    }
}

/// A condition the build can inflict (on the enemy) or take on (itself) during a fight.
#[derive(Debug, Clone, PartialEq)]
pub struct InflictedCondition {
    pub condition_id: String,
    /// On the enemy; otherwise on the player.
    pub on_enemy: bool,
    pub when: String,
    /// The item or skill that does it.
    pub source: String,
    pub magnitude: i32,
    /// Rounds; 0 when none is set.
    pub duration: u32,
    /// Percent chance (0-100).
    pub chance: f32,
}

fn size_of<'a>(ds: &'a Dataset, item: &Item) -> &'a str {
    ds.categories.iter().find(|c| c.id == item.category).map_or("", |c| c.size.as_str())
}
