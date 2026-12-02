#[cfg(target_arch = "wasm32")]
fn main() {
    leptos::mount::mount_to_body(dhayavar_app::App);
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    eprintln!("dhayavar-app runs in the browser; build it with `trunk build` in crates/app");
}
