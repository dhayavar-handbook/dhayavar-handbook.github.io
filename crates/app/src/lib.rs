//! Dhayavar Handbook web app.

use leptos::prelude::*;

/// Id of the element the app renders its root into.
pub const ROOT_ID: &str = "app-root";

/// Root component: a hello page for now.
#[component]
pub fn App() -> impl IntoView {
    view! {
        <main id=ROOT_ID>
            <h1>"Dhayavar Handbook"</h1>
            <p>"Unofficial fan site for Andor's Trail."</p>
        </main>
    }
}
