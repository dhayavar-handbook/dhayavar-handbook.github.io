#![cfg(target_arch = "wasm32")]
//! Browser tests for the NPCs, Conditions and Quests pages.

use dhayavar_app::spoiler::ACK_KEY;
use dhayavar_app::{data, App};
use dhayavar_model::{Effect, Trigger};
use dhayavar_model::*;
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
    fn all(&self, selector: &str) -> Vec<HtmlElement> {
        let list = self.host.query_selector_all(selector).unwrap();
        (0..list.length()).map(|i| list.get(i).unwrap().unchecked_into()).collect()
    }
    fn text(&self, selector: &str) -> String {
        self.q(selector).and_then(|e| e.text_content()).unwrap_or_default()
    }
    fn texts(&self, selector: &str) -> Vec<String> {
        self.all(selector).iter().map(|e| e.text_content().unwrap_or_default().trim().to_string()).collect()
    }
}

fn set_path(path: &str) {
    window().history().unwrap().replace_state_with_url(&JsValue::NULL, "", Some(path)).unwrap();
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
        block_chance: 0,
        damage_resistance: 0,
        critical_chance: 0,
        critical_multiplier: 1.0,
        move_cost: 10,
        exp: 7,
        unique: false,
        faction: String::new(),
        monster_class: String::new(),
        effects: ActorEffects::default(),
        droplist: None,
        shop: vec![],
        locations: vec![],
        quests: vec![],
        can_turn_hostile: vec![],
        friendly: false,
    }
}

fn node(progress: u32, xp: u32, finishes: bool) -> StageNode {
    StageNode { progress, xp, finishes, set_by: vec![], needs: vec![] }
}

fn test_dataset() -> Dataset {
    let mut ds = Dataset { version: "9.9.9".into(), ..Default::default() };
    ds.maps = vec![MapMeta {
        id: "fallhaven".into(),
        name: "Fallhaven".into(),
        width: 10,
        height: 10,
        actors: vec![],
        exits: vec![],
        segment: None,
    }];
    let wolf = actor("wolf", "Wolf", 20);
    let mut keeper = actor("innkeeper", "Innkeeper", 0);
    keeper.shop = vec![ShopEntry { item: ItemIdx(0), price: 115, sell: 85 }];
    keeper.locations = vec![MapIdx(0)];
    keeper.quests = vec![QuestIdx(0)];
    keeper.can_turn_hostile = vec![ActorIdx(0)];
    ds.actors = vec![wolf, keeper, actor("hermit", "Hermit", 0)];
    ds.items = vec![Item {
        id: "iron_sword".into(),
        name: "Iron Sword".into(),
        icon: None,
        description: String::new(),
        category: "sword".into(),
        base_price: 100,
        is_weapon: true,
        display_type: String::new(),
        has_manual_price: true,
        effects: EffectSet::default(),
        dropped_by: vec![],
        sold_by: vec![ActorIdx(1)],
        given_by_quests: vec![(QuestIdx(0), ActorIdx(1))],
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
        round_effect: Effect { hp_min: -2, hp_max: -2, ..Effect::default() },
        full_round_effect: Effect::default(),
        applied_by: vec![AppliedBy {
            by: Applier::Actor(ActorIdx(0)),
            trigger: Trigger::Hit,
            aim: Aim::Target,
            chance: 25.0,
            magnitude: 1,
            duration: 5,
        }],
        cured_by: vec![AppliedBy {
            by: Applier::Item(ItemIdx(0)),
            trigger: Trigger::Use,
            aim: Aim::Source,
            chance: 100.0,
            magnitude: MAGNITUDE_REMOVE_ALL,
            duration: 0,
        }],
    }];
    // Stage 0 forks into two endings (stages 1 and 2).
    ds.quests = vec![Quest {
        id: "lost_ring".into(),
        name: "Lost Ring".into(),
        show_in_log: true,
        stages: vec![
            QuestStage { progress: 10, xp: 0, finishes: false },
            QuestStage { progress: 20, xp: 55, finishes: true },
            QuestStage { progress: 30, xp: 77, finishes: true },
        ],
        graph: QuestGraph {
            nodes: vec![node(10, 0, false), node(20, 55, true), node(30, 77, true)],
            edges: vec![(0, 1), (0, 2)],
        },
        starts_with: Some(ActorIdx(1)),
    }];
    ds
}

