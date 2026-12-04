//! The conversation stage: quest graphs, hostility, items given via quests
//! and conditions applied by dialogue.
//!
//! Fixtures are trimmed from the real game data (ids kept, long chains of
//! plain "N" phrases shortened, unrelated replies and rewards dropped).

use dhayavar_data_build::load::load_raw;
use dhayavar_data_build::pipeline::build_dataset;
use dhayavar_data_build::raw::*;
use dhayavar_data_build::warnings::Warning;
use dhayavar_model::*;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;

fn records<T: DeserializeOwned>(v: Value) -> Vec<T> {
    serde_json::from_value(v).expect("valid raw JSON")
}

/// A game with the given records (any may be `json!([])`) and maps.
fn game(monsters: Value, phrases: Value, quests: Value, maps: Vec<RawMapFile>) -> RawGame {
    RawGame {
        item_categories: records(json!([{ "id": "other", "name": "Other" }])),
        items: records(json!([
            { "id": "gland", "name": "Poison gland", "category": "other" },
            { "id": "kids_boots", "name": "Kid's boots", "category": "other" },
            { "id": "brightport_ring", "name": "Signet ring", "category": "other" },
            { "id": "gold", "name": "Gold coins", "category": "other" }
        ])),
        actor_conditions: records(json!([{ "id": "bleeding_wound", "name": "Bleeding wound" }])),
        monsters: records(monsters),
        phrases: records(phrases),
        quests: records(quests),
        maps,
        ..RawGame::default()
    }
}

fn map(id: &str, objects: &str) -> RawMapFile {
    let xml = format!(r#"<map width="4" height="3" tilewidth="32" tileheight="32">{objects}</map>"#);
    RawMapFile { id: id.into(), xml }
}

/// A spawn object (inactive until a `spawnAll` reward, as in the real maps).
fn spawn(name: &str, group: &str) -> String {
    format!(
        r#"<objectgroup name="Spawn"><object name="{name}" type="spawn" x="0" y="0" width="32" height="32"><properties>
           <property name="active" value="false"/><property name="spawngroup" value="{group}"/></properties></object></objectgroup>"#
    )
}

/// A spawn object active from the start of the game: the actor is placed on the map.
fn placed(name: &str) -> String {
    format!(
        r#"<objectgroup name="Spawn"><object name="{name}" type="spawn" x="0" y="0" width="32" height="32"/></objectgroup>"#
    )
}

fn actor(ds: &Dataset, id: &str) -> ActorIdx {
    ActorIdx(ds.actors.iter().position(|a| a.id == id).unwrap_or_else(|| panic!("no actor {id}")) as u32)
}

fn quest<'a>(ds: &'a Dataset, id: &str) -> (QuestIdx, &'a Quest) {
    let i = ds.quests.iter().position(|q| q.id == id).unwrap_or_else(|| panic!("no quest {id}"));
    (QuestIdx(i as u32), &ds.quests[i])
}

fn item<'a>(ds: &'a Dataset, id: &str) -> &'a Item {
    ds.items.iter().find(|i| i.id == id).unwrap()
}

/// Edges of a quest graph as `(from progress, to progress)`.
fn edges(q: &Quest) -> BTreeSet<(u32, u32)> {
    let g = &q.graph;
    g.edges.iter().map(|&(a, b)| (g.nodes[a as usize].progress, g.nodes[b as usize].progress)).collect()
}

fn node(q: &Quest, progress: u32) -> &StageNode {
    q.graph.nodes.iter().find(|n| n.progress == progress).unwrap()
}

fn without_prerequisite(warnings: &[Warning]) -> Vec<(String, u32)> {
    warnings
        .iter()
        .filter_map(|w| match w {
            Warning::StageWithoutPrerequisite { quest, progress } => Some((quest.clone(), *progress)),
            _ => None,
        })
        .collect()
}

fn stages(progress: &[(u32, bool)]) -> Value {
    progress
        .iter()
        .map(|&(p, fin)| json!({ "progress": p, "logText": format!("stage {p}"), "finishesQuest": fin as i32 }))
        .collect()
}

/// Lodar, Valentina and Stanwick each continue the Andor quest from stage 72.
#[test]
fn andor_stage_72_forks_to_80_110_128() {
    let phrases = json!([
        { "id": "lodar_andor30s", "replies": [
            { "text": "N", "nextPhraseID": "lodar_andor31",
              "requires": [{ "requireType": "questProgress", "requireID": "andor", "value": 72 }] } ] },
        { "id": "lodar_andor31", "replies": [{ "text": "N", "nextPhraseID": "lodar_andor35" }] },
        { "id": "lodar_andor35", "replies": [{ "text": "N", "nextPhraseID": "lodar_andor36" }] },
        { "id": "lodar_andor36", "rewards": [{ "rewardType": "questProgress", "rewardID": "andor", "value": 80 }] },
        { "id": "crossglen_valentina_andor_10", "replies": [
            { "text": "N", "nextPhraseID": "crossglen_valentina_andor_20", "requires": [
                { "requireType": "questProgress", "requireID": "andor", "value": 72 },
                { "requireType": "questProgress", "requireID": "andor", "value": 85 },
                { "requireType": "questProgress", "requireID": "bwm_agent", "value": 60 } ] } ] },
        { "id": "crossglen_valentina_andor_20", "replies": [{ "text": "N", "nextPhraseID": "crossglen_valentina_andor_50" }] },
        { "id": "crossglen_valentina_andor_50", "rewards": [{ "rewardType": "questProgress", "rewardID": "andor", "value": 110 }] },
        { "id": "brightport_stanwick_andor5", "replies": [
            { "text": "N", "nextPhraseID": "brightport_stanwick_andor8",
              "requires": [{ "requireType": "questProgress", "requireID": "andor", "value": 72 }] },
            { "text": "N", "nextPhraseID": "X" } ] },
        { "id": "brightport_stanwick_andor8", "replies": [{ "text": "N", "nextPhraseID": "brightport_stanwick_andor9" }] },
        { "id": "brightport_stanwick_andor9", "rewards": [
            { "rewardType": "questProgress", "rewardID": "andor", "value": 128 },
            { "rewardType": "giveItem", "rewardID": "brightport_ring", "value": 1 } ] }
    ]);
    let quests = json!([
        { "id": "andor", "name": "Search for Andor", "showInLog": 1,
          "stages": stages(&[(72, false), (80, false), (85, false), (110, false), (128, false)]) },
        { "id": "bwm_agent", "name": "Agent", "showInLog": 1, "stages": stages(&[(60, false)]) }
    ]);
    let (ds, _) = build_dataset(game(json!([]), phrases, quests, vec![]));
    let (_, andor) = quest(&ds, "andor");
    let from_72: BTreeSet<u32> = edges(andor).iter().filter(|e| e.0 == 72).map(|e| e.1).collect();
    assert_eq!(from_72, BTreeSet::from([80, 110, 128]));
    // Valentina's reply needs two Andor stages: 110 merges 72 and 85.
    assert!(edges(andor).contains(&(85, 110)));
    // ... and a stage of another quest, kept as a need on the stage it leads to.
    let (bwm, _) = quest(&ds, "bwm_agent");
    assert!(node(andor, 110).needs.contains(&Need::Quest { quest: bwm, progress: 60 }));
    // Map-script phrases: no actor reaches them, so the phrase labels the setter.
    assert_eq!(node(andor, 80).set_by, [SetBy { actor: None, phrase: "lodar_andor36".into() }]);
}

