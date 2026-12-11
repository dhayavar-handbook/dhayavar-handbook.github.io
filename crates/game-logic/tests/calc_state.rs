//! The calculator's state rules (design: docs/superpowers/specs/2026-12-10-calculator-build-tab-design.md).

use dhayavar_game_logic::build_rules::Reset;
use dhayavar_game_logic::calc_state::*;
use dhayavar_game_logic::codec::{encode_build, encode_query, Payload, RefKind};
use dhayavar_game_logic::combat::adapter::Library;
use dhayavar_model::*;

fn actor(id: &str, name: &str, hp: u32, attack_chance: u32, block: u32) -> Actor {
    Actor {
        id: id.into(), name: name.into(), icon: None, max_hp: hp, max_ap: 0, attack_chance, attack_cost: 5, damage_min: 1, damage_max: 2,
        block_chance: block, damage_resistance: 0, critical_chance: 0, critical_multiplier: 0.0, move_cost: 10, exp: 1, unique: false,
        faction: String::new(), monster_class: String::new(), effects: ActorEffects::default(), droplist: None, shop: vec![], locations: vec![],
        quests: vec![], can_turn_hostile: vec![], friendly: false,
    }
}

fn gear(id: &str, category: &str, dmg: (i32, i32)) -> Item {
    // A weapon sets the attack cost (it is not added to the base), so give weapons a real one.
    let cost = if dmg.1 > 0 { 5 } else { 0 };
    let equip = Effect { stats: StatChanges { damage_min: dmg.0, damage_max: dmg.1, attack_cost: cost, ..Default::default() }, ..Default::default() };
    Item {
        id: id.into(), name: id.into(), icon: None, description: String::new(), category: category.into(), base_price: 0, is_weapon: dmg.1 > 0,
        display_type: String::new(), has_manual_price: false, effects: EffectSet { equip: Some(equip), ..Default::default() },
        dropped_by: vec![], sold_by: vec![], given_by_quests: vec![],
    }
}

fn category(id: &str, slot: &str, size: &str) -> ItemCategory {
    ItemCategory { id: id.into(), name: id.into(), inventory_slot: Some(slot.into()), size: size.into(), action_type: String::new() }
}

fn dataset() -> Dataset {
    let mut ds = Dataset::default();
    ds.categories = vec![category("sword", "weapon", "std"), category("greatsword", "weapon", "large"), category("buckler", "shield", "std"), category("ring", "leftring", "none")];
    ds.items = vec![gear("sword_a", "sword", (2, 4)), gear("sword_b", "sword", (8, 10)), gear("great", "greatsword", (10, 14)), gear("buckler", "buckler", (0, 0)), gear("ring_a", "ring", (0, 0))];
    let mut wall = actor("wall", "Wall", 500, 50, 0);
    wall.damage_resistance = 50; // swallows the unarmed 1 damage
    ds.actors = vec![actor("unzel", "Unzel", 0, 0, 0), actor("rat", "Rat", 20, 50, 0), wall];
    ds.skill_grants = vec![SkillGrant { id: "g1".into(), skill: "dodge".into(), givers: vec![ActorIdx(0)], places: vec![], choice: None }, SkillGrant { id: "g2".into(), skill: "dodge".into(), givers: vec![], places: vec![], choice: None }];
    ds
}

fn stats() -> SkillStats {
    SkillStats { max_hp: None, block_chance: None }
}

fn state_at(level: u32, ds: &Dataset) -> CalcState {
    let mut s = CalcState::new();
    s.set_level(level, ds);
    s
}

#[test]
fn new_state_has_level_one_and_no_results_without_opponent() {
    let ds = dataset();
    let s = CalcState::new();
    assert_eq!(s.payload.build.level, 1);
    assert!(s.results(&Library::from_dataset(&ds), &ds).is_none());
}

