//! The step list beside the route, with the "doesn't work for me" button on
//! the steps the player can doubt, and the list of blocked steps with undo.

use dhayavar_game_logic::routes::Route;
use dhayavar_game_logic::wayfinder::{RouteError, Step};
use dhayavar_model::{Dataset, EdgeId, MapIdx, WayData};
use leptos::prelude::*;
use std::rc::Rc;

fn map_name(ds: &Dataset, map: MapIdx) -> String {
    ds.maps.get(map.index()).map_or_else(|| "an unknown map".to_string(), |m| m.name.clone())
}

/// The label of a step; the door-swap condition names are linked separately.
/// A map change has none: the maps either side name it and the map shows the
/// exit and entrance, so it is not listed.
fn label(ds: &Dataset, step: &Step) -> Option<String> {
    Some(match step {
        Step::Walk { map, tiles } => {
            let n = tiles.len().saturating_sub(1);
            format!("Walk {n} {} in {}", if n == 1 { "tile" } else { "tiles" }, map_name(ds, *map))
        }
        Step::MapChange { .. } => return None,
        Step::Teleport { map, how, .. } => format!("Teleport from {}: {how}", map_name(ds, *map)),
        Step::DoorSwap { map, .. } => format!("Pass the door in {}, once", map_name(ds, *map)),
        Step::MineHop { .. } => "Cross the pitch-black mine: the route changes each playthrough".to_string(),
    })
}

/// The edge a step stands for, if it is one the player can block.
fn blockable_edge(way: &WayData, step: &Step) -> Option<EdgeId> {
    let edge = match step {
        Step::MapChange { edge, .. } | Step::Teleport { edge, .. } | Step::DoorSwap { edge, .. } | Step::MineHop { edge } => *edge,
        Step::Walk { .. } => return None,
    };
    way.edges.iter().find(|e| e.id == edge).filter(|e| e.blockable).map(|e| e.id)
}

/// The condition names of a door swap, each linked to its page when the data has it.
fn condition_links(ds: &Dataset, condition: &str) -> AnyView {
    condition
        .split(", ")
        .filter(|s| !s.is_empty())
        .map(|name| match ds.conditions.iter().find(|c| c.name == name) {
            Some(c) => view! { <a href=Route::Condition(c.id.clone()).path()>{c.name.clone()}</a> }.into_any(),
            None => name.to_string().into_any(),
        })
        .enumerate()
        .map(|(i, v)| view! { {(i > 0).then_some(", ")}{v} })
        .collect_view()
        .into_any()
}

#[component]
pub fn Sidebar(
    ds: Rc<Dataset>,
    way: Rc<WayData>,
    /// The route, or why there is none.
    steps: Signal<Result<Vec<Step>, RouteError>>,
    /// Blocked edge ids, sorted.
    blocked: Signal<Vec<u32>>,
    on_block: Callback<u32>,
    on_unblock: Callback<u32>,
    selected: RwSignal<Option<usize>>,
) -> impl IntoView {
    let ds = StoredValue::new_local(ds);
    let way = StoredValue::new_local(way);
    let list = move || match steps.get() {
        Err(e) => {
            let text = match e {
                RouteError::StartNotWalkable => "The start tile cannot be walked on. Pick another tile.",
                RouteError::EndNotWalkable => "The end tile cannot be walked on. Pick another tile.",
                RouteError::NoPath => "No path found.",
            };
            view! { <p class="status" role="status" data-way-error>{text}</p> }.into_any()
        }
        Ok(steps) => view! {
            <ol class="way-steps" data-way-steps>
                {steps
                    .into_iter()
                    .enumerate()
                    .filter_map(|(i, step)| {
                        let (text, edge, condition) = ds.with_value(|ds| {
                            let condition = match &step {
                                Step::DoorSwap { condition, .. } => Some(condition_links(ds, condition)),
                                _ => None,
                            };
                            (label(ds, &step), way.with_value(|w| blockable_edge(w, &step)), condition)
                        });
                        let text = text?;
                        let is_mine = matches!(step, Step::MineHop { .. });
                        Some(view! {
                            <li data-way-step=i data-way-mine=is_mine.then_some("") aria-current=move || (selected.get() == Some(i)).then_some("step")>
                                <button type="button" class="btn-link" data-way-open=i on:click=move |_| selected.set(Some(i))>{text}</button>
                                {condition.map(|c| view! { <span class="way-condition">" ("{c}")"</span> })}
                                {edge.map(|id| view! {
                                    <button type="button" data-way-block=id on:click=move |_| on_block.run(id)>"Doesn't work for me"</button>
                                })}
                            </li>
                        })
                    })
                    .collect_view()}
            </ol>
        }
        .into_any(),
    };
    let blocked_list = move || {
        let ids = blocked.get();
        (!ids.is_empty()).then(|| {
            view! {
                <section class="way-blocked" data-way-blocked>
                    <h3>"Blocked steps"</h3>
                    <ul>
                        {ids
                            .into_iter()
                            .map(|id| {
                                let text = ds.with_value(|ds| way.with_value(|w| describe_edge(ds, w, id)));
                                view! {
                                    <li>{text}" "<button type="button" data-way-undo=id on:click=move |_| on_unblock.run(id)>"Undo"</button></li>
                                }
                            })
                            .collect_view()}
                    </ul>
                </section>
            }
        })
    };
    view! {
        <aside class="way-sidebar" data-way-sidebar>
            <h2>"Route"</h2>
            {list}
            {blocked_list}
        </aside>
    }
}

/// A short name for a blocked edge: where it leaves from.
fn describe_edge(ds: &Dataset, way: &WayData, id: u32) -> String {
    let Some(e) = way.edges.iter().find(|e| e.id == id) else { return format!("Step {id}") };
    let from = way.nodes.get(e.from as usize).map(|n| map_name(ds, n.map));
    let to = way.nodes.get(e.to as usize).map(|n| map_name(ds, n.map));
    match (from, to) {
        (Some(a), Some(b)) if a != b => format!("{a} to {b}"),
        (Some(a), _) => format!("The step in {a}"),
        _ => format!("Step {id}"),
    }
}