/// Andor 20 -> 30: Gruil's reply takes a poison gland. The edge comes from the
/// chain (stage 20 is set earlier in the same conversation); the gland becomes a need.
#[test]
fn item_requirement_on_the_way_becomes_a_need() {
    let monsters = json!([{ "id": "gruil", "name": "Gruil", "phraseID": "gruil_select" }]);
    let phrases = json!([
        { "id": "gruil_select", "replies": [{ "text": "N", "nextPhraseID": "gruil2" }] },
        { "id": "gruil2", "rewards": [{ "rewardType": "questProgress", "rewardID": "andor", "value": 20 }], "replies": [
            { "text": "Here.", "nextPhraseID": "gruil_complete",
              "requires": [{ "requireType": "inventoryRemove", "requireID": "gland", "value": 1 }] } ] },
        { "id": "gruil_complete", "rewards": [{ "rewardType": "questProgress", "rewardID": "andor", "value": 30 }] }
    ]);
    let quests = json!([{ "id": "andor", "name": "Search for Andor", "showInLog": 1,
                          "stages": stages(&[(10, false), (20, false), (30, false)]) }]);
    let (ds, _) = build_dataset(game(monsters, phrases, quests, vec![]));
    let (andor_idx, andor) = quest(&ds, "andor");
    let gruil = actor(&ds, "gruil");
    assert!(edges(andor).contains(&(20, 30)));
    let gland = ItemIdx(ds.items.iter().position(|i| i.id == "gland").unwrap() as u32);
    assert_eq!(node(andor, 30).needs, [Need::Item { item: gland, qty: 1 }]);
    assert_eq!(node(andor, 30).set_by, [SetBy { actor: Some(gruil), phrase: "gruil_complete".into() }]);
    assert_eq!(andor.starts_with, None, "stage 10 is set by nobody here");
    assert_eq!(ds.actors[gruil.index()].quests, [andor_idx]);
}

/// The Dark spirit takes over Leta's conversation (`switchToNPC`) before the
/// fight reply, so the fight is with the spirit, which has combat stats.
#[test]
#[allow(non_snake_case)] // the name the plan uses
fn leta_can_turn_hostile_via_F_reply() {
    let monsters = json!([
        { "id": "leta", "name": "Leta", "phraseID": "galmore_marked_stone_leta_50" },
        { "id": "crossglen_dark_spirit", "name": "Dark spirit", "maxHP": 470, "attackChance": 135 }
    ]);
    let phrases = json!([
        { "id": "galmore_marked_stone_leta_50", "replies": [{ "text": "N", "nextPhraseID": "galmore_marked_stone_leta_narrator" }] },
        { "id": "galmore_marked_stone_leta_narrator", "switchToNPC": "none",
          "replies": [{ "text": "N", "nextPhraseID": "galmore_marked_stone_spirit" }] },
        { "id": "galmore_marked_stone_spirit", "switchToNPC": "crossglen_dark_spirit",
          "replies": [{ "text": "Die!", "nextPhraseID": "F" }] }
    ]);
    let (ds, warnings) = build_dataset(game(monsters, phrases, json!([]), vec![]));
    let (leta, spirit) = (actor(&ds, "leta"), actor(&ds, "crossglen_dark_spirit"));
    assert_eq!(ds.actors[leta.index()].can_turn_hostile, [spirit]);
    assert!(!warnings.iter().any(|w| matches!(w, Warning::HostileWithoutStats { .. })), "{warnings:?}");
}

/// A monster with its own fight reply links itself; a stat-less NPC that
/// fights (Fraedro has damage but no HP or attack chance) links nothing and warns.
#[test]
fn fight_reply_links_the_speaker_or_warns_without_stats() {
    let monsters = json!([
        { "id": "golin", "name": "Golin", "maxHP": 150, "attackChance": 90, "phraseID": "golin_60_30" },
        { "id": "ratdom_fraedro", "name": "Fraedro", "attackDamage": { "min": 20, "max": 30 }, "phraseID": "ratdom_fraedro_14" }
    ]);
    let phrases = json!([
        { "id": "golin_60_30", "replies": [{ "text": "Fight!", "nextPhraseID": "F" }] },
        { "id": "ratdom_fraedro_14", "replies": [{ "nextPhraseID": "F" }] }
    ]);
    let (ds, warnings) = build_dataset(game(monsters, phrases, json!([]), vec![]));
    let (golin, fraedro) = (actor(&ds, "golin"), actor(&ds, "ratdom_fraedro"));
    assert_eq!(ds.actors[golin.index()].can_turn_hostile, [golin]);
    assert!(ds.actors[fraedro.index()].can_turn_hostile.is_empty());
    let hostile: Vec<&Warning> = warnings.iter().filter(|w| matches!(w, Warning::HostileWithoutStats { .. })).collect();
    assert_eq!(
        hostile,
        [&Warning::HostileWithoutStats { actor: "ratdom_fraedro".into(), phrase: "ratdom_fraedro_14".into() }]
    );
}

