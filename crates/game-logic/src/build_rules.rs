//! Rules that keep a calculator build legal for its level: how many points
//! the level pays for, and what to reset when a build asks for more.
//!
//! Ported from the old site's `buildHelpers.js` reconcile steps, with one
//! change: the old rules knew only that the first level of a weapon or armor
//! proficiency is free. Newer game versions let conversations raise skills too
//! (`skillIncrease` rewards, [`SkillGrant`]), and those levels cost no skill
//! point. A level is free only if the build says so: its owner must have
//! claimed the interaction (`BuildSpec::quest_skills`), and the claim must name
//! a grant that exists in the game data. The data says what is possible, never
//! what a build did, so nothing above the points a level pays for is assumed.
//! A weapon or armor proficiency can only start from a quest
//! (`firstLevelRequiresQuest`): it is at level 0 until its quest reward is
//! claimed, which gives its first level.

use std::collections::BTreeMap;

use crate::codec::BuildSpec;
use dhayavar_model::SkillGrant;
use crate::combat::skill_data::skill_ids as id;

/// `Constants.FIRST_SKILL_POINT_IS_GIVEN_AT_LEVEL` and `NEW_SKILL_POINT_EVERY_N_LEVELS`.
const FIRST_SKILL_POINT_LEVEL: u32 = 4;
const NEW_SKILL_POINT_EVERY_N_LEVELS: u32 = 4;

/// Weapon and armor proficiencies: the game's `firstLevelRequiresQuest` skills.
/// Their first level can only come from a quest, so they stay at 0 until a reward is claimed.
const PROFICIENCIES: [&str; 11] = [
    id::WEAPON_PROF_DAGGER,
    id::WEAPON_PROF_1HSWORD,
    id::WEAPON_PROF_2HSWORD,
    id::WEAPON_PROF_AXE,
    id::WEAPON_PROF_BLUNT,
    id::WEAPON_PROF_POLE,
    id::WEAPON_PROF_UNARMED,
    id::ARMOR_PROF_SHIELD,
    id::ARMOR_PROF_LIGHT,
    id::ARMOR_PROF_HEAVY,
    id::ARMOR_PROF_UNARMORED,
];

/// What [`reconcile`] changed, for a notice to the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reset {
    /// More level-up points were spent than the level gives; all were cleared.
    LevelUpChoices,
    /// More skill points were spent than the level gives; every skill was cleared.
    Skills,
    /// Proficiencies without a claimed quest reward were removed: their first level can only come from a quest.
    Proficiencies { removed: Vec<String> },
    /// Fortitude points the level is too low for (and every later one) were removed.
    FortitudePoints { removed: u32 },
    /// Fortitude levels were moved to fit between their neighbours and the level.
    FortitudeLevels,
}

/// Level-up points a level gives: one per level above the first.
pub fn level_up_points(level: u32) -> u32 {
    level.saturating_sub(1)
}

pub fn level_up_points_spent(build: &BuildSpec) -> u32 {
    let c = &build.level_up_choices;
    c.health + c.attack_chance + c.attack_damage + c.block_chance
}

/// The combat engine needs the level-up choices to add up to exactly the
/// level's points (it panics otherwise). [`reconcile`] only clears choices
/// that are too many, so check this before computing.
pub fn level_up_choices_complete(build: &BuildSpec) -> bool {
    level_up_points_spent(build) == level_up_points(build.level)
}

/// Skill points a level gives: none below level 4, then one every 4 levels.
pub fn skill_point_budget(level: u32) -> u32 {
    if level < FIRST_SKILL_POINT_LEVEL {
        0
    } else {
        (level - FIRST_SKILL_POINT_LEVEL) / NEW_SKILL_POINT_EVERY_N_LEVELS + 1
    }
}

