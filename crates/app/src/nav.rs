//! The flat top navigation bar: brand, the eight sections, search.

use crate::palette::PaletteState;
use crate::router::use_router;
use dhayavar_game_logic::routes::{Route, NAV};
use leptos::prelude::*;

#[component]
pub fn Nav() -> impl IntoView {
    let router = use_router();
    let PaletteState(palette) = expect_context::<PaletteState>();

    let links = NAV
        .into_iter()
        .map(|(label, section)| {
            let href = section.path();
            let current = {
                let section = section.clone();
                move || router.route().is_some_and(|r| r.in_section(&section))
            };
            view! {
                <li>
                    <a href=href aria-current=move || current().then_some("page")>{label}</a>
                </li>
            }
        })
        .collect_view();

    view! {
        <nav class="nav" aria-label="Main">
            <a class="brand" href=Route::Home.path()>"DHAYAVAR HANDBOOK"</a>
            <ul class="nav-links" data-nav>{links}</ul>
            <button class="nav-search" type="button" aria-label="Search" on:click=move |_| palette.set(true)>
                "SEARCH "
                <kbd>"Ctrl K"</kbd>
            </button>
        </nav>
    }
}
