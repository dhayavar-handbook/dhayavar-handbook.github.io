//! `/npcs` and `/npcs/<id>`: non-combat characters with their locations,
//! shops, quests and the items they give through quests.

use super::common::{actor_route, nz, with_data};
use crate::detail::{use_detail_id, DetailRoute};
use crate::icon::Icon;
use crate::router::use_router;
use crate::table::{Column, DataTable};
use dhayavar_game_logic::routes::Route;
use dhayavar_model::{Actor, ActorIdx, ActorKind, Dataset, QuestIdx};
use leptos::prelude::*;
use std::rc::Rc;

#[derive(Clone, PartialEq)]
struct NpcRow {
    id: String,
    name: String,
    icon: Option<String>,
    /// First map and how many more.
    locations: String,
    location_count: f64,
    shop: f64,
    quests: f64,
    hostile: bool,
}

fn row_of(a: &Actor, ds: &Dataset) -> NpcRow {
    let first = a.locations.first().and_then(|m| ds.maps.get(m.index())).map(|m| m.name.clone());
    let locations = match (first, a.locations.len()) {
        (None, _) => String::new(),
        (Some(name), 1) => name,
        (Some(name), n) => format!("{name} +{}", n - 1),
    };
    NpcRow {
        id: a.id.clone(),
        name: a.name.clone(),
        icon: a.icon.clone(),
        locations,
        location_count: nz(a.locations.len() as i64),
        shop: nz(a.shop.len() as i64),
        quests: nz(a.quests.iter().filter(|&&q| ds.quests.get(q.index()).is_some_and(|q| q.show_in_log)).count() as i64),
        hostile: !a.can_turn_hostile.is_empty(),
    }
}

fn columns() -> Vec<Column<NpcRow>> {
    vec![
        Column::custom("icon", "", 40, |r: &NpcRow| view! { <Icon id=r.icon.clone() size=24/> }.into_any()).sticky(),
        Column::text("name", "Name", 190, |r: &NpcRow| r.name.clone()).sticky(),
        Column::text("locations", "Locations", 220, |r: &NpcRow| r.locations.clone())
            .sort_by(|r| crate::table::SortKey::Num(r.location_count)),
        Column::number("shop", "Shop items", 100, |r: &NpcRow| r.shop),
        Column::number("quests", "Quests", 80, |r: &NpcRow| r.quests),
    ]
}

#[component]
pub fn NpcsPage() -> impl IntoView {
    view! {
        <article class="page-wide">
            <h1>"NPCs"</h1>
            {with_data(|ds| view! { <NpcsView ds=ds/> }.into_any())}
        </article>
    }
}

#[component]
fn NpcsView(ds: Rc<Dataset>) -> impl IntoView {
    let router = use_router();
    let all: Vec<NpcRow> = ds
        .actors
        .iter()
        .filter(|a| a.kind() == ActorKind::Npc)
        .map(|a| row_of(a, &ds))
        .collect();
    let (shop, quests, hostile) = (RwSignal::new(false), RwSignal::new(false), RwSignal::new(false));
    let shown = Memo::new(move |_| {
        all.iter()
            .filter(|r| !shop.get() || r.shop.is_finite())
            .filter(|r| !quests.get() || r.quests.is_finite())
            .filter(|r| !hostile.get() || r.hostile)
            .cloned()
            .collect::<Vec<_>>()
    });
    let current = use_detail_id();
    let selected = Signal::derive(move || {
        let id = current.get()?;
        shown.with(|rows| rows.iter().position(|r| r.id == id))
    });
    let on_row_click = Callback::new(move |i: usize| {
        if let Some(id) = shown.with(|rows| rows.get(i).map(|r| r.id.clone())) {
            if let Some(route) = Route::Npcs.detail(&id) {
                router.navigate(&route.path());
            }
        }
    });
    let known: Rc<dyn Fn(&str) -> bool> = {
        let ds = ds.clone();
        Rc::new(move |id| ds.actors.iter().any(|a| a.id == id && a.kind() == ActorKind::Npc))
    };
    let detail: Rc<dyn Fn(String) -> AnyView> = {
        let ds = ds.clone();
        Rc::new(move |id| npc_detail(&ds, &id))
    };
    let check = |label: &'static str, signal: RwSignal<bool>, marker: &'static str| {
        view! {
            <label>
                <input type="checkbox" attr:data-filter=marker prop:checked=move || signal.get() on:change=move |e| signal.set(event_target_checked(&e))/>
                " " {label}
            </label>
        }
    };
    view! {
        <DetailRoute list=Route::Npcs list_label="NPCs" known detail>
            <div class="filters">
                <label>
                    <input type="checkbox" data-filter-shop prop:checked=move || shop.get() on:change=move |e| shop.set(event_target_checked(&e))/>
                    " Has shop"
                </label>
                <label>
                    <input type="checkbox" data-filter-quests prop:checked=move || quests.get() on:change=move |e| quests.set(event_target_checked(&e))/>
                    " Has quests"
                </label>
                {check("Can turn hostile", hostile, "hostile")}
            </div>
            <DataTable rows=shown.into() columns=columns() on_row_click selected label="NPCs"/>
        </DetailRoute>
    }
}

