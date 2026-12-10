#![cfg(target_arch = "wasm32")]
//! Browser tests for the list + drawer + full-page pattern and for icons.
//! The real stylesheet is injected: hiding the list and the drawer layout
//! are CSS behaviour.

use dhayavar_app::data;
use dhayavar_app::detail::{use_detail_id, DetailRoute};
use dhayavar_app::icon::Icon;
use dhayavar_app::router::{use_router, AppRouter};
use dhayavar_app::table::{Column, DataTable};
use dhayavar_game_logic::routes::Route;
use dhayavar_model::{Dataset, IconCell};
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::task::tick;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use web_sys::HtmlElement;

wasm_bindgen_test_configure!(run_in_browser);

const ROWS: usize = 1900;

#[derive(Clone)]
struct Row {
    id: String,
    name: String,
    price: u32,
}

fn rows() -> Vec<Row> {
    (0..ROWS)
        .map(|i| Row {
            id: format!("r{i}"),
            name: format!("Row {i:04}"),
            price: ((i * 37) % 1000) as u32,
        })
        .collect()
}

/// The list page of a test section: a table whose rows open `/items/<id>`.
#[component]
fn TestList() -> impl IntoView {
    let router = use_router();
    let data = rows();
    let ids: Vec<String> = data.iter().map(|r| r.id.clone()).collect();
    let rows = RwSignal::new(data);
    let current = use_detail_id();
    let selected = {
        let ids = ids.clone();
        Signal::derive(move || {
            current
                .get()
                .and_then(|id| ids.iter().position(|x| *x == id))
        })
    };
    let on_row_click = Callback::new(move |i: usize| {
        router.navigate(&Route::Items.detail(&ids[i]).unwrap().path());
    });
    let columns = vec![
        Column::text("name", "Name", 200, |r: &Row| r.name.clone()).sticky(),
        Column::number("price", "Price", 100, |r: &Row| f64::from(r.price)),
    ];
    view! { <DataTable rows=rows.into() columns on_row_click selected label="Test list"/> }
}

#[component]
fn TestSection() -> impl IntoView {
    let known: Rc<dyn Fn(&str) -> bool> = Rc::new(|id| {
        id.strip_prefix('r')
            .and_then(|n| n.parse::<usize>().ok())
            .is_some_and(|n| n < ROWS)
    });
    let detail: Rc<dyn Fn(String) -> AnyView> =
        Rc::new(|id| view! { <h1 data-detail-title>{format!("Detail of {id}")}</h1> }.into_any());
    view! {
        <DetailRoute list=Route::Items list_label="Items" known detail>
            <TestList/>
        </DetailRoute>
    }
}

struct Mounted {
    host: HtmlElement,
    mount: Option<Box<dyn std::any::Any>>,
}

impl Drop for Mounted {
    fn drop(&mut self) {
        self.mount.take();
        self.host.remove();
        history_to("/");
    }
}

impl Mounted {
    fn q(&self, selector: &str) -> HtmlElement {
        self.try_q(selector)
            .unwrap_or_else(|| panic!("nothing matches {selector:?}"))
    }
    fn try_q(&self, selector: &str) -> Option<HtmlElement> {
        self.host
            .query_selector(selector)
            .unwrap()
            .map(|e| e.unchecked_into())
    }
    fn scroller(&self) -> HtmlElement {
        self.q("[data-table-scroll]")
    }
}

fn history_to(path: &str) {
    window()
        .history()
        .unwrap()
        .replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(path))
        .unwrap();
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

async fn open_section(path: &str) -> Mounted {
    ensure_stylesheet();
    history_to(path);
    let host: HtmlElement = document().create_element("div").unwrap().unchecked_into();
    host.set_attribute("style", "width: 1100px; --table-max-h: 300px;")
        .unwrap();
    document().body().unwrap().append_child(&host).unwrap();
    let mount = mount_to(host.clone(), || {
        provide_context(data::resource_from(Dataset::default()));
        view! { <AppRouter><TestSection/></AppRouter> }
    });
    settle().await;
    Mounted {
        host,
        mount: Some(Box::new(mount)),
    }
}

async fn settle() {
    tick().await;
    tick().await;
}

async fn wait_ms(ms: i32) {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        window()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms)
            .unwrap();
    });
    wasm_bindgen_futures::JsFuture::from(promise).await.unwrap();
    tick().await;
}

fn pathname() -> String {
    window().location().pathname().unwrap()
}

fn visible(el: &HtmlElement) -> bool {
    let style = window().get_computed_style(el).unwrap().unwrap();
    style.get_property_value("visibility").unwrap() != "hidden"
        && el.get_bounding_client_rect().height() > 0.0
}

fn first_row(t: &Mounted) -> HtmlElement {
    t.q("tbody tr[data-row]")
}

// ---- drawer and full page ----

