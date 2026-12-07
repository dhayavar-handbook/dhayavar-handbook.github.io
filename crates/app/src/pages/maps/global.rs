//! `/maps`: the world map. Maps of the chosen segment are laid out where the
//! game puts them; the panel switches to the separate areas, cave entrances on
//! the map jump to them, and a search finds any map by name.

use super::panel::{Panel, Selection};
use super::viewport::{Viewport, ViewportCtl};
use super::viewport_math::Rect;
use super::layout_segment;
use crate::data::{use_map_details, use_map_images};
use crate::pages::common::with_data;
use dhayavar_model::{Dataset, GroupKind, MapDetails, MapImages};
use leptos::prelude::*;
use std::rc::Rc;

/// Below this zoom the previews are shown instead of the full images.
const THUMB_BELOW: f64 = 0.25;
/// Search results listed at most.
const MAX_RESULTS: usize = 12;

/// The (group, level) that shows segment `segment`, if the panel lists it.
fn selection_for_segment(ds: &Dataset, segment: u32) -> Option<(usize, usize)> {
    ds.groups.iter().enumerate().find_map(|(g, group)| {
        group.levels.iter().position(|l| l.segment == segment).map(|l| (g, l))
    })
}

/// The overworld group's first level, else the first one there is.
pub(crate) fn initial_selection(ds: &Dataset) -> (usize, usize) {
    ds.groups.iter().position(|g| g.kind == GroupKind::Overworld).map_or((0, 0), |g| (g, 0))
}

#[component]
pub fn GlobalMapPage() -> impl IntoView {
    view! {
        <article class="page-wide">
            <h1>"Maps"</h1>
            {with_data(|ds| view! { <GlobalMap ds=ds/> }.into_any())}
        </article>
    }
}

