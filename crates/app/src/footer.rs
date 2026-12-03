//! Footer shown on every page: the unofficial-fan-site notice, links to the
//! game, the single contact address and the version of the game data.

use crate::data::use_dataset;
use dhayavar_game_logic::routes::Route;
use dhayavar_game_logic::site::{CONTACT_EMAIL, FORUM_URL, PLAY_STORE_URL, SITE_NAME};
use leptos::prelude::*;

#[component]
pub fn Footer() -> impl IntoView {
    let dataset = use_dataset();
    let version = move || {
        dataset
            .get()
            .and_then(Result::ok)
            .map(|ds| ds.version.clone())
            .filter(|v| !v.is_empty())
    };

    view! {
        <footer class="footer">
            <p>
                {SITE_NAME}
                " is an unofficial fan site for the game Andor's Trail. It is not affiliated with or endorsed by the game's team. "
                <a href=Route::Credits.path()>"Credits and attribution"</a>
            </p>
            <p>
                "The game: "
                <a href=PLAY_STORE_URL rel="noopener">"Google Play"</a>
                " · "
                <a href=FORUM_URL rel="noopener">"forum"</a>
            </p>
            <p>
                "Corrections to the data, or a bug? Write to "
                <a href=format!("mailto:{CONTACT_EMAIL}")>{CONTACT_EMAIL}</a>
                "."
            </p>
            {move || version().map(|v| view! { <p class="footer-version">"Game data version: " {v}</p> })}
        </footer>
    }
}