#[test]
fn under_spent_build_still_has_results() {
    let ds = dataset();
    let mut s = state_at(5, &ds);
    s.set_level_up_choice(LevelUpStat::Health, 1);
    s.set_opponent(Some("rat"));
    assert_eq!(s.level_up_points_left(), 3);
    let r = s.results(&Library::from_dataset(&ds), &ds).expect("results with points unspent");
    assert_eq!(r.stats.max_hp, 30.0);
}

#[test]
fn level_up_choice_over_the_level_is_refused() {
    let ds = dataset();
    let mut s = state_at(3, &ds);
    s.set_level_up_choice(LevelUpStat::Health, 2);
    s.set_level_up_choice(LevelUpStat::AttackChance, 1); // 3 > level-1
    assert_eq!(s.payload.build.level_up_choices.attack_chance, 0);
    assert_eq!(s.level_up_points_left(), 0);
}

#[test]
fn skill_level_needs_a_point() {
    let ds = dataset();
    let mut s = state_at(4, &ds);
    assert_eq!(s.skill_points_left(&ds), 1);
    s.set_skill_level("dodge", 1, &ds, &stats()).unwrap();
    assert_eq!(s.skill_points_left(&ds), 0);
    let before = s.payload.clone();
    assert!(s.set_skill_level("dodge", 2, &ds, &stats()).is_err());
    assert_eq!(s.payload, before);
}

#[test]
fn skill_level_over_the_cap_or_unmet_is_refused() {
    let ds = dataset();
    let mut s = state_at(30, &ds);
    assert!(s.set_skill_level("cleave", 1, &ds, &stats()).unwrap_err().contains("Requires Weapon Accuracy level 1"));
    assert!(s.set_skill_level("evasion", 5, &ds, &stats()).is_err(), "cap is 4");
    assert!(s.set_skill_level("barter", 1, &ds, &stats()).is_err(), "not a calculator skill");
}

#[test]
fn ticked_grant_frees_a_level_and_lifts_the_skill() {
    let ds = dataset();
    let mut s = state_at(1, &ds);
    assert_eq!(s.skill_points_left(&ds), 0);
    s.set_grant("g1", true, &ds).unwrap();
    assert_eq!(s.payload.build.skill_levels.get("dodge"), Some(&1));
    assert_eq!(s.skill_points_left(&ds), 0);
    let choices = s.grants_for("dodge", &ds);
    assert_eq!(choices.len(), 2);
    assert_eq!((choices[0].id.as_str(), choices[0].giver_names.clone(), choices[0].ticked), ("g1", vec!["Unzel".to_string()], true));
    assert!(!choices[1].ticked && choices[1].giver_names.is_empty());
}

#[test]
fn unticking_a_grant_lowers_the_skill_only_when_unpaid() {
    let ds = dataset();
    // Level 1 has no points: the level only the grant paid for goes away.
    let mut s = state_at(1, &ds);
    s.set_grant("g1", true, &ds).unwrap();
    s.set_grant("g1", false, &ds).unwrap();
    assert_eq!(s.payload.build.skill_levels.get("dodge"), None);
    // Level 8 has two points: dodge 1 stays after unticking (a point pays for it).
    let mut s = state_at(8, &ds);
    s.set_grant("g1", true, &ds).unwrap();
    s.set_grant("g1", false, &ds).unwrap();
    assert_eq!(s.payload.build.skill_levels.get("dodge"), Some(&1));
    // Level 4 has one point: dodge 2 = one grant + one point; unticking drops it to 1.
    let mut s = state_at(4, &ds);
    s.set_grant("g1", true, &ds).unwrap();
    s.set_skill_level("dodge", 2, &ds, &stats()).unwrap();
    s.set_grant("g1", false, &ds).unwrap();
    assert_eq!(s.payload.build.skill_levels.get("dodge"), Some(&1));
}

#[test]
fn unknown_grant_id_is_refused_and_changes_nothing() {
    let ds = dataset();
    let mut s = state_at(1, &ds);
    let before = s.payload.clone();
    assert!(s.set_grant("nope", true, &ds).is_err());
    assert_eq!(s.payload, before);
}