/// The real Gunfryk "arrest" spawns `brightport_guardgoons`, friendly guards
/// without combat stats that only talk: there is no monster entry to link.
#[test]
fn brightport_gunfrykstill_spawned_guards_are_friendly_so_nothing_links() {
    let monsters = json!([
        { "id": "brightport_gunfrykstill", "name": "Gunfryk", "phraseID": "brightport_gunfryk13" },
        { "id": "brightport_guardgoons", "name": "Brightport guard", "phraseID": "brightport_guards" }
    ]);
    let phrases = json!([
        { "id": "brightport_gunfryk13", "rewards": [
            { "rewardType": "spawnAll", "rewardID": "arrest", "mapName": "brightport_benbyr" } ] },
        { "id": "brightport_guards", "message": "You're the kid who gave us the information on these two right?" }
    ]);
    let maps = vec![map("brightport_benbyr", &spawn("arrest", "brightport_guardgoons"))];
    let (ds, _) = build_dataset(game(monsters, phrases, json!([]), maps));
    let guards = actor(&ds, "brightport_guardgoons");
    assert_eq!(ds.spawn_area_monsters("brightport_benbyr", "arrest"), [guards], "the spawn resolves");
    assert!(ds.actors[actor(&ds, "brightport_gunfrykstill").index()].can_turn_hostile.is_empty());
}

/// The blackjack dealer's conversation spawns an `_evil` variant of the dealer
/// (same name, fights): that is the dealer turning hostile and it is linked.
/// The gambler who joins the brawl is another character, and a spawned talker
/// without a fight reply is not the dealer either: neither is linked.
#[test]
fn brimhaven_blackjack_dealer_links_spawned_fighters() {
    let monsters = json!([
        { "id": "brv_blackjack_dealer", "name": "Dealer", "phraseID": "blackjack_dealer_select" },
        { "id": "brv_blackjack_dealer_evil", "name": "Dealer", "maxHP": 30, "attackChance": 70 },
        { "id": "brv_blackjack_gambler1_evil", "name": "Gambler", "maxHP": 25, "attackChance": 60 },
        { "id": "brv_tavern_guard", "name": "Guard", "maxHP": 80, "attackChance": 80, "phraseID": "brv_tavern_guard_1" }
    ]);
    let phrases = json!([
        { "id": "blackjack_dealer_select", "replies": [{ "text": "N", "nextPhraseID": "blackjack_dealer_40_2" }] },
        { "id": "blackjack_dealer_40_2", "rewards": [
            { "rewardType": "spawnAll", "rewardID": "brv_blackjack_dealer_evil", "mapName": "brimhaven_tavern_west_back" },
            { "rewardType": "spawnAll", "rewardID": "brv_blackjack_gambler1_evil", "mapName": "brimhaven_tavern_west_back" },
            { "rewardType": "spawnAll", "rewardID": "guard", "mapName": "brimhaven_tavern_west_back" } ] },
        { "id": "brv_tavern_guard_1", "message": "Behave." }
    ]);
    let objects = spawn("brv_blackjack_dealer_evil", "brv_blackjack_dealer_evil")
        + &spawn("brv_blackjack_gambler1_evil", "brv_blackjack_gambler1_evil")
        + &spawn("guard", "brv_tavern_guard");
    let (ds, _) = build_dataset(game(monsters, phrases, json!([]), vec![map("brimhaven_tavern_west_back", &objects)]));
    let dealer = &ds.actors[actor(&ds, "brv_blackjack_dealer").index()];
    assert_eq!(dealer.can_turn_hostile, [actor(&ds, "brv_blackjack_dealer_evil")]);
}

/// A quest step that spawns a monster (a giant snake after Bela's story) is an
/// event, not Bela turning hostile.
#[test]
fn a_quest_step_that_spawns_another_monster_is_not_hostility() {
    let monsters = json!([
        { "id": "bela", "name": "Bela", "phraseID": "bela_gsnake_11" },
        { "id": "giant_snake", "name": "Giant snake", "maxHP": 40, "attackChance": 70 }
    ]);
    let phrases = json!([
        { "id": "bela_gsnake_11", "message": "Pay your tab.", "rewards": [
            { "rewardType": "spawnAll", "rewardID": "snake", "mapName": "gapfiller2" } ] }
    ]);
    let maps = vec![map("gapfiller2", &spawn("snake", "giant_snake"))];
    let (ds, _) = build_dataset(game(monsters, phrases, json!([]), maps));
    assert!(ds.actors[actor(&ds, "bela").index()].can_turn_hostile.is_empty());
}

/// A monster that talks and can fight, but whose conversation can also end
/// peacefully, is a person the game happens to code as a monster (Unzel);
/// one whose every path ends in a fight stays a monster.
#[test]
fn a_monster_that_can_be_talked_round_is_a_friendly_person() {
    let monsters = json!([
        { "id": "unzel", "name": "Unzel", "maxHP": 59, "attackChance": 80, "phraseID": "unzel" },
        { "id": "ambusher", "name": "Ambusher", "maxHP": 20, "attackChance": 60, "phraseID": "ambush" }
    ]);
    let phrases = json!([
        { "id": "unzel", "message": "Hello.", "replies": [
            { "text": "Bye.", "nextPhraseID": "X" },
            { "text": "Fight!", "nextPhraseID": "F" } ] },
        { "id": "ambush", "message": "Die!", "replies": [{ "text": "Oh no.", "nextPhraseID": "F" }] }
    ]);
    let (ds, _) = build_dataset(game(monsters, phrases, json!([]), vec![]));
    let unzel = &ds.actors[actor(&ds, "unzel").index()];
    assert!(unzel.friendly && unzel.is_person());
    assert_eq!(unzel.can_turn_hostile, [actor(&ds, "unzel")], "its fight stays linked");
    let ambusher = &ds.actors[actor(&ds, "ambusher").index()];
    assert!(!ambusher.friendly && !ambusher.is_person());
}

