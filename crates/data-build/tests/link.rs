use dhayavar_data_build::link::link;
use dhayavar_data_build::load::load_raw;
use dhayavar_data_build::pipeline::build_dataset;
use dhayavar_data_build::raw::*;
use dhayavar_data_build::warnings::Warning;
use dhayavar_model::*;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

/// Parses records with the real raw deserializers and stamps a source file.
fn records<T: DeserializeOwned + Sourced>(kind: &str, v: Value) -> Vec<T> {
    let mut out: Vec<T> = serde_json::from_value(v).expect("valid raw JSON");
    for r in &mut out {
        r.set_source(format!("raw/{kind}_test.json"));
    }
    out
}

/// A small, real-looking game: two monsters with drops and effects, a
/// merchant, an NPC whose droplist is only gold, and an NPC without droplist.
fn world() -> RawGame {
    RawGame {
        item_categories: records("itemcategories", json!([
            { "id": "dagger", "name": "Dagger", "actionType": "equip", "size": "light", "inventorySlot": "weapon" },
            { "id": "pot", "name": "Potion", "actionType": "use", "size": "none" },
            { "id": "ring", "name": "Ring", "actionType": "equip", "size": "none", "inventorySlot": "leftring" },
            { "id": "other", "name": "Other", "size": "none" }
        ])),
        actor_conditions: records("actorconditions", json!([
            { "id": "bleeding_wound", "name": "Bleeding wound", "iconID": "actorconditions_1:30", "category": "blood",
              "isStacking": 1, "roundEffect": { "increaseCurrentHP": { "min": -1, "max": -1 } } },
            { "id": "bless", "name": "Bless", "iconID": "actorconditions_1:41", "category": "spiritual",
              "isPositive": 1, "isStacking": 1, "abilityEffect": { "increaseAttackChance": 5 } },
            { "id": "poison_weak", "name": "Weak Poison", "iconID": "actorconditions_1:60", "category": "blood",
              "roundEffect": { "increaseCurrentHP": { "min": -1, "max": -1 } } }
        ])),
        items: records("itemlist", json!([
            { "id": "gold", "name": "Gold coins", "iconID": "items_misc:42", "category": "other", "baseMarketCost": 1 },
            { "id": "bone", "name": "Bone", "iconID": "items_misc:44", "category": "other", "baseMarketCost": 3 },
            { "id": "dagger_barbed", "name": "Barbed dagger", "iconID": "items_weapons:17", "displaytype": "extraordinary",
              "hasManualPrice": 1, "baseMarketCost": 120, "category": "dagger",
              "equipEffect": { "increaseAttackCost": 4, "increaseAttackChance": 15, "setNonWeaponDamageModifier": 107 },
              "hitEffect": { "conditionsTarget": [
                  { "condition": "bleeding_wound", "magnitude": 1, "duration": 5, "chance": "50" } ] } },
            { "id": "ring_blessing", "name": "Ring of blessing", "iconID": "items_jewelry:0", "baseMarketCost": 250,
              "category": "ring", "equipEffect": { "addedConditions": [ { "condition": "bless", "magnitude": 1 } ] } }
        ])),
        monsters: records("monsterlist", json!([
            { "id": "wolf", "name": "Wolf", "iconID": "monsters_dogs:0", "maxHP": 20, "maxAP": 10, "moveCost": 5,
              "attackChance": 60, "attackCost": 5, "attackDamage": { "min": 1, "max": 4 }, "monsterClass": "animal",
              "droplistID": "wolf",
              "hitEffect": { "conditionsTarget": [
                  { "condition": "bleeding_wound", "magnitude": 2, "duration": 3, "chance": "25" } ] },
              "hitReceivedEffect": { "conditionsSource": [
                  { "condition": "bless", "magnitude": 1, "duration": 2, "chance": "1/10" } ] },
              "deathEffect": { "conditionsSource": [
                  { "condition": "poison_weak", "magnitude": 1, "duration": 4, "chance": "70" } ] } },
            { "id": "boar", "name": "Boar", "iconID": "monsters_animals:2", "maxHP": 30, "attackChance": 50, "droplistID": "boar" },
            { "id": "gruil", "name": "Gruil", "iconID": "monsters_rogue1:0", "monsterClass": "humanoid", "droplistID": "shop_gruil" },
            { "id": "guard", "name": "Guard", "iconID": "monsters_men:0", "droplistID": "gold_only" },
            { "id": "villager", "name": "Villager", "iconID": "monsters_men:1", "phraseID": "villager" }
        ])),
        droplists: records("droplists", json!([
            { "id": "wolf", "items": [
                { "itemID": "gold", "chance": "70", "quantity": { "min": 3, "max": 19 } },
                { "itemID": "bone", "chance": "50", "quantity": { "min": 1, "max": 2 } } ] },
            { "id": "boar", "items": [ { "itemID": "bone", "chance": "1/10", "quantity": { "min": 1, "max": 1 } } ] },
            { "id": "shop_gruil", "items": [
                { "itemID": "dagger_barbed", "chance": "100", "quantity": { "min": 1, "max": 1 } },
                { "itemID": "bone", "chance": "100", "quantity": { "min": 5, "max": 5 } } ] },
            { "id": "gold_only", "items": [ { "itemID": "gold", "chance": "100", "quantity": { "min": 10, "max": 20 } } ] }
        ])),
        quests: records("questlist", json!([
            { "id": "bonemeal", "name": "Bonemeal", "showInLog": 1, "stages": [
                { "progress": 10, "logText": "Find bones.", "rewardExperience": 100 },
                { "progress": 100, "logText": "Done.", "finishesQuest": 1 } ] },
            { "id": "base_nondisplay", "name": "base_nondisplay", "showInLog": 1, "stages": [
                { "progress": 1, "logText": "Developers Debug Version active" } ] }
        ])),
        ..RawGame::default()
    }
}

