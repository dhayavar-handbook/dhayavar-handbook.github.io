//! Path-based router on the History API.
//!
//! Pages live at real paths (`/items/wolf`), not hash routes, so search
//! engines can index them. Ordinary `<a href>` links work everywhere; this
//! module intercepts clicks on same-origin links that are pages of the site
//! and switches the page without a reload.

use crate::listen::on_window;
use dhayavar_game_logic::routes::Route;
use leptos::ev;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;

/// Handle to the current location, shared through context.
#[derive(Clone, Copy)]
pub struct Router {
    /// Path of the current page (no query string or fragment).
    path: RwSignal<String>,
    /// Query string of the current location, without the `?`.
    query: RwSignal<String>,
}

impl Router {
    /// The page for the current location; `None` means "not found".
    pub fn route(&self) -> Option<Route> {
        Route::parse(&self.path.get())
    }

    /// The value of query parameter `name` in the current location, decoded.
    pub fn query_param(&self, name: &str) -> Option<String> {
        self.query.with(|q| param_of(q, name))
    }

    /// The query string of the current location, without the `?`.
    pub fn search(&self) -> String {
        self.query.get()
    }

    /// Shows `target` in place of the current history entry (no new entry, no scroll reset).
    pub fn replace(&self, target: &str) {
        if let Ok(history) = window().history() {
            let _ = history.replace_state_with_url(&JsValue::NULL, "", Some(target));
        }
        self.path.set(path_of(target).to_string());
        self.query.set(query_of(target).to_string());
    }

    /// Shows `target` (a path, possibly with query or fragment) and adds a
    /// history entry.
    pub fn navigate(&self, target: &str) {
        if let Ok(history) = window().history() {
            // A failure here (sandboxed frame) leaves the address bar as it was;
            // the page still switches.
            let _ = history.push_state_with_url(&JsValue::NULL, "", Some(target));
        }
        self.path.set(path_of(target).to_string());
        self.query.set(query_of(target).to_string());
        if let Some(top) = document().document_element() {
            top.set_scroll_top(0);
        }
    }
}

/// The router of the surrounding [`AppRouter`].
pub fn use_router() -> Router {
    expect_context::<Router>()
}

/// The query part of `target`: after the `?`, before any `#`; empty if none.
fn query_of(target: &str) -> &str {
    let before_fragment = target.split('#').next().unwrap_or("");
    before_fragment.split_once('?').map_or("", |(_, q)| q)
}

/// The decoded value of parameter `name` in query string `query`.
fn param_of(query: &str, name: &str) -> Option<String> {
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| decode_component(v))
}

