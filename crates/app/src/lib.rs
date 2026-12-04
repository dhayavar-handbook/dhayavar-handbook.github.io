//! Dhayavar Handbook web app.

pub mod data;
pub mod detail;
pub mod footer;
pub mod icon;
pub mod listen;
pub mod nav;
pub mod pages;
pub mod palette;
pub mod router;
pub mod seo_head;
pub mod shell;
pub mod table;
pub mod spoiler;

use leptos::prelude::*;

/// Id of the element the app renders its root into.
pub const ROOT_ID: &str = "app-root";

/// Root component: the app shell. A dataset provided by an ancestor (tests)
/// is used instead of fetching one.
#[component]
pub fn App() -> impl IntoView {
    view! { <shell::Shell/> }
}
