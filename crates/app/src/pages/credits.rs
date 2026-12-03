//! `/credits`: what the site is, who made the game, where the data and
//! graphics come from. Wording states origin and attribution only; it makes
//! no claim about licences or permissions.

use crate::data::use_dataset;
use dhayavar_game_logic::site::{
    CONTACT_EMAIL, CONTRIBUTORS_URL, FORUM_URL, GFX_CONTRIBUTORS_URL, PLAY_STORE_URL, SITE_NAME,
    SOURCE_URL,
};
use leptos::prelude::*;

#[component]
pub fn CreditsPage() -> impl IntoView {
    let dataset = use_dataset();
    let version = move || match dataset.get() {
        Some(Ok(ds)) if !ds.version.is_empty() => ds.version.clone(),
        Some(Ok(_)) => "not recorded".to_string(),
        Some(Err(_)) => "unavailable (the data did not load)".to_string(),
        None => "loading…".to_string(),
    };

    view! {
        <article class="page prose">
            <h1>"Credits"</h1>

            <section>
                <h2>"About this site"</h2>
                <p>
                    {SITE_NAME}
                    " is an unofficial fan site for the game Andor's Trail. It is not affiliated with or endorsed by the game's team."
                </p>
            </section>

            <section>
                <h2>"The game"</h2>
                <p>"Andor's Trail: Created and originally programmed by Oskar Wiksten."</p>
                <p>"Copyright 2013-2026 The Andor's Trail development team."</p>
                <ul>
                    <li><a href=PLAY_STORE_URL rel="noopener">"Andor's Trail on Google Play"</a></li>
                    <li><a href=FORUM_URL rel="noopener">"The game's forum"</a></li>
                    <li><a href=SOURCE_URL rel="noopener">"The game's source repository"</a></li>
                </ul>
            </section>

            <section>
                <h2>"Data and text"</h2>
                <p>
                    "The game's content is copyright its respective authors. The people who wrote it are listed in the game's "
                    <a href=CONTRIBUTORS_URL rel="noopener">"contributors file"</a>
                    "."
                </p>
            </section>

            <section>
                <h2>"Graphics"</h2>
                <p>
                    "The graphics come from many contributors; they are credited in the game's "
                    <a href=GFX_CONTRIBUTORS_URL rel="noopener">"graphics contributors file"</a>
                    "."
                </p>
            </section>

            <section>
                <h2>"Contact"</h2>
                <p>
                    "Corrections to the data and bug reports: "
                    <a href=format!("mailto:{CONTACT_EMAIL}")>{CONTACT_EMAIL}</a>
                    "."
                </p>
            </section>

            <section>
                <h2>"Data version"</h2>
                <p>"The data on this site was built from game version: " <strong>{version}</strong></p>
            </section>
        </article>
    }
}