#[test]
fn stage_without_prerequisite_warns() {
    let phrases = json!([
        { "id": "q_start", "rewards": [{ "rewardType": "questProgress", "rewardID": "flagstone", "value": 10 }],
          "replies": [{ "text": "N", "nextPhraseID": "q_next",
                        "requires": [{ "requireType": "questProgress", "requireID": "flagstone", "value": 10 }] }] },
        { "id": "q_next", "rewards": [{ "rewardType": "questProgress", "rewardID": "flagstone", "value": 20 }] },
        // A sign on the map: reading it sets stage 30 with no prerequisite at all.
        { "id": "flagstone_brokensteps", "rewards": [{ "rewardType": "questProgress", "rewardID": "flagstone", "value": 30 }] },
        // Stage 40 needs a stage of another quest: a prerequisite, though not an edge.
        { "id": "q_other", "replies": [{ "text": "N", "nextPhraseID": "q_40",
            "requires": [{ "requireType": "questProgress", "requireID": "narael", "value": 5 }] }] },
        { "id": "q_40", "rewards": [{ "rewardType": "questProgress", "rewardID": "flagstone", "value": 40 }] },
        // A hidden quest is not shown on the site and never warns.
        { "id": "h_sign", "rewards": [{ "rewardType": "questProgress", "rewardID": "flagstone_nondisplay", "value": 20 }] }
    ]);
    let quests = json!([
        { "id": "flagstone", "name": "Flagstone", "showInLog": 1,
          "stages": stages(&[(10, false), (20, false), (30, false), (40, false)]) },
        { "id": "narael", "name": "Narael", "showInLog": 1, "stages": stages(&[(5, false)]) },
        { "id": "flagstone_nondisplay", "showInLog": 0, "stages": stages(&[(10, false), (20, false)]) }
    ]);
    let (ds, warnings) = build_dataset(game(json!([]), phrases, quests, vec![]));
    assert_eq!(without_prerequisite(&warnings), [("flagstone".to_string(), 30)]);
    let (_, flagstone) = quest(&ds, "flagstone");
    assert_eq!(edges(flagstone), BTreeSet::from([(10, 20)]));
    // The stage is still in the graph.
    assert_eq!(flagstone.graph.nodes.iter().map(|n| n.progress).collect::<Vec<_>>(), [10, 20, 30, 40]);
}

/// Leta: telling Leta where Oromir hides (100) and helping Oromir hide (105)
/// both finish the quest.
#[test]
fn quest_with_two_finishing_stages_has_two_endings() {
    let monsters = json!([
        { "id": "leta", "name": "Leta", "phraseID": "leta_oromir1" },
        { "id": "oromir_basement_help", "name": "Oromir", "phraseID": "oromir_basement_help_10" }
    ]);
    let phrases = json!([
        { "id": "leta_oromir1", "replies": [
            { "text": "He's in your basement.", "nextPhraseID": "leta_oromir1_basement_10",
              "requires": [{ "requireType": "questProgress", "requireID": "leta", "value": 80 }] } ] },
        { "id": "leta_oromir1_basement_10", "rewards": [{ "rewardType": "questProgress", "rewardID": "leta", "value": 100 }] },
        { "id": "oromir_basement_help_10", "replies": [
            { "text": "Why are you back in the house?", "nextPhraseID": "oromir_basement_help_20",
              "requires": [{ "requireType": "questProgress", "requireID": "leta", "value": 45 }] } ] },
        { "id": "oromir_basement_help_20", "replies": [
            { "text": "I'm sorry to hear that.", "nextPhraseID": "oromir_basement_help_30",
              "requires": [{ "requireType": "questProgress", "requireID": "leta", "value": 105, "negate": true }] } ] },
        { "id": "oromir_basement_help_30", "rewards": [
            { "rewardType": "questProgress", "rewardID": "leta", "value": 105 },
            { "rewardType": "giveItem", "rewardID": "kids_boots", "value": 1 } ] }
    ]);
    let quests = json!([{ "id": "leta", "name": "Oromir", "showInLog": 1,
                          "stages": stages(&[(45, false), (80, false), (100, true), (105, true)]) }]);
    let (ds, _) = build_dataset(game(monsters, phrases, quests, vec![]));
    let (leta_q, leta) = quest(&ds, "leta");
    let endings: Vec<u32> = leta.graph.endings().map(|n| n.progress).collect();
    assert_eq!(endings, [100, 105]);
    assert_eq!(edges(leta), BTreeSet::from([(80, 100), (45, 105)]));
    // The boots come with stage 105, from Oromir.
    assert_eq!(item(&ds, "kids_boots").given_by_quests, [(leta_q, actor(&ds, "oromir_basement_help"))]);
}

/// Leta 25 -> 35: lying to Leta (needs stage 25) moves Oromir with a
/// `spawnAll`; talking to the spawned Oromir sets 35.
#[test]
fn spawned_actor_conversation_continues_the_chain() {
    let monsters = json!([
        { "id": "leta", "name": "Leta", "phraseID": "leta_oromir1" },
        { "id": "oromir_behind_inn_help", "name": "Oromir", "phraseID": "oromir_behind_inn_help_10" }
    ]);
    let phrases = json!([
        { "id": "leta_oromir1", "replies": [
            { "text": "[Lie] I have no idea.", "nextPhraseID": "leta_oromir1_trees_help",
              "requires": [{ "requireType": "questProgress", "requireID": "leta", "value": 25 }] } ] },
        { "id": "leta_oromir1_trees_help", "rewards": [
            { "rewardType": "spawnAll", "rewardID": "oromir_behind_inn_help", "mapName": "crossglen" } ] },
        { "id": "oromir_behind_inn_help_10", "replies": [{ "text": "N", "nextPhraseID": "oromir_behind_inn_help_20" }] },
        { "id": "oromir_behind_inn_help_20", "rewards": [{ "rewardType": "questProgress", "rewardID": "leta", "value": 35 }] }
    ]);
    let quests =
        json!([{ "id": "leta", "name": "Oromir", "showInLog": 1, "stages": stages(&[(25, false), (35, false)]) }]);
    let maps = vec![map("crossglen", &spawn("oromir_behind_inn_help", "oromir_behind_inn_help"))];
    let (ds, warnings) = build_dataset(game(monsters, phrases, quests, maps));
    let (_, leta) = quest(&ds, "leta");
    assert_eq!(edges(leta), BTreeSet::from([(25, 35)]));
    assert!(without_prerequisite(&warnings).is_empty());
    let oromir = actor(&ds, "oromir_behind_inn_help");
    assert_eq!(node(leta, 35).set_by, [SetBy { actor: Some(oromir), phrase: "oromir_behind_inn_help_20".into() }]);
}