fn item<'a>(ds: &'a Dataset, id: &str) -> (ItemIdx, &'a Item) {
    let i = ds.items.iter().position(|x| x.id == id).unwrap_or_else(|| panic!("item {id}"));
    (ItemIdx(i as u32), &ds.items[i])
}

fn actor<'a>(ds: &'a Dataset, id: &str) -> (ActorIdx, &'a Actor) {
    let i = ds.actors.iter().position(|x| x.id == id).unwrap_or_else(|| panic!("actor {id}"));
    (ActorIdx(i as u32), &ds.actors[i])
}

fn condition<'a>(ds: &'a Dataset, id: &str) -> &'a Condition {
    ds.conditions.iter().find(|x| x.id == id).unwrap_or_else(|| panic!("condition {id}"))
}

fn droplist_idx(ds: &Dataset, id: &str) -> DroplistIdx {
    DroplistIdx(ds.droplists.iter().position(|x| x.id == id).unwrap() as u32)
}

#[test]
fn a_quest_named_after_its_id_is_not_shown_even_if_the_game_flags_it() {
    let (ds, _) = link(&world());
    let show = |id: &str| ds.quests.iter().find(|q| q.id == id).unwrap().show_in_log;
    assert!(show("bonemeal"));
    assert!(!show("base_nondisplay"), "the debug marker has showInLog 1 but no real name");
}

