//! The share-link codec. Old-site links: `tests/vectors/old_links.json`, made by
//! the old encoder (`docs/research/gen-old-links.mjs`).

use dhayavar_game_logic::codec::*;
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Deserialize)]
struct Vectors {
    known: Known,
    links: Vec<Link>,
}
#[derive(Deserialize)]
struct Known {
    items: Vec<String>,
    monsters: Vec<String>,
    conditions: Vec<String>,
}
#[derive(Deserialize)]
struct Link {
    link: String,
}

fn vectors() -> (KnownIds, Vec<String>) {
    let v: Vectors = serde_json::from_str(include_str!("vectors/old_links.json")).unwrap();
    let set = |l: Vec<String>| l.into_iter().collect::<HashSet<_>>();
    let known = KnownIds { items: set(v.known.items), monsters: set(v.known.monsters), conditions: set(v.known.conditions), ..Default::default() };
    (known, v.links.into_iter().map(|l| l.link).collect())
}

fn dropped_ids(r: &DecodeResult) -> Vec<(RefKind, &str)> {
    let mut v: Vec<_> = r.dropped.iter().map(|d| (d.kind, d.id.as_str())).collect();
    v.sort_by_key(|(k, id)| (*k as u8, id.to_string()));
    v
}

#[test]
fn old_site_link_payloads_decode() {
    let (known, links) = vectors();
    assert_eq!(links.len(), 3);

    // 1. a fresh page
    let r = decode_with(&links[0], &known).unwrap();
    assert_eq!(r.payload, Payload::default());
    assert!(r.dropped.is_empty());

    // 2. a full build
    let r = decode_with(&links[1], &known).unwrap();
    let p = &r.payload;
    assert!(r.dropped.is_empty(), "{:?}", r.dropped);
    assert_eq!(p.build.level, 20);
    assert_eq!(p.build.level_up_choices.attack_chance, 6);
    assert_eq!(p.build.skill_levels["weaponProficiency1hsword"], 2);
    assert_eq!(p.build.fortitude_levels, vec![20]);
    assert_eq!(p.build.equipment.len(), 4, "null slots are left out");
    assert_eq!(p.build.equipment["shield"], "shield_a");
    assert_eq!(p.build.active_conditions, vec![ActiveCondition { condition_id: "blessing".into(), magnitude: 2.0 }]);
    assert_eq!(p.opponent_id.as_deref(), Some("wolf"));
    assert_eq!(p.horde_config, HordeConfig { enabled: true, size: 3 });

    // 3. optimizer settings, with text and removed ids
    let r = decode_with(&links[2], &known).unwrap();
    let p = &r.payload;
    assert_eq!(p.optimizer_config.max_hp_loss_per_kill, "≈ 12 ✓ Zoë");
    assert_eq!(p.optimizer_config.candidates_per_slot, "9");
    assert!(p.optimizer_config.disabled_slots["shield"]);
    assert_eq!(p.optimizer_config.locks.len(), 1);
    assert_eq!(p.optimizer_config.excluded_item_ids, vec!["helm_a"]);
    assert_eq!(p.optimizer_config.limited_item_ids, vec!["amulet_a"]);
    assert_eq!(p.optimizer_config.category_filters["weapon"], vec!["lsword", "axe"]);
    assert_eq!(p.optimizer_config.optimizer_targets.len(), 1);
    assert_eq!(p.optimizer_config.optimizer_targets[0].horde_config.size, 4);
    assert_eq!(p.opponent_id, None);
}

#[test]
fn removed_ids_are_dropped_and_reported() {
    let (known, links) = vectors();
    let r = decode_with(&links[2], &known).unwrap();
    assert_eq!(
        dropped_ids(&r),
        vec![
            (RefKind::Item, "removed_armor"),
            (RefKind::Item, "removed_boots"),
            (RefKind::Item, "removed_helm"),
            (RefKind::Monster, "removed_monster"),
            (RefKind::Monster, "removed_monster"),
            (RefKind::Condition, "removed_condition"),
            (RefKind::Skill, "ghostSkill"),
        ]
    );
    let armor = r.dropped.iter().find(|d| d.id == "removed_armor").unwrap();
    assert_eq!(armor.place, "equipment: body");
    // what was known stays
    assert_eq!(r.payload.build.equipment["weapon"], "sword_a");
    assert!(!r.payload.build.equipment.contains_key("body"));
    assert!(r.payload.build.skill_levels.is_empty());
}

