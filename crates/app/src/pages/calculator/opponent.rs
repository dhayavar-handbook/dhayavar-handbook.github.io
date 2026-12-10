//! The opponent card: a monster search and the horde option.

use dhayavar_game_logic::calc_state::CalcState;
use dhayavar_model::actors::ActorKind;
use dhayavar_model::Dataset;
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
    let matches = move || {
        let q = query.get().trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        ds.with_value(|ds| {
            let mut found: Vec<(String, String)> = ds
                .actors
                .iter()
                .filter(|a| a.kind() == ActorKind::Monster && !a.friendly && (a.name.to_lowercase().contains(&q) || a.id.contains(&q)))
                .map(|a| (a.id.clone(), a.name.clone()))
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
            <p data-opponent>{move || chosen().unwrap_or_else(|| "None chosen".to_string())}
                {move || chosen().map(|_| view! { " " <button type="button" class="btn-link" data-opponent-clear on:click=move |_| state.update(|s| s.set_opponent(None))>"clear"</button> })}
            </p>
            <input type="search" data-opponent-search placeholder="Find a monster…" aria-label="Find a monster" autocomplete="off" spellcheck="false"
                prop:value=move || query.get() on:input=move |e| query.set(event_target_value(&e))/>
            <ul class="calc-results-list" data-opponent-results>
                {move || matches()
                    .into_iter()
                    .map(|(id, name)| {
                        view! {
                            <li><button type="button" class="btn-link" data-opponent-choice=id.clone()
                                on:click=move |_| {
                                    state.update(|s| s.set_opponent(Some(&id)));
                                    query.set(String::new());
                                }>{name}</button></li>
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
