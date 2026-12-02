#![cfg(target_arch = "wasm32")]

use dhayavar_app::{App, ROOT_ID};
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

#[wasm_bindgen_test]
fn app_mounts_its_root_node_into_the_body() {
    leptos::mount::mount_to_body(App);
    let doc = leptos::prelude::document();
    let root = doc.get_element_by_id(ROOT_ID).expect("mount node must exist");
    assert!(root.text_content().unwrap_or_default().contains("Dhayavar Handbook"));
    assert_eq!(root.parent_element().unwrap().tag_name(), "BODY");
}

