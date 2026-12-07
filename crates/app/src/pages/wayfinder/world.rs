//! Choosing a map by clicking it on the world map: the same segments and the
//! same "separate maps" panel as the Maps page, but a click picks the map.

use crate::data::use_map_images;
use crate::pages::maps::global::initial_selection;
use crate::pages::maps::layout_segment;
use crate::pages::maps::panel::{Panel, Selection};
use crate::pages::maps::viewport::{Viewport, ViewportCtl};
use crate::pages::maps::viewport_math::Rect;
use dhayavar_model::Dataset;
use leptos::prelude::*;
use std::rc::Rc;

/// A button that opens the world map; clicking a map on it calls `on_pick`
/// with the map id and closes it again.
#[component]
pub fn WorldPicker(
    ds: Rc<Dataset>,
    /// Which end this picks (`start` or `end`), for the test hooks.
    which: &'static str,
    on_pick: Callback<String>,
) -> impl IntoView {
    let images = use_map_images();
    let open = RwSignal::new(false);
    let selection: Selection = RwSignal::new(initial_selection(&ds));
    let ctl = ViewportCtl::new(Rect::new(0.0, 0.0, 1.0, 1.0));
    let groups = ds.groups.clone();
    let ds = StoredValue::new_local(ds);

    let segment = Memo::new(move |_| {
        let (g, l) = selection.get();
        ds.with_value(|ds| ds.groups.get(g).and_then(|g| g.levels.get(l)).map(|l| l.segment as usize))
    });
    Effect::new(move |_| {
        let bounds = segment.get().and_then(|s| ds.with_value(|ds| ds.segments.get(s).map(|seg| layout_segment(&ds.maps, seg).0)));
        ctl.set_bounds(bounds.unwrap_or(Rect::new(0.0, 0.0, 1.0, 1.0)));
    });

    let canvas = move || {
        let Some(seg) = segment.get() else {
            return view! { <p class="status">"There is no world map in this data."</p> }.into_any();
        };
        let images = images.get().and_then(Result::ok);
        ds.with_value(|ds| {
            let Some(seg) = ds.segments.get(seg) else { return ().into_any() };
            layout_segment(&ds.maps, seg)
                .1
                .iter()
                .map(|p| {
                    let meta = &ds.maps[p.map.index()];
                    let (id, name) = (meta.id.clone(), meta.name.clone());
                    let src = images.as_ref().and_then(|i| i.maps.get(&id)).map(|i| format!("/maps/{}", i.thumb));
                    let style = format!("left:{}px;top:{}px;width:{}px;height:{}px", p.x, p.y, p.w, p.h);
                    view! {
                        <button type="button" class="gmap" data-way-world-map=id.clone() style=style title=name.clone() aria-label=name
                            on:click=move |_| {
                                if !ctl.was_drag() {
                                    open.set(false);
                                    on_pick.run(id.clone());
                                }
                            }>
                            <img alt="" draggable="false" src=src/>
                        </button>
                    }
                })
                .collect_view()
                .into_any()
        })
    };

    let shown = move || {
        open.get().then(|| {
            view! {
                <div class="way-world" data-way-world=which>
                    <div class="maps-layout">
                        <div class="maps-main">
                            <Viewport ctl label="World map">{canvas}</Viewport>
                        </div>
                        <aside class="maps-side"><Panel groups=groups.clone() selection/></aside>
                    </div>
                </div>
            }
        })
    };

    view! {
        <button type="button" data-way-world-open=which aria-expanded=move || open.get().to_string() on:click=move |_| open.update(|o| *o = !*o)>
            {move || if open.get() { "Close the world map" } else { "Pick on the world map" }}
        </button>
        {shown}
    }
}