#[test]
fn item_lists_every_monster_that_drops_it() {
    let (ds, warnings) = link(&world());
    assert!(warnings.is_empty(), "{warnings:?}");
    let (wolf, _) = actor(&ds, "wolf");
    let (boar, _) = actor(&ds, "boar");
    let (gruil, _) = actor(&ds, "gruil");
    let (_, bone) = item(&ds, "bone");
    assert_eq!(
        bone.dropped_by,
        [
            DropRef { actor: wolf, droplist: droplist_idx(&ds, "wolf"), chance: 50.0, qty_min: 1, qty_max: 2 },
            DropRef { actor: boar, droplist: droplist_idx(&ds, "boar"), chance: 10.0, qty_min: 1, qty_max: 1 },
        ]
    );
    assert_eq!(bone.sold_by, [gruil], "the merchant sells it, it does not drop it");

    // The monster side: its droplist resolves to the same entries.
    let (_, wolf_actor) = actor(&ds, "wolf");
    let dl = &ds.droplists[wolf_actor.droplist.unwrap().index()];
    let entries: Vec<(&str, f32, u32, u32)> =
        dl.entries.iter().map(|e| (ds.items[e.item.index()].id.as_str(), e.chance, e.qty_min, e.qty_max)).collect();
    assert_eq!(entries, [("gold", 70.0, 3, 19), ("bone", 50.0, 1, 2)]);
    assert_eq!(wolf_actor.kind(), ActorKind::Monster);
}

#[test]
fn condition_applied_by_records_trigger_target_chance_duration() {
    let (ds, _) = link(&world());
    let (dagger, _) = item(&ds, "dagger_barbed");
    let (ring, _) = item(&ds, "ring_blessing");
    let (wolf, _) = actor(&ds, "wolf");
    let entry = |by, trigger, aim, chance, magnitude, duration| AppliedBy { by, trigger, aim, chance, magnitude, duration };

    assert_eq!(
        condition(&ds, "bleeding_wound").applied_by,
        [
            entry(Applier::Item(dagger), Trigger::Hit, Aim::Target, 50.0, 1, 5),
            entry(Applier::Actor(wolf), Trigger::Hit, Aim::Target, 25.0, 2, 3),
        ]
    );
    assert_eq!(
        condition(&ds, "bless").applied_by,
        [
            entry(Applier::Item(ring), Trigger::Equip, Aim::Source, 100.0, 1, 0),
            entry(Applier::Actor(wolf), Trigger::HitReceived, Aim::Source, 10.0, 1, 2),
        ]
    );
    assert_eq!(
        condition(&ds, "poison_weak").applied_by,
        [entry(Applier::Actor(wolf), Trigger::Death, Aim::Source, 70.0, 1, 4)]
    );

    // The same data also lands on the item and actor effects.
    let (_, dagger_item) = item(&ds, "dagger_barbed");
    let hit = dagger_item.effects.hit.as_ref().unwrap();
    assert_eq!(hit.conditions_target.len(), 1);
    assert_eq!(ds.conditions[hit.conditions_target[0].condition.index()].id, "bleeding_wound");
    assert_eq!(dagger_item.effects.equip.as_ref().unwrap().stats.non_weapon_damage_modifier, 107);
    let wolf_actor = &ds.actors[wolf.index()];
    assert_eq!(wolf_actor.effects.death.as_ref().unwrap().conditions_source[0].duration, 4);
}

