//! Loading the site data: the manifest, then the core blob.
//!
//! The core blob is served gzip-compressed and decoded here with the
//! browser's `DecompressionStream`, so no decoder is shipped in the WASM.
//! The decoded size is capped at the manifest's `bytes_raw` so a corrupt or
//! hostile file cannot make the page allocate without bound.

use dhayavar_model::blob::FORMAT_VERSION;
use dhayavar_model::{Dataset, Manifest, MapDetails, MapImages, TextBlob, WayData};
use js_sys::{Reflect, Uint8Array};
use leptos::prelude::*;
use std::rc::Rc;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{ReadableStream, ReadableStreamDefaultReader, Response};

/// The dataset as it loads: `None` while loading, then the data or why it
/// could not be loaded. Shared by every component through context.
pub type DatasetResource = LocalResource<Result<Rc<Dataset>, String>>;

/// Where the manifest lives. Absolute, so it works from any page path.
const MANIFEST_URL: &str = "/data/manifest.json";

/// A resource that is already loaded with `dataset`: for tests and previews.
pub fn resource_from(dataset: Dataset) -> DatasetResource {
    let dataset = Rc::new(dataset);
    LocalResource::new(move || {
        let dataset = dataset.clone();
        async move { Ok(dataset) }
    })
}

/// Starts fetching the dataset and shares it through context, unless an
/// ancestor already provided one.
pub fn provide_dataset() {
    if use_context::<DatasetResource>().is_none() {
        provide_context(LocalResource::new(|| async { load().await }));
    }
}

/// The quest log text, loaded when a quest page first asks for it.
pub type TextResource = LocalResource<Result<Rc<TextBlob>, String>>;

/// A text resource that is already loaded: for tests and previews.
pub fn text_resource_from(text: TextBlob) -> TextResource {
    let text = Rc::new(text);
    LocalResource::new(move || {
        let text = text.clone();
        async move { Ok(text) }
    })
}

/// The quest text: an ancestor's resource (tests) wins, otherwise the caller
/// starts the fetch (the browser caches the file between visits).
pub fn use_text() -> TextResource {
    if let Some(text) = use_context::<TextResource>() {
        return text;
    }
    LocalResource::new(|| async { load_text().await })
}

/// The decoded bytes of the data blob `name` (`text`, `maps`).
async fn load_blob(name: &str) -> Result<Vec<u8>, String> {
    let manifest = fetch_manifest().await?;
    let file = manifest
        .file(name)
        .ok_or_else(|| format!("manifest.json lists no {name} data"))?;
    let response = fetch(&format!("/data/{}", file.name_hashed)).await?;
    gunzip(response, file.bytes_raw as usize).await
}

async fn load_text() -> Result<Rc<TextBlob>, String> {
    let bytes = load_blob("text").await?;
    let text = TextBlob::from_bytes(&bytes).map_err(|e| e.to_string())?;
    Ok(Rc::new(text))
}

/// Objects of every map (the `maps` blob), loaded when a map page first needs them.
pub type MapDetailsResource = LocalResource<Result<Rc<MapDetails>, String>>;

/// Map objects that are already loaded: for tests and previews.
pub fn map_details_resource_from(details: MapDetails) -> MapDetailsResource {
    let details = Rc::new(details);
    LocalResource::new(move || {
        let details = details.clone();
        async move { Ok(details) }
    })
}

/// The map objects: an ancestor's resource (tests) wins, otherwise the
/// caller starts the fetch.
pub fn use_map_details() -> MapDetailsResource {
    if let Some(d) = use_context::<MapDetailsResource>() {
        return d;
    }
    LocalResource::new(|| async {
        let bytes = load_blob("maps").await?;
        let details = MapDetails::from_bytes(&bytes).map_err(|e| e.to_string())?;
        Ok(Rc::new(details))
    })
}

/// `maps/maps.json`: which image file shows each map.
pub type MapImagesResource = LocalResource<Result<Rc<MapImages>, String>>;

/// Map images that are already known: for tests and previews.
pub fn map_images_resource_from(images: MapImages) -> MapImagesResource {
    let images = Rc::new(images);
    LocalResource::new(move || {
        let images = images.clone();
        async move { Ok(images) }
    })
}

