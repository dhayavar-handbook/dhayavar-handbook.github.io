//! The Wayfinder page: pick a start and an end tile; the address holds the
//! state (see [`state`]). The route is listed in the [`sidebar`], drawn over the
//! world map by the [`overview`], and a selected step opens its map ([`leg`]).

pub mod leg;
pub mod overview;
pub mod picker;
pub mod sidebar;
pub mod state;
pub mod world;

use crate::data::use_way_data;
use crate::pages::common::with_data;
use crate::router::use_router;
use dhayavar_game_logic::wayfinder::{find_route, Place};
use dhayavar_model::{Dataset, MapIdx};
use leptos::prelude::*;
use leg::Leg;
use overview::Overview;
use picker::{MapSearch, TilePicker};
use sidebar::Sidebar;
use state::WayQuery;
use std::collections::HashSet;
use std::rc::Rc;
use world::WorldPicker;

#[component]
pub fn WayfinderPage() -> impl IntoView {
    view! {
        <article class="page-wide" data-wayfinder>
            <h1>"Wayfinder"</h1>
            {with_data(|ds| view! { <Wayfinder ds/> }.into_any())}
        </article>
    }
}

#[component]
fn Wayfinder(ds: Rc<Dataset>) -> impl IntoView {
    let router = use_router();
    let way = use_way_data();
    let sizes = StoredValue::new_local(ds.clone());

    // The address is the state; it is checked against the data (edge ids once the route data is there).
    let checked = Memo::new(move |_| {
        let (q, mut notes) = WayQuery::from_search(&router.search());
        let size = |id: &str| sizes.with_value(|ds| ds.maps.iter().find(|m| m.id == id).map(|m| (m.width, m.height)));
        let edges = match way.get() {
            Some(Ok(w)) => w.edges.len() as u32,
            _ => u32::MAX,
        };
        let (q, more) = q.sanitize(size, edges);
        notes.extend(more);
        (q, notes)
    });
    let query = move || checked.get().0;

    // A map chosen by search whose tile is not clicked yet has no place in the address.
    let chosen = RwSignal::new((None::<String>, None::<String>));
    let status = move || match way.get() {
        None => Some(view! { <p class="status" role="status">"Loading the route data…"</p> }.into_any()),
        Some(Err(e)) => Some(view! { <p class="status status-error" role="alert">"The route data could not be loaded: " {e}</p> }.into_any()),
        Some(Ok(_)) => None,
    };
    let notes = move || {
        let notes = checked.get().1;
        (!notes.is_empty()).then(|| {
            view! { <ul class="way-notes" data-way-notes role="status">{notes.into_iter().map(|n| view! { <li>{n}</li> }).collect_view()}</ul> }
        })
    };

    let end = move |which: &'static str| {
        let spot = move || if which == "start" { query().start } else { query().end };
        let shown = Signal::derive(move || {
            let c = chosen.get();
            if which == "start" { c.0 } else { c.1 }.or_else(|| spot().map(|s| s.0))
        });
        let tile = Signal::derive(move || spot().filter(|s| Some(&s.0) == shown.get().as_ref()).map(|s| (s.1, s.2)));
        let pick_map = move |id: String| chosen.update(|c| if which == "start" { c.0 = Some(id) } else { c.1 = Some(id) });
        let pick_tile = move |t: (u32, u32)| {
            let Some(map) = shown.get_untracked() else { return };
            let mut q = query();
            let value = Some((map, t.0, t.1));
            if which == "start" { q.start = value } else { q.end = value }
            chosen.update(|c| if which == "start" { c.0 = None } else { c.1 = None });
            router.navigate(&q.href());
        };
        view! {
            <section class="way-end" data-way-end=which>
                <h2>{if which == "start" { "Start" } else { "End" }}</h2>
                <MapSearch ds=ds.clone() which on_pick=Callback::new(pick_map)/>
                <WorldPicker ds=ds.clone() which on_pick=Callback::new(pick_map)/>
                <p data-way-chosen=which>{move || match (shown.get(), tile.get()) {
                    (Some(m), Some((x, y))) => format!("{m}, tile {x},{y}"),
                    (Some(m), None) => format!("{m}: click a tile"),
                    _ => "No map chosen".to_string(),
                }}</p>
                <TilePicker ds=ds.clone() map=shown tile which on_pick=Callback::new(pick_tile)/>
            </section>
        }
    };

    // The route, once both ends are picked and the data is there.
    let selected = RwSignal::new(None::<usize>);
    let route = move || {
        let q = query();
        let (Some(a), Some(b)) = (q.start, q.end) else { return None };
        let Some(Ok(w)) = way.get() else { return None };
        let place = |(id, x, y): (String, u32, u32)| {
            sizes.with_value(|ds| ds.maps.iter().position(|m| m.id == id)).map(|i| Place { map: MapIdx(i as u32), tile: (x, y) })
        };
        let (a, b) = (place(a)?, place(b)?);
        let blocked: HashSet<u32> = q.blocked.iter().copied().collect();
        let result = find_route(&w, a, b, &blocked);
        Some((w, result))
    };
    let change_blocked = move |change: &dyn Fn(&mut Vec<u32>)| {
        let mut q = query();
        change(&mut q.blocked);
        q.blocked.sort_unstable();
        q.blocked.dedup();
        selected.set(None);
        router.navigate(&q.href());
    };
    let sidebar = move || {
        let (w, result) = route()?;
        let steps = Signal::derive(move || result.clone());
        let ok_steps = Signal::derive(move || steps.get().unwrap_or_default());
        let leg = move || {
            let step = steps.get().ok()?.get(selected.get()?).cloned()?;
            Some(view! { <Leg ds=sizes.get_value() step on_close=Callback::new(move |()| selected.set(None))/> })
        };
        Some(view! {
            <div class="way-route-view">
                <Sidebar ds=sizes.get_value() way=w steps blocked=Signal::derive(move || query().blocked) selected
                    on_block=Callback::new(move |id| change_blocked(&move |v| v.push(id)))
                    on_unblock=Callback::new(move |id| change_blocked(&move |v| v.retain(|&x| x != id)))/>
                <div class="way-maps">
                    {leg}
                    <Overview ds=sizes.get_value() steps=ok_steps/>
                </div>
            </div>
        })
    };

    view! {
        {status}
        {notes}
        <div class="way-ends">{end("start")} {end("end")}</div>
        {sidebar}
    }
}