/// A key area shows its phrase while its requirement is not met; with
/// `requireNegation` the phrase therefore needs the stage.
#[test]
fn negated_key_area_requirement_is_a_prerequisite() {
    let key = r#"<objectgroup name="Keys"><object name="k" type="key" x="0" y="0" width="32" height="32"><properties>
        <property name="phrase" value="nocmar_key"/><property name="requireId" value="nocmar"/>
        <property name="requireNegation" value="true"/><property name="requireType" value="questProgress"/>
        <property name="requireValue" value="30"/></properties></object></objectgroup>"#;
    let phrases = json!([
        { "id": "nocmar_key", "rewards": [{ "rewardType": "questProgress", "rewardID": "nocmar", "value": 60 }] }
    ]);
    let quests =
        json!([{ "id": "nocmar", "name": "Nocmar", "showInLog": 1, "stages": stages(&[(30, false), (60, false)]) }]);
    let (ds, _) = build_dataset(game(json!([]), phrases, quests, vec![map("nocmar_map", key)]));
    assert_eq!(edges(quest(&ds, "nocmar").1), BTreeSet::from([(30, 60)]));
}

/// Stage values that are not in the quest's stage list (flags) are passed
/// through: 10 -> flag 15 -> 20 becomes 10 -> 20.
#[test]
fn undeclared_stage_values_are_passed_through() {
    let phrases = json!([
        { "id": "a", "replies": [{ "text": "N", "nextPhraseID": "b",
            "requires": [{ "requireType": "questProgress", "requireID": "q", "value": 10 }] }] },
        { "id": "b", "rewards": [{ "rewardType": "questProgress", "rewardID": "q", "value": 15 }] },
        { "id": "c", "replies": [{ "text": "N", "nextPhraseID": "d",
            "requires": [{ "requireType": "questLatestProgress", "requireID": "q", "value": 15 }] }] },
        { "id": "d", "rewards": [{ "rewardType": "questProgress", "rewardID": "q", "value": 20 }] }
    ]);
    let quests = json!([{ "id": "q", "name": "Q", "showInLog": 1, "stages": stages(&[(10, false), (20, false)]) }]);
    let (ds, _) = build_dataset(game(json!([]), phrases, quests, vec![]));
    assert_eq!(edges(quest(&ds, "q").1), BTreeSet::from([(10, 20)]));
}

/// Mikhail's bread: a phrase without message takes its first reply whose
/// requirements hold, so the fallback that starts the quest (stage 10) is
/// only taken without stage 100. Coming back to the hub after finishing
/// (100) therefore does not make 100 a predecessor of 10.
#[test]
fn selector_fallback_implies_earlier_replies_failed() {
    let monsters = json!([{ "id": "mikhail", "name": "Mikhail", "phraseID": "mikhail_default" }]);
    let phrases = json!([
        { "id": "mikhail_default", "message": "Anything else I can help you with?",
          "replies": [{ "text": "Do you have any tasks for me?", "nextPhraseID": "mikhail_bread_select" }] },
        { "id": "mikhail_bread_select", "replies": [
            { "nextPhraseID": "mikhail_bread_complete2",
              "requires": [{ "requireType": "questProgress", "requireID": "mikhail_bread", "value": 100 }] },
            { "nextPhraseID": "mikhail_bread_continue",
              "requires": [{ "requireType": "questProgress", "requireID": "mikhail_bread", "value": 10 }] },
            { "nextPhraseID": "mikhail_bread_start" },
            { "nextPhraseID": "never_taken" } ] },
        { "id": "mikhail_bread_start", "message": "Please buy me bread.",
          "rewards": [{ "rewardType": "questProgress", "rewardID": "mikhail_bread", "value": 10 }],
          "replies": [{ "text": "N", "nextPhraseID": "mikhail_default" }] },
        { "id": "mikhail_bread_continue", "message": "Did you get the bread?",
          "replies": [{ "text": "Here.", "nextPhraseID": "mikhail_bread_complete" }] },
        { "id": "mikhail_bread_complete", "message": "Thanks a lot.",
          "rewards": [{ "rewardType": "questProgress", "rewardID": "mikhail_bread", "value": 100 }],
          "replies": [{ "text": "N", "nextPhraseID": "mikhail_default" }] },
        { "id": "mikhail_bread_complete2", "message": "Thanks again." },
        { "id": "never_taken", "message": "Unreachable.",
          "rewards": [{ "rewardType": "questProgress", "rewardID": "mikhail_bread", "value": 50 }] }
    ]);
    let quests = json!([{ "id": "mikhail_bread", "name": "Bread", "showInLog": 1,
                          "stages": stages(&[(10, false), (50, false), (100, true)]) }]);
    let (ds, _) = build_dataset(game(monsters, phrases, quests, vec![]));
    let (_, bread) = quest(&ds, "mikhail_bread");
    assert_eq!(edges(bread), BTreeSet::from([(10, 100)]));
    assert_eq!(node(bread, 50).set_by, [SetBy { actor: None, phrase: "never_taken".into() }], "not Mikhail's");
    // A selector reply after one that needs "not stage X" implies stage X.
    let phrases = json!([
        { "id": "sel", "replies": [
            { "nextPhraseID": "a", "requires": [{ "requireType": "questProgress", "requireID": "q", "value": 10, "negate": true }] },
            { "nextPhraseID": "b" } ] },
        { "id": "a", "message": "Not yet." },
        { "id": "b", "message": "Then.", "rewards": [{ "rewardType": "questProgress", "rewardID": "q", "value": 20 }] }
    ]);
    let quests = json!([{ "id": "q", "name": "Q", "showInLog": 1, "stages": stages(&[(10, false), (20, false)]) }]);
    let (ds, _) = build_dataset(game(json!([]), phrases, quests, vec![]));
    assert_eq!(edges(quest(&ds, "q").1), BTreeSet::from([(10, 20)]));
}

/// A reply needing "not stage 30" after a phrase that set 30 is impossible
/// (stages are never lost unless removed), so 30 is no predecessor of 20.
/// With `removeQuestProgress` in between it is possible again.
#[test]
fn negated_requirement_on_the_way_rules_out_an_earlier_stage() {
    let chain = |removes: bool| {
        let mut set30 = vec![json!({ "rewardType": "questProgress", "rewardID": "q", "value": 30 })];
        if removes {
            set30.push(json!({ "rewardType": "removeQuestProgress", "rewardID": "q", "value": 30 }));
        }
        json!([
            { "id": "p30", "message": "Done.", "rewards": set30, "replies": [{ "text": "N", "nextPhraseID": "hub" }] },
            { "id": "hub", "message": "Hi.", "replies": [{ "text": "Again?", "nextPhraseID": "p20",
                "requires": [{ "requireType": "questProgress", "requireID": "q", "value": 30, "negate": true }] }] },
            { "id": "p20", "message": "Go.", "rewards": [{ "rewardType": "questProgress", "rewardID": "q", "value": 20 }] }
        ])
    };
    let quests = json!([{ "id": "q", "name": "Q", "showInLog": 1, "stages": stages(&[(20, false), (30, false)]) }]);
    let (ds, _) = build_dataset(game(json!([]), chain(false), quests.clone(), vec![]));
    assert_eq!(edges(quest(&ds, "q").1), BTreeSet::new());
    let (ds, _) = build_dataset(game(json!([]), chain(true), quests, vec![]));
    assert_eq!(edges(quest(&ds, "q").1), BTreeSet::from([(30, 20)]));
}