pub fn use_map_images() -> MapImagesResource {
    if let Some(i) = use_context::<MapImagesResource>() {
        return i;
    }
    LocalResource::new(|| async {
        let text = fetch("/maps/maps.json").await?.text().map_err(js_err)?;
        let text = JsFuture::from(text)
            .await
            .map_err(js_err)?
            .as_string()
            .unwrap_or_default();
        let images: MapImages =
            serde_json::from_str(&text).map_err(|e| format!("maps.json does not parse: {e}"))?;
        Ok(Rc::new(images))
    })
}

/// The shared dataset resource. Panics if [`provide_dataset`] was not called.
pub fn use_dataset() -> DatasetResource {
    expect_context::<DatasetResource>()
}

/// Collects decoded chunks and refuses to hold more than `cap` bytes.
pub struct CappedBuf {
    cap: usize,
    buf: Vec<u8>,
}

impl CappedBuf {
    pub fn new(cap: usize) -> Self {
        // The capacity is a hint from the manifest; do not trust it for the
        // up-front allocation beyond a sane bound.
        Self {
            cap,
            buf: Vec::with_capacity(cap.min(1 << 24)),
        }
    }

    pub fn push(&mut self, chunk: &[u8]) -> Result<(), String> {
        if self.buf.len() + chunk.len() > self.cap {
            return Err(format!(
                "the data is larger than the {} bytes its manifest announces",
                self.cap
            ));
        }
        self.buf.extend_from_slice(chunk);
        Ok(())
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }
}

/// The data build leaves `Dataset::version` empty; the manifest says which
/// game release the data came from (its tag, e.g. `0.8.19`), or failing that
/// the shortened game commit, so pages can say which game data they show.
pub fn fill_version(dataset: &mut Dataset, manifest: &Manifest) {
    if !dataset.version.is_empty() {
        return;
    }
    if let Some(release) = manifest.game_version.as_ref().filter(|v| !v.is_empty()) {
        dataset.version = release.clone();
    } else if let Some(commit) = &manifest.game_commit {
        dataset.version = commit.chars().take(7).collect();
    }
}

async fn fetch_manifest() -> Result<Manifest, String> {
    let manifest: Manifest = {
        let text = fetch(MANIFEST_URL).await?.text().map_err(js_err)?;
        let text = JsFuture::from(text)
            .await
            .map_err(js_err)?
            .as_string()
            .unwrap_or_default();
        serde_json::from_str(&text).map_err(|e| format!("manifest.json does not parse: {e}"))?
    };
    if manifest.format != FORMAT_VERSION {
        return Err(format!(
            "the site data uses format {} but this app reads format {}: reload the page",
            manifest.format, FORMAT_VERSION
        ));
    }
    Ok(manifest)
}

async fn load() -> Result<Rc<Dataset>, String> {
    let manifest = fetch_manifest().await?;
    let core = manifest
        .file("core")
        .ok_or("manifest.json lists no core data")?;
    let response = fetch(&format!("/data/{}", core.name_hashed)).await?;
    let bytes = gunzip(response, core.bytes_raw as usize).await?;
    let mut dataset = Dataset::from_bytes(&bytes).map_err(|e| e.to_string())?;
    fill_version(&mut dataset, &manifest);
    Ok(Rc::new(dataset))
}

fn js_err(e: JsValue) -> String {
    e.as_string()
        .or_else(|| {
            Reflect::get(&e, &"message".into())
                .ok()
                .and_then(|m| m.as_string())
        })
        .unwrap_or_else(|| format!("{e:?}"))
}

async fn fetch(url: &str) -> Result<Response, String> {
    let response = JsFuture::from(window().fetch_with_str(url))
        .await
        .map_err(js_err)?;
    let response: Response = response
        .dyn_into()
        .map_err(|_| "fetch returned something other than a response".to_string())?;
    if !response.ok() {
        return Err(format!("{url}: HTTP {}", response.status()));
    }
    Ok(response)
}