#[test]
fn fortitude_grant_needs_the_character_level() {
    let mut ds = dataset();
    ds.skill_grants.push(SkillGrant { id: "gf".into(), skill: "fortitude".into(), givers: vec![], places: vec![], choice: None });
    let mut s = state_at(4, &ds);
    assert!(s.set_grant("gf", true, &ds).is_err(), "the first fortitude point needs level 5");
    s.set_level(5, &ds);
    s.set_grant("gf", true, &ds).unwrap();
    assert_eq!(s.payload.build.fortitude_levels, vec![5]);
}

#[test]
fn lowering_the_level_reconciles_and_notices() {
    let ds = dataset();
    let mut s = state_at(5, &ds);
    s.set_skill_level("fortitude", 1, &ds, &stats()).unwrap();
    assert_eq!(s.payload.build.fortitude_levels, vec![5]);
    s.set_level(4, &ds);
    assert!(s.payload.build.fortitude_levels.is_empty());
    assert!(s.notices.contains(&Notice::Reset(Reset::FortitudePoints { removed: 1 })));
}

#[test]
fn level_is_clamped() {
    let ds = dataset();
    assert_eq!(state_at(0, &ds).payload.build.level, 1);
    assert_eq!(state_at(100_000, &ds).payload.build.level, MAX_LEVEL);
}

#[test]
fn equipment_rules() {
    let ds = dataset();
    let item = |id: &str| ds.items.iter().find(|i| i.id == id).unwrap();
    assert!(CalcState::slot_accepts(&ds, "weapon", item("sword_a")));
    assert!(!CalcState::slot_accepts(&ds, "weapon", item("buckler")));
    assert!(CalcState::slot_accepts(&ds, "shield", item("buckler")));
    assert!(CalcState::slot_accepts(&ds, "shield", item("sword_a")), "a standard weapon can be the off hand");
    assert!(!CalcState::slot_accepts(&ds, "shield", item("great")), "a two-hander cannot");
    assert!(CalcState::slot_accepts(&ds, "leftring", item("ring_a")) && CalcState::slot_accepts(&ds, "rightring", item("ring_a")));
    let mut s = CalcState::new();
    s.equip("shield", Some("buckler"), &ds);
    s.equip("weapon", Some("great"), &ds);
    assert!(s.payload.build.equipment.get("shield").is_none(), "a two-handed weapon clears the shield");
    assert!(s.slot_blocked(&ds, "shield"), "the off hand is blocked by a two-hander");
    s.equip("shield", Some("buckler"), &ds);
    assert!(s.payload.build.equipment.get("shield").is_none(), "nothing can be put in a blocked off hand");
    s.equip("weapon", None, &ds);
    assert!(s.payload.build.equipment.get("weapon").is_none());
    assert!(!s.slot_blocked(&ds, "shield"));
    s.equip("shield", Some("buckler"), &ds);
    assert!(s.payload.build.equipment.get("shield").is_some());
}

#[test]
fn changing_the_weapon_changes_the_damage() {
    let ds = dataset();
    let lib = Library::from_dataset(&ds);
    let mut s = CalcState::new();
    s.set_opponent(Some("rat"));
    s.equip("weapon", Some("sword_a"), &ds);
    let a = s.results(&lib, &ds).unwrap().summary.damage_per_turn;
    s.equip("weapon", Some("sword_b"), &ds);
    let b = s.results(&lib, &ds).unwrap().summary.damage_per_turn;
    assert!(b > a, "{a} {b}");
}

#[test]
fn horde_size_is_clamped_to_two() {
    let mut s = CalcState::new();
    s.set_horde(true, 1);
    assert_eq!((s.payload.horde_config.enabled, s.payload.horde_config.size), (true, 2));
    s.set_horde(true, 0);
    assert_eq!(s.payload.horde_config.size, 2);
    s.set_horde(true, 5);
    assert_eq!(s.payload.horde_config.size, 5);
}