/// "Hash" is the plan's old wording: the URL is the path `/items/<id>`, the
/// same one the full page uses.
#[wasm_bindgen_test]
async fn row_click_opens_drawer_and_sets_hash() {
    let t = open_section("/items").await;
    assert!(
        t.try_q("[data-drawer]").is_none(),
        "no drawer before a row is clicked"
    );

    let row = first_row(&t);
    let id = row.get_attribute("data-row").unwrap();
    row.click();
    settle().await;

    assert_eq!(pathname(), format!("/items/r{id}/"));
    let drawer = t.try_q("[data-drawer]").expect("drawer opens");
    assert!(drawer
        .text_content()
        .unwrap()
        .contains(&format!("Detail of r{id}")));
    assert!(
        visible(&t.q("[data-list]")),
        "the list stays beside the drawer"
    );
    assert!(t.try_q("[data-detail-full]").is_none());
    assert_eq!(
        t.q(&format!("tbody tr[data-row=\"{id}\"]"))
            .get_attribute("aria-selected")
            .as_deref(),
        Some("true"),
        "the opened row is marked"
    );

    // Closing goes back to the list URL.
    t.q("[data-detail-close]").click();
    settle().await;
    assert_eq!(pathname(), "/items/");
    assert!(t.try_q("[data-drawer]").is_none());
}

#[wasm_bindgen_test]
async fn list_scroll_and_sort_survive_drawer_open_close() {
    let t = open_section("/items").await;
    // Sort by price, descending, and scroll down the list.
    let price = t.q("thead th:nth-child(2) button");
    price.click();
    settle().await;
    price.click();
    settle().await;
    let scroller = t.scroller();
    scroller.set_scroll_top(900);
    wait_ms(80).await;
    assert_eq!(scroller.scroll_top(), 900);
    let before = first_row(&t).get_attribute("data-row").unwrap();

    first_row(&t).click();
    settle().await;
    assert!(t.try_q("[data-drawer]").is_some());
    assert_eq!(
        t.scroller().scroll_top(),
        900,
        "opening the drawer must not move the list"
    );
    assert_eq!(
        t.q("thead th:nth-child(2)")
            .get_attribute("aria-sort")
            .as_deref(),
        Some("descending")
    );
    assert_eq!(first_row(&t).get_attribute("data-row").unwrap(), before);

    t.q("[data-detail-close]").click();
    settle().await;
    assert_eq!(
        t.scroller().scroll_top(),
        900,
        "closing the drawer must not move the list"
    );
    assert_eq!(
        t.q("thead th:nth-child(2)")
            .get_attribute("aria-sort")
            .as_deref(),
        Some("descending")
    );
}

#[wasm_bindgen_test]
async fn open_full_page_hides_list() {
    let t = open_section("/items").await;
    let scroller = t.scroller();
    scroller.set_scroll_top(600);
    wait_ms(80).await;
    first_row(&t).click();
    settle().await;
    let url = pathname();

    t.q("[data-detail-expand]").click();
    settle().await;
    assert_eq!(pathname(), url, "full page and drawer share one URL");
    assert!(
        t.try_q("[data-drawer]").is_none(),
        "the drawer is replaced by the full page"
    );
    let full = t.try_q("[data-detail-full]").expect("full page");
    assert!(full.text_content().unwrap().contains("Detail of r"));
    assert!(
        !visible(&t.q("[data-list]")),
        "the list is hidden behind the full page"
    );

    // Back to the list: it is as it was left.
    t.q("[data-detail-close]").click();
    settle().await;
    assert_eq!(pathname(), "/items/");
    assert!(visible(&t.q("[data-list]")));
    assert_eq!(
        t.scroller().scroll_top(),
        600,
        "the list kept its scroll position"
    );
}

#[wasm_bindgen_test]
async fn a_deep_link_opens_the_full_page() {
    // Nobody saw the list first, so there is nothing to keep beside a drawer.
    let t = open_section("/items/r7").await;
    assert!(t.try_q("[data-detail-full]").is_some());
    assert!(t.try_q("[data-drawer]").is_none());
    assert!(!visible(&t.q("[data-list]")));
    assert!(t
        .q("[data-detail-title]")
        .text_content()
        .unwrap()
        .contains("r7"));
}

#[wasm_bindgen_test]
async fn unknown_id_shows_not_found() {
    let t = open_section("/items/nope").await;
    let full = t
        .try_q("[data-detail-full]")
        .expect("a not-found page, not a drawer");
    assert!(full
        .text_content()
        .unwrap()
        .to_lowercase()
        .contains("not found"));
    assert!(t.try_q("[data-drawer]").is_none());
    assert!(!visible(&t.q("[data-list]")));
    // It leads back to the list.
    t.q("[data-detail-close]").click();
    settle().await;
    assert_eq!(pathname(), "/items/");
    assert!(visible(&t.q("[data-list]")));
}

