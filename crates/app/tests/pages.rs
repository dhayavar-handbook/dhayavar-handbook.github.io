#![cfg(target_arch = "wasm32")]
//! Browser tests for the Home, Items and Monsters pages and the
//! `/categories` redirect. Each test mounts the whole app on a small dataset.

use dhayavar_app::spoiler::ACK_KEY;
use dhayavar_app::{data, App};
use dhayavar_model::*;
use dhayavar_model::Effect;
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
        self.host
            .query_selector(selector)
            .unwrap()
            .map(|e| e.unchecked_into())
    }

    fn all(&self, selector: &str) -> Vec<HtmlElement> {
        let list = self.host.query_selector_all(selector).unwrap();
        (0..list.length())
            .map(|i| list.get(i).unwrap().unchecked_into())
            .collect()
    }

    fn text(&self, selector: &str) -> String {
        self.q(selector)
            .and_then(|e| e.text_content())
            .unwrap_or_default()
    }

    fn texts(&self, selector: &str) -> Vec<String> {
        self.all(selector)
            .iter()
            .map(|e| e.text_content().unwrap_or_default())
            .collect()
    }

    /// The labels of the table's column headers, without the sort marks.
    fn headers(&self) -> Vec<String> {
        self.texts("thead th")
            .into_iter()
            .map(|t| t.trim().trim_end_matches(['↑', '↓', '↕']).trim().to_string())
            .collect()
    }
}

fn set_path(path: &str) {
    window()
        .history()
        .unwrap()
        .replace_state_with_url(&JsValue::NULL, "", Some(path))
        .unwrap();
}

fn effect_use(hp_min: i32, hp_max: i32) -> EffectSet {
    EffectSet {
        use_: Some(Effect {
            hp_min,
            hp_max,
            ..Effect::default()
        }),
        ..EffectSet::default()
    }
}

fn item(id: &str, name: &str, category: &str, effects: EffectSet) -> Item {
    Item {
        id: id.into(),
        name: name.into(),
        icon: None,
        description: format!("About {name}."),
        category: category.into(),
        base_price: 100,
        is_weapon: category == "sword",
        display_type: String::new(),
        has_manual_price: true,
        effects,
        dropped_by: vec![],
        sold_by: vec![],
        given_by_quests: vec![],
    }
}

fn actor(id: &str, name: &str, max_hp: u32) -> Actor {
    Actor {
        id: id.into(),
        name: name.into(),
        icon: None,
        max_hp,
        max_ap: 10,
        attack_chance: if max_hp > 0 { 60 } else { 0 },
        attack_cost: 10,
        damage_min: 1,
        damage_max: 3,
        block_chance: 5,
        damage_resistance: 0,
        critical_chance: 0,
        critical_multiplier: 1.0,
        move_cost: 10,
        exp: 7,
        unique: false,
        faction: String::new(),
        monster_class: if max_hp > 0 { "animal".into() } else { String::new() },
        effects: ActorEffects::default(),
        droplist: None,
        shop: vec![],
        locations: vec![],
        quests: vec![],
        can_turn_hostile: vec![],
        friendly: false,
    }
}

fn category(id: &str, name: &str, slot: Option<&str>, action: &str) -> ItemCategory {
    ItemCategory {
        id: id.into(),
        name: name.into(),
        inventory_slot: slot.map(str::to_string),
        size: "standard".into(),
        action_type: action.into(),
    }
}