#[test]
fn opponent_that_cannot_be_killed_has_infinite_turns() {
    let ds = dataset();
    let mut s = CalcState::new();
    s.set_opponent(Some("wall"));
    let r = s.results(&Library::from_dataset(&ds), &ds).unwrap();
    assert_eq!(r.summary.damage_per_turn, 0.0);
    assert_eq!(r.turns_to_kill, f64::INFINITY);
}

#[test]
fn turns_to_kill_matches_loss_per_kill_over_loss_per_turn() {
    let ds = dataset();
    let mut s = CalcState::new();
    s.set_opponent(Some("rat"));
    s.equip("weapon", Some("sword_a"), &ds);
    let r = s.results(&Library::from_dataset(&ds), &ds).unwrap();
    assert!(r.summary.hp_loss_per_turn > 0.0);
    let by_loss = r.summary.hp_loss_per_kill / r.summary.hp_loss_per_turn;
    assert!((r.turns_to_kill - by_loss).abs() < 1e-9, "{} vs {}", r.turns_to_kill, by_loss);
}

#[test]
fn unknown_opponent_gives_no_results() {
    let ds = dataset();
    let mut s = CalcState::new();
    s.set_opponent(Some("unzel")); // an NPC is not an opponent
    assert!(s.results(&Library::from_dataset(&ds), &ds).is_none());
    s.set_opponent(Some("ghost"));
    assert!(s.results(&Library::from_dataset(&ds), &ds).is_none());
}

#[test]
fn conditions_add_replace_and_remove() {
    let mut s = CalcState::new();
    s.add_condition("rage", 2.0);
    s.add_condition("rage", 3.0);
    assert_eq!(s.payload.build.active_conditions.len(), 1);
    assert_eq!(s.payload.build.active_conditions[0].magnitude, 3.0);
    s.remove_condition("rage");
    assert!(s.payload.build.active_conditions.is_empty());
}

#[test]
fn from_query_with_garbage_gives_new_state_and_a_notice() {
    let ds = dataset();
    let s = CalcState::from_query("?b=!!!!", &ds);
    assert_eq!(s.payload, Payload::default());
    assert!(matches!(s.notices.as_slice(), [Notice::BadLink(_)]));
    let s = CalcState::from_query("", &ds);
    assert!(s.notices.is_empty(), "no link at all is not an error");
    let s = CalcState::from_query("?x=1", &ds);
    assert!(s.notices.is_empty());
}

#[test]
fn from_query_drops_unknown_opponent_item_and_condition_with_notices() {
    let ds = dataset();
    let mut p = Payload::default();
    p.opponent_id = Some("gone_monster".into());
    p.build.equipment.insert("weapon".into(), "gone_sword".into());
    p.build.equipment.insert("shield".into(), "buckler".into());
    p.build.active_conditions.push(dhayavar_game_logic::codec::ActiveCondition { condition_id: "gone_condition".into(), magnitude: 1.0 });
    let s = CalcState::from_query(&format!("?b={}", encode_build(&p)), &ds);
    assert_eq!(s.payload.opponent_id, None);
    assert!(s.payload.build.equipment.get("weapon").is_none());
    assert_eq!(s.payload.build.equipment.get("shield").map(String::as_str), Some("buckler"));
    let kinds: Vec<RefKind> = s.notices.iter().filter_map(|n| if let Notice::Dropped(d) = n { Some(d.kind) } else { None }).collect();
    assert_eq!(kinds.len(), 3, "{:?}", s.notices);
}

#[test]
fn from_query_reconciles_an_overspent_build() {
    let ds = dataset();
    let mut p = Payload::default();
    p.build.level = 2;
    p.build.level_up_choices.health = 5;
    let s = CalcState::from_query(&encode_query(&p), &ds);
    assert_eq!(s.payload.build.level_up_choices.health, 0);
    assert!(s.notices.contains(&Notice::Reset(Reset::LevelUpChoices)));
}

