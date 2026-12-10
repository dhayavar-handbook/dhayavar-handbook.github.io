use dhayavar_game_logic::combat::skill_data::skill_ids;
use dhayavar_game_logic::skill_meta::*;
use std::collections::{BTreeMap, BTreeSet};

fn ctx<'a>(level: u32, skills: &'a BTreeMap<String, u32>) -> SkillContext<'a> {
    SkillContext { level, skill_levels: skills, max_hp: None, block_chance: None }
}

#[test]
fn all_skills_are_the_codec_ids() {
    let ids: BTreeSet<&str> = all_skills().iter().map(|s| s.id).collect();
    let codec: BTreeSet<&str> = skill_ids::ALL.iter().copied().collect();
    assert_eq!(ids, codec);
    assert_eq!(all_skills().len(), codec.len(), "no duplicates");
}

#[test]
fn names_and_caps_match_the_old_table() {
    let m = |id| skill_meta(id).unwrap();
    assert_eq!((m("speed").name, m("speed").max_level), ("Combat Speed", Some(2)));
    assert_eq!(m("barkSkin").max_level, Some(5));
    assert_eq!((m("weaponProficiencyDagger").name, m("weaponProficiencyDagger").max_level), ("Dagger proficiency", Some(3)));
    assert_eq!(m("evasion").max_level, Some(4));
    assert_eq!(m("weaponDmg").max_level, None);
    assert_eq!(m("armorProficiencyHeavy").category, SkillCategory::ArmorProficiency);
    assert!(skill_meta("barter").is_none());
}

#[test]
fn cleave_needs_accuracy_and_hard_hit() {
    let mut s = BTreeMap::new();
    assert_eq!(unmet_requirement("cleave", 1, &ctx(10, &s)).as_deref(), Some("Requires Weapon Accuracy level 1"));
    s.insert("weaponChance".to_string(), 1);
    assert_eq!(unmet_requirement("cleave", 1, &ctx(10, &s)).as_deref(), Some("Requires Hard Hit level 1"));
    s.insert("weaponDmg".to_string(), 1);
    assert_eq!(unmet_requirement("cleave", 1, &ctx(10, &s)), None);
}

#[test]
fn specialization_needs_character_level_45() {
    let mut s = BTreeMap::new();
    s.insert("fightstyle2hand".to_string(), 2);
    assert_eq!(unmet_requirement("specialization2hand", 1, &ctx(44, &s)).as_deref(), Some("Requires character level 45"));
    assert_eq!(unmet_requirement("specialization2hand", 1, &ctx(45, &s)), None);
}

#[test]
fn bark_skin_block_chance_is_checked_only_when_known() {
    let s = BTreeMap::new();
    // Level 10 meets the level rule; block chance 15 is required for level 1.
    assert_eq!(unmet_requirement("barkSkin", 1, &ctx(10, &s)), None, "unknown stat counts as met");
    let c = SkillContext { level: 10, skill_levels: &s, max_hp: None, block_chance: Some(14.0) };
    assert_eq!(unmet_requirement("barkSkin", 1, &c).as_deref(), Some("Requires Block Chance of 15"));
    let c = SkillContext { block_chance: Some(15.0), ..c };
    assert_eq!(unmet_requirement("barkSkin", 1, &c), None);
}

#[test]
fn skills_without_requirements_and_fortitude_are_always_allowed() {
    let s = BTreeMap::new();
    assert_eq!(unmet_requirement("dodge", 7, &ctx(1, &s)), None);
    assert_eq!(unmet_requirement("fortitude", 3, &ctx(1, &s)), None);
}