fn sample() -> Payload {
    let mut p = Payload::default();
    p.build.level = 33;
    p.build.level_up_choices = LevelUpChoices { health: 10, attack_chance: 9, attack_damage: 8, block_chance: 5 };
    p.build.skill_levels.insert("dodge".into(), 3);
    p.build.fortitude_levels = vec![5, 20];
    p.build.quest_skills.insert("falothen1_7_d2".into());
    p.build.equipment.insert("weapon".into(), "sword_a".into());
    p.build.equipment.insert("rightring".into(), "ring_é".into());
    p.build.active_conditions.push(ActiveCondition { condition_id: "blessing".into(), magnitude: 1.5 });
    p.opponent_id = Some("wolf".into());
    p.horde_config = HordeConfig { enabled: true, size: 5 };
    p.optimizer_config.locks.insert("body".into(), "helm_a".into());
    p.optimizer_config.disabled_slots.insert("weapon".into(), true);
    p.optimizer_config.max_hp_loss_per_kill = "ça 日本語 🙂".into();
    p.optimizer_config.category_filters.insert("head".into(), vec!["helm".into()]);
    p.optimizer_config.excluded_item_ids = vec!["amulet_a".into()];
    p.optimizer_config.optimizer_targets =
        vec![OptimizerTarget { opponent_id: "wolf".into(), horde_config: HordeConfig { enabled: true, size: 2 } }];
    p
}

fn known_for_sample() -> KnownIds {
    let set = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<HashSet<_>>();
    KnownIds {
        items: set(&["sword_a", "ring_é", "helm_a", "amulet_a"]),
        monsters: set(&["wolf"]),
        conditions: set(&["blessing"]),
        skill_grants: set(&["falothen1_7_d2", "falothen1_2nd_d3"]),
    }
}

#[test]
fn roundtrip_is_identity() {
    let p = sample();
    let r = decode_with(&encode_build(&p), &known_for_sample()).unwrap();
    assert!(r.dropped.is_empty(), "{:?}", r.dropped);
    assert_eq!(r.payload, p);
    let r = decode_with(&encode_build(&Payload::default()), &known_for_sample()).unwrap();
    assert_eq!(r.payload, Payload::default());
}

#[test]
fn utf8_names_survive() {
    let p = sample();
    let code = encode_build(&p);
    assert!(code.is_ascii());
    let r = decode_with(&encode_query(&p), &known_for_sample()).unwrap();
    assert_eq!(r.payload.optimizer_config.max_hp_loss_per_kill, "ça 日本語 🙂");
    assert_eq!(r.payload.build.equipment["rightring"], "ring_é");
}

#[test]
fn full_url_input_is_accepted() {
    let (known, links) = vectors();
    let want = decode_with(&links[1], &known).unwrap();
    let code = links[1].strip_prefix("?b=").unwrap();
    for input in [
        links[1].clone(),
        format!("https://dhayavar-handbook.github.io/calculator/{}", links[1]),
        format!("https://example.org/calculator/?x=1&b={code}&y=2#top"),
        format!("  {code}  "),
        format!("b={code}"),
        // percent-encoded padding and slashes, as a browser or chat app may write them
        format!("https://example.org/calculator/?b={}", code.replace('=', "%3D").replace('/', "%2F").replace('+', "%2B")),
        // a code wrapped across lines
        format!("{}\n{}", &code[..10], &code[10..]),
    ] {
        let got = decode_with(&input, &known).unwrap_or_else(|e| panic!("{input}: {e:?}"));
        assert_eq!(got, want, "{input}");
    }
}

