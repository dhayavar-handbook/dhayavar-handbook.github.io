#![cfg(target_arch = "wasm32")]
//! Browser tests for the gzip loader: the real `DecompressionStream`, fed
//! with bytes the browser's own `CompressionStream` produced.

use dhayavar_app::data::gunzip;
use js_sys::Uint8Array;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use wasm_bindgen_test::*;
use web_sys::Response;

wasm_bindgen_test_configure!(run_in_browser);

async fn gzip(bytes: &[u8]) -> Vec<u8> {
    let compress = js_sys::Function::new_with_args(
        "bytes",
        "return new Response(new Blob([bytes]).stream().pipeThrough(new CompressionStream('gzip')))\
         .arrayBuffer().then(b => new Uint8Array(b));",
    );
    let promise: js_sys::Promise = compress
        .call1(&JsValue::NULL, &Uint8Array::from(bytes))
        .unwrap()
        .unchecked_into();
    let gz: Uint8Array = JsFuture::from(promise).await.unwrap().unchecked_into();
    gz.to_vec()
}

fn response_of(mut bytes: Vec<u8>) -> Response {
    Response::new_with_opt_u8_array(Some(&mut bytes)).unwrap()
}

/// A payload big enough to arrive in more than one chunk and to compress well.
fn payload() -> Vec<u8> {
    (0..300_000u32).map(|i| (i % 251) as u8).collect()
}

#[wasm_bindgen_test]
async fn gunzip_returns_the_decoded_bytes() {
    let data = payload();
    let out = gunzip(response_of(gzip(&data).await), data.len())
        .await
        .unwrap();
    assert_eq!(out, data);
}

#[wasm_bindgen_test]
async fn gunzip_refuses_output_larger_than_the_announced_size() {
    let data = payload();
    let err = gunzip(response_of(gzip(&data).await), data.len() - 1)
        .await
        .unwrap_err();
    assert!(err.contains("larger than"), "{err}");
}

#[wasm_bindgen_test]
async fn gunzip_reports_data_that_is_not_gzip() {
    let err = gunzip(response_of(b"definitely not gzip".to_vec()), 1000)
        .await
        .unwrap_err();
    assert!(!err.is_empty());
}