#[test]
fn clearing_entries_become_cured_by() {
    let mut raw = world();
    raw.items.extend(records::<RawItem>("itemlist", json!([
        // Explicit remove-all magnitude, no duration: a cure.
        { "id": "pot_antidote", "name": "Antidote", "category": "pot",
          "useEffect": { "conditionsSource": [ { "condition": "poison_weak", "magnitude": -99, "chance": "100" } ] } },
        // No magnitude at all: the game's default is remove-all, also a cure.
        { "id": "bandage", "name": "Bandage", "category": "pot",
          "useEffect": { "conditionsSource": [ { "condition": "bleeding_wound", "chance": "90" } ] } },
        // Remove-all with a duration: immunity for 5 rounds, not a cure.
        { "id": "pot_ward", "name": "Warding potion", "category": "pot",
          "useEffect": { "conditionsSource": [ { "condition": "poison_weak", "magnitude": -99, "duration": 5, "chance": "100" } ] } },
        // Remove-all while equipped: immunity, not a cure.
        { "id": "ring_antipoison", "name": "Ring of antipoison", "category": "ring",
          "equipEffect": { "addedConditions": [ { "condition": "poison_weak", "magnitude": -99 } ] } }
    ])));
    let (ds, warnings) = link(&raw);
    assert!(warnings.is_empty(), "{warnings:?}");
    let (antidote, _) = item(&ds, "pot_antidote");
    let (bandage, _) = item(&ds, "bandage");
    let (ward, _) = item(&ds, "pot_ward");
    let (ring, _) = item(&ds, "ring_antipoison");
    let (wolf, _) = actor(&ds, "wolf");

    let poison = condition(&ds, "poison_weak");
    assert_eq!(
        poison.cured_by,
        [AppliedBy { by: Applier::Item(antidote), trigger: Trigger::Use, aim: Aim::Source, chance: 100.0, magnitude: MAGNITUDE_REMOVE_ALL, duration: 0 }]
    );
    let applied: Vec<&Applier> = poison.applied_by.iter().map(|a| &a.by).collect();
    assert_eq!(applied, [&Applier::Item(ward), &Applier::Item(ring), &Applier::Actor(wolf)]);
    assert!(poison.applied_by[0].is_immunity() && poison.applied_by[1].is_immunity());

    let bleeding = condition(&ds, "bleeding_wound");
    assert_eq!(bleeding.cured_by.len(), 1);
    assert_eq!(bleeding.cured_by[0].by, Applier::Item(bandage));
    assert_eq!(bleeding.cured_by[0].chance, 90.0);
    assert!(bleeding.applied_by.iter().all(|a| !a.is_cure()));
}

#[test]
fn npc_without_droplist_has_no_shop() {
    let (ds, _) = link(&world());
    let (_, villager) = actor(&ds, "villager");
    assert_eq!(villager.kind(), ActorKind::Npc);
    assert_eq!(villager.droplist, None);
    assert!(villager.shop.is_empty());

    // Only gold is not a shop (the old `isMerchant`), but the droplist is kept.
    let (_, guard) = actor(&ds, "guard");
    assert!(guard.shop.is_empty());
    assert!(guard.droplist.is_some());

    // A monster never has a shop, whatever it drops.
    assert!(actor(&ds, "wolf").1.shop.is_empty());

    // A merchant lists its droplist items with what the player pays and gets.
    let (_, gruil) = actor(&ds, "gruil");
    let (dagger, _) = item(&ds, "dagger_barbed");
    let (bone, _) = item(&ds, "bone");
    let stock: Vec<(ItemIdx, u32, u32)> = gruil.shop.iter().map(|s| (s.item, s.price, s.sell)).collect();
    // The barbed dagger has a manual price of 120 (+15% / -15%); the bone's file price
    // of 3 is ignored (no `hasManualPrice`) in favour of the formula's minimum of 1.
    assert_eq!(stock, [(dagger, 138, 102), (bone, 1, 1)]);
}

