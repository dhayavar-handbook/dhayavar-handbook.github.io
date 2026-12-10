#![cfg(target_arch = "wasm32")]
//! Browser tests for the app shell: footer notice, credits page, spoiler gate,
//! search palette and the path router. Each test mounts into its own host
//! element and removes it again, so tests do not see each other's DOM.

use dhayavar_app::spoiler::ACK_KEY;
use dhayavar_app::{data, App};
use dhayavar_game_logic::site::{
    CONTACT_EMAIL, CONTRIBUTORS_URL, FORUM_URL, GFX_CONTRIBUTORS_URL, PLAY_STORE_URL, SOURCE_URL,
};
use dhayavar_model::{Dataset, EffectSet, EntityKind, Item};
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::task::tick;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;
use web_sys::{Event, EventInit, HtmlElement, HtmlInputElement, KeyboardEvent, KeyboardEventInit};

wasm_bindgen_test_configure!(run_in_browser);

/// What a test wants done to localStorage before the app mounts.
enum Storage {
    /// Gate already acknowledged.
    Acked,
    /// Fresh visitor: nothing stored.
    Fresh,
    /// Do not touch it (the test has replaced it).
    Leave,
}

/// A mounted app. Dropping it unmounts the app, removes the host element and
/// puts the location back to `/`.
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

    fn text(&self, selector: &str) -> String {
        self.q(selector)
            .and_then(|e| e.text_content())
            .unwrap_or_default()
    }
}

fn set_path(path: &str) {
    window()
        .history()
        .unwrap()
        .replace_state_with_url(&JsValue::NULL, "", Some(path))
        .unwrap();
}

fn item(id: &str, name: &str) -> Item {
    Item {
        id: id.into(),
        name: name.into(),
        icon: None,
        description: String::new(),
        category: "sword".into(),
        base_price: 10,
        is_weapon: true,
        display_type: String::new(),
        has_manual_price: false,
        effects: EffectSet::default(),
        dropped_by: vec![],
        sold_by: vec![],
        given_by_quests: vec![],
    }
}

fn test_dataset() -> Dataset {
    let mut ds = Dataset {
        version: "9.9.9".into(),
        ..Default::default()
    };
    ds.items.push(item("iron_sword", "Iron Sword"));
    ds.search.push(EntityKind::Item, 0, "Iron Sword");
    ds
}