#[test]
fn to_query_round_trips_through_from_query() {
    let ds = dataset();
    let mut s = state_at(8, &ds);
    s.set_opponent(Some("rat"));
    s.equip("weapon", Some("sword_a"), &ds);
    s.set_level_up_choice(LevelUpStat::Health, 3);
    s.set_grant("g1", true, &ds).unwrap();
    s.set_horde(true, 4);
    let back = CalcState::from_query(&s.to_query(), &ds);
    assert!(back.notices.is_empty(), "{:?}", back.notices);
    assert_eq!(back.payload, s.payload);
}

#[test]
fn fortitude_point_levels_are_clamped_to_what_they_allow() {
    let ds = dataset();
    let mut s = state_at(40, &ds);
    s.set_skill_level("fortitude", 2, &ds, &SkillStats { max_hp: None, block_chance: None }).unwrap();
    assert_eq!(s.payload.build.fortitude_levels, vec![5, 20]);
    s.set_fortitude_point_level(0, 12, &ds);
    assert_eq!(s.payload.build.fortitude_levels, vec![12, 20]);
    s.set_fortitude_point_level(0, 2, &ds);
    assert_eq!(s.payload.build.fortitude_levels[0], 5, "the first point needs level 5");
    s.set_fortitude_point_level(1, 99, &ds);
    assert_eq!(s.payload.build.fortitude_levels[1], 40, "never above the character level");
    s.set_fortitude_point_level(0, 30, &ds);
    assert_eq!(s.payload.build.fortitude_levels, vec![30, 40]);
    s.set_fortitude_point_level(5, 10, &ds); // no such point: nothing happens
    assert_eq!(s.payload.build.fortitude_levels.len(), 2);
}

mod import {
    use super::*;
    use dhayavar_game_logic::codec::CodecError;

    fn old_links() -> Vec<String> {
        let v: serde_json::Value = serde_json::from_str(include_str!("vectors/old_links.json")).unwrap();
        v["links"].as_array().unwrap().iter().map(|l| l["link"].as_str().unwrap().to_string()).collect()
    }

    /// The ids the old-link vectors treat as known (`known` in old_links.json).
    fn old_dataset() -> Dataset {
        let mut ds = dataset();
        ds.items = ["sword_a", "shield_a", "helm_a", "amulet_a"].iter().map(|id| gear(id, "sword", (1, 2))).collect();
        ds.actors = vec![actor("wolf", "Wolf", 30, 50, 0)];
        ds.conditions = vec![Condition {
            id: "blessing".into(), name: "Blessing".into(), icon: None, description: String::new(), category: String::new(), stackable: true, positive: true,
            effect: Effect::default(), round_effect: Effect::default(), full_round_effect: Effect::default(), applied_by: vec![], cured_by: vec![],
        }];
        ds.skill_grants.clear();
        ds
    }

    #[test]
    fn import_of_old_site_link_loads_build() {
        let ds = old_dataset();
        let links = old_links();
        let mut s = CalcState::new();
        s.import(&links[1], &ds).unwrap();
        assert_eq!(s.payload.build.level, 20);
        assert_eq!(s.payload.opponent_id.as_deref(), Some("wolf"));
        assert_eq!(s.payload.build.equipment["shield"], "shield_a");
        assert!(!s.notices.iter().any(|n| matches!(n, Notice::Dropped(_))), "{:?}", s.notices);
        // The same build from a bare code and from a whole address.
        let code = links[1].trim_start_matches("?b=");
        let mut bare = CalcState::new();
        bare.import(code, &ds).unwrap();
        let mut url = CalcState::new();
        url.import(&format!("https://example.test/calculator/{}", links[1]), &ds).unwrap();
        assert_eq!(bare.payload, s.payload);
        assert_eq!(url.payload, s.payload);
    }

