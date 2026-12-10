#![cfg(target_arch = "wasm32")]
//! Browser tests for the Calculator page: the Build tab and its pinned Results card.

use dhayavar_app::spoiler::ACK_KEY;
use dhayavar_app::{data, App};
use dhayavar_model::{Actor, ActorEffects, Dataset, Effect, EffectSet, Item, ItemCategory, StatChanges};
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
    ds.actors = vec![actor("rat", "Rat", 20, 50, 0), actor("wall", "Wall", 500, 50, 50)];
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