#[test]
fn unresolved_droplist_id_warns_and_does_not_panic() {
    let mut raw = world();
    raw.monsters.extend(records::<RawMonster>("monsterlist", json!([
        { "id": "ghost", "name": "Ghost", "maxHP": 5, "droplistID": "no_such_droplist" }
    ])));
    raw.droplists.extend(records::<RawDroplist>("droplists", json!([
        { "id": "odd", "items": [ { "itemID": "no_such_item", "chance": "5" }, { "itemID": "bone", "chance": "often" } ] }
    ])));
    raw.items.extend(records::<RawItem>("itemlist", json!([
        { "id": "mystery", "name": "Mystery", "category": "no_such_category",
          "hitEffect": { "conditionsTarget": [ { "condition": "no_such_condition", "magnitude": 1, "chance": "5" } ] } }
    ])));

    let (ds, warnings) = link(&raw);

    let unresolved = |from_kind, from_id: &str, to_kind, to_id: &str| Warning::UnresolvedRef {
        from_kind,
        from_id: from_id.into(),
        to_kind,
        to_id: to_id.into(),
    };
    assert!(warnings.contains(&unresolved("monster", "ghost", "droplist", "no_such_droplist")), "{warnings:?}");
    assert!(warnings.contains(&unresolved("droplist", "odd", "item", "no_such_item")), "{warnings:?}");
    assert!(warnings.contains(&unresolved("item", "mystery", "item_category", "no_such_category")), "{warnings:?}");
    assert!(warnings.contains(&unresolved("item", "mystery", "actor_condition", "no_such_condition")), "{warnings:?}");
    assert!(
        warnings.contains(&Warning::InvalidChance { from_kind: "droplist", from_id: "odd".into(), chance: "often".into() }),
        "{warnings:?}"
    );
    assert_eq!(warnings.len(), 5, "{warnings:?}");

    assert_eq!(actor(&ds, "ghost").1.droplist, None);
    let odd = &ds.droplists[droplist_idx(&ds, "odd").index()];
    assert_eq!(odd.entries.len(), 1, "the missing item is skipped, the rest kept");
    assert_eq!(odd.entries[0].chance, 0.0);
    assert!(item(&ds, "mystery").1.effects.hit.as_ref().unwrap().conditions_target.is_empty());
}

#[test]
fn later_duplicate_wins_and_earlier_is_dropped() {
    let mut raw = world();
    let mut later: Vec<RawItem> = records("itemlist", json!([
        { "id": "bone", "name": "Old bone", "category": "other", "hasManualPrice": 1, "baseMarketCost": 4 }
    ]));
    later[0].source = "raw/itemlist_v070.json".into();
    raw.items.extend(later);
    let dup = Warning::DuplicateId {
        kind: "item",
        id: "bone".into(),
        files: vec!["raw/itemlist_test.json".into(), "raw/itemlist_v070.json".into()],
    };
    raw.warnings.push(dup.clone());

    let (ds, warnings) = link(&raw);

    let bones: Vec<&Item> = ds.items.iter().filter(|i| i.id == "bone").collect();
    assert_eq!(bones.len(), 1);
    assert_eq!((bones[0].name.as_str(), bones[0].base_price), ("Old bone", 4));
    // Links point at the surviving copy.
    assert_eq!(bones[0].dropped_by.len(), 2);
    assert_eq!(warnings, [dup]);
}

#[test]
fn shop_sell_price_uses_cost_formula() {
    let mut raw = world();
    raw.items.extend(records::<RawItem>("itemlist", json!([
        { "id": "seven", "name": "Seven", "category": "other", "hasManualPrice": 1, "baseMarketCost": 7 },
        { "id": "hundred", "name": "Hundred", "category": "other", "hasManualPrice": 1, "baseMarketCost": 100 },
        // Computed: 1325 * 2 (damage resistance) + 28 * 3 + 3 * 3^2.5 (block chance) = 2650 + 84 + 46 = 2780.
        { "id": "shield", "name": "Shield", "category": "other",
          "equipEffect": { "increaseDamageResistance": 2, "increaseBlockChance": 3 } }
    ])));
    raw.droplists.extend(records::<RawDroplist>("droplists", json!([
        { "id": "shop_wares", "items": [
            { "itemID": "seven", "chance": "100" }, { "itemID": "hundred", "chance": "100" },
            { "itemID": "shield", "chance": "100" } ] }
    ])));
    raw.monsters.extend(records::<RawMonster>("monsterlist", json!([
        { "id": "trader", "name": "Trader", "droplistID": "shop_wares" }
    ])));
    let (ds, _) = link(&raw);
    let (_, trader) = actor(&ds, "trader");
    let prices: Vec<(&str, u32, u32)> =
        trader.shop.iter().map(|s| (ds.items[s.item.index()].id.as_str(), s.price, s.sell)).collect();
    // 7: +trunc(1.05) = 8, -trunc(1.05) = 6; 100: 115 / 85; 2780: +417 / -417.
    assert_eq!(prices, [("seven", 8, 6), ("hundred", 115, 85), ("shield", 3197, 2363)]);
    // The item keeps the undecorated game price.
    assert_eq!(item(&ds, "shield").1.base_price, 2780);
}