#[component]
fn GlobalMap(ds: Rc<Dataset>) -> impl IntoView {
    let details = use_map_details();
    let images = use_map_images();
    let selection: Selection = RwSignal::new(initial_selection(&ds));
    let ctl = ViewportCtl::new(Rect::new(0.0, 0.0, 1.0, 1.0));
    let hover = RwSignal::new(None::<(String, String)>);
    let query = RwSignal::new(String::new());
    let use_thumbs = Memo::new(move |_| ctl.view().get().scale < THUMB_BELOW);
    let groups = ds.groups.clone();
    let ds = StoredValue::new_local(ds);

    // The segment shown, and where its maps sit.
    let current = Memo::new(move |_| {
        let (g, l) = selection.get();
        ds.with_value(|ds| ds.groups.get(g).and_then(|g| g.levels.get(l)).map(|l| l.segment as usize))
    });
    Effect::new(move |_| {
        let bounds = current
            .get()
            .and_then(|s| ds.with_value(|ds| ds.segments.get(s).map(|seg| layout_segment(&ds.maps, seg).0)));
        ctl.set_bounds(bounds.unwrap_or(Rect::new(0.0, 0.0, 1.0, 1.0)));
    });

    let canvas = move || {
        let Some(seg_idx) = current.get() else {
            return view! { <p class="status">"There is no world map in this data."</p> }.into_any();
        };
        let images: Option<Rc<MapImages>> = images.get().and_then(Result::ok);
        let details: Option<Rc<MapDetails>> = details.get().and_then(Result::ok);
        ds.with_value(|ds| {
            let Some(seg) = ds.segments.get(seg_idx) else { return ().into_any() };
            let (_, placed) = layout_segment(&ds.maps, seg);
            let summary = seg.summary.clone();
            let tiles = placed
                .iter()
                .map(|p| {
                    let meta = &ds.maps[p.map.index()];
                    let (id, name) = (meta.id.clone(), meta.name.clone());
                    let image = images.as_ref().and_then(|i| i.maps.get(&id)).cloned();
                    let style = format!("left:{}px;top:{}px;width:{}px;height:{}px", p.x, p.y, p.w, p.h);
                    let hover_text = (name.clone(), summary.clone());
                    let title = name.clone();
                    let src = move || {
                        image.as_ref().map(|i| format!("/maps/{}", if use_thumbs.get() { &i.thumb } else { &i.file }))
                    };
                    view! {
                        <a class="gmap" data-gmap draggable="false" href=format!("/maps/{id}") style=style title=title
                            on:click=move |e| if ctl.was_drag() { e.prevent_default() }
                            on:mouseenter=move |_| hover.set(Some(hover_text.clone()))
                            on:mouseleave=move |_| hover.set(None)>
                            <img alt="" loading="lazy" draggable="false" src=src/>
                            <span class="gmap-name">{name}</span>
                        </a>
                    }
                })
                .collect_view();

            // Exits that lead to another segment: markers that jump there.
            let mut markers = Vec::new();
            if let Some(details) = &details {
                for p in &placed {
                    let Some(detail) = details.get(p.map) else { continue };
                    for exit in &detail.exits {
                        let Some(target) = exit.target.and_then(|t| ds.maps.get(t.index())) else { continue };
                        let Some(target_seg) = target.segment.filter(|s| *s as usize != seg_idx) else { continue };
                        let Some(to) = selection_for_segment(ds, target_seg) else { continue };
                        let info = ds.segments.get(target_seg as usize).map(|s| (s.name.clone(), s.summary.clone()));
                        let (cx, cy) = (p.x + f64::from(exit.rect.x) + f64::from(exit.rect.w) / 2.0, p.y + f64::from(exit.rect.y) + f64::from(exit.rect.h) / 2.0);
                        let title = info.as_ref().map(|i| i.0.clone()).unwrap_or_default();
                        markers.push(view! {
                            <button type="button" class="cave-marker" data-cave-marker title=title
                                style=format!("left:{cx}px;top:{cy}px")
                                on:click=move |_| if !ctl.was_drag() { selection.set(to) }
                                on:mouseenter=move |_| hover.set(info.clone())
                                on:mouseleave=move |_| hover.set(None)>
                                "▼"
                            </button>
                        });
                    }
                }
            }
            view! { {tiles} {markers} }.into_any()
        })
    };

    // Maps matching the search, placed or not.
    let results = move || {
        let q = query.get().trim().to_lowercase();
        if q.is_empty() {
            return ().into_any();
        }
        let here = current.get();
        let hits: Vec<(String, String, bool)> = ds.with_value(|ds| {
            let mut v: Vec<_> = ds
                .maps
                .iter()
                .filter(|m| m.name.to_lowercase().contains(&q) || m.id.to_lowercase().contains(&q))
                .map(|m| (m.id.clone(), m.name.clone(), here.is_some() && m.segment.map(|s| s as usize) == here))
                .collect();
            v.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
            v.truncate(MAX_RESULTS);
            v
        });
        if hits.is_empty() {
            return view! { <p class="status">"No map matches."</p> }.into_any();
        }
        let items = hits
            .into_iter()
            .map(|(id, name, on_map)| {
                let locate = on_map.then(|| {
                    let id = id.clone();
                    view! {
                        <button type="button" class="btn-link" data-locate on:click=move |_| {
                            let spot = current.get_untracked().and_then(|s| ds.with_value(|ds| {
                                let seg = ds.segments.get(s)?;
                                let (_, placed) = layout_segment(&ds.maps, seg);
                                let p = placed.iter().find(|p| ds.maps[p.map.index()].id == id)?;
                                Some((p.x + p.w / 2.0, p.y + p.h / 2.0))
                            }));
                            if let Some(spot) = spot {
                                ctl.focus_when_ready(spot, 0.5);
                            }
                        }>"Locate"</button>
                    }
                });
                view! { <li><a href=format!("/maps/{id}")>{name}</a> {locate}</li> }
            })
            .collect_view();
        view! { <ul class="map-results" data-map-results>{items}</ul> }.into_any()
    };

    let hover_card = move || {
        hover.get().map(|(name, summary)| {
            view! { <p class="hover-card" data-hover-card><strong>{name}</strong><br/>{summary}</p> }
        })
    };

    view! {
        <div class="maps-layout">
            <div class="maps-main">
                <Viewport ctl label="World map">{canvas}</Viewport>
                {hover_card}
            </div>
            <aside class="maps-side">
                <input class="map-search" type="search" data-map-search placeholder="Find a map…" aria-label="Find a map"
                    autocomplete="off" spellcheck="false"
                    prop:value=move || query.get() on:input=move |e| query.set(event_target_value(&e))/>
                {results}
                <Panel groups selection/>
            </aside>
        </div>
    }
}

