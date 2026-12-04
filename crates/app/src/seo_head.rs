//! Keeps the document head (title, description, canonical link, robots) in
//! step with the page shown. Prerendered files already carry the right head
//! for the page they were loaded as; this follows in-app navigation, using
//! the same `meta_for` the build used.

use crate::data::use_dataset;
use crate::router::use_router;
use dhayavar_game_logic::routes::Route;
use dhayavar_game_logic::seo::{canonical_url, meta_for};
use dhayavar_game_logic::site::SITE_NAME;
use leptos::prelude::*;

/// The `<head>` element's child matching `selector`, created from `tag` when missing.
fn head_element(selector: &str, tag: &str, attrs: &[(&str, &str)]) -> Option<web_sys::Element> {
    let doc = document();
    if let Ok(Some(found)) = doc.query_selector(selector) {
        return Some(found);
    }
    let head = doc.query_selector("head").ok().flatten()?;
    let el = doc.create_element(tag).ok()?;
    for (k, v) in attrs {
        el.set_attribute(k, v).ok()?;
    }
    head.append_child(&el).ok()?;
    Some(el)
}

fn set_robots(noindex: bool) {
    let existing = document().query_selector("meta[name=robots]").ok().flatten();
    match (noindex, existing) {
        (true, None) => {
            head_element("meta[name=robots]", "meta", &[("name", "robots"), ("content", "noindex")]);
        }
        (false, Some(el)) => el.remove(),
        _ => {}
    }
}

fn set_head(title: &str, description: &str, canonical: Option<&str>, noindex: bool) {
    document().set_title(title);
    if let Some(el) = head_element("meta[name=description]", "meta", &[("name", "description")]) {
        let _ = el.set_attribute("content", description);
    }
    match canonical {
        Some(url) => {
            if let Some(el) = head_element("link[rel=canonical]", "link", &[("rel", "canonical")]) {
                let _ = el.set_attribute("href", url);
            }
        }
        None => {
            if let Ok(Some(el)) = document().query_selector("link[rel=canonical]") {
                el.remove();
            }
        }
    }
    set_robots(noindex);
}

/// Renders nothing; updates the head whenever the page or the data changes.
#[component]
pub fn SeoHead() -> impl IntoView {
    let router = use_router();
    let dataset = use_dataset();
    Effect::new(move |_| {
        let route = router.route();
        // Until the data is here the head stays as the prerendered file (or
        // the plain shell) had it.
        let Some(Ok(ds)) = dataset.get() else { return };
        let origin = window().location().origin().unwrap_or_default();
        match route.as_ref().and_then(|r| meta_for(r, &ds)) {
            Some(meta) => {
                let route = route.unwrap_or(Route::Home);
                set_head(&meta.title, &meta.description, Some(&canonical_url(&origin, &route)), meta.noindex);
            }
            None => set_head(&format!("Page not found · {SITE_NAME}"), "There is nothing at this address.", None, true),
        }
    });
}
