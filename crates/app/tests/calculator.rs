#![cfg(target_arch = "wasm32")]
//! Browser tests for the Calculator page: the Build tab and its pinned Results card.

use dhayavar_app::spoiler::ACK_KEY;
use dhayavar_app::{data, App};
use dhayavar_model::{Condition, Actor, ActorEffects, ActorIdx, Dataset, Effect, EffectSet, Item, ItemCategory, SkillGrant, StatChanges};
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::task::tick;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;
use web_sys::HtmlElement;

wasm_bindgen_test_configure!(run_in_browser);

struct Page {
    host: HtmlElement,
    mount: Option<Box<dyn std::any::Any>>,
}

impl Drop for Page {
    fn drop(&mut self) {
        self.mount.take();
        self.host.remove();
        set_path("/");
    }
}

impl Page {
    fn q(&self, selector: &str) -> Option<HtmlElement> {
        self.host.query_selector(selector).unwrap().map(|e| e.unchecked_into())
    }
    fn text(&self, selector: &str) -> String {
        self.q(selector).and_then(|e| e.text_content()).unwrap_or_default()
    }
    async fn click(&self, selector: &str) {
        self.q(selector).unwrap_or_else(|| panic!("no element {selector}")).click();
        for _ in 0..2 {
            tick().await;
        }
    }
}

fn set_path(path: &str) {
    window().history().unwrap().replace_state_with_url(&JsValue::NULL, "", Some(path)).unwrap();
}

fn location_search() -> String {
    window().location().search().unwrap()
}

fn actor(id: &str, name: &str, hp: u32, attack_chance: u32, dr: u32) -> Actor {
    Actor {
        id: id.into(), name: name.into(), icon: None, max_hp: hp, max_ap: 0, attack_chance, attack_cost: 5, damage_min: 1, damage_max: 2,
        block_chance: 0, damage_resistance: dr, critical_chance: 0, critical_multiplier: 0.0, move_cost: 10, exp: 1, unique: false,
        faction: String::new(), monster_class: String::new(), effects: ActorEffects::default(), droplist: None, shop: vec![], locations: vec![],
        quests: vec![], can_turn_hostile: vec![], friendly: false,
    }
}

fn weapon(id: &str, dmg: (i32, i32)) -> Item {
    let equip = Effect { stats: StatChanges { damage_min: dmg.0, damage_max: dmg.1, attack_cost: 5, ..Default::default() }, ..Default::default() };
    Item {
        id: id.into(), name: id.into(), icon: None, description: String::new(), category: "sword".into(), base_price: 0, is_weapon: true,
        display_type: String::new(), has_manual_price: false, effects: EffectSet { equip: Some(equip), ..Default::default() },
        dropped_by: vec![], sold_by: vec![], given_by_quests: vec![],
    }
}

fn test_dataset() -> Dataset {
    let mut ds = Dataset { version: "9.9.9".into(), ..Default::default() };
    ds.categories = vec![ItemCategory { id: "sword".into(), name: "Sword".into(), inventory_slot: Some("weapon".into()), size: "std".into(), action_type: String::new() }];
    ds.items = vec![weapon("sword_a", (2, 4)), weapon("sword_b", (8, 10))];
    ds.actors = vec![actor("rat", "Rat", 20, 50, 0), actor("wall", "Wall", 500, 50, 50), actor("unzel", "Unzel", 0, 0, 0)];
    ds.conditions = vec![Condition {
        id: "rage".into(), name: "Rage".into(), icon: None, description: String::new(), category: "mental".into(), stackable: true, positive: true,
        effect: Effect { stats: StatChanges { damage_min: 5, damage_max: 5, ..Default::default() }, ..Default::default() },
        round_effect: Effect::default(), full_round_effect: Effect::default(), applied_by: vec![], cured_by: vec![],
    }];
    ds.skill_grants = vec![SkillGrant { id: "g1".into(), skill: "dodge".into(), givers: vec![ActorIdx(2)], places: vec![], choice: None }];
    ds
}

