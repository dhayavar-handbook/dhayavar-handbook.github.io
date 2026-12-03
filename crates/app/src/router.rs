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
}

impl Router {
    /// The page for the current location; `None` means "not found".
    pub fn route(&self) -> Option<Route> {
        Route::parse(&self.path.get())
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
        if let Some(top) = document().document_element() {
            top.set_scroll_top(0);
        }
    }
}

/// The router of the surrounding [`AppRouter`].
pub fn use_router() -> Router {
    expect_context::<Router>()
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
    };
    provide_context(router);

    on_window(ev::popstate, move |_| router.path.set(current_path()));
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
