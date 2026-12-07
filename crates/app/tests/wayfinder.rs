#![cfg(target_arch = "wasm32")]
//! Browser tests for the Wayfinder page: when its data loads, picking
//! the start and end, and the step sidebar with blocking.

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
    fn text(&self, selector: &str) -> String {
        self.q(selector).and_then(|e| e.text_content()).unwrap_or_default()
    }
}

fn set_path(path: &str) {
    window().history().unwrap().replace_state_with_url(&JsValue::NULL, "", Some(path)).unwrap();
}

fn location_search() -> String {
    window().location().search().unwrap()
}

fn map(id: &str, name: &str) -> MapMeta {
    MapMeta { id: id.into(), name: name.into(), width: 30, height: 20, actors: vec![], exits: vec![], segment: None }
}

fn test_dataset() -> Dataset {
    let mut ds = Dataset { version: "9.9.9".into(), ..Default::default() };
    ds.maps = vec![map("fallhaven", "Fallhaven"), map("undertell_00", "Undertell 00")];
    ds
}

fn test_images() -> MapImages {
    let entry = |id: &str| (id.to_string(), MapImage { file: format!("{id}.aaaa.png"), thumb: format!("{id}.aaaa.thumb.png"), width: 960, height: 640 });
    MapImages { game_commit: None, maps: ["fallhaven", "undertell_00"].into_iter().map(entry).collect() }
}