/// Two ways from a hub to the same reward: one rules the hub's stage out,
/// the other does not. The edge must not depend on the order of the replies.
#[test]
fn second_way_into_a_phrase_with_fewer_ruled_out_stages_is_examined() {
    let hub = |not_first: bool| {
        let ruled = json!({ "text": "Not yet?", "nextPhraseID": "site",
            "requires": [{ "requireType": "questProgress", "requireID": "q", "value": 10, "negate": true }] });
        let free = json!({ "text": "Go on.", "nextPhraseID": "site" });
        let replies = if not_first { json!([ruled, free]) } else { json!([free, ruled]) };
        json!([
            { "id": "hub", "message": "Hi.", "replies": replies,
              "rewards": [{ "rewardType": "questProgress", "rewardID": "q", "value": 10 }] },
            { "id": "site", "message": "Done.", "rewards": [{ "rewardType": "questProgress", "rewardID": "q", "value": 20 }] }
        ])
    };
    let quests = json!([{ "id": "q", "name": "Q", "showInLog": 1, "stages": stages(&[(10, false), (20, false)]) }]);
    for not_first in [true, false] {
        let (ds, _) = build_dataset(game(json!([]), hub(not_first), quests.clone(), vec![]));
        assert_eq!(edges(quest(&ds, "q").1), BTreeSet::from([(10, 20)]), "negated reply first: {not_first}");
    }
}

/// A selector never takes replies after one without requirements, so their
/// quest requirements do not involve the actor in the quest.
#[test]
fn actor_quests_ignore_replies_a_selector_never_takes() {
    let monsters = json!([{ "id": "guard", "name": "Guard", "phraseID": "guard" }]);
    let phrases = json!([
        { "id": "guard", "replies": [
            { "text": "", "nextPhraseID": "guard_a",
              "requires": [{ "requireType": "questProgress", "requireID": "a", "value": 10 }] },
            { "text": "", "nextPhraseID": "guard_plain" },
            { "text": "", "nextPhraseID": "guard_b",
              "requires": [{ "requireType": "questProgress", "requireID": "b", "value": 10 }] } ] },
        { "id": "guard_a", "message": "A." },
        { "id": "guard_plain", "message": "Move on." },
        { "id": "guard_b", "message": "B." }
    ]);
    let quests = json!([
        { "id": "a", "name": "A", "showInLog": 1, "stages": stages(&[(10, false)]) },
        { "id": "b", "name": "B", "showInLog": 1, "stages": stages(&[(10, false)]) }
    ]);
    let (ds, _) = build_dataset(game(monsters, phrases, quests, vec![]));
    assert_eq!(ds.actors[actor(&ds, "guard").index()].quests, [quest(&ds, "a").0]);
}

/// Lodar stands on his map, so a conversation with him can start at his
/// greeting. Topics reached from the greeting without a requirement have no
/// prerequisite, even though the greeting is also reached again after
/// another topic (a loop); and the requirements of a trade loop back to the
/// greeting are not needs of the quest.
#[test]
fn placed_actor_greeting_is_a_start_and_loops_add_nothing() {
    let monsters = json!([{ "id": "lodar", "name": "Lodar", "phraseID": "lodar_hub" }]);
    let phrases = json!([
        { "id": "lodar_hub", "message": "Yes?", "replies": [
            { "text": "Andor?", "nextPhraseID": "lodar_andor10" },
            { "text": "Hira'zinn?", "nextPhraseID": "lodar_andor20",
              "requires": [{ "requireType": "questProgress", "requireID": "andor", "value": 60 }] },
            { "text": "Trade bones.", "nextPhraseID": "lodar_trade",
              "requires": [{ "requireType": "inventoryRemove", "requireID": "gland", "value": 5 }] },
            { "text": "Rumours?", "nextPhraseID": "lodar_rumours" } ] },
        { "id": "lodar_andor10", "message": "He was here.",
          "rewards": [{ "rewardType": "questProgress", "rewardID": "andor", "value": 60 }],
          "replies": [{ "text": "N", "nextPhraseID": "lodar_hub" }] },
        { "id": "lodar_andor20", "message": "Help me.",
          "rewards": [{ "rewardType": "questProgress", "rewardID": "andor", "value": 70 }] },
        { "id": "lodar_trade", "message": "Thanks.", "replies": [{ "text": "N", "nextPhraseID": "lodar_hub" }] },
        { "id": "lodar_rumours", "message": "Rumours.",
          "rewards": [{ "rewardType": "questProgress", "rewardID": "andor", "value": 65 }] }
    ]);
    let quests = json!([{ "id": "andor", "name": "Andor", "showInLog": 1, "stages": stages(&[(1, false), (60, false), (65, false), (70, false)]) }]);
    let (ds, warnings) = build_dataset(game(
        monsters.clone(),
        phrases.clone(),
        quests.clone(),
        vec![map("lodar_map", &placed("lodar"))],
    ));
    let (_, andor) = quest(&ds, "andor");
    assert_eq!(edges(andor), BTreeSet::from([(60, 70)]));
    assert_eq!(node(andor, 70).needs, [], "the trade loop is not on the way");
    assert!(without_prerequisite(&warnings).contains(&("andor".to_string(), 65)));
    // Lodar is not placed anywhere: his greeting is only reached again from
    // his own topics, so the stage set before returning to it comes first.
    let (ds, _) = build_dataset(game(monsters, phrases, quests, vec![]));
    assert!(edges(quest(&ds, "andor").1).contains(&(60, 65)));
}