/// Percent-decodes a query value (`%20` and `+` become spaces); a malformed
/// escape is kept as written.
fn decode_component(v: &str) -> String {
    let bytes = v.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (bytes[i], hex) {
            (b'+', _) => out.push(b' '),
            (b'%', Some(byte)) => {
                out.push(byte);
                i += 2;
            }
            (b, _) => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn current_query() -> String {
    window()
        .location()
        .search()
        .unwrap_or_default()
        .trim_start_matches('?')
        .to_string()
}

/// The path part of `target`: everything before a `?` or `#`.
fn path_of(target: &str) -> &str {
    target.split(['?', '#']).next().unwrap_or("")
}

/// The in-app path to show for a click on a link whose resolved address is
/// `href`, or `None` when the browser should handle it itself: another
/// origin, or a same-origin address that is not a page (a data file, an
/// image), where a real request gives the right behaviour.
pub fn page_path(href: &str, origin: &str) -> Option<String> {
    let rest = href.strip_prefix(origin)?;
    if !rest.starts_with('/') {
        return None;
    }
    Route::parse(rest).map(|_| rest.to_string())
}

/// The browser's current path. A retired path (`/categories`) is replaced in
/// the address bar by the page that took over, so old links keep working.
fn current_path() -> String {
    let path = window()
        .location()
        .pathname()
        .unwrap_or_else(|_| "/".to_string());
    match Route::redirect(&path) {
        Some(route) => {
            let target = route.path();
            if let Ok(history) = window().history() {
                let _ = history.replace_state_with_url(&JsValue::NULL, "", Some(&target));
            }
            target
        }
        None => path,
    }
}

/// Provides the [`Router`] to its children and wires the browser to it:
/// back/forward (`popstate`) and clicks on internal links.
#[component]
pub fn AppRouter(children: Children) -> impl IntoView {
    let router = Router {
        path: RwSignal::new(current_path()),
        query: RwSignal::new(current_query()),
    };
    provide_context(router);

    on_window(ev::popstate, move |_| {
        router.path.set(current_path());
        router.query.set(current_query());
    });
    on_window(ev::click, move |event| {
        if event.default_prevented() || event.button() != 0 {
            return;
        }
        if event.ctrl_key() || event.meta_key() || event.shift_key() || event.alt_key() {
            return;
        }
        let Some(target) = event
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
        else {
            return;
        };
        let Ok(Some(anchor)) = target.closest("a[href]") else {
            return;
        };
        let anchor: web_sys::HtmlAnchorElement = anchor.unchecked_into();
        let opens_elsewhere = !matches!(anchor.target().as_str(), "" | "_self");
        let raw = anchor.get_attribute("href").unwrap_or_default();
        if opens_elsewhere || anchor.has_attribute("download") || raw.starts_with('#') {
            return;
        }
        let origin = window().location().origin().unwrap_or_default();
        if let Some(path) = page_path(&anchor.href(), &origin) {
            event.prevent_default();
            router.navigate(&path);
        }
    });

    children()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORIGIN: &str = "https://handbook.example";

    #[test]
    fn same_origin_pages_are_intercepted() {
        assert_eq!(
            page_path("https://handbook.example/items/wolf", ORIGIN).as_deref(),
            Some("/items/wolf")
        );
        assert_eq!(
            page_path("https://handbook.example/", ORIGIN).as_deref(),
            Some("/")
        );
        assert_eq!(
            page_path("https://handbook.example/items?focus=a#b", ORIGIN).as_deref(),
            Some("/items?focus=a#b")
        );
    }

    #[test]
    fn other_origins_are_left_to_the_browser() {
        assert_eq!(page_path("https://play.google.com/store", ORIGIN), None);
        // A host that merely starts with the origin's text is another origin.
        assert_eq!(
            page_path("https://handbook.example.evil.test/items", ORIGIN),
            None
        );
    }

    #[test]
    fn same_origin_files_that_are_not_pages_are_left_to_the_browser() {
        assert_eq!(
            page_path("https://handbook.example/data/core.bin.gz", ORIGIN),
            None
        );
        assert_eq!(
            page_path("https://handbook.example/maps/a.png", ORIGIN),
            None
        );
        assert_eq!(
            page_path("https://handbook.example/robots.txt", ORIGIN),
            None
        );
    }

    #[test]
    fn path_of_drops_query_and_fragment() {
        assert_eq!(path_of("/items?x=1"), "/items");
        assert_eq!(path_of("/items#top"), "/items");
        assert_eq!(path_of("/items"), "/items");
    }
}

#[cfg(test)]
mod query_tests {
    use super::*;

    #[test]
    fn query_of_is_what_follows_the_question_mark_up_to_the_fragment() {
        assert_eq!(query_of("/maps/a?focus=wolf#x"), "focus=wolf");
        assert_eq!(query_of("/maps/a"), "");
        assert_eq!(query_of("/maps/a#frag?not=query"), "");
    }

    #[test]
    fn params_are_decoded_and_missing_ones_are_none() {
        assert_eq!(param_of("a=1&focus=cave%20exit+2", "focus").as_deref(), Some("cave exit 2"));
        assert_eq!(param_of("a=1", "focus"), None);
        assert_eq!(param_of("focus=100%", "focus").as_deref(), Some("100%"));
        assert_eq!(param_of("focus=%zz", "focus").as_deref(), Some("%zz"));
    }
}
