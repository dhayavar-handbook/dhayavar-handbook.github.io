//! The calculator's skill list: names, caps and the level-up requirements,
//! ported from the old site's `SKILL_META` and `LEVELUP_REQUIREMENTS`
//! (themselves from the game's `SkillCollection.java`).
//!
//! Fortitude has no requirement entry here: its points are gated by
//! `build_rules::fortitude_min_level`. Weapon and armor proficiencies have no
//! level-up requirement besides the quest-gated first level (`build_rules`).

use std::collections::BTreeMap;

use crate::combat::skill_data::skill_ids as id;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillCategory {
    General,
    WeaponProficiency,
    ArmorProficiency,
    Fightstyle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub category: SkillCategory,
    pub max_level: Option<u32>,
}

const fn m(id: &'static str, name: &'static str, category: SkillCategory, max_level: Option<u32>) -> SkillMeta {
    SkillMeta { id, name, category, max_level }
}

use SkillCategory::{ArmorProficiency as A, Fightstyle as F, General as G, WeaponProficiency as W};

static SKILLS: [SkillMeta; 33] = [
    m(id::WEAPON_CHANCE, "Weapon Accuracy", G, None),
    m(id::WEAPON_DMG, "Hard Hit", G, None),
    m(id::DODGE, "Dodge", G, None),
    m(id::BARK_SKIN, "Bark Skin", G, Some(5)),
    m(id::MORE_CRITICALS, "More Criticals", G, None),
    m(id::BETTER_CRITICALS, "Better Criticals", G, None),
    m(id::SPEED, "Combat Speed", G, Some(2)),
    m(id::FORTITUDE, "Increased Fortitude", G, None),
    m(id::EATER, "Corpse Eater", G, None),
    m(id::CLEAVE, "Cleave", G, None),
    m(id::WEAPON_PROF_DAGGER, "Dagger proficiency", W, Some(3)),
    m(id::WEAPON_PROF_1HSWORD, "One-handed sword proficiency", W, Some(3)),
    m(id::WEAPON_PROF_2HSWORD, "Two-handed sword proficiency", W, Some(3)),
    m(id::WEAPON_PROF_AXE, "Axe proficiency", W, Some(3)),
    m(id::WEAPON_PROF_BLUNT, "Blunt weapon proficiency", W, Some(3)),
    m(id::WEAPON_PROF_POLE, "Pole weapon proficiency", W, Some(3)),
    m(id::WEAPON_PROF_UNARMED, "Unarmed fighting", W, Some(3)),
    m(id::ARMOR_PROF_SHIELD, "Shield proficiency", A, Some(2)),
    m(id::ARMOR_PROF_LIGHT, "Light armor proficiency", A, Some(3)),
    m(id::ARMOR_PROF_HEAVY, "Heavy armor proficiency", A, Some(4)),
    m(id::ARMOR_PROF_UNARMORED, "Unarmored fighting", A, Some(3)),
    m(id::FIGHTSTYLE_UNARMED_UNARMORED, "Fighting style: Way of the monk", F, Some(3)),
    m(id::FIGHTSTYLE_2HAND, "Fighting style: Two-handed weapon", F, Some(2)),
    m(id::FIGHTSTYLE_WEAPON_SHIELD, "Fighting style: Weapon and shield", F, Some(2)),
    m(id::FIGHTSTYLE_DUAL_WIELD, "Fighting style: Dual wield", F, Some(2)),
    m(id::SPECIALIZATION_2HAND, "Specialization: Two-handed weapon", F, Some(1)),
    m(id::SPECIALIZATION_WEAPON_SHIELD, "Specialization: Weapon and shield", F, Some(1)),
    m(id::SPECIALIZATION_DUAL_WIELD, "Specialization: Dual wield", F, Some(1)),
    m(id::CRIT1, "Critical hit I", G, Some(1)),
    m(id::CRIT2, "Critical hit II", G, Some(1)),
    m(id::TAUNT, "Taunt", G, Some(1)),
    m(id::CONCUSSION, "Concussion", G, Some(1)),
    m(id::EVASION, "Evasion", G, Some(4)),
];

/// Every calculator skill, in the old site's order.
pub fn all_skills() -> &'static [SkillMeta] {
    &SKILLS
}

pub fn skill_meta(skill: &str) -> Option<&'static SkillMeta> {
    SKILLS.iter().find(|s| s.id == skill)
}

