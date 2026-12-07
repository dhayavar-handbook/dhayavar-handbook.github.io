#![cfg(target_arch = "wasm32")]
//! Browser tests for the Wayfinder page: when its data loads, and picking
//! the start and end.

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

async fn open_with(path: &str, with_way: bool) -> Page {
    ensure_stylesheet();
    if let Some(ls) = window().local_storage().ok().flatten() {
        ls.set_item(ACK_KEY, "1").unwrap();
    }
    set_path(path);
    let host: HtmlElement = document().create_element("div").unwrap().unchecked_into();
    document().body().unwrap().append_child(&host).unwrap();
    let mount = mount_to(host.clone(), move || {
        provide_context(data::resource_from(test_dataset()));
        provide_context(data::map_images_resource_from(test_images()));
        if with_way {
            provide_context(data::way_data_resource_from(test_way()));
        }
        view! { <App/> }
    });
    for _ in 0..3 {
        tick().await;
    }
    Page { host, mount: Some(Box::new(mount)) }
}

async fn open(path: &str) -> Page {
    open_with(path, true).await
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
    let items = open_with("/items", false).await;
    assert_eq!(urls.length(), 0, "other pages fetch no route data: {urls:?}");
    drop(items);
    let page = open_with("/wayfinder", false).await;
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