fn npc_detail(ds: &Dataset, id: &str) -> AnyView {
    let Some((idx, a)) = ds.actors.iter().enumerate().find(|(_, a)| a.id == id && a.kind() == ActorKind::Npc) else {
        return ().into_any();
    };
    let me = ActorIdx(idx as u32);

    let locations = (!a.locations.is_empty()).then(|| {
        let links = a
            .locations
            .iter()
            .filter_map(|m| ds.maps.get(m.index()))
            .map(|m| view! { <li><a href=format!("{}?focus={}", Route::Map(m.id.clone()).path(), a.id)>{m.name.clone()}</a></li> })
            .collect_view();
        view! { <section class="detail-section" data-locations><h2>"Locations"</h2><ul>{links}</ul></section> }
    });

    let shop = (!a.shop.is_empty()).then(|| {
        let rows = a
            .shop
            .iter()
            .filter_map(|e| {
                let item = ds.items.get(e.item.index())?;
                Some(view! {
                    <tr>
                        <td><a href=Route::Item(item.id.clone()).path()>{item.name.clone()}</a></td>
                        <td class="num">{e.price.to_string()}</td>
                        <td class="num">{e.sell.to_string()}</td>
                    </tr>
                })
            })
            .collect_view();
        view! {
            <section class="detail-section" data-shop>
                <h2>"Shop"</h2>
                <table class="mini-table">
                    <thead><tr><th>"Item"</th><th>"Price"</th><th>"Sell"</th></tr></thead>
                    <tbody>{rows}</tbody>
                </table>
                <p class="detail-sub">"Price is what you pay; Sell is what you get."</p>
            </section>
        }
    });

    let quest_link = |q: QuestIdx| {
        ds.quests
            .get(q.index())
            .filter(|quest| quest.show_in_log)
            .map(|quest| view! { <a href=Route::Quest(quest.id.clone()).path()>{quest.name.clone()}</a> })
    };
    let quests = (!a.quests.is_empty()).then(|| {
        let links = a.quests.iter().filter_map(|&q| quest_link(q)).map(|l| view! { <li>{l}</li> }).collect_view();
        view! { <section class="detail-section" data-quests><h2>"Quests"</h2><ul>{links}</ul></section> }
    });

    let gives: Vec<_> = ds
        .items
        .iter()
        .flat_map(|item| {
            item.given_by_quests
                .iter()
                .filter(move |(_, giver)| *giver == me)
                .map(move |&(q, _)| (item, q))
        })
        .collect();
    let gives = (!gives.is_empty()).then(|| {
        let lines = gives
            .into_iter()
            .map(|(item, q)| {
                view! {
                    <li>
                        <a href=Route::Item(item.id.clone()).path()>{item.name.clone()}</a>
                        " (quest: " {quest_link(q)} ")"
                    </li>
                }
            })
            .collect_view();
        view! { <section class="detail-section" data-gives><h2>"Gives (via quests)"</h2><ul>{lines}</ul></section> }
    });

    let hostile = (!a.can_turn_hostile.is_empty()).then(|| {
        let links = a
            .can_turn_hostile
            .iter()
            .filter_map(|&m| actor_route(ds, m))
            .map(|(route, name)| view! { <li><a href=route.path()>{name}</a></li> })
            .collect_view();
        view! {
            <section class="detail-section" data-hostile>
                <h2><span class="badge badge-danger">"Can turn hostile"</span></h2>
                <ul>{links}</ul>
            </section>
        }
    });

    view! {
        <div class="detail-head">
            <Icon id=a.icon.clone() size=48 label=a.name.clone()/>
            <h1>{a.name.clone()}</h1>
        </div>
        {locations}
        {shop}
        {quests}
        {gives}
        {hostile}
    }
    .into_any()
}
