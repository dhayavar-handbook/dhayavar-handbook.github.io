#![cfg(target_arch = "wasm32")]
//! Browser tests for the data table. The real stylesheet is injected, since
//! sticky headers and fixed row heights are CSS behaviour.

use dhayavar_app::table::{Column, ColumnGroup, DataTable};
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::task::tick;
use std::sync::{Arc, Mutex};
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;
use web_sys::{Event, EventInit, HtmlElement, HtmlInputElement};

wasm_bindgen_test_configure!(run_in_browser);

const ECON: ColumnGroup = ColumnGroup {
    id: "economy",
    label: "Economy",
};
const COMBAT: ColumnGroup = ColumnGroup {
    id: "combat",
    label: "Combat",
};

#[derive(Clone)]
struct Row {
    name: String,
    price: u32,
    attack: u32,
}

/// `n` rows whose prices are not in row order (37 is coprime with 1000).
fn rows(n: usize) -> Vec<Row> {
    (0..n)
        .map(|i| Row {
            name: format!("Item {i:04}"),
            price: ((i * 37) % 1000) as u32,
            attack: (i % 7) as u32,
        })
        .collect()
}

fn columns() -> Vec<Column<Row>> {
    let mut cols = vec![
        Column::text("name", "Name", 200, |r: &Row| r.name.clone()).sticky(),
        Column::number("price", "Price", 100, |r: &Row| f64::from(r.price)).group(ECON),
        Column::number("attack", "Attack", 100, |r: &Row| f64::from(r.attack)).group(COMBAT),
    ];
    // Wide enough that a 500 px table must scroll sideways.
    for i in 0..8 {
        cols.push(Column::text(
            ["x1", "x2", "x3", "x4", "x5", "x6", "x7", "x8"][i],
            ["X1", "X2", "X3", "X4", "X5", "X6", "X7", "X8"][i],
            150,
            |r: &Row| r.name.to_lowercase(),
        ));
    }
    cols
}

struct Mounted {
    host: HtmlElement,
    mount: Option<Box<dyn std::any::Any>>,
}