fn ensure_stylesheet() {
    if document().get_element_by_id("app-css").is_some() {
        return;
    }
    let style = document().create_element("style").unwrap();
    style.set_id("app-css");
    style.set_text_content(Some(include_str!("../../../style/app.css")));
    document().body().unwrap().append_child(&style).unwrap();
}

async fn open(path: &str) -> Page {
    open_ds(path, test_dataset()).await
}

async fn open_ds(path: &str, ds: Dataset) -> Page {
    ensure_stylesheet();
    if let Some(ls) = window().local_storage().ok().flatten() {
        ls.set_item(ACK_KEY, "1").unwrap();
    }
    set_path(path);
    let host: HtmlElement = document().create_element("div").unwrap().unchecked_into();
    document().body().unwrap().append_child(&host).unwrap();
    let mount = mount_to(host.clone(), move || {
        provide_context(data::resource_from(ds.clone()));
        view! { <App/> }
    });
    for _ in 0..3 {
        tick().await;
    }
    Page { host, mount: Some(Box::new(mount)) }
}

async fn set_number(page: &Page, selector: &str, value: &str) {
    let input: web_sys::HtmlInputElement = page.q(selector).unwrap_or_else(|| panic!("no element {selector}")).unchecked_into();
    input.set_value(value);
    input.dispatch_event(&web_sys::Event::new("change").unwrap()).unwrap();
    for _ in 0..2 {
        tick().await;
    }
}

fn disabled(page: &Page, selector: &str) -> bool {
    page.q(selector).unwrap_or_else(|| panic!("no element {selector}")).has_attribute("disabled")
}

async fn pick_rat(page: &Page) {
    page.click("[data-opponent-search]").await;
    let input: web_sys::HtmlInputElement = page.q("[data-opponent-search]").unwrap().unchecked_into();
    input.set_value("rat");
    input.dispatch_event(&web_sys::Event::new("input").unwrap()).unwrap();
    tick().await;
    page.click("[data-opponent-choice=rat]").await;
}

async fn equip(page: &Page, id: &str) {
    page.click("[data-slot=weapon]").await;
    page.click(&format!("[data-slot-choice={id}]")).await;
}

#[wasm_bindgen_test]
async fn changing_weapon_updates_damage_per_turn() {
    let page = open("/calculator/").await;
    assert!(page.q("[data-calculator]").is_some());
    assert!(page.text("[data-results-card]").contains("Select an opponent"));
    assert!(page.text("[data-player-stats]").contains("Max HP"), "player stats show without an opponent");
    pick_rat(&page).await;
    equip(&page, "sword_a").await;
    let a = page.text("[data-result=damage-per-turn]");
    assert!(!a.is_empty() && a != "NaN", "{a:?}");
    equip(&page, "sword_b").await;
    let b = page.text("[data-result=damage-per-turn]");
    assert_ne!(a, b);
    assert!(b.parse::<f64>().unwrap() > a.parse::<f64>().unwrap(), "{a} {b}");
    assert!(page.text("[data-slot=weapon] [data-slot-item]").contains("sword_b"));
}

#[wasm_bindgen_test]
async fn results_card_stays_pinned_on_scroll() {
    let page = open("/calculator/").await;
    pick_rat(&page).await;
    // Make the page tall enough to scroll.
    let pad: HtmlElement = document().create_element("div").unwrap().unchecked_into();
    pad.style().set_property("height", "3000px").unwrap();
    // The build column is the tall one on the real page; the card sticks within its row.
    page.q(".calc-build").unwrap().append_child(&pad).unwrap();
    let card = page.q("[data-results-card]").unwrap();
    let top = |c: &HtmlElement| c.get_bounding_client_rect().top();
    window().scroll_to_with_x_and_y(0.0, 400.0);
    tick().await;
    let before = top(&card);
    window().scroll_to_with_x_and_y(0.0, 800.0);
    tick().await;
    let after = top(&card);
    window().scroll_to_with_x_and_y(0.0, 0.0);
    assert!((before - after).abs() < 1.0, "card moved from {before} to {after} (window {:?} px wide)", window().inner_width().unwrap());
    assert!(after < window().inner_height().unwrap().as_f64().unwrap(), "card is on screen");
}