    #[test]
    fn import_with_removed_ids_lists_them() {
        let ds = old_dataset();
        let mut s = CalcState::new();
        s.import(&old_links()[2], &ds).unwrap();
        let ids: Vec<&str> = s.notices.iter().filter_map(|n| if let Notice::Dropped(d) = n { Some(d.id.as_str()) } else { None }).collect();
        assert!(ids.contains(&"removed_armor") && ids.contains(&"removed_monster") && ids.contains(&"removed_condition"), "{ids:?}");
    }

    #[test]
    fn import_error_leaves_state_unchanged() {
        let ds = old_dataset();
        let mut s = state_at(5, &ds);
        s.set_opponent(Some("wolf"));
        let before = s.clone();
        assert_eq!(s.import("!!!", &ds), Err(CodecError::NotBase64));
        assert_eq!(s.import("   ", &ds), Err(CodecError::Empty));
        assert_eq!(s, before);
    }
}

mod hostile_links {
    use super::*;
    use dhayavar_game_logic::codec::{BuildSpec, LevelUpChoices};

    fn link(p: &Payload) -> String {
        encode_build(p)
    }

    #[test]
    fn a_share_link_with_other_query_parameters_still_opens() {
        let ds = dataset();
        let mut p = Payload::default();
        p.build.level = 9;
        let code = link(&p);
        // The router hands the page its query without the leading `?`.
        for search in [format!("b={code}"), format!("b={code}&fbclid=abc"), format!("utm_source=x&b={code}"), format!("?b={code}&fbclid=abc")] {
            let s = CalcState::from_query(&search, &ds);
            assert!(s.notices.is_empty(), "{search}: {:?}", s.notices);
            assert_eq!(s.payload.build.level, 9, "{search}");
        }
    }

    #[test]
    fn absurd_numbers_in_a_link_are_clamped_not_a_crash() {
        let ds = dataset();
        let mut p = Payload::default();
        p.opponent_id = Some("rat".into());
        p.build = BuildSpec {
            level: u32::MAX,
            level_up_choices: LevelUpChoices { health: u32::MAX, attack_chance: 2, attack_damage: u32::MAX, block_chance: u32::MAX },
            ..BuildSpec::default()
        };
        p.build.skill_levels.insert("fortitude".into(), u32::MAX);
        p.build.skill_levels.insert("dodge".into(), u32::MAX);
        p.build.fortitude_levels = vec![u32::MAX; 3];
        let lib = Library::from_dataset(&ds);
        for text in [format!("b={}", link(&p)), format!("?b={}", link(&p))] {
            let s = CalcState::from_query(&text, &ds);
            assert!(s.payload.build.level <= MAX_LEVEL);
            assert!(s.level_up_points_left() <= MAX_LEVEL);
            let _ = s.results(&lib, &ds).expect("results compute"); // no panic in the engine
            let _ = s.skill_points_left(&ds);
            let mut i = CalcState::new();
            i.import(&text, &ds).unwrap();
            assert_eq!(i.payload, s.payload);
        }
        // Same case at level 3, where the sum of the choices wraps around in a release build.
        p.build.level = 3;
        p.build.level_up_choices = LevelUpChoices { health: u32::MAX, attack_chance: 2, attack_damage: 0, block_chance: 0 };
        let s = CalcState::from_query(&format!("b={}", link(&p)), &ds);
        let _ = s.results(&lib, &ds).expect("results compute");
        assert!(dhayavar_game_logic::build_rules::level_up_points_spent(&s.payload.build) <= 2);
    }
}