fn test_dataset() -> Dataset {
    let mut ds = Dataset {
        version: "9.9.9".into(),
        ..Default::default()
    };
    ds.categories = vec![
        category("sword", "Sword", Some("weapon"), "equip"),
        category("potion", "Potion", None, "use"),
    ];
    ds.items = vec![
        item("iron_sword", "Iron Sword", "sword", EffectSet::default()),
        item("healing_potion", "Healing Potion", "potion", effect_use(5, 10)),
        item("gold", "Gold", "other", EffectSet::default()),
    ];
    ds.maps = vec![MapMeta {
        id: "fallhaven".into(),
        name: "Fallhaven".into(),
        width: 10,
        height: 10,
        actors: vec![ActorIdx(0)],
        exits: vec![],
        segment: None,
    }];
    let mut wolf = actor("wolf", "Wolf", 20);
    wolf.droplist = Some(DroplistIdx(0));
    wolf.locations = vec![MapIdx(0)];
    wolf.effects.hit = Some(Effect {
        conditions_target: vec![CondApply {
            condition: CondIdx(0),
            magnitude: 1,
            duration: 5,
            chance: 25.0,
        }],
        ..Effect::default()
    });
    ds.actors = vec![wolf, actor("bat", "Bat", 5), actor("innkeeper", "Innkeeper", 0)];
    ds.droplists = vec![Droplist {
        id: "wolf_drops".into(),
        entries: vec![
            DropEntry { item: ItemIdx(2), chance: 100.0, qty_min: 10, qty_max: 20 },
            DropEntry { item: ItemIdx(1), chance: 25.0, qty_min: 1, qty_max: 1 },
        ],
    }];
    ds.conditions = vec![Condition {
        id: "bleed".into(),
        name: "Bleeding".into(),
        icon: None,
        description: String::new(),
        category: "blood".into(),
        stackable: true,
        positive: false,
        effect: Effect::default(),
        round_effect: Effect::default(),
        full_round_effect: Effect::default(),
        applied_by: vec![],
        cured_by: vec![],
    }];
    ds.quests = vec![Quest {
        id: "q1".into(),
        name: "Q".into(),
        show_in_log: true,
        stages: vec![],
        graph: Default::default(),
        starts_with: None,
    }];
    for (i, it) in ds.items.iter().enumerate() {
        ds.search.push(EntityKind::Item, i as u32, &it.name);
    }
    ds.search.push(EntityKind::Monster, 0, "Wolf");
    ds
}

async fn open(path: &str) -> Page {
    if let Some(ls) = window().local_storage().ok().flatten() {
        ls.set_item(ACK_KEY, "1").unwrap();
    }
    set_path(path);
    let host: HtmlElement = document().create_element("div").unwrap().unchecked_into();
    document().body().unwrap().append_child(&host).unwrap();
    let mount = mount_to(host.clone(), move || {
        provide_context(data::resource_from(test_dataset()));
        view! { <App/> }
    });
    tick().await;
    tick().await;
    Page {
        host,
        mount: Some(Box::new(mount)),
    }
}

#[wasm_bindgen_test]
async fn home_tiles_show_counts() {
    let page = open("/").await;
    let count = |tile: &str| page.text(&format!("[data-tile=\"{tile}\"] [data-tile-count]"));
    assert_eq!(count("items"), "3");
    assert_eq!(count("monsters"), "2", "the innkeeper has no combat stats");
    assert_eq!(count("npcs"), "1");
    assert_eq!(count("quests"), "1");
    assert_eq!(count("maps"), "1");
    assert!(
        page.q("[data-tile=\"items\"][href=\"/items/\"]").is_some(),
        "a tile links to its section"
    );
}

#[wasm_bindgen_test]
async fn calculator_is_in_the_nav_and_home_tiles() {
    let page = open("/").await;
    assert!(page.q("[data-tile=\"calculator\"][href=\"/calculator/\"]").is_some(), "the home page has a Calculator tile");
    assert!(page.q("[data-tile=\"calculator\"] [data-tile-count]").is_none(), "the tile has no count");
    assert!(page.q("nav [data-nav] a[href=\"/calculator/\"]").is_some(), "the nav lists the Calculator");
}