#[wasm_bindgen_test]
async fn changes_write_the_b_param_without_new_history_entries() {
    let page = open("/calculator/").await;
    assert_eq!(location_search(), "");
    let before = window().history().unwrap().length().unwrap();
    pick_rat(&page).await;
    equip(&page, "sword_a").await;
    equip(&page, "sword_b").await;
    assert!(location_search().starts_with("?b="), "{}", location_search());
    assert_eq!(window().history().unwrap().length().unwrap(), before);
}

#[wasm_bindgen_test]
async fn unkillable_opponent_says_cannot_kill() {
    let page = open("/calculator/").await;
    page.click("[data-opponent-search]").await;
    let input: web_sys::HtmlInputElement = page.q("[data-opponent-search]").unwrap().unchecked_into();
    input.set_value("wall");
    input.dispatch_event(&web_sys::Event::new("input").unwrap()).unwrap();
    tick().await;
    page.click("[data-opponent-choice=wall]").await;
    assert_eq!(page.text("[data-result=turns-to-kill]"), "cannot kill");
    assert!(page.text("[data-result=hp-per-kill]").contains("cannot kill"));
    assert!(!page.text("[data-results]").contains("NaN"));
}

#[wasm_bindgen_test]
async fn optimizer_tab_is_a_placeholder() {
    let page = open("/calculator/").await;
    page.click("[data-tab=optimizer]").await;
    assert!(page.q("[data-optimizer-placeholder]").is_some());
    assert!(page.q("[data-results-card]").is_none());
    page.click("[data-tab=build]").await;
    assert!(page.q("[data-results-card]").is_some());
}

#[wasm_bindgen_test]
async fn ticking_a_grant_raises_the_skill_without_spending_a_point() {
    let page = open("/calculator/").await;
    assert_eq!(page.text("[data-points-left=skill]"), "0");
    assert_eq!(page.text("[data-skill=dodge] [data-skill-level]"), "0");
    assert!(page.text("[data-skill=dodge] .calc-grant").contains("Unzel"), "the giver is named");
    page.click("[data-grant=g1]").await;
    assert_eq!(page.text("[data-skill=dodge] [data-skill-level]"), "1");
    assert_eq!(page.text("[data-points-left=skill]"), "0");
    page.click("[data-grant=g1]").await;
    assert_eq!(page.text("[data-skill=dodge] [data-skill-level]"), "0");
}

#[wasm_bindgen_test]
async fn skill_plus_is_disabled_with_a_reason_when_requirement_unmet() {
    let page = open("/calculator/").await;
    set_number(&page, "[data-level]", "30").await;
    assert!(disabled(&page, "[data-skill=cleave] [data-skill-plus]"));
    let title = page.q("[data-skill=cleave] [data-skill-plus]").unwrap().get_attribute("title").unwrap();
    assert!(title.contains("Requires Weapon Accuracy level 1"), "{title}");
    assert!(!disabled(&page, "[data-skill=dodge] [data-skill-plus]"));
}

#[wasm_bindgen_test]
async fn plus_is_disabled_when_no_skill_point_is_left() {
    let page = open("/calculator/").await;
    assert!(disabled(&page, "[data-skill=dodge] [data-skill-plus]"), "level 1 has no points");
    assert_eq!(page.q("[data-skill=dodge] [data-skill-plus]").unwrap().get_attribute("title").as_deref(), Some("No skill point left"));
    set_number(&page, "[data-level]", "4").await;
    assert_eq!(page.text("[data-points-left=skill]"), "1");
    page.click("[data-skill=dodge] [data-skill-plus]").await;
    assert_eq!(page.text("[data-skill=dodge] [data-skill-level]"), "1");
    assert_eq!(page.text("[data-points-left=skill]"), "0");
    assert!(disabled(&page, "[data-skill=dodge] [data-skill-plus]"));
}

