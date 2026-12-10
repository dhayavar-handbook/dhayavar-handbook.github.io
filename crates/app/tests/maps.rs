#![cfg(target_arch = "wasm32")]
//! Browser tests for the Maps pages: the global map with its panel and search,
//! and the local map with its markers.

use dhayavar_app::spoiler::ACK_KEY;
use dhayavar_app::{data, App};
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
    fn hrefs(&self, selector: &str) -> Vec<String> {
        self.all(selector).iter().map(|e| e.get_attribute("href").unwrap_or_default()).collect()
    }
}

fn set_path(path: &str) {
    window().history().unwrap().replace_state_with_url(&JsValue::NULL, "", Some(path)).unwrap();
}

fn map(id: &str, name: &str, segment: Option<u32>) -> MapMeta {
    MapMeta { id: id.into(), name: name.into(), width: 30, height: 20, actors: vec![], exits: vec![], segment }
}

fn segment(id: &str, name: &str, maps: Vec<MapIdx>, positions: Vec<(i32, i32)>) -> Segment {
    Segment { id: id.into(), name: name.into(), summary: format!("About {name}."), x: 0, y: 0, maps, positions }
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
        exp: 0,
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

fn rect(x: i32, y: i32, w: i32, h: i32) -> MapRect {
    MapRect { x, y, w, h }
}

fn test_dataset() -> Dataset {
    let mut ds = Dataset { version: "9.9.9".into(), ..Default::default() };
    ds.maps = vec![
        map("fallhaven", "Fallhaven", Some(0)),
        map("undertell_00", "Undertell 00", Some(1)),
        map("undertell_20", "Undertell 20", Some(2)),
        map("hideout", "Hideout", None),
    ];
    ds.segments = vec![
        segment("world1", "The world", vec![MapIdx(0)], vec![(100, 100)]),
        segment("undertell_floor1", "Undertell, first floor", vec![MapIdx(1)], vec![(10, 10)]),
        segment("undertell_floor2", "Undertell, second floor", vec![MapIdx(2)], vec![(10, 10)]),
    ];
    ds.groups = vec![
        MapGroup { name: "Overworld".into(), kind: GroupKind::Overworld, levels: vec![GroupLevel { label: "Overworld".into(), segment: 0 }] },
        MapGroup {
            name: "Undertell".into(),
            kind: GroupKind::Family,
            levels: vec![GroupLevel { label: "Floor 1".into(), segment: 1 }, GroupLevel { label: "Floor 2".into(), segment: 2 }],
        },
    ];
    ds.unplaced_maps = vec![MapIdx(3)];
    let mut wolf = actor("wolf", "Wolf", 20);
    wolf.icon = Some("monsters:1".into());
    ds.actors = vec![wolf, actor("innkeeper", "Innkeeper", 0)];
    ds
}

fn test_details() -> MapDetails {
    let mut fallhaven = MapDetail { width: 30, height: 20, ..Default::default() };
    fallhaven.spawns = vec![SpawnZone {
        rect: rect(64, 64, 96, 96),
        name: "wolf_den".into(),
        spawn_group: "wolf".into(),
        quantity: 2,
        actors: vec![ActorIdx(0)],
    }];
    fallhaven.signs = vec![Sign { rect: rect(300, 300, 32, 32), name: "sign_1".into(), message: "Beware of wolves.".into() }];
    fallhaven.containers = vec![Container { rect: rect(400, 100, 32, 32), name: "chest_1".into(), droplist: None }];
    fallhaven.exits = vec![MapExit {
        rect: rect(0, 320, 32, 64),
        name: "cave_entrance".into(),
        to_map: "undertell_00".into(),
        place: "from_fallhaven".into(),
        target: Some(MapIdx(1)),
    }];
    MapDetails { details: vec![fallhaven, MapDetail::default(), MapDetail::default(), MapDetail::default()] }
}

fn test_images() -> MapImages {
    let entry = |id: &str| (id.to_string(), MapImage { file: format!("{id}.aaaa.png"), thumb: format!("{id}.aaaa.thumb.png"), width: 960, height: 640 });
    MapImages {
        game_commit: None,
        maps: ["fallhaven", "undertell_00", "undertell_20", "hideout"].into_iter().map(entry).collect(),
    }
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
    ensure_stylesheet();
    if let Some(ls) = window().local_storage().ok().flatten() {
        ls.set_item(ACK_KEY, "1").unwrap();
    }
    set_path(path);
    let host: HtmlElement = document().create_element("div").unwrap().unchecked_into();
    document().body().unwrap().append_child(&host).unwrap();
    let mount = mount_to(host.clone(), move || {
        provide_context(data::resource_from(test_dataset()));
        provide_context(data::map_details_resource_from(test_details()));
        provide_context(data::map_images_resource_from(test_images()));
        view! { <App/> }
    });
    for _ in 0..3 {
        tick().await;
    }
    Page { host, mount: Some(Box::new(mount)) }
}

// ---- global map ----

#[wasm_bindgen_test]
async fn panel_lists_undertell_levels_as_tabs() {
    let page = open("/maps").await;
    assert!(page.q("[data-panel] [data-group=\"Overworld\"]").is_some(), "Overworld entry on top");
    assert_eq!(page.texts("[data-panel] [data-group=\"Undertell\"] [data-level]"), ["Floor 1", "Floor 2"]);
    // Overworld shows first; its one map is fallhaven.
    assert_eq!(page.hrefs("[data-gmap]"), ["/maps/fallhaven"]);
    page.all("[data-panel] [data-group=\"Undertell\"] [data-level]")[1].click();
    tick().await;
    assert_eq!(page.hrefs("[data-gmap]"), ["/maps/undertell_20"]);
    let pressed = page.all("[data-panel] [data-level][aria-pressed=\"true\"]");
    assert_eq!(pressed.len(), 1);
    assert_eq!(pressed[0].text_content().unwrap().trim(), "Floor 2");
}

#[wasm_bindgen_test]
async fn cave_entrance_marker_jumps_to_the_matching_level() {
    let page = open("/maps").await;
    let marker = page.q("[data-cave-marker]").expect("an exit to another segment is a marker");
    marker.click();
    tick().await;
    assert_eq!(page.hrefs("[data-gmap]"), ["/maps/undertell_00"]);
    assert!(page.q("[data-cave-marker]").is_none(), "Undertell 00 has no exits");
}

#[wasm_bindgen_test]
async fn unplaced_map_reachable_via_search() {
    let page = open("/maps").await;
    assert!(page.all("[data-gmap]").iter().all(|a| a.get_attribute("href").unwrap() != "/maps/hideout"));
    let input: web_sys::HtmlInputElement = page.q("input[data-map-search]").unwrap().unchecked_into();
    input.set_value("hide");
    let init = web_sys::EventInit::new();
    init.set_bubbles(true);
    input.dispatch_event(&web_sys::Event::new_with_event_init_dict("input", &init).unwrap()).unwrap();
    tick().await;
    assert_eq!(page.hrefs("[data-map-results] a"), ["/maps/hideout"]);
}

#[wasm_bindgen_test]
async fn wheel_zooms_the_viewport_around_the_cursor() {
    let page = open("/maps").await;
    let content = page.q("[data-viewport-content]").unwrap();
    let before = content.style().get_property_value("transform").unwrap();
    let init = web_sys::WheelEventInit::new();
    init.set_delta_y(-300.0);
    init.set_bubbles(true);
    init.set_cancelable(true);
    init.set_client_x(200);
    init.set_client_y(200);
    let ev = web_sys::WheelEvent::new_with_event_init_dict("wheel", &init).unwrap();
    page.q("[data-viewport]").unwrap().dispatch_event(&ev).unwrap();
    tick().await;
    let after = content.style().get_property_value("transform").unwrap();
    assert_ne!(before, after, "the wheel changed the transform");
    assert!(ev.default_prevented(), "the page does not scroll while zooming the map");
}

fn finger(kind: &str, id: i32, x: i32, y: i32) -> web_sys::PointerEvent {
    let init = web_sys::PointerEventInit::new();
    init.set_pointer_id(id);
    init.set_client_x(x);
    init.set_client_y(y);
    init.set_bubbles(true);
    init.set_cancelable(true);
    web_sys::PointerEvent::new_with_event_init_dict(kind, &init).unwrap()
}

fn scale_of(content: &web_sys::HtmlElement) -> f64 {
    let transform = content.style().get_property_value("transform").unwrap();
    transform.rsplit("scale(").next().unwrap().trim_end_matches(')').parse().unwrap()
}

#[wasm_bindgen_test]
async fn two_fingers_pinch_to_zoom_the_map() {
    let page = open("/maps").await;
    let viewport = page.q("[data-viewport]").unwrap();
    let content: web_sys::HtmlElement = page.q("[data-viewport-content]").unwrap().unchecked_into();
    let before = scale_of(&content);
    let r = viewport.get_bounding_client_rect();
    let (cx, cy) = ((r.left() + r.width() / 2.0) as i32, (r.top() + r.height() / 2.0) as i32);
    viewport.dispatch_event(&finger("pointerdown", 1, cx - 40, cy)).unwrap();
    viewport.dispatch_event(&finger("pointerdown", 2, cx + 40, cy)).unwrap();
    // Spread the fingers to twice the distance: the zoom doubles.
    viewport.dispatch_event(&finger("pointermove", 1, cx - 80, cy)).unwrap();
    viewport.dispatch_event(&finger("pointermove", 2, cx + 80, cy)).unwrap();
    tick().await;
    let spread = scale_of(&content);
    assert!(spread > before * 1.5, "spreading zooms in: {before} -> {spread}");
    // Bring them back together: it zooms out again.
    viewport.dispatch_event(&finger("pointermove", 1, cx - 20, cy)).unwrap();
    viewport.dispatch_event(&finger("pointermove", 2, cx + 20, cy)).unwrap();
    tick().await;
    assert!(scale_of(&content) < spread, "pinching in zooms out");
    viewport.dispatch_event(&finger("pointerup", 1, cx, cy)).unwrap();
    viewport.dispatch_event(&finger("pointerup", 2, cx, cy)).unwrap();
}

// ---- local map ----

#[wasm_bindgen_test]
async fn local_map_shows_markers_of_every_kind() {
    let page = open("/maps/fallhaven").await;
    for kind in ["monster", "sign", "container", "exit"] {
        assert!(page.q(&format!("[data-marker][data-marker-kind=\"{kind}\"]")).is_some(), "no {kind} marker");
    }
    assert!(page.q("[data-marker-kind=\"spawn\"]").is_none(), "spawn areas are not drawn, their monsters are");
    assert!(page.q("[data-panel]").is_none(), "the local map has no side panel");
    assert!(page.q("img[data-map-image]").is_some());
    let src = page.q("img[data-map-image]").unwrap().get_attribute("src").unwrap();
    assert_eq!(src, "/maps/fallhaven.aaaa.png");
}

#[wasm_bindgen_test]
async fn focus_param_highlights_marker() {
    let page = open("/maps/fallhaven?focus=wolf").await;
    let focused = page.all("[data-marker].is-focus");
    assert_eq!(focused.len(), 1, "exactly the wolf");
    assert_eq!(focused[0].get_attribute("data-marker-kind").unwrap(), "monster");
    let plain = open("/maps/fallhaven").await;
    assert!(plain.q("[data-marker].is-focus").is_none());
}

#[wasm_bindgen_test]
async fn clicking_a_monster_lists_its_page_and_an_exit_leads_to_the_neighbour() {
    let page = open("/maps/fallhaven").await;
    page.q("[data-marker-kind=\"monster\"]").unwrap().click();
    tick().await;
    assert!(page.q("[data-marker-card] a[href=\"/monsters/wolf/\"]").is_some());
    page.q("[data-marker-kind=\"exit\"]").unwrap().click();
    tick().await;
    assert_eq!(page.hrefs("[data-marker-card] a"), ["/maps/undertell_00?focus=from_fallhaven"]);
}

#[wasm_bindgen_test]
async fn unknown_map_is_not_found() {
    let page = open("/maps/nope").await;
    assert!(page.text("main").to_lowercase().contains("not found"));
}

#[wasm_bindgen_test]
async fn focus_param_centers_the_marker() {
    let page = open("/maps/fallhaven?focus=wolf").await;
    tick().await;
    let marker = page.q("[data-marker].is-focus").unwrap().get_bounding_client_rect();
    let view = page.q("[data-viewport]").unwrap().get_bounding_client_rect();
    let (mx, my) = (marker.left() + marker.width() / 2.0, marker.top() + marker.height() / 2.0);
    let (vx, vy) = (view.left() + view.width() / 2.0, view.top() + view.height() / 2.0);
    assert!((mx - vx).abs() < 3.0 && (my - vy).abs() < 3.0, "marker at {mx},{my}, viewport center {vx},{vy}");
}

#[wasm_bindgen_test]
async fn a_monster_marker_is_one_icon_sized_box_not_the_spawn_area() {
    let page = open("/maps/fallhaven").await;
    let rect = page.q("[data-marker-kind=\"monster\"]").unwrap().get_bounding_client_rect();
    let view = page.q("[data-viewport-content]").unwrap();
    let transform = view.style().get_property_value("transform").unwrap();
    let scale: f64 = transform.rsplit("scale(").next().unwrap().trim_end_matches(')').parse().unwrap();
    // 32 map pixels, whatever the zoom (the zone itself is 96 wide).
    assert!((rect.width() / scale - 32.0).abs() < 1.0, "width {} at scale {scale}", rect.width());
    assert!(page.q("[data-marker-kind=\"monster\"] .icon").is_some(), "the monster shows its icon");
}

fn pointer(kind: &str, x: i32, y: i32) -> web_sys::PointerEvent {
    let init = web_sys::PointerEventInit::new();
    init.set_bubbles(true);
    init.set_cancelable(true);
    init.set_client_x(x);
    init.set_client_y(y);
    init.set_pointer_id(1);
    init.set_button(0);
    web_sys::PointerEvent::new_with_event_init_dict(kind, &init).unwrap()
}

#[wasm_bindgen_test]
async fn dragging_that_starts_on_a_map_image_pans_the_world_map() {
    let page = open("/maps").await;
    let image = page.q("[data-gmap] img").expect("a map image");
    let content = page.q("[data-viewport-content]").unwrap();
    let before = content.style().get_property_value("transform").unwrap();
    let r = image.get_bounding_client_rect();
    let (x, y) = (r.left() as i32 + 10, r.top() as i32 + 10);
    image.dispatch_event(&pointer("pointerdown", x, y)).unwrap();
    image.dispatch_event(&pointer("pointermove", x + 60, y + 40)).unwrap();
    image.dispatch_event(&pointer("pointerup", x + 60, y + 40)).unwrap();
    tick().await;
    assert_ne!(content.style().get_property_value("transform").unwrap(), before, "the view moved");
}

#[wasm_bindgen_test]
async fn the_browsers_own_link_and_image_drag_is_cancelled() {
    let page = open("/maps").await;
    // A dragged <a> or <img> would start the browser's drag-and-drop, which
    // ends the pointer events a pan needs.
    let link = page.q("[data-gmap]").unwrap();
    assert_eq!(link.get_attribute("draggable").as_deref(), Some("false"));
    let init = web_sys::EventInit::new();
    init.set_bubbles(true);
    init.set_cancelable(true);
    let ev = web_sys::Event::new_with_event_init_dict("dragstart", &init).unwrap();
    link.query_selector("img").unwrap().unwrap().dispatch_event(&ev).unwrap();
    assert!(ev.default_prevented());
}

#[wasm_bindgen_test]
async fn a_click_after_a_drag_does_not_open_the_map_under_the_pointer() {
    let page = open("/maps").await;
    let link = page.q("[data-gmap]").unwrap();
    let r = link.get_bounding_client_rect();
    let (x, y) = (r.left() as i32 + 10, r.top() as i32 + 10);
    link.dispatch_event(&pointer("pointerdown", x, y)).unwrap();
    link.dispatch_event(&pointer("pointermove", x + 80, y)).unwrap();
    link.dispatch_event(&pointer("pointerup", x + 80, y)).unwrap();
    link.click();
    tick().await;
    assert_eq!(window().location().pathname().unwrap(), "/maps", "still on the world map");
}