#[test]
fn actors_get_their_experience_from_the_formula() {
    let (ds, _) = link(&world());
    // 2 attacks * 0.6 * 2.5 damage = 3; (3 * 3 + 20) * 0.7 = 20.3 -> 21; +50 for the bleeding hit.
    assert_eq!(actor(&ds, "wolf").1.exp, 71);
    // No attack cost: the old site computes NaN, we store 0.
    assert_eq!(actor(&ds, "villager").1.exp, 0);
}

/// A copy of the fixture game with an extra conversation file that repeats
/// three phrase ids (the real data has hundreds of these).
#[test]
fn phrase_duplicates_collapse_to_one_warning() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/game");
    let tmp = tempfile::tempdir().unwrap();
    copy_dir(&fixture, tmp.path());
    let res = tmp.path().join("AndorsTrail/res");
    fs::write(
        res.join("raw/conversationlist_agthor_2.json"),
        json!([
            { "id": "agthor", "message": "Move along." },
            { "id": "agthor0", "message": "Move along, I said." },
            { "id": "agthor_y1", "message": "You again?" }
        ])
        .to_string(),
    )
    .unwrap();
    let xml = res.join("values/loadresources.xml");
    let text = fs::read_to_string(&xml).unwrap().replace(
        "<item>@raw/conversationlist_agthor</item>",
        "<item>@raw/conversationlist_agthor</item>\n        <item>@raw/conversationlist_agthor_2</item>",
    );
    fs::write(&xml, text).unwrap();

    let raw = load_raw(tmp.path()).unwrap();
    let phrase_dups = raw.warnings.iter().filter(|w| matches!(w, Warning::DuplicateId { kind: "phrase", .. })).count();
    assert_eq!(phrase_dups, 3, "precondition: the loader reports each id");

    let (_, warnings) = build_dataset(raw);
    assert!(!warnings.iter().any(|w| matches!(w, Warning::DuplicateId { kind: "phrase", .. })), "{warnings:?}");
    assert_eq!(warnings.iter().filter(|w| matches!(w, Warning::DuplicatePhrases { .. })).count(), 1);
    assert!(warnings.contains(&Warning::DuplicatePhrases { count: 3 }));
    // The fixture's duplicate monster stays a separate, per-id warning.
    assert!(warnings.iter().any(|w| matches!(w, Warning::DuplicateId { kind: "monster", .. })));
}

#[test]
fn dataset_with_links_roundtrips_through_postcard() {
    let (ds, _) = build_dataset(world());
    assert!(!ds.items.is_empty() && !ds.actors.is_empty() && !ds.conditions.is_empty() && !ds.quests.is_empty());
    assert!(ds.items.iter().any(|i| !i.dropped_by.is_empty()));
    assert!(ds.conditions.iter().any(|c| !c.applied_by.is_empty()));
    assert!(ds.actors.iter().any(|a| !a.shop.is_empty()));
    let back = Dataset::from_bytes(&ds.to_bytes()).unwrap();
    assert_eq!(back, ds.core);

    // The trimmed fixture game (full of references to records it lacks) links without panicking.
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/game");
    let (fixture_ds, _) = build_dataset(load_raw(&fixture).unwrap());
    assert_eq!(Dataset::from_bytes(&fixture_ds.to_bytes()).unwrap(), fixture_ds.core);
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dest = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &dest);
        } else {
            fs::copy(e.path(), dest).unwrap();
        }
    }
}