#[wasm_bindgen_test]
async fn level_up_points_left_counts_down_and_results_show_while_some_are_unspent() {
    let page = open("/calculator/").await;
    set_number(&page, "[data-level]", "5").await;
    assert_eq!(page.text("[data-points-left=level-up]"), "4");
    page.click("[data-levelup=health] [data-levelup-plus]").await;
    assert_eq!(page.text("[data-points-left=level-up]"), "3");
    assert_eq!(page.text("[data-levelup=health] [data-levelup-value]"), "1");
    pick_rat(&page).await;
    assert!(page.q("[data-result=damage-per-turn]").is_some(), "results show with points unspent");
    assert!(page.text("[data-player-stats]").contains("Max HP: 30"), "{}", page.text("[data-player-stats]"));
    for _ in 0..3 {
        page.click("[data-levelup=health] [data-levelup-plus]").await;
    }
    assert!(disabled(&page, "[data-levelup=attack-chance] [data-levelup-plus]"), "none left");
}

#[wasm_bindgen_test]
async fn lowering_level_resets_fortitude_and_shows_a_notice() {
    let page = open("/calculator/").await;
    set_number(&page, "[data-level]", "5").await;
    page.click("[data-skill=fortitude] [data-skill-plus]").await;
    assert_eq!(page.text("[data-skill=fortitude] [data-skill-level]"), "1");
    assert!(page.q("[data-fortitude-point=\"0\"]").is_some());
    set_number(&page, "[data-level]", "4").await;
    assert_eq!(page.text("[data-skill=fortitude] [data-skill-level]"), "0");
    assert!(page.text("[data-notices]").contains("fortitude point was removed"), "{}", page.text("[data-notices]"));
}

async fn add_rage(page: &Page) {
    let input: web_sys::HtmlInputElement = page.q("[data-condition-search]").unwrap().unchecked_into();
    input.set_value("rag");
    input.dispatch_event(&web_sys::Event::new("input").unwrap()).unwrap();
    tick().await;
    page.click("[data-condition-choice=rage]").await;
}

#[wasm_bindgen_test]
async fn adding_a_condition_changes_results_and_removing_restores_them() {
    let page = open("/calculator/").await;
    pick_rat(&page).await;
    equip(&page, "sword_a").await;
    let before = page.text("[data-result=damage-per-turn]");
    add_rage(&page).await;
    assert!(page.q("[data-condition=rage]").is_some());
    let with = page.text("[data-result=damage-per-turn]");
    assert!(with.parse::<f64>().unwrap() > before.parse::<f64>().unwrap(), "{before} -> {with}");
    page.click("[data-condition=rage] [data-condition-plus]").await;
    assert_eq!(page.text("[data-condition=rage] [data-condition-magnitude]"), "×2");
    assert!(page.text("[data-result=damage-per-turn]").parse::<f64>().unwrap() > with.parse::<f64>().unwrap());
    page.click("[data-condition=rage] [data-condition-remove]").await;
    assert!(page.q("[data-condition=rage]").is_none());
    assert_eq!(page.text("[data-result=damage-per-turn]"), before);
}

fn old_links() -> Vec<String> {
    let v: serde_json::Value = serde_json::from_str(include_str!("../../game-logic/tests/vectors/old_links.json")).unwrap();
    v["links"].as_array().unwrap().iter().map(|l| l["link"].as_str().unwrap().to_string()).collect()
}

