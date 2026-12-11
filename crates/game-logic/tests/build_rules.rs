//! The level rules for a build. Parity with the old site's reconcile steps:
//! `tests/vectors/reconcile.json`, from `docs/research/gen-reconcile-vectors.mjs`.

use dhayavar_game_logic::build_rules::*;
use dhayavar_game_logic::codec::{BuildSpec, LevelUpChoices};
use dhayavar_model::SkillGrant;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Vectors {
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    input: Input,
    expected: Expected,
}
#[derive(Deserialize)]
struct Input {
    level: u32,
    #[serde(rename = "levelUpChoices")]
    level_up_choices: Choices,
    #[serde(rename = "skillLevels")]
    skill_levels: BTreeMap<String, u32>,
    #[serde(rename = "fortitudeLevels")]
    fortitude_levels: Vec<u32>,
}
#[derive(Deserialize, PartialEq, Debug)]
struct Expected {
    #[serde(rename = "levelUpChoices")]
    level_up_choices: Choices,
    #[serde(rename = "skillLevels")]
    skill_levels: BTreeMap<String, u32>,
    #[serde(rename = "fortitudeLevels")]
    fortitude_levels: Vec<u32>,
}
#[derive(Deserialize, PartialEq, Debug, Clone)]
struct Choices {
    health: u32,
    #[serde(rename = "attackChance")]
    attack_chance: u32,
    #[serde(rename = "attackDamage")]
    attack_damage: u32,
    #[serde(rename = "blockChance")]
    block_chance: u32,
}

fn choices(c: &Choices) -> LevelUpChoices {
    LevelUpChoices { health: c.health, attack_chance: c.attack_chance, attack_damage: c.attack_damage, block_chance: c.block_chance }
}

fn build(level: u32, skills: &[(&str, u32)]) -> BuildSpec {
    BuildSpec { level, skill_levels: skills.iter().map(|(k, v)| (k.to_string(), *v)).collect(), ..BuildSpec::default() }
}

/// The game data's grants: (id, skill) pairs.
fn grants(g: &[(&str, &str)]) -> Vec<SkillGrant> {
    g.iter().map(|(id, skill)| SkillGrant { id: id.to_string(), skill: skill.to_string(), givers: vec![], places: vec![], choice: None }).collect()
}

/// A build that claims these grant ids.
fn claiming(mut b: BuildSpec, ids: &[&str]) -> BuildSpec {
    b.quest_skills = ids.iter().map(|s| s.to_string()).collect();
    b
}

#[test]
fn matches_the_old_reconcile_steps_when_no_quest_grants_skills() {
    let v: Vectors = serde_json::from_str(include_str!("vectors/reconcile.json")).unwrap();
    let (mut reset_choices, mut reset_skills, mut cut_fortitude) = (0, 0, 0);
    for (n, case) in v.cases.iter().enumerate() {
        let i = &case.input;
        // the old site gave every proficiency a free first level; now only a claimed quest reward does
        if i.skill_levels.keys().any(|k| is_proficiency(k)) {
            continue;
        }
        let mut b = BuildSpec {
            level: i.level,
            level_up_choices: choices(&i.level_up_choices),
            skill_levels: i.skill_levels.clone(),
            fortitude_levels: i.fortitude_levels.clone(),
            ..BuildSpec::default()
        };
        let resets = reconcile(&mut b, &[]);
        reset_choices += resets.contains(&Reset::LevelUpChoices) as u32;
        reset_skills += resets.contains(&Reset::Skills) as u32;
        cut_fortitude += resets.iter().any(|r| matches!(r, Reset::FortitudePoints { .. })) as u32;

        // the old code leaves a zero fortitude level in the map; a zero level is no level
        let mut want = case.expected.skill_levels.clone();
        want.retain(|_, l| *l > 0);
        assert_eq!(b.level_up_choices, choices(&case.expected.level_up_choices), "case {n} choices");
        assert_eq!(b.skill_levels, want, "case {n} skills");
        assert_eq!(b.fortitude_levels, case.expected.fortitude_levels, "case {n} fortitude");
    }
    // the vectors exercise every kind of reset
    assert!(reset_choices > 10 && reset_skills > 20 && cut_fortitude > 5, "{reset_choices} {reset_skills} {cut_fortitude}");
}

#[test]
fn skill_point_budget_follows_the_level() {
    let budget: Vec<u32> = [1, 3, 4, 7, 8, 12, 40].iter().map(|l| skill_point_budget(*l)).collect();
    assert_eq!(budget, vec![0, 0, 1, 1, 2, 3, 10]);
}

const DODGE_QUEST: &str = "fortune_dodge";

#[test]
fn a_claimed_quest_level_costs_no_point() {
    // level 8 pays 2 points; dodge 3 costs 2 when one level is a claimed quest reward
    let g = grants(&[(DODGE_QUEST, "dodge")]);
    let mut b = claiming(build(8, &[("dodge", 3)]), &[DODGE_QUEST]);
    assert!(reconcile(&mut b, &g).is_empty());
    assert_eq!(b.skill_levels["dodge"], 3);
    assert_eq!(skill_points_spent(&b, &g), 2);
}

#[test]
fn the_same_levels_without_the_claim_are_over_budget() {
    // the data has the reward, but the build did not claim it: nothing is assumed
    let g = grants(&[(DODGE_QUEST, "dodge")]);
    let mut b = build(8, &[("dodge", 3)]);
    assert_eq!(skill_points_spent(&b, &g), 3);
    assert_eq!(reconcile(&mut b, &g), vec![Reset::Skills]);
    assert!(b.skill_levels.is_empty());
}