impl Drop for Mounted {
    fn drop(&mut self) {
        self.mount.take();
        self.host.remove();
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

    fn count(&self, selector: &str) -> u32 {
        self.host.query_selector_all(selector).unwrap().length()
    }

    fn texts(&self, selector: &str) -> Vec<String> {
        let all = self.host.query_selector_all(selector).unwrap();
        (0..all.length())
            .map(|i| {
                all.item(i)
                    .unwrap()
                    .text_content()
                    .unwrap_or_default()
                    .trim()
                    .to_string()
            })
            .collect()
    }

    fn scroller(&self) -> HtmlElement {
        self.q("[data-table-scroll]")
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

struct Options {
    rows: Vec<Row>,
    on_click: Option<Arc<Mutex<Vec<usize>>>>,
    selected: Option<usize>,
}

impl Options {
    fn rows(n: usize) -> Self {
        Options {
            rows: rows(n),
            on_click: None,
            selected: None,
        }
    }
}

async fn mount_table(options: Options) -> Mounted {
    ensure_stylesheet();
    let host: HtmlElement = document().create_element("div").unwrap().unchecked_into();
    // A small, fixed box: 500 px wide, at most 300 px tall.
    host.set_attribute("style", "width: 500px; --table-max-h: 300px;")
        .unwrap();
    document().body().unwrap().append_child(&host).unwrap();
    let Options {
        rows,
        on_click,
        selected,
    } = options;
    let mount = mount_to(host.clone(), move || {
        let rows = RwSignal::new(rows);
        let selected = RwSignal::new(selected);
        let selected: Signal<Option<usize>> = Signal::derive(move || selected.get());
        let clicks = on_click.clone();
        let on_row_click = Callback::new(move |i: usize| {
            if let Some(c) = &clicks {
                c.lock().unwrap().push(i);
            }
        });
        view! { <DataTable rows=rows.into() columns=columns() on_row_click selected label="Test table"/> }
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

/// Scroll events are delivered on the next frame.
async fn wait_for_scroll_event() {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        window()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 80)
            .unwrap();
    });
    wasm_bindgen_futures::JsFuture::from(promise).await.unwrap();
    tick().await;
}

fn type_into(input: &HtmlInputElement, text: &str) {
    input.set_value(text);
    let init = EventInit::new();
    init.set_bubbles(true);
    input
        .dispatch_event(&Event::new_with_event_init_dict("input", &init).unwrap())
        .unwrap();
}

fn top_of(el: &HtmlElement) -> f64 {
    el.get_bounding_client_rect().top()
}

fn left_of(el: &HtmlElement) -> f64 {
    el.get_bounding_client_rect().left()
}

// ---- the four behaviours the plan names ----

#[wasm_bindgen_test]
async fn header_stays_visible_after_scrolling_1000px() {
    let t = mount_table(Options::rows(1900)).await;
    let scroller = t.scroller();
    let header = t.q("thead th");
    let before = top_of(&header);
    let first_row_before = t.texts("tbody tr[data-row] td:first-child")[0].clone();

    scroller.set_scroll_top(1000);
    wait_for_scroll_event().await;

    assert_eq!(scroller.scroll_top(), 1000, "the table did not scroll");
    let first_row_after = t.texts("tbody tr[data-row] td:first-child")[0].clone();
    assert_ne!(
        first_row_before, first_row_after,
        "rows did not change with the scroll"
    );
    let after = top_of(&header);
    assert!(
        (before - after).abs() < 1.0,
        "header moved from {before} to {after}"
    );
    // And it is still inside the scroll box, not scrolled out of view.
    assert!(after >= top_of(&scroller) - 1.0 && after < top_of(&scroller) + 60.0);
}

#[wasm_bindgen_test]
async fn zero_rows_shows_empty_state_and_header() {
    let t = mount_table(Options::rows(0)).await;
    assert!(t.try_q("tbody tr[data-empty]").is_some(), "no empty state");
    assert!(t
        .q("tbody tr[data-empty]")
        .text_content()
        .unwrap()
        .contains("Nothing to show"));
    assert_eq!(t.texts("thead th")[0], "Name");
    assert_eq!(t.count("tbody tr[data-row]"), 0);
    // The header is still the sticky one.
    let header = t.q("thead th");
    let style = window().get_computed_style(&header).unwrap().unwrap();
    assert_eq!(style.get_property_value("position").unwrap(), "sticky");
}

#[wasm_bindgen_test]
async fn filter_matching_nothing_shows_empty_state() {
    let t = mount_table(Options::rows(300)).await;
    let input: HtmlInputElement = t.q("input[data-table-filter]").unchecked_into();
    type_into(&input, "no such item anywhere");
    settle().await;
    assert_eq!(t.count("tbody tr[data-row]"), 0);
    let empty = t.q("tbody tr[data-empty]").text_content().unwrap();
    assert!(empty.contains("No rows match"), "{empty}");
    assert_eq!(t.texts("thead th")[0], "Name", "header must stay");
    assert!(t
        .q("[data-table-count]")
        .text_content()
        .unwrap()
        .contains("0 of 300"));

    // The empty state offers a way out.
    t.q("tbody tr[data-empty] button").click();
    settle().await;
    assert!(t.count("tbody tr[data-row]") > 0);
    assert_eq!(input.value(), "");
}

#[wasm_bindgen_test]
async fn nineteen_hundred_rows_render_fewer_than_100_dom_rows() {
    let t = mount_table(Options::rows(1900)).await;
    assert!(
        t.count("tbody tr[data-row]") < 100,
        "{} rows in the DOM",
        t.count("tbody tr[data-row]")
    );
    assert!(
        t.count("tbody tr[data-row]") > 5,
        "too few rows to fill the box"
    );
    assert!(t
        .q("[data-table-count]")
        .text_content()
        .unwrap()
        .contains("1900"));

    // All the way down: still few rows, and the last one is really there.
    let scroller = t.scroller();
    scroller.set_scroll_top(scroller.scroll_height());
    wait_for_scroll_event().await;
    assert!(t.count("tbody tr[data-row]") < 100);
    let names = t.texts("tbody tr[data-row] td:first-child");
    assert_eq!(names.last().unwrap(), "Item 1899", "{names:?}");
    // No blank gap under the last row: it ends at the bottom of the visible
    // area (the box minus its border and the sideways scrollbar).
    let last = t.q("tbody tr[data-row]:last-child");
    let visible_bottom =
        top_of(&scroller) + f64::from(scroller.client_top()) + f64::from(scroller.client_height());
    let gap = visible_bottom - last.get_bounding_client_rect().bottom();
    assert!(
        gap.abs() < 2.0,
        "{gap}px between the last row and the bottom of the visible area"
    );
}

// ---- behaviours beyond the plan's four ----

#[wasm_bindgen_test]
async fn clicking_a_header_sorts_and_cycles_back_to_the_original_order() {
    let t = mount_table(Options::rows(1900)).await;
    let price = t.q("thead th:nth-child(2) button");
    let first_names = || t.texts("tbody tr[data-row] td:first-child");
    let first_prices = || t.texts("tbody tr[data-row] td:nth-child(2)");

    price.click();
    settle().await;
    assert_eq!(
        first_prices()[0],
        "0",
        "ascending starts at the smallest price"
    );
    assert_eq!(
        t.q("thead th:nth-child(2)")
            .get_attribute("aria-sort")
            .as_deref(),
        Some("ascending")
    );

    price.click();
    settle().await;
    assert_eq!(
        first_prices()[0],
        "999",
        "descending starts at the largest price"
    );
    assert_eq!(
        t.q("thead th:nth-child(2)")
            .get_attribute("aria-sort")
            .as_deref(),
        Some("descending")
    );

    price.click();
    settle().await;
    assert_eq!(
        first_names()[0],
        "Item 0000",
        "third click restores the original order"
    );
    assert_eq!(
        t.q("thead th:nth-child(2)")
            .get_attribute("aria-sort")
            .as_deref(),
        Some("none")
    );
}

#[wasm_bindgen_test]
async fn row_click_reports_the_original_index_even_when_sorted() {
    let clicks = Arc::new(Mutex::new(Vec::new()));
    let t = mount_table(Options {
        on_click: Some(clicks.clone()),
        ..Options::rows(200)
    })
    .await;
    t.q("thead th:nth-child(2) button").click();
    settle().await;
    // The cheapest row (price 0) is original row 0 only by luck; take the second.
    let row = t
        .host
        .query_selector_all("tbody tr[data-row]")
        .unwrap()
        .item(1)
        .unwrap()
        .unchecked_into::<HtmlElement>();
    let name = row
        .query_selector("td:first-child")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();
    let expected: usize = name.trim_start_matches("Item ").parse().unwrap();
    assert_eq!(
        row.get_attribute("data-row")
            .unwrap()
            .parse::<usize>()
            .unwrap(),
        expected
    );
    row.click();
    settle().await;
    assert_eq!(*clicks.lock().unwrap(), [expected]);
}

#[wasm_bindgen_test]
async fn selected_row_is_marked() {
    let t = mount_table(Options {
        selected: Some(2),
        ..Options::rows(50)
    })
    .await;
    let marked = t
        .try_q("tbody tr[data-row=\"2\"]")
        .expect("row 2 is on screen");
    assert_eq!(
        marked.get_attribute("aria-selected").as_deref(),
        Some("true")
    );
    assert_eq!(t.count("tbody tr[aria-selected=\"true\"]"), 1);
}

#[wasm_bindgen_test]
async fn the_filter_narrows_rows_and_the_count() {
    let t = mount_table(Options::rows(1900)).await;
    let input: HtmlInputElement = t.q("input[data-table-filter]").unchecked_into();
    type_into(&input, "item 019");
    settle().await;
    // Names containing "019": 0019, 0190..0199 and 1019 (few enough to all be on screen).
    let expected = rows(1900).iter().filter(|r| r.name.contains("019")).count();
    assert_eq!(expected, 12);
    assert_eq!(t.count("tbody tr[data-row]") as usize, expected);
    assert!(t
        .q("[data-table-count]")
        .text_content()
        .unwrap()
        .contains(&format!("{expected} of 1900")));
}

#[wasm_bindgen_test]
async fn the_first_column_stays_put_when_the_table_scrolls_sideways() {
    let t = mount_table(Options::rows(100)).await;
    let scroller = t.scroller();
    let name_cell = t.q("tbody tr[data-row] td:first-child");
    let third_cell = t.q("tbody tr[data-row] td:nth-child(5)");
    let (name_before, third_before) = (left_of(&name_cell), left_of(&third_cell));

    scroller.set_scroll_left(300);
    wait_for_scroll_event().await;

    assert!(
        scroller.scroll_left() > 0,
        "the table did not scroll sideways"
    );
    assert!(
        (left_of(&name_cell) - name_before).abs() < 1.0,
        "first column moved"
    );
    assert!(
        third_before - left_of(&third_cell) > 100.0,
        "other columns should have scrolled away"
    );
    // The header's first cell sticks too.
    let head = t.q("thead th:first-child");
    assert!(
        (left_of(&head) - name_before).abs() < 1.0,
        "header's first cell moved"
    );
}

#[wasm_bindgen_test]
async fn column_group_tabs_switch_the_columns() {
    let t = mount_table(Options::rows(20)).await;
    let headers = || t.texts("thead th");
    assert!(
        headers().contains(&"Price".to_string()) && headers().contains(&"Attack".to_string()),
        "All shows both groups"
    );

    let tabs = t.texts("[data-table-groups] button");
    assert_eq!(tabs, ["All", "Economy", "Combat"]);

    t.host
        .query_selector_all("[data-table-groups] button")
        .unwrap()
        .item(2)
        .unwrap()
        .unchecked_into::<HtmlElement>()
        .click();
    settle().await;
    assert!(headers().contains(&"Attack".to_string()));
    assert!(!headers().contains(&"Price".to_string()));
    assert_eq!(headers()[0], "Name", "ungrouped columns stay");
    assert_eq!(
        t.count("tbody tr[data-row]:first-child td"),
        headers().len() as u32
    );
}