/// A dataset that knows the ids the old-site links name (`known` in old_links.json).
fn old_dataset() -> Dataset {
    let mut ds = test_dataset();
    ds.items = ["sword_a", "shield_a", "helm_a", "amulet_a"].iter().map(|id| weapon(id, (1, 2))).collect();
    ds.actors = vec![actor("wolf", "Wolf", 30, 50, 0)];
    ds.conditions = vec![Condition {
        id: "blessing".into(), name: "Blessing".into(), icon: None, description: String::new(), category: String::new(), stackable: true, positive: true,
        effect: Effect::default(), round_effect: Effect::default(), full_round_effect: Effect::default(), applied_by: vec![], cured_by: vec![],
    }];
    ds.skill_grants.clear();
    ds
}

async fn import_text(page: &Page, text: &str) {
    let area: web_sys::HtmlTextAreaElement = page.q("[data-share=import-box]").unwrap().unchecked_into();
    area.set_value(text);
    area.dispatch_event(&web_sys::Event::new("input").unwrap()).unwrap();
    tick().await;
    page.click("[data-share=import]").await;
}

#[wasm_bindgen_test]
async fn copy_link_contains_b_param() {
    let page = open("/calculator/").await;
    pick_rat(&page).await;
    equip(&page, "sword_a").await;
    let link: web_sys::HtmlInputElement = page.q("[data-share-link]").unwrap().unchecked_into();
    assert!(link.value().contains("/calculator/?b="), "{}", link.value());
    page.click("[data-share=copy-link]").await;
    assert_eq!(page.text("[data-share-status]"), "Link copied");
    // The export code is what the link carries (the link percent-encodes + / =).
    page.click("[data-share=export]").await;
    let code: web_sys::HtmlTextAreaElement = page.q("[data-share-code]").unwrap().unchecked_into();
    assert!(!code.value().is_empty() && !code.value().contains("?b="));
}

#[wasm_bindgen_test]
async fn import_of_old_link_loads_build() {
    let page = open_ds("/calculator/", old_dataset()).await;
    import_text(&page, &old_links()[1]).await;
    let level: web_sys::HtmlInputElement = page.q("[data-level]").unwrap().unchecked_into();
    assert_eq!(level.value(), "20");
    assert_eq!(page.text("[data-opponent]").trim(), "Wolf clear");
    assert!(page.q("[data-import-error]").is_none());
}

#[wasm_bindgen_test]
async fn import_with_removed_id_shows_notice_listing_it() {
    let page = open_ds("/calculator/", old_dataset()).await;
    import_text(&page, &old_links()[2]).await;
    let notes = page.text("[data-notices]");
    assert!(notes.contains("removed_armor") && notes.contains("removed_monster") && notes.contains("removed_condition"), "{notes}");
}

#[wasm_bindgen_test]
async fn bad_import_says_so_and_changes_nothing() {
    let page = open("/calculator/").await;
    set_number(&page, "[data-level]", "7").await;
    import_text(&page, "this is not a build").await;
    assert!(page.text("[data-import-error]").contains("not a build code"));
    let level: web_sys::HtmlInputElement = page.q("[data-level]").unwrap().unchecked_into();
    assert_eq!(level.value(), "7");
}

#[wasm_bindgen_test]
async fn garbage_b_param_opens_empty_build_with_a_notice() {
    let page = open("/calculator/?b=!!!!").await;
    assert!(page.text("[data-notices]").contains("could not be read"));
    let level: web_sys::HtmlInputElement = page.q("[data-level]").unwrap().unchecked_into();
    assert_eq!(level.value(), "1");
}

#[wasm_bindgen_test]
async fn a_shared_link_with_tracking_parameters_still_opens_the_build() {
    let code = old_links()[1].trim_start_matches("?b=").to_string();
    let page = open_ds(&format!("/calculator/?utm_source=x&b={code}&fbclid=abc"), old_dataset()).await;
    let level: web_sys::HtmlInputElement = page.q("[data-level]").unwrap().unchecked_into();
    assert_eq!(level.value(), "20");
    assert!(page.q("[data-notices]").is_none(), "{}", page.text("[data-notices]"));
}