#[wasm_bindgen_test]
async fn wayfinder_is_in_the_nav_and_home_tiles() {
    let page = open("/").await;
    assert!(page.q("[data-tile=\"wayfinder\"][href=\"/wayfinder/\"]").is_some(), "the home page has a Wayfinder tile");
    assert!(page.q("[data-tile=\"wayfinder\"] [data-tile-count]").is_none(), "the tile has no count");
    assert!(page.q("nav [data-nav] a[href=\"/wayfinder/\"]").is_some(), "the nav lists the Wayfinder");
}

#[wasm_bindgen_test]
async fn home_search_lists_live_results_across_entity_types() {
    let page = open("/").await;
    let input: web_sys::HtmlInputElement = page.q("input[data-home-search]").unwrap().unchecked_into();
    input.set_value("wol");
    let init = web_sys::EventInit::new();
    init.set_bubbles(true);
    input
        .dispatch_event(&web_sys::Event::new_with_event_init_dict("input", &init).unwrap())
        .unwrap();
    tick().await;
    let hits = page.texts("[data-home-results] a");
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert!(hits[0].contains("Wolf"));
    assert!(page
        .q("[data-home-results] a[href=\"/monsters/wolf/\"]")
        .is_some());
}

#[wasm_bindgen_test]
async fn items_tabs_switch_columns() {
    let page = open("/items").await;
    // "All" first, then the categories that have items.
    let tabs = page.texts("[data-category-tabs] button");
    assert_eq!(tabs[0], "All");
    assert!(tabs.contains(&"Sword".to_string()), "{tabs:?}");
    assert!(tabs.contains(&"Potion".to_string()), "{tabs:?}");
    assert!(page.headers().contains(&"Name".to_string()));
    assert!(!page.headers().contains(&"Effect".to_string()));
    assert_eq!(page.all("tbody tr[data-row]").len(), 3);

    page.q("[data-category-tabs] button[data-category=\"potion\"]")
        .unwrap()
        .click();
    tick().await;
    assert!(
        page.headers().contains(&"Effect".to_string()),
        "the Potions tab has its own columns: {:?}",
        page.headers()
    );
    assert_eq!(page.all("tbody tr[data-row]").len(), 1);
    let note = page.text("[data-category-note]");
    assert!(note.contains("Potion") && note.contains("use"), "{note}");
    assert!(page.text("tbody").contains("Restores 5-10 HP"), "{}", page.text("tbody"));

    page.q("[data-category-tabs] button[data-category=\"sword\"]")
        .unwrap()
        .click();
    tick().await;
    assert!(!page.headers().contains(&"Effect".to_string()));
    let note = page.text("[data-category-note]");
    assert!(note.contains("weapon") && note.contains("equip"), "{note}");
}

#[wasm_bindgen_test]
async fn items_groups_offer_combat_resist_economy_and_all() {
    let page = open("/items").await;
    let groups = page.texts("[data-table-groups] button");
    for want in ["Combat", "Resist / Max", "Economy", "All"] {
        assert!(groups.contains(&want.to_string()), "{groups:?}");
    }
}

#[wasm_bindgen_test]
async fn monster_drawer_lists_drops_with_percent() {
    let page = open("/monsters").await;
    assert_eq!(page.all("tbody tr[data-row]").len(), 2, "monsters only");
    page.q("tbody tr[data-row]").unwrap().click();
    tick().await;
    assert!(page.q("[data-drawer]").is_some());
    let drops = page.text("[data-drawer] [data-drops]");
    assert!(drops.contains("Healing Potion") && drops.contains("25%"), "{drops}");
    assert!(drops.contains("Gold") && drops.contains("100%") && drops.contains("10-20"), "{drops}");
    let found = page.q("[data-drawer] [data-found-in] a[href=\"/maps/fallhaven/?focus=wolf\"]");
    assert!(found.is_some(), "Found in links the map");
    let effects = page.text("[data-drawer] [data-effects]");
    assert!(effects.contains("When it hits you"), "{effects}");
    assert!(
        effects.contains("25% chance: gives you Bleeding x1 for 5 rounds"),
        "{effects}"
    );
    assert!(!effects.contains("kills you"));
}