#[test]
fn only_one_reward_of_a_choice_can_be_taken() {
    let mut ds = dataset();
    let grant = |id: &str, skill: &str| SkillGrant { id: id.into(), skill: skill.into(), givers: vec![ActorIdx(0)], places: vec![], choice: Some("quest=62".into()) };
    ds.skill_grants = vec![grant("menu_a", "dodge"), grant("menu_b", "weaponChance"), grant("menu_b:dodge", "dodge")];
    let mut s = state_at(30, &ds);
    s.set_grant("menu_a", true, &ds).unwrap();
    assert!(s.grants_for("weaponChance", &ds)[0].blocked, "the other menu entries are blocked");
    assert!(!s.grants_for("dodge", &ds)[0].blocked, "the ticked one is not");
    assert!(s.set_grant("menu_b", true, &ds).is_err(), "a second pick from the same menu is refused");
    assert!(!s.payload.build.quest_skills.contains("menu_b"));
    s.set_grant("menu_a", false, &ds).unwrap();
    s.set_grant("menu_b", true, &ds).unwrap();
    s.set_grant("menu_b:dodge", true, &ds).expect("two rewards of one phrase come together");
}

#[test]
fn equipment_conditions_list_what_the_gear_puts_on_the_player() {
    let mut ds = dataset();
    let cond = |id: &str, stackable: bool| Condition {
        id: id.into(), name: id.into(), icon: None, description: String::new(), category: String::new(), stackable, positive: true,
        effect: Effect::default(), round_effect: Effect::default(), full_round_effect: Effect::default(), applied_by: vec![], cured_by: vec![],
    };
    ds.conditions = vec![cond("sense", false), cond("might", true)];
    let apply = |c: u32, magnitude: i32| CondApply { condition: CondIdx(c), magnitude, duration: 0, chance: 100.0 };
    let with = |mut item: Item, list: Vec<CondApply>| {
        item.effects.equip.as_mut().unwrap().conditions_source = list;
        item
    };
    ds.items = vec![
        with(gear("sword_a", "sword", (2, 4)), vec![apply(0, 1)]),
        with(gear("buckler", "buckler", (0, 0)), vec![apply(1, 1), apply(0, 2)]),
        with(gear("ring_a", "ring", (0, 0)), vec![apply(1, 1)]),
    ];
    let mut s = CalcState::new();
    assert!(s.equipment_conditions(&ds).is_empty());
    s.equip("weapon", Some("sword_a"), &ds);
    assert_eq!(s.equipment_conditions(&ds), vec![("sense".to_string(), 1.0)]);
    s.equip("shield", Some("buckler"), &ds);
    s.equip("leftring", Some("ring_a"), &ds);
    // sense keeps the strongest; might (stackable) adds up across the buckler and the ring
    assert_eq!(s.equipment_conditions(&ds), vec![("sense".to_string(), 2.0), ("might".to_string(), 2.0)]);
}

#[test]
fn an_immunity_from_gear_wins_in_the_equipment_conditions_list() {
    let mut ds = dataset();
    let cond = |id: &str| Condition {
        id: id.into(), name: id.into(), icon: None, description: String::new(), category: String::new(), stackable: false, positive: true,
        effect: Effect::default(), round_effect: Effect::default(), full_round_effect: Effect::default(), applied_by: vec![], cured_by: vec![],
    };
    ds.conditions = vec![cond("regen")];
    let with = |mut item: Item, magnitude: i32| {
        item.effects.equip.as_mut().unwrap().conditions_source = vec![CondApply { condition: CondIdx(0), magnitude, duration: 0, chance: 100.0 }];
        item
    };
    ds.items = vec![with(gear("ring_a", "ring", (0, 0)), 1), with(gear("ring_b", "ring", (0, 0)), -99)];
    let mut s = CalcState::new();
    s.equip("leftring", Some("ring_a"), &ds);
    s.equip("rightring", Some("ring_b"), &ds);
    assert_eq!(s.equipment_conditions(&ds), vec![("regen".to_string(), -99.0)]);
    s.equip("leftring", Some("ring_b"), &ds);
    s.equip("rightring", Some("ring_a"), &ds);
    assert_eq!(s.equipment_conditions(&ds), vec![("regen".to_string(), -99.0)], "either order");
}
