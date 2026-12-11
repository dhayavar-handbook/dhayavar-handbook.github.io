//! The active-conditions card: conditions the player has on them during the fight, each with a magnitude.

use dhayavar_game_logic::calc_state::CalcState;
use dhayavar_model::Dataset;
use leptos::prelude::*;
use std::rc::Rc;

/// How a magnitude is written: "immune" for an immunity, nothing at 1 (the plain condition), else "×N".
/// It reads the same for a stackable condition (the stack count) and a non-stackable one (its strength).
pub fn magnitude_text(magnitude: f64) -> String {
    if magnitude < 0.0 {
        "immune".to_string()
    } else if magnitude == 1.0 {
        String::new()
    } else {
        format!("×{magnitude}")
    }
}

#[component]
pub fn ConditionsCard(state: RwSignal<CalcState>, ds: Rc<Dataset>) -> impl IntoView {
    let ds = StoredValue::new_local(ds);
    let query = RwSignal::new(String::new());
    let magnitude = RwSignal::new(1.0_f64);
    let name_of = move |id: &str| ds.with_value(|ds| ds.conditions.iter().find(|c| c.id == id).map(|c| c.name.clone())).unwrap_or_else(|| id.to_string());
    let matches = move || {
        let q = query.get().trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        ds.with_value(|ds| {
            let mut found: Vec<(String, String)> =
                ds.conditions.iter().filter(|c| c.name.to_lowercase().contains(&q) || c.id.contains(&q)).map(|c| (c.id.clone(), c.name.clone())).collect();
            found.sort_by(|a, b| a.1.cmp(&b.1));
            found.truncate(8);
            found
        })
    };
    let from_gear = move || state.with(|s| ds.with_value(|ds| s.equipment_conditions(ds)));
    let active = move || state.with(|s| s.payload.build.active_conditions.clone());
    view! {
        <section class="card calc-conditions" data-conditions-card>
            <h2>"Active conditions"</h2>
            <ul class="calc-rows" data-equipment-conditions>
                {move || from_gear().into_iter().map(|(id, m)| {
                    let shown = magnitude_text(m);
                    view! {
                        <li data-equipment-condition=id.clone()>
                            <span class="calc-row-label">{name_of(&id)}</span>
                            <span class="calc-count" data-condition-magnitude>{shown}</span>
                            <span class="status">"from equipment"</span>
                        </li>
                    }
                }).collect_view()}
            </ul>
            <ul class="calc-rows" data-active-conditions>
                {move || active().into_iter().map(|c| {
                    let id = c.condition_id.clone();
                    let (id_minus, id_plus, id_remove) = (id.clone(), id.clone(), id.clone());
                    let m = c.magnitude;
                    view! {
                        <li data-condition=c.condition_id.clone()>
                            <span class="calc-row-label">{name_of(&c.condition_id)}</span>
                            <button type="button" data-condition-minus aria-label="Lower the magnitude" disabled=m <= 1.0
                                on:click=move |_| state.update(|s| s.add_condition(&id_minus, (m - 1.0).max(1.0)))>"−"</button>
                            <span class="calc-count" data-condition-magnitude>{magnitude_text(m)}</span>
                            <button type="button" data-condition-plus aria-label="Raise the magnitude"
                                on:click=move |_| state.update(|s| s.add_condition(&id_plus, m + 1.0))>"+"</button>
                            <button type="button" class="btn-link" data-condition-remove on:click=move |_| state.update(|s| s.remove_condition(&id_remove))>"remove"</button>
                        </li>
                    }
                }).collect_view()}
            </ul>
            <input type="search" data-condition-search placeholder="Add a condition…" aria-label="Find a condition" autocomplete="off" spellcheck="false"
                prop:value=move || query.get() on:input=move |e| query.set(event_target_value(&e))/>
            <label>" Magnitude "
                <input type="number" min="1" step="1" data-condition-new-magnitude prop:value=move || magnitude.get().to_string()
                    on:change=move |e| magnitude.set(event_target_value(&e).trim().parse::<f64>().ok().filter(|v| *v >= 1.0).unwrap_or(1.0))/>
            </label>
            <ul class="calc-results-list" data-condition-results>
                {move || matches().into_iter().map(|(id, name)| {
                    view! {
                        <li><button type="button" class="btn-link" data-condition-choice=id.clone()
                            on:click=move |_| {
                                let m = magnitude.get_untracked();
                                state.update(|s| s.add_condition(&id, m));
                                query.set(String::new());
                            }>{name}</button></li>
                    }
                }).collect_view()}
            </ul>
        </section>
    }
}