/// Claimed quest levels of each skill: the build's claims that name a grant
/// of the data, counted by the skill they raise. A claim the data does not
/// know counts for nothing.
pub fn claimed_levels(build: &BuildSpec, grants: &[SkillGrant]) -> BTreeMap<String, u32> {
    let mut claimed = BTreeMap::new();
    for g in grants.iter().filter(|g| build.quest_skills.contains(&g.id)) {
        *claimed.entry(g.skill.clone()).or_insert(0) += 1;
    }
    claimed
}

/// Whether `skill` is a weapon or armor proficiency, which only a quest can start.
pub fn is_proficiency(skill: &str) -> bool {
    PROFICIENCIES.contains(&skill)
}

/// Levels of a skill that cost no point: one per claimed interaction. Never more than the skill's level.
pub fn free_levels(skill: &str, level: u32, claimed: &BTreeMap<String, u32>) -> u32 {
    claimed.get(skill).copied().unwrap_or(0).min(level)
}

/// Skill points the build's skills cost: all their levels but the free ones.
pub fn skill_points_spent(build: &BuildSpec, grants: &[SkillGrant]) -> u32 {
    let claimed = claimed_levels(build, grants);
    build.skill_levels.iter().map(|(skill, &level)| level - free_levels(skill, level, &claimed)).sum()
}

/// The lowest level at which the `n`th (1-based) fortitude point can be taken.
pub fn fortitude_min_level(n: u32) -> u32 {
    (15 * n).saturating_sub(10).max(1)
}

/// Makes the build fit its level, in the old decoder's order, and says what
/// it had to reset. `grants` is `Dataset::skill_grants`.
pub fn reconcile(build: &mut BuildSpec, grants: &[SkillGrant]) -> Vec<Reset> {
    let mut resets = Vec::new();
    let level = build.level;

    // Too many level-up points: start over (no partial scaling).
    if level_up_points_spent(build) > level_up_points(level) {
        let c = &mut build.level_up_choices;
        (c.health, c.attack_chance, c.attack_damage, c.block_chance) = (0, 0, 0, 0);
        resets.push(Reset::LevelUpChoices);
    }

    // A claimed quest level is a level: the skill is at least that high.
    let claimed = claimed_levels(build, grants);
    for (skill, &n) in &claimed {
        let at = build.skill_levels.entry(skill.clone()).or_insert(0);
        *at = (*at).max(n);
    }

    // A proficiency only starts from a quest: without a claimed reward it cannot be held.
    let unlearned: Vec<String> = build.skill_levels.keys().filter(|k| is_proficiency(k) && !claimed.contains_key(k.as_str())).cloned().collect();
    if !unlearned.is_empty() {
        for k in &unlearned {
            build.skill_levels.remove(k);
        }
        resets.push(Reset::Proficiencies { removed: unlearned });
    }

    // Too many skill points: start over, keeping only the claimed levels.
    if skill_points_spent(build, grants) > skill_point_budget(level) {
        build.skill_levels = claimed;
        resets.push(Reset::Skills);
    }

    // Fortitude: one entry per point, each taken at a level the point allows.
    let count = build.skill_levels.get(id::FORTITUDE).copied().unwrap_or(0) as usize;
    let old = std::mem::take(&mut build.fortitude_levels);
    let mut kept: Vec<u32> = Vec::new();
    let mut moved = false;
    let mut prev = 0;
    for i in 0..count {
        let min = fortitude_min_level(i as u32 + 1);
        if min > level {
            break;
        }
        let existing = old.get(i).copied();
        let at = min.max(prev).max(existing.unwrap_or(min)).min(level);
        moved |= existing.is_some_and(|e| e != at);
        kept.push(at);
        prev = at;
    }
    if kept.len() < count {
        resets.push(Reset::FortitudePoints { removed: (count - kept.len()) as u32 });
    }
    if moved {
        resets.push(Reset::FortitudeLevels);
    }
    // The skill's level is the number of points that survived.
    if kept.is_empty() {
        build.skill_levels.remove(id::FORTITUDE);
    } else {
        build.skill_levels.insert(id::FORTITUDE.to_string(), kept.len() as u32);
    }
    build.fortitude_levels = kept;
    resets
}