/// Links a real checkout given by `DHAYAVAR_GAME_DIR` and prints a summary.
#[test]
#[ignore = "needs DHAYAVAR_GAME_DIR pointing at a real game checkout"]
fn links_real_game_data() {
    let dir = std::env::var("DHAYAVAR_GAME_DIR").expect("set DHAYAVAR_GAME_DIR");
    let (ds, warnings) = build_dataset(load_raw(Path::new(&dir)).expect("real data loads"));
    let monsters = ds.actors.iter().filter(|a| a.kind() == ActorKind::Monster).count();
    println!(
        "items={} categories={} actors={} monsters={} npcs={} conditions={} droplists={} quests={}",
        ds.items.len(),
        ds.categories.len(),
        ds.actors.len(),
        monsters,
        ds.actors.len() - monsters,
        ds.conditions.len(),
        ds.droplists.len(),
        ds.quests.len()
    );
    let mut by_kind = std::collections::BTreeMap::<String, usize>::new();
    for w in &warnings {
        let debug = format!("{w:?}");
        let kind = match w {
            Warning::DuplicateId { kind, .. } => format!("DuplicateId/{kind}"),
            Warning::UnresolvedRef { from_kind, to_kind, .. } => format!("UnresolvedRef/{from_kind}->{to_kind}"),
            _ => debug.split([' ', '{']).next().unwrap().to_string(),
        };
        *by_kind.entry(kind).or_default() += 1;
    }
    println!("warnings={} {by_kind:?}", warnings.len());
    for w in warnings.iter().filter(|w| !matches!(w, Warning::DuplicateId { .. })) {
        println!("warning: {w}");
    }
    println!("blob bytes={}", ds.to_bytes().len());
    assert_eq!(Dataset::from_bytes(&ds.to_bytes()).unwrap(), ds.core);
}

/// End to end: the linked real data (raw JSON through `link`, including its
/// rounding and clamping) carries the same prices and experience as the old
/// site's calculators, recorded in the game-logic vectors. Regenerate the
/// vectors from the same checkout (see `docs/research/gen-vectors.mjs`).
#[test]
#[ignore = "needs DHAYAVAR_GAME_DIR pointing at the game checkout the vectors were generated from"]
fn real_data_prices_and_exp_match_old_site_vectors() {
    let dir = std::env::var("DHAYAVAR_GAME_DIR").expect("set DHAYAVAR_GAME_DIR");
    let (ds, _) = link(&load_raw(Path::new(&dir)).expect("real data loads"));
    let cost: Vec<Value> = serde_json::from_str(include_str!("../../game-logic/tests/vectors/cost.json")).unwrap();
    let exp: Vec<Value> = serde_json::from_str(include_str!("../../game-logic/tests/vectors/exp.json")).unwrap();
    assert_eq!((ds.items.len(), ds.actors.len()), (cost.len(), exp.len()));
    for v in &cost {
        let id = v["id"].as_str().unwrap();
        let want = v["x"].as_u64().unwrap_or(0) as u32;
        assert_eq!(item(&ds, id).1.base_price, want, "item {id}");
    }
    for v in &exp {
        let id = v["id"].as_str().unwrap();
        let want = v["x"].as_u64().unwrap_or(0) as u32;
        assert_eq!(actor(&ds, id).1.exp, want, "monster {id}");
    }
    // Every shop entry is the base price with the merchant modifiers.
    for a in &ds.actors {
        for s in &a.shop {
            let base = ds.items[s.item.index()].base_price;
            assert_eq!((s.price, s.sell), (base + base * 15 / 100, base - base * 15 / 100), "{} sells item {}", a.id, s.item.index());
        }
    }
    let shown: Vec<_> = ["club3", "hammer1", "venomfang_dagger"]
        .iter()
        .map(|id| {
            let b = item(&ds, id).1.base_price;
            (*id, b, b + b * 15 / 100, b - b * 15 / 100)
        })
        .collect();
    println!("items (id, base, price, sell): {shown:?}");
    println!("exp: tiny_rat={} scylla_c1={}", actor(&ds, "tiny_rat").1.exp, actor(&ds, "scylla_c1").1.exp);
}