fn test_text() -> TextBlob {
    TextBlob {
        quest_stages: vec![vec![
            "Find the ring.".into(),
            "You returned the ring.".into(),
            "You kept the ring.".into(),
        ]],
    }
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
        provide_context(data::text_resource_from(test_text()));
        view! { <App/> }
    });
    for _ in 0..3 {
        tick().await;
    }
    Page { host, mount: Some(Box::new(mount)) }
}

fn click_all(page: &Page, selector: &str) {
    for e in page.all(selector) {
        e.click();
    }
}

// ---- NPCs ----

#[wasm_bindgen_test]
async fn npcs_list_has_only_npcs_and_filters_by_shop_quests_and_hostile() {
    let page = open("/npcs").await;
    assert_eq!(page.all("tbody tr[data-row]").len(), 2, "the wolf is a monster");
    page.q("input[data-filter-shop]").unwrap().click();
    tick().await;
    assert_eq!(page.texts("tbody tr[data-row]").len(), 1);
    assert!(page.text("tbody").contains("Innkeeper"));
}

#[wasm_bindgen_test]
async fn npc_shop_table_has_price_and_sell_headers() {
    let page = open("/npcs/innkeeper").await;
    assert_eq!(page.texts("[data-shop] th"), ["Item", "Price", "Sell"]);
    let cells = page.texts("[data-shop] tbody td");
    assert_eq!(cells, ["Iron Sword", "115", "85"]);
}

#[wasm_bindgen_test]
async fn npc_hostile_badge_links_to_monster() {
    let page = open("/npcs/innkeeper").await;
    assert!(page.text("[data-hostile]").to_lowercase().contains("can turn hostile"));
    assert!(page.q("[data-hostile] a[href=\"/monsters/wolf/\"]").is_some());
    let calm = open("/npcs/hermit").await;
    assert!(calm.q("[data-hostile]").is_none());
}

#[wasm_bindgen_test]
async fn npc_gives_items_together_with_the_quest() {
    let page = open("/npcs/innkeeper").await;
    let gives = page.text("[data-gives]");
    assert!(gives.contains("Iron Sword") && gives.contains("Lost Ring"), "{gives}");
    assert!(page.q("[data-locations] a[href=\"/maps/fallhaven/?focus=innkeeper\"]").is_some());
}

// ---- Conditions ----

#[wasm_bindgen_test]
async fn conditions_list_shows_one_effect_sentence_and_detail_lists_appliers() {
    let page = open("/conditions").await;
    assert!(page.text("tbody").contains("Each round: loses 2 HP"), "{}", page.text("tbody"));
    page.q("tbody tr[data-row]").unwrap().click();
    tick().await;
    let applied = page.text("[data-drawer] [data-applied-by]");
    assert!(applied.contains("Wolf") && applied.contains("25%") && applied.contains("5 rounds"), "{applied}");
    assert!(page.q("[data-drawer] [data-applied-by] a[href=\"/monsters/wolf/\"]").is_some());
    let cured = page.text("[data-drawer] [data-cured-by]");
    assert!(cured.contains("Iron Sword"), "{cured}");
}

// ---- Quests ----

#[wasm_bindgen_test]
async fn quests_list_shows_names_only_and_opens_a_full_page_not_a_drawer() {
    let page = open("/quests").await;
    let row = page.text("tbody tr[data-row]");
    assert!(row.contains("Lost Ring") && row.contains("Innkeeper"), "{row}");
    assert!(row.contains("132"), "total XP 55+77: {row}");
    assert!(!row.contains("Find the ring"), "no story text in the list");
    page.q("tbody tr[data-row]").unwrap().click();
    tick().await;
    assert!(page.q("[data-drawer]").is_none(), "quests have no drawer");
    assert!(page.q("[data-quest-graph]").is_some());
}

#[wasm_bindgen_test]
async fn quest_page_shows_no_stage_numbers() {
    let page = open("/quests/lost_ring").await;
    let text = page.text("[data-quest-graph]");
    assert!(text.contains("Find the ring."), "{text}");
    for number in ["10", "20", "30"] {
        assert!(!text.contains(number), "progress number {number} leaked: {text}");
    }
    assert!(!text.to_lowercase().contains("stage "), "{text}");
}