#[test]
fn encode_query_survives_form_decoding() {
    // `+` must never be left bare in a query.
    let q = encode_query(&sample());
    assert!(q.starts_with("?b="));
    assert!(!q.contains('+') && !q.contains('/'));
    assert_eq!(decode_with(&q, &known_for_sample()).unwrap().payload, sample());
}

#[test]
fn garbage_input_gives_not_base64_error() {
    let k = known_for_sample();
    assert_eq!(decode_with("this is not a build!!", &k), Err(CodecError::NotBase64));
    assert_eq!(decode_with("https://x.org/?b=%%%$$$", &k), Err(CodecError::NotBase64));
}

#[test]
fn not_json_and_empty_inputs() {
    let k = known_for_sample();
    // valid base64 of "hello world", and of "[1,2]"
    assert_eq!(decode_with("aGVsbG8gd29ybGQ=", &k), Err(CodecError::NotJson));
    assert_eq!(decode_with("WzEsMl0=", &k), Err(CodecError::NotJson));
    // blank, a link without a build, JSON that is not a build ("{}")
    assert_eq!(decode_with("", &k), Err(CodecError::Empty));
    assert_eq!(decode_with("   ", &k), Err(CodecError::Empty));
    assert_eq!(decode_with("https://x.org/calculator/", &k), Err(CodecError::Empty));
    assert_eq!(decode_with("https://x.org/calculator/?a=1", &k), Err(CodecError::Empty));
    assert_eq!(decode_with("e30=", &k), Err(CodecError::Empty));
}

#[test]
fn wrong_typed_fields_fall_back_like_the_old_decoder() {
    let k = known_for_sample();
    let json = r#"{"build":{"level":"high","levelUpChoices":{"health":"x","attackChance":2.5},
        "skillLevels":{"dodge":-1,"speed":2,"bogus":0},"fortitudeLevels":[0,5,"a"],
        "equipment":{"weapon":7,"head":"sword_a","tail":"sword_a"},
        "activeConditions":[{"conditionId":"blessing"},{"conditionId":"blessing","magnitude":3}]},
        "opponentId":5,"optimizerConfig":"nope","hordeConfig":{"enabled":"yes","size":1}}"#;
    let code = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, json);
    let r = decode_with(&code, &k).unwrap();
    let b = &r.payload.build;
    assert_eq!(b.level, 1);
    assert_eq!(b.level_up_choices, LevelUpChoices { health: 0, attack_chance: 0, attack_damage: 0, block_chance: 0 });
    assert_eq!(b.skill_levels.len(), 1);
    assert_eq!(b.skill_levels["speed"], 2);
    assert_eq!(b.fortitude_levels, vec![5]);
    assert_eq!(b.equipment.len(), 1, "a wrong-typed weapon is just empty; `tail` is no slot");
    assert_eq!(b.equipment["head"], "sword_a");
    assert_eq!(b.active_conditions.len(), 1);
    assert_eq!(r.payload.opponent_id, None);
    assert_eq!(r.payload.optimizer_config, OptimizerConfig::default());
    assert_eq!(r.payload.horde_config, HordeConfig::default());
    assert!(r.dropped.is_empty());
}

#[test]
fn claimed_quest_skills_roundtrip_and_unknown_claims_are_reported() {
    let mut p = Payload::default();
    p.build.quest_skills.insert("falothen1_7_d2".into());
    p.build.quest_skills.insert("gone_phrase".into());
    let r = decode_with(&encode_build(&p), &known_for_sample()).unwrap();
    assert_eq!(r.payload.build.quest_skills.iter().collect::<Vec<_>>(), vec!["falothen1_7_d2"]);
    assert_eq!(dropped_ids(&r), vec![(RefKind::SkillGrant, "gone_phrase")]);
    // an old-site link has no claims; a build without claims writes no field
    assert!(!String::from_utf8(base64::Engine::decode(&base64::engine::general_purpose::STANDARD, encode_build(&Payload::default())).unwrap())
        .unwrap()
        .contains("questSkills"));
}