/// `body.pipeThrough(new DecompressionStream('gzip'))`, called through
/// reflection: web-sys binds `DecompressionStream` only behind its
/// unstable-API cfg, which would need a build flag for the whole workspace.
fn gunzip_stream(body: &ReadableStream) -> Result<ReadableStream, String> {
    let global = js_sys::global();
    let ctor: js_sys::Function = Reflect::get(&global, &"DecompressionStream".into())
        .map_err(js_err)?
        .dyn_into()
        .map_err(|_| "this browser has no DecompressionStream; update the browser".to_string())?;
    let decoder = Reflect::construct(&ctor, &js_sys::Array::of1(&"gzip".into())).map_err(js_err)?;
    let pipe: js_sys::Function = Reflect::get(body, &"pipeThrough".into())
        .map_err(js_err)?
        .unchecked_into();
    pipe.call1(body, &decoder)
        .map_err(js_err)?
        .dyn_into()
        .map_err(|_| "pipeThrough returned no stream".to_string())
}

/// Streams the response body through `DecompressionStream('gzip')`, giving up
/// as soon as the output passes `cap` bytes.
pub async fn gunzip(response: Response, cap: usize) -> Result<Vec<u8>, String> {
    let body = response.body().ok_or("the response has no body")?;
    let decoded = gunzip_stream(&body)?;
    let reader: ReadableStreamDefaultReader = decoded.get_reader().unchecked_into();
    let mut out = CappedBuf::new(cap);
    loop {
        let step = JsFuture::from(reader.read()).await.map_err(js_err)?;
        if Reflect::get(&step, &"done".into())
            .map_err(js_err)?
            .as_bool()
            .unwrap_or(true)
        {
            break;
        }
        let chunk: Uint8Array = Reflect::get(&step, &"value".into())
            .map_err(js_err)?
            .unchecked_into();
        if let Err(e) = out.push(&chunk.to_vec()) {
            let _ = reader.cancel();
            return Err(e);
        }
    }
    Ok(out.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capped_buf_accepts_up_to_the_cap_and_rejects_past_it() {
        let mut b = CappedBuf::new(5);
        assert!(b.push(b"abc").is_ok());
        assert!(b.push(b"de").is_ok());
        assert!(b.push(b"f").is_err());
        assert_eq!(b.into_bytes(), b"abcde");
    }

    #[test]
    fn capped_buf_with_a_huge_cap_does_not_preallocate_it() {
        let b = CappedBuf::new(usize::MAX / 2);
        assert!(b.buf.capacity() <= 1 << 24);
    }

    fn manifest(commit: Option<&str>) -> Manifest {
        Manifest {
            format: FORMAT_VERSION,
            version: String::new(),
            files: vec![],
            game_commit: commit.map(str::to_string),
            game_version: None,
        }
    }

    #[test]
    fn empty_version_falls_back_to_the_short_game_commit_when_the_release_is_unknown() {
        let mut ds = Dataset::default();
        fill_version(
            &mut ds,
            &manifest(Some("e4511a05bc37938ac78bdf18b0a05eb813d546ee")),
        );
        assert_eq!(ds.version, "e4511a0");
    }

    #[test]
    fn a_version_the_data_carries_is_kept() {
        let mut ds = Dataset {
            version: "0.8.16".into(),
            ..Default::default()
        };
        fill_version(&mut ds, &manifest(Some("e4511a05bc37938a")));
        assert_eq!(ds.version, "0.8.16");
        let mut none = Dataset::default();
        fill_version(&mut none, &manifest(None));
        assert_eq!(none.version, "");
    }

    #[test]
    fn the_release_from_the_manifest_beats_the_commit() {
        let mut ds = Dataset::default();
        let mut m = manifest(Some("e4511a05bc37938ac78bdf18b0a05eb813d546ee"));
        m.game_version = Some("0.8.19".into());
        fill_version(&mut ds, &m);
        assert_eq!(ds.version, "0.8.19");
    }
}

/// Walkable grids and the route graph (the `way` blob), loaded only by the Wayfinder page.
pub type WayDataResource = LocalResource<Result<Rc<WayData>, String>>;

/// Way data that is already loaded: for tests and previews.
pub fn way_data_resource_from(way: WayData) -> WayDataResource {
    let way = Rc::new(way);
    LocalResource::new(move || {
        let way = way.clone();
        async move { Ok(way) }
    })
}

/// The way data: an ancestor's resource (tests) wins, otherwise the caller
/// starts the fetch.
pub fn use_way_data() -> WayDataResource {
    if let Some(w) = use_context::<WayDataResource>() {
        return w;
    }
    LocalResource::new(|| async {
        let bytes = load_blob("way").await?;
        Ok(Rc::new(WayData::from_bytes(&bytes).map_err(|e| e.to_string())?))
    })
}