#[test]
fn skill_grants_are_one_record_per_skill_increase_reward() {
    let raw = RawGame {
        phrases: records("conversationlist", json!([
            { "id": "first", "rewards": [ { "rewardType": "skillIncrease", "rewardID": "weaponProficiencyDagger", "value": 1 } ] },
            { "id": "second", "rewards": [
                { "rewardType": "skillIncrease", "rewardID": "weaponProficiencyDagger", "value": 1 },
                { "rewardType": "questProgress", "rewardID": "dodge", "value": 5 } ] },
            // two skills in one phrase, and one skill twice in one phrase: each reward needs its own id
            { "id": "both", "rewards": [
                { "rewardType": "skillIncrease", "rewardID": "barter" },
                { "rewardType": "skillIncrease", "rewardID": "coinfinder" } ] },
            { "id": "twice", "rewards": [
                { "rewardType": "skillIncrease", "rewardID": "dodge", "value": 1 },
                { "rewardType": "skillIncrease", "rewardID": "dodge", "value": 1 },
                { "rewardType": "skillIncrease", "rewardID": "fortitude" } ] },
            // defined twice: the later definition replaces the first, so it counts once
            { "id": "again", "rewards": [ { "rewardType": "skillIncrease", "rewardID": "evasion", "value": 1 } ] },
            { "id": "again", "rewards": [ { "rewardType": "skillIncrease", "rewardID": "evasion", "value": 1 } ] }
        ])),
        ..world()
    };
    let (built, _) = build_dataset(raw);
    let grants: Vec<_> = built.skill_grants.iter().map(|g| (g.id.as_str(), g.skill.as_str())).collect();
    assert_eq!(
        grants,
        vec![
            ("first", "weaponProficiencyDagger"),
            ("second", "weaponProficiencyDagger"),
            ("both:barter", "barter"),
            ("both:coinfinder", "coinfinder"),
            ("twice:dodge", "dodge"),
            ("twice:dodge#2", "dodge"),
            ("twice:fortitude", "fortitude"),
            ("again", "evasion"),
        ]
    );
    let ids: std::collections::HashSet<_> = built.skill_grants.iter().map(|g| &g.id).collect();
    assert_eq!(ids.len(), built.skill_grants.len(), "ids are unique");
}

#[test]
fn a_skill_grant_names_the_actors_whose_conversation_reaches_it() {
    let mut raw = world();
    raw.monsters = records("monsterlist", json!([
        { "id": "teacher", "name": "Teacher", "iconID": "monsters_men:0", "phraseID": "teach_1" },
        { "id": "stranger", "name": "Stranger", "iconID": "monsters_men:1" }
    ]));
    raw.phrases = records("conversationlist", json!([
        { "id": "teach_1", "message": "Learn.", "replies": [ { "text": "Yes", "nextPhraseID": "teach_2" } ] },
        { "id": "teach_2", "rewards": [ { "rewardType": "skillIncrease", "rewardID": "dodge", "value": 1 } ] },
        { "id": "sign_reward", "rewards": [ { "rewardType": "skillIncrease", "rewardID": "speed", "value": 1 } ] }
    ]));
    let (built, _) = build_dataset(raw);
    let by_skill = |skill: &str| built.skill_grants.iter().find(|g| g.skill == skill).unwrap();
    let teacher = built.actors.iter().position(|a| a.id == "teacher").unwrap() as u32;
    assert_eq!(by_skill("dodge").givers, vec![ActorIdx(teacher)]);
    assert!(by_skill("speed").givers.is_empty(), "started by a map script or sign, if at all");
}
