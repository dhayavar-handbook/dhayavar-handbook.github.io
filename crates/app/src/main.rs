#[cfg(target_arch = "wasm32")]
fn main() {
    // The prerendered page (plain HTML for crawlers and the first paint) gives way to the app.
    if let Some(prerendered) = leptos::prelude::document().get_element_by_id("prerender") {
        prerendered.remove();
    }
    leptos::mount::mount_to_body(dhayavar_app::App);
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    eprintln!("dhayavar-app runs in the browser; build it with `trunk build` in crates/app");
}
