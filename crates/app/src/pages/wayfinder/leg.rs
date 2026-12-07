//! The map of one step, opened from the sidebar: the local map picture with
//! the leg's tile path drawn over it.

use super::overview::{line_width, points};
use crate::data::use_map_images;
use crate::pages::maps::viewport::{Viewport, ViewportCtl};
use crate::pages::maps::viewport_math::Rect;
use dhayavar_game_logic::wayfinder::Step;
use dhayavar_model::{Dataset, MapIdx};
use leptos::prelude::*;
use std::rc::Rc;

/// The map a step is shown on; the mine hop crosses maps and has none.
fn leg_map(step: &Step) -> Option<MapIdx> {
    match step {
        Step::Walk { map, .. } | Step::Teleport { map, .. } | Step::DoorSwap { map, .. } => Some(*map),
        Step::MapChange { from_map, .. } => Some(*from_map),
        Step::MineHop { .. } => None,
    }
}

#[component]
pub fn Leg(ds: Rc<Dataset>, step: Step, on_close: Callback<()>) -> impl IntoView {
    let images = use_map_images();
    let Some(map) = leg_map(&step).and_then(|m| ds.maps.get(m.index()).map(|meta| (meta.id.clone(), meta.name.clone(), meta.width))) else {
        return view! {
            <section class="way-leg" data-way-leg>
                <p class="status">"Nothing is drawn inside the pitch-black mine: the route changes each playthrough."</p>
                <button type="button" class="btn-link" on:click=move |_| on_close.run(())>"Close"</button>
            </section>
        }
        .into_any();
    };
    let (id, name, width) = map;
    let heading = name.clone();
    // The pictures may still be on their way: show the map as soon as they arrive.
    let body = move || {
        let name = name.clone();
        let loaded = match images.get() {
            None => return view! { <p class="status" role="status">"Loading the picture…"</p> }.into_any(),
            Some(loaded) => loaded,
        };
        let Some(i) = loaded.ok().and_then(|i| i.maps.get(&id).cloned()) else {
            return view! { <p class="status">"No picture of this map."</p> }.into_any();
        };
        let tile = f64::from(i.width) / f64::from(width.max(1));
        let ctl = ViewportCtl::new(Rect::new(0.0, 0.0, f64::from(i.width), f64::from(i.height)));
        let line: Vec<(f64, f64)> = match &step {
            Step::Walk { tiles, .. } => tiles.iter().map(|&(x, y)| ((f64::from(x) + 0.5) * tile, (f64::from(y) + 0.5) * tile)).collect(),
            _ => Vec::new(),
        };
        view! {
            <Viewport ctl label=format!("Map of {name}")>
                <img data-way-leg-image alt=format!("Map of {name}") draggable="false" src=format!("/maps/{}", i.file) width=i.width height=i.height/>
                <svg class="way-route" data-way-leg-route width=i.width height=i.height>
                    <polyline points=points(&line) fill="none" stroke="#ffd54a" stroke-width=line_width(ctl) stroke-linejoin="round" stroke-linecap="round"/>
                </svg>
            </Viewport>
        }
        .into_any()
    };
    view! {
        <section class="way-leg" data-way-leg>
            <h2>{heading}</h2>
            {body}
            <button type="button" class="btn-link" on:click=move |_| on_close.run(())>"Close"</button>
        </section>
    }
    .into_any()
}