#[wasm_bindgen_test]
async fn quest_page_marks_each_ending_with_its_own_xp() {
    let page = open("/quests/lost_ring").await;
    let ends = page.all("[data-stage][data-end=\"true\"]");
    assert_eq!(ends.len(), 2);
    let all = page.text("[data-quest-graph]");
    assert!(all.contains("55") && all.contains("77"), "{all}");
    assert_eq!(page.all("[data-stage]").len(), 3);
}

#[wasm_bindgen_test]
async fn unknown_quest_is_not_found() {
    let page = open("/quests/nope").await;
    assert!(page.text("main").to_lowercase().contains("not found"));
}

// ---- Quest branch focus ----

fn dimmed(page: &Page) -> Vec<bool> {
    page.all("[data-stage]")
        .iter()
        .map(|r| r.class_list().contains("dim"))
        .collect()
}

/// SVG elements are not `HtmlElement`s, so `click()` does not apply: dispatch the event.
fn click_svg(el: &HtmlElement) {
    el.dispatch_event(&web_sys::Event::new("click").unwrap()).unwrap();
}

#[wasm_bindgen_test]
async fn quest_graph_starts_with_no_branch_focused() {
    let page = open("/quests/lost_ring").await;
    assert_eq!(dimmed(&page), [false, false, false]);
    assert!(page.q("[data-branch-bar]").unwrap().has_attribute("hidden"));
}

#[wasm_bindgen_test]
async fn clicking_a_stage_card_shrinks_the_other_branches_and_a_second_click_restores() {
    let page = open("/quests/lost_ring").await;
    // Stages 10 and 20 share a branch; stage 30 forks off it.
    let cards = page.all("[data-stage] .stage-card");
    cards[2].click();
    tick().await;
    assert_eq!(dimmed(&page), [true, true, false]);
    assert!(!page.q("[data-branch-bar]").unwrap().has_attribute("hidden"));
    assert!(page.q("[data-quest-graph]").unwrap().class_list().contains("is-focused"));
    // The dimmed stages are shrunk, not removed: their text is still there.
    assert!(page.text("[data-quest-graph]").contains("Find the ring."));
    cards[2].click();
    tick().await;
    assert_eq!(dimmed(&page), [false, false, false]);
}

#[wasm_bindgen_test]
async fn clicking_a_node_or_a_connector_focuses_that_branch() {
    let page = open("/quests/lost_ring").await;
    page.all("[data-stage] .stage-node")[2].click();
    tick().await;
    assert_eq!(dimmed(&page), [true, true, false], "stage 30 forked off and has no branch of its own below it");
    page.q("[data-branch-clear]").unwrap().click();
    tick().await;
    assert_eq!(dimmed(&page), [false, false, false]);
    // A connector: the last row's line into stage 30 belongs to stage 30's branch.
    let hit = page.all("[data-stage]")[2].query_selector(".hit").unwrap().unwrap();
    click_svg(&hit.unchecked_into());
    tick().await;
    assert_eq!(dimmed(&page), [true, true, false]);
}

#[wasm_bindgen_test]
async fn clicking_a_link_inside_a_card_does_not_change_the_focus() {
    let page = open("/quests/lost_ring").await;
    page.all("[data-stage] .stage-card")[2].click();
    tick().await;
    assert_eq!(dimmed(&page), [true, true, false]);
    let before = dimmed(&page);
    if let Some(link) = page.q("[data-stage] .stage-card a") {
        link.click();
        tick().await;
        assert_eq!(dimmed(&page), before);
    }
}

#[wasm_bindgen_test]
async fn focusing_a_branch_lights_the_branches_forked_from_it() {
    let page = open("/quests/lost_ring").await;
    // Stages 10 and 20 form the main branch; stage 30 is forked from it.
    page.all("[data-stage] .stage-card")[0].click();
    tick().await;
    assert_eq!(dimmed(&page), [false, false, false], "the forked child is lit with its parent");
    assert!(!page.q("[data-branch-bar]").unwrap().has_attribute("hidden"), "a branch is still focused");
    // The child alone lights only itself: its parent branch is not a descendant.
    page.all("[data-stage] .stage-card")[2].click();
    tick().await;
    assert_eq!(dimmed(&page), [true, true, false]);
}