/// Needs are what every way to the stage requires: an optional detour
/// through a trade (Lodar's potion menu returns to his main menu) is not one.
#[test]
fn needs_are_common_to_every_way() {
    let monsters = json!([{ "id": "lodar", "name": "Lodar", "phraseID": "lodar" }]);
    let phrases = json!([
        { "id": "lodar", "message": "Yes?", "replies": [
            { "text": "Potions?", "nextPhraseID": "lodar_pots" },
            { "text": "Andor?", "nextPhraseID": "lodar_main",
              "requires": [{ "requireType": "questProgress", "requireID": "andor", "value": 61 }] } ] },
        { "id": "lodar_pots", "message": "Give me ingredients.", "replies": [
            { "text": "Here.", "nextPhraseID": "lodar_pots_done",
              "requires": [{ "requireType": "inventoryRemove", "requireID": "gland", "value": 5 }] } ] },
        { "id": "lodar_pots_done", "message": "Thanks.", "replies": [{ "text": "N", "nextPhraseID": "lodar_main" }] },
        { "id": "lodar_main", "message": "What else?", "replies": [
            { "text": "Hira'zinn?", "nextPhraseID": "lodar_andor16",
              "requires": [{ "requireType": "questProgress", "requireID": "loneford", "value": 54 }] } ] },
        { "id": "lodar_andor16", "message": "Help me.",
          "rewards": [{ "rewardType": "questProgress", "rewardID": "andor", "value": 70 }] }
    ]);
    let quests = json!([
        { "id": "andor", "name": "Andor", "showInLog": 1, "stages": stages(&[(61, false), (70, false)]) },
        { "id": "loneford", "name": "Loneford", "showInLog": 1, "stages": stages(&[(54, false)]) }
    ]);
    let (ds, _) = build_dataset(game(monsters, phrases, quests, vec![map("loneford", &placed("lodar"))]));
    let (loneford, _) = quest(&ds, "loneford");
    assert_eq!(node(quest(&ds, "andor").1, 70).needs, [Need::Quest { quest: loneford, progress: 54 }]);
}

#[test]
fn quest_starts_with_the_actor_granting_the_first_stage() {
    let monsters = json!([
        { "id": "mikhail", "name": "Mikhail", "phraseID": "mikhail_default" },
        { "id": "leonid", "name": "Leonid", "phraseID": "leonid1" }
    ]);
    let phrases = json!([
        { "id": "mikhail_default", "replies": [{ "text": "N", "nextPhraseID": "mikhail_andor1" }] },
        { "id": "mikhail_andor1", "rewards": [{ "rewardType": "questProgress", "rewardID": "andor", "value": 1 }] },
        { "id": "leonid1", "replies": [{ "text": "Andor?", "nextPhraseID": "leonid_andor",
            "requires": [{ "requireType": "questProgress", "requireID": "andor", "value": 1, "negate": true }] }] },
        { "id": "leonid_andor", "rewards": [{ "rewardType": "questProgress", "rewardID": "andor", "value": 10 }] }
    ]);
    let quests = json!([{ "id": "andor", "name": "Search for Andor", "showInLog": 1, "stages": stages(&[(1, false), (10, false)]) }]);
    let (ds, _) = build_dataset(game(monsters, phrases, quests, vec![]));
    let (andor_idx, andor) = quest(&ds, "andor");
    assert_eq!(andor.starts_with, Some(actor(&ds, "mikhail")));
    // Leonid sets a later stage, so the quest is one of his.
    assert_eq!(ds.actors[actor(&ds, "leonid").index()].quests, [andor_idx]);
}

/// `actorCondition` rewards: the value is the duration (magnitude 1), and
/// -99 removes the condition (a cure).
#[test]
fn dialogue_applies_and_cures_conditions() {
    let monsters = json!([{ "id": "healer", "name": "Healer", "phraseID": "healer_1" }]);
    let phrases = json!([
        { "id": "arulirmountain_trap_hole_1", "rewards": [{ "rewardType": "actorCondition", "rewardID": "bleeding_wound", "value": 7 }] },
        { "id": "healer_1", "rewards": [{ "rewardType": "actorCondition", "rewardID": "bleeding_wound", "value": -99 }] }
    ]);
    let (ds, _) = build_dataset(game(monsters, phrases, json!([]), vec![]));
    let c = ds.conditions.iter().find(|c| c.id == "bleeding_wound").unwrap();
    let trap = AppliedBy {
        by: Applier::Dialogue { actor: None, phrase: "arulirmountain_trap_hole_1".into() },
        trigger: Trigger::Dialogue,
        aim: Aim::Target,
        chance: 100.0,
        magnitude: 1,
        duration: 7,
    };
    assert_eq!(c.applied_by, [trap]);
    let cure = AppliedBy {
        by: Applier::Dialogue { actor: Some(actor(&ds, "healer")), phrase: "healer_1".into() },
        trigger: Trigger::Dialogue,
        aim: Aim::Target,
        chance: 100.0,
        magnitude: MAGNITUDE_REMOVE_ALL,
        duration: 0,
    };
    assert_eq!(c.cured_by, [cure]);
}

/// Duplicate phrase ids: the last copy in load order wins.
#[test]
fn duplicate_phrase_last_copy_wins() {
    let phrases = json!([
        { "id": "p", "rewards": [{ "rewardType": "questProgress", "rewardID": "q", "value": 20 }] },
        { "id": "a", "replies": [{ "text": "N", "nextPhraseID": "p",
            "requires": [{ "requireType": "questProgress", "requireID": "q", "value": 10 }] }] },
        { "id": "p", "rewards": [{ "rewardType": "questProgress", "rewardID": "q", "value": 30 }] }
    ]);
    let quests =
        json!([{ "id": "q", "name": "Q", "showInLog": 1, "stages": stages(&[(10, false), (20, false), (30, false)]) }]);
    let (ds, _) = build_dataset(game(json!([]), phrases, quests, vec![]));
    assert_eq!(edges(quest(&ds, "q").1), BTreeSet::from([(10, 30)]));
}

fn real_game() -> RawGame {
    let dir = std::env::var("DHAYAVAR_GAME_DIR").expect("set DHAYAVAR_GAME_DIR");
    load_raw(Path::new(&dir)).expect("real data loads")
}

