//! Choosing a map (by search) and a tile on it (by clicking its picture).

use crate::data::use_map_images;
use dhayavar_model::Dataset;
use leptos::prelude::*;
use std::rc::Rc;

/// A search box listing the maps that match; picking one calls `on_pick` with the map id.
#[component]
pub fn MapSearch(
    ds: Rc<Dataset>,
    /// Which end this picks (`start` or `end`), for the test hooks.
    which: &'static str,
    on_pick: Callback<String>,
) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let ds = StoredValue::new_local(ds);
    let results = move || {
        let q = query.get().trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        ds.with_value(|ds| {
            ds.maps
                .iter()
                .filter(|m| m.name.to_lowercase().contains(&q) || m.id.contains(&q))
                .take(8)
                .map(|m| (m.id.clone(), m.name.clone()))
                .collect()
        })
    };
    view! {
        <div class="way-search">
            <input type="search" data-way-search=which placeholder="Find a map…" aria-label=format!("Find the {which} map")
                autocomplete="off" spellcheck="false"
                prop:value=move || query.get() on:input=move |e| query.set(event_target_value(&e))/>
            <ul class="map-results" data-way-results=which>
                {move || {
                    results()
                        .into_iter()
                        .map(|(id, name)| {
                            view! {
                                <li>
                                    <button type="button" class="btn-link" data-way-map=id.clone()
                                        on:click=move |_| {
                                            query.set(String::new());
                                            on_pick.run(id.clone());
                                        }>{name}</button>
                                </li>
                            }
                        })
                        .collect_view()
                }}
            </ul>
        </div>
    }
}

/// The picture of map `map` at its natural size; clicking a tile calls `on_pick`
/// with it. The picked tile is outlined.
#[component]
pub fn TilePicker(
    ds: Rc<Dataset>,
    map: Signal<Option<String>>,
    tile: Signal<Option<(u32, u32)>>,
    which: &'static str,
    on_pick: Callback<(u32, u32)>,
) -> impl IntoView {
    let images = use_map_images();
    let ds = StoredValue::new_local(ds);
    let size = move || {
        let id = map.get()?;
        ds.with_value(|ds| ds.maps.iter().find(|m| m.id == id).map(|m| (m.width, m.height)))
    };
    move || {
        let (w, h) = size()?;
        let id = map.get()?;
        let image = images.get().and_then(Result::ok).and_then(|i| i.maps.get(&id).cloned());
        let Some(image) = image else {
            return Some(view! { <p class="status">"No picture of this map."</p> }.into_any());
        };
        let on_click = move |e: web_sys::MouseEvent| {
            use wasm_bindgen::JsCast;
            let Some(img) = e.current_target().and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok()) else { return };
            let (cw, ch) = (f64::from(img.client_width()), f64::from(img.client_height()));
            if cw <= 0.0 || ch <= 0.0 {
                return;
            }
            let x = (f64::from(e.offset_x()) / cw * f64::from(w)).floor().clamp(0.0, f64::from(w) - 1.0) as u32;
            let y = (f64::from(e.offset_y()) / ch * f64::from(h)).floor().clamp(0.0, f64::from(h) - 1.0) as u32;
            on_pick.run((x, y));
        };
        let marker = move || {
            tile.get().map(|(x, y)| {
                let style = format!("left:{}%;top:{}%;width:{}%;height:{}%", f64::from(x) / f64::from(w) * 100.0, f64::from(y) / f64::from(h) * 100.0, 100.0 / f64::from(w), 100.0 / f64::from(h));
                view! { <span class="way-tile" data-way-tile=which style=style></span> }
            })
        };
        Some(
            view! {
                <div class="way-picker" data-way-picker=which>
                    <div class="way-picker-frame">
                        <img on:click=on_click data-way-click=which alt=format!("Map {id}") draggable="false" src=format!("/maps/{}", image.file) width=image.width height=image.height/>
                        {marker}
                    </div>
                </div>
            }
            .into_any(),
        )
    }
}
