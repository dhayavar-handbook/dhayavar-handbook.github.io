//! The opponent card: a monster search and the horde option.

use dhayavar_game_logic::calc_state::CalcState;
use dhayavar_game_logic::routes::Route;
use dhayavar_model::actors::ActorKind;
use dhayavar_model::Dataset;
use crate::icon::Icon;
use crate::pages::common::effects_view;
use dhayavar_game_logic::effects::describe_actor;
use leptos::prelude::*;
use std::rc::Rc;

#[component]
pub fn OpponentCard(state: RwSignal<CalcState>, ds: Rc<Dataset>) -> impl IntoView {
    let ds = StoredValue::new_local(ds);
    let query = RwSignal::new(String::new());
    let chosen = move || {
        let id = state.with(|s| s.payload.opponent_id.clone())?;
        ds.with_value(|ds| ds.actors.iter().find(|a| a.id == id).map(|a| a.name.clone()))
    };
    let actor = move || {
        let id = state.with(|s| s.payload.opponent_id.clone())?;
        ds.with_value(|ds| ds.actors.iter().find(|a| a.id == id).cloned())
    };
    let matches = move || {
        let q = query.get().trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        ds.with_value(|ds| {
            let mut found: Vec<(String, String, Option<String>)> = ds
                .actors
                .iter()
                .filter(|a| a.kind() == ActorKind::Monster && !a.friendly && (a.name.to_lowercase().contains(&q) || a.id.contains(&q)))
                .map(|a| (a.id.clone(), a.name.clone(), a.icon.clone()))
                .collect();
            found.sort_by(|a, b| a.1.cmp(&b.1));
            found.truncate(8);
            found
        })
    };
    let horde = move || state.with(|s| s.payload.horde_config.clone());
    view! {
        <section class="card calc-opponent" data-opponent-card>
            <h2>"Opponent"</h2>
            {move || actor().map(|a| view! { <Icon id=a.icon.clone() size=48 label=a.name.clone()/> })}
            <p data-opponent>{move || match actor() {
                Some(a) => view! { <a href=Route::Monster(a.id.clone()).path() data-opponent-link>{a.name.clone()}</a> }.into_any(),
                None => "None chosen".into_any(),
            }}
                {move || chosen().map(|_| view! { " " <button type="button" class="btn-link" data-opponent-clear on:click=move |_| state.update(|s| s.set_opponent(None))>"clear"</button> })}
            </p>
            {move || actor().map(|a| {
                let row = |label: &'static str, value: String| view! { <dt>{label}</dt><dd>{value}</dd> };
                view! {
                    <dl class="calc-opponent-stats" data-opponent-stats>
                        {row("HP", a.max_hp.to_string())}
                        {row("AP", a.max_ap.to_string())}
                        {row("Attack chance", a.attack_chance.to_string())}
                        {row("Attack cost", a.attack_cost.to_string())}
                        {row("Damage", format!("{}-{}", a.damage_min, a.damage_max))}
                        {row("Block chance", a.block_chance.to_string())}
                        {row("Damage resistance", a.damage_resistance.to_string())}
                        {row("Critical chance", format!("{}%", a.critical_chance))}
                        {row("Critical multiplier", format!("x{}", a.critical_multiplier))}
                        {row("Experience", a.exp.to_string())}
                    </dl>
                }
            })}
            {move || actor().map(|a| ds.with_value(|ds| effects_view(ds, describe_actor(&a.effects, ds))))}
            <input type="search" data-opponent-search placeholder="Find a monster…" aria-label="Find a monster" autocomplete="off" spellcheck="false"
                prop:value=move || query.get() on:input=move |e| query.set(event_target_value(&e))/>
            <ul class="calc-results-list" data-opponent-results>
                {move || matches()
                    .into_iter()
                    .map(|(id, name, icon)| {
                        view! {
                            <li><button type="button" class="btn-link" data-opponent-choice=id.clone()
                                on:click=move |_| {
                                    state.update(|s| s.set_opponent(Some(&id)));
                                    query.set(String::new());
                                }><Icon id=icon size=24/>" "{name}</button></li>
                        }
                    })
                    .collect_view()}
            </ul>
            <label class="calc-horde">
                <input type="checkbox" data-horde prop:checked=move || horde().enabled
                    on:change=move |e| { let on = event_target_checked(&e); state.update(|s| { let size = s.payload.horde_config.size; s.set_horde(on, size) }) }/>
                " Horde: a dead enemy is replaced at once. Size "
                <input type="number" min="2" data-horde-size prop:value=move || horde().size.to_string()
                    on:change=move |e| { let size = event_target_value(&e).parse().unwrap_or(2); state.update(|s| { let on = s.payload.horde_config.enabled; s.set_horde(on, size) }) }/>
            </label>
        </section>
    }
}
