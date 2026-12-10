//! `/`: a search box over every entity type and a tile per section with its
//! count.

use super::common::with_data;
use crate::palette::hit_route;
use dhayavar_game_logic::routes::Route;
use dhayavar_model::{Dataset, EntityKind};
use leptos::prelude::*;

/// Hits listed under the search box.
const MAX_HITS: usize = 10;

fn kind_label(kind: EntityKind) -> &'static str {
    match kind {
        EntityKind::Item => "ITEM",
        EntityKind::Monster => "MONSTER",
        EntityKind::Npc => "NPC",
        EntityKind::Condition => "CONDITION",
        EntityKind::Quest => "QUEST",
        EntityKind::Map => "MAP",
    }
}

/// (tile id, title, route, count) in the order of the spec.
fn tiles(ds: &Dataset) -> Vec<(&'static str, &'static str, Route, Option<usize>)> {
    let actors = |npc: bool| ds.actors.iter().filter(|a| a.is_person() == npc).count();
    vec![
        ("items", "Items", Route::Items, Some(ds.items.len())),
        ("monsters", "Monsters", Route::Monsters, Some(actors(false))),
        ("npcs", "NPCs", Route::Npcs, Some(actors(true))),
        ("quests", "Quests", Route::Quests, Some(ds.quests.iter().filter(|q| q.show_in_log).count())),
        ("maps", "Maps", Route::Maps, Some(ds.maps.len())),
        ("calculator", "Calculator", Route::Calculator, None),
        ("wayfinder", "Wayfinder", Route::Wayfinder, None),
    ]
}

#[component]
pub fn HomePage() -> impl IntoView {
    view! {
        <article class="page home">
            <h1>"Andor's Trail handbook"</h1>
            {with_data(|ds| view! { <HomeBody ds=ds/> }.into_any())}
        </article>
    }
}

#[component]
fn HomeBody(ds: std::rc::Rc<Dataset>) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let tiles_view = tiles(&ds)
        .into_iter()
        .map(|(id, title, route, count)| {
            view! {
                <a class="tile" data-tile=id href=route.path()>
                    <span class="tile-title">{title}</span>
                    {count.map(|n| view! { <span class="tile-count" data-tile-count>{n.to_string()}</span> })}
                </a>
            }
        })
        .collect_view();

    let ds = StoredValue::new_local(ds);
    let results = move || {
        let q = query.get();
        if q.trim().is_empty() {
            return ().into_any();
        }
        let hits: Vec<_> = ds.with_value(|ds| {
            ds.search
                .query(&q, MAX_HITS)
                .into_iter()
                .filter_map(|hit| {
                    let route = hit_route(ds, &hit)?;
                    Some((hit.kind, hit.name, route))
                })
                .collect()
        });
        if hits.is_empty() {
            return view! { <p class="status">"Nothing matches."</p> }.into_any();
        }
        view! {
            <ul class="home-results" data-home-results>
                {hits
                    .into_iter()
                    .map(|(kind, name, route)| view! {
                        <li><a href=route.path()><span class="kind">{kind_label(kind)}</span> <span class="name">{name}</span></a></li>
                    })
                    .collect_view()}
            </ul>
        }
        .into_any()
    };

    view! {
        <input
            class="home-search"
            data-home-search
            type="search"
            placeholder="Search items, monsters, NPCs, quests, conditions and maps…"
            aria-label="Search everything"
            autocomplete="off"
            spellcheck="false"
            prop:value=move || query.get()
            on:input=move |event| query.set(event_target_value(&event))
        />
        {results}
        <div class="tiles">{tiles_view}</div>
    }
}