#[wasm_bindgen_test]
async fn browser_back_closes_the_drawer_and_forward_reopens_it() {
    let t = open_section("/items").await;
    first_row(&t).click();
    settle().await;
    let url = pathname();
    window().history().unwrap().back().unwrap();
    wait_ms(80).await;
    assert_eq!(pathname(), "/items");
    assert!(t.try_q("[data-drawer]").is_none());
    window().history().unwrap().forward().unwrap();
    wait_ms(80).await;
    assert_eq!(pathname(), url);
    assert!(
        t.try_q("[data-drawer]").is_some(),
        "forward reopens it as a drawer, not a full page"
    );
}

#[wasm_bindgen_test]
async fn escape_closes_the_drawer() {
    let t = open_section("/items").await;
    first_row(&t).click();
    settle().await;
    let drawer = t.q("[data-drawer]");
    let init = web_sys::KeyboardEventInit::new();
    init.set_key("Escape");
    init.set_bubbles(true);
    drawer
        .dispatch_event(
            &web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap(),
        )
        .unwrap();
    settle().await;
    assert_eq!(pathname(), "/items/");
    assert!(t.try_q("[data-drawer]").is_none());
}

// ---- icons ----

fn icon_dataset() -> Dataset {
    let mut ds = Dataset {
        atlas: "atlas.abc123.png".into(),
        ..Default::default()
    };
    ds.icons.insert(
        "sheet:3".into(),
        IconCell {
            x: 2,
            y: 1,
            w: 1,
            h: 1,
        },
    );
    ds.icons.insert(
        "big:0".into(),
        IconCell {
            x: 4,
            y: 0,
            w: 2,
            h: 3,
        },
    );
    ds
}

async fn mount_icons() -> Mounted {
    ensure_stylesheet();
    let host: HtmlElement = document().create_element("div").unwrap().unchecked_into();
    document().body().unwrap().append_child(&host).unwrap();
    let mount = mount_to(host.clone(), || {
        provide_context(data::resource_from(icon_dataset()));
        let nothing: Option<String> = None;
        view! {
            <Icon id="sheet:3".to_string()/>
            <Icon id="sheet:3".to_string() size=48u32/>
            <Icon id="big:0".to_string()/>
            <Icon id="not:there".to_string()/>
            <Icon id=nothing size=24u32 label="Nothing"/>
        }
    });
    settle().await;
    Mounted {
        host,
        mount: Some(Box::new(mount)),
    }
}

fn css(el: &HtmlElement, prop: &str) -> String {
    window()
        .get_computed_style(el)
        .unwrap()
        .unwrap()
        .get_property_value(prop)
        .unwrap()
}

#[wasm_bindgen_test]
async fn icon_uses_the_atlas_cell_as_background() {
    let t = mount_icons().await;
    let icons = t.host.query_selector_all(".icon").unwrap();
    let at = |i: u32| icons.item(i).unwrap().unchecked_into::<HtmlElement>();

    let one = at(0);
    assert_eq!(
        (css(&one, "width"), css(&one, "height")),
        ("32px".into(), "32px".into())
    );
    assert_eq!(css(&one, "background-position"), "-64px -32px");
    assert!(css(&one, "background-image").contains("/data/atlas.abc123.png"));
    assert_eq!(
        css(&one, "image-rendering"),
        "pixelated",
        "sprites must stay crisp"
    );

    let scaled = at(1);
    assert_eq!(
        (css(&scaled, "width"), css(&scaled, "height")),
        ("48px".into(), "48px".into())
    );
    assert_eq!(css(&scaled, "background-position"), "-96px -48px");
    assert_eq!(css(&scaled, "background-size"), "1536px auto");

    let big = at(2);
    assert_eq!(
        (css(&big, "width"), css(&big, "height")),
        ("64px".into(), "96px".into())
    );
}

#[wasm_bindgen_test]
async fn missing_icons_keep_their_box_and_labels_are_exposed() {
    let t = mount_icons().await;
    let icons = t.host.query_selector_all(".icon").unwrap();
    let at = |i: u32| icons.item(i).unwrap().unchecked_into::<HtmlElement>();
    let missing = at(3);
    assert_eq!(
        (css(&missing, "width"), css(&missing, "height")),
        ("32px".into(), "32px".into())
    );
    assert_eq!(css(&missing, "background-image"), "none");
    let unset = at(4);
    assert_eq!(
        (css(&unset, "width"), css(&unset, "height")),
        ("24px".into(), "24px".into())
    );
    assert_eq!(unset.get_attribute("role").as_deref(), Some("img"));
    assert_eq!(
        unset.get_attribute("aria-label").as_deref(),
        Some("Nothing")
    );
    assert_eq!(
        at(0).get_attribute("aria-hidden").as_deref(),
        Some("true"),
        "unlabelled icons are decorative"
    );
}