#[wasm_bindgen_test]
async fn monsters_filter_by_type_and_by_map() {
    let page = open("/monsters").await;
    let found: web_sys::HtmlInputElement = page.q("input[data-filter-map]").unwrap().unchecked_into();
    found.set_value("fallhaven");
    let init = web_sys::EventInit::new();
    init.set_bubbles(true);
    found
        .dispatch_event(&web_sys::Event::new_with_event_init_dict("input", &init).unwrap())
        .unwrap();
    tick().await;
    assert_eq!(page.all("tbody tr[data-row]").len(), 1);
    assert!(page.text("tbody").contains("Wolf"));
}

#[wasm_bindgen_test]
async fn categories_route_redirects_to_items() {
    let page = open("/categories").await;
    let path = window().location().pathname().unwrap();
    assert_eq!(path, "/items/");
    assert!(page.q("[data-category-tabs]").is_some(), "the Items page shows");
}

#[wasm_bindgen_test]
async fn item_deep_link_shows_full_page_with_effects_and_drops() {
    let page = open("/items/healing_potion").await;
    let full = page.text("[data-detail-full]");
    assert!(full.contains("Healing Potion") && full.contains("Restores 5-10 HP"), "{full}");
}

#[wasm_bindgen_test]
async fn items_list_keeps_its_sort_when_the_drawer_opens_and_closes() {
    let page = open("/items").await;
    let names = || page.texts("tbody tr[data-row] td:nth-child(2)");
    assert_eq!(names(), ["Iron Sword", "Healing Potion", "Gold"]);
    // Sort by name: clicking the header button.
    let name_header = page
        .all("thead th")
        .into_iter()
        .find(|th| th.text_content().unwrap_or_default().trim().starts_with("Name"))
        .unwrap();
    name_header.query_selector("button").unwrap().unwrap().unchecked_into::<HtmlElement>().click();
    tick().await;
    assert_eq!(names(), ["Gold", "Healing Potion", "Iron Sword"]);

    page.all("tbody tr[data-row]")[1].click();
    tick().await;
    assert!(page.q("[data-drawer]").is_some());
    assert_eq!(names(), ["Gold", "Healing Potion", "Iron Sword"], "sort survives the drawer");

    page.q("[data-detail-close]").unwrap().click();
    tick().await;
    tick().await;
    assert!(page.q("[data-drawer]").is_none());
    assert_eq!(names(), ["Gold", "Healing Potion", "Iron Sword"], "sort survives closing it");
}

fn head_attr(selector: &str, attr: &str) -> Option<String> {
    document().query_selector(selector).unwrap().and_then(|e| e.get_attribute(attr))
}

#[wasm_bindgen_test]
async fn the_head_follows_the_page_shown() {
    let page = open("/monsters/wolf").await;
    tick().await;
    assert_eq!(document().title(), "Wolf · Monsters · Dhayavar Handbook");
    assert!(head_attr("meta[name=description]", "content").is_some_and(|d| d.contains("Wolf") && d.chars().count() <= 160));
    assert!(head_attr("link[rel=canonical]", "href").is_some_and(|c| c.ends_with("/monsters/wolf/") && !c.contains('?')));
    assert!(head_attr("meta[name=robots]", "content").is_none());
    drop(page);

    let page = open("/monsters/nope").await;
    tick().await;
    assert!(document().title().starts_with("Page not found"));
    assert_eq!(head_attr("meta[name=robots]", "content").as_deref(), Some("noindex"));
    assert!(head_attr("link[rel=canonical]", "href").is_none(), "a not-found page has no canonical");
    drop(page);

    let _page = open("/items").await;
    tick().await;
    assert_eq!(document().title(), "Andor's Trail items database · Dhayavar Handbook");
    assert!(head_attr("meta[name=robots]", "content").is_none(), "noindex is removed again");
}
