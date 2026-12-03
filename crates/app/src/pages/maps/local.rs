//! `/maps/<id>`: one map as a picture with markers for the monsters of its
//! spawn zones, signs, containers and exits. `?focus=<name>` highlights and centers a marker.

use super::viewport::{Viewport, ViewportCtl};
use crate::icon::Icon;
use super::viewport_math::Rect;
use super::{markers_of, Marker};
use crate::data::{use_map_details, use_map_images};
use crate::pages::common::with_data;
use crate::router::use_router;
use dhayavar_game_logic::routes::Route;
use dhayavar_model::{Dataset, MapIdx};
use leptos::prelude::*;
use std::rc::Rc;

/// Zoom used when centering on a marker asked for with `?focus=`.
const FOCUS_SCALE: f64 = 0.8;

#[component]
pub fn LocalMapPage(id: String) -> impl IntoView {
    view! {
        <article class="page-wide">
            {with_data(move |ds| match ds.maps.iter().position(|m| m.id == id) {
                Some(i) => view! { <LocalMap ds=ds.clone() idx=MapIdx(i as u32)/> }.into_any(),
                None => view! {
                    <h1>"Not found"</h1>
                    <p>"There is no map " <code>{id.clone()}</code> ". " <a href=Route::Maps.path()>"Back to the world map"</a></p>
                }
                .into_any(),
            })}
        </article>
    }
}

#[component]
fn LocalMap(ds: Rc<Dataset>, idx: MapIdx) -> impl IntoView {
    let router = use_router();
    let details = use_map_details();
    let images = use_map_images();
    let meta = ds.maps[idx.index()].clone();
    let ctl = ViewportCtl::new(Rect::new(0.0, 0.0, f64::from(meta.width) * 32.0, f64::from(meta.height) * 32.0));
    let selected = RwSignal::new(None::<usize>);
    let ds = StoredValue::new_local(ds);

    let image = Memo::new(move |_| {
        images.get().and_then(Result::ok).and_then(|i| i.maps.get(&meta.id).cloned())
    });
    let markers = Memo::new(move |_| -> Vec<Marker> {
        details
            .get()
            .and_then(Result::ok)
            .and_then(|d| d.get(idx).map(|detail| ds.with_value(|ds| markers_of(ds, detail))))
            .unwrap_or_default()
    });

    // ?focus=<name>: highlight what it names and center on the first one.
    let focus = Memo::new(move |_| router.query_param("focus").unwrap_or_default());
    // One effect owns bounds and focus so they happen in that order: the image
    // knows the true size, and a new size forgets any earlier centering.
    Effect::new(move |done: Option<String>| {
        let (f, list, img) = (focus.get(), markers.get(), image.get());
        let key = format!("{f}/{}/{}", list.len(), img.is_some());
        if done.as_deref() != Some(&key) {
            if let Some(i) = img {
                ctl.set_bounds(Rect::new(0.0, 0.0, f64::from(i.width), f64::from(i.height)));
            }
            if let Some(m) = list.iter().find(|m| m.matches(&f)) {
                ctl.focus_when_ready(m.center(), FOCUS_SCALE);
            }
        }
        key
    });

    let name = ds.with_value(|ds| ds.maps[idx.index()].name.clone());
    let overlay = move || {
        markers
            .get()
            .into_iter()
            .enumerate()
            .map(|(i, m)| {
                let focused = {
                    let keys = m.clone();
                    move || keys.matches(&focus.get())
                };
                let style = format!("left:{}px;top:{}px;width:{}px;height:{}px", m.rect.0, m.rect.1, m.rect.2.max(24.0), m.rect.3.max(24.0));
                view! {
                    <button type="button" class=format!("marker marker-{}", m.kind) class:is-focus=focused data-marker=m.key.clone()
                        data-marker-kind=m.kind style=style title=m.label.clone()
                        on:click=move |_| if !ctl.was_drag() { selected.set(Some(i)) }>
                        {match m.icon.clone() {
                            Some(icon) => view! { <Icon id=Some(icon) size=32/> }.into_any(),
                            None => view! { <span class="marker-label">{m.kind}</span> }.into_any(),
                        }}
                    </button>
                }
            })
            .collect_view()
    };

    let card = move || {
        let m = selected.get().and_then(|i| markers.with(|l| l.get(i).cloned()))?;
        let links = m.links.iter().map(|(text, href)| view! { <li><a href=href.clone()>{text.clone()}</a></li> }).collect_view();
        Some(view! {
            <div class="marker-card" data-marker-card>
                <p><strong>{m.label.clone()}</strong></p>
                <ul>{links}</ul>
                <button type="button" class="btn-link" on:click=move |_| selected.set(None)>"Close"</button>
            </div>
        })
    };

    let picture = move || match image.get() {
        Some(i) => view! {
            <img data-map-image alt=format!("Map of {}", name.clone()) draggable="false"
                src=format!("/maps/{}", i.file) width=i.width height=i.height/>
        }
        .into_any(),
        None => view! { <p class="status">"No picture of this map."</p> }.into_any(),
    };

    let title = ds.with_value(|ds| ds.maps[idx.index()].name.clone());
    view! {
        <p class="detail-bar"><a class="btn-link" href=Route::Maps.path()>"← World map"</a></p>
        <h1>{title}</h1>
        <Viewport ctl label="Map">
            {picture}
            {overlay}
        </Viewport>
        {card}
    }
}