async fn open(path: &str, storage: Storage) -> Page {
    if let Some(ls) = window()
        .local_storage()
        .ok()
        .flatten()
        .filter(|_| !matches!(storage, Storage::Leave))
    {
        ls.remove_item(ACK_KEY).unwrap();
        if matches!(storage, Storage::Acked) {
            ls.set_item(ACK_KEY, "1").unwrap();
        }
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

fn key_event(target: &web_sys::EventTarget, key: &str, ctrl: bool) {
    let init = KeyboardEventInit::new();
    init.set_key(key);
    init.set_ctrl_key(ctrl);
    init.set_bubbles(true);
    init.set_cancelable(true);
    let ev = KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap();
    target.dispatch_event(&ev).unwrap();
}

fn input_event(input: &HtmlInputElement) {
    let init = EventInit::new();
    init.set_bubbles(true);
    input
        .dispatch_event(&Event::new_with_event_init_dict("input", &init).unwrap())
        .unwrap();
}

/// Makes `localStorage` throw on access, as it does with cookies blocked.
struct BrokenStorage;

impl BrokenStorage {
    fn install() -> Self {
        js_sys::eval(
            "window.__lsDesc = Object.getOwnPropertyDescriptor(window, 'localStorage');\
             Object.defineProperty(window, 'localStorage', { configurable: true, \
               get() { throw new DOMException('denied', 'SecurityError'); } });",
        )
        .unwrap();
        BrokenStorage
    }
}

impl Drop for BrokenStorage {
    fn drop(&mut self) {
        js_sys::eval(
            "if (window.__lsDesc) { Object.defineProperty(window, 'localStorage', window.__lsDesc); } \
             else { delete window.localStorage; }",
        )
        .unwrap();
    }
}

// ---- footer and credits ----

#[wasm_bindgen_test]
async fn footer_shows_unofficial_fan_site_notice_on_every_page() {
    for path in [
        "/",
        "/items",
        "/monsters/wolf",
        "/quests",
        "/credits",
        "/no/such/page",
    ] {
        let page = open(path, Storage::Acked).await;
        let footer = page.text("footer").to_lowercase();
        assert!(footer.contains("unofficial fan site"), "{path}: {footer}");
        assert!(footer.contains("andor's trail"), "{path}: {footer}");
        assert!(footer.contains("not affiliated"), "{path}: {footer}");
        let credits = page.q("footer a[href=\"/credits/\"]");
        assert!(credits.is_some(), "{path}: footer has no link to /credits");
    }
}

#[wasm_bindgen_test]
async fn footer_shows_contact_mailto_link() {
    let page = open("/", Storage::Acked).await;
    let selector = format!("footer a[href=\"mailto:{CONTACT_EMAIL}\"]");
    assert!(
        page.q(&selector).is_some(),
        "no mailto link to {CONTACT_EMAIL} in the footer"
    );
    // The one address only: no other mailto link anywhere in the page.
    let all = page
        .host
        .query_selector_all("a[href^=\"mailto:\"]")
        .unwrap();
    assert_eq!(all.length(), 1);
    assert!(page.text("footer").contains(CONTACT_EMAIL));
}

#[wasm_bindgen_test]
async fn credits_page_links_game_and_graphics_contributors() {
    let page = open("/credits", Storage::Acked).await;
    let main = page.text("main");
    assert!(
        main.contains("Created and originally programmed by Oskar Wiksten"),
        "{main}"
    );
    assert!(
        main.contains("Copyright 2013-2026 The Andor's Trail development team"),
        "{main}"
    );
    assert!(main.contains(CONTACT_EMAIL));
    for url in [
        PLAY_STORE_URL,
        FORUM_URL,
        SOURCE_URL,
        CONTRIBUTORS_URL,
        GFX_CONTRIBUTORS_URL,
    ] {
        let a = page.q(&format!("main a[href=\"{url}\"]"));
        assert!(a.is_some(), "credits page has no link to {url}");
    }
    assert!(
        !page.text("nav").to_lowercase().contains("credits"),
        "credits is not in the nav"
    );
    assert!(
        page.text("main").contains("9.9.9"),
        "credits shows the data's game version"
    );
}

// ---- spoiler gate ----

#[wasm_bindgen_test]
async fn gate_shows_on_first_visit_over_deep_link() {
    let page = open("/items/iron_sword", Storage::Fresh).await;
    let dialog = page
        .q("[role=\"dialog\"]")
        .expect("spoiler gate must show on a first visit");
    assert_eq!(dialog.get_attribute("aria-modal").as_deref(), Some("true"));
    assert!(dialog
        .text_content()
        .unwrap()
        .to_lowercase()
        .contains("spoiler"));
    // The gate covers content that is really in the DOM (never display:none, no cloaking).
    assert!(
        page.q("main").is_some(),
        "page content must be in the DOM under the gate"
    );
    assert!(page.q("footer").is_some());
    // Focus moves into the dialog.
    let active = document().active_element().expect("something has focus");
    assert!(
        dialog.contains(Some(&active)),
        "focus must be inside the gate"
    );
}

#[wasm_bindgen_test]
async fn gate_dismiss_persists_in_storage() {
    let page = open("/", Storage::Fresh).await;
    let button = page
        .q("[role=\"dialog\"] button")
        .expect("gate has an acknowledge button");
    button.click();
    tick().await;
    assert!(
        page.q("[role=\"dialog\"]").is_none(),
        "gate must close once acknowledged"
    );
    let stored = window()
        .local_storage()
        .unwrap()
        .unwrap()
        .get_item(ACK_KEY)
        .unwrap();
    assert_eq!(stored.as_deref(), Some("1"));
    drop(page);

    let again = open("/items", Storage::Leave).await;
    assert!(
        again.q("[role=\"dialog\"]").is_none(),
        "an acknowledged visitor is not asked again"
    );
}

#[wasm_bindgen_test]
async fn gate_does_not_crash_when_storage_throws() {
    let _broken = BrokenStorage::install();
    let page = open("/", Storage::Leave).await;
    let button = page
        .q("[role=\"dialog\"] button")
        .expect("gate shows even if storage throws");
    button.click();
    tick().await;
    assert!(
        page.q("[role=\"dialog\"]").is_none(),
        "gate closes for this visit"
    );
    // The acknowledgement lives in memory for the rest of the page's life.
    drop(page);
    let again = open("/", Storage::Leave).await;
    assert!(again.q("[role=\"dialog\"]").is_none());
}

// ---- search palette ----

#[wasm_bindgen_test]
async fn palette_opens_on_ctrl_k_and_navigates_on_enter() {
    let page = open("/", Storage::Acked).await;
    assert!(page.q("[data-palette]").is_none(), "palette starts closed");

    key_event(document().body().unwrap().as_ref(), "k", true);
    tick().await;
    assert!(
        page.q("[data-palette]").is_some(),
        "Ctrl+K opens the palette"
    );
    let input: HtmlInputElement = page
        .q("[data-palette] input")
        .expect("palette has a search box")
        .unchecked_into();
    assert_eq!(
        document().active_element().as_ref(),
        Some(input.as_ref()),
        "search box has focus"
    );

    input.set_value("iron");
    input_event(&input);
    tick().await;
    let first = page.text("[data-palette] [role=\"option\"]");
    assert!(first.contains("Iron Sword"), "first hit was {first:?}");

    key_event(input.as_ref(), "Enter", false);
    tick().await;
    assert_eq!(window().location().pathname().unwrap(), "/items/iron_sword/");
    assert!(
        page.q("[data-palette]").is_none(),
        "palette closes after navigating"
    );
}

#[wasm_bindgen_test]
async fn palette_closes_on_escape_and_opens_on_meta_k() {
    let page = open("/", Storage::Acked).await;
    let body: web_sys::EventTarget = document().body().unwrap().into();
    let init = KeyboardEventInit::new();
    init.set_key("k");
    init.set_meta_key(true);
    init.set_bubbles(true);
    body.dispatch_event(
        &KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap(),
    )
    .unwrap();
    tick().await;
    assert!(
        page.q("[data-palette]").is_some(),
        "Cmd+K opens the palette"
    );
    key_event(&body, "Escape", false);
    tick().await;
    assert!(page.q("[data-palette]").is_none());
}

// ---- router and nav ----

#[wasm_bindgen_test]
async fn nav_has_the_brand_and_the_links_in_spec_order() {
    let page = open("/", Storage::Acked).await;
    assert!(page.text("nav").contains("DHAYAVAR HANDBOOK"));
    let links = page.host.query_selector_all("nav [data-nav] a").unwrap();
    let labels: Vec<String> = (0..links.length())
        .map(|i| {
            links
                .item(i)
                .unwrap()
                .text_content()
                .unwrap_or_default()
                .trim()
                .to_string()
        })
        .collect();
    assert_eq!(
        labels,
        [
            "Items",
            "Monsters",
            "NPCs",
            "Conditions",
            "Quests",
            "Maps",
            "Calculator",
            "Wayfinder"
        ]
    );
}

#[wasm_bindgen_test]
async fn clicking_an_internal_link_navigates_without_reloading() {
    let page = open("/", Storage::Acked).await;
    let marker = "still-the-same-page";
    js_sys::Reflect::set(&window(), &"__marker".into(), &marker.into()).unwrap();
    page.q("footer a[href=\"/credits/\"]").unwrap().click();
    tick().await;
    tick().await;
    assert_eq!(window().location().pathname().unwrap(), "/credits/");
    assert!(page.text("main h1").to_lowercase().contains("credits"));
    let kept = js_sys::Reflect::get(&window(), &"__marker".into()).unwrap();
    assert_eq!(
        kept.as_string().as_deref(),
        Some(marker),
        "page must not have reloaded"
    );

    // Back button restores the previous page.
    window().history().unwrap().back().unwrap();
    gloo_wait().await;
    assert_eq!(window().location().pathname().unwrap(), "/");
}

#[wasm_bindgen_test]
async fn unknown_path_shows_not_found_with_footer() {
    let page = open("/no/such/page", Storage::Acked).await;
    assert!(page.text("main").to_lowercase().contains("not found"));
    assert!(page.q("footer").is_some());
}

/// `popstate` fires asynchronously after `history.back()`.
async fn gloo_wait() {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        window()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 50)
            .unwrap();
    });
    wasm_bindgen_futures::JsFuture::from(promise).await.unwrap();
    tick().await;
}