#[derive(Clone, Copy)]
enum Need {
    CharacterLevel,
    Skill(&'static str),
    MaxHp,
    BlockChance,
}

/// One rule: the requested level times `every`, plus `initial`.
struct Req {
    need: Need,
    every: u32,
    initial: u32,
}

const fn r(need: Need, every: u32, initial: u32) -> Req {
    Req { need, every, initial }
}

fn requirements(skill: &str) -> &'static [Req] {
    use Need::*;
    static BARK_SKIN: [Req; 2] = [r(CharacterLevel, 10, 0), r(BlockChance, 15, 0)];
    static BETTER_CRIT: [Req; 1] = [r(Skill(id::MORE_CRITICALS), 1, 0)];
    static SPEED: [Req; 1] = [r(CharacterLevel, 15, 0)];
    static EATER: [Req; 1] = [r(MaxHp, 20, 20)];
    static CLEAVE: [Req; 2] = [r(Skill(id::WEAPON_CHANCE), 1, 0), r(Skill(id::WEAPON_DMG), 1, 0)];
    static STYLE: [Req; 1] = [r(CharacterLevel, 15, 0)];
    static SPEC_DUAL: [Req; 2] = [r(CharacterLevel, 45, 0), r(Skill(id::FIGHTSTYLE_DUAL_WIELD), 2, 0)];
    static SPEC_2H: [Req; 2] = [r(CharacterLevel, 45, 0), r(Skill(id::FIGHTSTYLE_2HAND), 2, 0)];
    static SPEC_WS: [Req; 2] = [r(CharacterLevel, 45, 0), r(Skill(id::FIGHTSTYLE_WEAPON_SHIELD), 2, 0)];
    static CRIT1: [Req; 2] = [r(Skill(id::MORE_CRITICALS), 2, 0), r(Skill(id::BETTER_CRITICALS), 2, 0)];
    static CRIT2: [Req; 3] = [r(Skill(id::MORE_CRITICALS), 4, 0), r(Skill(id::BETTER_CRITICALS), 4, 0), r(Skill(id::CRIT1), 1, 0)];
    static TAUNT: [Req; 2] = [r(Skill(id::EVASION), 2, 0), r(Skill(id::DODGE), 4, 0)];
    static CONCUSSION: [Req; 3] = [r(Skill(id::SPEED), 2, 0), r(Skill(id::WEAPON_CHANCE), 3, 0), r(Skill(id::WEAPON_DMG), 5, 0)];
    match skill {
        id::BARK_SKIN => &BARK_SKIN,
        id::BETTER_CRITICALS => &BETTER_CRIT,
        id::SPEED => &SPEED,
        id::EATER => &EATER,
        id::CLEAVE => &CLEAVE,
        id::FIGHTSTYLE_DUAL_WIELD | id::FIGHTSTYLE_2HAND | id::FIGHTSTYLE_WEAPON_SHIELD | id::FIGHTSTYLE_UNARMED_UNARMORED => &STYLE,
        id::SPECIALIZATION_DUAL_WIELD => &SPEC_DUAL,
        id::SPECIALIZATION_2HAND => &SPEC_2H,
        id::SPECIALIZATION_WEAPON_SHIELD => &SPEC_WS,
        id::CRIT1 => &CRIT1,
        id::CRIT2 => &CRIT2,
        id::TAUNT => &TAUNT,
        id::CONCUSSION => &CONCUSSION,
        _ => &[],
    }
}

/// What a level-up check reads. A stat that is `None` (not known yet) counts as met.
pub struct SkillContext<'a> {
    pub level: u32,
    pub skill_levels: &'a BTreeMap<String, u32>,
    pub max_hp: Option<f64>,
    pub block_chance: Option<f64>,
}

/// Why `skill` cannot be raised to `requested`, in the old site's words; `None` when it can.
pub fn unmet_requirement(skill: &str, requested: u32, ctx: &SkillContext) -> Option<String> {
    for req in requirements(skill) {
        let need = requested * req.every + req.initial;
        match req.need {
            Need::CharacterLevel if ctx.level < need => return Some(format!("Requires character level {need}")),
            Need::Skill(other) if ctx.skill_levels.get(other).copied().unwrap_or(0) < need => {
                let name = skill_meta(other).map_or(other, |s| s.name);
                return Some(format!("Requires {name} level {need}"));
            }
            Need::MaxHp if ctx.max_hp.is_some_and(|v| v < f64::from(need)) => return Some(format!("Requires Max HP of {need}")),
            Need::BlockChance if ctx.block_chance.is_some_and(|v| v < f64::from(need)) => return Some(format!("Requires Block Chance of {need}")),
            _ => {}
        }
    }
    None
}