fn test_way() -> WayData {
    WayData { nodes: vec![], edges: vec![], grids: vec![] }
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

async fn open_with(path: &str, way: Option<WayData>) -> Page {
    open_ds(path, way, test_dataset()).await
}

async fn open_ds(path: &str, way: Option<WayData>, ds: Dataset) -> Page {
    open_full(path, way, ds, true).await
}

/// `with_images` false leaves the map pictures to be fetched, as on the real site.
async fn open_full(path: &str, way: Option<WayData>, ds: Dataset, with_images: bool) -> Page {
    ensure_stylesheet();
    if let Some(ls) = window().local_storage().ok().flatten() {
        ls.set_item(ACK_KEY, "1").unwrap();
    }
    set_path(path);
    let host: HtmlElement = document().create_element("div").unwrap().unchecked_into();
    document().body().unwrap().append_child(&host).unwrap();
    let mount = mount_to(host.clone(), move || {
        provide_context(data::resource_from(ds.clone()));
        if with_images {
            provide_context(data::map_images_resource_from(test_images()));
        }
        if let Some(way) = way.clone() {
            provide_context(data::way_data_resource_from(way));
        }
        view! { <App/> }
    });
    for _ in 0..3 {
        tick().await;
    }
    Page { host, mount: Some(Box::new(mount)) }
}

async fn open(path: &str) -> Page {
    open_with(path, Some(test_way())).await
}

/// Replaces `window.fetch` with a recorder that rejects; returns the list of requested URLs.
fn spy_on_fetch() -> js_sys::Array {
    let urls = js_sys::Array::new();
    let record = js_sys::Function::new_with_args("urls", "const real = window.fetch; window.__realFetch = real; window.fetch = (u) => { urls.push(String(u)); return Promise.reject(new Error('no network in tests')); };");
    record.call1(&JsValue::NULL, &urls).unwrap();
    urls
}

fn restore_fetch() {
    js_sys::Function::new_no_args("if (window.__realFetch) { window.fetch = window.__realFetch; }").call0(&JsValue::NULL).unwrap();
}

#[wasm_bindgen_test]
async fn page_loads_way_data_only_when_opened() {
    let urls = spy_on_fetch();
    let items = open_with("/items", None).await;
    assert_eq!(urls.length(), 0, "other pages fetch no route data: {urls:?}");
    drop(items);
    let page = open_with("/wayfinder", None).await;
    assert!(urls.length() > 0, "the Wayfinder page asks for its data");
    assert!(page.q("[data-wayfinder]").is_some());
    drop(page);
    restore_fetch();
}

fn search(page: &Page, which: &str, text: &str) {
    let input: web_sys::HtmlInputElement = page.q(&format!("input[data-way-search=\"{which}\"]")).unwrap().unchecked_into();
    input.set_value(text);
    let init = web_sys::EventInit::new();
    init.set_bubbles(true);
    input.dispatch_event(&web_sys::Event::new_with_event_init_dict("input", &init).unwrap()).unwrap();
}

/// Clicks the middle of tile (x, y) of the picture of `which` (the map is 30x20 tiles).
fn click_tile(page: &Page, which: &str, x: u32, y: u32) {
    let img = page.q(&format!("[data-way-click=\"{which}\"]")).expect("a picture to click");
    let r = img.get_bounding_client_rect();
    let (cx, cy) = ((r.left() + (f64::from(x) + 0.5) / 30.0 * r.width()) as i32, (r.top() + (f64::from(y) + 0.5) / 20.0 * r.height()) as i32);
    let make = js_sys::Function::new_with_args("img,x,y", "img.dispatchEvent(new MouseEvent('click', { bubbles: true, clientX: x, clientY: y }));");
    make.call3(&JsValue::NULL, &img, &JsValue::from(cx), &JsValue::from(cy)).unwrap();
}

#[wasm_bindgen_test]
async fn picking_start_and_end_updates_the_url() {
    let page = open("/wayfinder").await;
    assert_eq!(page.text("[data-way-chosen=\"start\"]"), "No map chosen");
    search(&page, "start", "fall");
    tick().await;
    page.q("[data-way-results=\"start\"] [data-way-map=\"fallhaven\"]").expect("Fallhaven is listed").click();
    tick().await;
    assert_eq!(page.text("[data-way-chosen=\"start\"]"), "fallhaven: click a tile");
    click_tile(&page, "start", 2, 3);
    tick().await;
    assert_eq!(location_search(), "?start=fallhaven:2,3");
    assert_eq!(page.text("[data-way-chosen=\"start\"]"), "fallhaven, tile 2,3");
    assert!(page.q("[data-way-tile=\"start\"]").is_some(), "the picked tile is outlined");

    search(&page, "end", "undertell");
    tick().await;
    page.q("[data-way-results=\"end\"] [data-way-map=\"undertell_00\"]").unwrap().click();
    tick().await;
    click_tile(&page, "end", 10, 5);
    tick().await;
    assert_eq!(location_search(), "?start=fallhaven:2,3&end=undertell_00:10,5");
}

#[wasm_bindgen_test]
async fn a_shared_address_restores_the_picks_and_bad_parts_get_a_note() {
    let page = open("/wayfinder?start=fallhaven:4,4&end=nowhere:1,1&blocked=99").await;
    assert_eq!(page.text("[data-way-chosen=\"start\"]"), "fallhaven, tile 4,4");
    assert_eq!(page.text("[data-way-chosen=\"end\"]"), "No map chosen");
    let notes = page.text("[data-way-notes]");
    assert!(notes.contains("nowhere") && notes.contains("99"), "{notes}");
}

// ---- the step sidebar and blocking ----

const START: &str = "start=fallhaven:12,10";
const END: &str = "end=undertell_00:14,10";

fn all_walkable() -> WalkBitmap {
    WalkBitmap { width: 30, height: 20, bits: vec![0xFF; 75], blocked_moves: vec![] }
}

fn node(map: u32, name: &str, tile: (u32, u32)) -> WayNode {
    WayNode { map: MapIdx(map), name: name.into(), tile, rect: MapRect { x: tile.0 as i32, y: tile.1 as i32, w: 1, h: 1 }, region: 0 }
}

fn edge(id: u32, from: u32, to: u32, kind: EdgeKind, blockable: bool) -> WayEdge {
    WayEdge { id, from, to, cost: 0, kind, blockable }
}

/// Two maps. Edge 0 is a blockable teleport near the start; edge 1 is a
/// plain map change farther away that the route falls back to.
fn route_way(with_fallback: bool, first: EdgeKind) -> WayData {
    let mut way = WayData {
        nodes: vec![node(0, "a", (10, 10)), node(1, "a", (10, 10)), node(0, "b", (20, 10)), node(1, "b", (20, 10))],
        edges: vec![edge(0, 0, 1, first, true)],
        grids: vec![all_walkable(), all_walkable()],
    };
    if with_fallback {
        way.edges.push(edge(1, 2, 3, EdgeKind::MapChange, false));
    }
    way
}

fn teleport() -> EdgeKind {
    EdgeKind::Teleport { how: "the stone circle".into() }
}

fn steps(page: &Page) -> Vec<String> {
    let list = page.host.query_selector_all("[data-way-step]").unwrap();
    (0..list.length()).map(|i| list.item(i).unwrap().text_content().unwrap_or_default()).collect()
}

#[wasm_bindgen_test]
async fn route_lists_steps_in_order() {
    let page = open_with(&format!("/wayfinder?{START}&{END}"), Some(route_way(true, teleport()))).await;
    let steps = steps(&page);
    assert_eq!(steps.len(), 3, "{steps:?}");
    assert!(steps[0].contains("Walk 2 tiles in Fallhaven"), "{steps:?}");
    assert!(steps[1].contains("Teleport from Fallhaven: the stone circle"), "{steps:?}");
    assert!(steps[2].contains("Walk 4 tiles in Undertell 00"), "{steps:?}");
}

#[wasm_bindgen_test]
async fn only_blockable_steps_have_the_button() {
    let page = open_with(&format!("/wayfinder?{START}&{END}"), Some(route_way(true, teleport()))).await;
    assert_eq!(page.host.query_selector_all("[data-way-block]").unwrap().length(), 1);
    assert!(page.q("[data-way-step=\"1\"] [data-way-block=\"0\"]").is_some(), "the teleport can be doubted");
    assert!(page.q("[data-way-step=\"0\"] [data-way-block]").is_none(), "a walk cannot");
}

#[wasm_bindgen_test]
async fn blocking_a_step_reroutes() {
    let page = open_with(&format!("/wayfinder?{START}&{END}"), Some(route_way(true, teleport()))).await;
    page.q("[data-way-block=\"0\"]").unwrap().click();
    tick().await;
    assert_eq!(location_search(), format!("?{START}&{END}&blocked=0"));
    let steps = steps(&page);
    assert_eq!(steps.len(), 2, "the map change is not listed: {steps:?}");
    assert!(!steps.iter().any(|s| s.contains("Leave")), "{steps:?}");
    assert!(!steps.iter().any(|s| s.contains("Teleport")), "{steps:?}");
    assert!(page.text("[data-way-blocked]").contains("Blocked steps"));
}

#[wasm_bindgen_test]
async fn blocking_the_only_route_shows_no_path_and_undo_restores_it() {
    let page = open_with(&format!("/wayfinder?{START}&{END}"), Some(route_way(false, teleport()))).await;
    assert_eq!(steps(&page).len(), 3);
    page.q("[data-way-block=\"0\"]").unwrap().click();
    tick().await;
    assert_eq!(page.text("[data-way-error]"), "No path found.");
    assert!(steps(&page).is_empty());
    page.q("[data-way-undo=\"0\"]").expect("the blocked step can be undone").click();
    tick().await;
    assert!(page.q("[data-way-error]").is_none());
    assert_eq!(steps(&page).len(), 3);
    assert_eq!(location_search(), format!("?{START}&{END}"));
}

#[wasm_bindgen_test]
async fn mine_hop_is_one_step_with_the_notice() {
    let page = open_with(&format!("/wayfinder?{START}&{END}"), Some(route_way(false, EdgeKind::MineHop))).await;
    let steps = steps(&page);
    assert_eq!(steps.len(), 3, "{steps:?}");
    assert!(steps[1].contains("pitch-black mine: the route changes each playthrough"), "{steps:?}");
    assert_eq!(page.host.query_selector_all("[data-way-mine]").unwrap().length(), 1);
}

#[wasm_bindgen_test]
async fn a_tile_that_cannot_be_walked_on_says_so() {
    let mut way = route_way(true, teleport());
    way.grids[0].bits[(10 * 30 + 12) / 8] &= !(1 << ((10 * 30 + 12) % 8));
    let page = open_with(&format!("/wayfinder?{START}&{END}"), Some(way)).await;
    assert!(page.text("[data-way-error]").contains("start tile cannot be walked on"));
}

// ---- the overview and the per-step map ----

/// Both test maps on one segment, side by side; with `placed_second` false only the first is.
fn placed_dataset(placed_second: bool) -> Dataset {
    let mut ds = test_dataset();
    ds.maps[0].segment = Some(0);
    let mut maps = vec![MapIdx(0)];
    let mut positions = vec![(0, 0)];
    if placed_second {
        ds.maps[1].segment = Some(0);
        maps.push(MapIdx(1));
        positions.push((30, 0));
    }
    ds.segments = vec![Segment { id: "s".into(), name: "World".into(), summary: String::new(), x: 0, y: 0, maps, positions }];
    ds.groups = vec![MapGroup { name: "Overworld".into(), kind: GroupKind::Overworld, levels: vec![GroupLevel { label: "Overworld".into(), segment: 0 }] }];
    ds
}

#[wasm_bindgen_test]
async fn picking_a_map_on_the_world_map_chooses_it() {
    let page = open_ds("/wayfinder", Some(test_way()), placed_dataset(true)).await;
    assert!(page.q("[data-way-world=\"start\"]").is_none(), "the world map starts closed");
    page.q("[data-way-world-open=\"start\"]").expect("a button to open the world map").click();
    tick().await;
    assert!(page.q("[data-way-world=\"start\"] [data-level]").is_some(), "the panel of separate maps is there");
    let end_world = page.q("[data-way-world=\"end\"]");
    assert!(end_world.is_none(), "only the asked end opens");
    page.q("[data-way-world=\"start\"] [data-way-world-map=\"undertell_00\"]").expect("the maps of the segment are clickable").click();
    tick().await;
    assert_eq!(page.text("[data-way-chosen=\"start\"]"), "undertell_00: click a tile");
    assert!(page.q("[data-way-world=\"start\"]").is_none(), "the world map closes after a pick");
    click_tile(&page, "start", 4, 5);
    tick().await;
    assert_eq!(location_search(), "?start=undertell_00:4,5");
}

#[wasm_bindgen_test]
async fn overview_draws_the_route_over_the_world_map() {
    let page = open_ds(&format!("/wayfinder?{START}&{END}"), Some(route_way(true, teleport())), placed_dataset(true)).await;
    assert!(page.q("[data-way-overview] [data-way-route]").is_some(), "the world map carries the route");
    let lines = page.host.query_selector_all("[data-way-route] polyline").unwrap().length();
    assert_eq!(lines, 2, "one line per walking leg");
    assert!(page.q("[data-way-unplaced]").is_none());
}

#[wasm_bindgen_test]
async fn clicking_a_step_opens_its_map_with_the_leg() {
    let page = open_ds(&format!("/wayfinder?{START}&{END}"), Some(route_way(true, teleport())), placed_dataset(true)).await;
    assert!(page.q("[data-way-leg]").is_none());
    page.q("[data-way-open=\"0\"]").unwrap().click();
    tick().await;
    assert!(page.q("[data-way-leg] [data-way-leg-image]").is_some(), "the local map is shown");
    let line = page.q("[data-way-leg-route] polyline").unwrap();
    assert_eq!(line.get_attribute("points").unwrap(), "400,336 368,336 336,336");
}

#[wasm_bindgen_test]
async fn step_on_an_unplaced_map_shows_the_note_and_still_opens_its_map() {
    let page = open_ds(&format!("/wayfinder?{START}&{END}"), Some(route_way(true, teleport())), placed_dataset(false)).await;
    assert!(page.text("[data-way-unplaced]").contains("1 step is on maps that are not on the world map"), "{}", page.text("[data-way-unplaced]"));
    page.q("[data-way-open=\"2\"]").unwrap().click();
    tick().await;
    assert!(page.q("[data-way-leg] [data-way-leg-image]").is_some());
}

/// Makes `window.fetch` answer `/maps/maps.json` (after the page is already up), as the site does.
fn serve_maps_json() {
    let json = r#"{"game_commit":null,"maps":{"fallhaven":{"file":"fallhaven.aaaa.png","thumb":"fallhaven.aaaa.thumb.png","width":960,"height":640},"undertell_00":{"file":"undertell_00.aaaa.png","thumb":"undertell_00.aaaa.thumb.png","width":960,"height":640}}}"#;
    let f = js_sys::Function::new_with_args("json", "window.__realFetch = window.fetch; window.fetch = (u) => Promise.resolve(new Response(json));");
    f.call1(&JsValue::NULL, &JsValue::from_str(json)).unwrap();
}

#[wasm_bindgen_test]
async fn a_step_opened_before_the_pictures_are_fetched_still_gets_its_map() {
    serve_maps_json();
    let page = open_full(&format!("/wayfinder?{START}&{END}"), Some(route_way(true, teleport())), placed_dataset(true), false).await;
    page.q("[data-way-open=\"0\"]").unwrap().click();
    for _ in 0..40 {
        // A fetch settles on the event loop, not in a microtask: give it real time.
        let wait = js_sys::Promise::new(&mut |ok, _| {
            window().set_timeout_with_callback_and_timeout_and_arguments_0(&ok, 25).unwrap();
        });
        wasm_bindgen_futures::JsFuture::from(wait).await.unwrap();
        tick().await;
        if page.q("[data-way-leg-image]").is_some() {
            break;
        }
    }
    let text = page.text("[data-way-leg]");
    restore_fetch();
    assert!(!text.contains("No picture"), "{text}");
    assert!(page.q("[data-way-leg] [data-way-leg-image]").is_some(), "the picture arrives when it is fetched");
}

#[wasm_bindgen_test]
async fn the_route_line_stays_about_three_pixels_wide_at_any_zoom() {
    let page = open_ds(&format!("/wayfinder?{START}&{END}"), Some(route_way(true, teleport())), placed_dataset(true)).await;
    let on_screen = |page: &Page| {
        let width: f64 = page.q("[data-way-overview] polyline").expect("a line").get_attribute("stroke-width").unwrap().parse().unwrap();
        let style = page.q("[data-way-overview] [data-viewport-content]").unwrap().get_attribute("style").unwrap();
        let scale: f64 = style.split("scale(").nth(1).unwrap().split(')').next().unwrap().parse().unwrap();
        width * scale
    };
    let before = on_screen(&page);
    assert!((2.0..=4.0).contains(&before), "{before}px on screen");
    page.q("[data-way-overview] button[aria-label=\"Zoom in\"]").unwrap().click();
    tick().await;
    let after = on_screen(&page);
    assert!((2.0..=4.0).contains(&after), "{after}px on screen after zooming in");
}