/// Runs the whole build on real data, prints what the conversation stage
/// found and checks a few known facts.
#[test]
#[ignore = "needs DHAYAVAR_GAME_DIR pointing at a real game checkout"]
fn conversation_stage_on_real_data() {
    let raw = real_game();
    let start = std::time::Instant::now();
    let (ds, warnings) = build_dataset(raw);
    println!("build_dataset took {:?}", start.elapsed());

    let (_, andor) = quest(&ds, "andor");
    let from_72: BTreeSet<u32> = edges(andor).iter().filter(|e| e.0 == 72).map(|e| e.1).collect();
    assert_eq!(from_72, BTreeSet::from([80, 110, 128]));
    for id in ["andor", "leta"] {
        let q = quest(&ds, id).1;
        let ends: Vec<u32> = q.graph.endings().map(|n| n.progress).collect();
        println!("{id}: edges {:?} endings {ends:?}", edges(q));
    }
    let (_, leta) = quest(&ds, "leta");
    assert!(edges(leta).contains(&(25, 35)), "Oromir spawned by lying to Leta");
    assert_eq!(leta.graph.endings().count(), 2);

    let shown: Vec<&Quest> = ds.quests.iter().filter(|q| q.show_in_log).collect();
    let nodes: usize = ds.quests.iter().map(|q| q.graph.nodes.len()).sum();
    let edge_count: usize = ds.quests.iter().map(|q| q.graph.edges.len()).sum();
    let forks = ds
        .quests
        .iter()
        .filter(|q| (0..q.graph.nodes.len() as u32).any(|n| q.graph.edges.iter().filter(|e| e.0 == n).count() > 1))
        .count();
    let multi_end = ds.quests.iter().filter(|q| q.graph.endings().count() > 1).count();
    let started = shown.iter().filter(|q| q.starts_with.is_some()).count();
    println!(
        "quests={} shown={} nodes={nodes} edges={edge_count} with_forks={forks} multi_endings={multi_end} shown_with_starter={started}",
        ds.quests.len(),
        shown.len()
    );
    assert!(multi_end > 1);

    let no_incoming: usize = shown
        .iter()
        .map(|q| {
            let targets: BTreeSet<u32> = q.graph.edges.iter().map(|e| e.1).collect();
            (1..q.graph.nodes.len() as u32).filter(|n| !targets.contains(n)).count()
        })
        .sum();
    let backward: Vec<String> = ds
        .quests
        .iter()
        .flat_map(|q| edges(q).into_iter().filter(|e| e.0 > e.1).map(move |e| format!("{}:{}->{}", q.id, e.0, e.1)))
        .collect();
    println!("edges to a lower stage: {} {:?}", backward.len(), &backward[..backward.len().min(40)]);
    let needs: usize = ds.quests.iter().flat_map(|q| &q.graph.nodes).map(|n| n.needs.len()).sum();
    println!("shown stages after the first without incoming edge: {no_incoming}; needs recorded: {needs}");
    let mut by_needs: Vec<(usize, String)> = ds
        .quests
        .iter()
        .flat_map(|q| q.graph.nodes.iter().map(move |n| (n.needs.len(), format!("{}:{}", q.id, n.progress))))
        .collect();
    by_needs.sort_by(|a, b| b.cmp(a));
    println!("most needs: {:?}", &by_needs[..5]);
    let missing = without_prerequisite(&warnings);
    println!("StageWithoutPrerequisite: {}", missing.len());
    for (q, p) in &missing {
        println!("  no prerequisite: {q}:{p}");
    }
    let exempt: usize = shown
        .iter()
        .map(|q| {
            let targets: BTreeSet<u32> = q.graph.edges.iter().map(|e| e.1).collect();
            (1..q.graph.nodes.len())
                .filter(|&n| !targets.contains(&(n as u32)))
                .filter(|&n| q.graph.nodes[n].needs.iter().any(|x| matches!(x, Need::Quest { .. })))
                .count()
        })
        .sum();
    let cut = warnings.iter().filter(|w| matches!(w, Warning::StageWalkCut { .. })).count();
    println!("exempt via Need::Quest: {exempt}; walks cut at MAX_CHAIN: {cut}");
    assert!(missing.len() < 330, "{} stages without prerequisite", missing.len());

    let hostile_self =
        ds.actors.iter().enumerate().filter(|(i, a)| a.can_turn_hostile.contains(&ActorIdx(*i as u32))).count();
    let hostile_any = ds.actors.iter().filter(|a| !a.can_turn_hostile.is_empty()).count();
    let npc_hostile = ds.actors.iter().filter(|a| a.kind() == ActorKind::Npc && !a.can_turn_hostile.is_empty()).count();
    let no_stats: Vec<&Warning> =
        warnings.iter().filter(|w| matches!(w, Warning::HostileWithoutStats { .. })).collect();
    println!("hostile: any={hostile_any} links_itself={hostile_self} npcs={npc_hostile} without_stats={no_stats:?}");
    let leta = actor(&ds, "leta");
    let names: Vec<&str> =
        ds.actors[leta.index()].can_turn_hostile.iter().map(|a| ds.actors[a.index()].id.as_str()).collect();
    println!("leta can turn hostile: {names:?}");
    assert!(names.contains(&"crossglen_dark_spirit"));

    let given: usize = ds.items.iter().map(|i| i.given_by_quests.len()).sum();
    let items_given = ds.items.iter().filter(|i| !i.given_by_quests.is_empty()).count();
    let dialogue = |list: &[AppliedBy]| list.iter().filter(|a| matches!(a.by, Applier::Dialogue { .. })).count();
    let applied: usize = ds.conditions.iter().map(|c| dialogue(&c.applied_by)).sum();
    let cured: usize = ds.conditions.iter().map(|c| dialogue(&c.cured_by)).sum();
    let with_quests = ds.actors.iter().filter(|a| !a.quests.is_empty()).count();
    println!("given_by_quests={given} items={items_given} dialogue applied_by={applied} cured_by={cured} actors_with_quests={with_quests}");
    assert!(given > 0 && applied > 0);

    let mut kinds = std::collections::BTreeMap::<String, usize>::new();
    for w in &warnings {
        let s = match w {
            Warning::UnresolvedRef { from_kind, to_kind, .. } => format!("UnresolvedRef({from_kind}->{to_kind})"),
            _ => format!("{w:?}").split([' ', '{', '(']).next().unwrap().to_string(),
        };
        *kinds.entry(s).or_default() += 1;
    }
    println!("warnings by kind: {kinds:?}");
}
