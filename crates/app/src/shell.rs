//! The frame around every page: navigation, content area, footer, the
//! search palette and the spoiler gate.

use crate::data::{provide_dataset, use_dataset};
use crate::footer::Footer;
use crate::nav::Nav;
use crate::pages::Pages;
use crate::palette::{provide_palette_state, Palette};
use crate::router::AppRouter;
use crate::seo_head::SeoHead;
use crate::spoiler::SpoilerGate;
use crate::ROOT_ID;
use leptos::prelude::*;

#[component]
pub fn Shell() -> impl IntoView {
    provide_dataset();
    provide_palette_state();
    let dataset = use_dataset();

    // Pages need the data; say plainly when it cannot arrive.
    let banner = move || match dataset.get() {
        Some(Err(e)) => Some(
            view! { <p class="banner" role="alert">"The game data could not be loaded: " {e}</p> },
        ),
        _ => None,
    };

    view! {
        <AppRouter>
            <div id=ROOT_ID class="shell">
                <SeoHead/>
                <Nav/>
                {banner}
                <main id="main" class="main">
                    <Pages/>
                </main>
                <Footer/>
                <Palette/>
                <SpoilerGate/>
            </div>
        </AppRouter>
    }
}
