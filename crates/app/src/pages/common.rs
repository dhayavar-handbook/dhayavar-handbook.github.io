//! Pieces the data pages share: waiting for the dataset, effect lists, links
//! to entities.

use crate::data::use_dataset;
use dhayavar_game_logic::effects::EffectGroup;
use dhayavar_game_logic::routes::Route;
use dhayavar_model::{ActorIdx, ActorKind, Dataset};
use leptos::prelude::*;
use std::rc::Rc;

/// Renders `render` once the dataset is loaded; until then (or if it failed)
/// a short status line.
pub fn with_data(render: impl Fn(Rc<Dataset>) -> AnyView + 'static) -> impl IntoView {
    let dataset = use_dataset();
    let render = StoredValue::new_local(render);
    move || match dataset.get() {
        None => view! { <p class="status" role="status">"Loading the game data…"</p> }.into_any(),
        Some(Err(e)) => view! {
            <p class="status status-error" role="alert">"The game data could not be loaded: " {e}</p>
        }
        .into_any(),
        Some(Ok(ds)) => render.with_value(|render| render(ds)),
    }
}

/// Effect sentences grouped by trigger (`data-effects`), or nothing when
/// there are none.
pub fn effects_view(groups: Vec<EffectGroup>) -> AnyView {
    if groups.is_empty() {
        return ().into_any();
    }
    view! {
        <section class="detail-section" data-effects>
            <h2>"Effects"</h2>
            {groups
                .into_iter()
                .map(|g| view! {
                    <h3>{g.trigger}</h3>
                    <ul>{g.lines.into_iter().map(|l| view! { <li>{l}</li> }).collect_view()}</ul>
                })
                .collect_view()}
        </section>
    }
    .into_any()
}

/// The page of an actor: monsters and NPCs share one record type.
pub fn actor_route(ds: &Dataset, idx: ActorIdx) -> Option<(Route, String)> {
    let actor = ds.actors.get(idx.index())?;
    let route = match actor.kind() {
        ActorKind::Monster => Route::Monster(actor.id.clone()),
        ActorKind::Npc => Route::Npc(actor.id.clone()),
    };
    Some((route, actor.name.clone()))
}

/// A link to an actor's page, or its plain name if it is gone.
pub fn actor_link(ds: &Dataset, idx: ActorIdx) -> AnyView {
    match actor_route(ds, idx) {
        Some((route, name)) => view! { <a href=route.path()>{name}</a> }.into_any(),
        None => "Unknown".into_any(),
    }
}

/// `1-3`, or `2` when both ends are equal.
pub fn qty_range(min: u32, max: u32) -> String {
    if min == max {
        min.to_string()
    } else {
        format!("{min}-{max}")
    }
}

/// A chance in percent without a trailing `.0`: `25%`, `12.5%`.
pub fn percent(chance: f32) -> String {
    let s = format!("{chance:.2}");
    format!("{}%", s.trim_end_matches('0').trim_end_matches('.'))
}

/// A stat as a table number: 0 means "no value" and shows as a dash.
pub fn nz(n: i64) -> f64 {
    if n == 0 {
        f64::NAN
    } else {
        n as f64
    }
}