#[test]
fn a_claim_the_data_does_not_know_frees_nothing() {
    let g = grants(&[(DODGE_QUEST, "dodge")]);
    let mut b = claiming(build(8, &[("dodge", 3)]), &["removed_phrase"]);
    assert_eq!(reconcile(&mut b, &g), vec![Reset::Skills]);
}

#[test]
fn a_claim_frees_a_level_of_its_own_skill_only() {
    let g = grants(&[(DODGE_QUEST, "dodge")]);
    // claimed for dodge, but the build puts its levels in weaponChance
    let mut b = claiming(build(8, &[("weaponChance", 3)]), &[DODGE_QUEST]);
    // the claim raises dodge to 1 (free) and weaponChance 3 still costs 3 > 2
    assert_eq!(reconcile(&mut b, &g), vec![Reset::Skills]);
    assert_eq!(b.skill_levels.len(), 1, "only the claimed level is kept: {:?}", b.skill_levels);
    assert_eq!(b.skill_levels["dodge"], 1);
}

#[test]
fn a_claim_raises_the_skill_to_at_least_that_level() {
    let g = grants(&[(DODGE_QUEST, "dodge")]);
    let mut b = claiming(build(1, &[]), &[DODGE_QUEST]);
    assert!(reconcile(&mut b, &g).is_empty(), "level 1 pays no points, and the claimed level is free");
    assert_eq!(b.skill_levels["dodge"], 1);
}

#[test]
fn a_skill_reset_keeps_the_claimed_levels() {
    let g = grants(&[("p1", "dodge"), ("p2", "dodge")]);
    let mut b = claiming(build(8, &[("dodge", 6), ("speed", 1)]), &["p1", "p2"]);
    // 4 + 1 points spent against 2 available
    assert_eq!(reconcile(&mut b, &g), vec![Reset::Skills]);
    assert_eq!(b.skill_levels.len(), 1);
    assert_eq!(b.skill_levels["dodge"], 2);
    assert_eq!(b.quest_skills.len(), 2);
}

#[test]
fn a_proficiency_exists_only_with_its_quest_reward_which_gives_the_first_level() {
    let dagger = "weaponProficiencyDagger";
    let g = grants(&[("falothen1_7_d2", dagger)]);
    // no reward claimed: the proficiency cannot be held
    let mut b = build(1, &[(dagger, 1), ("dodge", 0)]);
    assert_eq!(reconcile(&mut b, &g), vec![Reset::Proficiencies { removed: vec![dagger.to_string()] }]);
    assert!(!b.skill_levels.contains_key(dagger));
    // claimed: level 1 is free, a second level costs a point (none at level 1)
    let mut b = claiming(build(1, &[(dagger, 1)]), &["falothen1_7_d2"]);
    assert!(reconcile(&mut b, &g).is_empty());
    let mut b = claiming(build(1, &[(dagger, 2)]), &["falothen1_7_d2"]);
    assert_eq!(reconcile(&mut b, &g), vec![Reset::Skills]);
    // claiming alone lifts the skill to level 1
    let mut b = claiming(build(1, &[]), &["falothen1_7_d2"]);
    assert!(reconcile(&mut b, &g).is_empty());
    assert_eq!(b.skill_levels[dagger], 1);
    assert_eq!(skill_points_spent(&claiming(build(4, &[(dagger, 2)]), &["falothen1_7_d2"]), &g), 1);
}

#[test]
fn a_claimed_fortitude_point_still_needs_its_level() {
    let g = grants(&[("fortune_fort", "fortitude")]);
    // the first fortitude point needs level 5 (15 - 10); a level-3 build cannot hold it even for free
    let mut b = claiming(build(3, &[("fortitude", 1)]), &["fortune_fort"]);
    b.fortitude_levels = vec![3];
    assert_eq!(reconcile(&mut b, &g), vec![Reset::FortitudePoints { removed: 1 }]);
    assert!(b.fortitude_levels.is_empty());
    assert!(!b.skill_levels.contains_key("fortitude"));
}

#[test]
fn fortitude_levels_are_moved_into_range_and_the_skill_follows() {
    // points need levels 5, 20, 35: a level-30 build holds two of three
    let mut b = build(30, &[("fortitude", 3)]);
    b.fortitude_levels = vec![2, 25, 28];
    let resets = reconcile(&mut b, &[]);
    assert_eq!(b.fortitude_levels, vec![5, 25]);
    assert_eq!(b.skill_levels["fortitude"], 2);
    assert_eq!(resets, vec![Reset::FortitudePoints { removed: 1 }, Reset::FortitudeLevels]);
}

#[test]
fn level_up_choices_are_cleared_only_when_too_many_and_checked_when_too_few() {
    let mut b = build(5, &[]);
    b.level_up_choices = LevelUpChoices { health: 2, attack_chance: 2, attack_damage: 1, block_chance: 0 };
    assert_eq!(reconcile(&mut b, &[]), vec![Reset::LevelUpChoices]);
    assert_eq!(level_up_points_spent(&b), 0);
    assert!(!level_up_choices_complete(&b), "4 points left unspent: the engine would panic");
    b.level_up_choices.health = 4;
    assert!(reconcile(&mut b, &[]).is_empty());
    assert!(level_up_choices_complete(&b));
}
